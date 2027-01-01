//! A Mentés felületének próbái a teljes alkalmazásban, valódi egér- és billentyűeseménnyel (#872).

use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use image::RgbImage;
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Model, Rgb8Pixel, SharedString};

use crate::beallitas_tar::{ertek, BeallitasIro};
use crate::felulet::racs_tesztek::Proba;
use crate::kepernyokep::{picasapy_referencia_fajl, png_osszevetese};
use crate::mentes_eredeti_felulet::KULCS_MENTES_NEM_KERDEZ;
use crate::munkasok::{Foto, Mappa};
use crate::racsmodell::Allapot;
use crate::{HibasavAllapot, MentesAllapot, MenuAllapot};

type Eredmeny = Result<(), String>;

// a 392x153-as kérdés helye az 1000x680-as ablakban a PicasaPy képe szerint
const KERDES: (u32, u32, u32, u32) = (304, 244, 392, 153);
const MENTES_GOMB: (f32, f32) = (564.0, 378.0);
const JELOLO: (f32, f32) = (323.0, 339.0);
// a fejléc Mentés gombja: kijelölés nélkül, illetve egy kijelölt képpel
const FEJLEC_GOMB: (f32, f32) = (399.0, 181.0);
const FEJLEC_GOMB_1: (u32, u32, u32, u32) = (386, 170, 79, 22);

fn jo<T>(e: Result<T, impl std::fmt::Display>) -> Result<T, String> {
    e.map_err(|h| h.to_string())
}

struct Pad {
    proba: Proba,
    mappa: PathBuf,
    magassag: u32,
}

impl Pad {
    /// Teljes alkalmazás egy mappával: a `nevek` képei a PicasaPy-mérce bemenete.
    fn uj(nev: &str, nevek: &[&str], ini: &str) -> Result<Self, String> {
        Self::felepit(nev, nevek, ini, false)
    }

    fn felepit(nev: &str, nevek: &[&str], ini: &str, szerkesztovel: bool) -> Result<Self, String> {
        Self::felepit_magassag(nev, nevek, ini, szerkesztovel, 680)
    }

    fn felepit_magassag(
        nev: &str,
        nevek: &[&str],
        ini: &str,
        szerkesztovel: bool,
        magassag: u32,
    ) -> Result<Self, String> {
        static SORSZAM: AtomicUsize = AtomicUsize::new(0);
        let mappa = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../.tmp")
            .join(format!(
                "picarust-872-felulet-{nev}-{}-{}",
                std::process::id(),
                SORSZAM.fetch_add(1, Ordering::Relaxed)
            ));
        drop(fs::remove_dir_all(&mappa));
        jo(fs::create_dir_all(mappa.join("gyorstar")))?;
        let bemenet = picasapy_referencia_fajl("picasapy-mentes-872/bemenet.jpg")?;
        for kep in nevek {
            jo(fs::copy(&bemenet, mappa.join(kep)))?;
        }
        jo(fs::write(mappa.join(".picasa.ini"), ini))?;
        let iro = BeallitasIro::indit(mappa.join("gyorstar"));
        let proba = if szerkesztovel {
            Proba::uj_szerkesztovel(magassag, Some(iro))?
        } else {
            Proba::uj_beallitassal(magassag, Some(iro))?
        };
        let fotok: Vec<Foto> = nevek
            .iter()
            .map(|kep| Foto {
                ut: mappa.join(kep),
                meret: 1,
                mtime_ns: 0,
            })
            .collect();
        let db = fotok.len();
        let mut uj = Allapot::uj(4, Arc::clone(&proba.kezelo.munkak));
        uj.hozzaad(
            Mappa {
                ut: mappa.clone(),
                nev: "proba".into(),
                fotok,
            },
            db,
        );
        *proba.kezelo.allapot.borrow_mut() = uj;
        proba.kezelo.modell.ujraepit();
        let mut pad = Self {
            proba,
            mappa,
            magassag,
        };
        pad.utem();
        Ok(pad)
    }

    fn utem(&mut self) {
        self.proba.kezelo.utem(&self.proba.app);
        self.proba.menut_rajzol();
    }

    fn var(&mut self, mire: &str, feltetel: impl Fn(&Self) -> bool) -> Eredmeny {
        let veg = Instant::now() + Duration::from_secs(30);
        while Instant::now() < veg {
            self.utem();
            if feltetel(self) {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        Err(format!("nem teljesült: {mire}"))
    }

    /// A szerkesztés-napló fájlja a próba gyorstárában (#931).
    fn szerkesztes_naplo(&self) -> PathBuf {
        self.mappa
            .join("gyorstar")
            .join(pr_index::szerkesztes_naplo::NAPLO_FAJL)
    }

    fn lap(&self) -> i32 {
        self.proba.app.global::<MentesAllapot>().get_parbeszed()
    }

    fn mentheto(&self) -> bool {
        self.proba.app.global::<MentesAllapot>().get_van_mentendo()
    }

    /// A folyamatjelző képszáma és százaléka.
    fn haladas(&self) -> (i32, f32) {
        let hibasav = self.proba.app.global::<HibasavAllapot>();
        (hibasav.get_mentes_db(), hibasav.get_mentes_szazalek())
    }

    fn keszen(&self) -> bool {
        self.lap() == 0 && self.haladas().0 == 0
    }

    fn egerrel(&mut self, (x, y): (f32, f32)) {
        let position = LogicalPosition::new(x, y);
        let ablak = self.proba.app.window();
        ablak.dispatch_event(WindowEvent::PointerMoved { position });
        ablak.dispatch_event(WindowEvent::PointerPressed {
            position,
            button: PointerEventButton::Left,
        });
        ablak.dispatch_event(WindowEvent::PointerReleased {
            position,
            button: PointerEventButton::Left,
        });
        self.utem();
    }

    /// Kattintás a Fájl menü címére, majd a kért sorra.
    fn menubol(&mut self, azonosito: &str) -> Eredmeny {
        self.utem();
        self.proba.menupontok.borrow_mut().clear();
        self.egerrel((14.0, 14.0));
        let panelek = self.proba.app.global::<MenuAllapot>().get_panelek();
        let (panel, sor, tiltott) = panelek
            .iter()
            .enumerate()
            .find_map(|(panel, adat)| {
                adat.tetelek
                    .iter()
                    .enumerate()
                    .find(|(_, tetel)| tetel.azonosito == azonosito)
                    .map(|(sor, tetel)| (panel, sor, tetel.tiltott))
            })
            .ok_or_else(|| format!("nincs {azonosito} a Fájl menüben"))?;
        if tiltott {
            return Err(format!("a(z) {azonosito} sor szürke"));
        }
        let hely = self
            .proba
            .menupontok
            .borrow()
            .iter()
            .find(|(p, s, ..)| *p == panel as i32 && *s == sor as i32)
            .map(|&(_, _, x, y, szel, mag)| (x + szel / 2.0, y + mag / 2.0))
            .ok_or_else(|| format!("a(z) {azonosito} sor nem rajzolódott ki"))?;
        self.egerrel(hely);
        Ok(())
    }

    fn billentyu(&mut self, billentyu: Key) {
        self.proba.billentyu(billentyu);
        self.utem();
    }

    fn ctrl_s(&mut self) {
        let ablak = self.proba.app.window();
        let ctrl: SharedString = Key::Control.into();
        ablak.dispatch_event(WindowEvent::KeyPressed { text: ctrl.clone() });
        ablak.dispatch_event(WindowEvent::KeyPressed { text: "s".into() });
        ablak.dispatch_event(WindowEvent::KeyReleased { text: "s".into() });
        ablak.dispatch_event(WindowEvent::KeyReleased { text: ctrl });
        self.utem();
    }

    fn bajtok(&self, nev: &str) -> Result<Vec<u8>, String> {
        jo(fs::read(self.mappa.join(nev)))
    }

    fn ini(&self) -> Result<String, String> {
        jo(fs::read_to_string(self.mappa.join(".picasa.ini")))
    }

    /// A megérkezett bélyegkép a sarokjellel együtt, ahogy a bélyegkép-munkás adná.
    fn belyegkep(&mut self, id: usize, szerkesztett: bool) -> Eredmeny {
        let foto = self
            .proba
            .kezelo
            .allapot
            .borrow()
            .fotok
            .get(id)
            .cloned()
            .ok_or("nincs ilyen kép")?;
        let kep = pr_thumbs::belyegkep::dekodol_tajolva(&foto.ut, 256)?;
        let kicsi = image::imageops::thumbnail(&kep, 192, 144);
        {
            let mut allapot = self.proba.kezelo.allapot.borrow_mut();
            allapot.kep_erkezett(id, &foto, Some(kicsi.into()));
            allapot.szerkesztett_erkezett(id, &foto, szerkesztett);
        }
        let mentes = self.proba.app.global::<MentesAllapot>();
        mentes.set_valtozat(mentes.get_valtozat() + 1);
        self.proba.kezelo.modell.ujraepit();
        self.utem();
        Ok(())
    }

    fn fejlec_mentheto(&self) -> bool {
        let allapot = self.proba.app.global::<MentesAllapot>();
        allapot.invoke_mappa_mentendo(0, allapot.get_valtozat())
    }

    fn kepernyo(&mut self) -> RgbImage {
        self.utem();
        self.proba.ablak.request_redraw();
        let mut puffer = vec![Rgb8Pixel::default(); 1000 * self.magassag as usize];
        self.proba.ablak.draw_if_needed(|r| {
            r.render(&mut puffer, 1000);
        });
        RgbImage::from_fn(1000, self.magassag, |x, y| {
            let p = puffer[(y * 1000 + x) as usize];
            image::Rgb([p.r, p.g, p.b])
        })
    }
}

impl Drop for Pad {
    fn drop(&mut self) {
        drop(fs::remove_dir_all(&self.mappa));
    }
}

const SZEPIA_FORGATVA: &str = "[kep.jpg]\nfilters=sepia=1;\nrotate=rotate(1)\n";

#[test]
fn a_ctrl_s_kerdez_ment_es_a_jelolo_megmarad() -> Eredmeny {
    let ini = format!("{SZEPIA_FORGATVA}[masik.jpg]\nfilters=sepia=1;\n");
    let mut pad = Pad::uj("ctrl-s", &["kep.jpg", "masik.jpg"], &ini)?;
    let elotte = pad.bajtok("kep.jpg")?;
    // a szerkesztő korábban naplózta a láncot; a saját mentés ezt nem hagyhatja veszteségnek
    jo(pr_index::szerkesztes_naplo::rogzit(
        &pad.szerkesztes_naplo(),
        &pad.mappa.join("kep.jpg"),
        "sepia=1;",
        "2026-12-26T00:00:00+00:00",
    ))?;
    pad.proba.kep_kattintas(0, &[])?;
    pad.var("mentendő a kijelölés", Pad::mentheto)?;

    pad.ctrl_s();
    pad.var("megnyílt a kérdés", |p| p.lap() == 1)?;
    let ablak = pad.proba.app.global::<MentesAllapot>();
    assert_eq!(ablak.get_cim().as_str(), "Mentés");
    assert_eq!(
        ablak.get_szoveg().as_str(),
        "Lemezre menti a módosításokat?"
    );
    assert_eq!(
        ablak.get_masodik_sor().as_str(),
        "A program biztonsági másolatot készít erről a fájlról."
    );
    pad.billentyu(Key::Escape);
    assert_eq!(pad.lap(), 0, "az Esc nem zárta be a kérdést");
    pad.utem();
    assert_eq!(pad.bajtok("kep.jpg")?, elotte, "a Mégse után is írt");
    assert!(!pad.mappa.join(".picasaoriginals").exists());

    pad.ctrl_s();
    pad.var("megnyílt a kérdés", |p| p.lap() == 1)?;
    pad.egerrel(JELOLO);
    assert!(pad.proba.app.global::<MentesAllapot>().get_ne_kerdezzen());
    pad.egerrel(MENTES_GOMB);
    pad.var("elkészült a mentés", |p| {
        p.keszen() && p.ini().is_ok_and(|ini| ini.contains("backuphash="))
    })?;
    assert_eq!(pad.bajtok(".picasaoriginals/kep.jpg")?, elotte);
    pad.var(
        "a saját mentés nem maradt veszteségként a naplóban",
        |p| {
            pr_index::szerkesztes_naplo::elveszettek(
                &p.szerkesztes_naplo(),
                &std::collections::HashSet::from([p.mappa.clone()]),
            )
            .is_empty()
        },
    )?;
    assert!(!pad.ini()?.contains("filters=sepia=1;\nrotate"));

    // a lemezen lévő kép a PicasaPy mentett képéhez mérve
    let merce = picasapy_referencia_fajl("picasapy-mentes-872/mentett.jpg")?;
    let elteres = png_osszevetese(&pad.mappa.join("kep.jpg"), &merce, 8)?;
    let sor = format!(
        "MENTETTKEP eltero={}/{} max={}\n",
        elteres.eltero_pixel, elteres.osszes_pixel, elteres.max_csatorna_kulonbseg
    );
    jo(std::io::stdout().write_all(sor.as_bytes()))?;
    assert!(elteres.egyezik(0.01), "{elteres:?}");

    let gyorstar = pad.mappa.join("gyorstar");
    pad.var("megmaradt a jelölő", |_| {
        ertek(&gyorstar, KULCS_MENTES_NEM_KERDEZ).as_deref() == Some("true")
    })?;
    // a következő mentés nem kérdez
    let masik = pad.bajtok("masik.jpg")?;
    pad.proba.kep_kattintas(1, &[])?;
    pad.var("mentendő a másik", Pad::mentheto)?;
    pad.ctrl_s();
    pad.var("kérdés nélkül mentett", |p| {
        p.keszen() && p.bajtok("masik.jpg").is_ok_and(|b| b != masik)
    })?;
    assert_eq!(pad.lap(), 0);
    Ok(())
}

#[test]
fn a_fejlec_gombja_a_mappa_minden_szerkesztett_kepet_menti() -> Eredmeny {
    let ini = format!("{SZEPIA_FORGATVA}[harmadik.jpg]\nfilters=sepia=1;\n");
    let nevek = ["kep.jpg", "sima.jpg", "harmadik.jpg"];
    let mut pad = Pad::uj("fejlec", &nevek, &ini)?;
    let elotte = pad.bajtok("sima.jpg")?;
    // bélyegkép és sarokjel nélkül is él: a gomb az ini-t nézi, nem a kirajzolt jeleket
    pad.fejlec_kattintas_amig_kerdez()?;
    assert_eq!(
        pad.proba
            .app
            .global::<MentesAllapot>()
            .get_masodik_sor()
            .as_str(),
        "A program biztonsági másolatot készít ezekről a fájlokról."
    );
    pad.egerrel(MENTES_GOMB);
    pad.var("elkészült a mentés", |p| {
        p.keszen()
            && p.mappa.join(".picasaoriginals/kep.jpg").exists()
            && p.mappa.join(".picasaoriginals/harmadik.jpg").exists()
            && p.ini().is_ok_and(|ini| !ini.contains("filters="))
    })?;
    assert_eq!(pad.bajtok("sima.jpg")?, elotte);
    assert!(!pad.mappa.join(".picasaoriginals/sima.jpg").exists());
    // mentés után nincs több mentetlen: a gomb kiszürkül
    pad.gomb_nem_kerdez("mentés után")
}

#[test]
fn a_menu_mentes_tetele_szerkesztes_nelkul_szurke_es_irasvedettnel_hibat_ad() -> Eredmeny {
    let nevek = ["kep.jpg", "sima.jpg"];
    let mut pad = Pad::uj("hiba", &nevek, SZEPIA_FORGATVA)?;
    pad.proba.kep_kattintas(1, &[])?;
    std::thread::sleep(Duration::from_millis(400));
    pad.utem();
    assert!(!pad.mentheto(), "szerkesztés nélkül is menthető");
    pad.ctrl_s();
    std::thread::sleep(Duration::from_millis(100));
    pad.utem();
    assert_eq!(pad.lap(), 0);

    pad.proba.kep_kattintas(0, &[])?;
    pad.var("mentendő a kijelölés", Pad::mentheto)?;
    let ut = pad.mappa.join("kep.jpg");
    let elotte = pad.bajtok("kep.jpg")?;
    let jogok = jo(fs::metadata(&ut))?.permissions();
    let mut vedett = jogok.clone();
    vedett.set_readonly(true);
    jo(fs::set_permissions(&ut, vedett))?;
    pad.menubol("menuFileSave")?;
    pad.var("megnyílt a kérdés", |p| p.lap() == 1)?;
    pad.egerrel(MENTES_GOMB);
    pad.var("megjelent a hiba", |p| p.lap() == 3)?;
    let ablak = pad.proba.app.global::<MentesAllapot>();
    assert_eq!(ablak.get_cim().as_str(), "Hiba");
    let szoveg = ablak.get_szoveg();
    assert!(szoveg.starts_with("Lemezhiba miatt nem lehetséges az összes fájl mentése."));
    assert!(szoveg.ends_with("\n\nkep.jpg\nhiba(11)"), "{szoveg}");
    jo(fs::set_permissions(&ut, jogok))?;
    assert_eq!(pad.bajtok("kep.jpg")?, elotte);
    assert!(pad.ini()?.contains("filters=sepia=1;"));
    pad.billentyu(Key::Return);
    assert_eq!(pad.lap(), 0);
    Ok(())
}

#[test]
fn az_ismeretlen_lepesrol_a_jelolo_mellett_is_figyelmeztet() -> Eredmeny {
    let ini = "[kep.jpg]\nfilters=valami=1;sepia=1;\n";
    let mut pad = Pad::uj("ismeretlen", &["kep.jpg"], ini)?;
    jo(crate::beallitas_tar::kiir(
        &pad.mappa.join("gyorstar"),
        &[(
            KULCS_MENTES_NEM_KERDEZ,
            crate::mappalista_nezet::TaroltErtek::Logikai(true),
        )],
    ))?;
    let elotte = pad.bajtok("kep.jpg")?;
    pad.proba.kep_kattintas(0, &[])?;
    pad.var("mentendő a kijelölés", Pad::mentheto)?;
    pad.ctrl_s();
    pad.var("megnyílt a figyelmeztetés", |p| p.lap() == 2)?;
    let szoveg = pad.proba.app.global::<MentesAllapot>().get_szoveg();
    assert!(szoveg.contains("megjeleníteni: valami\n"), "{szoveg}");
    assert!(!szoveg.contains("sepia"), "{szoveg}");
    pad.billentyu(Key::Escape);
    assert_eq!(pad.lap(), 0);
    assert_eq!(pad.bajtok("kep.jpg")?, elotte);
    Ok(())
}

#[test]
fn a_formatumhiba_ablaka_es_a_fajl_erintetlen_marad() -> Eredmeny {
    let mut pad = Pad::uj(
        "formatumhiba",
        &["kep.jpg"],
        "[kep.jpg]\nfilters=sepia=1;\n",
    )?;
    jo(fs::write(pad.mappa.join("kep.jpg"), b"nem kep"))?;
    let ini_elotte = pad.ini()?;
    pad.proba.kep_kattintas(0, &[])?;
    pad.var("mentendő a kijelölés", Pad::mentheto)?;
    pad.ctrl_s();
    pad.var("megnyílt a kérdés", |p| p.lap() == 1)?;
    pad.egerrel(MENTES_GOMB);
    pad.var("megjelent a formátumhiba", |p| p.lap() == 3)?;
    let ablak = pad.proba.app.global::<MentesAllapot>();
    assert_eq!(ablak.get_cim().as_str(), "Hiba");
    assert_eq!(
        ablak.get_szoveg().as_str(),
        "Fájlformázási hiba miatt a fájl nem menthető."
    );
    assert_eq!(pad.bajtok("kep.jpg")?, b"nem kep");
    assert_eq!(pad.ini()?, ini_elotte);
    assert!(!pad.mappa.join(".picasaoriginals").exists());
    pad.billentyu(Key::Return);
    assert_eq!(pad.lap(), 0);
    Ok(())
}

#[test]
fn csak_elforgatott_kepnel_a_menu_mentes_es_ctrl_s_tiltott() -> Eredmeny {
    let felirat = "1;135;12;PicasaPy7327;Times;0.3,0.1,0.03,0.0;v1,4294967295,4278190080,128.0,1.0,0.0,1.0,700,256,49152;;";
    let ini = format!(
        "[rot.jpg]\nrotate=rotate(1)\n\
         [flip.jpg]\nflipped=flipped(1)\n\
         [text.jpg]\ntext={felirat}\ntextactive=1\n\
         [sepia.jpg]\nfilters=sepia=1;\n"
    );
    let nevek = ["rot.jpg", "flip.jpg", "text.jpg", "sepia.jpg"];
    let mut pad = Pad::uj("menu-tiltas", &nevek, &ini)?;

    let menu_mentes_tiltott = |pad: &mut Pad| -> Result<bool, String> {
        pad.utem();
        pad.proba.menupontok.borrow_mut().clear();
        pad.egerrel((14.0, 14.0));
        let panelek = pad.proba.app.global::<MenuAllapot>().get_panelek();
        let tiltott = panelek
            .iter()
            .find_map(|adat| {
                adat.tetelek
                    .iter()
                    .find(|tetel| tetel.azonosito == "menuFileSave")
                    .map(|tetel| tetel.tiltott)
            })
            .ok_or("nincs menuFileSave")?;
        pad.billentyu(Key::Escape);
        Ok(tiltott)
    };

    let utemezve = |pad: &mut Pad| {
        for _ in 0..30 {
            std::thread::sleep(Duration::from_millis(10));
            pad.utem();
        }
    };

    for (idx, nev) in [(0, "rot"), (1, "flip"), (2, "text")] {
        pad.proba.kep_kattintas(idx, &[])?;
        utemezve(&mut pad);
        assert!(menu_mentes_tiltott(&mut pad)?, "{nev}: menuFileSave aktív");
        pad.ctrl_s();
        utemezve(&mut pad);
        assert_eq!(pad.lap(), 0, "{nev}: Ctrl+S megnyitotta a kérdést");
    }

    // nézőben is csak filters=-re él
    pad.proba.app.invoke_kep_megnyitva(0);
    utemezve(&mut pad);
    assert!(
        menu_mentes_tiltott(&mut pad)?,
        "nézőben rot: menuFileSave aktív"
    );
    pad.ctrl_s();
    utemezve(&mut pad);
    assert_eq!(pad.lap(), 0, "nézőben rot: Ctrl+S megnyitotta a kérdést");
    pad.proba.app.invoke_vissza();
    pad.utem();

    // filters= esetén él a menü és a Ctrl+S is
    pad.proba.kep_kattintas(3, &[])?;
    pad.var("mentendő a sepia", |p| {
        p.proba
            .app
            .global::<MentesAllapot>()
            .get_van_menu_mentendo()
    })?;
    assert!(
        !menu_mentes_tiltott(&mut pad)?,
        "sepia: menuFileSave szürke"
    );
    pad.ctrl_s();
    pad.var("sepia: Ctrl+S nyitotta a kérdést", |p| p.lap() == 1)?;
    Ok(())
}

/// A terület eltérő képpontjai a PicasaPy képéhez, 64-es csatornaküszöbbel.
fn terulet_elteres(
    kep: &RgbImage,
    referencia: &str,
    (x, y, sz, ma): (u32, u32, u32, u32),
) -> Result<(usize, usize), String> {
    let merce = jo(image::open(picasapy_referencia_fajl(referencia)?))?.into_rgb8();
    let eltero = (y..y + ma)
        .flat_map(|py| (x..x + sz).map(move |px| (px, py)))
        .filter(|&(px, py)| {
            let (a, b) = (kep.get_pixel(px, py).0, merce.get_pixel(px, py).0);
            (0..3).any(|c| a[c].abs_diff(b[c]) > 64)
        })
        .count();
    Ok((eltero, (sz * ma) as usize))
}

#[test]
fn a_mentes_kerdese_es_a_fejlec_gombja_a_picasapy_kepe_szerint() -> Eredmeny {
    let nevek = ["kep.jpg", "b.jpg", "c.jpg", "d.jpg", "e.jpg"];
    let ini = "[kep.jpg]\nfilters=sepia=1;\n";
    let mut pad = Pad::uj("kep", &nevek, ini)?;
    for id in 0..nevek.len() {
        pad.belyegkep(id, id == 0)?;
    }
    pad.proba.kep_kattintas(0, &[])?;
    pad.var("mentendő a kijelölés", Pad::mentheto)?;
    let ablakkep = pad.kepernyo();
    let gomb = terulet_elteres(&ablakkep, "picasapy-mentes-872/ablak.png", FEJLEC_GOMB_1)?;
    pad.ctrl_s();
    pad.var("megnyílt a kérdés", |p| p.lap() == 1)?;
    let kerdeskep = pad.kepernyo();
    let kerdes = terulet_elteres(&kerdeskep, "picasapy-mentes-872/kerdes.png", KERDES)?;

    let mut ki = std::io::stdout();
    for (allapot, (x, y, sz, ma), (eltero, osszes)) in [
        ("mentes-kerdes", KERDES, kerdes),
        ("mentes-fejlecgomb", FEJLEC_GOMB_1, gomb),
    ] {
        let sor = format!(
            "FELULETHUSEG: {allapot} terulet={x},{y},{sz}x{ma} kuszob=64 eltero={eltero}/{osszes}\n"
        );
        jo(ki.write_all(sor.as_bytes()))?;
    }
    assert!(kerdes.0 * 20 <= kerdes.1, "a kérdés eltér: {kerdes:?}");
    assert!(gomb.0 * 20 <= gomb.1, "a fejléc gombja eltér: {gomb:?}");
    Ok(())
}

/// A nyitott menü adott azonosítójú sora: tiltott-e és pipált-e.
fn tetel_allapota(pad: &Pad, azonosito: &str) -> Option<(bool, bool)> {
    pad.proba
        .app
        .global::<MenuAllapot>()
        .get_panelek()
        .iter()
        .flat_map(|panel| panel.tetelek.iter().collect::<Vec<_>>())
        .find(|tetel| tetel.azonosito == azonosito)
        .map(|tetel| (tetel.tiltott, tetel.pipalt))
}

/// Valódi kattintás a nyitott menü adott azonosítójú sorára (#1000).
fn tetelre_kattint(pad: &mut Pad, azonosito: &str) -> Eredmeny {
    pad.utem();
    let panelek = pad.proba.app.global::<MenuAllapot>().get_panelek();
    let (panel, sor, tiltott) = panelek
        .iter()
        .enumerate()
        .find_map(|(panel, adat)| {
            adat.tetelek
                .iter()
                .enumerate()
                .find(|(_, tetel)| tetel.azonosito == azonosito)
                .map(|(sor, tetel)| (panel, sor, tetel.tiltott))
        })
        .ok_or_else(|| format!("nincs {azonosito} a nyitott menüben"))?;
    if tiltott {
        return Err(format!("a(z) {azonosito} sor szürke"));
    }
    let hely = pad
        .proba
        .menupontok
        .borrow()
        .iter()
        .rev()
        .find(|(p, s, ..)| *p == panel as i32 && *s == sor as i32)
        .map(|&(_, _, x, y, szel, mag)| (x + szel / 2.0, y + mag / 2.0))
        .ok_or_else(|| format!("a(z) {azonosito} sor nem rajzolódott ki"))?;
    pad.egerrel(hely);
    Ok(())
}

/// Főmenü nyitása a menüsoron, majd kattintás a kért sorra (#1000).
fn menusorbol_kattint(pad: &mut Pad, menu: i32, azonosito: &str) -> Eredmeny {
    pad.proba.menupontok.borrow_mut().clear();
    pad.proba.app.global::<MenuAllapot>().invoke_nyisd(menu);
    tetelre_kattint(pad, azonosito)
}

/// Jobb kattintás a megadott pontra, helyi menü nyitásához (#1000).
fn jobb_egerrel(pad: &mut Pad, (x, y): (f32, f32)) {
    pad.proba.menupontok.borrow_mut().clear();
    let position = LogicalPosition::new(x, y);
    let ablak = pad.proba.app.window();
    ablak.dispatch_event(WindowEvent::PointerMoved { position });
    ablak.dispatch_event(WindowEvent::PointerPressed {
        position,
        button: PointerEventButton::Right,
    });
    ablak.dispatch_event(WindowEvent::PointerReleased {
        position,
        button: PointerEventButton::Right,
    });
    pad.utem();
}

#[test]
fn a_kep_helyi_menujeben_a_mentes_a_kijelolt_kepet_menti() -> Eredmeny {
    let ini = "[kep.jpg]\nfilters=sepia=1;\n";
    let mut pad = Pad::uj("helyi-mentes", &["kep.jpg", "masik.jpg"], ini)?;
    let elotte = pad.bajtok("kep.jpg")?;
    pad.proba.kep_kattintas(0, &[])?;
    pad.var("mentendő a kijelölés", Pad::mentheto)?;

    let kozepe = pad.proba.cella_kozepe(0)?;
    jobb_egerrel(&mut pad, kozepe);
    pad.var("él a helyi menü Mentés sora", |p| {
        tetel_allapota(p, "contextMenuSave") == Some((false, false))
    })?;
    tetelre_kattint(&mut pad, "contextMenuSave")?;
    pad.var("megnyílt a Mentés kérdése", |p| p.lap() == 1)?;
    pad.egerrel(MENTES_GOMB);
    pad.var("elkészült a mentés", |p| {
        p.keszen() && p.ini().is_ok_and(|ini| ini.contains("backuphash="))
    })?;
    assert_eq!(pad.bajtok(".picasaoriginals/kep.jpg")?, elotte);
    Ok(())
}

#[test]
fn a_nezo_helyi_menujeben_a_mentes_a_latott_kepet_menti() -> Eredmeny {
    let ini = "[kep.jpg]\nfilters=sepia=1;\n";
    let mut pad = Pad::uj("nezo-mentes", &["kep.jpg", "masik.jpg"], ini)?;
    let elotte = pad.bajtok("kep.jpg")?;
    pad.proba.kep_kattintas(0, &[])?;
    pad.var("mentendő a kijelölés", Pad::mentheto)?;
    menusorbol_kattint(&mut pad, 4, "menuPictureViewAndEdit")?;
    assert!(pad.proba.app.get_nezo_nyitva(), "a néző nem nyílt meg");
    pad.var("mentendő a látott kép", Pad::mentheto)?;

    jobb_egerrel(&mut pad, (500.0, 340.0));
    pad.var("él a néző menü Mentés sora", |p| {
        tetel_allapota(p, "viewerMenuSave") == Some((false, false))
    })?;
    tetelre_kattint(&mut pad, "viewerMenuSave")?;
    pad.var("megnyílt a Mentés kérdése", |p| p.lap() == 1)?;
    pad.egerrel(MENTES_GOMB);
    pad.var("elkészült a mentés", |p| {
        p.keszen() && p.ini().is_ok_and(|ini| ini.contains("backuphash="))
    })?;
    assert_eq!(pad.bajtok(".picasaoriginals/kep.jpg")?, elotte);
    Ok(())
}

#[test]
fn a_kep_es_nezet_menu_szerkesztesi_nezete_a_kijelolt_kepet_nyitja() -> Eredmeny {
    let mut pad = Pad::uj("szerkesztesi-nezet", &["kep.jpg", "masik.jpg"], "")?;
    // kijelölés nélkül mindkét tétel szürke, ahogy a PicasaPy-ban
    pad.proba.menupontok.borrow_mut().clear();
    pad.proba.app.global::<MenuAllapot>().invoke_nyisd(2);
    pad.utem();
    assert_eq!(
        tetel_allapota(&pad, "menuViewEditView"),
        Some((true, false)),
        "kijelölés nélkül a Szerkesztési nézet nem szürke"
    );
    pad.proba.app.global::<MenuAllapot>().invoke_nyisd(4);
    pad.utem();
    assert_eq!(
        tetel_allapota(&pad, "menuPictureViewAndEdit"),
        Some((true, false)),
        "kijelölés nélkül a Megjelenítés és szerkesztés nem szürke"
    );
    pad.billentyu(Key::Escape);

    pad.proba.kep_kattintas(1, &[])?;
    menusorbol_kattint(&mut pad, 4, "menuPictureViewAndEdit")?;
    assert!(pad.proba.app.get_nezo_nyitva(), "a néző nem nyílt meg");
    assert!(
        pad.proba.app.get_nezo_cim().ends_with("masik.jpg"),
        "nem a kijelölt kép: {}",
        pad.proba.app.get_nezo_cim()
    );
    // nézőben a Szerkesztési nézet pipált és szürke
    pad.proba.menupontok.borrow_mut().clear();
    pad.proba.app.global::<MenuAllapot>().invoke_nyisd(2);
    pad.utem();
    assert_eq!(
        tetel_allapota(&pad, "menuViewEditView"),
        Some((true, true)),
        "nézőben a Szerkesztési nézet nem pipált szürke sor"
    );
    pad.billentyu(Key::Escape);
    pad.billentyu(Key::Escape);
    assert!(!pad.proba.app.get_nezo_nyitva(), "a néző nem záródott be");

    menusorbol_kattint(&mut pad, 2, "menuViewEditView")?;
    assert!(pad.proba.app.get_nezo_nyitva(), "a néző nem nyílt meg újra");
    assert!(pad.proba.app.get_nezo_cim().ends_with("masik.jpg"));
    Ok(())
}

#[path = "mentes_eredeti_felulet_javitas_tesztek.rs"]
mod javitas;

#[path = "mentes_eredeti_felulet_vissza_tesztek.rs"]
mod vissza;

#[path = "mentes_osszes_kep_1000_tesztek.rs"]
mod osszes_kep;
