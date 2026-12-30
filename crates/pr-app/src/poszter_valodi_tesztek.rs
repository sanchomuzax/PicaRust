//! A Poszter készítése valódi menükattintással, billentyűkkel és lemezzel (#929).
//! A rács próbapadján futnak, az első cella egy valódi képfájl. A billentyűk és
//! a kattintások hatása a futtatott PicasaPy naplója szerint
//! (`referencia/picasapy-poszter/billentyuk.txt`).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use image::RgbImage;
use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, Model};

use super::Proba;

#[path = "poszter_papir_felulet_tesztek.rs"]
mod papir;
use crate::beallitas_tar::BeallitasIro;
use crate::felulet_generalt::{MenuAllapot, PoszterAllapot};
use crate::mappalista_nezet::TaroltErtek;
use crate::munkasok::Eredmeny;
use crate::poszter::IDOTULLEPES;
use crate::poszter_felulet::{bekot_korlatokkal, Korlatok, Orzo};
use crate::{AthelyezesAllapot, AthelyezesLap};

/// A 320x240-es "0.jpg" 200%-os lapjai soronként.
const LAPOK: [&str; 4] = ["0-0-0.jpg", "1-0-0.jpg", "0-1-0.jpg", "1-1-0.jpg"];

fn hiba(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// Igaz, ha a név egy posztermozaiké: `oszlop-sor-alapnév.jpg`.
fn lap_neve_e(nev: &str) -> bool {
    let mut reszek = nev.splitn(3, '-');
    let szam = |resz: Option<&str>| resz.is_some_and(|r| r.parse::<u32>().is_ok());
    szam(reszek.next()) && szam(reszek.next()) && reszek.next().is_some()
}

/// Próbaprogram a `Nyaralas` mappa egy valódi képével.
struct Kornyezet {
    p: Proba,
    gyoker: PathBuf,
    forras: PathBuf,
    orzo: Option<Orzo>,
}

impl Drop for Kornyezet {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.gyoker);
    }
}

impl Kornyezet {
    fn uj(nev: &str) -> Result<Self, String> {
        Self::korlatokkal(nev, Korlatok::default())
    }

    fn korlatokkal(nev: &str, korlatok: Korlatok) -> Result<Self, String> {
        let gyoker =
            std::env::temp_dir().join(format!("pr-poszter-929-{nev}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&gyoker);
        let forras = gyoker.join("Nyaralas").join("0.jpg");
        let gyorstar = gyoker.join("gyorstar");
        std::fs::create_dir_all(gyoker.join("Nyaralas")).map_err(hiba)?;
        std::fs::create_dir_all(&gyorstar).map_err(hiba)?;
        RgbImage::from_fn(320, 240, |x, y| {
            image::Rgb([(x % 256) as u8, (y % 256) as u8, 90])
        })
        .save(&forras)
        .map_err(hiba)?;
        let mut p = Proba::uj_beallitassal(680, Some(BeallitasIro::indit(gyorstar.clone())))?;
        p.kezelo.gyorstar = Some(gyorstar);
        p.kezelo.allapot.borrow_mut().fotok[0].ut = forras.clone();
        let orzo = bekot_korlatokkal(&p.app, &p.kezelo, korlatok);
        Ok(Self {
            p,
            gyoker,
            forras,
            orzo: Some(orzo),
        })
    }

    fn allapot(&self) -> PoszterAllapot<'_> {
        self.p.app.global::<PoszterAllapot>()
    }

    /// Kijelöli a képet, és a Létrehozás menüből nyitja meg a párbeszédet.
    fn nyit_menubol(&mut self) -> Result<(), String> {
        self.p.kep_kattintas(0, &[])?;
        self.menubol_nyit()
    }

    /// A Létrehozás menüből nyit, a mostani kijelöléssel.
    fn menubol_nyit(&mut self) -> Result<(), String> {
        self.p
            .menupont_kattintas("menuCreateRoot", "menuCreatePoster")?;
        self.porget();
        if !self.allapot().get_nyitva() {
            return Err("a menüből nem nyílt meg a párbeszéd".to_owned());
        }
        Ok(())
    }

    /// Egy újabb valódi kép a `Nyaralas` mappában, a rács `index`. helyén.
    fn kep_a_helyere(&mut self, index: usize, nev: &str) -> Result<PathBuf, String> {
        let ut = self.forras.with_file_name(nev);
        RgbImage::from_pixel(64, 48, image::Rgb([40, 90, 160]))
            .save(&ut)
            .map_err(hiba)?;
        self.p.kezelo.allapot.borrow_mut().fotok[index].ut = ut.clone();
        Ok(ut)
    }

    /// A mappa mostani tartalma a rácsba a változás-eredményen át, ahogy a figyelő küldi.
    fn ujraolvas(&mut self) -> Result<(), String> {
        let mappa = self.forras.parent().ok_or("nincs mappa")?;
        let mappak = pr_scan::fa_beolvas_kizarasokkal(mappa, &[]);
        let elozo = self.p.kezelo.allapot.borrow().konyvtar_pillanatkep();
        let valtozasok = pr_scan::kulonbseg(&elozo, &mappak);
        self.p
            .kezelo
            .eredmeny_ki
            .send(Eredmeny::Valtozasok { valtozasok, mappak })
            .map_err(hiba)?;
        self.porget();
        Ok(())
    }

    /// Megvárja, amíg a tárolt papírméret a háttérszálról megérkezett.
    fn var_a_papirra(&mut self) -> Result<(), String> {
        self.var_amig("a papírméret beolvasása", |k| {
            k.orzo.as_ref().is_some_and(Orzo::papir_megjott)
        })
    }

    fn tarolt_papir(&self) -> Option<String> {
        crate::beallitas_tar::ertek(&self.gyoker.join("gyorstar"), "paper")
    }

    /// Közvetlenül a beállításíróval, a program saját útján.
    fn beallitast_ir(&self, kulcs: &'static str, ertek: &str) -> Result<(), String> {
        let iro = self.p.kezelo.oldalsav_kezelo.borrow().iro.clone();
        iro.ok_or("nincs beállításíró")?
            .ment(vec![(kulcs, TaroltErtek::Szoveg(ertek.to_owned()))]);
        Ok(())
    }

    /// Újranyitás ugyanazzal a kijelöléssel.
    fn nyit_ujra(&mut self) {
        self.allapot().invoke_nyitas_kerve();
        self.porget();
    }

    /// A változásfigyelők (fókusz, megjelenés) és az időzítők lefutása.
    fn porget(&mut self) {
        self.p.menut_rajzol();
        self.p.kezelo.utem(&self.p.app);
        self.p.menut_rajzol();
    }

    fn var_amig(&mut self, mi: &str, teljesul: impl Fn(&Self) -> bool) -> Result<(), String> {
        let hatarido = Instant::now() + Duration::from_secs(30);
        while !teljesul(self) {
            if Instant::now() > hatarido {
                return Err(format!("nem következett be: {mi}"));
            }
            std::thread::sleep(Duration::from_millis(10));
            self.porget();
        }
        Ok(())
    }

    fn billentyu(&mut self, billentyu: Key) {
        self.p.billentyu(billentyu);
        self.porget();
    }

    fn szokoz(&mut self) {
        let ablak = self.p.app.window();
        ablak.dispatch_event(WindowEvent::KeyPressed { text: " ".into() });
        ablak.dispatch_event(WindowEvent::KeyReleased { text: " ".into() });
        self.porget();
    }

    fn kattint(&mut self, x: f32, y: f32) {
        self.p.kattint(x, y, &[]);
        self.porget();
    }

    /// A forrás mappájának lapjai (`oszlop-sor-` kezdetű nevek), rendezve.
    fn lapok(&self) -> Vec<String> {
        let Some(mappa) = self.forras.parent() else {
            return Vec::new();
        };
        let mut nevek: Vec<String> = std::fs::read_dir(mappa)
            .into_iter()
            .flatten()
            .flatten()
            .map(|b| b.file_name().to_string_lossy().into_owned())
            .filter(|nev| lap_neve_e(nev))
            .collect();
        nevek.sort();
        nevek
    }

    fn eredmeny_sorok(&self) -> Vec<String> {
        self.allapot()
            .get_eredmeny_sorok()
            .iter()
            .map(|sor| sor.to_string())
            .collect()
    }

    /// A Poszter menüpont szürke-e, a menü megnyitása után.
    fn menupont_szurke(&mut self) -> Result<bool, String> {
        self.porget();
        let cim = self
            .p
            .app
            .global::<MenuAllapot>()
            .get_cimek()
            .iter()
            .position(|cim| cim.azonosito == "menuCreateRoot")
            .ok_or("nincs Létrehozás menü")?;
        // a főmenü címei csak egyszer jelentik a helyüket, ezért a listát nem ürítjük
        let (x, y, szel, mag) = self
            .p
            .menupontok
            .borrow()
            .iter()
            .find(|(panel, sor, ..)| *panel == -1 && *sor == cim as i32)
            .map(|(_, _, x, y, szel, mag)| (*x, *y, *szel, *mag))
            .ok_or("nem rajzolódott ki a Létrehozás menü")?;
        self.kattint(x + szel / 2.0, y + mag / 2.0);
        let panelek = self.p.app.global::<MenuAllapot>().get_panelek();
        let tiltott = panelek
            .iter()
            .flat_map(|panel| panel.tetelek.iter().collect::<Vec<_>>())
            .find(|tetel| tetel.azonosito == "menuCreatePoster")
            .map(|tetel| tetel.tiltott);
        tiltott.ok_or_else(|| "nincs Poszter menüpont".to_owned())
    }
}

#[test]
fn a_nezoben_a_menupont_szurke_a_racsban_nem() -> Result<(), String> {
    let mut k = Kornyezet::uj("szurke")?;
    k.p.kep_kattintas(0, &[])?;
    assert!(!k.menupont_szurke()?, "rácsban kijelölt képpel él a pont");
    k.billentyu(Key::Escape);
    let id_ki = k.p.kezelo.eredmeny_ki.clone();
    assert!(crate::felulet::racs_felulet::kep_megnyitasa(
        &k.p.app,
        &k.p.kezelo.allapot,
        0,
        &id_ki
    ));
    k.porget();
    assert!(k.p.app.get_nezo_nyitva());
    assert!(k.menupont_szurke()?, "nézőben a pont szürke a PicasaPy-ban");
    Ok(())
}

#[test]
fn a_parbeszed_alatt_a_billentyuk_nem_jutnak_a_racsra() -> Result<(), String> {
    let mut k = Kornyezet::uj("billentyuk")?;
    k.nyit_menubol()?;
    for billentyu in [Key::Delete, Key::Return] {
        k.billentyu(billentyu);
        assert!(k.allapot().get_nyitva(), "a párbeszéd bezárult");
        assert!(!k.p.app.get_nezo_nyitva(), "az Enter a rácsra jutott");
        assert_eq!(
            k.p.app.global::<AthelyezesAllapot>().get_lap(),
            AthelyezesLap::Nincs,
            "a Delete a rácsra jutott"
        );
        assert!(!k.p.app.global::<AthelyezesAllapot>().get_nyitva());
    }
    k.billentyu(Key::Escape);
    assert!(!k.allapot().get_nyitva(), "az Esc nem zárta be");
    assert!(k.forras.exists());
    assert!(k.lapok().is_empty());
    Ok(())
}

#[test]
fn tab_szokoz_es_nyilak_a_picasapy_sorrendjeben() -> Result<(), String> {
    let mut k = Kornyezet::uj("tab")?;
    k.nyit_menubol()?;
    assert_eq!(
        k.allapot().get_fokusz(),
        -1,
        "első nyitáskor nincs vezérlőn"
    );
    for vart in [0, 1, 2, 3, 4, 0] {
        k.billentyu(Key::Tab);
        assert_eq!(k.allapot().get_fokusz(), vart, "Tab");
    }
    for vart in [4, 3, 2, 1, 0, 4] {
        k.billentyu(Key::Backtab);
        assert_eq!(k.allapot().get_fokusz(), vart, "Shift+Tab");
    }
    k.billentyu(Key::Tab);
    k.szokoz();
    assert_eq!(k.allapot().get_lista(), 1, "a Szóköz nyitja a listát");
    k.billentyu(Key::DownArrow);
    k.billentyu(Key::DownArrow);
    k.billentyu(Key::Return);
    assert_eq!(
        (k.allapot().get_lista(), k.allapot().get_nagyitas_index()),
        (0, 2)
    );
    // zárt listán a nyilak léptetnek, a széleken megállnak
    k.billentyu(Key::DownArrow);
    k.billentyu(Key::UpArrow);
    k.billentyu(Key::UpArrow);
    assert_eq!(k.allapot().get_nagyitas_index(), 1);
    k.szokoz();
    k.billentyu(Key::Escape);
    assert_eq!(k.allapot().get_lista(), 0, "az Esc a listát zárja");
    assert!(
        k.allapot().get_nyitva(),
        "az Esc nem zárhatja a párbeszédet"
    );
    k.szokoz();
    k.billentyu(Key::DownArrow);
    k.billentyu(Key::Tab);
    assert_eq!(k.allapot().get_lista(), 0);
    assert_eq!(k.allapot().get_nagyitas_index(), 1, "a Tab nem választ");
    assert_eq!(k.allapot().get_fokusz(), 1);
    k.billentyu(Key::DownArrow);
    k.billentyu(Key::DownArrow);
    assert_eq!(k.allapot().get_papir_index(), 1);
    k.billentyu(Key::Tab);
    k.szokoz();
    assert!(k.allapot().get_atfedes(), "a Szóköz nem pipálta ki");
    k.billentyu(Key::Escape);
    assert!(!k.allapot().get_nyitva());
    // újranyitáskor a fókusz megmarad, a választás alapállásba áll
    k.nyit_ujra();
    assert_eq!(k.allapot().get_fokusz(), 2);
    assert_eq!(k.allapot().get_nagyitas_index(), 0);
    assert!(!k.allapot().get_atfedes());
    assert!(k.lapok().is_empty());
    Ok(())
}

#[test]
fn a_listak_minden_sora_kattinthato_es_egyszerre_egy_nyilik() -> Result<(), String> {
    let mut k = Kornyezet::uj("listak")?;
    k.nyit_menubol()?;
    // a méret lista 9 sora (327,302 pontnál 430x184), alulról felfelé mind kattintható
    for sor in (0..9).rev() {
        k.kattint(500.0, 291.0);
        assert_eq!(k.allapot().get_lista(), 1);
        k.kattint(500.0, 314.0 + 20.0 * sor as f32);
        assert_eq!(k.allapot().get_lista(), 0, "a(z) {sor}. sor nem választ");
        assert_eq!(k.allapot().get_nagyitas_index(), sor);
    }
    for sor in [1, 0] {
        k.kattint(500.0, 324.0);
        assert_eq!(k.allapot().get_lista(), 2);
        k.kattint(500.0, 347.0 + 20.0 * sor as f32);
        assert_eq!(k.allapot().get_lista(), 0);
        assert_eq!(k.allapot().get_papir_index(), sor);
    }
    // a kereten belül, a listán kívül: csak a lista zárul, a jelölő nem vált
    k.kattint(500.0, 291.0);
    k.kattint(300.0, 361.0);
    assert_eq!(k.allapot().get_lista(), 0);
    assert!(k.allapot().get_nyitva());
    assert!(!k.allapot().get_atfedes());
    k.kattint(300.0, 361.0);
    assert!(k.allapot().get_atfedes(), "a jelölő kattintásra vált");
    // a kereten kívülre kattintás a listát és a párbeszédet is zárja
    k.kattint(500.0, 291.0);
    k.kattint(950.0, 120.0);
    assert_eq!(k.allapot().get_lista(), 0);
    assert!(!k.allapot().get_nyitva());
    assert!(k.lapok().is_empty());
    Ok(())
}

#[test]
fn esc_es_megse_utan_semmi_nem_keszul() -> Result<(), String> {
    let mut k = Kornyezet::uj("megse")?;
    k.nyit_menubol()?;
    k.billentyu(Key::Escape);
    assert!(!k.allapot().get_nyitva());
    k.nyit_ujra();
    k.kattint(728.0, 402.0);
    assert!(!k.allapot().get_nyitva(), "a Mégse nem zárta be");
    std::thread::sleep(Duration::from_millis(200));
    k.porget();
    assert!(!k.allapot().get_keszul());
    assert!(k.lapok().is_empty());
    Ok(())
}

#[test]
fn ok_utan_a_lapok_a_lemezen_vannak() -> Result<(), String> {
    let mut k = Kornyezet::uj("ok")?;
    let elotte = std::fs::read(&k.forras).map_err(hiba)?;
    k.nyit_menubol()?;
    k.var_a_papirra()?;
    k.kattint(673.0, 402.0);
    assert!(
        !k.allapot().get_nyitva(),
        "elfogadáskor a párbeszéd bezárul"
    );
    k.var_amig("a négy lap", |k| {
        k.lapok().len() == 4 && !k.allapot().get_keszul()
    })?;
    let mut vart = LAPOK.to_vec();
    vart.sort_unstable();
    assert_eq!(k.lapok(), vart);
    for nev in LAPOK {
        let lap = image::open(k.forras.with_file_name(nev)).map_err(hiba)?;
        assert_eq!((lap.width(), lap.height()), (160, 120), "{nev}");
    }
    assert_eq!(std::fs::read(&k.forras).map_err(hiba)?, elotte);
    // a kínált pár a rendszer mértékegységét követi, Windowson nem a környezeti változókét
    let vart_papir = crate::poszter_papir::rendszer()[0];
    k.var_amig("a papírméret mentése", |k| {
        k.tarolt_papir().as_deref() == Some(vart_papir)
    })?;
    Ok(())
}

#[test]
fn az_elkeszult_lapok_ujraolvasas_utan_a_racsban_es_az_utolso_nyilik_meg() -> Result<(), String> {
    let mut k = Kornyezet::uj("megnyitas")?;
    // valódi beolvasás a rácsban, hogy az újraolvasás is valódi legyen
    k.ujraolvas()?;
    k.nyit_menubol()?;
    k.kattint(673.0, 402.0);
    k.var_amig("a négy lap", |k| {
        k.lapok().len() == 4 && !k.allapot().get_keszul()
    })?;
    k.porget();
    let mappa = k.forras.parent().ok_or("nincs mappa")?.to_path_buf();
    assert_eq!(
        k.p.kezelo.figyelo_olvasas.ujraolvasando_elvesz(),
        [mappa],
        "a lapok mappájának célzott újraolvasása"
    );
    k.ujraolvas()?;
    let utolso = k.forras.with_file_name(LAPOK[3]);
    k.var_amig("a néző megnyílása", |k| k.p.app.get_nezo_nyitva())?;
    assert_eq!(
        k.p.app.get_nezo_cim().to_string(),
        utolso.display().to_string()
    );
    // a szerkesztő és a filmszalag is az új lapra váltott
    k.var_amig("a lap a szerkesztőben", |k| {
        let id = k.p.kezelo.allapot.borrow().foto_id_ut(&utolso);
        id.is_some() && k.p.kezelo.szerkeszto.borrow().kep_id() == id
    })?;
    assert!(k.p.app.get_nezo_filmszalag().row_count() > 0);
    let allapot = k.p.kezelo.allapot.borrow();
    // a lapok a forrás elé kerültek, a kijelölés mégis a forrásképen maradt
    assert_ne!(allapot.foto_id_ut(&k.forras), Some(0), "nem mozdult el");
    assert_eq!(allapot.kijelolt_utak(), [k.forras.clone()]);
    drop(allapot);
    assert!(!k.allapot().get_eredmeny_nyitva());
    Ok(())
}

#[test]
fn a_racsba_be_nem_kerulo_lapokat_az_eredmeny_ablak_sorolja_fel() -> Result<(), String> {
    let korlatok = Korlatok {
        nyitas: Duration::from_millis(100),
        ..Korlatok::default()
    };
    let mut k = Kornyezet::korlatokkal("eredmeny", korlatok)?;
    k.nyit_menubol()?;
    k.kattint(673.0, 402.0);
    k.var_amig("az eredmény ablaka", |k| k.allapot().get_eredmeny_nyitva())?;
    let mut vart = vec!["A poszterlapok elkészültek.".to_owned()];
    vart.extend(
        LAPOK
            .iter()
            .map(|nev| k.forras.with_file_name(nev).display().to_string()),
    );
    assert_eq!(k.eredmeny_sorok(), vart);
    k.billentyu(Key::Return);
    assert!(k.allapot().get_eredmeny_nyitva(), "az Enter nem zárja");
    k.billentyu(Key::Delete);
    assert!(!k.p.app.global::<AthelyezesAllapot>().get_nyitva());
    k.szokoz();
    assert!(!k.allapot().get_eredmeny_nyitva(), "a Szóköz zárja");
    Ok(())
}

#[test]
fn a_hibat_az_eredmeny_ablak_mutatja() -> Result<(), String> {
    let mut k = Kornyezet::uj("hiba")?;
    k.nyit_menubol()?;
    let elso = k.forras.with_file_name(LAPOK[0]);
    std::fs::create_dir(&elso).map_err(hiba)?;
    k.kattint(673.0, 402.0);
    k.var_amig("a hibaablak", |k| k.allapot().get_eredmeny_nyitva())?;
    let sorok = k.eredmeny_sorok();
    assert_eq!(sorok[0], "A poszterlapokat nem sikerült létrehozni.");
    assert!(sorok[1].contains("mappa áll"), "{sorok:?}");
    assert_eq!(k.lapok(), [LAPOK[0]]);
    k.billentyu(Key::Escape);
    assert!(!k.allapot().get_eredmeny_nyitva());
    Ok(())
}

static LASSU_HIVASOK: AtomicUsize = AtomicUsize::new(0);
static LASSU_ELENGEDVE: AtomicBool = AtomicBool::new(false);

/// A megszakításig "dolgozik", utána addig fejezi be a futó lapot, amíg a
/// próba el nem engedi (biztosítékul legfeljebb egy percig).
fn lassu_munkas(
    _: &Path,
    _: u32,
    _: bool,
    megszakitas: &AtomicBool,
    _: &mut dyn FnMut(usize, usize),
) -> Result<Vec<PathBuf>, String> {
    LASSU_HIVASOK.fetch_add(1, Ordering::SeqCst);
    let hatarido = Instant::now() + Duration::from_secs(60);
    while !(megszakitas.load(Ordering::SeqCst) && LASSU_ELENGEDVE.load(Ordering::SeqCst)) {
        if Instant::now() > hatarido {
            return Err("a próba nem állította le".to_owned());
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    Err(IDOTULLEPES.to_owned())
}

#[test]
fn az_idokorlat_leallitja_a_munkast_es_az_uj_inditas_kulon_fut() -> Result<(), String> {
    let korlatok = Korlatok {
        munka: Duration::from_millis(200),
        munkas: lassu_munkas,
        ..Korlatok::default()
    };
    let mut k = Kornyezet::korlatokkal("idokorlat", korlatok)?;
    k.nyit_menubol()?;
    k.kattint(673.0, 402.0);
    assert!(k.allapot().get_keszul(), "az állapotsáv mutatja a munkát");
    let most = Instant::now();
    k.p.kezelo.allapotsor_utem(&k.p.app, most);
    k.p.kezelo
        .allapotsor_utem(&k.p.app, most + Duration::from_millis(400));
    let felirat = k.p.app.get_allapot();
    assert!(felirat.contains("Poszter készítése"), "{felirat}");
    k.var_amig("az időtúllépés üzenete", |k| {
        k.allapot().get_eredmeny_nyitva()
    })?;
    assert_eq!(k.eredmeny_sorok()[1], IDOTULLEPES);
    assert!(k.allapot().get_keszul(), "a munkás még nem állt le");
    k.szokoz();
    k.nyit_ujra();
    k.kattint(673.0, 402.0);
    // a PicasaPy minden elfogadásra új háttérszálat indít
    k.var_amig("a második futás indulása", |_| {
        LASSU_HIVASOK.load(Ordering::SeqCst) == 2
    })?;
    LASSU_ELENGEDVE.store(true, Ordering::SeqCst);
    k.var_amig("a munkások leállása", |k| !k.allapot().get_keszul())?;
    assert!(k.lapok().is_empty());
    Ok(())
}

static KETTO_HIVASOK: AtomicUsize = AtomicUsize::new(0);
static KETTO_ELENGEDVE: AtomicBool = AtomicBool::new(false);

/// Addig áll, amíg a próba el nem engedi, utána a valódi motorral készít.
fn varakozo_munkas(
    forras: &Path,
    nagyitas: u32,
    atfedes: bool,
    megszakitas: &AtomicBool,
    haladas: &mut dyn FnMut(usize, usize),
) -> Result<Vec<PathBuf>, String> {
    KETTO_HIVASOK.fetch_add(1, Ordering::SeqCst);
    let hatarido = Instant::now() + Duration::from_secs(60);
    while !KETTO_ELENGEDVE.load(Ordering::SeqCst) {
        if Instant::now() > hatarido {
            return Err("a próba nem engedte el".to_owned());
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    crate::poszter::poszter_keszit(forras, nagyitas, atfedes, megszakitas, haladas)
}

/// A két kép lapjai: mindkét futás a saját forrásának lapjait írta meg.
fn ket_kep_lapjai(masik: &str) -> Vec<String> {
    let mut vart: Vec<String> = ["0.jpg", masik]
        .iter()
        .flat_map(|alap| {
            let alap = alap.trim_end_matches(".jpg").trim_end_matches(".png");
            ["0-0", "1-0", "0-1", "1-1"].map(|hely| format!("{hely}-{alap}.jpg"))
        })
        .collect();
    vart.sort_unstable();
    vart
}

#[test]
fn futo_poszter_mellett_a_masodik_is_elindul() -> Result<(), String> {
    let korlatok = Korlatok {
        munkas: varakozo_munkas,
        ..Korlatok::default()
    };
    let mut k = Kornyezet::korlatokkal("ketto", korlatok)?;
    k.kep_a_helyere(1, "masik.png")?;
    k.nyit_menubol()?;
    k.kattint(673.0, 402.0);
    k.p.kep_kattintas(1, &[])?;
    k.menubol_nyit()?;
    k.kattint(673.0, 402.0);
    k.var_amig("a két futás indulása", |_| {
        KETTO_HIVASOK.load(Ordering::SeqCst) == 2
    })?;
    assert!(!k.allapot().get_eredmeny_nyitva(), "a második elutasítva");
    assert!(k.allapot().get_keszul());
    KETTO_ELENGEDVE.store(true, Ordering::SeqCst);
    k.var_amig("mindkét futás vége", |k| !k.allapot().get_keszul())?;
    assert_eq!(k.lapok(), ket_kep_lapjai("masik.png"));
    Ok(())
}

#[test]
fn tobb_kijelolt_kepnel_az_elsonek_kattintott_a_forras() -> Result<(), String> {
    let mut k = Kornyezet::uj("sorrend")?;
    k.kep_a_helyere(1, "masodik.png")?;
    k.kep_a_helyere(4, "otodik.png")?;
    // kattintás az 5. képre, Ctrl+kattintás a 2. képre: az 5.-ből készül
    k.p.kep_kattintas(4, &[])?;
    k.p.kep_kattintas(1, &[Key::Control])?;
    k.menubol_nyit()?;
    k.kattint(673.0, 402.0);
    k.var_amig("a négy lap", |k| {
        k.lapok().len() == 4 && !k.allapot().get_keszul()
    })?;
    assert!(
        k.lapok().iter().all(|nev| nev.ends_with("-otodik.jpg")),
        "{:?}",
        k.lapok()
    );
    Ok(())
}

#[test]
fn kijeloles_nelkul_a_parbeszed_nem_nyilik() -> Result<(), String> {
    let mut k = Kornyezet::uj("ures")?;
    k.nyit_ujra();
    assert!(!k.allapot().get_nyitva());
    Ok(())
}

#[test]
fn a_valasztott_nagyitas_es_atfedes_a_lapokig_jut() -> Result<(), String> {
    let mut k = Kornyezet::uj("nagyitas")?;
    k.nyit_menubol()?;
    // a méret lista 3. sora a 400%, utána az átfedés jelölője
    k.kattint(500.0, 291.0);
    k.kattint(500.0, 354.0);
    k.kattint(300.0, 361.0);
    assert_eq!(
        (k.allapot().get_nagyitas_index(), k.allapot().get_atfedes()),
        (2, true)
    );
    k.kattint(673.0, 402.0);
    k.var_amig("a tizenhat lap", |k| {
        k.lapok().len() == 16 && !k.allapot().get_keszul()
    })?;
    // 320x240, 4x4 rész: 80x60-as cella, a belső széleken 8 illetve 6 képpont átfedés
    for (nev, meret) in [
        ("0-0-0.jpg", (88, 66)),
        ("1-1-0.jpg", (96, 72)),
        ("3-3-0.jpg", (88, 66)),
    ] {
        let lap = image::open(k.forras.with_file_name(nev)).map_err(hiba)?;
        assert_eq!((lap.width(), lap.height()), meret, "{nev}");
    }
    Ok(())
}

static BEZARAS_ELENGEDVE: AtomicBool = AtomicBool::new(false);

/// Az elengedésig áll, hogy a bezárás biztosan munka közben érje; a második
/// kép futása utána még késik, hogy a bezárás mindkettőt kénytelen legyen bevárni.
fn keso_munkas(
    forras: &Path,
    nagyitas: u32,
    atfedes: bool,
    megszakitas: &AtomicBool,
    haladas: &mut dyn FnMut(usize, usize),
) -> Result<Vec<PathBuf>, String> {
    let hatarido = Instant::now() + Duration::from_secs(60);
    while !BEZARAS_ELENGEDVE.load(Ordering::SeqCst) && Instant::now() < hatarido {
        std::thread::sleep(Duration::from_millis(5));
    }
    if forras.ends_with("masik.png") {
        std::thread::sleep(Duration::from_millis(700));
    }
    crate::poszter::poszter_keszit(forras, nagyitas, atfedes, megszakitas, haladas)
}

#[test]
fn a_bezaras_bevarja_a_lapokat() -> Result<(), String> {
    let korlatok = Korlatok {
        munkas: keso_munkas,
        ..Korlatok::default()
    };
    let mut k = Kornyezet::korlatokkal("bezaras", korlatok)?;
    k.kep_a_helyere(1, "masik.png")?;
    k.nyit_menubol()?;
    k.kattint(673.0, 402.0);
    k.p.kep_kattintas(1, &[])?;
    k.menubol_nyit()?;
    k.kattint(673.0, 402.0);
    assert!(k.lapok().is_empty(), "a munkások még késnek");
    let elengedo = std::thread::spawn(|| {
        std::thread::sleep(Duration::from_millis(300));
        BEZARAS_ELENGEDVE.store(true, Ordering::SeqCst);
    });
    // a program bezárásakor az őrző megy el először
    drop(k.orzo.take());
    assert_eq!(k.lapok(), ket_kep_lapjai("masik.png"));
    elengedo
        .join()
        .map_err(|_| "az elengedő szál pánikolt".to_owned())
}

#[path = "poszter_929_maradek_valodi_tesztek.rs"]
mod maradek_929;
