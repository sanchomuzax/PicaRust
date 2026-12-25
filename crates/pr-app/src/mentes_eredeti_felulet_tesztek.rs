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
use crate::{EffektAllapot, HibasavAllapot, MentesAllapot, MenuAllapot};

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

    /// A párbeszéd pillanatnyi ablakméretéből számolt valódi gombközép.
    fn vissza_gomb_helye(&self, fajta: &str) -> (f32, f32) {
        let meret = self.proba.ablak.size();
        let (szelesseg, magassag) = (meret.width as f32, meret.height as f32);
        let lap_x = ((szelesseg - 392.0) / 2.0).floor();
        let lap_y = ((magassag - 158.0) / 2.0).floor() - 20.0;
        let allapot = self.proba.app.global::<MentesAllapot>();
        let van_undo = allapot.get_vissza_kijelolt_db() == 1
            && allapot.get_visszavonhato_db() > 0;
        let x = match fajta {
            "vissza" if van_undo => 89.0 + 40.5,
            "vissza" => 220.0 + 40.5,
            "undo" => 175.0 + 62.5,
            "cancel" => 306.0 + 40.5,
            _ => 0.0,
        };
        (lap_x + x, lap_y + 158.0 - 31.0 + 12.5)
    }

    fn kulso_vissza_gomb_helye(&self) -> (f32, f32) {
        let meret = self.proba.ablak.size();
        let lap_x = ((meret.width as f32 - 392.0) / 2.0).floor();
        let lap_y = ((meret.height as f32 - 135.0) / 2.0).floor() - 20.0;
        (lap_x + 140.0 + 80.5, lap_y + 135.0 - 30.0 + 12.5)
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
    assert!(szoveg.contains("megjeleníteni: sepia, valami"), "{szoveg}");
    pad.billentyu(Key::Escape);
    assert_eq!(pad.lap(), 0);
    assert_eq!(pad.bajtok("kep.jpg")?, elotte);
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

fn kiadas_kep(nev: &str, kep: &RgbImage) -> Result<(), String> {
    let mut puffer = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgb8(kep.clone())
        .write_to(&mut puffer, image::ImageFormat::Png)
        .map_err(|hiba| hiba.to_string())?;
    let png = puffer.into_inner();
    const HEX: &[u8; 16] = b"0123456789abcdef";
    for (sorszam, darab) in png.chunks(1800).enumerate() {
        let mut sor = format!("KIADASKEP {nev} {sorszam} ");
        for bajt in darab {
            sor.push(HEX[(bajt >> 4) as usize] as char);
            sor.push(HEX[(bajt & 15) as usize] as char);
        }
        sor.push('\n');
        jo(std::io::stdout().write_all(sor.as_bytes()))?;
    }
    Ok(())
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

fn mentes_a_fajlmenubol(pad: &mut Pad) -> Eredmeny {
    pad.menubol("menuFileSave")?;
    pad.var("megnyílt a Mentés kérdése", |p| p.lap() == 1)?;
    pad.egerrel(MENTES_GOMB);
    pad.var("befejeződött a Mentés", |p| {
        p.keszen() && p.ini().is_ok_and(|ini| ini.contains("backuphash="))
    })
}

fn visszaallitas_kerdes_megnyitasa(pad: &mut Pad) -> Eredmeny {
    pad.menubol("menuFileRevert")?;
    pad.var("megnyílt a Visszaállítás kérdése", |p| p.lap() == 4)
}

fn szepia_szerkesztes_egerrel(pad: &mut Pad) -> Eredmeny {
    pad.proba.app.invoke_kep_megnyitva(0);
    pad.var("betöltött a néző", |p| {
        p.proba.kezelo.szerkeszto.borrow().elonezet().is_some()
    })?;
    pad.egerrel((118.0, 97.0));
    pad.var("megnyílt a Szórakoztató effektek fül", |p| {
        p.proba.app.global::<EffektAllapot>().get_ful() == 2
    })?;
    pad.var("kirajzolódott a Szépia csempe", |p| {
        p.proba
            .app
            .global::<EffektAllapot>()
            .get_csempek()
            .iter()
            .nth(1)
            .is_some_and(|csempe| csempe.kep.size().width > 0)
    })?;
    pad.egerrel((139.0, 165.0));
    pad.var("az egérrel választott Szépia megjelent a szerkesztésben", |p| {
        p.mentheto()
            && p.proba.kezelo.szerkeszto.borrow().lanc() == "sepia=1;"
    })
}

#[test]
fn valodi_egerrel_ment_visszavon_ujrament_visszaallit_es_figyelmeztet() -> Eredmeny {
    let mut pad = Pad::felepit("vissza-folyamat", &["kep.jpg"], "[kep.jpg]\n", true)?;
    let eredeti = picasapy_referencia_fajl("picasapy-mentes-872/bemenet.jpg")?;
    let eredeti_bajtok = jo(fs::read(&eredeti))?;
    assert_eq!(pad.bajtok("kep.jpg")?, eredeti_bajtok);
    pad.belyegkep(0, false)?;
    pad.proba.kep_kattintas(0, &[])?;
    szepia_szerkesztes_egerrel(&mut pad)?;
    pad.var("engedélyezett a mappa Mentés gombja", Pad::fejlec_mentheto)?;

    mentes_a_fajlmenubol(&mut pad)?;
    assert!(pad.proba.app.global::<MentesAllapot>().get_van_visszaallithato());
    pad.var("a rács jelöli a mentett képet", |p| {
        !p.proba
            .kezelo
            .allapot
            .borrow()
            .csoportban_van_szerkesztett(0)
    })?;
    assert!(!pad.fejlec_mentheto());

    visszaallitas_kerdes_megnyitasa(&mut pad)?;
    let ablak = pad.proba.app.global::<MentesAllapot>();
    assert_eq!(ablak.get_szoveg().as_str(), "Visszatér a fájl eredeti változatához?");
    assert_eq!(
        ablak.get_masodik_sor().as_str(),
        "Ez a művelet nem vonható vissza, és az összes módosítás elvész."
    );
    assert_eq!(
        ablak.get_vissza_magyarazo().as_str(),
        "Az utolsó mentés visszavonásához és a szerkesztések megtartásához kattintson a \"Mentés visszavonása\" gombra."
    );
    assert_eq!(ablak.get_vissza_kijelolt_db(), 1);
    assert_eq!(ablak.get_visszavonhato_db(), 1);
    let terulet = (304, 241, 392, 158);
    let kerdeskep = pad.kepernyo();
    let kiadas_reszlet = image::imageops::crop_imm(&kerdeskep, 200, 200, 600, 250).to_image();
    kiadas_kep("visszaallitas", &kiadas_reszlet)?;
    let kerdes_elteres = terulet_elteres(
        &kerdeskep,
        "picasapy-vissza-873/kerdes.png",
        terulet,
    )?;
    let sor = format!(
        "FELULETHUSEG: vissza-kerdes terulet={},{},{}x{} kuszob=64 eltero={}/{}\n",
        terulet.0, terulet.1, terulet.2, terulet.3, kerdes_elteres.0, kerdes_elteres.1
    );
    jo(std::io::stdout().write_all(sor.as_bytes()))?;
    assert!(
        kerdes_elteres.0 * 20 <= kerdes_elteres.1,
        "a Visszaállítás kérdése eltér: {kerdes_elteres:?}"
    );

    pad.egerrel(pad.vissza_gomb_helye("undo"));
    pad.var("a Mentés visszavonása befejeződött", |p| {
        p.keszen()
            && p.bajtok("kep.jpg").is_ok_and(|bajtok| bajtok == eredeti_bajtok)
            && p.ini().is_ok_and(|ini| ini.contains("filters=sepia=1;"))
            && p.proba.kezelo.szerkeszto.borrow().lanc() == "sepia=1;"
    })?;
    pad.var("a rács visszahozta a szerkesztett jelet", |p| {
        p.proba
            .kezelo
            .allapot
            .borrow()
            .csoportban_van_szerkesztett(0)
    })?;
    pad.var("a mappa Mentés gombja újra aktív", Pad::fejlec_mentheto)?;
    assert_eq!(
        pad.proba.kezelo.szerkeszto.borrow().lanc(),
        "sepia=1;",
        "a néző megőrizte a szerkesztést"
    );

    mentes_a_fajlmenubol(&mut pad)?;
    let mentett = picasapy_referencia_fajl("picasapy-vissza-873/mentett.jpg")?;
    let elteres = png_osszevetese(&pad.mappa.join("kep.jpg"), &mentett, 8)?;
    assert!(elteres.egyezik(0.01), "a második mentés eltér: {elteres:?}");

    jo(fs::write(pad.mappa.join("kep.jpg"), b"external program changed the image"))?;
    visszaallitas_kerdes_megnyitasa(&mut pad)?;
    pad.egerrel(pad.vissza_gomb_helye("vissza"));
    pad.var("megnyílt a külső változás kérdése", |p| p.lap() == 5)?;
    let ablak = pad.proba.app.global::<MentesAllapot>();
    assert_eq!(
        ablak.get_szoveg().as_str(),
        "Ez a fájl a PicasaPy programon kívül módosult. Ha a visszaállítást választja, a módosítások elvesznek."
    );
    assert_eq!(ablak.get_masodik_sor().as_str(), "Vissza szeretne térni?");
    let kulso = terulet_elteres(
        &pad.kepernyo(),
        "picasapy-vissza-873/kulso-kerdes.png",
        (304, 252, 392, 135),
    )?;
    let sor = format!(
        "FELULETHUSEG: vissza-kulso-kerdes terulet=304,252,392x135 kuszob=64 eltero={}/{}\n",
        kulso.0, kulso.1
    );
    jo(std::io::stdout().write_all(sor.as_bytes()))?;
    assert!(kulso.0 * 20 <= kulso.1, "a külső változás kérdése eltér: {kulso:?}");
    pad.egerrel(pad.kulso_vissza_gomb_helye());
    pad.var("visszaállt a PicasaPy eredeti képe", |p| {
        p.keszen()
            && p.bajtok("kep.jpg").is_ok_and(|bajtok| bajtok == eredeti_bajtok)
            && !p.mentheto()
            && p.proba.kezelo.szerkeszto.borrow().lanc().is_empty()
    })?;
    assert_eq!(pad.bajtok("kep.jpg")?, jo(fs::read(&eredeti))?);
    assert!(pad.mappa.join(".picasaoriginals/kep.jpg").is_file());
    assert!(!pad.ini()?.contains("filters="));
    assert!(!pad.ini()?.contains("rotate="));
    assert_eq!(pad.proba.kezelo.szerkeszto.borrow().lanc(), "");
    pad.var("a mappa Mentés gombja inaktív marad", |p| !p.fejlec_mentheto())?;
    Ok(())
}

#[test]
fn tobb_kijelolt_kep_visszaallitasa_mindket_fajlt_visszahozza() -> Eredmeny {
    let mut pad = Pad::uj("vissza-tobb", &["kep.jpg", "b.jpg"], SZEPIA_FORGATVA)?;
    let eredeti = pad.bajtok("kep.jpg")?;
    for nev in ["kep.jpg", "b.jpg"] {
        crate::mentes_masolat::eredeti::kep_mentese(&pad.mappa.join(nev))
            .map_err(|hiba| format!("{hiba:?}"))?;
    }
    for id in 0..2 {
        pad.belyegkep(id, false)?;
    }
    pad.proba.kep_kattintas(0, &[])?;
    pad.proba.kep_kattintas(1, &[Key::Shift])?;
    pad.var("a két kép visszaállítható", |p| {
        p.proba.app.global::<MentesAllapot>().get_van_visszaallithato()
    })?;

    visszaallitas_kerdes_megnyitasa(&mut pad)?;
    let ablak = pad.proba.app.global::<MentesAllapot>();
    assert_eq!(ablak.get_vissza_kijelolt_db(), 2);
    assert_eq!(ablak.get_visszaallithato_db(), 2);
    assert_eq!(ablak.get_visszavonhato_db(), 2);
    assert_eq!(
        ablak.get_szoveg().as_str(),
        "Visszatér a fájlok eredeti változatához?"
    );
    pad.egerrel(pad.vissza_gomb_helye("vissza"));
    pad.var("mindkét kép visszaállt", |p| {
        p.keszen()
            && p.bajtok("kep.jpg").is_ok_and(|b| b == eredeti)
            && p.bajtok("b.jpg").is_ok_and(|b| b == eredeti)
    })?;
    assert!(pad.mappa.join(".picasaoriginals/kep.jpg").is_file());
    assert!(pad.mappa.join(".picasaoriginals/b.jpg").is_file());
    Ok(())
}

#[test]
fn a_visszaallitas_gombjai_ablakmagassag_elteresnel_is_kattinthatoak() -> Eredmeny {
    for magassag in [675, 680, 685] {
        let nev = format!("vissza-magassag-{magassag}");
        let mut pad = Pad::felepit_magassag(
            &nev,
            &["kep.jpg"],
            SZEPIA_FORGATVA,
            false,
            magassag,
        )?;
        crate::mentes_masolat::eredeti::kep_mentese(&pad.mappa.join("kep.jpg"))
            .map_err(|hiba| format!("{hiba:?}"))?;
        pad.belyegkep(0, false)?;
        pad.proba.kep_kattintas(0, &[])?;
        pad.var("engedélyezett a Visszaállítás", |p| {
            p.proba.app.global::<MentesAllapot>().get_van_visszaallithato()
        })?;
        visszaallitas_kerdes_megnyitasa(&mut pad)?;
        pad.egerrel(pad.vissza_gomb_helye("cancel"));
        pad.var("bezárult a kérdés", |p| p.lap() == 0)?;
        assert!(pad.mappa.join(".picasaoriginals/kep.jpg").is_file());
    }
    Ok(())
}

#[path = "mentes_eredeti_felulet_javitas_tesztek.rs"]
mod javitas;
