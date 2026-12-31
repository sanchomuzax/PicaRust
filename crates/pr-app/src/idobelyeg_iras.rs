//! Képek felvételi idejének írása a fájlba (EXIF, XMP, IPTC) és az indexbe (#912).
//!
//! A PicasaPy `timestamp_controller.py`, `timestamp_metadata.py` és `iptc_writer.py` szerint
//! dolgozik: JPEG-nél `DateTimeOriginal` + `ExifVersion`, `exif:DateTimeOriginal` XMP és
//! IPTC `1:90`/`2:55`/`2:60` + `0x0425` MD5 frissül ideiglenes fájlon (`sync_all` + `rename`)
//! a fájlidők megőrzésével. Ahol ez nem megy (nem JPEG, sérült vagy nem cserélhető fájl), a fájl
//! érintetlen marad, hibajelzés nincs, és a dátum az index `taken_at_override` mezőjébe kerül
//! (mért viselkedés: `referencia/picasapy-idobelyeg/viselkedes.txt`). A `.picasa.ini` nem változik.

use std::fs::{self, File, FileTimes};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use crate::exportalas::metaadat::{helyi_eltolas, idobelyeg_exif_frissit, idobelyeg_xmp};
use crate::gyujtemeny_jelszo::md5;
use crate::idobelyeg::{Idopont, NaptariNap};

const EXIF_ID: &[u8] = b"Exif\0\0";
const XMP_ID: &[u8] = b"http://ns.adobe.com/xap/1.0/\0";
const FOTOSHOP_ID: &[u8] = b"Photoshop 3.0\0";
const JFIF_ID: &[u8] = b"JFIF\0";
const SOS: u8 = 0xda;
const MAX_SZEGMENS: usize = 0xffff;

/// Egy kép időmódosításának eredménye a lemezen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IrasEredmeny {
    /// JPEG-fájl EXIF/XMP/IPTC adatai frissültek az eredeti fájlidőkkel.
    ExifFrissitve {
        ut: PathBuf,
        uj_meret: u64,
        taken_at: String,
    },
    /// Nem JPEG, sérült vagy nem cserélhető fájl: a lemezfájl érintetlen, az index
    /// `taken_at_override`-ja kapja az értéket.
    IndexFeluliras { ut: PathBuf, taken_at: String },
}

/// Kötegelt időmódosítás összesítése.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct KotegEredmeny {
    pub frissitesek: Vec<pr_index::IdobelyegFrissites>,
    pub hibak: Vec<String>,
}

// Az írás közbeni félbeszakítás teszthorogja.
#[cfg(test)]
std::thread_local! {
    static TESZT_MEGSZAKITAS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
pub(crate) fn teszt_megszakitas_egyszer() {
    TESZT_MEGSZAKITAS.with(|j| j.set(true));
}

#[cfg(test)]
fn megszakitas_tesztben() -> Result<(), String> {
    if TESZT_MEGSZAKITAS.with(|j| j.replace(false)) {
        return Err("szimulált megszakítás csere előtt".to_owned());
    }
    Ok(())
}

#[cfg(not(test))]
fn megszakitas_tesztben() -> Result<(), String> {
    Ok(())
}

// A fájlcsere és az index írása közé kötött teszthorog; hamis válasznál az index írása elmarad.
#[cfg(test)]
type IndexHorog = Box<dyn FnOnce() -> bool>;

#[cfg(test)]
std::thread_local! {
    static TESZT_INDEXIRAS: std::cell::RefCell<Option<IndexHorog>> =
        const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
pub(crate) fn teszt_indexiras_elott(horog: impl FnOnce() -> bool + 'static) {
    TESZT_INDEXIRAS.with(|h| *h.borrow_mut() = Some(Box::new(horog)));
}

#[cfg(test)]
fn indexiras_tesztben() -> bool {
    TESZT_INDEXIRAS
        .with(|h| h.borrow_mut().take())
        .is_none_or(|horog| horog())
}

#[cfg(not(test))]
fn indexiras_tesztben() -> bool {
    true
}

// A fájlidő-visszaállítás hibáját kiváltó teszthorog (#1018).
#[cfg(test)]
std::thread_local! {
    static TESZT_FAJLIDO_HIBA: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
pub(crate) fn teszt_fajlido_hiba(be: bool) {
    TESZT_FAJLIDO_HIBA.with(|j| j.set(be));
}

#[cfg(test)]
fn fajlido_hiba_tesztben() -> bool {
    TESZT_FAJLIDO_HIBA.with(|j| j.get())
}

#[cfg(not(test))]
fn fajlido_hiba_tesztben() -> bool {
    false
}

/// A beállított idő a PicasaPy `target.astimezone()` alakjában: ez kerül az XMP-be és az IPTC-be.
/// Az EXIF és az index a beállított (naiv) időt kapja.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HelyiIdo {
    pub ido: Idopont,
    pub eltolas_mp: i64,
    /// Ugyanez a pillanat UTC-ben, Unix-másodpercben.
    pub unix_mp: i64,
}

/// A naiv helyi időpont átszámítása a Python `astimezone()` (`fold=0`) szabályával: az őszi
/// ismétlődő órában a korábbi (nyári) eltolás, a tavaszi kimaradó órában az óra egyet előrébb lép.
/// Az `eltolas` az adott UTC-pillanat eltérése másodpercben.
pub fn helyi_ido(cel: Idopont, eltolas: impl Fn(i64) -> i64) -> Option<HelyiIdo> {
    let naiv = unix_nap(cel.nap()) * 86_400 + i64::from(cel.napi_masodperc());
    let helyi = |u: i64| u + eltolas(u);
    let a = helyi(naiv) - naiv;
    let u1 = naiv - a;
    let t1 = helyi(u1);
    let b = if t1 == naiv {
        let korabbi = u1 - 86_400;
        helyi(korabbi) - korabbi
    } else {
        t1 - u1
    };
    let u2 = naiv - b;
    let unix_mp = if t1 == naiv && a == b {
        u1
    } else if helyi(u2) == naiv {
        u2
    } else if t1 == naiv {
        u1
    } else {
        u1.max(u2)
    };
    let eltolas_mp = eltolas(unix_mp);
    Some(HelyiIdo {
        ido: idopont_masodpercbol(unix_mp + eltolas_mp, 0)?,
        eltolas_mp,
        unix_mp,
    })
}

/// Helyi időben mért másodpercekből (1970 óta) időpont.
pub fn idopont_masodpercbol(helyi: i64, mikro: u32) -> Option<Idopont> {
    let (ev, ho, nap) = crate::oldalsav::naptar_datum(helyi)?;
    let napszak = helyi.rem_euclid(86_400);
    let nap = NaptariNap::uj(
        i32::try_from(ev).ok()?,
        u8::try_from(ho).ok()?,
        u8::try_from(nap).ok()?,
    )?;
    Idopont::uj(
        nap,
        u8::try_from(napszak / 3_600).ok()?,
        u8::try_from(napszak % 3_600 / 60).ok()?,
        u8::try_from(napszak % 60).ok()?,
        mikro,
    )
}

/// Az 1970-01-01 óta eltelt napok száma.
fn unix_nap(nap: NaptariNap) -> i64 {
    let ev = i64::from(nap.ev()) - i64::from(nap.honap() <= 2);
    let korszak = ev.div_euclid(400);
    let ev_a_korszakban = ev.rem_euclid(400);
    let honap_marciustol = (i64::from(nap.honap()) + 9) % 12;
    let nap_az_evben = (153 * honap_marciustol + 2) / 5 + i64::from(nap.nap()) - 1;
    let nap_a_korszakban =
        ev_a_korszakban * 365 + ev_a_korszakban / 4 - ev_a_korszakban / 100 + nap_az_evben;
    korszak * 146_097 + nap_a_korszakban - 719_468
}

fn onallo_jelolo(jelolo: u8) -> bool {
    matches!(jelolo, 0x01 | 0xd8 | 0xd9 | 0xd0..=0xd7)
}

type SzegmensLista = Vec<(u8, Vec<u8>)>;

fn jpeg_szegmensek(bajtok: &[u8]) -> Option<(SzegmensLista, usize)> {
    if !bajtok.starts_with(&[0xff, 0xd8]) {
        return None;
    }
    let mut szegmensek = Vec::new();
    let mut pos = 2usize;
    // nem-0xFF bájtnál, csonka jelölőnél vagy SOS-nál a fejlécnek vége, a maradék (a PicasaPy
    // szerint) változatlanul megy tovább
    while bajtok.get(pos) == Some(&0xff) {
        let mut jelolo_pos = pos + 1;
        while bajtok.get(jelolo_pos) == Some(&0xff) {
            jelolo_pos += 1;
        }
        let Some(&jelolo) = bajtok.get(jelolo_pos) else {
            break;
        };
        if jelolo == SOS {
            break;
        }
        let kezdet = pos;
        if onallo_jelolo(jelolo) {
            pos = jelolo_pos + 1;
        } else {
            let len_b = bajtok.get(jelolo_pos + 1..jelolo_pos + 3)?;
            let hossz = usize::from(u16::from_be_bytes([len_b[0], len_b[1]]));
            if hossz < 2 {
                return None;
            }
            pos = jelolo_pos + 1 + hossz;
            if pos > bajtok.len() {
                return None;
            }
        }
        szegmensek.push((jelolo, bajtok[kezdet..pos].to_vec()));
    }
    Some((szegmensek, pos))
}

fn app1_szegmens(azonosito: &[u8], payload: &[u8]) -> Option<Vec<u8>> {
    let hossz = azonosito.len().checked_add(payload.len())?.checked_add(2)?;
    if hossz > MAX_SZEGMENS {
        return None;
    }
    let mut ki = Vec::with_capacity(hossz + 2);
    ki.extend_from_slice(&[0xff, 0xe1]);
    ki.extend_from_slice(&u16::try_from(hossz).ok()?.to_be_bytes());
    ki.extend_from_slice(azonosito);
    ki.extend_from_slice(payload);
    Some(ki)
}

fn szegmens_prioritas(jelolo: u8, adat: &[u8]) -> u8 {
    let torzs = adat.get(4..).unwrap_or_default();
    if jelolo == 0xe0 && torzs.starts_with(JFIF_ID) {
        0
    } else if jelolo == 0xe1 && torzs.starts_with(EXIF_ID) {
        1
    } else if jelolo == 0xe1 && torzs.starts_with(XMP_ID) {
        2
    } else if jelolo == 0xed && torzs.starts_with(FOTOSHOP_ID) {
        3
    } else {
        4
    }
}

/// Az `ÉÉÉÉ, HH, NN, óó, pp, mm` részek.
fn reszek(ido: Idopont) -> (i32, u8, u8, u32, u32, u32) {
    let nap = ido.nap();
    let mp = ido.napi_masodperc();
    (
        nap.ev(),
        nap.honap(),
        nap.nap(),
        mp / 3_600,
        mp % 3_600 / 60,
        mp % 60,
    )
}

/// Az index `taken_at` alakja.
fn iso_alak(ido: Idopont) -> String {
    let (ev, ho, nap, ora, perc, mp) = reszek(ido);
    format!("{ev:04}-{ho:02}-{nap:02}T{ora:02}:{perc:02}:{mp:02}")
}

fn exif_alak(ido: Idopont) -> String {
    let (ev, ho, nap, ora, perc, mp) = reszek(ido);
    format!("{ev:04}:{ho:02}:{nap:02} {ora:02}:{perc:02}:{mp:02}")
}

/// Az XMP ISO alakja, az IPTC dátuma és ideje.
fn app_alakok(helyi: HelyiIdo) -> (String, String, String) {
    let (ev, ho, nap, ora, perc, mp) = reszek(helyi.ido);
    let abs = helyi.eltolas_mp.abs();
    let (eo, ep) = (abs / 3_600, abs % 3_600 / 60);
    let jel = if helyi.eltolas_mp < 0 { '-' } else { '+' };
    (
        format!("{}{jel}{eo:02}:{ep:02}", iso_alak(helyi.ido)),
        format!("{ev:04}{ho:02}{nap:02}"),
        format!("{ora:02}{perc:02}{mp:02}{jel}{eo:02}{ep:02}"),
    )
}

/// A JPEG bájtjainak módosítása EXIF/XMP/IPTC dátumírással és szegmens-sorrendezéssel.
pub fn jpeg_idobelyeg_beirva(bajtok: &[u8], cel: Idopont, helyi: HelyiIdo) -> Option<Vec<u8>> {
    let (mut szegmensek, sos) = jpeg_szegmensek(bajtok)?;
    let exif_str = exif_alak(cel);
    let (xmp_iso, iptc_datum, iptc_ido) = app_alakok(helyi);

    let exif_hely = szegmensek
        .iter()
        .position(|(j, s)| *j == 0xe1 && s.get(4..).is_some_and(|t| t.starts_with(EXIF_ID)));
    let friss_exif =
        idobelyeg_exif_frissit(exif_hely.map(|i| szegmensek[i].1.as_slice()), &exif_str)?;
    if let Some(hely) = exif_hely {
        szegmensek[hely] = (0xe1, friss_exif);
    } else {
        let app0 = szegmensek.iter().position(|(j, _)| *j == 0xe0);
        let beszur = app0.map_or(0, |i| i + 1);
        szegmensek.insert(beszur, (0xe1, friss_exif));
    }

    let xmp_hely = szegmensek
        .iter()
        .position(|(j, s)| *j == 0xe1 && s.get(4..).is_some_and(|t| t.starts_with(XMP_ID)));
    if let Some(hely) = xmp_hely {
        if let Some(csomag) = szegmensek[hely]
            .1
            .get(4 + XMP_ID.len()..)
            .and_then(|c| idobelyeg_xmp(Some(c), &xmp_iso))
        {
            if let Some(seg) = app1_szegmens(XMP_ID, &csomag) {
                szegmensek[hely] = (0xe1, seg);
            }
        }
    } else {
        let csomag = idobelyeg_xmp(None, &xmp_iso)?;
        szegmensek.push((0xe1, app1_szegmens(XMP_ID, &csomag)?));
    }

    let fotoshop_helyek: Vec<usize> = szegmensek
        .iter()
        .enumerate()
        .filter_map(|(i, (j, s))| {
            (*j == 0xed && s.get(4..).is_some_and(|t| t.starts_with(FOTOSHOP_ID))).then_some(i)
        })
        .collect();
    let fotoshop_blokkok: Vec<&[u8]> = fotoshop_helyek
        .iter()
        .filter_map(|&i| szegmensek[i].1.get(4 + FOTOSHOP_ID.len()..))
        .collect();
    let uj_app13 = pr_meta::iptc::app13_idobelyeggel(
        &fotoshop_blokkok,
        iptc_datum.as_bytes(),
        iptc_ido.as_bytes(),
        &md5,
    )?;
    let elso_fotoshop = fotoshop_helyek.first().copied();
    let mut utana = Vec::with_capacity(szegmensek.len() + uj_app13.len());
    for (i, seg) in szegmensek.into_iter().enumerate() {
        if Some(i) == elso_fotoshop {
            for darab in &uj_app13 {
                utana.push((0xed, darab.clone()));
            }
        }
        if !fotoshop_helyek.contains(&i) {
            utana.push(seg);
        }
    }
    if elso_fotoshop.is_none() {
        for darab in uj_app13 {
            utana.push((0xed, darab));
        }
    }

    utana.sort_by_key(|(j, adat)| szegmens_prioritas(*j, adat));

    let mut ki = Vec::with_capacity(bajtok.len() + 1024);
    ki.extend_from_slice(&[0xff, 0xd8]);
    for (_, seg) in utana {
        ki.extend_from_slice(&seg);
    }
    ki.extend_from_slice(bajtok.get(sos..)?);
    Some(ki)
}

fn ideiglenes_ut(forras: &Path) -> PathBuf {
    let mut nev = forras.as_os_str().to_os_string();
    nev.push(".tmp");
    PathBuf::from(nev)
}

/// A megőrzendő fájlidők (Windowson a létrehozási idő is).
fn eredeti_idok(meta: &fs::Metadata) -> FileTimes {
    let mut idok = FileTimes::new();
    if let Ok(hozzaferes) = meta.accessed() {
        idok = idok.set_accessed(hozzaferes);
    }
    if let Ok(modositas) = meta.modified() {
        idok = idok.set_modified(modositas);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::FileTimesExt;
        if let Ok(letrehozas) = meta.created() {
            idok = idok.set_created(letrehozas);
        }
    }
    idok
}

/// Sikertelen EXIF-írásnál a PicasaPy Windowson a létrehozási időt a beállított időre állítja.
#[cfg(windows)]
fn letrehozasi_ido_celra(ut: &Path, unix_mp: i64) {
    use std::os::windows::fs::{FileTimesExt, OpenOptionsExt};
    const FILE_WRITE_ATTRIBUTES: u32 = 0x0100;
    let Ok(mp) = u64::try_from(unix_mp) else {
        return;
    };
    let idok =
        FileTimes::new().set_created(std::time::UNIX_EPOCH + std::time::Duration::from_secs(mp));
    // csak attribútumírás: írásvédett fájlon is megy
    if let Err(hiba) = File::options()
        .access_mode(FILE_WRITE_ATTRIBUTES)
        .open(ut)
        .and_then(|fajl| fajl.set_times(idok))
    {
        crate::naplo(&format!("{}: {hiba}", ut.display()));
    }
}

#[cfg(not(windows))]
fn letrehozasi_ido_celra(_ut: &Path, _unix_mp: i64) {}

fn jpeg_e(ut: &Path) -> Result<(), String> {
    let mut eleje = [0u8; 2];
    File::open(ut)
        .and_then(|mut fajl| fajl.read_exact(&mut eleje))
        .map_err(|h| h.to_string())?;
    if eleje == [0xff, 0xd8] {
        Ok(())
    } else {
        Err("nem JPEG".to_owned())
    }
}

/// Az eredeti fájlidők visszaállítása a cserére váró fájlon. A hiba csak naplóba kerül,
/// a köteg folytatódik, mint a PicasaPy `_restore_photo_file_times` útján (#1018).
fn fajlidok_visszaallitasa(fajl: &File, idok: FileTimes, ut: &Path) {
    let eredmeny = if fajlido_hiba_tesztben() {
        Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "nincs jogosultság",
        ))
    } else {
        fajl.set_times(idok)
    };
    if let Err(hiba) = eredmeny {
        let szoveg = format!(
            "a fájlidők visszaállítása sikertelen: {}: {hiba}",
            ut.display()
        );
        #[cfg(test)]
        TESZT_NAPLO.with(|naplo| naplo.borrow_mut().push(szoveg.clone()));
        crate::naplo(&szoveg);
    }
}

/// A JPEG cseréje `.tmp` + `sync_all` + `rename` úton; az új méret.
fn exif_csere(
    ut: &Path,
    meta: &fs::Metadata,
    cel: Idopont,
    helyi: HelyiIdo,
) -> Result<u64, String> {
    // a videót és a többi nem JPEG-et ne olvassuk be egészben
    jpeg_e(ut)?;
    // Windowson a PicasaPy `os.replace`-e írásvédett célra hibázik
    if cfg!(windows) && meta.permissions().readonly() {
        return Err("a fájl írásvédett".to_owned());
    }
    let beolvasott = fs::read(ut).map_err(|h| h.to_string())?;
    let uj_bajtok = jpeg_idobelyeg_beirva(&beolvasott, cel, helyi)
        .ok_or_else(|| "érvénytelen vagy hibás JPEG metaadat".to_owned())?;

    let temp = ideiglenes_ut(ut);
    let csere = (|| -> Result<(), String> {
        let mut fajl = File::create(&temp).map_err(|h| h.to_string())?;
        fajl.write_all(&uj_bajtok).map_err(|h| h.to_string())?;
        // az átnevezés a fájlidőket viszi magával; a beállításuk hibája nem állítja meg az írást
        fajlidok_visszaallitasa(&fajl, eredeti_idok(meta), ut);
        fajl.sync_all().map_err(|h| h.to_string())?;
        megszakitas_tesztben()?;
        if let Err(hiba) = fs::set_permissions(&temp, meta.permissions()) {
            crate::naplo(&format!("{}: {hiba}", temp.display()));
        }
        fs::rename(&temp, ut).map_err(|h| h.to_string())
    })();
    if csere.is_err() {
        let _ = fs::remove_file(&temp);
    }
    csere?;
    u64::try_from(uj_bajtok.len()).map_err(|h| h.to_string())
}

/// Az útvonal jelsora: a nem UTF-8 bájt a Python alakjában, külön jelként áll (#1018).
#[cfg(unix)]
fn ut_jelsor(ut: &Path) -> Vec<u32> {
    use std::os::unix::ffi::OsStrExt;
    let bajtok = ut.as_os_str().as_bytes();
    let mut jelek = Vec::new();
    let mut i = 0;
    while i < bajtok.len() {
        let jel = (1..=4)
            .filter_map(|hossz| bajtok.get(i..i + hossz))
            .find_map(|resz| {
                std::str::from_utf8(resz)
                    .ok()?
                    .chars()
                    .next()
                    .map(|c| (c, resz.len()))
            });
        match jel {
            Some((jel, hossz)) => {
                jelek.push(jel as u32);
                i += hossz;
            }
            None => {
                jelek.push(0xdc00 + u32::from(bajtok[i]));
                i += 1;
            }
        }
    }
    jelek
}

#[cfg(not(unix))]
fn ut_jelsor(ut: &Path) -> Vec<u32> {
    ut.display()
        .to_string()
        .chars()
        .map(|jel| jel as u32)
        .collect()
}

/// Az útvonal a Python `repr` alakjában (#1018): aposztrófos névnél dupla idézőjel,
/// a nem nyomtatható jelek kilépő alakban.
fn python_ut_repr(ut: &Path) -> String {
    let jelek = ut_jelsor(ut);
    let idezo = if jelek.contains(&0x27) && !jelek.contains(&0x22) {
        '"'
    } else {
        '\''
    };
    let mut alak = String::from(idezo);
    for jel in jelek {
        match jel {
            0x5c => alak.push_str("\\\\"),
            0x0a => alak.push_str("\\n"),
            0x0d => alak.push_str("\\r"),
            0x09 => alak.push_str("\\t"),
            _ if jel < 0x20
                || matches!(jel, 0x7f..=0x9f | 0xa0 | 0xad | 0x2000..=0x200f | 0x2028 | 0x2029 | 0x3000 | 0xfeff | 0xdc80..=0xdcff) =>
            {
                if jel <= 0xff {
                    alak.push_str(&format!("\\x{jel:02x}"));
                } else if jel <= 0xffff {
                    alak.push_str(&format!("\\u{jel:04x}"));
                } else {
                    alak.push_str(&format!("\\U{jel:08x}"));
                }
            }
            _ if jel == u32::from(idezo as u8) => {
                alak.push('\\');
                alak.push(idezo);
            }
            _ => alak.extend(char::from_u32(jel)),
        }
    }
    alak.push(idezo);
    alak
}

/// A hiányzó fájl üzenete a PicasaPy `str(OSError)` alakjában (#1018).
fn python_os_hiba(hiba: &std::io::Error, ut: &Path) -> String {
    let jel = if cfg!(windows) { "WinError" } else { "Errno" };
    let szoveg = hiba.to_string();
    match hiba.raw_os_error() {
        Some(kod) => {
            let ok = szoveg
                .strip_suffix(&format!(" (os error {kod})"))
                .unwrap_or(&szoveg);
            // a Python a Windows-hibaszöveg záró pontját levágja (#1018)
            let ok = if cfg!(windows) {
                ok.trim_end().strip_suffix('.').unwrap_or(ok)
            } else {
                ok
            };
            format!("[{jel} {kod}] {ok}: {}", python_ut_repr(ut))
        }
        None => format!("{szoveg}: {}", python_ut_repr(ut)),
    }
}

/// Egy kép dátumának kiírása. Hiba csak akkor, ha a fájl nem is látszik (a PicasaPy is ekkor
/// jelez); minden írási hiba `IndexFeluliras`.
pub fn kep_idobelyeg_iras(
    ut: &Path,
    cel: Idopont,
    helyi: HelyiIdo,
) -> Result<IrasEredmeny, String> {
    let meta = fs::metadata(ut).map_err(|h| python_os_hiba(&h, ut))?;
    let taken_at = iso_alak(cel);
    match exif_csere(ut, &meta, cel, helyi) {
        Ok(uj_meret) => Ok(IrasEredmeny::ExifFrissitve {
            ut: ut.to_path_buf(),
            uj_meret,
            taken_at,
        }),
        Err(hiba) => {
            crate::naplo(&format!("dátumírás az indexbe, {}: {hiba}", ut.display()));
            letrehozasi_ido_celra(ut, helyi.unix_mp);
            Ok(IrasEredmeny::IndexFeluliras {
                ut: ut.to_path_buf(),
                taken_at,
            })
        }
    }
}

/// Egy kép dátumának kiírása és az indexnek szóló változás; `None`, ha a kép nem írható ki.
fn kep_frissites(
    ut: &Path,
    cel: Idopont,
    hibak: &mut Vec<String>,
    megall: &mut bool,
) -> Option<pr_index::IdobelyegFrissites> {
    let Some(helyi) = helyi_ido(cel, helyi_eltolas) else {
        hibak.push(format!(
            "{}: a dátum a tartományon kívül esik",
            ut.display()
        ));
        return None;
    };
    match kep_idobelyeg_iras(ut, cel, helyi) {
        Ok(IrasEredmeny::ExifFrissitve {
            ut,
            uj_meret,
            taken_at,
        }) => Some(pr_index::IdobelyegFrissites {
            ut,
            exif_frissult: true,
            uj_meret: Some(uj_meret),
            taken_at,
        }),
        Ok(IrasEredmeny::IndexFeluliras { ut, taken_at }) => Some(pr_index::IdobelyegFrissites {
            ut,
            exif_frissult: false,
            uj_meret: None,
            taken_at,
        }),
        Err(hiba) => {
            // hiányzó fájlnál a PicasaPy kötege megáll, egyetlen üzenettel (#1018)
            hibak.push(hiba);
            *megall = true;
            None
        }
    }
}

/// Az indexhiba csak naplóba kerül, felületi üzenet nem jön belőle (#1018).
fn index_naplo(hiba: pr_index::Hiba, index_ut: &Path) {
    let szoveg = format!("dátumírás, {}: {hiba}", index_ut.display());
    #[cfg(test)]
    TESZT_NAPLO.with(|naplo| naplo.borrow_mut().push(szoveg.clone()));
    crate::naplo(&szoveg);
}

#[cfg(test)]
thread_local! {
    static TESZT_NAPLO: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// A megnyitott index, amelyben a kép már elavultnak van jelölve.
fn elojelolt_index(ut: &Path, index_ut: &Path) -> Result<pr_index::Index, ()> {
    let naploz = |hiba| index_naplo(hiba, index_ut);
    let mut index = pr_index::Index::megnyit(index_ut).map_err(naploz)?;
    index.idobelyeg_elojelol(ut).map_err(naploz)?;
    Ok(index)
}

/// Egy kép kiírása és indexelése. A régi sor olvasásától az új írásáig az index közös sorában
/// fut, hogy a kereső közben ne írhassa felül. A fájl cseréje előtt a sor elavultnak jelölődik:
/// hiba vagy leállás után a következő bejárás újraolvassa a képet. Visszatérés: a kiírt kép és
/// hogy a köteg megáll-e; indexhibánál megáll, de csak napló jön (#1018).
fn egy_kep_irasa(
    ut: &Path,
    cel: Idopont,
    index_ut: Option<&Path>,
    hibak: &mut Vec<String>,
) -> (Option<pr_index::IdobelyegFrissites>, bool) {
    let mut megall = false;
    let Some(index_ut) = index_ut else {
        let frissites = kep_frissites(ut, cel, hibak, &mut megall);
        return (frissites, megall);
    };
    let _sor = crate::index_sor::sorra_var(index_ut);
    // jelölés nélkül a fájlhoz sem nyúlunk: az index csendben elmaradhatna tőle
    let mut index = match elojelolt_index(ut, index_ut) {
        Ok(index) => index,
        Err(()) => return (None, true),
    };
    let Some(frissites) = kep_frissites(ut, cel, hibak, &mut megall) else {
        return (None, megall);
    };
    let index_hiba = indexiras_tesztben()
        .then(|| index.idobelyegeket_frissit(std::slice::from_ref(&frissites)))
        .and_then(Result::err)
        .map(|hiba| index_naplo(hiba, index_ut));
    (Some(frissites), index_hiba.is_some())
}

/// Több kép soros feldolgozása háttérszálon. Az index képenként frissül (PicasaPy
/// `timestamp_controller.py` `write_file`), hogy félbeszakadt kötegnél is a már átírt képek új
/// idejét adja. A `folytathato` minden kép előtt fut; `false` esetén új kép már nem kezdődik.
pub fn koteg_iras(
    kepek: &[(PathBuf, Idopont)],
    gyorstar: Option<&Path>,
    mut folytathato: impl FnMut(usize, usize) -> bool,
) -> KotegEredmeny {
    let mut eredmeny = KotegEredmeny::default();
    let index_ut = gyorstar.map(|gyorstar| gyorstar.join(crate::munkasok::INDEX_FAJL));
    for (i, (ut, cel)) in kepek.iter().enumerate() {
        if !folytathato(i + 1, kepek.len()) {
            break;
        }
        let (frissites, megall) = egy_kep_irasa(ut, *cel, index_ut.as_deref(), &mut eredmeny.hibak);
        eredmeny.frissitesek.extend(frissites);
        // hiányzó fájlnál és indexhibánál a PicasaPy kötege megáll (`_run_photo_writes`)
        if megall {
            break;
        }
    }
    eredmeny
}

#[cfg(test)]
#[path = "idobelyeg_iras_tesztek.rs"]
mod tesztek;
