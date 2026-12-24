//! Az Exportálás párbeszéd megőrzött beállításai és a mappanév szűrése (#738).
//! A kulcsok a PicasaPy `app/export_prefs.py` modulból valók, a mentés csak elfogadáskor történik.
use std::path::{Path, PathBuf};
use std::rc::Rc;

use crate::beallitas_tar::{self, BeallitasIro};
use crate::mappalista_nezet::TaroltErtek;
/// A párbeszéd kilenc beállítása és a célhely, ahogy a következő megnyitáskor vissza kell állnia.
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
    /// Beolvassa a tárolt beállításokat; háttérszálon hívandó. A sérült érték az alapra, a
    /// tartományon kívüli a tartomány szélére esik vissza, ahogy a PicasaPy teszi.
    pub fn beolvas(gyorstar: &Path) -> Self {
        let alap = Self::default();
        let szam = |kulcs: &str, alap_ertek: u32, also: u32, felso: u32| -> u32 {
            beallitas_tar::ertek(gyorstar, kulcs)
                .and_then(|szoveg| szoveg.trim().parse::<i64>().ok())
                .map(|ertek| ertek.clamp(i64::from(also), i64::from(felso)) as u32)
                .unwrap_or(alap_ertek)
        };
        let logikai = |kulcs: &str, alap_ertek: bool| -> bool {
            match beallitas_tar::ertek(gyorstar, kulcs).as_deref() {
                Some(ertek) => !matches!(
                    ertek.trim().to_ascii_lowercase().as_str(),
                    "" | "0" | "false" | "no"
                ),
                None => alap_ertek,
            }
        };
        Self {
            hely: beallitas_tar::ertek(gyorstar, "export/defaultpath").unwrap_or_default(),
            meret_index: szam("export/size", 3, 0, 6) as usize,
            sajat_meret: szam("export/customsize", alap.sajat_meret, 1, 100_000),
            atmeretezes: logikai("export/resize", alap.atmeretezes),
            minoseg_fokozat: szam("export/qualitytype", 0, 0, 4) as usize,
            minoseg: szam("export/quality", alap.minoseg, 0, 100),
            teljes_film: logikai("export/moviefull", alap.teljes_film),
            szamok: logikai("export/addnumbers", alap.szamok),
            vizjel: logikai("export/watermark", alap.vizjel),
            vizjel_szoveg: beallitas_tar::ertek(gyorstar, "export/watermarktext")
                .unwrap_or_default(),
        }
    }
    /// Egyetlen menetben kiírja az összes beállítást a háttérben. Csak az elfogadás hívja.
    pub fn ment(&self, iro: Option<&Rc<BeallitasIro>>, gyorstar: Option<&Path>) {
        if let Some(iro) = iro {
            iro.ment(self.tarolt_ertekek());
        } else if let Some(gyorstar) = gyorstar {
            let (gyorstar, ertekek) = (gyorstar.to_path_buf(), self.tarolt_ertekek());
            std::thread::spawn(move || {
                let _ = beallitas_tar::kiir(&gyorstar, &ertekek);
            });
        }
    }
    fn tarolt_ertekek(&self) -> Vec<(&'static str, TaroltErtek)> {
        use TaroltErtek::{Logikai, Szoveg};
        vec![
            ("export/defaultpath", Szoveg(self.hely.clone())),
            ("export/size", Szoveg(self.meret_index.min(6).to_string())),
            (
                "export/customsize",
                Szoveg(self.sajat_meret.clamp(1, 100_000).to_string()),
            ),
            ("export/resize", Logikai(self.atmeretezes)),
            (
                "export/qualitytype",
                Szoveg(self.minoseg_fokozat.min(4).to_string()),
            ),
            ("export/quality", Szoveg(self.minoseg.min(100).to_string())),
            ("export/moviefull", Logikai(self.teljes_film)),
            ("export/addnumbers", Logikai(self.szamok)),
            ("export/watermark", Logikai(self.vizjel)),
            ("export/watermarktext", Szoveg(self.vizjel_szoveg.clone())),
        ]
    }
}
/// A mappanév szűrése a PicasaPy szerint: a tiltott karakterek gépelés közben kiesnek,
/// minden más, a pont és a szóköz is, látható marad.
pub fn szures(nev: &str) -> String {
    nev.chars()
        .filter(|jel| !matches!(jel, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
        .collect()
}
/// A célmappa a hely és a szűrt név összefűzése. Üres helynél, üres vagy teljesen kiszűrt
/// névnél, és a `.` vagy `..` névnél nincs célmappa, így a név nem vezethet ki a célhely alól.
pub fn celmappa(hely: &Path, nev: &str) -> Option<PathBuf> {
    let szurt = szures(nev);
    if hely.as_os_str().is_empty()
        || szurt.trim().is_empty()
        || matches!(szurt.as_str(), "." | "..")
    {
        return None;
    }
    Some(hely.join(szurt))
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
    fn gepel(p: &mut Proba, szoveg: &str) {
        for jel in szoveg.chars() {
            let text = slint::SharedString::from(jel.to_string().as_str());
            p.app
                .window()
                .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
            p.app
                .window()
                .dispatch_event(WindowEvent::KeyReleased { text });
        }
        p.kezelo.utem(&p.app);
    }
    fn nyit(p: &mut Proba) -> Result<(), String> {
        p.menupont_kattintas("menuFile", "menuFileExport")?;
        for _ in 0..200 {
            p.kezelo.utem(&p.app);
            if f(p).get_export_nyitva() {
                return Ok(());
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        Err("az export párbeszéd nem nyílt meg".to_owned())
    }
    fn proba_beallitas(hely: String) -> ExportBeallitasok {
        ExportBeallitasok {
            hely,
            meret_index: 5,
            sajat_meret: 640,
            atmeretezes: false,
            minoseg_fokozat: 4,
            minoseg: 70,
            teljes_film: true,
            szamok: true,
            vizjel: true,
            vizjel_szoveg: "sajat nev".to_owned(),
        }
    }
    /// Megnyitás betölt, a névmező szűr, Mégse nem ír, elfogadás ment, újraindítás visszatölt,
    /// üres vagy `..` névnél a párbeszéd nyitva marad és hibát mutat.
    #[test]
    fn megnyitas_betolt_megse_nem_ir_elfogadas_ment_ures_nev_hibat_mutat() -> Result<(), String> {
        let gyoker = std::env::temp_dir().join(format!("pr-export-738-4-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&gyoker);
        let forras = gyoker.join("album").join("0.jpg");
        std::fs::create_dir_all(gyoker.join("album")).map_err(|h| h.to_string())?;
        image::RgbImage::from_pixel(64, 48, image::Rgb([200, 30, 30]))
            .save(&forras)
            .map_err(|h| h.to_string())?;
        let gyorstar = gyoker.join("gyorstar");
        let tarolt = proba_beallitas(gyoker.join("cel").to_string_lossy().into_owned());
        std::fs::create_dir_all(&gyorstar).map_err(|h| h.to_string())?;
        beallitas_tar::kiir(&gyorstar, &tarolt.tarolt_ertekek())?;
        let mut p = Proba::uj_beallitassal(680, Some(BeallitasIro::indit(gyorstar.clone())))?;
        p.kezelo.gyorstar = Some(gyorstar.clone());
        p.kezelo.allapot.borrow_mut().fotok[0].ut = forras.clone();
        p.kep_kattintas(0, &[])?;
        p.kezelo.utem(&p.app);
        nyit(&mut p)?;
        assert_eq!(f(&p).get_export_hely(), tarolt.hely.as_str());
        assert_eq!(
            (
                f(&p).get_export_meret_index(),
                f(&p).get_export_atmeretez(),
                f(&p).get_export_minoseg(),
                f(&p).get_export_egyeni(),
                f(&p).get_export_film_teljes(),
                f(&p).get_export_sorszamozas(),
                f(&p).get_export_vizjel()
            ),
            (5, false, 4, 70, true, true, true)
        );
        assert_eq!(
            (
                f(&p).get_export_meret().as_str(),
                f(&p).get_export_vizjel_szoveg().as_str()
            ),
            ("640", "sajat nev")
        );
        gepel(&mut p, "a/b:c"); // a név kijelölve áll, a tiltott jelek kiesnek
        assert_eq!(f(&p).get_export_nev(), "abc");
        p.kattint(358.0, 222.0, &[]); // a számok jelölője ki, majd Mégse
        assert!(!f(&p).get_export_sorszamozas());
        p.kattint(758.0, 552.0, &[]);
        assert!(!f(&p).get_export_nyitva());
        std::thread::sleep(std::time::Duration::from_millis(50));
        assert_eq!(ExportBeallitasok::beolvas(&gyorstar), tarolt);
        nyit(&mut p)?; // újra nyitva a tárolt állás jön vissza
        assert!(f(&p).get_export_sorszamozas());
        f(&p).set_export_hely(gyoker.to_string_lossy().into_owned().into());
        f(&p).set_export_nev("cel".into());
        p.kattint(666.0, 552.0, &[]);
        for _ in 0..200 {
            p.kezelo.utem(&p.app);
            if f(&p).get_lap() == AthelyezesLap::Osszegzes {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(f(&p).get_lap(), AthelyezesLap::Osszegzes);
        assert!(gyoker.join("cel").join("0.jpg").is_file());
        let mut mentett = ExportBeallitasok::beolvas(&gyorstar);
        for _ in 0..200 {
            if mentett.hely == gyoker.to_string_lossy() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
            mentett = ExportBeallitasok::beolvas(&gyorstar);
        }
        assert_eq!(
            mentett,
            proba_beallitas(gyoker.to_string_lossy().into_owned())
        );
        drop(p);
        let mut p = Proba::uj_gyorstarral(680, gyorstar)?; // újraindítás, ugyanaz a tár
        p.kezelo.allapot.borrow_mut().fotok[0].ut = forras;
        p.kep_kattintas(0, &[])?;
        p.kezelo.utem(&p.app);
        nyit(&mut p)?;
        assert_eq!(
            (
                f(&p).get_export_hely().as_str(),
                f(&p).get_export_meret_index(),
                f(&p).get_export_vizjel_szoveg().as_str()
            ),
            (gyoker.to_string_lossy().as_ref(), 5, "sajat nev")
        );
        gepel(&mut p, "/"); // teljesen kiszűrt név: nyitva marad, hibával
        assert_eq!(f(&p).get_export_nev(), "");
        p.kattint(666.0, 552.0, &[]);
        assert!(f(&p).get_export_nyitva() && !f(&p).get_export_hiba().is_empty());
        gepel(&mut p, "..");
        p.app.window().dispatch_event(WindowEvent::KeyPressed {
            text: Key::Return.into(),
        });
        p.kezelo.utem(&p.app);
        assert!(f(&p).get_export_nyitva() && !f(&p).get_export_hiba().is_empty());
        p.app.window().dispatch_event(WindowEvent::KeyPressed {
            text: Key::Escape.into(),
        });
        p.kezelo.utem(&p.app);
        assert!(!f(&p).get_export_nyitva());
        let _ = std::fs::remove_dir_all(&gyoker);
        Ok(())
    }
}
