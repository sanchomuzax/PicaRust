//! Háttérmunkás a Tulajdonságok panelhez (#905).
//!
//! A kép/videó fejlécét, a `.picasa.ini`-t és a központi `contacts.xml`-t kizárólag ez a
//! külön szál olvassa; gyors lapozáskor a régebbi függő kéréseket átugorja, sérült vagy
//! olvashatatlan fájlnál nem akad el.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufReader, Read};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Sender};
use std::time::UNIX_EPOCH;

use pr_index::AllapotAdat;
use pr_meta::tulajdonsag::TulajdonsagMetaadat;

use crate::munkasok::Eredmeny;
use crate::tulajdonsag_formazas::{ini_szemelyek, tulajdonsag_sorok, TulajdonsagForras};

const MAX_VIDEO_BAJT: u64 = 16 * 1024 * 1024;

/// A felületről a Tulajdonságok háttérszálára küldött olvasási kérés.
#[derive(Debug, Clone)]
pub struct TulajdonsagKeres {
    pub keres_id: u64,
    pub foto_ut: PathBuf,
    pub meret: u64,
    pub video: bool,
    pub allapot: Option<AllapotAdat>,
    pub gyorstar: PathBuf,
}

/// A Tulajdonságok háttérmunkása.
#[derive(Clone)]
pub struct TulajdonsagMunkas {
    ki: Sender<TulajdonsagKeres>,
}

impl TulajdonsagMunkas {
    /// Elindítja a dedikált háttérszálat.
    pub fn indit(eredmeny_ki: Sender<Eredmeny>) -> Self {
        let (ki, be) = mpsc::channel::<TulajdonsagKeres>();
        std::thread::Builder::new()
            .name("picarust-tulajdonsag".to_owned())
            .spawn(move || {
                while let Ok(mut keres) = be.recv() {
                    // Gyors lapozásnál csak a legfrissebb kérést dolgozzuk fel.
                    while let Ok(ujabb) = be.try_recv() {
                        keres = ujabb;
                    }
                    let keres_id = keres.keres_id;
                    let foto_ut = keres.foto_ut.clone();
                    let sorok = catch_unwind(AssertUnwindSafe(|| feldolgoz(&keres)))
                        .unwrap_or_else(|_| alapsorok_hibara(&keres));
                    let _ = eredmeny_ki.send(Eredmeny::Tulajdonsagok {
                        keres_id,
                        foto_ut,
                        sorok,
                    });
                }
            })
            .ok();
        Self { ki }
    }

    /// Sorba teszi a kért kép vagy videó tulajdonságainak olvasását.
    pub fn ker(&self, keres: TulajdonsagKeres) {
        let _ = self.ki.send(keres);
    }
}

fn alapsorok_hibara(keres: &TulajdonsagKeres) -> Vec<(String, String)> {
    tulajdonsag_sorok(&TulajdonsagForras {
        ut: keres.foto_ut.display().to_string(),
        meret: keres.meret,
        fajl_elerheto: false,
        allapot: keres.allapot.clone(),
        fajl_ido_tartalek: None,
        video: None,
        meta: None,
        szemelyek_ini: Vec::new(),
    })
}

pub(crate) fn feldolgoz(keres: &TulajdonsagKeres) -> Vec<(String, String)> {
    let fajl_meta = fs::metadata(&keres.foto_ut).ok();
    let fajl_elerheto = fajl_meta.as_ref().is_some_and(|m| m.is_file());
    let tenyleges_meret = fajl_meta
        .as_ref()
        .filter(|m| m.is_file())
        .map_or(keres.meret, |m| m.len());
    let fajl_ido_tartalek = fajl_meta
        .as_ref()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .and_then(|d| i64::try_from(d.as_secs()).ok())
        .and_then(unix_helyi_iso);

    let (video, meta) = if !fajl_elerheto {
        (None, None)
    } else if keres.video {
        (Some(olvas_videot(&keres.foto_ut)), None)
    } else {
        (None, Some(olvas_kepet(&keres.foto_ut)))
    };

    let szemelyek_ini = if fajl_elerheto && !keres.video {
        olvas_ini_szemelyeket(&keres.foto_ut, &keres.gyorstar)
    } else {
        Vec::new()
    };

    tulajdonsag_sorok(&TulajdonsagForras {
        ut: keres.foto_ut.display().to_string(),
        meret: tenyleges_meret,
        fajl_elerheto,
        allapot: keres.allapot.clone(),
        fajl_ido_tartalek,
        video,
        meta,
        szemelyek_ini,
    })
}

fn olvas_kepet(ut: &Path) -> TulajdonsagMetaadat {
    let Ok(fajl) = File::open(ut) else {
        return TulajdonsagMetaadat::default();
    };
    pr_meta::tulajdonsag::olvas_folyambol(BufReader::new(fajl))
}

fn olvas_videot(ut: &Path) -> pr_meta::video::VideoMetadata {
    let kiterjesztes = ut
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| format!(".{e}"));
    let Ok(fajl) = File::open(ut) else {
        return pr_meta::video::olvas(&[], kiterjesztes.as_deref());
    };
    let mut puffer = Vec::new();
    let _ = fajl.take(MAX_VIDEO_BAJT).read_to_end(&mut puffer);
    pr_meta::video::olvas(&puffer, kiterjesztes.as_deref())
}

fn olvas_ini_szemelyeket(foto_ut: &Path, gyorstar: &Path) -> Vec<String> {
    let (Some(mappa), Some(fajlnev)) = (foto_ut.parent(), foto_ut.file_name().and_then(|n| n.to_str())) else {
        return Vec::new();
    };
    let Ok(dokumentum) = pr_ini::iras::betolt_vagy_ures(&mappa.join(".picasa.ini")) else {
        return Vec::new();
    };
    let kozponti_ut = gyorstar.join("contacts").join("contacts.xml");
    let kozponti_nevek: HashMap<String, String> =
        pr_index::pmp_contacts_tar::load_contacts_xml(&kozponti_ut)
            .unwrap_or_default()
            .into_iter()
            .filter(|e| !e.person_id.is_empty() && !e.name.is_empty())
            .map(|e| (e.person_id.to_ascii_lowercase(), e.name))
            .collect();
    ini_szemelyek(&dokumentum, fajlnev, &kozponti_nevek)
}

fn unix_helyi_iso(utc_mp: i64) -> Option<String> {
    let eltolas = i64::from(pr_index::helyi_eltolas(utc_mp)?);
    let helyi = utc_mp.checked_add(eltolas)?;
    let napok = helyi.div_euclid(86_400);
    let mp_napban = helyi.rem_euclid(86_400);
    let (ev, honap, nap) = polgari_datum_unixbol(napok)?;
    let ora = mp_napban / 3_600;
    let perc = (mp_napban % 3_600) / 60;
    let mp = mp_napban % 60;
    Some(format!(
        "{ev:04}-{honap:02}-{nap:02}T{ora:02}:{perc:02}:{mp:02}"
    ))
}

fn polgari_datum_unixbol(z_nap: i64) -> Option<(i32, u8, u8)> {
    // Howard Hinnant civil_from_days keplete 1970-01-01-tol
    let z = z_nap.checked_add(719_468)?;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    let ev = i32::try_from(y + i64::from(m <= 2)).ok()?;
    let honap = u8::try_from(m).ok()?;
    let nap = u8::try_from(d).ok()?;
    Some((ev, honap, nap))
}
