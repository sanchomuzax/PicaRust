//! A megőrzött eredetik és sorszámozott pillanatképek ütközéskezelése (#302).
//!
//! A `UtSzabaly::Windows` alatti kis- és nagybetű-érzéketlen foglaltsági
//! szabályt a PicasaPy kódja (`originals_names.py`, `exists()`) alapján
//! modelleztük, mert Linuxon a Windows-fájlrendszer nem mérhető.

use std::collections::HashSet;

use super::ut::{fajlnev_kulcs, UtSzabaly};

/// A PicasaPy által ismert két eredeti-mappanév.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum EredetiMappaFajta {
    /// A régi, látható `Originals` mappa.
    Originals,
    /// A rejtett `.picasaoriginals` mappa.
    PicasaOriginals,
}

/// Egy forráskép saját kísérőfájlja (megőrzött eredeti vagy pillanatkép).
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub enum KiseroFajl {
    /// Megőrzött eredeti fájl (`<eredeti_mappa>/<kepnev>`).
    Eredeti {
        /// Melyik eredeti-mappában van.
        mappa: EredetiMappaFajta,
    },
    /// Sorszámozott pillanatkép (`<torzs>.<sorszam><kiterjesztes>`).
    Pillanatkep {
        /// Melyik eredeti-mappában van.
        mappa: EredetiMappaFajta,
        /// Igaz, ha a `.picasapy-snapshots` alkönyvtárban van; hamis, ha a közös mappában.
        uj_helyen: bool,
        /// A sorszám szó szerinti szövege (pl. `"1"`, `"01"`).
        sorszam: String,
    },
}

/// Egy mappa `Originals` és `.picasaoriginals` almappáiban lévő fájlnevek.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct EredetiMappaAllapot {
    /// Fájlnevek az `Originals/` alatt.
    pub originals_nevek: Vec<String>,
    /// Fájlnevek az `Originals/.picasapy-snapshots/` alatt.
    pub originals_pillanatkepek: Vec<String>,
    /// Fájlnevek a `.picasaoriginals/` alatt.
    pub picasaoriginals_nevek: Vec<String>,
    /// Fájlnevek a `.picasaoriginals/.picasapy-snapshots/` alatt.
    pub picasaoriginals_pillanatkepek: Vec<String>,
}

impl EredetiMappaAllapot {
    /// Relatív útvonal (pl. `".picasaoriginals/a.jpg"` vagy `"Originals/.picasapy-snapshots/a.1.jpg"`)
    /// felvétele a megfelelő belső listába.
    pub fn hozzaad_relativ(&mut self, relativ_ut: &str) {
        if let Some(nev) = relativ_ut.strip_prefix("Originals/.picasapy-snapshots/") {
            self.originals_pillanatkepek.push(nev.to_owned());
        } else if let Some(nev) = relativ_ut.strip_prefix("Originals/") {
            self.originals_nevek.push(nev.to_owned());
        } else if let Some(nev) = relativ_ut.strip_prefix(".picasaoriginals/.picasapy-snapshots/") {
            self.picasaoriginals_pillanatkepek.push(nev.to_owned());
        } else if let Some(nev) = relativ_ut.strip_prefix(".picasaoriginals/") {
            self.picasaoriginals_nevek.push(nev.to_owned());
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct EredetiHalmaz {
    szabaly: UtSzabaly,
    originals_nevek: HashSet<String>,
    originals_pillanatkepek: HashSet<String>,
    picasaoriginals_nevek: HashSet<String>,
    picasaoriginals_pillanatkepek: HashSet<String>,
}

impl EredetiHalmaz {
    pub(crate) fn from_allapot(allapot: &EredetiMappaAllapot, szabaly: UtSzabaly) -> Self {
        let kulcsok = |lista: &[String]| -> HashSet<String> {
            lista
                .iter()
                .map(|nev| fajlnev_kulcs(nev, szabaly))
                .collect()
        };
        Self {
            szabaly,
            originals_nevek: kulcsok(&allapot.originals_nevek),
            originals_pillanatkepek: kulcsok(&allapot.originals_pillanatkepek),
            picasaoriginals_nevek: kulcsok(&allapot.picasaoriginals_nevek),
            picasaoriginals_pillanatkepek: kulcsok(&allapot.picasaoriginals_pillanatkepek),
        }
    }

    fn cel_halmaz_mut(
        &mut self,
        mappa: EredetiMappaFajta,
        uj_helyen: bool,
    ) -> &mut HashSet<String> {
        match (mappa, uj_helyen) {
            (EredetiMappaFajta::Originals, false) => &mut self.originals_nevek,
            (EredetiMappaFajta::Originals, true) => &mut self.originals_pillanatkepek,
            (EredetiMappaFajta::PicasaOriginals, false) => &mut self.picasaoriginals_nevek,
            (EredetiMappaFajta::PicasaOriginals, true) => &mut self.picasaoriginals_pillanatkepek,
        }
    }

    pub(crate) fn hozzaad_kiserok(&mut self, fajlnev: &str, kiserok: &[KiseroFajl]) {
        let szabaly = self.szabaly;
        for kisero in kiserok {
            let (mappa, uj_helyen, cel_nev) = kisero_celnev(fajlnev, kisero);
            self.cel_halmaz_mut(mappa, uj_helyen)
                .insert(fajlnev_kulcs(&cel_nev, szabaly));
        }
    }

    pub(crate) fn eltavolit_kiserok(&mut self, fajlnev: &str, kiserok: &[KiseroFajl]) {
        let szabaly = self.szabaly;
        for kisero in kiserok {
            let (mappa, uj_helyen, cel_nev) = kisero_celnev(fajlnev, kisero);
            self.cel_halmaz_mut(mappa, uj_helyen)
                .remove(&fajlnev_kulcs(&cel_nev, szabaly));
        }
    }
}

fn kisero_celnev(kep_fajlnev: &str, kisero: &KiseroFajl) -> (EredetiMappaFajta, bool, String) {
    match kisero {
        KiseroFajl::Eredeti { mappa } => (*mappa, false, kep_fajlnev.to_owned()),
        KiseroFajl::Pillanatkep {
            mappa,
            uj_helyen,
            sorszam,
        } => {
            let (torzs, kit) = nev_bontas(kep_fajlnev);
            (*mappa, *uj_helyen, format!("{torzs}.{sorszam}{kit}"))
        }
    }
}

/// A Python `pathlib.PurePath.stem` / `suffix` szabályával egyező névbontás.
pub(crate) fn nev_bontas(fajlnev: &str) -> (&str, &str) {
    match fajlnev.rfind('.') {
        Some(pont) if pont > 0 && pont + 1 < fajlnev.len() => (&fajlnev[..pont], &fajlnev[pont..]),
        _ => (fajlnev, ""),
    }
}

/// A Unicode `Nd` (tizedesjegy) kategória 0 jegyei, a Unicode 15.0.0 szerint (a mérő
/// Pythonjáé). Minden jegysor 0-tól 9-ig folytonos.
const NULLA_JEGYEK: [u32; 68] = [
    0x0030, 0x0660, 0x06F0, 0x07C0, 0x0966, 0x09E6, 0x0A66, 0x0AE6, 0x0B66, 0x0BE6, 0x0C66, 0x0CE6,
    0x0D66, 0x0DE6, 0x0E50, 0x0ED0, 0x0F20, 0x1040, 0x1090, 0x17E0, 0x1810, 0x1946, 0x19D0, 0x1A80,
    0x1A90, 0x1B50, 0x1BB0, 0x1C40, 0x1C50, 0xA620, 0xA8D0, 0xA900, 0xA9D0, 0xA9F0, 0xAA50, 0xABF0,
    0xFF10, 0x104A0, 0x10D30, 0x11066, 0x110F0, 0x11136, 0x111D0, 0x112F0, 0x11450, 0x114D0,
    0x11650, 0x116C0, 0x11730, 0x118E0, 0x11950, 0x11C50, 0x11D50, 0x11DA0, 0x11F50, 0x16A60,
    0x16AC0, 0x16B50, 0x1D7CE, 0x1D7D8, 0x1D7E2, 0x1D7EC, 0x1D7F6, 0x1E140, 0x1E2F0, 0x1E4F0,
    0x1E950, 0x1FBF0,
];

/// A Python `str.isdecimal()` egy karakterre. A `std` erre nem ad pontos próbát: a
/// `char::is_numeric` az `Nl` és `No` jeleket is elfogadja, ezért kell a tábla.
pub(crate) fn tizedes_szamjegy(jel: char) -> bool {
    let kod = u32::from(jel);
    let hely = NULLA_JEGYEK.partition_point(|&nulla| nulla <= kod);
    hely > 0 && kod - NULLA_JEGYEK[hely - 1] < 10
}

fn van_pillanatkep_talalat(
    torzs: &str,
    kit: &str,
    konyvtar: &HashSet<String>,
    gazda_szures: Option<&HashSet<String>>,
) -> bool {
    let elotag = format!("{torzs}.");
    for nev in konyvtar {
        if !nev.starts_with(&elotag) || !nev.ends_with(kit) {
            continue;
        }
        if nev.len() <= elotag.len() + kit.len() {
            continue;
        }
        let kozepe = &nev[elotag.len()..nev.len() - kit.len()];
        if !kozepe.chars().all(tizedes_szamjegy) {
            continue;
        }
        if let Some(gazdak) = gazda_szures {
            if gazdak.contains(nev) {
                continue;
            }
        }
        return true;
    }
    false
}

/// A PicasaPy `originals_slot_free` szabálya szerint ellenőrzi, szabad-e a cél-/forráshely.
/// A `mappanevek` halmaz elemei már a `eredetik.szabaly` szerinti fájlnévkulcsok.
pub(crate) fn eredeti_hely_szabad(
    fajlnev: &str,
    mappanevek: &HashSet<String>,
    eredetik: &EredetiHalmaz,
    kiseros: bool,
) -> bool {
    let kulcs = fajlnev_kulcs(fajlnev, eredetik.szabaly);
    let (torzs, kit) = nev_bontas(&kulcs);
    let gazda_szures = (!kiseros).then_some(mappanevek);
    let helyek = [
        (&eredetik.originals_nevek, &eredetik.originals_pillanatkepek),
        (
            &eredetik.picasaoriginals_nevek,
            &eredetik.picasaoriginals_pillanatkepek,
        ),
    ];
    for (kozos, pillanatkepek) in helyek {
        if kozos.contains(&kulcs) {
            return false;
        }
        if van_pillanatkep_talalat(torzs, kit, pillanatkepek, None) {
            return false;
        }
        if van_pillanatkep_talalat(torzs, kit, kozos, gazda_szures) {
            return false;
        }
    }
    true
}
