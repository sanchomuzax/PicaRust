//! A Picasa PMP oszlopfájljának olvasása.
//!
//! A 20 bájtos little-endian fejlécet és a rekordtípusokat a PicasaPy
//! `pmp_column.py` olvasójának futtatott példáihoz igazítja.

use std::fmt;
use std::path::Path;

const MAGIC: u32 = 0x3fcccccd;
const CONST_1332: u16 = 0x1332;
const CONST_2: u32 = 2;
const FEJLEC_HOSSZ: usize = 20;

/// A Picasa oszlopban tárolható PMP értékek.
#[derive(Clone, Debug, PartialEq)]
pub enum PmpValue {
    Szoveg(String),
    U32(u32),
    I32(i32),
    Double(f64),
    I8(i8),
    U64(u64),
    U16(u16),
}

/// Egy beolvasott PMP oszlop.
#[derive(Clone, Debug, PartialEq)]
pub struct PmpColumn {
    pub field_type: u16,
    pub values: Vec<PmpValue>,
}

/// Hibás PMP fejléc vagy rekord.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PmpFormatError(String);

impl fmt::Display for PmpFormatError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for PmpFormatError {}

/// Beolvassa a PMP oszlopot, és ha ismert, ellenőrzi a mért oszloptípust.
pub fn read_pmp_column(path: &Path, oszlop: Option<&str>) -> Result<PmpColumn, PmpFormatError> {
    let data = std::fs::read(path).map_err(|hiba| PmpFormatError(hiba.to_string()))?;
    if data.len() < FEJLEC_HOSSZ {
        return Err(PmpFormatError(format!(
            "A PMP fejléc túl rövid: {}",
            path.display()
        )));
    }
    let magic = u32_at(&data, 0)?;
    let field_type = u16_at(&data, 4)?;
    let const_a = u16_at(&data, 6)?;
    let const_2 = u32_at(&data, 8)?;
    let field_type_repeat = u16_at(&data, 12)?;
    let const_b = u16_at(&data, 14)?;
    let count = usize::try_from(u32_at(&data, 16)?)
        .map_err(|_| PmpFormatError("A PMP rekordok száma túl nagy".to_string()))?;

    if magic != MAGIC {
        return Err(PmpFormatError(format!(
            "Érvénytelen PMP magic ({magic:#x}): {}",
            path.display()
        )));
    }
    if field_type != field_type_repeat {
        return Err(PmpFormatError(format!(
            "A két PMP mezőtípus nem egyezik ({field_type:#x} != {field_type_repeat:#x}): {}",
            path.display()
        )));
    }
    if const_a != CONST_1332 || const_b != CONST_1332 || const_2 != CONST_2 {
        return Err(PmpFormatError(format!(
            "Váratlan PMP fejléc-konstans: {}",
            path.display()
        )));
    }
    ellenoriz_oszlop_tipust(oszlop, field_type, path)?;
    let values = read_records(&data, field_type, count, path)?;
    Ok(PmpColumn { field_type, values })
}

fn ellenoriz_oszlop_tipust(
    oszlop: Option<&str>,
    talalt: u16,
    path: &Path,
) -> Result<(), PmpFormatError> {
    let elvart = match oszlop {
        Some("caption" | "rotate" | "filters" | "deferredface" | "deferredregion" | "geoview") => {
            Some(0x00)
        }
        Some("tags") => Some(0x06),
        Some("crop64") => Some(0x04),
        Some("lat" | "long") => Some(0x02),
        Some("star") | None | Some(_) => None,
    };
    if elvart.is_some_and(|elvart| elvart != talalt) {
        return Err(PmpFormatError(format!(
            "A(z) {} PMP oszlop típusa eltér a mérttől: elvárt {:#04x}, kapott {talalt:#04x} ({})",
            oszlop.unwrap_or_default(),
            elvart.unwrap_or_default(),
            path.display()
        )));
    }
    Ok(())
}

fn read_records(
    data: &[u8],
    field_type: u16,
    count: usize,
    path: &Path,
) -> Result<Vec<PmpValue>, PmpFormatError> {
    if matches!(field_type, 0x00 | 0x06) {
        return read_strings(data, count, path);
    }
    let width = match field_type {
        0x01 | 0x07 => 4_usize,
        0x02 | 0x04 => 8,
        0x03 => 1,
        0x05 => 2,
        _ => {
            return Err(PmpFormatError(format!(
                "Ismeretlen PMP típuskód ({field_type:#x}): {}",
                path.display()
            )))
        }
    };
    let body_len = width
        .checked_mul(count)
        .ok_or_else(|| PmpFormatError("Túl nagy PMP rekordtömb".to_string()))?;
    let end = FEJLEC_HOSSZ
        .checked_add(body_len)
        .ok_or_else(|| PmpFormatError("Túl nagy PMP rekordtömb".to_string()))?;
    let body = data
        .get(FEJLEC_HOSSZ..end)
        .ok_or_else(|| PmpFormatError(format!("Csonka PMP rekordadat: {}", path.display())))?;
    let mut values = Vec::new();
    values
        .try_reserve_exact(count)
        .map_err(|_| PmpFormatError("A PMP rekordtömb nem foglalható le".to_string()))?;
    for record in body.chunks_exact(width) {
        values.push(match field_type {
            0x01 => PmpValue::U32(u32::from_le_bytes(as_array(record)?)),
            0x07 => PmpValue::I32(i32::from_le_bytes(as_array(record)?)),
            0x02 => PmpValue::Double(f64::from_le_bytes(as_array(record)?)),
            0x03 => PmpValue::I8(i8::from_le_bytes(as_array(record)?)),
            0x04 => PmpValue::U64(u64::from_le_bytes(as_array(record)?)),
            0x05 => PmpValue::U16(u16::from_le_bytes(as_array(record)?)),
            _ => {
                return Err(PmpFormatError(format!(
                    "Ismeretlen PMP típuskód ({field_type:#x}): {}",
                    path.display()
                )))
            }
        });
    }
    Ok(values)
}

fn read_strings(data: &[u8], count: usize, path: &Path) -> Result<Vec<PmpValue>, PmpFormatError> {
    let mut values = Vec::new();
    values
        .try_reserve_exact(count)
        .map_err(|_| PmpFormatError("A PMP rekordtömb nem foglalható le".to_string()))?;
    let mut offset = FEJLEC_HOSSZ;
    for _ in 0..count {
        let remaining = data.get(offset..).ok_or_else(|| {
            PmpFormatError(format!("Hiányzó PMP sztringrekord: {}", path.display()))
        })?;
        let length = remaining
            .iter()
            .position(|byte| *byte == 0)
            .ok_or_else(|| {
                PmpFormatError(format!("Hiányzó PMP sztringlezáró: {}", path.display()))
            })?;
        let value = crate::pmp_utf8::decode_with_warning(
            &remaining[..length],
            path,
            crate::pmp_utf8::Utf8HibaTipus::PmpErtek,
            |figyelmeztetes| eprintln!("{figyelmeztetes}"),
        );
        values.push(PmpValue::Szoveg(value));
        offset = offset
            .checked_add(length + 1)
            .ok_or_else(|| PmpFormatError("Túl nagy PMP sztringoszlop".to_string()))?;
    }
    Ok(values)
}

fn as_array<const N: usize>(data: &[u8]) -> Result<[u8; N], PmpFormatError> {
    data.try_into()
        .map_err(|_| PmpFormatError("Csonka PMP rekord".to_string()))
}

fn u16_at(data: &[u8], offset: usize) -> Result<u16, PmpFormatError> {
    let bytes = data
        .get(offset..offset + 2)
        .ok_or_else(|| PmpFormatError("Csonka PMP fejléc".to_string()))?;
    Ok(u16::from_le_bytes(as_array(bytes)?))
}

fn u32_at(data: &[u8], offset: usize) -> Result<u32, PmpFormatError> {
    let bytes = data
        .get(offset..offset + 4)
        .ok_or_else(|| PmpFormatError("Csonka PMP fejléc".to_string()))?;
    Ok(u32::from_le_bytes(as_array(bytes)?))
}
