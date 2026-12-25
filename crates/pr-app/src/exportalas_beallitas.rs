//! Az Exportálás párbeszéd megőrzött beállításai és a mappanév szűrése (#738).
//! A kulcsok a PicasaPy `app/export_prefs.py` modulból valók, a mentés csak elfogadáskor történik.
use crate::beallitas_tar::{self, BeallitasIro};
use crate::mappalista_nezet::TaroltErtek;
use std::path::{Path, PathBuf};
use std::rc::Rc;
/// A választott hely kulcsa: külön mentődik, csak az elindult exportnál.
const HELY_KULCS: &str = "export/defaultpath";
fn tarol(
    ertekek: Vec<(&'static str, TaroltErtek)>,
    iro: Option<&Rc<BeallitasIro>>,
    gyorstar: Option<&Path>,
) {
    if let Some(iro) = iro {
        iro.ment(ertekek);
    } else if let Some(gyorstar) = gyorstar {
        let gyorstar = gyorstar.to_path_buf();
        std::thread::spawn(move || {
            let _ = beallitas_tar::kiir(&gyorstar, &ertekek);
        });
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportBeallitasok {
    pub hely: String,
    pub meret_index: usize,
    pub sajat_meret: u32,
    pub atmeretezes: bool,
    pub minoseg_fokozat: usize,
    pub minoseg: u32,
    pub teljes_film: bool,
    pub szamok: bool,
    pub vizjel: bool,
    pub vizjel_szoveg: String,
}
impl Default for ExportBeallitasok {
    fn default() -> Self {
        Self {
            hely: String::new(),
            meret_index: 3,
            sajat_meret: 800,
            atmeretezes: true,
            minoseg_fokozat: 0,
            minoseg: 85,
            teljes_film: false,
            szamok: false,
            vizjel: false,
            vizjel_szoveg: String::new(),
        }
    }
}
impl ExportBeallitasok {
    pub fn beolvas(gyorstar: &Path) -> Self {
        let alap = Self::default();
        let szam = |kulcs: &str, alap_ertek: u32, also: u32, felso: u32| -> u32 {
            beallitas_tar::ertek(gyorstar, kulcs)
                .and_then(|szoveg| szoveg.trim().parse::<i64>().ok())
                .map_or(alap_ertek, |e| {
                    e.clamp(i64::from(also), i64::from(felso)) as u32
                })
        };
        let logikai = |kulcs: &str, alap_ertek: bool| -> bool {
            beallitas_tar::ertek(gyorstar, kulcs).map_or(alap_ertek, |ertek| {
                !matches!(
                    ertek.trim().to_ascii_lowercase().as_str(),
                    "" | "0" | "false" | "no"
                )
            })
        };
        Self {
            hely: beallitas_tar::ertek(gyorstar, HELY_KULCS).unwrap_or_default(),
            meret_index: szam("export/size", 3, 0, 6) as usize,
            sajat_meret: szam("export/customsize", alap.sajat_meret, 1, 100_000),
            atmeretezes: logikai("export/resize", alap.atmeretezes),
            minoseg_fokozat: szam("export/qualitytype", 0, 0, 4) as usize,
            minoseg: szam("export/quality", alap.minoseg, 0, 100),
            teljes_film: logikai("export/moviefull", alap.teljes_film),
            szamok: logikai("export/addnumbers", alap.szamok),
            vizjel: logikai("export/watermark", alap.vizjel),
            vizjel_szoveg: beallitas_tar::ertek(gyorstar, "export/watermarktext")
                .map(|sz| sz.replace("%20", " ").replace("%25", "%"))
                .unwrap_or_default(),
        }
    }
    /// A kilenc beállítás mentése a hely nélkül (PicasaPy `saveExportSettings`).
    pub fn ment(&self, iro: Option<&Rc<BeallitasIro>>, gyorstar: Option<&Path>) {
        let mut ertekek = self.tarolt_ertekek();
        ertekek.retain(|(kulcs, _)| *kulcs != HELY_KULCS);
        tarol(ertekek, iro, gyorstar);
    }
    /// A választott hely mentése (PicasaPy `rememberExportLocation`).
    pub fn ment_hely(hely: &str, iro: Option<&Rc<BeallitasIro>>, gyorstar: Option<&Path>) {
        let ertek = TaroltErtek::Szoveg(hely.to_owned());
        tarol(vec![(HELY_KULCS, ertek)], iro, gyorstar);
    }
    fn tarolt_ertekek(&self) -> Vec<(&'static str, TaroltErtek)> {
        use TaroltErtek::{Logikai as L, Szoveg as S};
        let sz = |kulcs: &'static str, ertek: String| (kulcs, S(ertek));
        vec![
            sz(HELY_KULCS, self.hely.clone()),
            sz("export/size", self.meret_index.min(6).to_string()),
            sz(
                "export/customsize",
                self.sajat_meret.clamp(1, 100_000).to_string(),
            ),
            ("export/resize", L(self.atmeretezes)),
            sz(
                "export/qualitytype",
                self.minoseg_fokozat.min(4).to_string(),
            ),
            sz("export/quality", self.minoseg.min(100).to_string()),
            ("export/moviefull", L(self.teljes_film)),
            ("export/addnumbers", L(self.szamok)),
            ("export/watermark", L(self.vizjel)),
            sz(
                "export/watermarktext",
                self.vizjel_szoveg.replace('%', "%25").replace(' ', "%20"),
            ),
        ]
    }
}
pub fn szures(nev: &str, csak_szam: bool) -> String {
    nev.chars()
        .filter(|jel| {
            if csak_szam {
                jel.is_ascii_digit()
            } else {
                !matches!(jel, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
            }
        })
        .collect()
}
/// A forrásmappa híján ajánlott név (a leírás 12.1 pontja).
pub const ALAP_MAPPANEV: &str = "exportálás";
/// A célmappa; üres helynél nincs cél, üresre törölt névnél maga a hely (PicasaPy
/// `resolvedTargetFolder`). A csak pontokból és szóközökből álló név az alapnévre vált:
/// Windowson a helyre vagy a szülőjére mutatna, amit az ürítés letörölne.
pub fn celmappa(hely: &Path, nev: &str) -> Option<PathBuf> {
    if hely.as_os_str().is_empty() {
        return None;
    }
    let szurt = szures(nev, false);
    if szurt.is_empty() {
        return Some(hely.to_path_buf());
    }
    let ures = szurt
        .trim_matches(|c: char| c.is_whitespace() || c == '.')
        .is_empty();
    Some(hely.join(if ures { ALAP_MAPPANEV } else { szurt.as_str() }))
}
#[cfg(test)]
mod tesztek {
    use super::*;
    use crate::felulet::racs_tesztek::Proba;
    use crate::{AthelyezesAllapot, AthelyezesLap};
    use slint::platform::{Key, WindowEvent};
    use slint::ComponentHandle;
    fn f(p: &Proba) -> AthelyezesAllapot<'_> {
        p.app.global()
    }
    fn billentyu(p: &mut Proba, text: slint::SharedString) {
        for esemeny in [
            WindowEvent::KeyPressed { text: text.clone() },
            WindowEvent::KeyReleased { text },
        ] {
            p.app.window().dispatch_event(esemeny);
        }
    }
    fn gepel(p: &mut Proba, szoveg: &str) {
        for jel in szoveg.chars() {
            billentyu(p, jel.to_string().as_str().into());
        }
        p.kezelo.utem(&p.app);
    }
    fn nyit(p: &mut Proba) -> Result<(), String> {
        p.menupont_kattintas("menuFile", "menuFileExport")?;
        nyitasra_var(p)
    }
    fn nyitasra_var(p: &mut Proba) -> Result<(), String> {
        var(p, |p| f(p).get_export_nyitva())?;
        // a párbeszéd az első képkockával jön létre, ekkor kapja meg a mező a fókuszt
        p.menut_rajzol();
        p.menut_rajzol();
        Ok(())
    }
    fn var(p: &mut Proba, kesz: impl Fn(&Proba) -> bool) -> Result<(), String> {
        // legfeljebb 10 mp: a valódi export terhelt gépen egy másodpercnél tovább tart
        for _ in 0..2000 {
            p.kezelo.utem(&p.app);
            if kesz(p) {
                return Ok(());
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        Err("a várt állapot nem állt elő".to_owned())
    }
    /// Új programpéldány ugyanazzal a beállításfájllal: a vízjel szövege megmaradt, a `..` az
    /// `exportálás` mappára mutat, üres helynél az Exportálás tiltott.
    fn ujrainditas_utan(hely: &Path, gyorstar: PathBuf, forras: PathBuf) -> Result<(), String> {
        let mut p = Proba::uj_gyorstarral(680, gyorstar)?;
        p.kezelo.allapot.borrow_mut().fotok[0].ut = forras;
        p.kep_kattintas(0, &[])?;
        p.kezelo.utem(&p.app);
        nyit(&mut p)?;
        assert_eq!(f(&p).get_export_vizjel_szoveg(), " sajat nev ");
        gepel(&mut p, "..");
        assert_eq!(f(&p).get_export_nev(), "..");
        assert_eq!(celmappa(hely, ""), Some(hely.to_path_buf()));
        for nev in ["..", "...", " . "] {
            assert_eq!(
                celmappa(hely, nev),
                Some(hely.join("exportálás")),
                "{nev:?}"
            );
        }
        f(&p).set_export_hely("".into());
        p.kattint(666.0, 532.0, &[]); // üres helynél az Exportálás tiltott
        assert!(f(&p).get_export_nyitva());
        billentyu(&mut p, Key::Escape.into());
        p.kezelo.utem(&p.app);
        assert!(!f(&p).get_export_nyitva());
        Ok(())
    }
    #[test]
    fn megnyitas_fokusz_szures_megse_mentes_ures_nev() -> Result<(), String> {
        let gyoker =
            std::env::temp_dir().join(format!("pr-export-738-5-ui-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&gyoker);
        let forras = gyoker.join("album").join("0.jpg");
        std::fs::create_dir_all(gyoker.join("album")).map_err(|h| h.to_string())?;
        image::RgbImage::from_pixel(320, 240, image::Rgb([200, 30, 30]))
            .save(&forras)
            .map_err(|h| h.to_string())?;
        let gyorstar = gyoker.join("gyorstar");
        let tarolt = ExportBeallitasok {
            hely: gyoker.join("cel").to_string_lossy().into_owned(),
            meret_index: 5,
            sajat_meret: 640,
            atmeretezes: false,
            minoseg_fokozat: 4,
            minoseg: 70,
            teljes_film: true,
            szamok: true,
            vizjel: true,
            vizjel_szoveg: " sajat nev ".to_owned(),
        };
        std::fs::create_dir_all(&gyorstar).map_err(|h| h.to_string())?;
        std::fs::write(
            gyorstar.join("beallitasok.ini"),
            "export/size=99\nexport/customsize=abc\nexport/quality=-5\nexport/qualitytype=9\n",
        )
        .map_err(|h| h.to_string())?;
        let serult = ExportBeallitasok::beolvas(&gyorstar);
        assert_eq!(
            (
                serult.meret_index,
                serult.sajat_meret,
                serult.minoseg,
                serult.minoseg_fokozat
            ),
            (6, 800, 0, 4)
        );
        beallitas_tar::kiir(&gyorstar, &tarolt.tarolt_ertekek())?;
        let mut p = Proba::uj_beallitassal(680, Some(BeallitasIro::indit(gyorstar.clone())))?;
        p.kezelo.gyorstar = Some(gyorstar.clone());
        p.kezelo.allapot.borrow_mut().fotok[0].ut = forras.clone();
        p.kep_kattintas(0, &[])?;
        p.kezelo.utem(&p.app);
        nyit(&mut p)?;
        assert_eq!(
            (
                f(&p).get_export_hely().as_str(),
                f(&p).get_export_meret_index(),
                f(&p).get_export_meret().as_str(),
                f(&p).get_export_minoseg(),
                f(&p).get_export_egyeni(),
                f(&p).get_export_vizjel_szoveg().as_str()
            ),
            (tarolt.hely.as_str(), 5, "640", 4, 70, " sajat nev ")
        );
        gepel(&mut p, "abc"); // a névmező fókuszban, tartalma kijelölve
        assert_eq!(f(&p).get_export_nev(), "abc");
        gepel(&mut p, "\\/:*?\"< >|".replace(' ', "").as_str()); // mind a kilenc tiltott jel
        assert_eq!(f(&p).get_export_nev(), "abc");
        billentyu(&mut p, Key::LeftArrow.into());
        gepel(&mut p, "/x"); // a kurzor helyben marad a tiltott jelnél
        assert_eq!(f(&p).get_export_nev(), "abxc");
        p.kattint(407.0, 299.0, &[]); // eredeti méretnél a méretmező tiltott
        gepel(&mut p, "7");
        assert_eq!(f(&p).get_export_meret(), "640");
        p.kattint(361.0, 270.0, &[]); // Átméretezés
        p.kattint(407.0, 299.0, &[]); // a méretmező csak számjegyet fogad, a törlés működik
        gepel(&mut p, "a1b2");
        assert_eq!(f(&p).get_export_meret(), "64012");
        billentyu(&mut p, Key::Backspace.into());
        billentyu(&mut p, Key::Home.into());
        billentyu(&mut p, Key::Delete.into());
        assert_eq!(f(&p).get_export_meret(), "401");
        // a vízjel jelölője átkapcsolható, a mezője szerkeszthető
        p.kattint(358.0, 436.0, &[]);
        assert!(!f(&p).get_export_vizjel(), "a jelölő nem váltott ki");
        p.kattint(358.0, 436.0, &[]);
        assert!(f(&p).get_export_vizjel(), "a jelölő nem váltott vissza");
        p.kattint(575.0, 467.0, &[]);
        gepel(&mut p, "z");
        assert!(
            f(&p).get_export_vizjel_szoveg().contains('z'),
            "a mező nem szerkeszthető"
        );
        p.kattint(358.0, 202.0, &[]); // a számok jelölője ki, majd Mégse
        p.kattint(758.0, 532.0, &[]);
        assert!(!f(&p).get_export_nyitva());
        std::thread::sleep(std::time::Duration::from_millis(50));
        assert_eq!(ExportBeallitasok::beolvas(&gyorstar), tarolt);
        p.kattint(642.0, 653.0, &[]); // másodszor a tálca Exportálás gombjával
        nyitasra_var(&mut p)?;
        assert!(f(&p).get_export_sorszamozas());
        let ures = gyoker.join("ures");
        std::fs::create_dir_all(&ures).map_err(|h| h.to_string())?;
        f(&p).set_export_hely(ures.to_string_lossy().into_owned().into());
        f(&p).set_export_atmeretez(true);
        f(&p).set_export_meret("0".into()); // 800-ként tárolódik

        // üres név: maga a hely
        f(&p).set_export_nev("".into());
        // forgatás kell, különben a motor bájthűen másol, és a beállítás nem látszik a kimeneten
        std::fs::write(
            forras.with_file_name(".picasa.ini"),
            "[0.jpg]\nrotate=rotate(1)\n",
        )
        .map_err(|h| h.to_string())?;
        p.kattint(666.0, 532.0, &[]);
        var(&mut p, |p| f(p).get_lap() == AthelyezesLap::Osszegzes)?;
        let exportalt = ures.join("1-0.jpg"); // a sorszám a fájlnéven látszik
        assert!(exportalt.is_file());
        let kep = image::open(&exportalt)
            .map_err(|h| h.to_string())?
            .to_rgb8();
        // a tárolt jelölő hat: a fehér felirat a jobb alsó sarokban van, a kép többi része piros
        let feherek: Vec<(u32, u32)> = kep
            .enumerate_pixels()
            .filter(|(_, _, px)| px.0[1] > 150)
            .map(|(x, y, _)| (x, y))
            .collect();
        assert!(!feherek.is_empty(), "a vízjel nem került a képre");
        assert!(
            feherek
                .iter()
                .all(|&(x, y)| x > kep.width() / 3 && y > kep.height() * 3 / 4),
            "a vízjel nem a jobb alsó sarokban van"
        );
        let bajtok = std::fs::read(&exportalt).map_err(|h| h.to_string())?;
        let dqt = bajtok
            .windows(2)
            .position(|w| w == [0xff, 0xdb])
            .ok_or("nincs kvantálási tábla")?;
        assert_eq!(bajtok[dqt + 5], 10, "a 70-es minőség táblája"); // 16*60/100 kerekítve
        let elfogadott = ExportBeallitasok {
            hely: ures.to_string_lossy().into_owned(),
            sajat_meret: 800,
            atmeretezes: true,
            ..tarolt
        };
        for _ in 0..200 {
            if ExportBeallitasok::beolvas(&gyorstar) == elfogadott {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(ExportBeallitasok::beolvas(&gyorstar), elfogadott);
        drop(p);
        // újraindítás: a felület szálanként egyszer indítható, ezért új szálon
        let hely = gyoker.clone();
        std::thread::spawn(move || ujrainditas_utan(&hely, gyorstar, forras))
            .join()
            .map_err(|_| "az újraindított program próbája megállt".to_owned())??;
        let _ = std::fs::remove_dir_all(&gyoker);
        Ok(())
    }
}
