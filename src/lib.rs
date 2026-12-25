//! HIFLD: U.S. Infrastructure. tables.rs has the files and their columns, table.rs the table function and parquet.rs
//! the reader.
//!
//! A port of functions of the DuckDB extension opendata (https://github.com/am2222/duckdb-opendata), MIT license,
//! Copyright 2026 The duckdb-opendata contributors.

mod geometry;
mod http;
mod parquet;
mod table;
mod tables;
mod value;

use table::ReadTable;

dbdcx::export! {
    table "hifld_transmission_lines" => ReadTable,
    table "hifld_antenna_structures" => ReadTable,
    table "hifld_cellular_towers" => ReadTable,
    table "hifld_hospitals" => ReadTable,
    table "hifld_ems_stations" => ReadTable,
    table "hifld_electric_retail_territories" => ReadTable,
}
