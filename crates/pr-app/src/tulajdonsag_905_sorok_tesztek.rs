//! #905: a PicaRust sorai a futó PicasaPy panelének soraival (`referencia/picasapy-tulajdonsagok/`).

use std::collections::HashMap;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, UNIX_EPOCH};

use super::{feldolgoz, helyi_eltolas, TulajdonsagKeres};
use crate::kepernyokep::picasapy_referencia_fajl;

const MAPPA: &str = "905-minta";
/// A referenciában a valódi mappa helyén álló semleges útvonal (`tulajdonsag_kep_picasapy.py`).
pub(crate) const SEMLEGES: &str = "/kepek/905-minta";
const FAJLOK: [&str; 3] = ["01_minta.jpg", "02_ures.png", "03_klip.mp4"];
/// 2024-07-20 12:00:00 helyi idő, az 1970-01-01-től számolt „naiv" másodpercekben; a
/// PicasaPy-mérés ugyanezeket a fájlidőket állítja be.
const IDO_ALAP: i64 = 19_924 * 86_400 + 12 * 3_600;

static SZAMLALO: AtomicUsize = AtomicUsize::new(0);

/// A három mintafájl egy saját mappában, a PicasaPy-méréssel azonos fájlidőkkel.
pub(crate) struct Minta(PathBuf);

impl Drop for Minta {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn hiba(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// Egy referenciafájl a `picasapy-tulajdonsagok` készletből.
pub(crate) fn referencia(nev: &str) -> Result<PathBuf, String> {
    picasapy_referencia_fajl(&format!("picasapy-tulajdonsagok/{nev}"))
}

impl Minta {
    pub(crate) fn uj(nev: &str) -> Result<Self, String> {
        let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or("nem található a munkafa gyökere")?
            .join(".tmp")
            .join(format!(
                "pr-905-{nev}-{}-{}",
                std::process::id(),
                SZAMLALO.fetch_add(1, Ordering::SeqCst)
            ));
        let minta = Self(gyoker);
        let _ = fs::remove_dir_all(&minta.0);
        fs::create_dir_all(minta.mappa()).map_err(hiba)?;
        for (index, fajl) in FAJLOK.iter().enumerate() {
            let cel = minta.mappa().join(fajl);
            fs::copy(referencia(&format!("minta/{fajl}"))?, &cel).map_err(hiba)?;
            helyi_ido_beallit(&cel, IDO_ALAP + 60 * index as i64)?;
        }
        fs::copy(
            referencia("minta/picasa.ini")?,
            minta.mappa().join(".picasa.ini"),
        )
        .map_err(hiba)?;
        Ok(minta)
    }

    pub(crate) fn keptar(&self) -> PathBuf {
        self.0.join("keptar")
    }

    pub(crate) fn mappa(&self) -> PathBuf {
        self.keptar().join(MAPPA)
    }

    pub(crate) fn gyorstar(&self) -> PathBuf {
        self.0.join("gyorstar")
    }

    /// A valódi mappa útját a referencia semleges útvonalára cseréli.
    pub(crate) fn semlegesit(&self, ertek: &str) -> String {
        let valodi = self.mappa().display().to_string();
        if ertek.contains(&valodi) {
            // Windowson az útvonal elválasztója is más
            ertek.replace(&valodi, SEMLEGES).replace('\\', "/")
        } else {
            ertek.to_owned()
        }
    }
}

/// A fájlidőt úgy állítja, hogy helyi időben a megadott „naiv" másodperc legyen.
fn helyi_ido_beallit(ut: &Path, naiv: i64) -> Result<(), String> {
    let utc = naiv - helyi_eltolas(naiv - helyi_eltolas(naiv));
    let ido = UNIX_EPOCH + Duration::from_secs(u64::try_from(utc).map_err(hiba)?);
    File::options()
        .write(true)
        .open(ut)
        .and_then(|f| f.set_modified(ido))
        .map_err(hiba)
}

/// A referencia `(címke, érték)` sorai egy fájlhoz, vagy egy `@` kezdetű felületi mező értéke.
pub(crate) fn referencia_sorok(fajl: &str) -> Result<Vec<(String, String)>, String> {
    let szoveg = fs::read_to_string(referencia("sorok.txt")?).map_err(hiba)?;
    Ok(szoveg
        .lines()
        .filter_map(|sor| {
            let mut mezok = sor.splitn(3, '\t');
            let (nev, cimke, ertek) = (mezok.next()?, mezok.next()?, mezok.next()?);
            (nev == fajl).then(|| (cimke.to_owned(), ertek.to_owned()))
        })
        .collect())
}

#[test]
fn a_sorok_a_futo_picasapy_panel_soraival_egyeznek() -> Result<(), String> {
    let minta = Minta::uj("sorok")?;
    fs::create_dir_all(minta.gyorstar()).map_err(hiba)?;
    let mut index =
        pr_index::Index::megnyit(&minta.gyorstar().join("index.sqlite")).map_err(hiba)?;
    index
        .frissit(&pr_scan::fa_beolvas(&minta.keptar()))
        .map_err(hiba)?;
    let adatok: HashMap<PathBuf, pr_index::AllapotAdat> =
        index.allapot_adatok().map_err(hiba)?.into_iter().collect();

    let mut elteresek = Vec::new();
    for fajl in FAJLOK {
        let ut = minta.mappa().join(fajl);
        let adat = adatok
            .get(&ut)
            .cloned()
            .ok_or_else(|| format!("a(z) {fajl} nincs az indexben"))?;
        let kapott: Vec<(String, String)> = feldolgoz(&TulajdonsagKeres {
            keres_id: 1,
            meret: fs::metadata(&ut).map_err(hiba)?.len(),
            video: fajl.ends_with(".mp4"),
            foto_ut: ut,
            allapot: Some(adat),
            gyorstar: minta.gyorstar(),
        })
        .into_iter()
        .map(|(cimke, ertek)| (cimke, minta.semlegesit(&ertek)))
        .collect();
        // az eredeti Picasa magyar szövegtárában `ytImageMetadata::FilePath` = Hely,
        // `IPTC::Keywords` = Címkék; a futó magyar PicasaPy itt a nyers címkét mutatja
        let vart: Vec<(String, String)> = referencia_sorok(fajl)?
            .into_iter()
            .filter(|(cimke, _)| !cimke.starts_with('@'))
            .map(|(cimke, ertek)| {
                let cimke = match cimke.as_str() {
                    "Fájl útvonala" => "Hely".to_owned(),
                    "Kulcsszavak" => "Címkék".to_owned(),
                    _ => cimke,
                };
                (cimke, ertek)
            })
            .collect();
        assert!(!vart.is_empty(), "üres referencia: {fajl}");
        if kapott != vart {
            let hianyzik: Vec<_> = vart.iter().filter(|s| !kapott.contains(s)).collect();
            let tobblet: Vec<_> = kapott.iter().filter(|s| !vart.contains(s)).collect();
            elteresek.push(format!(
                "{fajl}\n  csak a PicasaPy-ban: {hianyzik:?}\n  csak a PicaRustban: {tobblet:?}"
            ));
        }
    }
    assert!(elteresek.is_empty(), "{}", elteresek.join("\n"));
    Ok(())
}

#[test]
fn serult_es_eltunt_fajlnal_is_megjelennek_az_alapsorok() -> Result<(), String> {
    let minta = Minta::uj("hibas")?;
    let sorai = |fajl: &str| {
        feldolgoz(&TulajdonsagKeres {
            keres_id: 1,
            meret: 7,
            video: fajl.ends_with(".mp4"),
            foto_ut: minta.mappa().join(fajl),
            allapot: None,
            gyorstar: minta.gyorstar(),
        })
    };
    let van = |sorok: &[(String, String)], cimke: &str| sorok.iter().any(|(c, _)| c == cimke);

    for fajl in ["serult.jpg", "serult.mp4"] {
        let ut = minta.mappa().join(fajl);
        fs::write(&ut, b"nem kep, nem video").map_err(hiba)?;
        helyi_ido_beallit(&ut, IDO_ALAP)?;
        let sorok = sorai(fajl);
        assert!(van(&sorok, "Hely"), "{fajl}: {sorok:?}");
        assert!(van(&sorok, "Fájlméret"), "{fajl}: {sorok:?}");
        let datum = (
            "Fájl dátuma".to_owned(),
            "2024. 07. 20. 12:00:00".to_owned(),
        );
        // a videó panelén a PicasaPy sem mutat dátumot
        assert_eq!(
            sorok.contains(&datum),
            fajl.ends_with(".jpg"),
            "{fajl}: {sorok:?}"
        );
    }

    let eltunt = sorai("eltunt.jpg");
    assert!(van(&eltunt, "Hely"), "{eltunt:?}");
    assert!(!van(&eltunt, "Fájl dátuma"), "{eltunt:?}");
    Ok(())
}
