//! A helyi menük a valódi `Kezelo`-n (#357): a háttérből betöltött rácson és oldalsávon a jobb
//! kattintás menüt nyit, a Megjelenítés és szerkesztés a nézőt a kattintott képpel nyitja, és
//! a képtár változásakor a helyi menü bezárul (a megjelölt sorszám elavulhat).

use std::cell::RefCell;
use std::rc::Rc;

use slint::platform::software_renderer::MinimalSoftwareWindow;
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Model, PhysicalSize, SharedString};

use super::super::mappalista_felulet_tesztek::{rajz, teszt_mappa, TesztGyorstar};
use super::super::*;
use crate::albumlista::{self, AlbumDefinicio, AlbumFotoAdat, AlbumLista, AlbumMappaAdat};
use crate::mappalista_nezet::RendszerMappak;
use crate::ures_allapot::tesztek::probaablak;
use crate::{HelyiMenuAllapot, MenuAllapot};

/// A rács második bélyegképének közepe (fejlécsor alatt).
const MASODIK_KEP: (f32, f32) = (542.0, 306.0);

/// Az oldalsáv első albumsorának teteje: menüsor (29), eszköztár (35), szakaszfejléc (22).
const ELSO_ALBUMSOR: f32 = 29.0 + 35.0 + 22.0;

/// A kirajzolt menüsorok: felirat és a sor közepe.
type Sorok = Rc<RefCell<Vec<(String, f32, f32)>>>;

struct Proba {
    ablak: Rc<MinimalSoftwareWindow>,
    app: AppWindow,
    kezelo: Kezelo,
    sorok: Sorok,
    _gyorstar: TesztGyorstar,
}

impl Proba {
    fn uj(nev: &str) -> Result<Self, String> {
        Self::kepekkel(nev, 2)
    }

    /// A valódi `Kezelo` egy mappával, benne ennyi képpel.
    fn kepekkel(nev: &str, kepek: u64) -> Result<Self, String> {
        Self::mappakkal(TesztGyorstar::uj(nev)?, vec![mappa(kepek)])
    }

    /// A valódi `Kezelo` a megadott mappákkal és gyorstárral.
    fn mappakkal(gyorstar: TesztGyorstar, mappak: Vec<Mappa>) -> Result<Self, String> {
        Self::felallit(gyorstar, mappak, true)
    }

    /// Mint a `mappakkal`, de mappafigyelő szál nélkül: a figyelő a kért újraolvasásokat
    /// időközben elvenné, és a próba nem látná őket.
    fn mappakkal_figyelo_nelkul(
        gyorstar: TesztGyorstar,
        mappak: Vec<Mappa>,
    ) -> Result<Self, String> {
        Self::felallit(gyorstar, mappak, false)
    }

    fn felallit(
        gyorstar: TesztGyorstar,
        mappak: Vec<Mappa>,
        figyelo: bool,
    ) -> Result<Self, String> {
        Self::felallit_elokeszitve(gyorstar, mappak, figyelo, |_| {})
    }

    /// Mint a `felallit`; az `elokeszit` még a képtár betöltése előtt fut.
    fn felallit_elokeszitve(
        gyorstar: TesztGyorstar,
        mappak: Vec<Mappa>,
        figyelo: bool,
        elokeszit: impl FnOnce(&mut Kezelo),
    ) -> Result<Self, String> {
        let (ablak, app) = probaablak()?;
        let mut kezelo = Kezelo::teszt_uj(
            &app,
            PathBuf::from("/teszt"),
            gyorstar.0.clone(),
            RendszerMappak::default(),
            Vec::new(),
        );
        crate::menusor_felulet::bekot_kilepessel(&app, || {});
        let sorok = Sorok::default();
        let jegyzet = Rc::clone(&sorok);
        app.global::<MenuAllapot>().on_megjelent(
            move |_, _, felirat: SharedString, _, x, y, _, magassag| {
                jegyzet
                    .borrow_mut()
                    .push((felirat.into(), x + 12.0, y + magassag / 2.0));
            },
        );
        app.global::<MenuAllapot>().set_jelentsen(true);
        elokeszit(&mut kezelo);
        if figyelo {
            kezelo.teszt_betolt(&app, mappak)?;
        } else {
            kezelo.teszt_betolt_figyelo_nelkul(&app, mappak)?;
        }
        let proba = Self {
            ablak,
            app,
            kezelo,
            sorok,
            _gyorstar: gyorstar,
        };
        proba.rajzol();
        Ok(proba)
    }

    fn rajzol(&self) {
        slint::platform::update_timers_and_animations();
        rajz(&self.ablak);
        std::thread::sleep(Duration::from_millis(3));
        slint::platform::update_timers_and_animations();
    }

    fn kattint(&self, (x, y): (f32, f32), button: PointerEventButton) {
        let position = LogicalPosition::new(x, y);
        let ablak = self.app.window();
        ablak.dispatch_event(WindowEvent::PointerMoved { position });
        ablak.dispatch_event(WindowEvent::PointerPressed { position, button });
        ablak.dispatch_event(WindowEvent::PointerReleased { position, button });
        self.rajzol();
    }

    fn jobb_kattint(&self, pont: (f32, f32)) {
        self.sorok.borrow_mut().clear();
        self.kattint(pont, PointerEventButton::Right);
    }

    fn sor(&self, felirat: &str) -> Result<(f32, f32), String> {
        self.sorok
            .borrow()
            .iter()
            .find(|(f, ..)| f == felirat)
            .map(|(_, x, y)| (*x, *y))
            .ok_or_else(|| format!("nincs kirajzolt sor: {felirat}"))
    }

    fn helyi_nyitva(&self) -> bool {
        self.app.global::<MenuAllapot>().get_nyitott()
            == self.app.global::<HelyiMenuAllapot>().get_jel()
    }

    /// A rács sorban álló eseményeinek feldolgozása (az ablakban ezt az ütemező végzi).
    fn feldolgoz(&mut self) {
        self.kezelo.feluleti_esemenyek(&self.app);
        self.rajzol();
    }

    fn billentyu(&self, text: SharedString) {
        let ablak = self.app.window();
        ablak.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        ablak.dispatch_event(WindowEvent::KeyReleased { text });
    }

    fn ctrl_lenyomva(&mut self, muvelet: impl FnOnce(&Self)) {
        let text: SharedString = Key::Control.into();
        self.app
            .window()
            .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        muvelet(self);
        self.app
            .window()
            .dispatch_event(WindowEvent::KeyReleased { text });
        self.feldolgoz();
    }

    /// Bal kattintás a bélyegképen, Ctrl-lal hozzáadva a kijelöléshez.
    fn kijelol(&mut self, pont: (f32, f32), ctrl: bool) {
        if ctrl {
            self.ctrl_lenyomva(|proba| proba.kattint(pont, PointerEventButton::Left));
        } else {
            self.kattint(pont, PointerEventButton::Left);
            self.feldolgoz();
        }
    }

    fn jobb_kattint_es_feldolgoz(&mut self, pont: (f32, f32)) {
        self.jobb_kattint(pont);
        self.feldolgoz();
    }

    fn kijeloltek(&self) -> Vec<usize> {
        let mut sorok = self.kezelo.kijeloles.kijelolt().to_vec();
        sorok.sort_unstable();
        sorok
    }

    /// A kirajzolt rács kijelölt cellái, a bélyegkép sorszáma szerint.
    fn kiemelt_cellak(&self) -> Vec<i32> {
        let sorok = self.app.get_sorok();
        (0..sorok.row_count())
            .filter_map(|i| sorok.row_data(i))
            .flat_map(|sor| {
                (0..sor.cellak.row_count())
                    .filter_map(|i| sor.cellak.row_data(i))
                    .collect::<Vec<_>>()
            })
            .filter(|cella| cella.kijelolt)
            .map(|cella| cella.id)
            .collect()
    }

    /// A nyitott menü Megjelenítés és szerkesztés tétele a nézőt ezzel a képpel nyitja.
    fn megnyitva(&self, fajl: &str) -> Result<(), String> {
        self.kattint(
            self.sor("Megjelenítés és szerkesztés")?,
            PointerEventButton::Left,
        );
        assert!(self.app.get_nezo_nyitva(), "a néző nem nyílt meg");
        assert!(
            self.app.get_nezo_cim().ends_with(fajl),
            "nem a várt kép: {}",
            self.app.get_nezo_cim()
        );
        Ok(())
    }
}

/// A rács első és harmadik bélyegképének közepe.
const ELSO_KEP: (f32, f32) = (362.0, 306.0);
const HARMADIK_KEP: (f32, f32) = (722.0, 306.0);
/// Csak egyetlen kijelölt képnél látszó tétel (PicasaPy `kijeloltKepekSzama === 1`).
const EGY_KEPES_TETEL: &str = "Teljes elérési út másolása";

#[test]
fn jobb_kattintas_a_nem_kijelolt_kepre_csak_azt_jeloli_ki() -> Result<(), String> {
    let mut proba = Proba::kepekkel("helyimenu-nem-kijelolt", 3)?;
    proba.kijelol(ELSO_KEP, false);
    proba.kijelol(MASODIK_KEP, true);
    assert_eq!(proba.kijeloltek(), [0, 1]);

    proba.jobb_kattint_es_feldolgoz(HARMADIK_KEP);
    assert!(proba.helyi_nyitva());
    assert_eq!(proba.kijeloltek(), [2]);
    assert_eq!(proba.kiemelt_cellak(), [2]);
    proba.sor(EGY_KEPES_TETEL)?;
    proba.megnyitva("kep-2.jpg")
}

#[test]
fn jobb_kattintas_a_kijelolt_kepre_megtartja_a_kijelolest() -> Result<(), String> {
    let mut proba = Proba::kepekkel("helyimenu-kijelolt", 3)?;
    proba.kijelol(MASODIK_KEP, false);
    proba.kijelol(HARMADIK_KEP, true);

    proba.jobb_kattint_es_feldolgoz(HARMADIK_KEP);
    assert!(proba.helyi_nyitva());
    assert_eq!(proba.kijeloltek(), [1, 2]);
    assert_eq!(proba.kiemelt_cellak(), [1, 2]);
    assert!(
        proba.sor(EGY_KEPES_TETEL).is_err(),
        "két kijelölt képnél az egyképes tétel nem látszhat"
    );
    // PicasaPy `onOpenRequested`: a kijelöltek közül a rács szerinti első nyílik
    proba.megnyitva("kep-1.jpg")
}

#[test]
fn a_helyi_menu_a_keptar_valtozasa_utan_a_megmaradt_kijelolest_latja() -> Result<(), String> {
    let mut proba = Proba::kepekkel("helyimenu-torles-utan", 3)?;
    proba.kijelol(MASODIK_KEP, false);
    proba.kijelol(HARMADIK_KEP, true);

    let valtozasok = pr_scan::Valtozasok {
        megszunt_kepek: vec![PathBuf::from("/teszt/keptar/egy/kep-2.jpg")],
        ..pr_scan::Valtozasok::default()
    };
    proba.kezelo.egy_eredmeny(
        &proba.app,
        Eredmeny::Valtozasok {
            valtozasok,
            mappak: vec![mappa(2)],
        },
    );
    proba.rajzol();
    assert_eq!(proba.kijeloltek(), [1]);

    proba.jobb_kattint_es_feldolgoz(MASODIK_KEP);
    assert_eq!(proba.kijeloltek(), [1]);
    proba.sor(EGY_KEPES_TETEL)?;
    proba.megnyitva("kep-1.jpg")
}

#[test]
fn nyitott_helyi_menunel_a_ctrl_a_nem_jelol_es_az_esc_csak_zar() -> Result<(), String> {
    let mut proba = Proba::kepekkel("helyimenu-billentyuk", 3)?;
    proba.jobb_kattint_es_feldolgoz(ELSO_KEP);
    assert_eq!(proba.kijeloltek(), [0]);

    proba.ctrl_lenyomva(|p| p.billentyu("a".into()));
    assert!(proba.helyi_nyitva());
    assert_eq!(proba.kijeloltek(), [0]);

    proba.billentyu(Key::Escape.into());
    proba.feldolgoz();
    assert!(!proba.helyi_nyitva());
    assert_eq!(proba.kijeloltek(), [0]);

    proba.ctrl_lenyomva(|p| p.billentyu("a".into()));
    assert_eq!(proba.kijeloltek(), [0, 1, 2]);
    Ok(())
}

fn mappa(kepek: u64) -> Mappa {
    teszt_mappa(
        "/teszt/keptar/egy",
        (1..=kepek)
            .map(|meret| (meret, 1_646_092_800_000_000_000))
            .collect(),
    )
}

#[test]
fn a_belyegkep_menujebol_a_nezo_a_kattintott_keppel_nyilik() -> Result<(), String> {
    let proba = Proba::uj("helyimenu-nezo")?;
    proba.jobb_kattint(MASODIK_KEP);
    assert!(proba.helyi_nyitva(), "a bélyegképen nem nyílt menü");
    assert!(!proba.app.get_nezo_nyitva());

    proba.kattint(
        proba.sor("Megjelenítés és szerkesztés")?,
        PointerEventButton::Left,
    );
    assert!(proba.app.get_nezo_nyitva(), "a néző nem nyílt meg");
    assert!(
        proba.app.get_nezo_cim().ends_with("kep-1.jpg"),
        "nem a kattintott kép: {}",
        proba.app.get_nezo_cim()
    );
    assert!(!proba.helyi_nyitva());
    Ok(())
}

#[test]
fn a_valodi_mappasoron_a_mappa_menuje_nyilik() -> Result<(), String> {
    let proba = Proba::uj("helyimenu-mappa")?;
    let lista = proba.kezelo.oldalsav_lista();
    let sor = (0..lista.row_count())
        .find(|&i| lista.row_data(i).is_some_and(|e| e.fajta == "folder"))
        .and_then(|i| u16::try_from(i).ok())
        .ok_or("nincs mappasor az oldalsávban")?;
    let aktiv = proba.app.get_aktiv_mappa();
    // a mappasorok 22 képpontonként állnak a Mappák fejléce alatt
    let elso = proba.app.get_mappafejlec_y() + 33.0;
    proba.jobb_kattint((60.0, elso + 22.0 * f32::from(sor)));
    assert!(proba.helyi_nyitva(), "a mappasoron nem nyílt menü");
    proba.sor("Mappaleírás szerkesztése...")?;
    assert_eq!(proba.app.get_aktiv_mappa(), aktiv);
    Ok(())
}

/// A próbamappa adott sorszámú képei egy `tok` jelű albumban.
fn album(sorszamok: &[usize]) -> AlbumLista {
    album_idovel(sorszamok, 0)
}

/// Ugyanez adott módosítási idővel, a Legutóbb frissítve sorhoz.
fn album_idovel(sorszamok: &[usize], modositva_ns: u128) -> AlbumLista {
    let fotok = sorszamok
        .iter()
        .map(|i| AlbumFotoAdat {
            ut: PathBuf::from(format!("/teszt/keptar/egy/kep-{i}.jpg")),
            modositva_ns,
            felvetel_mp: None,
            kezi_datum_mp: None,
            csillagos: false,
            album_tokenek: vec!["tok".to_owned()],
            albumorder: None,
        })
        .collect();
    let mappa = AlbumMappaAdat {
        albumok: vec![AlbumDefinicio::uj("tok", Some("Próba"))],
        fotok,
    };
    albumlista::osszeallit(&[mappa], u128::MAX)
}

#[test]
fn album_nezetben_a_kep_menuje_az_album_kijeloleset_latja_es_a_valtozas_bezarja(
) -> Result<(), String> {
    let mut proba = Proba::kepekkel("helyimenu-album", 3)?;
    proba.kijelol(ELSO_KEP, false);
    proba.kijelol(MASODIK_KEP, true);
    proba
        .kezelo
        .egy_eredmeny(&proba.app, Eredmeny::AlbumAdat(album(&[0, 1, 2]), None));
    proba.app.invoke_album_valasztva("tok".into());
    proba.feldolgoz();
    assert_eq!(proba.app.get_aktiv_album().as_str(), "tok");
    // az album-váltás törölte a kijelölést, a menü állapota sem őrizheti a régit
    let helyi = proba.app.global::<HelyiMenuAllapot>();
    assert_eq!(helyi.get_kijelolt_db(), 0);

    proba.kijelol(MASODIK_KEP, false);
    proba.kijelol(HARMADIK_KEP, true);
    proba.jobb_kattint_es_feldolgoz(HARMADIK_KEP);
    assert!(proba.helyi_nyitva());
    // a harmadik kép kikerül az albumból: a menü sorszáma elavult
    proba
        .kezelo
        .egy_eredmeny(&proba.app, Eredmeny::AlbumAdat(album(&[0, 1]), None));
    proba.rajzol();
    assert!(!proba.helyi_nyitva(), "a menü elavult sorszámmal nyitva");
    assert_eq!(proba.kijeloltek(), [1]);

    proba.jobb_kattint_es_feldolgoz(MASODIK_KEP);
    proba.sor(EGY_KEPES_TETEL)?;
    proba.megnyitva("kep-1.jpg")
}

#[test]
fn album_nezetben_valodi_kattintassal_az_album_tetelei_jelennek_meg() -> Result<(), String> {
    let mut proba = Proba::kepekkel("helyimenu-album-tetelek", 3)?;
    proba
        .kezelo
        .egy_eredmeny(&proba.app, Eredmeny::AlbumAdat(album(&[0, 1, 2]), None));
    // valodi balkattintás a "Próba" album sorára a bal oldalsávban
    let albumok = proba.app.get_albumok();
    let idx = (0..albumok.row_count())
        .find(|&i| albumok.row_data(i).is_some_and(|e| e.token == "tok"))
        .ok_or("hiányzó Próba album az oldalsávban")?;
    let album_y = ELSO_ALBUMSOR + (idx as f32) * 22.0 + 11.0;
    proba.kijelol((60.0, album_y), false);
    assert_eq!(proba.app.get_aktiv_album().as_str(), "tok");

    proba.jobb_kattint_es_feldolgoz(MASODIK_KEP);
    assert!(proba.helyi_nyitva());
    proba.sor("Eltávolítás az albumból")?;
    proba.sor("Keresés a PicaRustban")?;
    assert!(
        proba.sor("Törlés a lemezről").is_err(),
        "album-nézetben a lemezes törlés nem látszhat"
    );
    assert!(
        proba.sor("Mappa felosztása itt...").is_err(),
        "album-nézetben a mappa felosztása nem látszhat"
    );
    Ok(())
}

#[test]
fn album_nezetben_ablakmagassag_eltolassal_a_kep_menuje_kattinthato() -> Result<(), String> {
    for magassag in [675u32, 680, 685] {
        std::thread::spawn(move || -> Result<(), String> {
            let mut proba = Proba::kepekkel(&format!("helyimenu-mag-{magassag}"), 3)?;
            proba.ablak.set_size(PhysicalSize::new(1000, magassag));
            proba.rajzol();
            proba
                .kezelo
                .egy_eredmeny(&proba.app, Eredmeny::AlbumAdat(album(&[0, 1, 2]), None));
            let albumok = proba.app.get_albumok();
            let idx = (0..albumok.row_count())
                .find(|&i| albumok.row_data(i).is_some_and(|e| e.token == "tok"))
                .ok_or("hiányzó Próba album az oldalsávban")?;
            let album_y = ELSO_ALBUMSOR + (idx as f32) * 22.0 + 11.0;
            proba.kijelol((60.0, album_y), false);
            assert_eq!(proba.app.get_aktiv_album().as_str(), "tok");

            proba.jobb_kattint_es_feldolgoz(MASODIK_KEP);
            assert!(proba.helyi_nyitva());
            proba.sor("Eltávolítás az albumból")?;
            proba.sor("Keresés a PicaRustban")?;
            proba.megnyitva("kep-1.jpg")
        })
        .join()
        .map_err(|_| format!("a {magassag} px-es tesztszál pánikolt"))??;
    }
    Ok(())
}

#[test]
fn a_keptar_valtozasa_bezarja_a_helyi_menut() -> Result<(), String> {
    let mut proba = Proba::uj("helyimenu-valtozas")?;
    proba.jobb_kattint(MASODIK_KEP);
    assert!(proba.helyi_nyitva());

    let valtozasok = pr_scan::Valtozasok {
        uj_kepek: vec![PathBuf::from("/teszt/keptar/egy/kep-2.jpg")],
        ..pr_scan::Valtozasok::default()
    };
    proba.kezelo.egy_eredmeny(
        &proba.app,
        Eredmeny::Valtozasok {
            valtozasok,
            mappak: vec![mappa(3)],
        },
    );
    assert!(!proba.helyi_nyitva(), "a menü elavult sorszámmal nyitva");

    // a menüsor nyitott menüjét a változás nem zárja be
    proba.app.global::<MenuAllapot>().invoke_nyisd(0);
    let valtozasok = pr_scan::Valtozasok {
        uj_kepek: vec![PathBuf::from("/teszt/keptar/egy/kep-3.jpg")],
        ..pr_scan::Valtozasok::default()
    };
    proba.kezelo.egy_eredmeny(
        &proba.app,
        Eredmeny::Valtozasok {
            valtozasok,
            mappak: vec![mappa(4)],
        },
    );
    assert_eq!(proba.app.global::<MenuAllapot>().get_nyitott(), 0);
    Ok(())
}

/// A megadott albumsor közepe a bal oldalsávban.
fn albumsor_kozepe(proba: &Proba, token: &str) -> Result<(f32, f32), String> {
    let albumok = proba.app.get_albumok();
    let idx = (0..albumok.row_count())
        .find(|&i| albumok.row_data(i).is_some_and(|e| e.token == token))
        .ok_or_else(|| format!("hiányzó albumsor: {token}"))?;
    let idx = u16::try_from(idx).map_err(|hiba| hiba.to_string())?;
    Ok((60.0, ELSO_ALBUMSOR + 22.0 * f32::from(idx) + 11.0))
}

#[path = "helyimenu_album_971_tesztek.rs"]
mod album_971;
#[path = "helyimenu_album_971_kep_tesztek.rs"]
mod album_971_kep;
#[path = "folder_nevcimke_986_tesztek.rs"]
mod folder_nevcimke_986;

#[test]
fn az_albumsor_es_a_friss_sor_jobb_gombra_a_sajat_menujet_nyitja() -> Result<(), String> {
    let mut proba = Proba::kepekkel("helyimenu-albumsor", 3)?;
    // friss módosítási idővel a Legutóbb frissítve sor is látszik
    proba.kezelo.egy_eredmeny(
        &proba.app,
        Eredmeny::AlbumAdat(album_idovel(&[0, 1, 2], u128::MAX), None),
    );
    proba.rajzol();

    // a rendes album sora az album menüjét nyitja, a nézet nem vált át rá
    proba.jobb_kattint(albumsor_kozepe(&proba, "tok")?);
    assert!(proba.helyi_nyitva(), "az albumsoron nem nyílt menü");
    proba.sor("Album törlése")?;
    proba.sor("Online műveletek")?;
    proba.sor("Album rendezésének alapja...")?;
    proba.feldolgoz();
    assert_eq!(proba.app.get_aktiv_album().as_str(), "");
    assert_eq!(
        proba
            .app
            .global::<HelyiMenuAllapot>()
            .get_album_token()
            .as_str(),
        "tok"
    );
    // az Exportálás HTML-oldalként él (#991), a parancs nélküli Feltöltés szürke és nem zár
    proba.sor("Exportálás HTML-oldalként...")?;
    let panelek = proba.app.global::<MenuAllapot>().get_panelek();
    let panel = usize::try_from(proba.app.global::<HelyiMenuAllapot>().get_panel())
        .map_err(|hiba| hiba.to_string())?;
    let tetelek = panelek.row_data(panel).ok_or("hiányzó menüpanel")?.tetelek;
    let export = (0..tetelek.row_count())
        .filter_map(|i| tetelek.row_data(i))
        .find(|tetel| tetel.azonosito == "albumMenuExportAsHtml")
        .ok_or("hiányzó HTML-export tétel")?;
    assert!(!export.tiltott, "az albumMenuExportAsHtml nem él");
    let feltoltes = (0..tetelek.row_count())
        .filter_map(|i| tetelek.row_data(i))
        .find(|tetel| tetel.azonosito == "albumMenuUploadToGooglePhotos")
        .ok_or("hiányzó Feltöltés tétel")?;
    assert!(feltoltes.tiltott, "a parancs nélküli tétel nem szürke");
    proba.kattint(
        proba.sor("Feltöltés a Google Fotókba...")?,
        PointerEventButton::Left,
    );
    assert!(proba.helyi_nyitva(), "a szürke tétel bezárta a menüt");

    // a könyvtár változása nem zárja be az album menüjét, mert tokennel dolgozik (#971)
    let valtozasok = pr_scan::Valtozasok {
        uj_kepek: vec![PathBuf::from("/teszt/keptar/egy/kep-3.jpg")],
        ..pr_scan::Valtozasok::default()
    };
    proba.kezelo.egy_eredmeny(
        &proba.app,
        Eredmeny::Valtozasok {
            valtozasok,
            mappak: vec![mappa(4)],
        },
    );
    assert!(proba.helyi_nyitva(), "a változás bezárta az album menüjét");
    proba.billentyu(Key::Escape.into());
    proba.feldolgoz();
    assert!(!proba.helyi_nyitva());

    // a Legutóbb frissítve sor a saját menüjét nyitja, Online műveletek nélkül
    proba.jobb_kattint(albumsor_kozepe(&proba, "]updated")?);
    assert!(proba.helyi_nyitva(), "a friss soron nem nyílt menü");
    proba.sor("Albumleírás szerkesztése...")?;
    proba.sor("Névcímkék hozzáadása")?;
    assert!(
        proba.sor("Online műveletek").is_err(),
        "a friss sor menüjében nincs Online műveletek"
    );
    // a könyvtár változása a friss sor menüjét sem zárja be
    let valtozasok = pr_scan::Valtozasok {
        uj_kepek: vec![PathBuf::from("/teszt/keptar/egy/kep-4.jpg")],
        ..pr_scan::Valtozasok::default()
    };
    proba.kezelo.egy_eredmeny(
        &proba.app,
        Eredmeny::Valtozasok {
            valtozasok,
            mappak: vec![mappa(5)],
        },
    );
    assert!(proba.helyi_nyitva(), "a változás bezárta a friss menüt");
    proba.billentyu(Key::Escape.into());
    proba.feldolgoz();
    assert!(!proba.helyi_nyitva());

    // a Csillagozott képek sornál a PicasaPy sem nyit menüt
    proba.jobb_kattint(albumsor_kozepe(&proba, "]star")?);
    assert!(!proba.helyi_nyitva(), "a csillagozott soron menü nyílt");
    Ok(())
}

#[path = "idorend_kilepes_tesztek.rs"]
mod idorend_kilepes;
