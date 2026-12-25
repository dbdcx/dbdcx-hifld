//! Geometries as WKT, from the WKB of GeoParquet.

use dbdcx::Error;

/// Reads WKB, also with the flags of EWKB.
struct Wkb<'a> {
    bytes: &'a [u8],
    little_endian: bool,
}

/// The WKT of a WKB geometry.
pub fn from_wkb(bytes: &[u8]) -> Result<String, Error> {
    let mut reader = Wkb {
        bytes,
        little_endian: true,
    };
    let mut wkt = String::with_capacity(bytes.len() * 2);
    reader.geometry(&mut wkt, true, 0)?;
    Ok(wkt)
}

impl Wkb<'_> {
    fn take<const N: usize>(&mut self) -> Result<[u8; N], Error> {
        let (value, rest) = self.bytes.split_first_chunk().ok_or("a WKB geometry is cut off")?;
        self.bytes = rest;
        Ok(*value)
    }

    fn u32(&mut self) -> Result<u32, Error> {
        let bytes = self.take()?;
        Ok(if self.little_endian {
            u32::from_le_bytes(bytes)
        } else {
            u32::from_be_bytes(bytes)
        })
    }

    fn f64(&mut self) -> Result<f64, Error> {
        let bytes = self.take()?;
        Ok(if self.little_endian {
            f64::from_le_bytes(bytes)
        } else {
            f64::from_be_bytes(bytes)
        })
    }

    /// Writes a geometry, without its name as a part of a multi geometry.
    fn geometry(&mut self, wkt: &mut String, named: bool, depth: usize) -> Result<(), Error> {
        if depth > 16 {
            return Err(Error::new("a WKB geometry is nested too deeply"));
        }
        self.little_endian = self.take::<1>()? == [1];
        let code = self.u32()?;
        let (flags, code) = (code >> 29, code & 0x1fff_ffff);
        if flags & 1 != 0 {
            self.u32()?; // the SRID
        }
        let z = flags & 4 != 0 || matches!(code / 1000, 1 | 3);
        let m = flags & 2 != 0 || matches!(code / 1000, 2 | 3);
        let kind = code % 1000;
        let name = match kind {
            1 => "POINT",
            2 => "LINESTRING",
            3 => "POLYGON",
            4 => "MULTIPOINT",
            5 => "MULTILINESTRING",
            6 => "MULTIPOLYGON",
            7 => "GEOMETRYCOLLECTION",
            _ => return Err(Error::new(format!("the WKB type {code} is not supported"))),
        };
        if named {
            wkt.push_str(name);
            // Each part of a collection has its own
            wkt.push_str(if z && kind != 7 { " Z " } else { " " });
        }
        match kind {
            1 => {
                wkt.push('(');
                self.position(wkt, z, m)?;
                wkt.push(')');
                Ok(())
            }
            2 => self.list(wkt, |reader, wkt| reader.position(wkt, z, m)),
            3 => self.list(wkt, |reader, wkt| {
                reader.list(wkt, |reader, wkt| reader.position(wkt, z, m))
            }),
            _ => self.list(wkt, |reader, wkt| reader.geometry(wkt, kind == 7, depth + 1)),
        }
    }

    fn position(&mut self, wkt: &mut String, z: bool, m: bool) -> Result<(), Error> {
        let (x, y) = (self.f64()?, self.f64()?);
        wkt.push_str(&format!("{x} {y}"));
        if z {
            wkt.push_str(&format!(" {}", self.f64()?));
        }
        if m {
            self.f64()?;
        }
        Ok(())
    }

    fn list(
        &mut self,
        wkt: &mut String,
        mut item: impl FnMut(&mut Self, &mut String) -> Result<(), Error>,
    ) -> Result<(), Error> {
        let count = self.u32()?;
        if count == 0 {
            wkt.push_str("EMPTY");
            return Ok(());
        }
        for index in 0..count {
            wkt.push_str(if index == 0 { "(" } else { ", " });
            item(self, wkt)?;
        }
        wkt.push(')');
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wkb(code: u32, body: &[&[u8]]) -> Vec<u8> {
        [&[1], &code.to_le_bytes()[..], &body.concat()].concat()
    }

    fn doubles(values: &[f64]) -> Vec<u8> {
        values.iter().flat_map(|value| value.to_le_bytes()).collect()
    }

    #[test]
    fn wkb_becomes_wkt() {
        let count = |count: u32| count.to_le_bytes();
        let point = wkb(1, &[&doubles(&[1.5, -2.0])]);
        assert_eq!(from_wkb(&point).unwrap(), "POINT (1.5 -2)");
        assert_eq!(
            from_wkb(&wkb(1001, &[&doubles(&[1.0, 2.0, 3.0])])).unwrap(),
            "POINT Z (1 2 3)"
        );
        let ewkb = wkb(0xE000_0001, &[&count(4326), &doubles(&[1.0, 2.0, 3.0, 4.0])]);
        assert_eq!(from_wkb(&ewkb).unwrap(), "POINT Z (1 2 3)");
        let polygon = wkb(3, &[&count(1), &count(3), &doubles(&[0.0, 0.0, 1.0, 0.0, 0.0, 0.0])]);
        assert_eq!(from_wkb(&polygon).unwrap(), "POLYGON ((0 0, 1 0, 0 0))");
        let multi = wkb(6, &[&count(2), &polygon, &polygon]);
        assert_eq!(
            from_wkb(&multi).unwrap(),
            "MULTIPOLYGON (((0 0, 1 0, 0 0)), ((0 0, 1 0, 0 0)))"
        );
        assert_eq!(
            from_wkb(&wkb(7, &[&count(1), &point])).unwrap(),
            "GEOMETRYCOLLECTION (POINT (1.5 -2))"
        );
        assert_eq!(from_wkb(&wkb(2, &[&count(0)])).unwrap(), "LINESTRING EMPTY");
        assert!(from_wkb(&point[..12]).is_err());
    }
}
