#!/usr/bin/env python3
"""Writes tests/answers/hospitals.parquet, which looks like the files of HIFLD: one row group with small pages, zstd, texts with
dictionaries, NULLs, WKB and the bounds of the geometries. Row i is at (-100 + i / 100, 30 + i % 10).

    uv run --no-project --with pyarrow python tests/parquet.py
"""

import pathlib
import struct

import pyarrow
import pyarrow.parquet

ROWS = 3000
ROOT = pathlib.Path(__file__).resolve().parent.parent

FIELDS = {
    "ADDRESS": "string",
    "ALT_NAME": "string",
    "BEDS": "number",
    "CITY": "string",
    "COUNTRY": "string",
    "COUNTY": "string",
    "COUNTYFIPS": "string",
    "HELIPAD": "string",
    "ID": "string",
    "LATITUDE": "number",
    "LONGITUDE": "number",
    "NAICS_CODE": "string",
    "NAICS_DESC": "string",
    "NAME": "string",
    "OBJECTID": "number",
    "OWNER": "string",
    "POPULATION": "number",
    "SOURCE": "string",
    "SOURCEDATE": "number",
    "STATE": "string",
    "STATE_ID": "string",
    "STATUS": "string",
    "ST_FIPS": "string",
    "TELEPHONE": "string",
    "TRAUMA": "string",
    "TTL_STAFF": "number",
    "TYPE": "string",
    "VAL_DATE": "number",
    "VAL_METHOD": "string",
    "WEBSITE": "string",
    "ZIP": "string",
    "ZIP4": "string",
    "geometry": "geometry",
}
points = [(-100 + i / 100, 30.0 + i % 10) for i in range(ROWS)]


def values(name, kind):
    if name == "BEDS":
        # -999 is unknown
        return pyarrow.array([-999 if i % 5 == 0 else i for i in range(ROWS)], pyarrow.int32())
    if name == "NAME":
        return [f"Hospital {i}" for i in range(ROWS)]
    if kind == "geometry":
        return pyarrow.array([struct.pack("<BIdd", 1, 1, *point) for point in points], pyarrow.binary())
    if kind == "string":
        return pyarrow.array([None if i % 7 == 0 else f"{name} {i % 3}" for i in range(ROWS)], pyarrow.string())
    return pyarrow.array([i / 2 for i in range(ROWS)], pyarrow.float64())


columns = {name: values(name, kind) for name, kind in FIELDS.items()}
columns["bbox"] = [{"xmin": x, "ymin": y, "xmax": x, "ymax": y} for x, y in points]
table = pyarrow.table(columns)
pyarrow.parquet.write_table(table, ROOT / "tests/answers/hospitals.parquet", compression="zstd", data_page_size=2048,
                            write_batch_size=100, use_dictionary=["CITY", "STATE"], data_page_version="1.0",
                            write_statistics=False)
