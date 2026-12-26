//! Háttérmunkás a Tulajdonságok panelhez (#905).
//!
//! A kép/videó fejlécét, a `.picasa.ini`-t és a központi `contacts.xml`-t kizárólag ez a
//! külön szál olvassa; gyors lapozáskor a régebbi függő kéréseket átugorja, sérült vagy
//! olvashatatlan fájlnál nem akad el.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Sender};
use std::time::UNIX_EPOCH;

use pr_index::AllapotAdat;
use pr_meta::tulajdonsag::TulajdonsagMetaadat;

use crate::munkasok::Eredmeny;
use crate::tulajdonsag_formazas::{ini_szemelyek, tulajdonsag_sorok, TulajdonsagForras};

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
    // Windowson a helyi idő külön folyamat indítása, ezért csak index nélküli képnél kell (videónál nincs dátumsor)
    let indexelt_ido = keres.allapot.as_ref().is_some_and(|a| {
        let van = |ido: &Option<String>| ido.as_deref().is_some_and(|i| !i.is_empty());
        van(&a.felveteli_ido) || a.fajl_ido_pozitiv && van(&a.fajl_ido)
    });
    let fajl_ido_tartalek = fajl_meta
        .as_ref()
        .filter(|_| !indexelt_ido && !keres.video)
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
    olvas_videofolyambol(fajl, kiterjesztes.as_deref())
}

fn olvas_videofolyambol(
    mut fajl: impl Read + Seek,
    kiterjesztes: Option<&str>,
) -> pr_meta::video::VideoMetadata {
    let alap = || pr_meta::video::olvas(&[], kiterjesztes);
    let Ok(fajl_hossz) = fajl.seek(SeekFrom::End(0)) else {
        return alap();
    };
    let mut hely = 0_u64;
    while hely.checked_add(8).is_some_and(|vege| vege <= fajl_hossz) {
        if fajl.seek(SeekFrom::Start(hely)).is_err() {
            return alap();
        }
        let mut fejlec = [0_u8; 8];
        if fajl.read_exact(&mut fejlec).is_err() {
            return alap();
        }
        let meret32 = u32::from_be_bytes([fejlec[0], fejlec[1], fejlec[2], fejlec[3]]);
        let (atom_hossz, fejlec_hossz) = match meret32 {
            0 => (fajl_hossz.saturating_sub(hely), 8_u64),
            1 => {
                let mut kiterjesztett = [0_u8; 8];
                if fajl.read_exact(&mut kiterjesztett).is_err() {
                    return alap();
                }
                (u64::from_be_bytes(kiterjesztett), 16_u64)
            }
            _ => (u64::from(meret32), 8_u64),
        };
        if atom_hossz < fejlec_hossz {
            return alap();
        }
        let Some(atom_vege) = hely.checked_add(atom_hossz) else {
            return alap();
        };
        if atom_vege > fajl_hossz {
            return alap();
        }
        if &fejlec[4..8] == b"moov" {
            let adat_hossz = atom_hossz - fejlec_hossz;
            let Ok(adat_hossz_usize) = usize::try_from(adat_hossz) else {
                return alap();
            };
            let mut moov_fejlec = Vec::new();
            if let Some(meret32) = adat_hossz
                .checked_add(8)
                .and_then(|meret| u32::try_from(meret).ok())
            {
                moov_fejlec.extend_from_slice(&meret32.to_be_bytes());
                moov_fejlec.extend_from_slice(b"moov");
            } else {
                let Some(meret64) = adat_hossz.checked_add(16) else {
                    return alap();
                };
                moov_fejlec.extend_from_slice(&1_u32.to_be_bytes());
                moov_fejlec.extend_from_slice(b"moov");
                moov_fejlec.extend_from_slice(&meret64.to_be_bytes());
            }
            let Some(teljes_hossz) = adat_hossz_usize.checked_add(moov_fejlec.len()) else {
                return alap();
            };
            let adat_offset = moov_fejlec.len();
            let mut moov = Vec::new();
            if moov.try_reserve_exact(teljes_hossz).is_err() {
                return alap();
            }
            moov.extend_from_slice(&moov_fejlec);
            moov.resize(teljes_hossz, 0);
            if fajl.seek(SeekFrom::Start(hely + fejlec_hossz)).is_err()
                || fajl.read_exact(&mut moov[adat_offset..]).is_err()
            {
                return alap();
            }
            return pr_meta::video::olvas(&moov, kiterjesztes);
        }
        hely = atom_vege;
    }
    alap()
}

fn olvas_ini_szemelyeket(foto_ut: &Path, gyorstar: &Path) -> Vec<String> {
    let (Some(mappa), Some(fajlnev)) = (
        foto_ut.parent(),
        foto_ut.file_name().and_then(|n| n.to_str()),
    ) else {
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

/// Zónafájl nélkül (Windowson) a rendszertől kérdezett eltolás.
fn helyi_eltolas(utc_mp: i64) -> i64 {
    pr_index::helyi_eltolas(utc_mp).map_or_else(
        || crate::exportalas::metaadat::helyi_eltolas(utc_mp),
        i64::from,
    )
}

fn unix_helyi_iso(utc_mp: i64) -> Option<String> {
    let helyi = utc_mp.checked_add(helyi_eltolas(utc_mp))?;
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

#[cfg(test)]
#[path = "tulajdonsag_905_sorok_tesztek.rs"]
pub(crate) mod tulajdonsag_905_sorok;

#[cfg(test)]
mod tesztek {
    use super::*;
    use std::io::Write;

    #[test]
    fn a_video_moov_atomja_tizenhat_mib_felett_is_olvashato() -> std::io::Result<()> {
        let munkafa = Path::new(env!("CARGO_MANIFEST_DIR"));
        let ideiglenes = munkafa.join("../../.tmp");
        std::fs::create_dir_all(&ideiglenes)?;
        let ut = ideiglenes.join(format!("tulajdonsag-video-{}.mp4", std::process::id()));
        let mut fajl = File::create(&ut)?;
        let mdat_hossz = 16 * 1024 * 1024;
        fajl.write_all(&20_u32.to_be_bytes())?;
        fajl.write_all(b"ftypisom")?;
        fajl.write_all(&0_u32.to_be_bytes())?;
        fajl.write_all(b"isom")?;
        fajl.write_all(&((mdat_hossz + 8) as u32).to_be_bytes())?;
        fajl.write_all(b"mdat")?;
        let blokk = [0_u8; 64 * 1024];
        for _ in 0..mdat_hossz / blokk.len() {
            fajl.write_all(&blokk)?;
        }
        fajl.write_all(&36_u32.to_be_bytes())?;
        fajl.write_all(b"moov")?;
        fajl.write_all(&28_u32.to_be_bytes())?;
        fajl.write_all(b"mvhd")?;
        let mut mvhd = Vec::from([0_u8; 4]);
        mvhd.extend_from_slice(&0_u32.to_be_bytes());
        mvhd.extend_from_slice(&0_u32.to_be_bytes());
        mvhd.extend_from_slice(&1000_u32.to_be_bytes());
        mvhd.extend_from_slice(&7000_u32.to_be_bytes());
        fajl.write_all(&mvhd)?;
        fajl.flush()?;
        drop(fajl);

        let meta = olvas_videot(&ut);
        fs::remove_file(ut)?;

        assert_eq!(meta.duration_seconds, Some(7.0));
        Ok(())
    }
}
