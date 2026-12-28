// A Retusálás valódi megnyitási utas felületi próbája (#596): rács,
// szerkesztő, Retusálás csempe, Ctrl-kattintás és Ctrl-húzás, cél kijelölése
// élő előnézettel és Finomítás felirattal, véglegesítés a folt peremével,
// a panel gombjai, Alkalmaz ini-mentéssel a teljes bejegyzéssel, újranyitás
// a mentett folttal, Alaphelyzet és visszahozás, Mégse mentés nélkül, a
// Kiegyenesítés védelme és a megnyitott panel PicasaPy-képe.

use super::{foto_iras, Proba};
use image::{ImageFormat, Rgb, RgbImage};
use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, LogicalPosition};
use std::io::Write;

impl Proba {
    fn eger_mozgatas(&mut self, x: f32, y: f32) {
        let w = self.app.window();
        w.dispatch_event(WindowEvent::PointerMoved {
            position: LogicalPosition::new(x, y),
        });
        self.kezelo.utem(&self.app);
    }

    fn ctrl_kattint(&mut self, x: f32, y: f32) {
        let ctrl: slint::SharedString = Key::Control.into();
        self.app
            .window()
            .dispatch_event(WindowEvent::KeyPressed { text: ctrl.clone() });
        self.kattint(x, y);
        self.app
            .window()
            .dispatch_event(WindowEvent::KeyReleased { text: ctrl });
        self.kezelo.utem(&self.app);
    }

    fn ctrl_huz(&mut self, x0: f32, y0: f32, x1: f32, y1: f32) {
        let ctrl: slint::SharedString = Key::Control.into();
        self.app
            .window()
            .dispatch_event(WindowEvent::KeyPressed { text: ctrl.clone() });
        self.huz(x0, y0, x1, y1);
        self.app
            .window()
            .dispatch_event(WindowEvent::KeyReleased { text: ctrl });
        self.kezelo.utem(&self.app);
    }

    fn esc(&mut self) {
        let w = self.app.window();
        let esc: slint::SharedString = Key::Escape.into();
        w.dispatch_event(WindowEvent::KeyPressed { text: esc.clone() });
        w.dispatch_event(WindowEvent::KeyReleased { text: esc });
        self.kezelo.utem(&self.app);
    }
}

/// Sötét képpontok száma a panel egy téglalapjában (felirat jelenlétéhez).
fn tinta(kep: &RgbImage, x: u32, y: u32, szel: u32, mag: u32) -> usize {
    let mut db = 0;
    for py in y..y + mag {
        for px in x..x + szel {
            if kep.get_pixel(px, py).0[0] < 150 {
                db += 1;
            }
        }
    }
    db
}

#[test]
fn a_retusalas_panel_foltot_javit_es_az_alkalmaz_az_inibe_ir() -> Result<(), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("596-retouch")?;
    let album = alap.0.join("album");
    let ini = album.join(".picasa.ini");
    // 720x500 pontosan akkora, mint a néző képterülete 1000x680-as ablaknál:
    // a kép a (280, 75) ponttól 1:1-ben rajzolódik, a közepe a (640, 317) pont.
    // A fekete négyzet 350..371 x 240..261, a folt sugara induláskor 25
    // képpont. A négyzetből jobbra fekete sáv fut ki a folt körén túlra
    // (371..411 x 247..254), hogy a perempróba a kör peremén lévő valódi
    // képtartalmat vizsgálja, ne a körön kívüli szürke hátteret.
    let mut minta = RgbImage::from_pixel(720, 500, Rgb([180, 180, 180]));
    for y in 240..261 {
        for x in 350..371 {
            minta.put_pixel(x, y, Rgb([0, 0, 0]));
        }
    }
    for y in 247..254 {
        for x in 371..411 {
            minta.put_pixel(x, y, Rgb([0, 0, 0]));
        }
    }
    let foto = foto_iras(&album.join("kep.png"), &minta, ImageFormat::Png)?;
    let album_klon = album.clone();
    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album_klon, &[foto])?;
        let _ = p.rajzol();
        let cella_szel = crate::elrendezes::cella_kiosztott_szelesseg(722.0, 144.0);
        p.dupla_kattint(272.0 + cella_szel / 2.0, 306.0);
        assert!(p.app.get_nezo_nyitva(), "dupla kattintásra nyíljon a néző");
        p.varj("nagy kép betöltés", |p| {
            p.app.get_szerkeszto_allapot().szerkesztheto
        })?;
        assert_eq!(p.rajzol().get_pixel(640, 317).0, [0, 0, 0]);

        // Retusálás csempe (19..99, 248..312): megnyílik a panel.
        p.kattint(59.0, 280.0);
        let allapot = p.app.get_szerkeszto_allapot();
        assert_eq!(allapot.aktiv_eszkoz, "retouch");
        assert!(!allapot.retouch_alkalmazhato);
        assert!(!allapot.retouch_visszavonhato);
        assert!((allapot.retouch_csuszka - 0.5).abs() < 0.001);
        assert!((allapot.retouch_ecset - 0.25).abs() < 0.001);
        // a Finomítás felirat helye (18..75, 306..322) még üres
        let tinta_elotte = tinta(&p.rajzol(), 18, 306, 57, 16);

        // Ctrl melletti kattintás nem jelöl ki foltot.
        p.ctrl_kattint(640.0, 317.0);
        assert!(!p.app.get_szerkeszto_allapot().retouch_cel_van);

        // Illesztett nézetben nincs mit mozgatni (PicasaPy `clampPan`, #965).
        p.ctrl_huz(640.0, 317.0, 700.0, 317.0);
        assert_eq!(p.rajzol().get_pixel(640, 317).0, [0, 0, 0]);

        // Nagyítva a Ctrl-húzás a képet mozgatja: a fekete négyzet 60 képponttal
        // jobbra kerül, visszafelé húzva az eredeti helyére áll.
        p.app
            .global::<crate::felulet_generalt::NezoNagyitasAllapot>()
            .set_ertek(1.0);
        slint::platform::update_timers_and_animations();
        p.ctrl_huz(640.0, 317.0, 700.0, 317.0);
        let kep = p.rajzol();
        assert!(kep.get_pixel(700, 317).0[0] < 50, "a kép elmozdult");
        assert!(kep.get_pixel(610, 317).0[0] > 170, "a régi hely üres");
        assert!(!p.app.get_szerkeszto_allapot().retouch_cel_van);
        p.ctrl_huz(700.0, 317.0, 640.0, 317.0);
        assert_eq!(p.rajzol().get_pixel(640, 317).0, [0, 0, 0]);
        p.app
            .global::<crate::felulet_generalt::NezoNagyitasAllapot>()
            .invoke_illeszt();
        slint::platform::update_timers_and_animations();

        // Első kattintás a folt közepére: függő kijelölés, Finomítás felirat.
        p.kattint(640.0, 317.0);
        let allapot = p.app.get_szerkeszto_allapot();
        assert!(allapot.retouch_cel_van);
        assert!(!allapot.retouch_alkalmazhato);
        let tinta_utana = tinta(&p.rajzol(), 18, 306, 57, 16);
        assert!(
            tinta_utana > tinta_elotte + 40,
            "a Finomítás felirat látszik: {tinta_elotte} -> {tinta_utana}"
        );

        // Egérmozgatás a tiszta forrásterületre kattintás nélkül: élő
        // előnézet javítja a foltot, de a folt még nem végleges.
        // A közép a PicasaPy futtatásával 167 (25 képpontos sugár).
        p.eger_mozgatas(548.705, 317.0);
        p.varj("élő előnézet mozgatásra", |p| {
            p.app.get_szerkeszto_allapot().retouch_cel_van
                && !p.app.get_szerkeszto_allapot().retouch_alkalmazhato
                && p.rajzol().get_pixel(640, 317).0[0] > 150
        })?;

        // Második kattintás véglegesít. A folt pereme: a körön belül a
        // peremhez közel sötétebb az átmenet, mint a közepe, a körön kívül
        // a fekete négyzet érintetlen.
        p.kattint(548.705, 317.0);
        p.varj("folt véglegesítve", |p| {
            p.app.get_szerkeszto_allapot().retouch_alkalmazhato
                && !p.app.get_szerkeszto_allapot().retouch_cel_van
                && p.rajzol().get_pixel(640, 317).0[0] > 150
        })?;
        let kep = p.rajzol();
        // Valódi perempróba a fekete sávon: a kör középpontja (640, 317),
        // sugara 23 képpont. A sáv a körön túl is fekete, ezért a peremhez
        // közeli belső pontnak (661, a középponttól 21 képpontra) a fekete
        // külső tartalomhoz kell simulnia: jóval sötétebb a javított
        // középnél, nem a forrás szürkéje, és a körön kívüli sáv (665,
        // 25 képpontra) érintetlenül fekete marad.
        let kozep = i32::from(kep.get_pixel(640, 317).0[0]);
        let perem_belul = i32::from(kep.get_pixel(661, 317).0[0]);
        let perem_kivul = i32::from(kep.get_pixel(665, 317).0[0]);
        assert!(
            perem_kivul < 50,
            "a körön kívüli fekete sáv érintetlen: {perem_kivul}"
        );
        assert!(
            perem_belul < 140 && kozep - perem_belul > 40,
            "a perem a fekete sávhoz simul, nem ugrik a forrás szürkéjére: \
             közép {kozep}, peremen belül {perem_belul}, kívül {perem_kivul}"
        );
        // PicasaPy mért értéke 19; nulla sem mehet át.
        assert!(
            perem_belul > perem_kivul && perem_belul > 0 && perem_belul <= 60,
            "a peremen belül a sávhoz simul: \
             belül {perem_belul}, kívül {perem_kivul}"
        );

        // Folt visszavonása (18..136, 342..370), majd Folt újra (143..261).
        p.kattint(77.0, 350.0);
        p.varj("folt visszavonva", |p| {
            !p.app.get_szerkeszto_allapot().retouch_alkalmazhato
                && p.app.get_szerkeszto_allapot().retouch_ujranezheto
                && p.rajzol().get_pixel(640, 317).0[0] < 50
        })?;
        p.kattint(202.0, 350.0);
        p.varj("folt újra", |p| {
            p.app.get_szerkeszto_allapot().retouch_alkalmazhato
                && p.rajzol().get_pixel(640, 317).0[0] > 150
        })?;

        // Alaphelyzet (80..198, 306..334): a piszkozat kiürül, de a Folt
        // visszavonása visszahozza.
        p.kattint(139.0, 311.0);
        p.varj("alaphelyzet", |p| {
            !p.app.get_szerkeszto_allapot().retouch_alkalmazhato
                && p.app.get_szerkeszto_allapot().retouch_visszavonhato
                && p.rajzol().get_pixel(640, 317).0[0] < 50
        })?;
        p.kattint(77.0, 350.0);
        p.varj("alaphelyzet visszavonva", |p| {
            p.app.get_szerkeszto_allapot().retouch_alkalmazhato
                && p.rajzol().get_pixel(640, 317).0[0] > 150
        })?;

        // Az ecsetméret-csúszka (74..201, 271..298) húzása állítja az
        // ecsetet; a bal végére húzva a legkisebb állás valódi nulla, nem
        // az induló középállás.
        p.huz(137.0, 280.0, 74.0, 280.0);
        let allapot = p.app.get_szerkeszto_allapot();
        assert!(
            allapot.retouch_csuszka.abs() < 0.001 && allapot.retouch_ecset.abs() < 0.001,
            "a csúszka minimuma nulla: csúszka {}, ecset {}",
            allapot.retouch_csuszka,
            allapot.retouch_ecset
        );
        p.huz(74.0, 280.0, 137.0, 280.0);
        assert!(p.app.get_szerkeszto_allapot().retouch_csuszka > 0.45);

        // Alkalmaz (18..136, 378..407): a teljes bejegyzés az inibe kerül,
        // céllal, forrással és sugárral. Cél a kép közepe, forrás a margós
        // festett képen kattintott pont, sugár 25/500.
        p.kattint(77.0, 393.0);
        p.varj("alkalmazás mentése", |p| {
            p.app.get_szerkeszto_allapot().aktiv_eszkoz.is_empty()
                && std::fs::read_to_string(&ini)
                    .map(|szoveg| szoveg.contains("filters=retouch=2,800080005c6d80000ccd;"))
                    .unwrap_or(false)
        })?;
        assert_eq!(
            p.app.get_szerkeszto_allapot().visszavonas,
            "Visszavonás: Retusálások"
        );
        let mentett_ini = std::fs::read_to_string(&ini).map_err(|h| h.to_string())?;

        // Újranyitás: a piszkozat a mentett folttal indul.
        p.kattint(59.0, 280.0);
        let allapot = p.app.get_szerkeszto_allapot();
        assert_eq!(allapot.aktiv_eszkoz, "retouch");
        assert!(
            allapot.retouch_alkalmazhato,
            "a mentett folt a piszkozatban"
        );
        assert!(allapot.retouch_alaphelyzet);
        assert!(!allapot.retouch_visszavonhato);

        // Alaphelyzet a mentett foltot is törli a piszkozatból, az ini nem
        // változik; a Folt visszavonása visszahozza.
        p.kattint(139.0, 311.0);
        p.varj("mentett folt alaphelyzete", |p| {
            !p.app.get_szerkeszto_allapot().retouch_alkalmazhato
                && p.rajzol().get_pixel(640, 317).0[0] < 50
        })?;
        assert_eq!(
            std::fs::read_to_string(&ini).map_err(|h| h.to_string())?,
            mentett_ini,
            "Alkalmaz nélkül az ini nem változik"
        );
        p.kattint(77.0, 350.0);
        p.varj("mentett folt visszahozva", |p| {
            p.app.get_szerkeszto_allapot().retouch_alkalmazhato
                && p.rajzol().get_pixel(640, 317).0[0] > 150
        })?;

        // Mégse függő kijelölésnél a PicasaPy mért viselkedése szerint csak
        // a kijelölést dobja el, az eszköz nyitva marad, a mentett folt a
        // piszkozatban marad. Függő kijelölésnél a Finomítás felirat miatt
        // a gombok 23 képponttal lejjebb állnak, a Mégse közepe (203, 416).
        p.kattint(640.0, 317.0);
        assert!(p.app.get_szerkeszto_allapot().retouch_cel_van);
        p.eger_mozgatas(548.705, 317.0);
        p.kattint(203.0, 416.0);
        let allapot = p.app.get_szerkeszto_allapot();
        assert_eq!(allapot.aktiv_eszkoz, "retouch");
        assert!(!allapot.retouch_cel_van);
        assert!(allapot.retouch_alkalmazhato);
        assert_eq!(
            std::fs::read_to_string(&ini).map_err(|h| h.to_string())?,
            mentett_ini
        );

        // Második Mégse (144..262, 378..407): kilép, az ini változatlan.
        p.kattint(203.0, 393.0);
        assert_eq!(p.app.get_szerkeszto_allapot().aktiv_eszkoz, "");
        assert_eq!(
            std::fs::read_to_string(&ini).map_err(|h| h.to_string())?,
            mentett_ini
        );

        // A Kiegyenesítés védelme: a csempe (100..180, 120..184) megnyitja
        // az eszközt, a panel és a kép fölötti sáv látszik, Esc kilép.
        p.kattint(140.0, 152.0);
        assert_eq!(p.app.get_szerkeszto_allapot().aktiv_eszkoz, "tilt");
        let kep = p.rajzol();
        // a panel 0,45 átlátszósággal látszik: a csempék tintája halványabb,
        // de a panel hátterétől (kb. 240) jól elkülönül
        let halvany_tinta = (248..312)
            .flat_map(|y| (19..99).map(move |x| (x, y)))
            .filter(|&(x, y)| kep.get_pixel(x, y).0[0] < 200)
            .count();
        assert!(
            halvany_tinta > 100,
            "a Gyakori javítások panel kiegyenesítéskor is látszik: {halvany_tinta}"
        );
        assert!(
            kep.get_pixel(430, 550).0[0] > 60,
            "a kiegyenesítés sávja a kép fölött látszik"
        );
        p.esc();
        assert_eq!(p.app.get_szerkeszto_allapot().aktiv_eszkoz, "");

        // Vissza a rácshoz és újranyitás: a kép retusáltan látszik.
        p.kattint(67.0, 52.0);
        assert!(!p.app.get_nezo_nyitva());
        p.kezelo.nyiss_nezot(&p.app, 0);
        p.varj("újranyitás retusáltan", |p| {
            p.app.get_szerkeszto_allapot().szerkesztheto
                && p.rajzol().get_pixel(640, 317).0[0] > 150
        })?;
        assert!(p
            .kezelo
            .szerkeszto
            .borrow()
            .lanc()
            .contains("retouch=2,800080005c6d80000ccd;"));
        Ok(())
    })
    .join()
    .map_err(|_| "a tesztszál pánikolt".to_owned())?
}

/// Egy gomb keretének helye és mérete a specifikáció szerint: a keret
/// négy oldalának közepe a panel (226, 226, 226) hátterétől elkülönül, a
/// kereten kívül egy képponttal viszont már a háttér látszik.
fn gomb_keret(kep: &RgbImage, nev: &str, x: u32, y: u32, szel: u32, mag: u32) {
    let hatter = |px: u32, py: u32| (i32::from(kep.get_pixel(px, py).0[0]) - 226).abs() <= 6;
    let keret = |px: u32, py: u32| (i32::from(kep.get_pixel(px, py).0[0]) - 226).abs() >= 7;
    let (kx, ky) = (x + szel / 2, y + mag / 2);
    assert!(keret(kx, y), "{nev} felső kerete y={y}");
    assert!(hatter(kx, y - 1), "{nev} fölött a háttér látszik");
    assert!(
        keret(kx, y + mag - 1),
        "{nev} alsó kerete y={}",
        y + mag - 1
    );
    assert!(hatter(kx, y + mag), "{nev} alatt a háttér látszik");
    assert!(keret(x, ky), "{nev} bal kerete x={x}");
    assert!(hatter(x - 1, ky), "{nev} bal oldalán a háttér látszik");
    assert!(
        keret(x + szel - 1, ky),
        "{nev} jobb kerete x={}",
        x + szel - 1
    );
    assert!(hatter(x + szel, ky), "{nev} jobb oldalán a háttér látszik");
}

/// A megnyitott Retusálás panel képe a PicasaPy offscreen méréséhez mérve,
/// azonos állapotban: 1000x680 ablak, ugyanaz a minta, frissen nyitott panel.
#[test]
fn a_megnyitott_retusalas_panel_kepe_a_picasapyval_egyezik() -> Result<(), String> {
    let py_ut = crate::kepernyokep::picasapy_referencia_fajl(
        "picasapy-retouch/picasapy-retouch-panel.png",
    )?;
    let py_kep = image::open(&py_ut)
        .map_err(|hiba| format!("{} nem nyitható meg: {hiba}", py_ut.display()))?
        .into_rgb8();
    assert_eq!(
        py_kep.dimensions(),
        (1000, 680),
        "PicasaPy-referencia mérete"
    );

    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("596-retouch-kep")?;
    let album = alap.0.join("album");
    let mut minta = RgbImage::from_pixel(720, 500, Rgb([180, 180, 180]));
    for y in 240..261 {
        for x in 350..371 {
            minta.put_pixel(x, y, Rgb([0, 0, 0]));
        }
    }
    let foto = foto_iras(&album.join("kep.png"), &minta, ImageFormat::Png)?;
    let album_klon = album.clone();
    let sajat = std::thread::spawn(move || -> Result<RgbImage, String> {
        let mut p = Proba::uj(&album_klon, &[foto])?;
        let _ = p.rajzol();
        let cella_szel = crate::elrendezes::cella_kiosztott_szelesseg(722.0, 144.0);
        p.dupla_kattint(272.0 + cella_szel / 2.0, 306.0);
        p.varj("nagy kép betöltés", |p| {
            p.app.get_szerkeszto_allapot().szerkesztheto
        })?;
        p.kattint(59.0, 280.0);
        assert_eq!(p.app.get_szerkeszto_allapot().aktiv_eszkoz, "retouch");
        // az egér a panelen kívül, hogy ecsetkör ne rajzolódjon a képre
        p.eger_mozgatas(500.0, 650.0);
        p.varj("panel állandósul", |p| {
            p.app.get_szerkeszto_allapot().aktiv_eszkoz == "retouch"
        })?;
        Ok(p.rajzol())
    })
    .join()
    .map_err(|_| "a tesztszál pánikolt".to_owned())??;

    // A vezérlők helye és mérete külön is a specifikáció szerint áll
    // (szerkeszto-panel-meretek.md 6.3, a panel a (0, 120) ponttól
    // 276x288): cím 256 képpont x=14-nél, útmutató és ecsetfelirat a
    // PicasaPy mért helyén x=10-nél, csúszka 127x27 x=74-nél, a gombok
    // 118 képpont szélesek x=18/143/144-nél, az Alaphelyzet x=80-nál.
    assert!(tinta(&sajat, 14, 120, 256, 16) > 100, "a cím a helyén");
    assert_eq!(tinta(&sajat, 0, 120, 14, 16), 0, "a cím bal margója üres");
    assert!(
        tinta(&sajat, 12, 144, 258, 96) > 500,
        "az útmutató a helyén"
    );
    assert!(
        tinta(&sajat, 18, 248, 243, 16) > 50,
        "az ecsetfelirat a helyén"
    );
    assert_eq!(
        tinta(&sajat, 0, 248, 18, 16),
        0,
        "az ecsetfelirat bal határa"
    );
    assert_eq!(
        tinta(&sajat, 261, 248, 15, 16),
        0,
        "az ecsetfelirat jobb határa"
    );
    // a csúszka vájata x=74-től 127 képpont széles, y=282-nél fut
    let vajat = i32::from(sajat.get_pixel(76, 282).0[0]);
    assert!(
        (vajat - 226).abs() >= 20,
        "a csúszka vájata x=74-nél: {vajat}"
    );
    assert!(
        (i32::from(sajat.get_pixel(73, 282).0[0]) - 226).abs() <= 6,
        "a csúszkától balra a háttér látszik"
    );
    assert!(
        (i32::from(sajat.get_pixel(201, 282).0[0]) - 226).abs() <= 6,
        "a csúszkától jobbra a háttér látszik"
    );
    gomb_keret(&sajat, "Alaphelyzet", 80, 306, 118, 28);
    gomb_keret(&sajat, "Folt visszavonása", 18, 342, 118, 28);
    gomb_keret(&sajat, "Folt újra", 143, 342, 118, 28);
    gomb_keret(&sajat, "Alkalmaz", 18, 378, 118, 29);
    gomb_keret(&sajat, "Mégse", 144, 378, 118, 29);

    // az útmutató utolsó sorának ("pásztázhat.") betűi nincsenek elvágva
    for (nev, kep) in [("PicasaPy", &py_kep), ("PicaRust", &sajat)] {
        let sotet = (241..245)
            .flat_map(|y| (10..66).map(move |x| (x, y)))
            .filter(|&(x, y)| kep.get_pixel(x, y).0[0] < 180)
            .count();
        assert!(
            sotet >= 20,
            "{nev}: az útmutató utolsó sora hiányos: {sotet}"
        );
    }

    // a panel területe a fülsáv alatt: 0,46 ponttól 280x340
    let vag = |kep: &RgbImage| image::imageops::crop_imm(kep, 0, 46, 280, 340).to_image();
    let elteres = crate::kepernyokep::kepek_osszevetese(&vag(&sajat), &vag(&py_kep), 64)?;
    writeln!(
        std::io::stdout(),
        "FELULETHUSEG: retouch-panel terulet=0,46,280x340 kuszob=64 eltero={}/{}",
        elteres.eltero_pixel,
        elteres.osszes_pixel
    )
    .map_err(|hiba| hiba.to_string())?;
    assert!(
        elteres.eltero_pixel as f64 / elteres.osszes_pixel as f64 <= 0.05,
        "a megnyitott Retusálás panel képe 5% fölött eltér: {}/{}",
        elteres.eltero_pixel,
        elteres.osszes_pixel
    );
    Ok(())
}

/// A képterület közepének (a javított pont környékének) legnagyobb eltérése két rajz között.
fn kozep_elterese(egyik: &RgbImage, masik: &RgbImage) -> u8 {
    (313..322)
        .flat_map(|y| (636..645).map(move |x| (x, y)))
        .map(|(x, y)| egyik.get_pixel(x, y).0[0].abs_diff(masik.get_pixel(x, y).0[0]))
        .max()
        .unwrap_or(0)
}

#[test]
fn a_legkisebb_ecset_kicsinyitett_kepen_is_kepernyo_meret_es_a_megse_eldobja() -> Result<(), String>
{
    // 1440x1000-es kép, magasságra korlátozott nézet (#615).
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("615-retouch")?;
    let album = alap.0.join("album");
    let ini = album.join(".picasa.ini");
    let mut minta = RgbImage::from_pixel(1440, 1000, Rgb([180, 180, 180]));
    // 5 képpontos pont: a dekódolt képen (1024x711, 5 képpontos ecset) a
    // PicasaPy is javít rajta, 60..82 árnyalatnyit; a 13 képpontos folt ott
    // sem változik.
    for y in 498..503 {
        for x in 718..723 {
            minta.put_pixel(x, y, Rgb([0, 0, 0]));
        }
    }
    let foto = foto_iras(&album.join("kep.png"), &minta, ImageFormat::Png)?;
    let album_klon = album.clone();
    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album_klon, &[foto])?;
        let _ = p.rajzol();
        let cella_szel = crate::elrendezes::cella_kiosztott_szelesseg(722.0, 144.0);
        p.dupla_kattint(272.0 + cella_szel / 2.0, 306.0);
        assert!(p.app.get_nezo_nyitva(), "dupla kattintásra nyíljon a néző");
        p.varj("nagy kép betöltés", |p| {
            p.app.get_szerkeszto_allapot().szerkesztheto
                && p.rajzol().get_pixel(640, 317).0[0] < 150
        })?;
        let ini_elotte = std::fs::read_to_string(&ini).unwrap_or_default();

        // Retusálás panel, az ecsetméret-csúszka a legkisebb állásra.
        p.kattint(59.0, 280.0);
        assert_eq!(p.app.get_szerkeszto_allapot().aktiv_eszkoz, "retouch");
        p.huz(137.0, 280.0, 74.0, 280.0);
        assert!(p.app.get_szerkeszto_allapot().retouch_ecset.abs() < 0.001);
        let kep_elotte = p.rajzol();

        // Két kattintás lerakja a foltot (cél a fekete négyzet közepe,
        // forrás balra a szürke területen), de Alkalmaz még nem volt.
        p.kattint(640.0, 317.0);
        assert!(p.app.get_szerkeszto_allapot().retouch_cel_van);
        p.kattint(540.0, 317.0);
        assert!(p.app.get_szerkeszto_allapot().retouch_alkalmazhato);
        // A folt Mégse előtt már látszik.
        p.varj("lerakott folt látszik Mégse előtt", |p| {
            kozep_elterese(&p.rajzol(), &kep_elotte) > 15
        })
        .map_err(|hiba| {
            let elteres = kozep_elterese(&p.rajzol(), &kep_elotte);
            format!("{hiba}; eltérés: {elteres}")
        })?;

        // Mégse (144..262, 378..407): a lerakott folt elvész, az eszköz
        // kilép, a kép visszaáll, az ini változatlan.
        p.kattint(203.0, 393.0);
        assert_eq!(p.app.get_szerkeszto_allapot().aktiv_eszkoz, "");
        p.varj("kép visszaállt Mégse után", |p| {
            kozep_elterese(&p.rajzol(), &kep_elotte) == 0
        })?;
        assert_eq!(
            std::fs::read_to_string(&ini).unwrap_or_default(),
            ini_elotte,
            "Mégse után a .picasa.ini nem változik"
        );
        // A panelt újra megnyitva a képterület képpontra az eredeti.
        p.kattint(59.0, 280.0);
        assert_eq!(p.app.get_szerkeszto_allapot().aktiv_eszkoz, "retouch");
        p.varj("kép visszaállt panel újranyitásakor", |p| {
            kozep_elterese(&p.rajzol(), &kep_elotte) == 0
        })?;
        let kep_utana = p.rajzol();
        // csak a képterület (a feliratsáv 555-nél kezdődik): alatta az állapotsor a számolás
        // hosszától függően más szöveget mutat (#658)
        let eltero = (46..555)
            .flat_map(|y| (280..kep_elotte.width()).map(move |x| (x, y)))
            .filter(|&(x, y)| kep_elotte.get_pixel(x, y) != kep_utana.get_pixel(x, y))
            .count();
        assert_eq!(eltero, 0, "Mégse után a teljes képterület visszaáll");

        // Újra lerakva és Alkalmazva a sugár az iniben 0x01af.
        p.kattint(640.0, 317.0);
        p.kattint(540.0, 317.0);
        assert!(p.app.get_szerkeszto_allapot().retouch_alkalmazhato);
        p.kattint(77.0, 393.0);
        p.varj("alkalmazás mentése kicsinyített képen", |p| {
            p.app.get_szerkeszto_allapot().aktiv_eszkoz.is_empty()
                && std::fs::read_to_string(&ini)
                    .map(|szoveg| {
                        szoveg.contains("filters=retouch=2,80008000")
                            && szoveg.contains("800001af;")
                    })
                    .unwrap_or(false)
        })?;
        Ok(())
    })
    .join()
    .map_err(|_| "a felületi próba szála megszakadt".to_owned())?
}

#[test]
fn az_ecsetkor_vagott_kepen_a_folt_merete() -> Result<(), String> {
    // 720x500-as kép bal fele vágva (360x500). A néző képterülete
    // 692x456, a vágott kép 328x456-ban jelenik meg, a nagyítás 0,912.
    // Induló ecsettel (0,25) a kör sugara 100 * 0,25 * 0,912 = 22,8
    // képpont; a teljes forrásszélességgel számolva csak 11,4 lenne,
    // a kör nem mutatná a javított folt méretét (#615).
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj("615-vagott-ecsetkor")?;
    let album = alap.0.join("album");
    let minta = RgbImage::from_pixel(720, 500, Rgb([180, 180, 180]));
    let foto = foto_iras(&album.join("kep.png"), &minta, ImageFormat::Png)?;
    std::fs::write(
        album.join(".picasa.ini"),
        "[kep.png]\nfilters=crop64=1,000000008000ffff;\ncrop=rect64(000000008000ffff)\n",
    )
    .map_err(|h| h.to_string())?;
    let album_klon = album.clone();
    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album_klon, &[foto])?;
        let _ = p.rajzol();
        let cella_szel = crate::elrendezes::cella_kiosztott_szelesseg(722.0, 144.0);
        p.dupla_kattint(272.0 + cella_szel / 2.0, 306.0);
        assert!(p.app.get_nezo_nyitva(), "dupla kattintásra nyíljon a néző");
        p.varj("vágott kép betöltés", |p| {
            p.app.get_szerkeszto_allapot().szerkesztheto
                && p.app.get_szerkeszto_allapot().van_mentett_vagas
        })?;
        p.kattint(59.0, 280.0);
        let allapot = p.app.get_szerkeszto_allapot();
        assert_eq!(allapot.aktiv_eszkoz, "retouch");
        assert!(
            (allapot.retouch_nagyitas - 0.912).abs() < 0.02,
            "a nagyítás a vágott képhez tartozik: {}",
            allapot.retouch_nagyitas
        );
        // Egér a festett kép közepére: az ecsetkör gyűrűje a középponttól
        // mintegy 23 képpontra rajzolódik, nem 11-re.
        p.eger_mozgatas(640.0, 317.0);
        let kep = p.rajzol();
        let sotet = |x: u32| kep.get_pixel(x, 317).0[0] < 60;
        let bal = (560..640).rev().find(|&x| sotet(x));
        let jobb = (641..720).find(|&x| sotet(x));
        let (bal, jobb) = match (bal, jobb) {
            (Some(bal), Some(jobb)) => (bal, jobb),
            _ => return Err("az ecsetkör gyűrűje nem látszik".to_owned()),
        };
        let sugar = (jobb - bal) as f64 / 2.0;
        assert!(
            (19.0..=27.0).contains(&sugar),
            "az ecsetkör sugara vágott képen: {sugar} (bal {bal}, jobb {jobb})"
        );
        Ok(())
    })
    .join()
    .map_err(|_| "a felületi próba szála megszakadt".to_owned())?
}
