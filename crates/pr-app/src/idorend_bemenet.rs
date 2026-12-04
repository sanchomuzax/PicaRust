//! Az Időrend `+0x148` bemeneti sorrendje és a `38.2.190 §2` előszűrése (#313).
//!
//! A mérce a `docs/specs/picasa-idorend-viselkedes.md` 22. sora és a
//! `docs/specs/picasa-idorend-bemutato-kutatas.md` `38.2.190` és `38.2.210 §4` szakasza;
//! ahol a spec hallgat, a PicasaPy `TimelineController` gyűjteményépítése.

use std::cmp::Ordering;

use crate::albumlista::{AlbumLista, AlbumSor, AlbumSorTipus};
use crate::idorend::{IdorendDatum, IdorendForras};
use crate::mappafa::{Sor as MappafaSor, SorFajta};
use crate::tipusok::Mappa;

/// Egy sor dátuma és kategórianeve a hívó modelljéből.
pub type IdorendSorAdat = (Option<IdorendDatum>, Option<String>);

/// Az albumsor besorolása az eredeti `+0x148` összehasonlításában (`38.2.210 §4`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlbumBesorolas {
    Virtualis,
    FelhasznaloiAlbum,
    ArcAlbum,
}

/// Egy mappasor Időrendhez szükséges adatai a `mappafa` vagy a bejáró modelljéből.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdorendMappaBemenet {
    pub azonosito: String,
    pub nev: String,
    pub datum: Option<IdorendDatum>,
    pub foto_db: usize,
    pub kategoria: Option<String>,
    pub prioritas: Option<u8>,
    pub gyoker: bool,
}

impl IdorendMappaBemenet {
    /// Mappabemenetet hoz létre közvetlen adatokból.
    pub fn uj(
        azonosito: impl Into<String>,
        nev: impl Into<String>,
        datum: Option<IdorendDatum>,
        foto_db: usize,
        kategoria: Option<String>,
    ) -> Self {
        Self {
            azonosito: azonosito.into(),
            nev: nev.into(),
            datum,
            foto_db,
            kategoria,
            prioritas: None,
            gyoker: false,
        }
    }

    /// A `mappafa` egy lapított sorából állítja elő a mappabemenetet.
    pub fn mappafa_sorbol(
        sor: &MappafaSor,
        datum: Option<IdorendDatum>,
        kategoria: Option<String>,
    ) -> Self {
        Self {
            azonosito: format!("folder:{}", sor.path()),
            nev: sor.name().to_owned(),
            datum,
            foto_db: usize::try_from(sor.own()).unwrap_or(usize::MAX),
            kategoria,
            prioritas: None,
            gyoker: sor.kind() == SorFajta::Gyoker,
        }
    }

    /// A képtárbejáró egy mappájából állítja elő a mappabemenetet.
    pub fn mappabol(mappa: &Mappa, datum: Option<IdorendDatum>, kategoria: Option<String>) -> Self {
        Self {
            azonosito: format!("folder:{}", mappa.ut.to_string_lossy()),
            nev: mappa.nev.clone(),
            datum,
            foto_db: mappa.fotok.len(),
            kategoria,
            prioritas: None,
            gyoker: false,
        }
    }

    /// Felülírja a kategória alapértelmezett `catpri` prioritását.
    pub fn prioritassal(mut self, prioritas: u8) -> Self {
        self.prioritas = Some(prioritas);
        self
    }
}

/// Egy album-, virtuálisalbum- vagy arcalbumsor Időrendhez szükséges adatai.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdorendAlbumBemenet {
    pub azonosito: String,
    pub nev: Option<String>,
    pub besorolas: AlbumBesorolas,
    pub datum: Option<IdorendDatum>,
    pub foto_db: usize,
    pub kategoria: Option<String>,
    pub prioritas: Option<u8>,
}

impl IdorendAlbumBemenet {
    /// Az `albumlista` egy sorából készít bemenetet.
    pub fn album_sorbol(
        sor: &AlbumSor,
        datum: Option<IdorendDatum>,
        kategoria: Option<String>,
    ) -> Self {
        let besorolas = match sor.tipus() {
            AlbumSorTipus::LegutobbFrissitett | AlbumSorTipus::Csillagozott => {
                AlbumBesorolas::Virtualis
            }
            AlbumSorTipus::Felhasznaloi if sor.token().starts_with("]facealbum:") => {
                AlbumBesorolas::ArcAlbum
            }
            AlbumSorTipus::Felhasznaloi => AlbumBesorolas::FelhasznaloiAlbum,
        };
        Self {
            azonosito: format!("album:{}", sor.token()),
            nev: sor.nev().map(str::to_owned),
            besorolas,
            datum,
            foto_db: sor.kepszam(),
            kategoria,
            prioritas: None,
        }
    }

    /// Virtuális album bemenet (`]updated`, `]star`, `]screensaver`).
    pub fn virtualis(
        azonosito: impl Into<String>,
        nev: Option<String>,
        datum: Option<IdorendDatum>,
        foto_db: usize,
        kategoria: Option<String>,
    ) -> Self {
        Self {
            azonosito: azonosito.into(),
            nev,
            besorolas: AlbumBesorolas::Virtualis,
            datum,
            foto_db,
            kategoria,
            prioritas: None,
        }
    }

    /// Felhasználói album bemenet (`]album:...`).
    pub fn felhasznaloi(
        azonosito: impl Into<String>,
        nev: Option<String>,
        datum: Option<IdorendDatum>,
        foto_db: usize,
        kategoria: Option<String>,
    ) -> Self {
        Self {
            azonosito: azonosito.into(),
            nev,
            besorolas: AlbumBesorolas::FelhasznaloiAlbum,
            datum,
            foto_db,
            kategoria,
            prioritas: None,
        }
    }

    /// Arcalbum bemenet (`]facealbum:...`).
    pub fn arc_album(
        azonosito: impl Into<String>,
        nev: Option<String>,
        datum: Option<IdorendDatum>,
        foto_db: usize,
        kategoria: Option<String>,
    ) -> Self {
        Self {
            azonosito: azonosito.into(),
            nev,
            besorolas: AlbumBesorolas::ArcAlbum,
            datum,
            foto_db,
            kategoria,
            prioritas: None,
        }
    }

    /// Felülírja a kategória alapértelmezett `catpri` prioritását.
    pub fn prioritassal(mut self, prioritas: u8) -> Self {
        self.prioritas = Some(prioritas);
        self
    }
}

/// A `mappafa` lapított soraiból készít mappabemeneteket.
pub fn mappafabol(
    sorok: &[MappafaSor],
    mut adat: impl FnMut(&MappafaSor) -> IdorendSorAdat,
) -> Vec<IdorendMappaBemenet> {
    sorok
        .iter()
        .map(|sor| {
            let (datum, kategoria) = adat(sor);
            IdorendMappaBemenet::mappafa_sorbol(sor, datum, kategoria)
        })
        .collect()
}

/// Az `albumlista` soraiból készít albumbemeneteket.
pub fn albumlistabol(
    lista: &AlbumLista,
    mut adat: impl FnMut(&AlbumSor) -> IdorendSorAdat,
) -> Vec<IdorendAlbumBemenet> {
    lista
        .albumok()
        .iter()
        .map(|sor| {
            let (datum, kategoria) = adat(sor);
            IdorendAlbumBemenet::album_sorbol(sor, datum, kategoria)
        })
        .collect()
}

/// A beépített `catdata` kategóriák eredeti `catpri` prioritásai (`0x00402f90`, `0x004ad220`).
const BEEPITETT_KATEGORIA_PRIORITASOK: [(&str, u8); 9] = [
    ("Labels", 100),
    ("People", 95),
    ("Projects (internal)", 90),
    ("Folders on Disk", 20),
    ("Web Albums", 9),
    ("Web Drive", 8),
    ("Exported Pictures", 7),
    ("Other Stuff", 6),
    ("Hidden Folders", 1),
];

/// Az eredeti `catdata.catpri` beépített kategóriaprioritása (`0x00402f90`, `0x004ad220`).
pub fn kategoria_prioritas(kategoria: &str) -> u8 {
    BEEPITETT_KATEGORIA_PRIORITASOK
        .iter()
        .find(|(nev, _)| kategoria.eq_ignore_ascii_case(nev))
        .map_or(0, |(_, prioritas)| *prioritas)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SorTipus {
    Mappa,
    Album(AlbumBesorolas),
}

#[derive(Debug)]
struct SorElem {
    azonosito: String,
    nev: String,
    tipus: SorTipus,
    datum: Option<IdorendDatum>,
    foto_db: usize,
    kategoria: Option<String>,
    prioritas: Option<u8>,
}

impl SorElem {
    fn alapertelmezett_kategoria(&self) -> &'static str {
        match self.tipus {
            SorTipus::Mappa => "Folders on Disk",
            SorTipus::Album(AlbumBesorolas::Virtualis | AlbumBesorolas::FelhasznaloiAlbum) => {
                "Labels"
            }
            SorTipus::Album(AlbumBesorolas::ArcAlbum) => "People",
        }
    }

    fn effektiv_kategoria(&self) -> &str {
        self.kategoria
            .as_deref()
            .unwrap_or_else(|| self.alapertelmezett_kategoria())
    }

    fn prioritas(&self) -> u8 {
        self.prioritas
            .unwrap_or_else(|| kategoria_prioritas(self.effektiv_kategoria()))
    }

    fn into_forras(self) -> IdorendForras {
        let mut forras = match self.tipus {
            SorTipus::Mappa => {
                IdorendForras::mappa(self.azonosito, self.nev, self.datum, self.foto_db)
            }
            SorTipus::Album(AlbumBesorolas::Virtualis) => {
                IdorendForras::virtualis_album(self.azonosito, self.nev, self.datum, self.foto_db)
            }
            SorTipus::Album(AlbumBesorolas::FelhasznaloiAlbum | AlbumBesorolas::ArcAlbum) => {
                IdorendForras::album(self.azonosito, self.nev, self.datum, self.foto_db)
            }
        };
        if let Some(kategoria) = self.kategoria {
            forras = forras.kategoriaban(kategoria);
        }
        forras
    }
}

/// A mappákból és albumokból előszűrt és az eredeti `+0x148` sorrendbe rendezett Időrend-bemenet.
pub fn bemenet_osszeallit(
    mappak: Vec<IdorendMappaBemenet>,
    albumok: Vec<IdorendAlbumBemenet>,
) -> Vec<IdorendForras> {
    let mut sorok = Vec::with_capacity(mappak.len() + albumok.len());
    for mappa in mappak {
        if !mappa.gyoker && ervenyes_sor_nev(&mappa.nev) {
            sorok.push(SorElem {
                azonosito: mappa.azonosito,
                nev: mappa.nev,
                tipus: SorTipus::Mappa,
                datum: mappa.datum,
                foto_db: mappa.foto_db,
                kategoria: mappa.kategoria,
                prioritas: mappa.prioritas,
            });
        }
    }
    for album in albumok {
        if let Some(nev) = album.nev {
            if ervenyes_sor_nev(&nev) {
                sorok.push(SorElem {
                    azonosito: album.azonosito,
                    nev,
                    tipus: SorTipus::Album(album.besorolas),
                    datum: album.datum,
                    foto_db: album.foto_db,
                    kategoria: album.kategoria,
                    prioritas: album.prioritas,
                });
            }
        }
    }
    osszefesulo_rendezes(&mut sorok, eredeti_sor_hasonlitas);
    sorok.into_iter().map(SorElem::into_forras).collect()
}

/// Közvetlenül a `mappafa` és `albumlista` modellből állítja elő a rendezett Időrend-bemenetet.
pub fn rendezett_bemenet_modellekbol(
    mappasorok: &[MappafaSor],
    mappa_adat: impl FnMut(&MappafaSor) -> IdorendSorAdat,
    album_lista: &AlbumLista,
    album_adat: impl FnMut(&AlbumSor) -> IdorendSorAdat,
) -> Vec<IdorendForras> {
    bemenet_osszeallit(
        mappafabol(mappasorok, mappa_adat),
        albumlistabol(album_lista, album_adat),
    )
}

/// `38.2.190 §2` (`0x004aab27`-`0x004aabaa`): az üres nevű és a `root` nevű sor végleg kimarad.
fn ervenyes_sor_nev(nev: &str) -> bool {
    !nev.is_empty() && nev != "root"
}

fn besorolas_rang(besorolas: AlbumBesorolas) -> u8 {
    match besorolas {
        AlbumBesorolas::Virtualis => 0,
        AlbumBesorolas::FelhasznaloiAlbum => 1,
        AlbumBesorolas::ArcAlbum => 2,
    }
}

/// A `0x004a7890` összehasonlítója (`38.2.210 §4`):
/// kategória-prioritás csökkenő, kategórianév növekvő (kisbetűsített ASCII),
/// nem-mappáknál besorolás (`virtuális`, `felhasználói album`, `arcalbum`),
/// végül név növekvő (kisbetűsített ASCII, a `0x004a76a0` évszám-szabályával).
fn eredeti_sor_hasonlitas(bal: &SorElem, jobb: &SorElem) -> Ordering {
    let pri_bal = bal.prioritas();
    let pri_jobb = jobb.prioritas();
    if pri_bal != pri_jobb {
        return pri_jobb.cmp(&pri_bal);
    }

    let kat_rend = ascii_kisbetus_cmp(bal.effektiv_kategoria(), jobb.effektiv_kategoria());
    if kat_rend != Ordering::Equal {
        return kat_rend;
    }

    if let (SorTipus::Album(b_bal), SorTipus::Album(b_jobb)) = (bal.tipus, jobb.tipus) {
        let rang_rend = besorolas_rang(b_bal).cmp(&besorolas_rang(b_jobb));
        if rang_rend != Ordering::Equal {
            return rang_rend;
        }
    }

    nev_hasonlitas(&bal.nev, &jobb.nev)
}

/// A `0x004a76a0` név-összehasonlítása (`38.2.210 §4` 5. pont):
/// ha mindkét név 1800..=2100 évszámmal kezdődik és a számcsoportjaik egyeznek,
/// `+1`-et ad (`Ordering::Greater`), így az összefésülés megtartja a korábbi elemet.
fn nev_hasonlitas(bal: &str, jobb: &str) -> Ordering {
    if let (Some(bal_szamok), Some(jobb_szamok)) =
        (evszamos_szamcsoportok(bal), evszamos_szamcsoportok(jobb))
    {
        if bal_szamok == jobb_szamok {
            return Ordering::Greater;
        }
    }
    ascii_kisbetus_cmp(bal, jobb)
}

fn evszamos_szamcsoportok(nev: &str) -> Option<Vec<u64>> {
    let bajtok = nev.as_bytes();
    let mut elso_vege = 0;
    while elso_vege < bajtok.len() && bajtok[elso_vege].is_ascii_digit() {
        elso_vege += 1;
    }
    if elso_vege != 4 {
        return None;
    }
    let ev = nev[..elso_vege].parse::<u64>().ok()?;
    if !(1800..=2100).contains(&ev) {
        return None;
    }
    let mut csoportok = Vec::new();
    let mut i = 0;
    while i < bajtok.len() {
        if bajtok[i].is_ascii_digit() {
            let mut ertek = 0_u64;
            while i < bajtok.len() && bajtok[i].is_ascii_digit() {
                ertek = ertek
                    .saturating_mul(10)
                    .saturating_add(u64::from(bajtok[i] - b'0'));
                i += 1;
            }
            csoportok.push(ertek);
        } else {
            i += 1;
        }
    }
    Some(csoportok)
}

/// A `0x004a7890` ASCII-kisbetűsítő, előjeles bájt-összehasonlítása (`jl`/`jg`).
fn ascii_kisbetus_cmp(bal: &str, jobb: &str) -> Ordering {
    let mut bal_it = bal.bytes().map(|b| b.to_ascii_lowercase() as i8);
    let mut jobb_it = jobb.bytes().map(|b| b.to_ascii_lowercase() as i8);
    loop {
        match (bal_it.next(), jobb_it.next()) {
            (Some(b), Some(j)) if b != j => return b.cmp(&j),
            (Some(_), Some(_)) => {}
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
        }
    }
}

/// A `0x004baaa0` alulról felépülő összefésülő rendezése: a `>= 0` eredménynél a bal marad elöl.
fn osszefesulo_rendezes<T, F>(elemek: &mut Vec<T>, hasonlito: F)
where
    F: Fn(&T, &T) -> Ordering,
{
    let n = elemek.len();
    if n < 2 {
        return;
    }
    let mut forras: Vec<Option<T>> = elemek.drain(..).map(Some).collect();
    let mut cel: Vec<Option<T>> = std::iter::repeat_with(|| None).take(n).collect();
    let mut futam = 1;
    while futam < n {
        let mut kezdet = 0;
        while kezdet < n {
            let kozep = (kezdet + futam).min(n);
            let veg = (kozep + futam).min(n);
            let mut bal = kezdet;
            let mut jobb = kozep;
            let mut ki = kezdet;
            while bal < kozep && jobb < veg {
                let vegyen_jobbot = match (&forras[jobb], &forras[bal]) {
                    (Some(r), Some(l)) => hasonlito(r, l) == Ordering::Less,
                    _ => false,
                };
                if vegyen_jobbot {
                    cel[ki] = forras[jobb].take();
                    jobb += 1;
                } else {
                    cel[ki] = forras[bal].take();
                    bal += 1;
                }
                ki += 1;
            }
            while bal < kozep {
                cel[ki] = forras[bal].take();
                bal += 1;
                ki += 1;
            }
            while jobb < veg {
                cel[ki] = forras[jobb].take();
                jobb += 1;
                ki += 1;
            }
            kezdet = veg;
        }
        std::mem::swap(&mut forras, &mut cel);
        futam = futam.saturating_mul(2);
    }
    elemek.extend(forras.into_iter().flatten());
}

#[cfg(test)]
#[path = "idorend_bemenet_tesztek.rs"]
mod tesztek;
