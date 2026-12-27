//! Keresés a lemezen a felületen: valódi kattintás az öt menütételen és valódi Ctrl+Enter.
//! Az indító helyettesített, valódi program nem indul.

use super::*;
use crate::felulet_generalt::KeresoAllapot;
use crate::lemezen_megkeres::{Argumentumok, Indito, Parancssor, Platform, Varakozas};
use crate::lemezen_megkeres_felulet::{bekot_inditoval, Orzo};
use crate::TarsitasAllapot;
use pr_thumbs::belyegkep::Pixelek;
use std::io;
use std::sync::Mutex;
use std::thread::ThreadId;
use std::time::{Duration, Instant};

/// A helyettesítő indító: feljegyzi a parancsot és a hívó szálát.
#[derive(Default)]
struct Rogzito {
    hivasok: Mutex<Vec<(Vec<String>, ThreadId)>>,
    kilepesi_kod: i32,
}

impl Indito for Rogzito {
    fn indit(&self, parancs: &Parancssor) -> io::Result<Varakozas> {
        let mut sor = vec![parancs.program.to_string()];
        match &parancs.argumentumok {
            Argumentumok::Nyers(nyers) => sor.push(nyers.to_string_lossy().into_owned()),
            Argumentumok::Lista(lista) => {
                sor.extend(lista.iter().map(|a| a.to_string_lossy().into_owned()));
            }
        }
        self.hivasok
            .lock()
            .map_err(|_| io::Error::other("mérgezett zár"))?
            .push((sor, std::thread::current().id()));
        let kod = self.kilepesi_kod;
        Ok(Box::new(move || Ok(kod)))
    }
}

struct Lemez {
    proba: Proba,
    rogzito: Arc<Rogzito>,
    _orzo: Orzo,
}

fn parancs(elemek: &[&str]) -> Vec<String> {
    elemek.iter().map(|elem| elem.to_string()).collect()
}

/// Időzítők és egy rövid várakozás: a háttérszálak elvégzik a dolgukat.
fn var_egy_kicsit() {
    std::thread::sleep(Duration::from_millis(40));
    slint::platform::update_timers_and_animations();
}

impl Lemez {
    fn uj(proba: Proba, kilepesi_kod: i32) -> Self {
        let rogzito = Arc::new(Rogzito {
            hivasok: Mutex::default(),
            kilepesi_kod,
        });
        let indito: Arc<dyn Indito> = Arc::clone(&rogzito) as Arc<dyn Indito>;
        let (felulet_ki, _felulet_be) = std::sync::mpsc::channel();
        let orzo = bekot_inditoval(
            &proba.app,
            &proba.kezelo.allapot,
            Platform::MacOs,
            indito,
            felulet_ki,
            None,
            (None, None),
        );
        Self {
            proba,
            rogzito,
            _orzo: orzo,
        }
    }

    fn hivasok(&self) -> Vec<(Vec<String>, ThreadId)> {
        self.rogzito
            .hivasok
            .lock()
            .map(|h| h.clone())
            .unwrap_or_default()
    }

    /// A legalább `darab` indításig (legfeljebb 2 mp) vár, majd még egy kicsit a fölöslegesre.
    fn inditasok(&self, darab: usize) -> Vec<Vec<String>> {
        let kezdet = Instant::now();
        while self.hivasok().len() < darab && kezdet.elapsed() < Duration::from_secs(2) {
            var_egy_kicsit();
        }
        var_egy_kicsit();
        self.hivasok().into_iter().map(|(sor, _)| sor).collect()
    }

    fn lenyom(&mut self, billentyuk: &[Key]) {
        let ablak = self.proba.app.window();
        for &billentyu in billentyuk {
            ablak.dispatch_event(WindowEvent::KeyPressed {
                text: billentyu.into(),
            });
        }
        for &billentyu in billentyuk.iter().rev() {
            ablak.dispatch_event(WindowEvent::KeyReleased {
                text: billentyu.into(),
            });
        }
        self.proba.kezelo.utem(&self.proba.app);
    }

    fn ctrl_enter(&mut self) {
        self.lenyom(&[Key::Control, Key::Return]);
    }

    fn jobb_kattintas(&mut self, x: f32, y: f32) {
        self.proba.menupontok.borrow_mut().clear();
        let hely = LogicalPosition::new(x, y);
        let ablak = self.proba.app.window();
        ablak.dispatch_event(WindowEvent::PointerMoved { position: hely });
        ablak.dispatch_event(WindowEvent::PointerPressed {
            position: hely,
            button: PointerEventButton::Right,
        });
        ablak.dispatch_event(WindowEvent::PointerReleased {
            position: hely,
            button: PointerEventButton::Right,
        });
        // a jobb kattintás kijelölése a következő ütemben érvényesül
        self.proba.kezelo.utem(&self.proba.app);
        self.proba.menut_rajzol();
    }

    /// A nyitott helyi menü tételére kattint.
    fn helyi_tetel(&mut self, azonosito: &str) -> Result<(), String> {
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
            .ok_or_else(|| format!("nincs {azonosito} a megnyitott helyi menüben"))?;
        if tiltott {
            return Err(format!("a helyi menü {azonosito} tétele szürke"));
        }
        let (x, y, szelesseg, magassag) = self
            .proba
            .menupontok
            .borrow()
            .iter()
            .find(|(p, s, ..)| *p == panel as i32 && *s == sor as i32)
            .map(|(_, _, x, y, sz, m)| (*x, *y, *sz, *m))
            .ok_or_else(|| format!("nem rajzolódott ki a(z) {azonosito} menüpont"))?;
        self.proba
            .kattint(x + szelesseg / 2.0, y + magassag / 2.0, &[]);
        Ok(())
    }

    /// Az oldalsáv adott útvonalú sorának közepe.
    fn mappasor(&self, ut: &str) -> Result<(f32, f32), String> {
        let sorok: Vec<MappaElem> = self.proba.app.get_mappak().iter().collect();
        let index = sorok.iter().position(|sor| sor.ut == ut).ok_or_else(|| {
            let utak: Vec<_> = sorok.iter().map(|s| (&s.fajta, &s.ut, s.db)).collect();
            format!("nincs {ut} sor az oldalsávon: {utak:?}")
        })?;
        let y = self.proba.app.get_mappafejlec_y() + 33.0 + 22.0 * index as f32;
        Ok((80.0, y))
    }
}

#[test]
fn a_fajl_menu_mappankent_az_elso_kijelolt_kepet_mutatja_racssorrendben() -> Result<(), String> {
    let mut proba = Proba::ket_mappas()?;
    proba.kezelo.kijeloles.kijelol_listat(vec![7, 2, 4]);
    proba.kezelo.kijeloles_frissites(&proba.app);
    proba.kezelo.utem(&proba.app);
    assert!(
        proba.app.get_van_kijeloles(),
        "a mappákon átívelő kijelölés nincs meg"
    );
    let mut lemez = Lemez::uj(proba, 0);

    lemez
        .proba
        .menupont_kattintas("menuFile", "menuFileLocate")?;

    assert_eq!(
        lemez.inditasok(2),
        vec![
            parancs(&["open", "-R", "album/2.jpg"]),
            parancs(&["open", "-R", "masodik/1.jpg"]),
        ]
    );
    let felulet = std::thread::current().id();
    assert!(
        lemez.hivasok().iter().all(|(_, szal)| *szal != felulet),
        "az indítás nem futhat a felület szálán"
    );
    Ok(())
}

#[test]
fn a_mappa_menu_kijelolt_kepnel_is_az_aktiv_mappat_nyitja() -> Result<(), String> {
    let mut proba = Proba::ket_mappas()?;
    proba.mappat_valaszt(1)?;
    proba.kep_kattintas(1, &[])?;
    proba.mappat_valaszt(1)?;
    assert_eq!(proba.aktiv_mappa_ut().as_deref(), Some("masodik"));
    let mut lemez = Lemez::uj(proba, 0);

    lemez
        .proba
        .menupont_kattintas("menuFolder", "menuFolderLocate")?;

    assert_eq!(lemez.inditasok(1), vec![parancs(&["open", "masodik"])]);
    Ok(())
}

#[test]
fn a_kep_helyi_menuje_a_jobb_kattintott_kepet_mutatja() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    proba.kep_kattintas(1, &[])?;
    let (x, y) = proba.cella_kozepe(3)?;
    let mut lemez = Lemez::uj(proba, 0);

    lemez.jobb_kattintas(x, y);
    lemez.helyi_tetel("contextMenuLocate")?;

    assert_eq!(
        lemez.inditasok(1),
        vec![parancs(&["open", "-R", "album/3.jpg"])]
    );
    Ok(())
}

#[test]
fn a_kep_helyi_menuje_a_kijelolesre_jobb_kattintva_a_kijeloles_elso_kepet_mutatja(
) -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    proba.kep_kattintas(1, &[])?;
    proba.kep_kattintas(2, &[Key::Control])?;
    let (x, y) = proba.cella_kozepe(2)?;
    let mut lemez = Lemez::uj(proba, 0);

    lemez.jobb_kattintas(x, y);
    lemez.helyi_tetel("contextMenuLocate")?;

    assert_eq!(
        lemez.inditasok(1),
        vec![parancs(&["open", "-R", "album/1.jpg"])]
    );
    Ok(())
}

#[test]
fn a_mappa_helyi_menuje_a_jobb_kattintott_mappat_nyitja() -> Result<(), String> {
    let proba = Proba::ket_mappas()?;
    let mut lemez = Lemez::uj(proba, 0);
    let (x, y) = lemez.mappasor("masodik")?;

    lemez.jobb_kattintas(x, y);
    lemez.helyi_tetel("folderMenuLocate")?;

    assert_eq!(lemez.inditasok(1), vec![parancs(&["open", "masodik"])]);
    Ok(())
}

#[test]
fn a_fanezet_koztes_mappajan_a_fa_helyi_menuje_mukodik() -> Result<(), String> {
    let proba = Proba::uj(680)?;
    let mappak: Vec<Mappa> = ["/k/nyar", "/k/tel"]
        .iter()
        .map(|ut| Mappa {
            ut: PathBuf::from(ut),
            nev: ut.rsplit('/').next().unwrap_or(ut).to_string(),
            fotok: vec![Foto {
                ut: PathBuf::from(format!("{ut}/a.jpg")),
                meret: 1,
                mtime_ns: 0,
            }],
        })
        .collect();
    proba
        .kezelo
        .oldalsav_kezelo
        .borrow_mut()
        .alkalmaz_mappak(&proba.app, &mappak);
    let mut lemez = Lemez::uj(proba, 0);
    lemez
        .proba
        .app
        .invoke_nezet_menu_valasztva("menuViewTreeView".into());
    lemez.proba.kezelo.utem(&lemez.proba.app);
    lemez.proba.menut_rajzol();
    let (x, y) = lemez.mappasor("/k")?;

    lemez.jobb_kattintas(x, y);
    assert!(
        lemez.helyi_tetel("folderMenuSelectAll").is_err(),
        "a köztes mappán nem a teljes mappamenü nyílik"
    );
    lemez.helyi_tetel("hierMenuLocateOnDisk")?;

    assert_eq!(lemez.inditasok(1), vec![parancs(&["open", "/k"])]);
    Ok(())
}

#[test]
fn a_ctrl_enter_kijelolt_kepnel_a_kepet_mutatja() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    proba.kep_kattintas(2, &[])?;
    let mut lemez = Lemez::uj(proba, 0);

    lemez.ctrl_enter();

    assert_eq!(
        lemez.inditasok(1),
        vec![parancs(&["open", "-R", "album/2.jpg"])]
    );
    Ok(())
}

#[test]
fn a_ctrl_enter_kijeloles_nelkul_a_megnyitott_mappat_mutatja() -> Result<(), String> {
    let mut proba = Proba::ket_mappas()?;
    proba.mappat_valaszt(1)?;
    assert!(proba.kijelolt().is_empty());
    let mut lemez = Lemez::uj(proba, 0);

    lemez.ctrl_enter();

    assert_eq!(lemez.inditasok(1), vec![parancs(&["open", "masodik"])]);
    Ok(())
}

#[test]
fn a_nezoben_a_ctrl_enter_a_mutatott_kepet_keresi() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    let (x, y) = proba.cella_kozepe(4)?;
    proba.dupla_kattintas(x, y);
    assert!(proba.app.get_nezo_nyitva(), "a néző nem nyílt meg");
    let mut lemez = Lemez::uj(proba, 0);

    lemez.ctrl_enter();

    assert_eq!(
        lemez.inditasok(1),
        vec![parancs(&["open", "-R", "album/4.jpg"])]
    );
    Ok(())
}

#[test]
fn albumban_a_mappa_menu_tetele_szurke_es_a_ctrl_enter_nem_indit() -> Result<(), String> {
    let proba = Proba::uj(680)?;
    proba.app.set_aktiv_album("alb".into());
    let mut lemez = Lemez::uj(proba, 0);

    lemez
        .proba
        .menupont_kattintas("menuFolder", "menuFolderLocate")?;
    let szurke = lemez
        .proba
        .app
        .global::<MenuAllapot>()
        .get_panelek()
        .iter()
        .flat_map(|panel| panel.tetelek.iter().collect::<Vec<_>>())
        .find(|tetel| tetel.azonosito == "menuFolderLocate")
        .map(|tetel| tetel.tiltott);
    assert_eq!(szurke, Some(true), "albumban a tétel szürke");
    lemez.lenyom(&[Key::Escape]);
    lemez.ctrl_enter();

    assert!(lemez.inditasok(0).is_empty(), "{:?}", lemez.hivasok());
    Ok(())
}

#[test]
fn a_keresomezoben_a_ctrl_enter_nem_indit_semmit() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    proba.kep_kattintas(2, &[])?;
    let mut lemez = Lemez::uj(proba, 0);
    lemez.proba.kattint(800.0, 48.0, &[]);

    lemez.ctrl_enter();

    assert!(lemez.inditasok(0).is_empty(), "{:?}", lemez.hivasok());
    let ablak = lemez.proba.app.window();
    ablak.dispatch_event(WindowEvent::KeyPressed {
        text: SharedString::from("z"),
    });
    assert!(
        lemez
            .proba
            .app
            .global::<KeresoAllapot>()
            .get_szoveg()
            .contains('z'),
        "a próba nem a keresőmezőben volt"
    );
    Ok(())
}

#[test]
fn a_sikertelen_inditas_a_hibaablakot_mutatja_es_az_bezarhato() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    proba.kep_kattintas(2, &[])?;
    let elemek = Rc::new(RefCell::new(Vec::new()));
    let jegyzet = Rc::clone(&elemek);
    proba.app.global::<TarsitasAllapot>().on_megjelent(
        move |nev: SharedString, felirat: SharedString, _, _, _, _| {
            jegyzet
                .borrow_mut()
                .push((nev.to_string(), felirat.to_string()));
        },
    );
    let mut lemez = Lemez::uj(proba, 2);
    // az éles sorrend: a Társítás bekötése a sajátunk után jön
    let _tarsitas = crate::megnyitas_ezzel_felulet::bekot(
        &lemez.proba.app,
        &lemez.proba.kezelo.allapot,
        std::path::Path::new("nincs-ilyen-adatmappa"),
    );
    let uzenet = "A fájlkezelő megnyitása sikertelen (kilépési kód: 2): album/2.jpg";

    lemez.ctrl_enter();
    let kezdet = Instant::now();
    while lemez
        .proba
        .app
        .global::<TarsitasAllapot>()
        .get_hiba()
        .is_empty()
        && kezdet.elapsed() < Duration::from_secs(2)
    {
        var_egy_kicsit();
    }

    let tarsitas = lemez.proba.app.global::<TarsitasAllapot>();
    assert_eq!(tarsitas.get_hiba().as_str(), uzenet);
    assert_eq!(
        tarsitas.get_hiba_cim().as_str(),
        "A fájlművelet nem sikerült"
    );
    lemez.proba.menut_rajzol();
    lemez.proba.menut_rajzol();
    assert!(
        elemek
            .borrow()
            .contains(&("hiba-szoveg".to_string(), uzenet.to_string())),
        "a hibaablak nem rajzolódott ki: {:?}",
        elemek.borrow()
    );

    lemez.lenyom(&[Key::Escape]);
    assert!(lemez
        .proba
        .app
        .global::<TarsitasAllapot>()
        .get_hiba()
        .is_empty());
    Ok(())
}

/// Egyszínű bélyegképek a próba hat képéhez, a PicasaPy-referencia mintaképeinek színeivel.
fn belyegkepekkel(proba: &Proba) {
    const SZINEK: [[u8; 3]; 6] = [
        [0x47, 0x6d, 0xa2],
        [0xab, 0x3c, 0x32],
        [0x3e, 0x8b, 0x5a],
        [0xbf, 0x97, 0x28],
        [0x77, 0x5a, 0x96],
        [0x2f, 0x86, 0x8c],
    ];
    let mut allapot = proba.kezelo.allapot.borrow_mut();
    for (id, szin) in SZINEK.iter().enumerate() {
        let Some(foto) = allapot.fotok.get(id).cloned() else {
            continue;
        };
        let rgb = szin.iter().copied().cycle().take(320 * 240 * 3).collect();
        let pixelek = Pixelek {
            szel: 320,
            mag: 240,
            rgb,
        };
        allapot.kep_erkezett(id, &foto, Some(pixelek));
    }
}

/// Az ablak képpontjai.
fn ablakkep(proba: &Proba) -> Result<image::RgbImage, String> {
    slint::platform::update_timers_and_animations();
    proba.ablak.request_redraw();
    let mut puffer = vec![slint::Rgb8Pixel::default(); 1000 * 680];
    proba.ablak.draw_if_needed(|rajzolo| {
        rajzolo.render(&mut puffer, 1000);
    });
    let nyers = puffer.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
    image::RgbImage::from_raw(1000, 680, nyers).ok_or_else(|| "rossz képméret".to_string())
}

/// A PicaRustban még bekötetlen, a PicasaPy-ban kijelölt képnél aktív Fájl menü-sorok. Csak ezek
/// maszkolhatók; a lista a funkciójegyekkel szűkül (a `megnyitas_ezzel_kep_meres_tesztek.rs`
/// mintája).
const MASZKOLHATO: [&str; 4] = [
    "menuFileAddFile",
    "menuFileOpenInEditor",
    "menuFilePrint",
    "menuFileEmail",
];
/// A vizsgált terület: a lenyíló Fájl menü.
const MENU: (u32, u32, u32, u32) = (0, 29, 296, 577);

/// Egy kirajzolt menüsor.
struct Menusor {
    azonosito: String,
    tiltott: bool,
    terulet: (u32, u32, u32, u32),
}

/// Kinyitja a Fájl menüt, és visszaadja a kirajzolt sorait.
fn fajl_menu_sorai(proba: &mut Proba) -> Result<Vec<Menusor>, String> {
    proba.menupontok.borrow_mut().clear();
    proba.menut_rajzol();
    proba.kattint(14.0, 14.0, &[]);
    proba.menupontok.borrow_mut().clear();
    proba.menut_rajzol();
    let panelek = proba.app.global::<MenuAllapot>().get_panelek();
    let pontok = proba.menupontok.borrow();
    let mut sorok = Vec::new();
    for &(panel, sor, x, y, szel, mag) in pontok.iter() {
        let (Ok(panel), Ok(sor)) = (usize::try_from(panel), usize::try_from(sor)) else {
            continue;
        };
        let Some(tetel) = panelek
            .row_data(panel)
            .and_then(|adat| adat.tetelek.row_data(sor))
        else {
            continue;
        };
        sorok.push(Menusor {
            azonosito: tetel.azonosito.to_string(),
            tiltott: tetel.tiltott,
            terulet: (
                x.round() as u32,
                y.round() as u32,
                szel.round() as u32,
                mag.round() as u32,
            ),
        });
    }
    Ok(sorok)
}

/// Van-e a területen sötét, vagyis engedélyezett betű.
fn sotet_betu(kep: &image::RgbImage, (x, y, szel, mag): (u32, u32, u32, u32)) -> bool {
    image::imageops::crop_imm(kep, x + 5, y, szel - 10, mag)
        .to_image()
        .pixels()
        .any(|p| p.0.iter().all(|c| *c < 90))
}

/// A terület eltérő képpontjai; a `maszk` sorait mindkét képen kihagyja.
fn elteres(
    kepek: [&image::RgbImage; 2],
    (x, y, szel, mag): (u32, u32, u32, u32),
    maszk: &[(u32, u32)],
    nev: &str,
) -> Result<usize, String> {
    let munka =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.tmp/lemezen-megkeres");
    std::fs::create_dir_all(&munka).map_err(|hiba| hiba.to_string())?;
    let utak = ["picarust", "picasapy"].map(|ki| munka.join(format!("{nev}-{ki}.png")));
    for (kep, ut) in kepek.iter().zip(&utak) {
        let mut resz = image::imageops::crop_imm(*kep, x, y, szel, mag).to_image();
        for (_, sor, pont) in resz.enumerate_pixels_mut() {
            if maszk.iter().any(|&(f, a)| (f..a).contains(&(sor + y))) {
                *pont = image::Rgb([255, 0, 255]);
            }
        }
        resz.save(ut).map_err(|hiba| hiba.to_string())?;
    }
    Ok(crate::kepernyokep::png_osszevetese(&utak[0], &utak[1], 64)?.eltero_pixel)
}

fn kiir(sor: &str) -> Result<(), String> {
    std::io::Write::write_all(&mut std::io::stdout(), sor.as_bytes())
        .map_err(|hiba| hiba.to_string())
}

#[test]
fn a_fajl_menu_kijelolt_keppel_ot_szazalek_alatt_egyezik_a_picasapyval() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    belyegkepekkel(&proba);
    proba.kezelo.modell.ujraepit();
    proba.kep_kattintas(0, &[])?;
    let sorok = fajl_menu_sorai(&mut proba)?;
    let keresett = sorok
        .iter()
        .find(|sor| sor.azonosito == "menuFileLocate")
        .ok_or("a Fájl menü nem nyílt meg")?;
    assert!(!keresett.tiltott, "kijelölt képnél a Keresés a lemezen él");

    let kep = ablakkep(&proba)?;
    let minta = image::open(crate::kepernyokep::picasapy_referencia_fajl(
        "picasapy-lemezen-megkeres/picasapy-fajl-fomenu-kijelolt.png",
    )?)
    .map_err(|hiba| hiba.to_string())?
    .into_rgb8();

    let mut maszk = Vec::new();
    for sor in sorok
        .iter()
        .filter(|sor| sor.tiltott && sotet_betu(&minta, sor.terulet))
    {
        assert!(
            MASZKOLHATO.contains(&sor.azonosito.as_str()),
            "a PicasaPy-ban aktív, itt szürke, nem maszkolható sor: {}",
            sor.azonosito
        );
        let (_, y, _, mag) = sor.terulet;
        maszk.push((y, y + mag));
    }

    let (x, y, szel, mag) = MENU;
    let maszkolt_pixel: u32 = maszk.iter().map(|&(f, a)| (a - f) * szel).sum();
    let osszes = (szel * mag - maszkolt_pixel) as usize;
    let nyers = elteres([&kep, &minta], MENU, &[], "menu-nyers")?;
    let eltero = elteres([&kep, &minta], MENU, &maszk, "menu")?;
    let (sx, sy, sszel, smag) = keresett.terulet;
    let sor_eltero = elteres([&kep, &minta], keresett.terulet, &[], "sor")?;
    kiir(&format!(
        "FELULETHUSEG: fajl-fomenu-kijelolt terulet={x},{y},{szel}x{mag} kuszob=64 \
         eltero={eltero}/{osszes} maszkolt_pixel={maszkolt_pixel}\n"
    ))?;
    kiir(&format!(
        "FELULETHUSEG-NYERS: fajl-fomenu-kijelolt kuszob=64 eltero={nyers}/{}\n",
        szel * mag
    ))?;
    // a sor önmagában a betűrajzoló 1 képpontos függőleges eltérése miatt (#419) 5% fölött van
    kiir(&format!(
        "FELULETHUSEG-RESZ: lemezen-megkeres-sor terulet={sx},{sy},{sszel}x{smag} kuszob=64 \
         eltero={sor_eltero}/{}\n",
        sszel * smag
    ))?;
    assert!(
        eltero * 100 <= osszes * 5,
        "a Fájl menü eltérése 5% fölött: {eltero}/{osszes}"
    );
    Ok(())
}

/// A képtálca „Keresés a lemezen” tétele (#967) a tálcán kijelölt képet mutatja, nem a rács
/// kijelölésének első képét.
#[test]
fn a_talca_menuje_a_talcan_kijelolt_kepet_keresi() -> Result<(), String> {
    let mut proba = Proba::ket_mappas()?;
    proba.kezelo.kijeloles.kijelol_listat(vec![2, 7]);
    proba.kezelo.kijeloles_frissites(&proba.app);
    let lemez = Lemez::uj(proba, 0);
    let app = &lemez.proba.app;
    app.global::<crate::felulet_generalt::KeptalcaAllapot>()
        .invoke_kattintas(1, false, false);
    crate::keptalca::felulet::menu_parancs(app, "trayMenuLocate");
    let inditasok = lemez.inditasok(1);
    assert_eq!(inditasok.len(), 1, "{inditasok:?}");
    assert!(
        inditasok[0]
            .iter()
            .any(|resz| resz.ends_with("masodik/1.jpg")),
        "{inditasok:?}"
    );
    Ok(())
}
