//! The table functions, each of which reads the files of a table of tables.rs.

use dbdcx::Error;
use dbdcx::arrow_buffer::Buffer;
use dbdcx::functions::{Description, Function, HostContext, Metadata, RunContext, TableWork, Unit, Worker};

use crate::parquet;
use crate::tables::TABLES;
use crate::value::{self, Column};

pub struct Table {
    pub function: &'static str,
    /// Files with the same columns, whose rows are those of the table
    pub urls: &'static [&'static str],
    pub columns: &'static [Column],
    /// Columns and their values that mean NULL
    pub missing: &'static [(&'static str, &'static str)],
}

pub struct ReadTable;

fn called(metadata: &Metadata) -> Result<&'static Table, Error> {
    let name = metadata.name();
    let table = TABLES.iter().find(|table| table.function == name);
    table.ok_or_else(|| Error::new(format!("there is no table {name}")))
}

/// `west,south,east,north` in degrees.
fn parse_bbox(text: &str) -> Result<[f64; 4], Error> {
    let numbers: Option<Vec<f64>> = text.split(',').map(|part| part.trim().parse().ok()).collect();
    let bbox = numbers.and_then(|numbers| <[f64; 4]>::try_from(numbers).ok());
    let bbox = bbox.filter(|[west, south, east, north]| west < east && south < north);
    bbox.ok_or_else(|| {
        let expected = "'west,south,east,north' in degrees, west < east and south < north";
        Error::new(format!("bbox must be {expected}, not '{text}'"))
    })
}

fn bbox(metadata: &Metadata) -> Result<Option<[f64; 4]>, Error> {
    metadata
        .optional_string_argument(0)?
        .as_deref()
        .map(parse_bbox)
        .transpose()
}

impl Function for ReadTable {
    /// The columns are known, so planning needs no requests.
    async fn describe_call(metadata: &Metadata, _: &HostContext) -> Result<Description, Error> {
        bbox(metadata)?;
        Ok(Description {
            progress: Unit::Rows,
            ..Description::from_schema(&value::schema(called(metadata)?.columns))?
        })
    }

    /// Every file is a morsel.
    async fn run(metadata: &Metadata, cx: &mut RunContext) -> Result<(), Error> {
        let work = TableWork::new(read).constant_state(metadata.bytes());
        cx.yield_work(work.consumes_morsel_list(called(metadata)?.urls).produces_output())
            .await?;
        Ok(())
    }
}

async fn read(metadata: &Buffer, worker: &mut Worker) -> Result<Vec<u8>, Error> {
    let metadata = Metadata::parse(metadata.to_vec())?;
    let table = called(&metadata)?;
    let bbox = bbox(&metadata)?;
    while let Some(url) = worker.next_morsel().await? {
        let url = std::str::from_utf8(&url).map_err(|_| "the URL of a file is no text")?;
        parquet::read(table, url, bbox, worker).await?;
    }
    Ok(Vec::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bbox_is_west_south_east_north() {
        assert_eq!(
            parse_bbox("-90.2, 32.29,-90.17,32.31").unwrap(),
            [-90.2, 32.29, -90.17, 32.31]
        );
        for text in ["", "1,2,3", "1,2,3,4,5", "3,2,1,4", "1,4,3,2", "a,b,c,d", "0,0,NaN,1"] {
            assert!(parse_bbox(text).is_err(), "{text}");
        }
    }
}
