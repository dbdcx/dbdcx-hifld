//! The table functions, each of which reads the files of a table of tables.rs.

use dbdcx::Error;
use dbdcx::arrow_array::Array;
use dbdcx::arrow_array::cast::AsArray;
use dbdcx::arrow_array::types::Float64Type;
use dbdcx::arrow_buffer::Buffer;
use dbdcx::functions::{Description, Function, HostContext, Metadata, RunContext, Unit, Work, Worker};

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

/// West, south, east and north in degrees.
fn check_bbox(bbox: &[Option<f64>]) -> Result<[f64; 4], Error> {
    match *bbox {
        [Some(west), Some(south), Some(east), Some(north)] if west < east && south < north => {
            Ok([west, south, east, north])
        }
        _ => Err(Error::new(
            "bbox must be ARRAY[west, south, east, north] in degrees, west < east and south < north",
        )),
    }
}

/// The argument `bbox`; None if it is NULL.
fn bbox(metadata: &Metadata) -> Result<Option<[f64; 4]>, Error> {
    let argument = metadata.constant_argument(0)?;
    if argument.is_null(0) {
        return Ok(None);
    }
    let numbers = argument.as_list::<i32>().value(0);
    check_bbox(&numbers.as_primitive::<Float64Type>().iter().collect::<Vec<_>>()).map(Some)
}

impl Function for ReadTable {
    /// The columns are known, so planning needs no requests, and no arguments: SQL can compute them later, e.g.
    /// `now()` or an array.
    async fn describe_call(metadata: &Metadata, _: &HostContext) -> Result<Description, Error> {
        Ok(Description {
            progress: Unit::Rows,
            ..Description::from_schema(&value::schema(called(metadata)?.columns))?
        })
    }

    /// Every file is a morsel.
    async fn run(metadata: &Metadata, cx: &mut RunContext) -> Result<(), Error> {
        let work = Work::new(read).constant_state(metadata.bytes());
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
        let check = |bbox: &[f64]| check_bbox(&bbox.iter().copied().map(Some).collect::<Vec<_>>());
        let bbox = [-90.2, 32.29, -90.17, 32.31];
        assert_eq!(check(&bbox).unwrap(), bbox);
        for bbox in [
            &[][..],
            &[1.0, 2.0, 3.0],
            &[1.0, 2.0, 3.0, 4.0, 5.0],
            &[3.0, 2.0, 1.0, 4.0],
            &[1.0, 4.0, 3.0, 2.0],
            &[0.0, 0.0, f64::NAN, 1.0],
        ] {
            assert!(check(bbox).is_err(), "{bbox:?}");
        }
        assert!(check_bbox(&[Some(0.0), Some(0.0), None, Some(1.0)]).is_err());
    }
}
