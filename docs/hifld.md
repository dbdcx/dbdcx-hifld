# hifld

A [dbdcx](https://github.com/dbdcx/dbdc-extension-sdk) extension. Hospitals, fire and EMS stations, transmission lines, electric utilities, cellular towers and antennas in the United States, from the archived snapshot of HIFLD Open of August 2025.

It is a port of the functions for this source in the DuckDB extension [opendata](https://github.com/am2222/duckdb-opendata),
and keeps their names, arguments and columns.

| Function | |
| --- | --- |
| [`hifld_transmission_lines`](#hifld_transmission_lines) | Electric transmission lines |
| [`hifld_antenna_structures`](#hifld_antenna_structures) | FCC antenna structures (subset of the ASR) |
| [`hifld_cellular_towers`](#hifld_cellular_towers) | FCC cellular licence sites |
| [`hifld_hospitals`](#hifld_hospitals) | Hospitals |
| [`hifld_ems_stations`](#hifld_ems_stations) | Fire and EMS stations |
| [`hifld_electric_retail_territories`](#hifld_electric_retail_territories) | Electric retail service territories |

An argument that is left out or NULL has its default.

Geometries are WKT. SQL casts them: `geometry::geography`.

A value that does not have the type of its column is NULL.

## Access

The host has to grant the functions the origin `https://data.source.coop`. In a browser the source also has to allow requests from other origins (CORS).

## Functions

### hifld_transmission_lines

`hifld_transmission_lines(bbox => …)`: Electric transmission lines.

```sql
SELECT * FROM hifld_transmission_lines(bbox => ARRAY[-90.4, 32.2, -90.0, 32.5]) LIMIT 10
```

| Argument | Type | Default | |
| --- | --- | --- | --- |
| `bbox` | double[] |  | `ARRAY[west, south, east, north]` in EPSG:4326; everything by default |

| Column | Type | |
| --- | --- | --- |
| `ID` | varchar |  |
| `INFERRED` | varchar |  |
| `NAICS_CODE` | varchar | NAICS industry code; 221121 (electric bulk power transmission and control) for every line. |
| `NAICS_DESC` | varchar | NAICS industry description matching NAICS_CODE. |
| `OBJECTID` | bigint | Row id assigned by ArcGIS. |
| `OWNER` | varchar | owner |
| `SOURCE` | varchar | Source the record's attributes were taken from (agency, document or URL). |
| `SOURCEDATE` | bigint | Date of the source data; the dataset's time period corresponds to this field. |
| `STATUS` | varchar | in service, ... |
| `SUB_1` | varchar | substation at one end |
| `SUB_2` | varchar | substation at the other end |
| `Shape__Length` | double | Length of the geometry in the service's spatial reference units. |
| `TYPE` | varchar | Current type and placement of the line, e.g. AC; OVERHEAD, AC; UNDERGROUND, OVERHEAD. NOT AVAILABLE when missing. |
| `VAL_DATE` | bigint | Date the record's review (validation) step took place. |
| `VAL_METHOD` | varchar | How the record's location was validated: IMAGERY, IMAGERY/OTHER, GEOCODE, OTHER, or UNVERIFIED. |
| `VOLTAGE` | double | voltage, kV |
| `VOLT_CLASS` | varchar | voltage class |
| `geometry` | varchar (WKT) | EPSG:4326 |

### hifld_antenna_structures

`hifld_antenna_structures(bbox => …)`: FCC antenna structures (subset of the ASR).

```sql
SELECT * FROM hifld_antenna_structures(bbox => ARRAY[-90.4, 32.2, -90.0, 32.5]) LIMIT 10
```

| Argument | Type | Default | |
| --- | --- | --- | --- |
| `bbox` | double[] |  | `ARRAY[west, south, east, north]` in EPSG:4326; everything by default |

| Column | Type | |
| --- | --- | --- |
| `ContAdd` | varchar | Street address of the ASR contact entity. |
| `ContCity` | varchar | City of the ASR contact entity. |
| `ContName` | varchar | Name of the contact entity on the FCC Antenna Structure Registration (ASR) entity record. |
| `ContPO` | varchar | PO box of the ASR contact entity. |
| `ContState` | varchar | State of the ASR contact entity. |
| `ContZip` | double | ZIP code of the ASR contact entity. |
| `CoordsType` | varchar | ASR coordinate type: T = Tower, A = Array. |
| `Entity` | varchar | owner |
| `FAAcirc` | varchar | FAA circular number (FAA advisory circular cited for marking and lighting). |
| `FAAstudy` | varchar | FAA aeronautical study number for the structure, e.g. 01-AWP-1794-OE. |
| `FID` | bigint | Row id carried over from the source shapefile. |
| `LatDeg` | double | Latitude degrees of the structure (ASR coordinates record). |
| `LatDir` | varchar | Latitude direction: N or S. |
| `LatMin` | double | Latitude minutes of the structure. |
| `LatSec` | double | Latitude seconds of the structure. |
| `LocAdd` | varchar | Street address or location description of the structure. |
| `LocCity` | varchar | city |
| `LocState` | varchar | State code of the structure. |
| `LonDeg` | double | Longitude degrees of the structure. |
| `LonDir` | varchar | Longitude direction: W or E. |
| `LonMin` | double | Longitude minutes of the structure. |
| `LonSec` | double | Longitude seconds of the structure. |
| `RegNum` | bigint | ASR registration number |
| `StatusCode` | varchar | registration status |
| `Strucht` | double | structure height, m |
| `UniqSysID` | bigint | FCC Unique System Identifier of the ASR registration; joins to the FCC ULS tower files. |
| `latdec` | double | Latitude in decimal degrees (negative = south). |
| `londec` | double | Longitude in decimal degrees (negative = west). |
| `url` | varchar | Link to the structure's registration page in the FCC ASR search. |
| `geometry` | varchar (WKT) | EPSG:4326 |

### hifld_cellular_towers

`hifld_cellular_towers(bbox => …)`: FCC cellular licence sites.

```sql
SELECT * FROM hifld_cellular_towers(bbox => ARRAY[-90.4, 32.2, -90.0, 32.5]) LIMIT 10
```

| Argument | Type | Default | |
| --- | --- | --- | --- |
| `bbox` | double[] |  | `ARRAY[west, south, east, north]` in EPSG:4326; everything by default |

| Column | Type | |
| --- | --- | --- |
| `AllStruc` | double | Overall height of the structure, from the FCC ULS location (LO) record. |
| `Callsign` | varchar | call sign |
| `FID` | bigint | Row id carried over from the source shapefile. |
| `LatDeg` | bigint | Latitude degrees of the licensed location (ULS LO record). |
| `LatDir` | varchar | Latitude direction: N or S. |
| `LatMin` | bigint | Latitude minutes of the location. |
| `LatSec` | double | Latitude seconds of the location. |
| `LicStatus` | varchar | License status code from the ULS license header record (e.g. A). |
| `Licensee` | varchar | licensee |
| `LocAdd` | varchar | Location address (ULS LO record). |
| `LocCity` | varchar | Location city (ULS LO record). |
| `LocCounty` | varchar | county |
| `LocNum` | bigint | Location number of this site within the license (ULS LO record). |
| `LocState` | varchar | state |
| `LonDeg` | bigint | Longitude degrees of the location. |
| `LonDir` | varchar | Longitude direction: W or E. |
| `LonMin` | bigint | Longitude minutes of the location. |
| `LonSec` | double | Longitude seconds of the location. |
| `Nepa` | varchar | ULS NEPA flag for the location: Y or N; empty when not given. |
| `QZone` | varchar | ULS quiet zone field of the antenna location record. |
| `StrucType` | varchar | structure type |
| `SupStruc` | double | Height of the support structure, from the FCC ULS location (LO) record. |
| `TowReg` | double | FCC Antenna Structure Registration number of the tower (ULS 'Tower Registration Number'); 0 when none. |
| `UniqSysID` | bigint | FCC ULS Unique System Identifier of the license. |
| `latdec` | double | Latitude in decimal degrees (negative = south). |
| `londec` | double | Longitude in decimal degrees (negative = west). |
| `url` | varchar | Link to the license location summary page in the FCC ULS search. |
| `geometry` | varchar (WKT) | EPSG:4326 |

### hifld_hospitals

`hifld_hospitals(bbox => …)`: Hospitals.

```sql
SELECT * FROM hifld_hospitals(bbox => ARRAY[-90.4, 32.2, -90.0, 32.5]) LIMIT 10
```

| Argument | Type | Default | |
| --- | --- | --- | --- |
| `bbox` | double[] |  | `ARRAY[west, south, east, north]` in EPSG:4326; everything by default |

| Column | Type | |
| --- | --- | --- |
| `ADDRESS` | varchar | Street address of the hospital. |
| `ALT_NAME` | varchar | Alternate name of the hospital. NOT AVAILABLE when missing. |
| `BEDS` | double | beds |
| `CITY` | varchar | city |
| `COUNTRY` | varchar | Country code, e.g. USA, ASM (American Samoa). |
| `COUNTY` | varchar | County name. |
| `COUNTYFIPS` | varchar | 5-digit county FIPS code. |
| `HELIPAD` | varchar | Whether the hospital has a helipad: Y, N, or NOT AVAILABLE. |
| `ID` | varchar |  |
| `LATITUDE` | double | Latitude in decimal degrees. |
| `LONGITUDE` | double | Longitude in decimal degrees. |
| `NAICS_CODE` | varchar | NAICS code of the hospital type, e.g. 622110 general medical and surgical, 622210 psychiatric and substance abuse, 622310 rehabilitation, …. |
| `NAICS_DESC` | varchar | NAICS description matching NAICS_CODE. |
| `NAME` | varchar | name |
| `OBJECTID` | bigint | Row id assigned by ArcGIS. |
| `OWNER` | varchar | Ownership type: NON-PROFIT, PROPRIETARY, GOVERNMENT - LOCAL, GOVERNMENT - DISTRICT/AUTHORITY, GOVERNMENT - STATE, GOVERNMENT - FEDERAL, NOT AVAILABLE. |
| `POPULATION` | bigint |  |
| `SOURCE` | varchar | Source the record's attributes were taken from (agency, document or URL). |
| `SOURCEDATE` | bigint | Date of the source data; the dataset's time period corresponds to this field. |
| `STATE` | varchar | State postal abbreviation. |
| `STATE_ID` | varchar |  |
| `STATUS` | varchar | open/closed |
| `ST_FIPS` | varchar | 2-digit state FIPS code. |
| `TELEPHONE` | varchar | Telephone number. NOT AVAILABLE when missing. |
| `TRAUMA` | varchar | trauma level |
| `TTL_STAFF` | bigint |  |
| `TYPE` | varchar | hospital type |
| `VAL_DATE` | bigint | Date the record's review (validation) step took place. |
| `VAL_METHOD` | varchar | How the record's location was validated: IMAGERY, IMAGERY/OTHER, GEOCODE, OTHER, or UNVERIFIED. |
| `WEBSITE` | varchar | Hospital website URL. NOT AVAILABLE when missing. |
| `ZIP` | varchar | 5-digit ZIP code. |
| `ZIP4` | varchar | ZIP+4 extension. NOT AVAILABLE when missing. |
| `geometry` | varchar (WKT) | EPSG:4326 |

### hifld_ems_stations

`hifld_ems_stations(bbox => …)`: Fire and EMS stations.

```sql
SELECT * FROM hifld_ems_stations(bbox => ARRAY[-90.4, 32.2, -90.0, 32.5]) LIMIT 10
```

| Argument | Type | Default | |
| --- | --- | --- | --- |
| `bbox` | double[] |  | `ARRAY[west, south, east, north]` in EPSG:4326; everything by default |

| Column | Type | |
| --- | --- | --- |
| `ADDRESS` | varchar | address |
| `ADDRESSBUILDINGNAME` | varchar | Building name used in the station's address. |
| `ADMINTYPE` | bigint | Administrative level of the station: 0 = Unknown, 1 = Federal, 2 = Tribal, 3 = State, 4 = Regional, 5 = County, 6 = Municipal, 7 = Private. |
| `CITY` | varchar | city |
| `COMPLEX_ID` | varchar |  |
| `DATA_SECURITY` | varchar |  |
| `DISTRIBUTION_POLICY` | varchar |  |
| `FCODE` | bigint | facility code |
| `FOOT_ID` | varchar |  |
| `FTYPE` | bigint | USGS structures feature type code; 740 for every row (FCODE 74026 = Fire Station/EMS Station). |
| `GLOBALID` | varchar | Globally unique id assigned by ArcGIS. |
| `GNIS_ID` | varchar | USGS Geographic Names Information System (GNIS) feature id, when the structure has one. |
| `ISLANDMARK` | bigint |  |
| `LOADDATE` | bigint |  |
| `NAME` | varchar | name |
| `OBJECTID` | bigint | Row id assigned by ArcGIS. |
| `PERMANENT_IDENTIFIER` | varchar |  |
| `POINTLOCATIONTYPE` | bigint | Where on the facility the point is placed: 0 = Unknown, 1 = Centroid, 2 = Egress or Entrance, 3 = Turn-off location, 4 = Approximate. |
| `SHAPE` | varchar |  |
| `SOURCE_DATADESC` | varchar |  |
| `SOURCE_DATASETID` | varchar |  |
| `SOURCE_FEATUREID` | varchar |  |
| `SOURCE_ORIGINATOR` | varchar | Organization that supplied the record, e.g. U.S. Geological Survey. |
| `STATE` | varchar | State of the station address. |
| `ZIPCODE` | varchar | ZIP code of the station address. |
| `geometry` | varchar (WKT) | EPSG:4326 |

### hifld_electric_retail_territories

`hifld_electric_retail_territories(bbox => …)`: Electric retail service territories.

```sql
SELECT * FROM hifld_electric_retail_territories(bbox => ARRAY[-90.4, 32.2, -90.0, 32.5]) LIMIT 10
```

| Argument | Type | Default | |
| --- | --- | --- | --- |
| `bbox` | double[] |  | `ARRAY[west, south, east, north]` in EPSG:4326; everything by default |

| Column | Type | |
| --- | --- | --- |
| `ADDRESS` | varchar | Street address of the utility. |
| `CITY` | varchar | City of the utility's address. |
| `CNTRL_AREA` | varchar |  |
| `COUNTRY` | varchar | Country code: USA or CAN. |
| `CUSTOMERS` | double | customers |
| `HOLDING_CO` | varchar | holding company |
| `ID` | varchar |  |
| `NAICS_CODE` | varchar | NAICS industry code; 2211 (electric power generation, transmission and distribution). |
| `NAICS_DESC` | varchar | NAICS industry description matching NAICS_CODE. |
| `NAME` | varchar | utility |
| `NET_EX` | double |  |
| `NET_GEN` | double |  |
| `OBJECTID` | bigint | Row id assigned by ArcGIS. |
| `PLAN_AREA` | varchar |  |
| `PURCHASED` | double |  |
| `REGULATED` | varchar |  |
| `RETAIL_MWH` | double |  |
| `SOURCE` | varchar | Source the record's attributes were taken from (agency, document or URL). |
| `SOURCEDATE` | bigint | Date of the source data; the dataset's time period corresponds to this field. |
| `STATE` | varchar | State of the utility's address. |
| `SUMMER_CAP` | double |  |
| `SUMMR_PEAK` | double |  |
| `Shape__Area` | double | Area of the geometry in the service's spatial reference units. |
| `Shape__Length` | double | Length of the geometry in the service's spatial reference units. |
| `TELEPHONE` | varchar | Utility telephone number. NOT AVAILABLE when missing. |
| `TOTAL_MWH` | double |  |
| `TRANS_MWH` | double |  |
| `TYPE` | varchar | utility type (cooperative, investor owned, ...) |
| `VAL_DATE` | bigint | Date the record's review (validation) step took place. |
| `VAL_METHOD` | varchar | How the territory polygon was validated; OTHER for every row. |
| `WEBSITE` | varchar | Utility website URL. NOT AVAILABLE when missing. |
| `WINTER_CAP` | double |  |
| `WINTR_PEAK` | double |  |
| `WSALE_MWH` | double |  |
| `YEAR` | varchar |  |
| `ZIP` | varchar | ZIP code of the utility's address. |
| `geometry` | varchar (WKT) | EPSG:4326 |

## How it reads

Planning sends no requests: the columns are part of the extension, and wrong arguments fail there.

Range requests read the footer of a file and then its columns, at the same time and up to 4 MiB of each.
With a `bbox`, the bounds of
the geometries are read first, and pages without a row in the box are not decoded.

The Parquet reader has only what these files need: columns without lists, data pages of version 1, the encodings PLAIN and
dictionary, and zstd. Anything else is an error.

Requests are sent up to 3 times if they fail or the server answers 500, 502, 503 or 504. Events for the log of the host are
`read`, with the `rows`, and `retry`, with the `url` and the `status`.

## Build and test

`bazel build //:hifld` builds `bazel-bin/hifld.wasm`. `bazel test //...` runs the tests, rustfmt and clippy:

- `unit_test` tests the parts of the reader.
- `read_test` runs the compiled extension with `dbdcx-driver`, which answers its requests with short made-up answers
  in `tests/`.
- `hyper_test_chromium` installs the extension in Hyper and plans the functions there. It sends no requests.

### How this repository uses the SDK

The SDK is the Bazel module `dbdcx`, pinned to a commit in `MODULE.bazel`. It brings the rule `dbdcx_rust`, the crate
`dbdcx` with its Arrow crates, the test hosts and the lint tests. Bazel reads some things only from the root module, so
this repository repeats them and has to update them with the pin:

- the Rust toolchain (`MODULE.bazel`)
- `.bazelversion`, and the flags of `.bazelrc`, e.g. for the isolated crates of the SDK
- the SDK workflow commit in `.github/workflows/build.yml` and `.github/workflows/release.yml`

To change the SDK and the extension together, point Bazel to a local checkout in `.bazelrc.user`, which git ignores:

```
common --override_module=dbdcx=/absolute/path/to/dbdc-extension-sdk
```

Afterwards push the SDK, update `commit` in `MODULE.bazel` and in both workflows, and test without the override.

## License

The functions are from [duckdb-opendata](https://github.com/am2222/duckdb-opendata), which is under the
[MIT license](../LICENSE-duckdb-opendata). The data:

| Source | License | Attribution |
| --- | --- | --- |
| [hifld](https://source.coop/seerai/hifld) | Public Domain (U.S. Government work) | HIFLD Open archive (snapshot 2025-08-25, SeerAI / Source Cooperative) |
