//! A Windows-ikon beépítése a futtatható fájlba (#1147), külső csomag nélkül.
//!
//! A `.ico` képeiből lefordított erőforrásfájl (`.res`) készül, amelyet a Microsoft szerkesztője
//! közvetlenül elfogad. A képek bájtjai változatlanok, így a programból kiolvasott ikon
//! képpontra a forrás rajza. A `build.rs` és a próba is ezt a fájlt használja.

/// Egy ikonkép az `.ico` fájlból: a könyvtári bejegyzése és a képe.
pub struct Ikonkep<'a> {
    /// Szélesség, magasság, színszám, fenntartott, síkok, színmélység, bájtszám (12 bájt).
    pub fejlec: &'a [u8],
    pub kep: &'a [u8],
}

const TIPUS_IKON: u16 = 3;
const TIPUS_IKONCSOPORT: u16 = 14;
/// A program egyetlen ikoncsoportja: a Windows a legkisebb azonosítójút mutatja.
pub const IKONCSOPORT: u16 = 1;

fn u16_itt(adat: &[u8], hely: usize) -> Option<u16> {
    let bajtok = adat.get(hely..hely + 2)?;
    Some(u16::from_le_bytes([bajtok[0], bajtok[1]]))
}

fn u32_itt(adat: &[u8], hely: usize) -> Option<u32> {
    let bajtok = adat.get(hely..hely + 4)?;
    Some(u32::from_le_bytes([
        bajtok[0], bajtok[1], bajtok[2], bajtok[3],
    ]))
}

/// Az `.ico` képei, a fájl sorrendjében.
pub fn ikonkepek(ico: &[u8]) -> Result<Vec<Ikonkep<'_>>, String> {
    let hibas = || "hibás vagy csonka .ico fájl".to_owned();
    if u16_itt(ico, 0) != Some(0) || u16_itt(ico, 2) != Some(1) {
        return Err(hibas());
    }
    let db = usize::from(u16_itt(ico, 4).ok_or_else(hibas)?);
    if db == 0 {
        return Err(hibas());
    }
    (0..db)
        .map(|i| {
            let hely = 6 + 16 * i;
            let fejlec = ico.get(hely..hely + 12)?;
            let hossz = u32_itt(ico, hely + 8)? as usize;
            let kezdet = u32_itt(ico, hely + 12)? as usize;
            let kep = ico.get(kezdet..kezdet.checked_add(hossz)?)?;
            Some(Ikonkep { fejlec, kep })
        })
        .collect::<Option<Vec<_>>>()
        .ok_or_else(hibas)
}

/// Egy erőforrás a `.res` fájlban: 32 bájtos fejléc, adat, igazítás négy bájtra.
fn eroforras(ki: &mut Vec<u8>, tipus: u16, azonosito: u16, jelzok: u16, adat: &[u8]) {
    ki.extend((adat.len() as u32).to_le_bytes());
    ki.extend(32_u32.to_le_bytes());
    for sorszam in [tipus, azonosito] {
        ki.extend(0xFFFF_u16.to_le_bytes());
        ki.extend(sorszam.to_le_bytes());
    }
    ki.extend(0_u32.to_le_bytes()); // adatváltozat
    ki.extend(jelzok.to_le_bytes());
    ki.extend(0_u16.to_le_bytes()); // nyelvfüggetlen
    ki.extend([0; 8]); // változat, jellemzők
    ki.extend(adat);
    ki.resize(ki.len().next_multiple_of(4), 0);
}

/// Az `.ico` fájlból lefordított erőforrásfájl.
pub fn res_fajl(ico: &[u8]) -> Result<Vec<u8>, String> {
    let kepek = ikonkepek(ico)?;
    let mut ki = Vec::with_capacity(ico.len() + 1024);
    eroforras(&mut ki, 0, 0, 0, &[]); // a 32 bites alak kötelező üres első tétele
    let mut csoport = Vec::new();
    for ertek in [0, 1, kepek.len() as u16] {
        csoport.extend(ertek.to_le_bytes());
    }
    for (sorszam, ikonkep) in (1_u16..).zip(&kepek) {
        eroforras(&mut ki, TIPUS_IKON, sorszam, 0x1010, ikonkep.kep);
        csoport.extend(ikonkep.fejlec);
        csoport.extend(sorszam.to_le_bytes());
    }
    eroforras(&mut ki, TIPUS_IKONCSOPORT, IKONCSOPORT, 0x1030, &csoport);
    Ok(ki)
}
