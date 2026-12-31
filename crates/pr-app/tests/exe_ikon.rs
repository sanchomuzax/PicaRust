//! A kész `picarust.exe` ikonja (#1147): a program saját erőforrásaiból kiolvasott képek bájtra,
//! tehát képpontra is az `assets/logo/picarust.ico` képei. Alapból a próbához fordított programot
//! nézi, a `PICARUST_IKON_EXE` változóval a csomagba kerülőt.
#![cfg(windows)]

#[path = "../ikon_eroforras.rs"]
mod ikon_eroforras;

const ICO: &[u8] = include_bytes!("../../../assets/logo/picarust.ico");

fn u16_itt(adat: &[u8], hely: usize) -> Option<usize> {
    let bajtok = adat.get(hely..hely + 2)?;
    Some(usize::from(u16::from_le_bytes([bajtok[0], bajtok[1]])))
}

fn u32_itt(adat: &[u8], hely: usize) -> Option<usize> {
    let bajtok = adat.get(hely..hely + 4)?;
    Some(u32::from_le_bytes([bajtok[0], bajtok[1], bajtok[2], bajtok[3]]) as usize)
}

/// Az erőforrás-szakasz: a fájlban elfoglalt hely és a betöltött cím.
struct Eroforrasok<'a> {
    exe: &'a [u8],
    fajlban: usize,
    cim: usize,
}

impl<'a> Eroforrasok<'a> {
    fn megkeres(exe: &'a [u8]) -> Option<Self> {
        let pe = u32_itt(exe, 0x3C)?;
        let (szakaszok, fejlec) = (u16_itt(exe, pe + 6)?, u16_itt(exe, pe + 20)?);
        (0..szakaszok).find_map(|i| {
            let hely = pe + 24 + fejlec + 40 * i;
            (exe.get(hely..hely + 5)? == b".rsrc").then_some(())?;
            Some(Self {
                exe,
                fajlban: u32_itt(exe, hely + 20)?,
                cim: u32_itt(exe, hely + 12)?,
            })
        })
    }

    /// Egy könyvtár bejegyzései: azonosító és a mutató a szakaszon belül.
    fn bejegyzesek(&self, konyvtar: usize) -> Option<Vec<(usize, usize)>> {
        let hely = self.fajlban + konyvtar;
        let db = u16_itt(self.exe, hely + 12)? + u16_itt(self.exe, hely + 14)?;
        (0..db)
            .map(|i| {
                let bejegyzes = hely + 16 + 8 * i;
                let mutato = u32_itt(self.exe, bejegyzes + 4)? & 0x7FFF_FFFF;
                Some((u32_itt(self.exe, bejegyzes)?, mutato))
            })
            .collect()
    }

    /// A típus tételei: azonosító és adat (az első nyelven).
    fn tetelek(&self, tipus: usize) -> Option<Vec<(usize, &'a [u8])>> {
        let (_, konyvtar) = *self.bejegyzesek(0)?.iter().find(|(id, _)| *id == tipus)?;
        self.bejegyzesek(konyvtar)?
            .into_iter()
            .map(|(id, nyelvek)| {
                let (_, leiro) = *self.bejegyzesek(nyelvek)?.first()?;
                let hely = self.fajlban + leiro;
                let kezdet = self.fajlban + u32_itt(self.exe, hely)? - self.cim;
                let hossz = u32_itt(self.exe, hely + 4)?;
                Some((id, self.exe.get(kezdet..kezdet + hossz)?))
            })
            .collect()
    }
}

#[test]
fn a_futtathato_fajl_ikonja_keppontra_a_forrase_1147() -> Result<(), String> {
    let ut = std::env::var("PICARUST_IKON_EXE")
        .unwrap_or_else(|_| env!("CARGO_BIN_EXE_picarust").to_owned());
    let exe = std::fs::read(&ut).map_err(|hiba| format!("{ut}: {hiba}"))?;
    let eroforrasok = Eroforrasok::megkeres(&exe).ok_or("nincs erőforrás-szakasz")?;
    let csoportok = eroforrasok.tetelek(14).ok_or("nincs ikoncsoport")?;
    assert_eq!(csoportok.len(), 1, "egyetlen ikoncsoport");
    let kepek = eroforrasok.tetelek(3).ok_or("nincs ikonkép")?;
    let vart = ikon_eroforras::ikonkepek(ICO)?;
    assert_eq!(kepek.len(), vart.len());
    // a forrás képei a szokásos méretek, a 256 képpontos fejlécben nulla áll
    let meretek: Vec<usize> = vart
        .iter()
        .map(|kep| match kep.fejlec.first() {
            Some(0) => 256,
            Some(ertek) => usize::from(*ertek),
            None => 0,
        })
        .collect();
    assert_eq!(meretek, vec![16, 24, 32, 48, 256], "a forrás méretei");

    // a program ezzel az azonosítóval kéri az ablak ikonját, és a csoport a beépített alak
    let (azonosito, csoport) = csoportok[0];
    assert_eq!(azonosito, usize::from(ikon_eroforras::IKONCSOPORT));
    let res = ikon_eroforras::res_fajl(ICO)?;
    assert!(res.windows(csoport.len()).any(|resz| resz == csoport));
    for (i, kep) in vart.iter().enumerate() {
        let hely = 6 + 14 * i;
        assert_eq!(
            csoport.get(hely..hely + 12),
            Some(kep.fejlec),
            "{i}. bejegyzés"
        );
        let id = u16_itt(csoport, hely + 12).ok_or("csonka csoport")?;
        let talalt = kepek.iter().find(|(azonosito, _)| *azonosito == id);
        assert!(
            talalt.is_some_and(|(_, adat)| *adat == kep.kep),
            "a(z) {i}. kép eltér a forrástól"
        );
    }
    println!("ikon rendben: {ut}, {} kép", vart.len());
    Ok(())
}
