//! A PicaRust mentés-állapotfájlja a pillanatkép mellett (#873). Azt őrzi, amit a PicasaPy
//! `undo_save` útja nem tud visszaadni, mert a PicaRust mentése a `rotate=` és `flipped=` sort
//! kiveszi, valamint a külső módosítás ujjlenyomatát (`edit/saved_fingerprint.py`).
//!
//! A pillanatkép nélkül maradt vagy más képhez tartozó állapotfájl érvénytelen: a mentés
//! felülírja, a visszavonás csak a mentett kép egyező aláírásával veszi figyelembe.

use std::ffi::OsString;
use std::fmt::Write as _;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use super::super::{lecserel, uj_fajlba, Pont};

const VEGE: &str = ".picarust-state";
const KEZDET_REGI: &[u8] = b"PicaRust #873\0\x03";
const KEZDET: &[u8] = b"PicaRust #873\0\x04";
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
    /// A mentés előtti kép tartalom-aláírása: ez köti az állapotot a pillanatképhez.
    pub(super) elozo: [u8; 32],
    /// A mentés ráégette a feliratot a képre.
    pub(super) felirat_egett: bool,
    /// Az eredetik ini-jének `text` és `textactive` sora a mentés előtt.
    pub(super) elozo_felirat: [Option<String>; 2],
    /// A mappa ini-jének `text` és `textactive` sora a mentés előtt.
    pub(super) fo_felirat: [Option<String>; 2],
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
    for ertek in &allapot.fo_felirat {
        szoveg_ir(&mut ki, ertek.as_deref())?;
    }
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

fn dekodolt(teljes: &[u8]) -> io::Result<Allapot> {
    let (mut bajtok, regi) = if let Some(bajtok) = teljes.strip_prefix(KEZDET) {
        (bajtok, false)
    } else if let Some(bajtok) = teljes.strip_prefix(KEZDET_REGI) {
        (bajtok, true)
    } else {
        return Err(hibas());
    };
    let allapot = Allapot {
        fo_forgatas: [szoveg_olvas(&mut bajtok)?, szoveg_olvas(&mut bajtok)?],
        eredeti_forgatas: [szoveg_olvas(&mut bajtok)?, szoveg_olvas(&mut bajtok)?],
        mentett: levag(&mut bajtok, 32)?
            .try_into()
            .map_err(io::Error::other)?,
        masolat_meret: u64::from_be_bytes(
            levag(&mut bajtok, 8)?
                .try_into()
                .map_err(io::Error::other)?,
        ),
        elfelejtve: levag(&mut bajtok, 1)? != [0],
        elozo: levag(&mut bajtok, 32)?
            .try_into()
            .map_err(io::Error::other)?,
        felirat_egett: levag(&mut bajtok, 1)? != [0],
        elozo_felirat: [szoveg_olvas(&mut bajtok)?, szoveg_olvas(&mut bajtok)?],
        fo_felirat: if regi {
            [None, None]
        } else {
            [szoveg_olvas(&mut bajtok)?, szoveg_olvas(&mut bajtok)?]
        },
    };
    if bajtok.is_empty() {
        Ok(allapot)
    } else {
        Err(hibas())
    }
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
