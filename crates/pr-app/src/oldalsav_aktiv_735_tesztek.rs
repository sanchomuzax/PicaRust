//! A #735 próbái: induláskor a legutóbb megnyitott mappa áll vissza a rács tetejére, a
//! kiürült, de meglevő mappa kijelölt marad (PicasaPy `restoreSession` és `currentFolder`).

use super::*;
use crate::beallitas_tar::{self, BeallitasIro, BEALLITAS_FAJL};
use crate::elrendezes::{self, SorTipus};
use crate::feladat::Sorban;
use crate::felulet::mappalista_felulet_tesztek::rajz;
use crate::felulet::{Kezelo, UtemezettMappa};
use crate::felulet_generalt::KeresoAllapot;
use crate::mappalista_nezet::{RendszerMappak, TaroltBeallitas};
use crate::munkasok::{Eredmeny, Foto, InduloAdat};
use crate::ures_allapot::tesztek::probaablak;
use crate::MappaElem;
use pr_index::mappa_rendezes::MappaRendezesiSor;
use slint::platform::software_renderer::MinimalSoftwareWindow;
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{LogicalPosition, ModelRc, PhysicalSize, VecModel};
use std::sync::{mpsc, Arc};
use std::time::Duration;

// a rács bal felső sarka az ablakban
const RACS_BAL: f32 = 272.0;
const RACS_TETEJE: f32 = 90.0;

type K = Rc<RefCell<OldalsavKezelo>>;

fn mappa(ut: &str, meret: u64) -> Mappa {
    Mappa {
        ut: PathBuf::from(ut),
        nev: ut.to_owned(),
        fotok: vec![Foto {
            ut: Path::new(ut).join("a.jpg"),
            meret,
            mtime_ns: 1,
        }],
    }
}

/// Mappa `db` képpel; a fájlnevek, méretek és idők a tartalom ujjlenyomatát is adják.
pub(super) fn kepes_mappa(ut: impl AsRef<Path>, db: usize) -> Mappa {
    let ut = ut.as_ref().to_path_buf();
    let fotok = (0..db)
        .map(|sorszam| Foto {
            ut: ut.join(format!("{sorszam:04}.jpg")),
            meret: 1,
            mtime_ns: 1,
        })
        .collect();
    Mappa {
        nev: ut.to_string_lossy().into_owned(),
        fotok,
        ut,
    }
}

pub(super) fn gyorstar(nev: &str) -> Result<PathBuf, String> {
    let ut = std::env::temp_dir().join(format!("picarust-735-{nev}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&ut);
    std::fs::create_dir_all(&ut).map_err(|h| h.to_string())?;
    // Windowson az ideiglenes mappa rövid nevű is lehet; a rács a feloldott útvonalat mutatja
    Ok(crate::munkasok::figyelt_gyokerek::feloldott_utvonal(&ut))
}

/// A program indulása valódi `Kezelo`-val; az ütemeket és a háttérüzeneteket a próba adja.
pub(super) struct Inditas {
    pub(super) ablak: Rc<MinimalSoftwareWindow>,
    pub(super) app: AppWindow,
    pub(super) k: Kezelo,
    pub(super) gyok: PathBuf,
    pub(super) beallitas: PathBuf,
}

impl Drop for Inditas {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.gyok);
    }
}

impl Inditas {
    pub(super) fn uj(nev: &str, mentett: Option<&str>) -> Result<Self, String> {
        let gyok = gyorstar(nev)?;
        let beallitas = gyok.join("beallitas");
        std::fs::create_dir_all(&beallitas).map_err(|h| h.to_string())?;
        if let Some(ut) = mentett {
            let sor = format!("session/lastFolder={}\n", utvonal_kodol(ut));
            std::fs::write(beallitas.join(BEALLITAS_FAJL), sor).map_err(|h| h.to_string())?;
        }
        let (ablak, app) = probaablak()?;
        let k = Kezelo::teszt_uj(
            &app,
            gyok.clone(),
            beallitas.clone(),
            RendszerMappak::default(),
            Vec::new(),
        );
        Ok(Self {
            ablak,
            app,
            k,
            gyok,
            beallitas,
        })
    }

    pub(super) fn utem(&mut self) {
        self.k.utem(&self.app);
    }

    /// Az index mappaadata, a képek előtt.
    pub(super) fn nezet(&mut self, mappak: &[Mappa]) {
        let rendezesi_sorok = crate::oldalsav::rendezesi_sorok_mappakbol(mappak);
        self.k
            .egy_eredmeny(&self.app, Eredmeny::NezetAdat { rendezesi_sorok });
    }

    pub(super) fn indulo_erkezik(&mut self, mappak: Vec<Mappa>) {
        let adat = InduloAdat {
            mappak,
            arc_kesz_kulcsok: Default::default(),
        };
        self.k.egy_eredmeny(&self.app, Eredmeny::Indulo(Ok(adat)));
        self.k.figyelot_indito_mappak = None;
    }

    /// Egy adag a rácsnak, a beolvasás vége nélkül.
    pub(super) fn adag(&mut self, mappak: Vec<Mappa>) {
        self.k
            .mappa_sor
            .extend(mappak.into_iter().map(UtemezettMappa::uj));
        self.vegig();
    }

    pub(super) fn vegig(&mut self) {
        while !self.k.mappa_sor.is_empty() {
            self.utem();
        }
        self.utem();
    }

    pub(super) fn aktiv(&self) -> Option<String> {
        let ok = self.k.oldalsav_kezelo.borrow();
        ok.modell.aktiv_ut().map(str::to_owned)
    }

    pub(super) fn var_e(&self) -> bool {
        self.k.oldalsav_kezelo.borrow().utolso.gorgetendo.is_some()
    }

    pub(super) fn mentett(&self) -> Result<Option<String>, String> {
        let ok = self.k.oldalsav_kezelo.borrow();
        ok.iro.as_ref().ok_or("nincs író")?.kivar();
        Ok(beallitas_tar::beolvas(&self.beallitas).utolso_mappa)
    }

    /// A görgetés, amelynél a mappa fejléce a rács tetején áll.
    pub(super) fn fejlec_fent(&self, ut: &str) -> Result<f32, String> {
        let a = self.k.allapot.borrow();
        let mappa = a.mappa_index_ut(ut).ok_or("a mappa nincs a rácsban")?;
        let sor = elrendezes::mappa_sora(&a.sorok, mappa).ok_or("nincs fejléc")?;
        Ok(-elrendezes::sor_teteje(&a.sorok, sor, a.sor_magassag()))
    }

    fn kattint(&mut self, x: f32, y: f32) {
        let position = LogicalPosition::new(x, y);
        let ablak = self.app.window();
        ablak.dispatch_event(WindowEvent::PointerMoved { position });
        ablak.dispatch_event(WindowEvent::PointerPressed {
            position,
            button: PointerEventButton::Left,
        });
        ablak.dispatch_event(WindowEvent::PointerReleased {
            position,
            button: PointerEventButton::Left,
        });
    }

    pub(super) fn kep_kattintas(&mut self, foto: usize) -> Result<(), String> {
        let _ = rajz(&self.ablak);
        let (x, y) = {
            let a = self.k.allapot.borrow();
            let sor = elrendezes::foto_sora(&a.sorok, foto).ok_or("nincs rácssor")?;
            let Some(SorTipus::Kepek { elso, .. }) = a.sorok.get(sor) else {
                return Err("nem képsor".to_owned());
            };
            let meret = self.app.get_cella_meret();
            let szel = elrendezes::cella_kiosztott_szelesseg(self.app.get_racs_szelesseg(), meret);
            let teteje = elrendezes::sor_teteje(&a.sorok, sor, a.sor_magassag());
            (
                RACS_BAL + (foto - elso) as f32 * szel + szel / 2.0,
                RACS_TETEJE + teteje + 9.0 + meret / 2.0 + self.app.get_gorgetes(),
            )
        };
        self.kattint(x, y);
        self.utem();
        Ok(())
    }

    /// Háttérszálon összevetett új képtár, ahogy a mappafigyelő és a duplikátumfeloldás adja.
    pub(super) fn ujratoltes(&mut self, mappak: Vec<Mappa>) -> Result<(), String> {
        self.k
            .egy_eredmeny(&self.app, Eredmeny::MappakUjratoltes(mappak));
        loop {
            let eredmeny = self
                .k
                .be
                .recv_timeout(Duration::from_secs(10))
                .map_err(|h| format!("nem jött meg a változás: {h}"))?;
            let kesz = matches!(eredmeny, Eredmeny::Valtozasok { .. });
            self.k.egy_eredmeny(&self.app, eredmeny);
            if kesz {
                break;
            }
        }
        self.utem();
        Ok(())
    }
}

#[test]
fn a_tobb_adagban_erkezo_keptarban_a_mentett_mappa_fejlece_a_racs_tetejen_all_735(
) -> Result<(), String> {
    let mut p = Inditas::uj("adagok", Some("t/B"))?;
    let mappak = vec![
        kepes_mappa("t/A", 255),
        kepes_mappa("t/B", 1),
        kepes_mappa("t/C", 300),
        kepes_mappa("t/D", 10),
    ];
    p.nezet(&mappak);
    p.utem();
    assert_eq!(p.aktiv().as_deref(), Some("t/B"));
    p.indulo_erkezik(mappak);
    p.utem();
    assert!(
        p.var_e(),
        "az első adagban a B alatt nincs egy képernyőnyi sor"
    );
    assert!(p.app.get_gorgetes() > p.fejlec_fent("t/B")?);
    p.vegig();
    assert_eq!(p.app.get_gorgetes(), p.fejlec_fent("t/B")?);
    assert!(!p.var_e());
    Ok(())
}

#[test]
fn a_beolvasas_vegen_a_rovid_lista_aljan_is_veget_er_a_varakozas_735() -> Result<(), String> {
    let mut p = Inditas::uj("rovid", Some("t/B"))?;
    // magas ablakban a C egyetlen képe sem tölti ki a B alatti képernyőt
    p.ablak.set_size(PhysicalSize::new(1000, 900));
    let mappak = vec![
        kepes_mappa("t/A", 255),
        kepes_mappa("t/B", 1),
        kepes_mappa("t/C", 1),
    ];
    p.nezet(&mappak);
    p.indulo_erkezik(mappak);
    p.utem();
    assert!(p.var_e());
    p.vegig();
    let teljes = p.k.allapot.borrow().teljes_magassag();
    assert_eq!(p.app.get_gorgetes(), p.app.get_racs_magassag() - teljes);
    assert!(
        p.app.get_gorgetes() > p.fejlec_fent("t/B")?,
        "a lista rövid"
    );
    assert!(!p.var_e(), "a beolvasás véget ért, nincs mire várni");
    Ok(())
}

/// Várakozó görgetés: a mentett B alatt a beérkezett adagban nincs elég sor.
pub(super) fn varakozo_gorgetes(nev: &str) -> Result<Inditas, String> {
    let mut p = Inditas::uj(nev, Some("t/B"))?;
    let (a, b) = (kepes_mappa("t/A", 255), kepes_mappa("t/B", 1));
    p.nezet(&[a.clone(), b.clone()]);
    p.utem();
    p.adag(vec![a, b]);
    assert!(p.var_e(), "a görgetés a tartalomra vár");
    assert!(p.app.get_gorgetes() > p.fejlec_fent("t/B")?);
    Ok(p)
}

#[test]
fn az_atmeretezes_es_a_novekvo_tartalom_nem_felhasznaloi_gorgetes_735() -> Result<(), String> {
    let mut p = varakozo_gorgetes("atmeretez")?;
    p.ablak.set_size(PhysicalSize::new(760, 1000));
    let _ = rajz(&p.ablak);
    p.utem();
    assert!(p.var_e(), "az átméretezés nem a felhasználó görgetése");
    p.app.set_gorgetes(-3.0);
    p.utem();
    assert!(p.var_e(), "a program igazítása nem a felhasználó görgetése");
    p.adag(vec![kepes_mappa("t/C", 1)]);
    assert!(p.var_e(), "még mindig rövid a lista");
    p.adag(vec![kepes_mappa("t/D", 300)]);
    assert_eq!(p.app.get_gorgetes(), p.fejlec_fent("t/B")?);
    assert!(!p.var_e());
    Ok(())
}

/// A `tesz` valódi felhasználói görgetés; utána megérkezik a képtár többi része, ugrás nélkül.
fn felhasznaloi_gorgetes_utan_nincs_ugras(
    nev: &str,
    tesz: impl FnOnce(&mut Inditas),
) -> Result<(), String> {
    let mut p = varakozo_gorgetes(nev)?;
    let _ = rajz(&p.ablak);
    let elotte = p.app.get_gorgetes();
    tesz(&mut p);
    p.utem();
    let utana = p.app.get_gorgetes();
    assert_ne!(utana, elotte, "a próba görgetése nem mozdította a rácsot");
    assert!(!p.var_e(), "a felhasználó görgetett, nincs mire várni");
    p.adag(vec![kepes_mappa("t/C", 1), kepes_mappa("t/D", 300)]);
    assert_eq!(p.app.get_gorgetes(), utana);
    Ok(())
}

#[test]
fn a_kerek_gorgetese_utan_nincs_ugras_735() -> Result<(), String> {
    felhasznaloi_gorgetes_utan_nincs_ugras("kerek", |p| {
        let position = LogicalPosition::new(RACS_BAL + 100.0, RACS_TETEJE + 200.0);
        p.app.window().dispatch_event(WindowEvent::PointerScrolled {
            position,
            delta_x: 0.0,
            delta_y: 120.0,
        });
    })
}

#[test]
fn a_gorgetosav_sinjere_kattintas_utan_nincs_ugras_735() -> Result<(), String> {
    felhasznaloi_gorgetes_utan_nincs_ugras("sin", |p| {
        let x = RACS_BAL + p.app.get_racs_szelesseg() - 5.0;
        p.kattint(x, RACS_TETEJE + 40.0);
    })
}

#[test]
fn a_gorgetosav_huzasa_utan_nincs_ugras_735() -> Result<(), String> {
    felhasznaloi_gorgetes_utan_nincs_ugras("huvelyk", |p| {
        let x = RACS_BAL + p.app.get_racs_szelesseg() - 5.0;
        // a lista alján a hüvelyk az alsó album-ugró gomb fölött ül
        let y = RACS_TETEJE + p.app.get_racs_magassag() - 27.0;
        let ablak = p.app.window();
        let (kezdet, vege) = (
            LogicalPosition::new(x, y),
            LogicalPosition::new(x, y - 60.0),
        );
        ablak.dispatch_event(WindowEvent::PointerMoved { position: kezdet });
        ablak.dispatch_event(WindowEvent::PointerPressed {
            position: kezdet,
            button: PointerEventButton::Left,
        });
        ablak.dispatch_event(WindowEvent::PointerMoved { position: vege });
        ablak.dispatch_event(WindowEvent::PointerReleased {
            position: vege,
            button: PointerEventButton::Left,
        });
    })
}

#[test]
fn az_album_ugro_gomb_utan_nincs_ugras_735() -> Result<(), String> {
    felhasznaloi_gorgetes_utan_nincs_ugras("albumugro", |p| {
        let x = RACS_BAL + p.app.get_racs_szelesseg() - 5.0;
        p.kattint(x, RACS_TETEJE + 12.0);
    })
}

#[test]
fn a_konyvtar_elejere_ugras_utan_nincs_ugras_735() -> Result<(), String> {
    felhasznaloi_gorgetes_utan_nincs_ugras("eleje", |p| p.app.invoke_konyvtar_szele(false))
}

#[test]
fn beallitasiro_nelkul_is_az_elso_mappa_valasztodik_735() -> Result<(), String> {
    let (_ablak, app) = probaablak()?;
    let (eredmeny_ki, be) = mpsc::channel();
    let (arc_ki, _arc_be) = mpsc::channel();
    let mut k = Kezelo::uj(
        &app,
        PathBuf::from("t"),
        Arc::new(Sorban::uj()),
        (eredmeny_ki, be),
        arc_ki,
        (None, None),
        crate::belyegfelirat::ALAPMOD,
    );
    let mappak = [kepes_mappa("t/B", 1), kepes_mappa("t/A", 1)];
    let rendezesi_sorok = crate::oldalsav::rendezesi_sorok_mappakbol(&mappak);
    k.egy_eredmeny(&app, Eredmeny::NezetAdat { rendezesi_sorok });
    k.utem(&app);
    assert_eq!(k.oldalsav_kezelo.borrow().modell.aktiv_ut(), Some("t/A"));
    Ok(())
}

#[test]
fn nezetadat_nelkul_is_az_elso_mappa_valasztodik_735() -> Result<(), String> {
    let mut p = Inditas::uj("nezet-nelkul", None)?;
    p.indulo_erkezik(vec![kepes_mappa("t/B", 1), kepes_mappa("t/A", 1)]);
    p.vegig();
    assert_eq!(p.aktiv().as_deref(), Some("t/A"));
    assert_eq!(p.mentett()?.as_deref(), Some("t/A"));
    Ok(())
}

#[test]
fn a_kiurult_atnevezett_es_torolt_mappa_a_valodi_lancon_735() -> Result<(), String> {
    let mut p = Inditas::uj("lanc", None)?;
    let [a, b, c] = ["A", "B", "C"].map(|nev| p.gyok.join(nev));
    for ut in [&a, &b] {
        std::fs::create_dir_all(ut).map_err(|h| h.to_string())?;
    }
    let (ma, mb) = (kepes_mappa(&a, 1), kepes_mappa(&b, 1));
    p.nezet(&[ma.clone(), mb.clone()]);
    p.indulo_erkezik(vec![ma.clone(), mb]);
    p.vegig();
    let index = p.k.allapot.borrow().mappa_index_ut(&b.to_string_lossy());
    p.k.valassz_mappat(&p.app, index.ok_or("nincs B a rácsban")?);
    let b_ut = Some(b.to_string_lossy().into_owned());

    p.ujratoltes(vec![ma.clone()])?;
    assert_eq!(p.aktiv(), b_ut, "a kiürült, meglevő mappa kijelölt marad");
    p.ujratoltes(vec![ma.clone(), kepes_mappa(&b, 1)])?;
    assert_eq!(p.aktiv(), b_ut, "az újra megtelő mappa kijelölt marad");

    std::fs::rename(&b, &c).map_err(|h| h.to_string())?;
    p.ujratoltes(vec![ma.clone(), kepes_mappa(&c, 1)])?;
    let c_ut = Some(c.to_string_lossy().into_owned());
    assert_eq!(p.aktiv(), c_ut, "átnevezés után az új út az aktív");
    assert_eq!(p.mentett()?, c_ut, "átnevezés után az új út mentődik");

    std::fs::remove_dir_all(&c).map_err(|h| h.to_string())?;
    p.ujratoltes(vec![ma])?;
    assert_eq!(p.aktiv(), None, "a törölt mappa elenged");
    Ok(())
}

#[test]
fn keresesnel_es_csillagszuronel_a_racskattintas_nem_valt_mappat_735() -> Result<(), String> {
    let mut p = Inditas::uj("szurok", None)?;
    p.ablak.set_size(PhysicalSize::new(1000, 900));
    let mappak = vec![kepes_mappa("t/A", 1), kepes_mappa("t/B", 3)];
    p.nezet(&mappak);
    p.indulo_erkezik(mappak);
    p.vegig();
    assert_eq!(p.aktiv().as_deref(), Some("t/A"));
    p.app.global::<KeresoAllapot>().set_szoveg("kep".into());
    p.kep_kattintas(1)?;
    assert_eq!(
        p.aktiv().as_deref(),
        Some("t/A"),
        "keresés mellett nem vált"
    );
    p.app.global::<KeresoAllapot>().set_szoveg("".into());
    p.app.global::<KeresoAllapot>().set_csillag_aktiv(true);
    p.kep_kattintas(2)?;
    assert_eq!(
        p.aktiv().as_deref(),
        Some("t/A"),
        "csillagszűrő mellett nem vált"
    );
    p.app.global::<KeresoAllapot>().set_csillag_aktiv(false);
    p.kep_kattintas(3)?;
    assert_eq!(
        p.aktiv().as_deref(),
        Some("t/B"),
        "szűrő nélkül a fókusz mappát vált"
    );
    Ok(())
}

fn sor(ut: &str, kep_db: u64) -> MappaRendezesiSor {
    let (nev, ut) = (ut.into(), ut.into());
    MappaRendezesiSor {
        nev,
        ut,
        kep_db,
        datum: None,
        osszmeret: 0,
        utolso_valtozas: 0,
    }
}

fn proba(app: &AppWindow, gyorstar: &Path) -> (K, Rc<RefCell<Allapot>>) {
    let lista = Rc::new(VecModel::<MappaElem>::default());
    app.set_mappak(ModelRc::from(Rc::clone(&lista)));
    let iro = Some(BeallitasIro::indit(gyorstar.to_path_buf()));
    let (t, r) = (TaroltBeallitas::default(), RendszerMappak::default());
    let k = OldalsavKezelo::uj(&t, lista, r, Vec::new(), iro);
    let allapot = Rc::new(RefCell::new(Allapot::uj(4, Arc::new(Sorban::uj()))));
    allapot.borrow_mut().hozzaad(mappa("keptar/A", 1), 1);
    (Rc::new(RefCell::new(k)), allapot)
}

fn indulo(k: &K, app: &AppWindow, ut: Option<&str>) {
    let tarolt = beallitas_tar::TaroltMappalistaAdat {
        utolso_mappa: ut.map(str::to_owned),
        ..Default::default()
    };
    k.borrow_mut().alkalmaz_indulo_beallitas(
        app,
        InduloBeallitas {
            tarolt,
            ..Default::default()
        },
    );
    k.borrow_mut()
        .alkalmaz_nezet_adat(app, vec![sor("keptar/B", 1), sor("keptar/A", 1)]);
}

fn aktiv_ut(k: &K) -> Option<String> {
    k.borrow().modell.aktiv_ut().map(str::to_owned)
}

fn mentett_ut(k: &K, gyorstar: &Path) -> Result<Option<String>, String> {
    k.borrow().iro.as_ref().ok_or("nincs író")?.kivar();
    Ok(beallitas_tar::beolvas(gyorstar).utolso_mappa)
}

#[test]
fn a_mappa_kattintasa_menti_a_legutobbat_es_indulaskor_visszaall_735() -> Result<(), String> {
    let gyorstar = gyorstar("kattintas")?;
    let (_ablak, app) = probaablak()?;
    let (k, allapot) = proba(&app, &gyorstar);
    k.borrow_mut()
        .alkalmaz_mappak(&app, &[mappa("keptar/A", 1), mappa("keptar/B", 1)]);
    let (felulet_ki, _felulet_be) = mpsc::channel();
    super::super::bekot_visszahivasok(&app, &allapot, &k, &felulet_ki, None);
    let sorok = app.get_mappak();
    let b_sor = (0..sorok.row_count())
        .find(|&i| sorok.row_data(i).is_some_and(|s| s.ut == "keptar/B"))
        .ok_or("nincs B sor")?;
    app.invoke_mappa_valasztva(i32::try_from(b_sor).map_err(|h| h.to_string())?);
    k.borrow().iro.as_ref().ok_or("nincs író")?.kivar();
    let mentett =
        std::fs::read_to_string(gyorstar.join(BEALLITAS_FAJL)).map_err(|h| h.to_string())?;
    assert!(mentett.contains("session/lastFolder=keptar/B"), "{mentett}");
    let (k, allapot) = proba(&app, &gyorstar);
    let tarolt = beallitas_tar::beolvas(&gyorstar).utolso_mappa;
    indulo(&k, &app, tarolt.as_deref());
    k.borrow_mut().visszaallitas(&app, &allapot, false);
    k.borrow_mut().visszaallitas(&app, &allapot, false);
    assert_eq!(aktiv_ut(&k).as_deref(), Some("keptar/B"));
    assert!(
        k.borrow().utolso.gorgetendo.is_some(),
        "B még nincs a rácsban"
    );
    k.borrow_mut().kijelol(&app, "keptar/A");
    assert_eq!(mentett_ut(&k, &gyorstar)?.as_deref(), Some("keptar/B"));
    // a felhasználó görgetett: a később érkező mappa már nem rántja el a listát
    k.borrow_mut().kijelol(&app, "keptar/B");
    app.set_racs_felhasznalo_gorgetett(true);
    app.set_gorgetes(-100.0);
    allapot
        .borrow_mut()
        .hozzaad(kepes_mappa("keptar/B", 200), 200);
    k.borrow_mut().visszaallitas(&app, &allapot, false);
    assert_eq!(app.get_gorgetes(), -100.0);
    assert!(k.borrow().utolso.gorgetendo.is_none());
    app.global::<KeresoAllapot>().set_szoveg("kep".into());
    k.borrow_mut().kijelol(&app, "keptar/A");
    assert_eq!(aktiv_ut(&k).as_deref(), Some("keptar/B"));
    use crate::idorend_felulet::Mappaforras;
    k.borrow_mut().mappat_mutat(&app, &allapot, "keptar/A");
    assert_eq!(aktiv_ut(&k).as_deref(), Some("keptar/A"));
    assert_eq!(mentett_ut(&k, &gyorstar)?.as_deref(), Some("keptar/A"));
    app.global::<KeresoAllapot>().set_szoveg("".into());
    // gomb nézetében sem vált a rácsbeli fókusz (PicasaPy `focusFolder` nézetmódja)
    app.global::<KeresoAllapot>().set_csillag_aktiv(true);
    k.borrow_mut().kijelol(&app, "keptar/B");
    assert_eq!(aktiv_ut(&k).as_deref(), Some("keptar/A"));
    // a mappa megnyitása viszont a szűrőgomb mellett is kijelöl és ment
    for ut in ["keptar/B", "keptar/A"] {
        k.borrow_mut().mappat_nyit(&app, ut);
        assert_eq!(aktiv_ut(&k).as_deref(), Some(ut));
        assert_eq!(mentett_ut(&k, &gyorstar)?.as_deref(), Some(ut));
    }
    app.global::<KeresoAllapot>().set_csillag_aktiv(false);
    // album nézetben sem
    k.borrow_mut().albumok.albumlista = crate::albumlista::osszeallit(&[], 0);
    let modell = crate::racsmodell::RacsModell::uj(Rc::clone(&allapot));
    let mut kijeloles = crate::kijeloles::Kijeloles::uj();
    k.borrow_mut().albumok.album_valasztas(
        &app,
        &mut allapot.borrow_mut(),
        &mut kijeloles,
        &modell,
        "]star",
    );
    k.borrow_mut().kijelol(&app, "keptar/B");
    assert_eq!(aktiv_ut(&k).as_deref(), Some("keptar/A"));
    // az éles út két lépése: a beállítás átvétele, aztán a visszaállítás
    let atvesz = |figyelt| {
        k.borrow_mut()
            .mappakezelo_beallitas_atvetele(figyelt, vec![], vec![])
    };
    atvesz(vec!["keptar".into()]);
    let (_, elengedte, kivett) = atvesz(vec![]);
    assert!(elengedte, "a kivett gyökér elviszi az aktív mappát");
    assert_eq!(
        k.borrow_mut().mappakezelo_utan_visszaallit(&app, &kivett),
        None
    );
    assert_eq!(aktiv_ut(&k), None);
    let _ = std::fs::remove_dir_all(&gyorstar);
    Ok(())
}

#[test]
fn a_kiurult_torolt_es_atnevezett_aktiv_mappa_735() -> Result<(), String> {
    let gyorstar = gyorstar("valtozas")?;
    let (_ablak, app) = probaablak()?;
    let betus = if cfg!(windows) {
        "keptar/b"
    } else {
        "keptar/B"
    };
    let esetek = [
        ("keptar/B", "keptar/Z", 1, true, Some("keptar/B")),
        ("keptar/B", "keptar/Z", 1, false, Some("keptar/Z")),
        ("keptar/B", "keptar/b", 1, true, Some(betus)),
        ("keptar/B", "keptar/Z", 2, false, None),
    ];
    for (aktiv, uj_ut, meret, letezik, vart) in esetek {
        let (k, _allapot) = proba(&app, &gyorstar);
        let regi = [mappa(aktiv, 1)];
        k.borrow_mut().alkalmaz_mappak(&app, &regi);
        k.borrow_mut().mappat_nyit(&app, aktiv);
        let uj = [mappa(uj_ut, meret)];
        let valtozasok = Valtozasok {
            megszunt_mappak: vec![PathBuf::from(aktiv)],
            uj_mappak: vec![PathBuf::from(uj_ut)],
            letezo_megszunt_mappak: letezik.then(|| PathBuf::from(aktiv)).into_iter().collect(),
            ..Default::default()
        };
        k.borrow_mut()
            .aktiv_a_valtozas_utan(&valtozasok, &regi, &uj);
        assert_eq!(aktiv_ut(&k).as_deref(), vart, "{aktiv} -> {uj_ut}");
        if vart.is_some() {
            assert_eq!(mentett_ut(&k, &gyorstar)?.as_deref(), vart, "mentett érték");
        }
    }
    let _ = std::fs::remove_dir_all(&gyorstar);
    Ok(())
}

#[test]
fn hianyzo_mentett_mappanal_az_elso_nyilik_es_a_kezi_valasztas_eros_735() -> Result<(), String> {
    let gyorstar = gyorstar("elso")?;
    let (_ablak, app) = probaablak()?;
    let (k, allapot) = proba(&app, &gyorstar);
    indulo(&k, &app, Some("keptar/nincs-ilyen"));
    k.borrow_mut().visszaallitas(&app, &allapot, false);
    assert_eq!(aktiv_ut(&k).as_deref(), Some("keptar/A"));
    assert_eq!(mentett_ut(&k, &gyorstar)?.as_deref(), Some("keptar/A"));
    let (k, allapot) = proba(&app, &gyorstar);
    indulo(&k, &app, Some("keptar/A"));
    k.borrow_mut().kijelol(&app, "keptar/B");
    k.borrow_mut().visszaallitas(&app, &allapot, false);
    assert_eq!(aktiv_ut(&k).as_deref(), Some("keptar/B"));
    assert_eq!(mentett_ut(&k, &gyorstar)?.as_deref(), Some("keptar/B"));
    let (k, allapot) = proba(&app, &gyorstar);
    indulo(&k, &app, gyorstar.to_str());
    k.borrow_mut().visszaallitas(&app, &allapot, false);
    assert_eq!(aktiv_ut(&k).as_deref(), Some("keptar/A"));
    // minden eset megvárja a saját íróját: egy függő mentés a későbbi írást felülírná
    assert_eq!(mentett_ut(&k, &gyorstar)?.as_deref(), Some("keptar/A"));
    let (k, allapot) = proba(&app, &gyorstar);
    k.borrow_mut()
        .rejtett_mappak
        .insert(PathBuf::from("keptar/B"));
    indulo(&k, &app, Some("keptar/B"));
    k.borrow_mut().visszaallitas(&app, &allapot, false);
    assert_eq!(aktiv_ut(&k).as_deref(), Some("keptar/A"));
    assert_eq!(mentett_ut(&k, &gyorstar)?.as_deref(), Some("keptar/A"));
    // tárolt gyorsmappa-gyökér mellett is a mentett mappa áll vissza, nem a gyökér mentődik
    let (k, allapot) = proba(&app, &gyorstar);
    k.borrow_mut().alkalmaz_indulo_beallitas(
        &app,
        InduloBeallitas {
            tarolt: beallitas_tar::TaroltMappalistaAdat {
                utolso_mappa: Some("keptar/A".into()),
                gyoker: Some("mypics".into()),
                ..Default::default()
            },
            rendszer_mappak: RendszerMappak {
                mypics: Some("keptar/B".into()),
                ..Default::default()
            },
            ..Default::default()
        },
    );
    k.borrow_mut()
        .alkalmaz_nezet_adat(&app, vec![sor("keptar/B", 0), sor("keptar/A", 1)]);
    assert_eq!(aktiv_ut(&k).as_deref(), Some("keptar/B"));
    k.borrow_mut().visszaallitas(&app, &allapot, false);
    assert_eq!(aktiv_ut(&k).as_deref(), Some("keptar/A"));
    assert_eq!(mentett_ut(&k, &gyorstar)?.as_deref(), Some("keptar/A"));
    // késleltetett görgetés: a mappa később érkezik a rácsba, és a fejléce felülre kerül
    let (k, allapot) = proba(&app, &gyorstar);
    indulo(&k, &app, Some("keptar/B"));
    app.set_gorgetes(0.0);
    k.borrow_mut().visszaallitas(&app, &allapot, false);
    assert!(k.borrow().utolso.gorgetendo.is_some());
    allapot
        .borrow_mut()
        .hozzaad(kepes_mappa("keptar/B", 200), 200);
    k.borrow_mut().visszaallitas(&app, &allapot, false);
    let fejlec = {
        let a = allapot.borrow();
        let sor = elrendezes::mappa_sora(&a.sorok, 1).ok_or("nincs B fejléc")?;
        elrendezes::sor_teteje(&a.sorok, sor, a.sor_magassag())
    };
    assert!(fejlec > 0.0);
    assert_eq!(app.get_gorgetes(), -fejlec);
    assert!(k.borrow().utolso.gorgetendo.is_none());
    assert_eq!(mentett_ut(&k, &gyorstar)?.as_deref(), Some("keptar/B"));
    // szóköz, százalékjel és sortörés kódolása és visszafejtése
    assert_eq!(utvonal_kodol("keptar/A B%C\n"), "keptar/A%20B%25C%0A");
    std::fs::write(
        gyorstar.join(BEALLITAS_FAJL),
        "session/lastFolder=keptar/A%20B%25C%0A\n",
    )
    .map_err(|h| h.to_string())?;
    assert_eq!(
        beallitas_tar::beolvas(&gyorstar).utolso_mappa.as_deref(),
        Some("keptar/A B%C\n")
    );
    let _ = std::fs::remove_dir_all(&gyorstar);
    Ok(())
}

#[test]
fn a_kiurult_mentett_mappa_indulaskor_nem_irodik_felul_735() -> Result<(), String> {
    let gyok = gyorstar("kiurult-mentett")?;
    let (b, gyorstar) = (gyok.join("B"), gyok.join("beallitas"));
    for ut in [&b, &gyorstar] {
        std::fs::create_dir_all(ut).map_err(|h| h.to_string())?;
    }
    let b_ut = b.to_string_lossy().into_owned();
    std::fs::write(
        gyorstar.join(BEALLITAS_FAJL),
        format!("session/lastFolder={b_ut}\n"),
    )
    .map_err(|h| h.to_string())?;
    let (_ablak, app) = probaablak()?;
    let mut k = Kezelo::teszt_uj(
        &app,
        gyok.clone(),
        gyorstar.clone(),
        RendszerMappak::default(),
        Vec::new(),
    );
    k.egy_eredmeny(
        &app,
        Eredmeny::NezetAdat {
            rendezesi_sorok: vec![sor("keptar/A", 1), sor(&b_ut, 0)],
        },
    );
    k.utem(&app);
    let ok = k.oldalsav_kezelo.borrow();
    assert_eq!(ok.modell.aktiv_ut(), Some(b_ut.as_str()));
    assert!(
        ok.utolso.gorgetendo.is_none(),
        "kiürült mappára nem vár görgetés"
    );
    ok.iro.as_ref().ok_or("nincs író")?.kivar();
    drop(ok);
    // valódi rácsbeli képkattintás: album nézetben nem vált, mappanézetben csak fókuszál
    k.allapot.borrow_mut().hozzaad(mappa("keptar/A", 1), 1);
    k.oldalsav_kezelo.borrow_mut().albumok.albumlista = crate::albumlista::osszeallit(&[], 0);
    k.oldalsav_kezelo.borrow_mut().albumok.album_valasztas(
        &app,
        &mut k.allapot.borrow_mut(),
        &mut k.kijeloles,
        &k.modell,
        "]star",
    );
    app.invoke_kep_kattintas(0, false, false);
    k.utem(&app);
    assert_eq!(
        k.oldalsav_kezelo.borrow().modell.aktiv_ut(),
        Some(b_ut.as_str())
    );
    k.oldalsav_kezelo.borrow_mut().albumok.vissza_konyvtarba(
        &app,
        &mut k.allapot.borrow_mut(),
        &mut k.kijeloles,
        &k.modell,
    );
    app.invoke_kep_kattintas(0, false, false);
    k.utem(&app);
    assert_eq!(
        k.oldalsav_kezelo.borrow().modell.aktiv_ut(),
        Some("keptar/A")
    );
    let mentett = mentett_ut(&k.oldalsav_kezelo, &gyorstar)?;
    assert_eq!(mentett.as_deref(), Some(b_ut.as_str()));
    let _ = std::fs::remove_dir_all(&gyok);
    Ok(())
}
