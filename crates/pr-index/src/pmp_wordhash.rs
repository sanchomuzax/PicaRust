//! A Picasa wordhash fájljának olvasása a kézi sorrendekhez.

use std::collections::HashMap;
use std::path::Path;

const ALBUM_WORD_PREFIX: &str = "]album:";

pub(crate) fn read_wordhash(path: &Path) -> Result<HashMap<String, Vec<u32>>, String> {
    let data = std::fs::read(path).map_err(|hiba| hiba.to_string())?;
    const HEADER: usize = 20;
    const POOL_SIZE: usize = 0x10000;
    if data.len() < HEADER + POOL_SIZE + 4 {
        return Err("Csonka wordhash-fejléc vagy szótárkészlet".to_string());
    }
    let version = f32_at(&data, 0).ok_or_else(|| "Csonka wordhash-fejléc".to_string())?;
    let pool_count = u32_at(&data, 8)
        .and_then(|value| usize::try_from(value).ok())
        .ok_or_else(|| "Hibás wordhash-poolszám".to_string())?;
    let pool_size = u32_at(&data, 12)
        .and_then(|value| usize::try_from(value).ok())
        .ok_or_else(|| "Hibás wordhash-poolméret".to_string())?;
    let pool_used = u32_at(&data, 16)
        .and_then(|value| usize::try_from(value).ok())
        .ok_or_else(|| "Hibás wordhash-poolhossz".to_string())?;
    if (version - 1.6).abs() > 0.000_001
        || pool_count == 0
        || pool_size != POOL_SIZE
        || pool_used > pool_size
    {
        return Err("Érvénytelen wordhash-fejléc".to_string());
    }
    let pool_end = HEADER
        .checked_add(
            pool_count
                .checked_mul(pool_size)
                .ok_or_else(|| "Túl nagy wordhash-pool".to_string())?,
        )
        .ok_or_else(|| "Túl nagy wordhash-pool".to_string())?;
    let pool_used_total = (pool_count - 1)
        .checked_mul(pool_size)
        .and_then(|value| value.checked_add(pool_used))
        .ok_or_else(|| "Túl nagy wordhash-pool".to_string())?;
    let records_start = pool_end
        .checked_add(4)
        .ok_or_else(|| "Hibás wordhash-eltolás".to_string())?;
    let word_count = u32_at(&data, pool_end)
        .and_then(|value| usize::try_from(value).ok())
        .filter(|_| records_start <= data.len())
        .ok_or_else(|| "Csonka wordhash-szótár".to_string())?;
    let pool = data
        .get(HEADER..pool_end)
        .ok_or_else(|| "Csonka wordhash-pool".to_string())?;
    let mut offset = records_start;
    let mut lists = HashMap::new();
    for _ in 0..word_count {
        let word_offset = u32_at(&data, offset)
            .and_then(|value| usize::try_from(value).ok())
            .ok_or_else(|| "Csonka wordhash-rekord".to_string())?;
        let row_count = u32_at(&data, offset + 4)
            .and_then(|value| usize::try_from(value).ok())
            .ok_or_else(|| "Csonka wordhash-rekord".to_string())?;
        offset = offset
            .checked_add(8)
            .ok_or_else(|| "Túl nagy wordhash-rekord".to_string())?;
        if word_offset >= pool_used_total
            || (word_offset > 0 && pool.get(word_offset - 1) != Some(&0))
        {
            return Err("Érvénytelen wordhash-szóeltolás".to_string());
        }
        let pool_used = pool
            .get(..pool_used_total)
            .ok_or_else(|| "Csonka wordhash-pool".to_string())?;
        let tail = pool_used
            .get(word_offset..)
            .ok_or_else(|| "Érvénytelen wordhash-szóeltolás".to_string())?;
        let end = tail
            .iter()
            .position(|byte| *byte == 0)
            .ok_or_else(|| "Nincs lezáró nulla a wordhash-szó végén".to_string())?;
        let word = &tail[..end];
        let album_word = word.starts_with(ALBUM_WORD_PREFIX.as_bytes());
        let row_bytes = row_count
            .checked_mul(4)
            .ok_or_else(|| "Túl nagy wordhash-lista".to_string())?;
        let list_end = offset
            .checked_add(row_bytes)
            .filter(|end| *end <= data.len())
            .ok_or_else(|| "Csonka wordhash-lista".to_string())?;
        if album_word {
            if !word.is_ascii() {
                return Err("Érvénytelen albumtoken-kódolás".to_string());
            }
            let token = std::str::from_utf8(word)
                .map_err(|hiba| hiba.to_string())?
                .to_string();
            let rows = (0..row_count)
                .map(|index| {
                    u32_at(&data, offset + index * 4)
                        .ok_or_else(|| "Csonka wordhash-lista".to_string())
                })
                .collect::<Result<Vec<_>, _>>()?;
            if lists.insert(token, rows).is_some() {
                return Err("Ismétlődő wordhash-albumtoken".to_string());
            }
        }
        offset = list_end;
    }
    if offset != data.len() {
        return Err("A wordhash végén maradék adat van".to_string());
    }
    Ok(lists)
}

fn f32_at(data: &[u8], offset: usize) -> Option<f32> {
    let bytes: [u8; 4] = data.get(offset..offset + 4)?.try_into().ok()?;
    Some(f32::from_le_bytes(bytes))
}

fn u32_at(data: &[u8], offset: usize) -> Option<u32> {
    let bytes: [u8; 4] = data.get(offset..offset + 4)?.try_into().ok()?;
    Some(u32::from_le_bytes(bytes))
}
