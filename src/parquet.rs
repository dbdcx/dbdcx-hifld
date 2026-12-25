//! Reads a Parquet file with range requests, page by page: a file has one row group, of up to 60 MB. Every column has a window of its bytes, and the columns are read at the
//! same time. The bounds of the geometries are read first, so that pages without rows in the bbox are skipped.
//!
//! The crate `parquet` reads the metadata and decodes the pages. This finds the pages, whose headers the crate does not
//! read on their own, and decompresses them: its zstd is C, ruzstd is not.

use std::collections::VecDeque;
use std::io::Read;

use dbdcx::Error;
use dbdcx::functions::{HostContext, Worker};
use dbdcx::runtime::logging::Level;
use futures::future::try_join_all;
use parquet::basic::{Compression, Encoding, Type as PhysicalType};
use parquet::column::page::{Page, PageMetadata, PageReader};
use parquet::column::reader::{ColumnReaderImpl, get_typed_column_reader};
use parquet::data_type::{ByteArray, ByteArrayType, DataType, DoubleType};
use parquet::data_type::{Int32Type, Int64Type};
use parquet::errors::{ParquetError, Result as ParquetResult};
use parquet::file::metadata::{ColumnChunkMetaData, ParquetMetaData, ParquetMetaDataReader, RowGroupMetaData};
use parquet::schema::types::ColumnDescPtr;
use serde_json::json;

use crate::geometry;
use crate::http::{self, log};
use crate::table::Table;
use crate::value::Type;
use crate::value::{BatchBuilder, Cell};

/// The bytes at the end of a file that are read for its metadata.
const TAIL: u64 = 64 * 1024;
/// The bytes of a column that are read at once, smaller if pages may be skipped.
const WINDOW: u64 = 4 * 1024 * 1024;
const SELECTIVE_WINDOW: u64 = 1024 * 1024;
/// The most bytes that a page can say it has.
const MAX_PAGE: usize = 256 * 1024 * 1024;

fn invalid(error: impl std::fmt::Display) -> Error {
    Error::new(format!("invalid Parquet file: {error}"))
}

/// A field of a page header, as far as they are needed.
#[derive(Debug, Default, PartialEq, Eq)]
struct PageHeader {
    /// 0 for data, 2 for a dictionary; data in version 2 is 3, which no source has
    kind: i64,
    uncompressed: usize,
    compressed: usize,
    values: u32,
    encoding: i64,
}

/// The compact protocol of Thrift, which page headers are in.
struct Thrift<'a> {
    bytes: &'a [u8],
}

impl Thrift<'_> {
    /// None if the bytes end before the value does.
    fn byte(&mut self) -> Option<u8> {
        let (byte, rest) = self.bytes.split_first()?;
        self.bytes = rest;
        Some(*byte)
    }

    fn varint(&mut self) -> Option<u64> {
        let mut value = 0;
        for shift in (0..64).step_by(7) {
            let byte = self.byte()?;
            value |= u64::from(byte & 0x7f) << shift;
            if byte & 0x80 == 0 {
                break;
            }
        }
        Some(value)
    }

    fn integer(&mut self) -> Option<i64> {
        let value = self.varint()?;
        Some((value >> 1) as i64 ^ -((value & 1) as i64))
    }

    /// Calls `field` with the id and the type of every field of a struct; it returns whether it read the value.
    fn fields(&mut self, mut field: impl FnMut(&mut Self, i64, u8) -> Option<bool>) -> Option<()> {
        let mut id = 0;
        loop {
            let head = self.byte()?;
            if head == 0 {
                return Some(());
            }
            id = if head >> 4 == 0 {
                self.integer()?
            } else {
                id + i64::from(head >> 4)
            };
            if !field(self, id, head & 0xf)? {
                self.skip(head & 0xf)?;
            }
        }
    }

    fn skip(&mut self, kind: u8) -> Option<()> {
        match kind {
            1 | 2 => {} // a boolean is its type
            3 => drop(self.byte()?),
            4..=6 => drop(self.varint()?),
            7 => self.advance(8)?,
            8 => {
                let length = self.varint()?;
                self.advance(length as usize)?;
            }
            9 | 10 => {
                let head = self.byte()?;
                let length = if head >> 4 == 15 {
                    self.varint()?
                } else {
                    u64::from(head >> 4)
                };
                for _ in 0..length {
                    match head & 0xf {
                        1 | 2 => drop(self.byte()?),
                        kind => self.skip(kind)?,
                    }
                }
            }
            12 => self.fields(|_, _, _| Some(false))?,
            _ => return None,
        }
        Some(())
    }

    fn advance(&mut self, bytes: usize) -> Option<()> {
        self.bytes = self.bytes.get(bytes..)?;
        Some(())
    }
}

impl PageHeader {
    /// The header at the start of the bytes and its length; None if they end before it does.
    fn parse(bytes: &[u8]) -> Option<(Self, usize)> {
        let mut thrift = Thrift { bytes };
        let mut header = Self::default();
        thrift.fields(|thrift, id, kind| {
            match (id, kind) {
                (1, 5) => header.kind = thrift.integer()?,
                (2, 5) => header.uncompressed = usize::try_from(thrift.integer()?).unwrap_or(usize::MAX),
                (3, 5) => header.compressed = usize::try_from(thrift.integer()?).unwrap_or(usize::MAX),
                // The header of a data page or a dictionary: the number of values and their encoding
                (5 | 7, 12) => thrift.fields(|thrift, id, kind| {
                    match (id, kind) {
                        (1, 5) => header.values = u32::try_from(thrift.integer()?).unwrap_or(u32::MAX),
                        (2, 5) => header.encoding = thrift.integer()?,
                        _ => return Some(false),
                    }
                    Some(true)
                })?,
                _ => return Some(false),
            }
            Some(true)
        })?;
        Some((header, bytes.len() - thrift.bytes.len()))
    }

    fn encoding(&self) -> Result<Encoding, Error> {
        Ok(match self.encoding {
            0 => Encoding::PLAIN,
            2 | 8 => Encoding::RLE_DICTIONARY,
            other => return Err(invalid(format!("the encoding {other} is not supported"))),
        })
    }
}

fn decompress(compression: Compression, bytes: &[u8], size: usize) -> Result<Vec<u8>, Error> {
    let mut output = Vec::with_capacity(size);
    match compression {
        Compression::UNCOMPRESSED => output.extend_from_slice(bytes),
        Compression::ZSTD(_) => {
            let mut decoder = ruzstd::decoding::StreamingDecoder::new(bytes).map_err(invalid)?;
            decoder.read_to_end(&mut output).map_err(invalid)?;
        }
        other => return Err(invalid(format!("the compression {other} is not supported"))),
    }
    if output.len() != size {
        return Err(invalid("a page has another size than its header says"));
    }
    Ok(output)
}

/// The dictionary and one data page, for the decoder of the crate.
struct Pages(VecDeque<Page>);

impl Iterator for Pages {
    type Item = ParquetResult<Page>;

    fn next(&mut self) -> Option<Self::Item> {
        self.0.pop_front().map(Ok)
    }
}

impl PageReader for Pages {
    fn get_next_page(&mut self) -> ParquetResult<Option<Page>> {
        Ok(self.0.pop_front())
    }

    fn peek_next_page(&mut self) -> ParquetResult<Option<PageMetadata>> {
        Err(ParquetError::NYI("the pages have no index".into()))
    }

    fn skip_next_page(&mut self) -> ParquetResult<()> {
        self.0.pop_front();
        Ok(())
    }
}

/// The values of a page, one per row.
fn values<T: DataType>(
    descriptor: &ColumnDescPtr,
    pages: Pages,
    rows: usize,
    cell: impl Fn(T::T) -> Result<Cell<'static>, Error>,
) -> Result<Vec<Cell<'static>>, Error> {
    let reader = parquet::column::reader::get_column_reader(descriptor.clone(), Box::new(pages));
    let mut reader: ColumnReaderImpl<T> = get_typed_column_reader(reader);
    let (mut levels, mut values) = (Vec::new(), Vec::new());
    let mut read = 0;
    while read < rows {
        let (records, _, _) = reader
            .read_records(rows - read, Some(&mut levels), None, &mut values)
            .map_err(invalid)?;
        if records == 0 {
            return Err(invalid("a page has fewer rows than its header says"));
        }
        read += records;
    }
    let mut values = values.into_iter();
    if descriptor.max_def_level() == 0 {
        return values.map(cell).collect();
    }
    let value = |level: i16| match level == descriptor.max_def_level() {
        true => cell(values.next().ok_or_else(|| invalid("a page has too few values"))?),
        false => Ok(None),
    };
    levels.into_iter().map(value).collect()
}

/// A column of a row group while it is read.
struct ColumnCursor<'a> {
    url: &'a str,
    chunk: &'a ColumnChunkMetaData,
    /// Whether its values are geometries
    is_geometry: bool,
    /// The bytes of the file from `position` that are there, and where the column ends
    window: Vec<u8>,
    position: u64,
    end: u64,
    window_size: u64,
    dictionary: Option<Page>,
    /// The rows that were read or skipped
    row: usize,
    /// The values that were not taken yet
    cells: VecDeque<Cell<'static>>,
}

impl<'a> ColumnCursor<'a> {
    fn new(url: &'a str, chunk: &'a ColumnChunkMetaData, window_size: u64) -> Result<Self, Error> {
        let descriptor = chunk.column_descr();
        if descriptor.max_rep_level() > 0 {
            return Err(invalid(format!("the column {} has lists", descriptor.path())));
        }
        let (position, length) = chunk.byte_range();
        Ok(Self {
            url,
            chunk,
            is_geometry: false,
            window: Vec::new(),
            position,
            end: position + length,
            window_size,
            dictionary: None,
            row: 0,
            cells: VecDeque::new(),
        })
    }

    /// Reads on until the window has this many bytes, or the column ends.
    async fn fill(&mut self, host: HostContext, bytes: usize) -> Result<(), Error> {
        let start = self.position + self.window.len() as u64;
        let wanted = self.position + (bytes as u64).max(self.window_size);
        if self.window.len() < bytes && start < self.end {
            let more = http::get_range(host, self.url, start, wanted.min(self.end)).await?;
            self.window.extend_from_slice(&more);
        }
        if self.window.len() < bytes {
            return Err(invalid("a column is cut off"));
        }
        Ok(())
    }

    fn advance(&mut self, bytes: usize) {
        self.window.drain(..bytes.min(self.window.len()));
        self.position += bytes as u64;
    }

    /// Reads the next page: the dictionary, or the values of the rows that are selected.
    async fn next_page(&mut self, host: HostContext, selection: Option<&[bool]>) -> Result<(), Error> {
        self.fill(host, 1).await?;
        let (header, length) = loop {
            if let Some(header) = PageHeader::parse(&self.window) {
                break header;
            }
            self.fill(host, self.window.len() + 1).await?;
        };
        if !matches!(header.kind, 0 | 2) {
            return Err(invalid(format!("pages of the type {} are not supported", header.kind)));
        }
        if header.compressed.max(header.uncompressed) > MAX_PAGE {
            return Err(invalid("a page is too large"));
        }
        self.advance(length);
        let rows = header.values as usize;
        let selected = selection.map(|selection| selection.get(self.row..self.row + rows));
        let selected = match (header.kind, selected) {
            (2, _) | (_, None) => None,
            (_, Some(None)) => return Err(invalid("a column has more rows than its row group")),
            (_, Some(Some(selected))) => Some(selected),
        };
        if selected.is_some_and(|selected| !selected.contains(&true)) {
            self.advance(header.compressed);
            self.row += rows;
            return Ok(());
        }
        self.fill(host, header.compressed).await?;
        let bytes = &self.window[..header.compressed];
        let buf = decompress(self.chunk.compression(), bytes, header.uncompressed)?.into();
        self.advance(header.compressed);
        let encoding = header.encoding()?;
        if header.kind == 2 {
            self.dictionary = Some(Page::DictionaryPage {
                buf,
                num_values: header.values,
                encoding: Encoding::PLAIN,
                is_sorted: false,
            });
            return Ok(());
        }
        let page = Page::DataPage {
            buf,
            num_values: header.values,
            encoding,
            def_level_encoding: Encoding::RLE,
            rep_level_encoding: Encoding::RLE,
            statistics: None,
        };
        let cells = self.decode(page, rows)?;
        self.row += rows;
        match selected {
            Some(selected) => {
                let cells = cells.into_iter().zip(selected);
                self.cells
                    .extend(cells.filter_map(|(cell, selected)| selected.then_some(cell)));
            }
            None => self.cells.extend(cells),
        }
        Ok(())
    }

    fn decode(&self, page: Page, rows: usize) -> Result<Vec<Cell<'static>>, Error> {
        let descriptor = self.chunk.column_descr_ptr();
        let pages = Pages(self.dictionary.clone().into_iter().chain([page]).collect());
        let bytes = |value: ByteArray| {
            if self.is_geometry {
                return Ok(Some(geometry::from_wkb(value.data())?.into()));
            }
            Ok(Some(String::from_utf8_lossy(value.data()).into_owned().into()))
        };
        match descriptor.physical_type() {
            PhysicalType::BYTE_ARRAY => values::<ByteArrayType>(&descriptor, pages, rows, bytes),
            PhysicalType::DOUBLE => values::<DoubleType>(&descriptor, pages, rows, |v| Ok(Some(v.to_string().into()))),
            PhysicalType::INT32 => values::<Int32Type>(&descriptor, pages, rows, |v| Ok(Some(v.to_string().into()))),
            PhysicalType::INT64 => values::<Int64Type>(&descriptor, pages, rows, |v| Ok(Some(v.to_string().into()))),
            other => Err(invalid(format!("the type {other} is not supported"))),
        }
    }

    /// Reads until there are values to take.
    async fn read_some(&mut self, host: HostContext, selection: Option<&[bool]>) -> Result<(), Error> {
        while self.cells.is_empty() {
            self.next_page(host, selection).await?;
        }
        Ok(())
    }

    /// Reads all rows.
    async fn read_all(&mut self, host: HostContext) -> Result<(), Error> {
        while self.position < self.end {
            self.next_page(host, None).await?;
        }
        Ok(())
    }
}

async fn read_metadata(host: HostContext, url: &str) -> Result<ParquetMetaData, Error> {
    let response = http::send(host, "HEAD", url, &[]).await?;
    let length = response
        .headers
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case("content-length"));
    let size: u64 = length
        .and_then(|(_, length)| length.parse().ok())
        .filter(|size| *size > 12)
        .ok_or_else(|| Error::new(format!("{url} has no size")))?;
    let mut tail = http::get_range(host, url, size.saturating_sub(TAIL), size).await?;
    // The end: the metadata, its length and "PAR1"
    let Some((rest, end)) = tail.split_last_chunk::<8>() else {
        return Err(invalid("it is too short"));
    };
    let (length, magic) = end.split_at(4);
    if magic != b"PAR1" {
        return Err(invalid("it has no footer"));
    }
    let length = u32::from_le_bytes([length[0], length[1], length[2], length[3]]) as usize;
    if length > rest.len() {
        let start = size
            .checked_sub(length as u64 + 8)
            .ok_or_else(|| invalid("its footer is too long"))?;
        tail = http::get_range(host, url, start, size).await?;
    }
    let end = tail.len() - 8;
    ParquetMetaDataReader::decode_metadata(&tail[end - length..end]).map_err(invalid)
}

/// The column with this path, e.g. `bbox.xmin`.
fn chunk<'a>(group: &'a RowGroupMetaData, path: &str) -> Result<&'a ColumnChunkMetaData, Error> {
    let mut chunks = group.columns().iter();
    chunks
        .find(|chunk| chunk.column_path().string() == path)
        .ok_or_else(|| Error::new(format!("the Parquet file has no column {path} anymore")))
}

/// Which rows of the row group overlap the bbox.
async fn select(
    host: HostContext,
    url: &str,
    group: &RowGroupMetaData,
    [west, south, east, north]: [f64; 4],
) -> Result<Vec<bool>, Error> {
    let mut selection = vec![true; group.num_rows() as usize];
    let bounds: [(&str, &dyn Fn(f64) -> bool); 4] = [
        ("bbox.xmin", &|xmin| xmin <= east),
        ("bbox.ymin", &|ymin| ymin <= north),
        ("bbox.xmax", &|xmax| xmax >= west),
        ("bbox.ymax", &|ymax| ymax >= south),
    ];
    let cursor = |(bound, _): &(&str, _)| ColumnCursor::new(url, chunk(group, bound)?, WINDOW);
    let mut cursors = bounds.iter().map(cursor).collect::<Result<Vec<_>, _>>()?;
    try_join_all(cursors.iter_mut().map(|cursor| cursor.read_all(host))).await?;
    for (cursor, (_, overlaps)) in cursors.into_iter().zip(bounds) {
        if cursor.cells.len() != selection.len() {
            return Err(invalid("a column has fewer rows than its row group"));
        }
        for (selected, cell) in selection.iter_mut().zip(cursor.cells) {
            let bound = cell.map(|bound| bound.parse()).transpose();
            *selected &= bound
                .map_err(|_| invalid("a bound is no number"))?
                .is_some_and(overlaps);
        }
    }
    Ok(selection)
}

/// Emits the rows of a file, only those whose bounds, in the struct column `bbox`, overlap the bbox if there is one.
pub async fn read(table: &Table, url: &str, bbox: Option<[f64; 4]>, worker: &mut Worker) -> Result<(), Error> {
    let host = worker.host();
    let metadata = read_metadata(host, url).await?;
    let mut batch = BatchBuilder::new(table.columns);
    let mut read = 0;
    for group in metadata.row_groups() {
        let selection = match bbox {
            Some(bbox) => Some(select(host, url, group, bbox).await?),
            None => None,
        };
        let selection = selection.as_deref();
        let mut left = match selection {
            Some(selection) => selection.iter().filter(|selected| **selected).count(),
            None => group.num_rows() as usize,
        };
        let window = if selection.is_some() { SELECTIVE_WINDOW } else { WINDOW };
        let cursor = |(name, kind): &(&str, Type)| {
            let mut cursor = ColumnCursor::new(url, chunk(group, name)?, window)?;
            cursor.is_geometry = *kind == Type::Geometry;
            Ok(cursor)
        };
        read += left;
        let mut cursors = table.columns.iter().map(cursor).collect::<Result<Vec<_>, Error>>()?;
        while left > 0 {
            try_join_all(cursors.iter_mut().map(|cursor| cursor.read_some(host, selection))).await?;
            let rows = cursors.iter().map(|cursor| cursor.cells.len()).min().unwrap_or(0);
            for _ in 0..rows {
                let cells = cursors.iter_mut().zip(table.columns).map(|(cursor, (name, _))| {
                    let is_known = |value: &std::borrow::Cow<str>| !table.missing.contains(&(name, value));
                    cursor.cells.pop_front().flatten().filter(is_known)
                });
                batch.add(cells);
                if batch.is_full() {
                    batch.emit(worker).await?;
                }
            }
            left = left.saturating_sub(rows);
        }
    }
    batch.emit(worker).await?;
    log(Level::Trace, "read", json!({"url": url, "rows": read}));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_headers() {
        // DATA_PAGE, 100 bytes, 60 compressed, {5 values, PLAIN, RLE, RLE, statistics {max "ab"}}, a field to skip
        let header = [
            0x15, 0x00, 0x15, 0xc8, 0x01, 0x15, 0x78, 0x2c, 0x15, 0x0a, 0x15, 0x00, 0x15, 0x06, 0x15, 0x06, 0x1c, 0x18,
            0x02, b'a', b'b', 0x00, 0x00, 0x00, 0xff,
        ];
        let expected = PageHeader {
            kind: 0,
            uncompressed: 100,
            compressed: 60,
            values: 5,
            encoding: 0,
        };
        assert_eq!(PageHeader::parse(&header), Some((expected, 24)));
        for length in 0..24 {
            assert_eq!(PageHeader::parse(&header[..length]), None);
        }
    }

    #[test]
    fn pages_have_the_size_of_their_header() {
        assert_eq!(decompress(Compression::UNCOMPRESSED, b"abc", 3).unwrap(), b"abc");
        assert!(decompress(Compression::UNCOMPRESSED, b"abc", 4).is_err());
        assert!(decompress(Compression::ZSTD(Default::default()), b"no zstd", 7).is_err());
    }
}
