//! Képek felvételi idejének írása a fájlba (EXIF, XMP, IPTC) és az indexbe (#912).
//!
//! A PicasaPy `timestamp_controller.py`, `timestamp_metadata.py` és `iptc_writer.py` szerint
//! dolgozik: JPEG-nél `DateTimeOriginal` + `ExifVersion`, `exif:DateTimeOriginal` XMP és
//! IPTC `1:90`/`2:55`/`2:60` + `0x0425` MD5 frissül ideiglenes fájlon (`sync_all` + `rename`)
//! az eredeti `atime`/`mtime` megőrzésével. Nem JPEG képeknél a fájl érintetlen, és az index
//! `taken_at_override` mezője frissül. A `.picasa.ini` nem változik.

use std::fs::{self, File, FileTimes};
use std::io::Write;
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
const NAPOK_1970_IG: i64 = 719_162;

/// Egy kép időmódosításának eredménye a lemezen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IrasEredmeny {
    /// JPEG-fájl EXIF/XMP/IPTC adatai frissültek az eredeti fájlidőkkel.
    ExifFrissitve {
        ut: PathBuf,
        uj_meret: u64,
        taken_at: String,
    },
    /// Nem JPEG fájl: a lemezfájl érintetlen, az index `taken_at_override`-ja kapja az értéket.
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

/// A naiv helyi időponthoz tartozó helyi UTC-eltolás másodpercben.
pub fn eltolas_idopontra(cel: Idopont) -> i64 {
    let napok = nap_sorszam(cel.nap()) - NAPOK_1970_IG;
    let becsult_helyi = napok * 86_400 + i64::from(cel.napi_masodperc());
    let elso = helyi_eltolas(becsult_helyi);
    helyi_eltolas(becsult_helyi - elso)
}

fn nap_sorszam(nap: NaptariNap) -> i64 {
    let ev = i64::from(nap.ev()) - i64::from(nap.honap() <= 2);
    let korszak = ev.div_euclid(400);
    let ev_a_korszakban = ev.rem_euclid(400);
    let honap_marciustol = (i64::from(nap.honap()) + 9) % 12;
    let nap_az_evben = (153 * honap_marciustol + 2) / 5 + i64::from(nap.nap()) - 1;
    let nap_a_korszakban =
        ev_a_korszakban * 365 + ev_a_korszakban / 4 - ev_a_korszakban / 100 + nap_az_evben;
    korszak * 146_097 + nap_a_korszakban - 719_468 + NAPOK_1970_IG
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
    while pos < bajtok.len() {
        let kezdet = pos;
        if bajtok[pos] != 0xff {
            return None;
        }
        let mut jelolo_pos = pos + 1;
        while jelolo_pos < bajtok.len() && bajtok[jelolo_pos] == 0xff {
            jelolo_pos += 1;
        }
        let &jelolo = bajtok.get(jelolo_pos)?;
        if jelolo == SOS {
            return Some((szegmensek, pos));
        }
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
    None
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

fn formazott_idok(cel: Idopont, eltolas_mp: i64) -> (String, String, String, String, String) {
    let nap = cel.nap();
    let mp = cel.napi_masodperc();
    let (ora, perc, msp) = (mp / 3_600, mp % 3_600 / 60, mp % 60);
    let abs_elt = eltolas_mp.abs();
    let (elt_o, elt_p) = (abs_elt / 3_600, abs_elt % 3_600 / 60);
    let jel = if eltolas_mp < 0 { '-' } else { '+' };
    let exif_str = format!(
        "{:04}:{:02}:{:02} {:02}:{:02}:{:02}",
        nap.ev(),
        nap.honap(),
        nap.nap(),
        ora,
        perc,
        msp
    );
    let iso_local = format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
        nap.ev(),
        nap.honap(),
        nap.nap(),
        ora,
        perc,
        msp
    );
    let xmp_iso = format!("{iso_local}{jel}{elt_o:02}:{elt_p:02}");
    let iptc_datum = format!("{:04}{:02}{:02}", nap.ev(), nap.honap(), nap.nap());
    let iptc_ido = format!("{ora:02}{perc:02}{msp:02}{jel}{elt_o:02}{elt_p:02}");
    (exif_str, iso_local, xmp_iso, iptc_datum, iptc_ido)
}

/// A JPEG bájtjainak módosítása EXIF/XMP/IPTC dátumírással és szegmens-sorrendezéssel.
pub fn jpeg_idobelyeg_beirva(bajtok: &[u8], cel: Idopont, eltolas_mp: i64) -> Option<Vec<u8>> {
    let (mut szegmensek, sos) = jpeg_szegmensek(bajtok)?;
    let (exif_str, _iso_local, xmp_iso, iptc_datum, iptc_ido) = formazott_idok(cel, eltolas_mp);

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

fn jpeg_kiterjesztes_e(ut: &Path) -> bool {
    ut.extension()
        .and_then(|k| k.to_str())
        .is_some_and(|k| matches!(k.to_ascii_lowercase().as_str(), "jpg" | "jpeg" | "jpe"))
}

/// Egy kép dátumának kiírása. JPEG-nél `.tmp` + `sync_all` + `rename` és fájlidő-visszaállítás;
/// nem JPEG-nél érintetlen fájl és `IndexFeluliras`.
pub fn kep_idobelyeg_iras(
    ut: &Path,
    cel: Idopont,
    eltolas_mp: i64,
) -> Result<IrasEredmeny, String> {
    let meta = fs::metadata(ut).map_err(|h| format!("{}: {h}", ut.display()))?;
    let (_, iso_local, _, _, _) = formazott_idok(cel, eltolas_mp);
    let beolvasott = fs::read(ut).map_err(|h| format!("{}: {h}", ut.display()))?;
    if !beolvasott.starts_with(&[0xff, 0xd8]) {
        if jpeg_kiterjesztes_e(ut) {
            return Err(format!("{}: sérült vagy nem JPEG képfájl", ut.display()));
        }
        return Ok(IrasEredmeny::IndexFeluliras {
            ut: ut.to_path_buf(),
            taken_at: iso_local,
        });
    }
    if meta.permissions().readonly() {
        return Err(format!("{}: a fájl írásvédett", ut.display()));
    }
    let uj_bajtok = jpeg_idobelyeg_beirva(&beolvasott, cel, eltolas_mp)
        .ok_or_else(|| format!("{}: érvénytelen vagy hibás JPEG metaadat", ut.display()))?;

    let temp = ideiglenes_ut(ut);
    let iras_eredmeny = (|| -> Result<u64, String> {
        let mut fajl = File::create(&temp).map_err(|h| format!("{}: {h}", temp.display()))?;
        fajl.write_all(&uj_bajtok)
            .map_err(|h| format!("{}: {h}", temp.display()))?;
        fajl.sync_all()
            .map_err(|h| format!("{}: {h}", temp.display()))?;
        megszakitas_tesztben()?;
        let _ = fs::set_permissions(&temp, meta.permissions());
        fs::rename(&temp, ut).map_err(|h| format!("{}: {h}", ut.display()))?;
        let mut idok = FileTimes::new();
        if let Ok(hozzaferes) = meta.accessed() {
            idok = idok.set_accessed(hozzaferes);
        }
        if let Ok(modositas) = meta.modified() {
            idok = idok.set_modified(modositas);
        }
        if let Ok(cel_fajl) = File::options().write(true).open(ut) {
            let _ = cel_fajl.set_times(idok);
        }
        u64::try_from(uj_bajtok.len()).map_err(|h| h.to_string())
    })();
    if iras_eredmeny.is_err() {
        let _ = fs::remove_file(&temp);
    }
    let uj_meret = iras_eredmeny?;
    Ok(IrasEredmeny::ExifFrissitve {
        ut: ut.to_path_buf(),
        uj_meret,
        taken_at: iso_local,
    })
}

/// Több kép soros feldolgozása háttérszálon: hibás/írásvédett fájlnál a többi kép elkészül,
/// az érintett indexbejegyzések pedig közös tranzakcióban frissülnek.
pub fn koteg_iras(
    kepek: &[(PathBuf, Idopont)],
    gyorstar: Option<&Path>,
    mut halad: impl FnMut(usize, usize),
) -> KotegEredmeny {
    let mut eredmeny = KotegEredmeny::default();
    let osszes = kepek.len();
    for (i, (ut, cel)) in kepek.iter().enumerate() {
        halad(i + 1, osszes);
        let eltolas = eltolas_idopontra(*cel);
        match kep_idobelyeg_iras(ut, *cel, eltolas) {
            Ok(IrasEredmeny::ExifFrissitve {
                ut,
                uj_meret,
                taken_at,
            }) => {
                eredmeny.frissitesek.push(pr_index::IdobelyegFrissites {
                    ut,
                    exif_frissult: true,
                    uj_meret: Some(uj_meret),
                    taken_at,
                });
            }
            Ok(IrasEredmeny::IndexFeluliras { ut, taken_at }) => {
                eredmeny.frissitesek.push(pr_index::IdobelyegFrissites {
                    ut,
                    exif_frissult: false,
                    uj_meret: None,
                    taken_at,
                });
            }
            Err(hiba) => {
                eredmeny.hibak.push(hiba);
            }
        }
    }
    if let Some(gyorstar) = gyorstar {
        let index_ut = gyorstar.join(crate::munkasok::INDEX_FAJL);
        let _sor = crate::index_sor::sorra_var(&index_ut);
        match pr_index::Index::megnyit(&index_ut) {
            Ok(mut index) => {
                if let Err(hiba) = index.idobelyegeket_frissit(&eredmeny.frissitesek) {
                    eredmeny
                        .hibak
                        .push(format!("Az index dátumfrissítése sikertelen: {hiba}"));
                }
            }
            Err(hiba) => {
                eredmeny
                    .hibak
                    .push(format!("Az index nem nyitható meg: {hiba}"));
            }
        }
    }
    eredmeny
}

#[cfg(test)]
#[path = "idobelyeg_iras_tesztek.rs"]
mod tesztek;
