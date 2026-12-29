//! A PicaRust mentés-állapotfájlja a pillanatkép mellett (#873). Azt őrzi, amit a PicasaPy
//! `undo_save` útja nem tud visszaadni, mert a PicaRust mentése a `rotate=` és `flipped=` sort
//! kiveszi, valamint a külső módosítás ujjlenyomatát (`edit/saved_fingerprint.py`).
//!
//! A pillanatkép nélkül maradt vagy más képhez tartozó állapotfájl érvénytelen: a mentés
//! felülírja, a többi művelet csak a pillanatkép egyező méretével és tartalomkivonatával
//! veszi figyelembe (`mentes_eredeti_meta.rs`).

use std::ffi::OsString;
use std::fmt::Write as _;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use super::super::{lecserel, uj_fajlba, Pont};

const VEGE: &str = ".picarust-state";
/// A kiadott alak: felirat-visszaállítási adat nélkül.
const KEZDET_3: &[u8] = b"PicaRust #873\0\x03";
/// Méret nélküli alak: rá a pillanatkép fájlidejének szabálya is él.
const KEZDET_4: &[u8] = b"PicaRust #873\0\x04";
const KEZDET: &[u8] = b"PicaRust #873\0\x05";
const HIANYZO: u32 = u32::MAX;
/// A fájlnevek hossza legfeljebb ennyi bájt a szokásos fájlrendszereken.
const NEV_MAX: usize = 255;
/// Hosszú képnévnél ennyi bájt marad meg a név elejéből.
const NEV_ELEJE: usize = 200;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Allapot {
    /// A mappa ini-jének `rotate` és `flipped` sora a mentés előtt.
    pub(super) fo_forgatas: [Option<String>; 2],
    /// Az eredetik ini-jének összesített `rotate` és `flipped` sora a mentés előtt.
    pub(super) eredeti_forgatas: [Option<String>; 2],
    /// A mentett kép tartalom-aláírása.
    pub(super) mentett: [u8; 32],
    /// A megőrzött eredeti mérete (PicasaPy `backup_size`).
    pub(super) masolat_meret: u64,
    /// Visszaállítás vagy visszavonás után nincs figyelmeztetés (PicasaPy `forget`).
    pub(super) elfelejtve: bool,
    /// A mentés előtti kép tartalom-aláírása: a mérettel együtt ez köti az állapotot a
    /// pillanatképhez.
    pub(super) elozo: [u8; 32],
    /// A mentés előtti kép mérete; a régi alakokban nincs.
    pub(super) elozo_meret: Option<u64>,
    /// A mentés ráégette a feliratot a képre.
    pub(super) felirat_egett: bool,
    /// Az eredetik ini-jének `text` és `textactive` sora a mentés előtt.
    pub(super) elozo_felirat: [Option<String>; 2],
    /// A mentett képre égetett `text` és `textactive` sor, amelyet a Visszaállítás visszaadhat.
    pub(super) kep_felirata: [Option<String>; 2],
}

impl Allapot {
    /// A képre égetett felirat. Ha a mentés ráégette, de az állapot nem őrzi (a 3-as alak), az
    /// eredetik ini-jének sorai azok.
    pub(super) fn raegetett(&self, eredetik: &[Option<String>; 2]) -> [Option<String>; 2] {
        if self.felirat_egett && self.kep_felirata[0].is_none() {
            eredetik.clone()
        } else {
            self.kep_felirata.clone()
        }
    }
}

/// A pillanatképhez tartozó állapotfájl útja. Ha a név a végződéssel nem férne a 255 bájtba,
/// a név eleje és a teljes név lenyomata azonosítja.
pub(crate) fn allapotfajl(pillanatkep: &Path) -> PathBuf {
    let nev = pillanatkep.file_name().unwrap_or_default();
    let mut teljes: OsString = if nev.len() + VEGE.len() <= NEV_MAX {
        nev.to_os_string()
    } else {
        rovid_nev(&nev.to_string_lossy()).into()
    };
    teljes.push(VEGE);
    pillanatkep.with_file_name(teljes)
}

fn rovid_nev(nev: &str) -> String {
    let vege = (0..=NEV_ELEJE)
        .rev()
        .find(|hely| nev.is_char_boundary(*hely))
        .unwrap_or(0);
    let mut rovid = format!("{}~", &nev[..vege]);
    for bajt in &crate::gyujtemeny_jelszo::sha256(nev.as_bytes())[..8] {
        // String-be írás nem hibázhat
        let _ = write!(rovid, "{bajt:02x}");
    }
    rovid
}

/// A kísérőfájl és mellette a PicaRust állapotfájlja, ha van: együtt költöznek és törlődnek.
pub(crate) fn allapottal(kisero: PathBuf) -> impl Iterator<Item = PathBuf> {
    let allapot = Some(allapotfajl(&kisero)).filter(|allapot| allapot.is_file());
    std::iter::once(kisero).chain(allapot)
}

fn hibas() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "hibás visszaállítási állapot")
}

fn kodolt(allapot: &Allapot) -> io::Result<Vec<u8>> {
    let mut ki = KEZDET.to_vec();
    for ertek in allapot.fo_forgatas.iter().chain(&allapot.eredeti_forgatas) {
        szoveg_ir(&mut ki, ertek.as_deref())?;
    }
    ki.extend_from_slice(&allapot.mentett);
    ki.extend_from_slice(&allapot.masolat_meret.to_be_bytes());
    ki.push(u8::from(allapot.elfelejtve));
    ki.extend_from_slice(&allapot.elozo);
    ki.push(u8::from(allapot.felirat_egett));
    for ertek in &allapot.elozo_felirat {
        szoveg_ir(&mut ki, ertek.as_deref())?;
    }
    for ertek in &allapot.kep_felirata {
        szoveg_ir(&mut ki, ertek.as_deref())?;
    }
    ki.extend_from_slice(&allapot.elozo_meret.ok_or_else(hibas)?.to_be_bytes());
    Ok(ki)
}

fn szoveg_ir(ki: &mut Vec<u8>, ertek: Option<&str>) -> io::Result<()> {
    match ertek {
        Some(ertek) => {
            let hossz = u32::try_from(ertek.len()).map_err(io::Error::other)?;
            ki.extend_from_slice(&hossz.to_be_bytes());
            ki.extend_from_slice(ertek.as_bytes());
        }
        None => ki.extend_from_slice(&HIANYZO.to_be_bytes()),
    }
    Ok(())
}

/// A következő `hossz` bájt; a maradék a `bajtok`-ban marad.
fn levag<'a>(bajtok: &mut &'a [u8], hossz: usize) -> io::Result<&'a [u8]> {
    if bajtok.len() < hossz {
        return Err(hibas());
    }
    let (eleje, vege) = bajtok.split_at(hossz);
    *bajtok = vege;
    Ok(eleje)
}

fn szoveg_olvas(bajtok: &mut &[u8]) -> io::Result<Option<String>> {
    let hossz = u32::from_be_bytes(levag(bajtok, 4)?.try_into().map_err(io::Error::other)?);
    if hossz == HIANYZO {
        return Ok(None);
    }
    let resz = levag(bajtok, usize::try_from(hossz).map_err(io::Error::other)?)?;
    let szoveg = std::str::from_utf8(resz).map_err(|_| hibas())?;
    Ok(Some(szoveg.to_owned()))
}

/// Kétrészes, hiányozható sorpár (`text` és `textactive`, `rotate` és `flipped`).
fn parost_olvas(bajtok: &mut &[u8]) -> io::Result<[Option<String>; 2]> {
    Ok([szoveg_olvas(bajtok)?, szoveg_olvas(bajtok)?])
}

fn szam_olvas(bajtok: &mut &[u8]) -> io::Result<u64> {
    let nyers = levag(bajtok, 8)?;
    Ok(u64::from_be_bytes(
        nyers.try_into().map_err(io::Error::other)?,
    ))
}

fn alairas_olvas(bajtok: &mut &[u8]) -> io::Result<[u8; 32]> {
    levag(bajtok, 32)?.try_into().map_err(io::Error::other)
}

fn dekodolt(teljes: &[u8]) -> io::Result<Allapot> {
    let (mut bajtok, alak) = [(KEZDET, 5), (KEZDET_4, 4), (KEZDET_3, 3)]
        .into_iter()
        .find_map(|(kezdet, alak)| Some((teljes.strip_prefix(kezdet)?, alak)))
        .ok_or_else(hibas)?;
    let fo_forgatas = parost_olvas(&mut bajtok)?;
    let eredeti_forgatas = parost_olvas(&mut bajtok)?;
    let mentett = alairas_olvas(&mut bajtok)?;
    let masolat_meret = szam_olvas(&mut bajtok)?;
    let elfelejtve = levag(&mut bajtok, 1)? != [0];
    let elozo = alairas_olvas(&mut bajtok)?;
    let felirat_egett = levag(&mut bajtok, 1)? != [0];
    let elozo_felirat = parost_olvas(&mut bajtok)?;
    let mentett_felirat = if alak == 3 {
        [None, None]
    } else {
        parost_olvas(&mut bajtok)?
    };
    // a régi alakok a rá nem égető mentésnél nem a képen lévő feliratot tárolták: az az
    // eredetik ini-jének akkori sora
    let kep_felirata = if alak < 5 && !felirat_egett {
        elozo_felirat.clone()
    } else {
        mentett_felirat
    };
    let elozo_meret = if alak == 5 {
        Some(szam_olvas(&mut bajtok)?)
    } else {
        None
    };
    if !bajtok.is_empty() {
        return Err(hibas());
    }
    Ok(Allapot {
        fo_forgatas,
        eredeti_forgatas,
        mentett,
        masolat_meret,
        elfelejtve,
        elozo,
        elozo_meret,
        felirat_egett,
        elozo_felirat,
        kep_felirata,
    })
}

/// A pillanatkép állapota; a hiányzó, sérült vagy olvashatatlan állapotfájl `None`, ahogy a
/// PicasaPy sérült tárnál sem jelez.
pub(super) fn betolt(pillanatkep: &Path) -> Option<Allapot> {
    let bajtok = fs::read(allapotfajl(pillanatkep)).ok()?;
    dekodolt(&bajtok).ok()
}

/// Az állapot atomikus kiírása; az ott maradt, gazdátlan állapotfájlt felülírja. Az átmeneti
/// név rövid, nem a kép nevéből képződik; zárolt célnál a csere újrapróbálkozik.
pub(super) fn kiir(
    pillanatkep: &Path,
    allapot: &Allapot,
    pont: &dyn Fn(Pont) -> io::Result<()>,
) -> io::Result<PathBuf> {
    static SORSZAM: AtomicUsize = AtomicUsize::new(0);
    let cel = allapotfajl(pillanatkep);
    let sorszam = SORSZAM.fetch_add(1, Ordering::Relaxed);
    let atmeneti = cel.with_file_name(format!("{VEGE}-{}-{sorszam}", std::process::id()));
    let atnevezes = |_: Pont| pont(Pont::AllapotAtnevezes);
    let eredmeny = uj_fajlba(&atmeneti, &kodolt(allapot)?, None, None)
        .and_then(|()| lecserel(&atmeneti, &cel, &atnevezes));
    if eredmeny.is_err() {
        drop(fs::remove_file(&atmeneti));
    }
    eredmeny.map(|()| cel)
}
