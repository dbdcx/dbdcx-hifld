//! The functions through `dbdcx-driver`, which answers their requests with the files of tests/answers:
//! short Parquet files.

use std::cell::RefCell;
use std::sync::{Arc, LazyLock};

use dbdcx::arrow_array::cast::AsArray;
use dbdcx::arrow_array::types::Float64Type;
use dbdcx::arrow_array::{Array, ListArray, RecordBatch};
use dbdcx::arrow_schema::DataType;
use dbdcx_driver::{Argument, Call, Extension, Host, HttpRequest, HttpResponse, Kind, Output, Result};

static EXTENSION: LazyLock<Extension> = LazyLock::new(|| {
    let path = std::env::var_os("EXTENSION_WASM").expect("EXTENSION_WASM is set by bazel test");
    Extension::load_file(path).unwrap()
});

/// Answers requests with a function that also gets the number of the requests before, and keeps them.
struct Source<F> {
    answer: F,
    requests: RefCell<Vec<HttpRequest>>,
}

impl<F: Fn(&HttpRequest, usize) -> HttpResponse> Source<F> {
    fn new(answer: F) -> Self {
        Self {
            answer,
            requests: RefCell::default(),
        }
    }
}

impl<F: Fn(&HttpRequest, usize) -> HttpResponse> Host for Source<F> {
    fn http(&self, request: HttpRequest) -> Result<HttpResponse> {
        let count = self.requests.borrow().len();
        self.requests.borrow_mut().push(request.clone());
        Ok((self.answer)(&request, count))
    }
}

fn respond(status: u16, body: impl Into<Vec<u8>>) -> HttpResponse {
    HttpResponse {
        status,
        headers: Vec::new(),
        body: body.into(),
    }
}

fn file(name: &str) -> Vec<u8> {
    std::fs::read(format!("tests/answers/{name}")).unwrap()
}

fn bbox(numbers: &[f64]) -> Argument {
    let numbers = numbers.iter().copied().map(Some);
    Argument::Constant(Arc::new(ListArray::from_iter_primitive::<Float64Type, _, _>([Some(
        numbers,
    )])))
}

fn run(function: &str, arguments: impl Into<Vec<Argument>>, host: &dyn Host) -> Result<Output> {
    let mut call = Call::new(Kind::Table, function);
    call.arguments = arguments.into();
    let output = EXTENSION.run(&call, host)?;
    assert_eq!(output.live_http_requests, 0, "every request was dropped");
    Ok(output)
}

fn error(function: &str, arguments: impl Into<Vec<Argument>>, host: &dyn Host) -> String {
    match run(function, arguments, host) {
        Ok(_) => panic!("{function} did not fail"),
        Err(error) => error.0,
    }
}

/// The values of a column as texts, `NULL` for NULL.
fn column(output: &Output, name: &str) -> Vec<String> {
    let values = |batch: RecordBatch| {
        let column = batch
            .column_by_name(name)
            .unwrap_or_else(|| panic!("a column {name}"))
            .clone();
        let value = move |row| match column.data_type() {
            _ if column.is_null(row) => "NULL".to_owned(),
            DataType::Float64 => column.as_primitive::<Float64Type>().value(row).to_string(),
            _ => column.as_string::<i32>().value(row).to_owned(),
        };
        (0..batch.num_rows()).map(value).collect::<Vec<_>>()
    };
    output.batches().unwrap().into_iter().flat_map(values).collect()
}

/// Answers with a file, or a range of it.
fn answer(request: &HttpRequest) -> HttpResponse {
    let file = file("hospitals.parquet");
    let Some((_, range)) = request.headers.iter().find(|(name, _)| name == "Range") else {
        assert_eq!(request.method, "HEAD");
        let headers = vec![("Content-Length".into(), file.len().to_string())];
        return HttpResponse {
            headers,
            ..respond(200, "")
        };
    };
    let (start, end) = range.strip_prefix("bytes=").unwrap().split_once('-').unwrap();
    respond(206, &file[start.parse().unwrap()..=end.parse::<usize>().unwrap()])
}

#[test]
fn reads_a_file() {
    let source = Source::new(|request, _| answer(request));
    let output = run("hifld_hospitals", [], &source).unwrap();
    assert_eq!(
        column(&output, "NAME"),
        (0..3000).map(|i| format!("Hospital {i}")).collect::<Vec<_>>()
    );
    let city = |i| {
        if i % 7 == 0 {
            "NULL".to_owned()
        } else {
            format!("CITY {}", i % 3)
        }
    };
    assert_eq!(column(&output, "CITY"), (0..3000).map(city).collect::<Vec<_>>());
    assert_eq!(column(&output, "BEDS")[..7], ["NULL", "1", "2", "3", "4", "NULL", "6"]);
    assert_eq!(column(&output, "geometry")[150], "POINT (-98.5 30)");
}

#[test]
fn reads_the_rows_in_a_bbox() {
    let source = Source::new(|request, _| answer(request));
    // Longitudes of the rows 1000 to 1100, and of those, latitudes of the rows that end in 0 and 1
    let output = run("hifld_hospitals", [bbox(&[-90.001, 29.5, -88.999, 31.5])], &source).unwrap();
    let expected = (1000..=1100).filter(|i| i % 10 < 2).map(|i| format!("Hospital {i}"));
    assert_eq!(column(&output, "NAME"), expected.collect::<Vec<_>>());
    assert_eq!(column(&output, "geometry")[1], "POINT (-89.99 31)");
    let output = run("hifld_hospitals", [bbox(&[10.0, 10.0, 11.0, 11.0])], &source).unwrap();
    assert_eq!(output.row_count().unwrap(), 0);
}

#[test]
fn checks_arguments_without_requests() {
    let source = Source::new(|_, _| panic!("a request"));
    let message = error("hifld_hospitals", [bbox(&[1.0, 2.0, 3.0])], &source);
    assert!(
        message.contains("bbox must be ARRAY[west, south, east, north]"),
        "{message}"
    );
}
