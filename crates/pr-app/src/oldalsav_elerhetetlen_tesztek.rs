//! A lecsatolt meghajtó mappáinak próbái a mappalistán (#1021).

use std::collections::HashSet;
use std::path::Path;
use std::time::{Duration, Instant};

use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Model, ModelRc, PhysicalSize, Rgb8Pixel, VecModel};

use super::super::super::mappalista_felulet_tesztek::TesztGyorstar;
use super::super::super::oldalsav_olvasatlan_felulet_tesztek::kattint_a_sorra;
use super::super::super::Kezelo;
use super::super::*;
use crate::albumok_olvasas::AlbumForras;
use crate::felulet_generalt::{EszkoztippAllapot, KeresoAllapot, MappaSugoAllapot};
use crate::munkasok::figyelt_gyokerek::{fa_beolvas_figyelt_gyokerekkel, feloldott_utvonal};
use crate::munkasok::leiras::indexbol_megtartott_mappak;
use crate::munkasok::{ElerhetetlenFigyelo, Eredmeny, INDEX_FAJL};
use crate::ures_allapot::tesztek::{probaablak, ProbaOra};
use crate::HibasavAllapot;

const SZOVEG: &str = "Ez a mappa jelenleg nem elérhető (például lecsatolt meghajtó vagy hálózati megosztás). A képei az adatbázisban maradnak, a bélyegképek a gyorsítótárból látszanak, de az eredeti fájlok most nem nyithatók meg és nem szerkeszthetők.";

fn sor(kezelo: &Kezelo, ut: &str) -> Result<(usize, MappaElem), String> {
    let modell = kezelo.oldalsav_lista();
    (0..modell.row_count())
        .find_map(|index| {
            modell
                .row_data(index)
                .filter(|elem| elem.ut.as_str() == ut)
                .map(|elem| (index, elem))
        })
        .ok_or_else(|| format!("hiányzó mappasor: {ut}"))
}

fn kepes_mappa(ut: &Path) -> Result<(), String> {
    std::fs::create_dir_all(ut).map_err(|hiba| hiba.to_string())?;
    std::fs::write(ut.join("kep-0.jpg"), b"ke").map_err(|hiba| hiba.to_string())
}

/// Valódi újraindítás: az első indulás indexel, a nem fő figyelt gyökér eltűnik,
/// a második indulás bejárása nem találja, az indexből mégis jelölve kerül a listára,
/// és az indexfrissítés sem törli (#1021).
#[test]
fn a_nem_elerheto_mappa_jelolt_kattintasra_tajekoztat_es_visszatereskor_tisztul(
) -> Result<(), String> {
    let gyorstar = TesztGyorstar::uj("elerhetetlen-1021")?;
    let helyi = gyorstar.0.join("helyi");
    let kulso = gyorstar.0.join("kulso");
    let kulso_el = gyorstar.0.join("kulso-el");
    let almappa = kulso.join("almappa");
    kepes_mappa(&helyi)?;
    kepes_mappa(&almappa)?;
    // csillag, rejtettség és albumtagság az ini-ben, lecsatolás után is megmarad
    std::fs::write(
        almappa.join(".picasa.ini"),
        "[.album:nyar]\nname=Nyár\ntoken=<redacted>\n[kep-0.jpg]\nstar=yes\nhidden=yes\nalbums=nyar\n",
    )
    .map_err(|hiba| hiba.to_string())?;
    let helyi_ut = feloldott_utvonal(&helyi);
    let almappa_ut = feloldott_utvonal(&almappa);
    let jeloltek = vec![
        helyi_ut.to_string_lossy().into_owned(),
        feloldott_utvonal(&kulso).to_string_lossy().into_owned(),
    ];

    // első indulás: a bejárás és az indexfrissítés rögzíti mindkét mappát
    let elso = fa_beolvas_figyelt_gyokerekkel(&helyi, &jeloltek, &[]);
    assert!(
        elso.iter().any(|m| m.ut == almappa_ut),
        "az első bejárás nem találta"
    );
    AlbumForras::uj(&gyorstar.0).olvas(&elso);

    // a külső gyökér leválik: üres csatolási pont marad a helyén, azonos
    // eszközön, a program újraindul
    std::fs::rename(&kulso, &kulso_el).map_err(|hiba| hiba.to_string())?;
    std::fs::create_dir(&kulso).map_err(|hiba| hiba.to_string())?;
    let bejart = fa_beolvas_figyelt_gyokerekkel(&helyi, &jeloltek, &[]);
    assert!(
        !bejart.iter().any(|m| m.ut == almappa_ut),
        "a bejárás megtalálta"
    );
    let megtartott = indexbol_megtartott_mappak(&gyorstar.0, &jeloltek, &[], &bejart);
    assert_eq!(
        megtartott.len(),
        1,
        "az indexből nem a lecsatolt mappa jött vissza"
    );
    assert_eq!(megtartott[0].ut, almappa_ut);
    assert_eq!(
        megtartott[0].fotok.len(),
        1,
        "a megőrzött mappa képei elvesztek"
    );
    let mut masodik = bejart;
    masodik.extend(megtartott);
    masodik.sort_by(|bal, jobb| bal.ut.cmp(&jobb.ut));

    // a második indulás indexfrissítése nem törli a lecsatolt mappát az indexből
    AlbumForras::uj(&gyorstar.0).olvas(&masodik);
    let index =
        pr_index::Index::megnyit(&gyorstar.0.join(INDEX_FAJL)).map_err(|hiba| hiba.to_string())?;
    let index_sor = index
        .mappak()
        .map_err(|hiba| hiba.to_string())?
        .into_iter()
        .find(|sor| sor.ut == almappa_ut)
        .ok_or_else(|| "a lecsatolt mappa eltűnt az indexből".to_owned())?;
    assert_eq!(index_sor.kep_db, 1, "az indexbeli képszám megváltozott");
    drop(index);

    // a lista jelölve mutatja, a helyi mappa jelöletlen
    let (ablak, app) = probaablak()?;
    ablak.set_size(PhysicalSize::new(1000, 680));
    let mut kezelo = Kezelo::teszt_uj_indulo_nelkul(&app, gyorstar.0.clone(), gyorstar.0.clone());
    kezelo.teszt_betolt_figyelo_nelkul(&app, masodik.clone())?;
    let mut figyelo = ElerhetetlenFigyelo::uj();
    let kezdet = Instant::now();
    let lista = figyelo
        .frissites(&masodik, kezdet)
        .ok_or_else(|| "a figyelő első mérése nem küldött üzenetet".to_owned())?;
    assert_eq!(lista, HashSet::from([almappa_ut.clone()]));
    kezelo.egy_eredmeny(&app, Eredmeny::ElerhetetlenMappak(lista));
    let almappa_szoveg = almappa_ut.to_string_lossy().into_owned();
    let helyi_szoveg = helyi_ut.to_string_lossy().into_owned();
    let (almappa_index, almappa_sor) = sor(&kezelo, &almappa_szoveg)?;
    assert!(
        almappa_sor.elerhetetlen,
        "a nem elérhető mappa sora nem jelölt"
    );
    assert_eq!(
        almappa_sor.db, 1,
        "a nem elérhető mappa képei eltűntek a sorról"
    );
    assert!(
        !sor(&kezelo, &helyi_szoveg)?.1.elerhetetlen,
        "elérhető mappa jelölt"
    );

    // valódi kattintásra tájékoztató sáv jelenik meg, a mappa megnyílik; az `utem` a sorba
    // tett mappaváltást is elvégzi, ahogy a futó program
    kattint_a_sorra(&ablak, &app, almappa_index);
    kezelo.utem(&app);
    let sav = app.global::<HibasavAllapot>();
    assert_eq!(sav.get_szoveg().as_str(), SZOVEG);
    assert_eq!(
        sav.get_szoveg(),
        sav.get_ertesites_szoveg(),
        "nem tájékoztató színű"
    );
    assert_eq!(
        app.get_aktiv_mappa(),
        almappa_index as i32,
        "a mappa nem nyílt meg"
    );
    // rácsbeli képkattintás és nyílbillentyű nem hozza fel újra a sávot (#1021)
    sav.set_szoveg(Default::default());
    sav.set_ertesites_szoveg(Default::default());
    let kep_id = kezelo
        .allapot
        .borrow()
        .fotok
        .iter()
        .position(|foto| foto.ut.parent() == Some(almappa_ut.as_path()))
        .ok_or_else(|| "a lecsatolt mappa képe nincs a rácsban".to_owned())?;
    app.invoke_kep_kattintas(kep_id as i32, false, false);
    kezelo.utem(&app);
    assert!(
        sav.get_szoveg().is_empty(),
        "kép kattintására újra megjelent a sáv"
    );
    for esemeny in [
        WindowEvent::KeyPressed {
            text: Key::RightArrow.into(),
        },
        WindowEvent::KeyReleased {
            text: Key::RightArrow.into(),
        },
    ] {
        app.window().dispatch_event(esemeny);
    }
    kezelo.utem(&app);
    assert!(
        sav.get_szoveg().is_empty(),
        "nyílbillentyű után sáv: {} (aktív sor {}, várt {almappa_index})",
        sav.get_szoveg(),
        app.get_aktiv_mappa()
    );

    // keresés közben a választás nem szól, ahogy a PicasaPy keresési ága sem
    let (helyi_index, _) = sor(&kezelo, &helyi_szoveg)?;
    kattint_a_sorra(&ablak, &app, helyi_index);
    kezelo.utem(&app);
    sav.set_szoveg(Default::default());
    sav.set_ertesites_szoveg(Default::default());
    let kereso = app.global::<KeresoAllapot>();
    kereso.set_szoveg("kep".into());
    kereso.set_mezo_elhagyva(false);
    kattint_a_sorra(&ablak, &app, almappa_index);
    kezelo.utem(&app);
    assert!(
        sav.get_szoveg().is_empty(),
        "keresés közben is tájékoztató jelent meg"
    );
    kereso.set_szoveg(Default::default());

    // a görgő is léptet és szól: a helyi sorról a lecsatolt mappára lép; az irány a két sor
    // helyzetéből jön, mert a lista rendezése dátum szerinti
    let (helyi_index, _) = sor(&kezelo, &helyi_szoveg)?;
    kattint_a_sorra(&ablak, &app, helyi_index);
    kezelo.utem(&app);
    sav.set_szoveg(Default::default());
    sav.set_ertesites_szoveg(Default::default());
    let helyzet = LogicalPosition::new(
        60.0,
        app.get_mappafejlec_y() + 33.0 + helyi_index as f32 * 22.0,
    );
    app.window()
        .dispatch_event(WindowEvent::PointerMoved { position: helyzet });
    app.window().dispatch_event(WindowEvent::PointerScrolled {
        position: helyzet,
        delta_x: 0.0,
        delta_y: if almappa_index < helyi_index {
            60.0
        } else {
            -60.0
        },
    });
    slint::platform::update_timers_and_animations();
    assert_eq!(sav.get_szoveg().as_str(), SZOVEG, "a léptetés nem szólt");

    // a gyökér visszatérésekor a következő mérés törli a jelölést
    std::fs::remove_dir(&kulso).map_err(|hiba| hiba.to_string())?;
    std::fs::rename(&kulso_el, &kulso).map_err(|hiba| hiba.to_string())?;
    assert_eq!(
        figyelo.frissites(&masodik, kezdet + Duration::from_secs(9)),
        None,
        "a figyelő tíz másodpercen belül újra mért"
    );
    let lista = figyelo
        .frissites(&masodik, kezdet + Duration::from_secs(10))
        .ok_or_else(|| "visszatérés után nem jött törlés".to_owned())?;
    assert!(lista.is_empty());
    kezelo.egy_eredmeny(&app, Eredmeny::ElerhetetlenMappak(lista));
    assert!(
        !sor(&kezelo, &almappa_szoveg)?.1.elerhetetlen,
        "maradt a jelölés"
    );
    assert_eq!(
        figyelo.frissites(&masodik, kezdet + Duration::from_secs(20)),
        None,
        "változatlan listára is üzenet jött"
    );

    // újrainduló figyelő első mérése üres listával is üzen, a jelölés nem ragad be
    let mut uj_figyelo = ElerhetetlenFigyelo::uj();
    assert_eq!(
        uj_figyelo.frissites(&masodik, Instant::now()),
        Some(HashSet::new()),
        "az újrainduló figyelő első mérése nem küldött üres listát"
    );

    sav.set_szoveg(Default::default());
    sav.set_ertesites_szoveg(Default::default());
    let (helyi_index, _) = sor(&kezelo, &helyi_szoveg)?;
    kattint_a_sorra(&ablak, &app, helyi_index);
    assert!(
        sav.get_szoveg().is_empty(),
        "elérhető mappánál is tájékoztató jelent meg"
    );
    Ok(())
}

const SUGO: &str = "Jelenleg nem elérhető - a mappa az adatbázisban marad, a bélyegképek a gyorsítótárból látszanak.";
const SZELES: usize = 1000;
const MAGAS: usize = 680;

/// Helyi és külső figyelt mappa egy ablakban; a külső még nincs lecsatoltnak jelölve.
struct KetMappa {
    // a mappák a próba végéig éljenek
    _gyorstar: TesztGyorstar,
    ablak: std::rc::Rc<slint::platform::software_renderer::MinimalSoftwareWindow>,
    app: AppWindow,
    kezelo: Kezelo,
    helyi: std::path::PathBuf,
    almappa: std::path::PathBuf,
}

fn ket_mappa(nev: &str) -> Result<KetMappa, String> {
    let gyorstar = TesztGyorstar::uj(nev)?;
    let helyi = gyorstar.0.join("helyi");
    let kulso = gyorstar.0.join("kulso");
    let almappa = kulso.join("almappa");
    kepes_mappa(&helyi)?;
    kepes_mappa(&almappa)?;
    let helyi = feloldott_utvonal(&helyi);
    let jeloltek = vec![
        helyi.to_string_lossy().into_owned(),
        feloldott_utvonal(&kulso).to_string_lossy().into_owned(),
    ];
    let mappak = fa_beolvas_figyelt_gyokerekkel(&helyi, &jeloltek, &[]);
    let (ablak, app) = probaablak()?;
    ablak.set_size(PhysicalSize::new(SZELES as u32, MAGAS as u32));
    let mut kezelo = Kezelo::teszt_uj_indulo_nelkul(&app, gyorstar.0.clone(), gyorstar.0.clone());
    kezelo.teszt_betolt_figyelo_nelkul(&app, mappak)?;
    Ok(KetMappa {
        almappa: feloldott_utvonal(&almappa),
        _gyorstar: gyorstar,
        ablak,
        app,
        kezelo,
        helyi,
    })
}

impl KetMappa {
    fn lecsatol(&mut self) {
        let lista = Eredmeny::ElerhetetlenMappak(HashSet::from([self.almappa.clone()]));
        self.kezelo.egy_eredmeny(&self.app, lista);
    }

    /// A mappa sorának teteje az ablakban.
    fn sor_teteje(&self, mappa: &Path) -> Result<f32, String> {
        let (index, _) = sor(&self.kezelo, &mappa.to_string_lossy())?;
        Ok(self.app.get_mappafejlec_y() + 22.0 + index as f32 * 22.0)
    }

    fn mutat(&self, mappa: &Path) -> Result<(), String> {
        let position = LogicalPosition::new(60.0, self.sor_teteje(mappa)? + 11.0);
        self.app
            .window()
            .dispatch_event(WindowEvent::PointerMoved { position });
        slint::platform::update_timers_and_animations();
        Ok(())
    }

    fn rajz(&self) -> Vec<Rgb8Pixel> {
        let mut puffer = vec![Rgb8Pixel::default(); SZELES * MAGAS];
        self.ablak.request_redraw();
        self.ablak.draw_if_needed(|rajzolo| {
            rajzolo.render(&mut puffer, SZELES);
        });
        puffer
    }
}

/// Az első sor feliratsávja: a legsötétebb pont világossága és a tinta alakja.
fn felirat(
    ablak: &slint::platform::software_renderer::MinimalSoftwareWindow,
    app: &AppWindow,
    fa: bool,
    elerhetetlen: bool,
) -> (u32, Vec<bool>) {
    app.set_fa_nezet(fa);
    let sor = MappaElem {
        nev: "almappa".into(),
        db: 3,
        fajta: "folder".into(),
        ut: "almappa".into(),
        elerhetetlen,
        ..MappaElem::default()
    };
    app.set_mappak(ModelRc::new(VecModel::from(vec![sor])));
    slint::platform::update_timers_and_animations();
    let mut kep = vec![Rgb8Pixel::default(); SZELES * MAGAS];
    ablak.request_redraw();
    ablak.draw_if_needed(|rajzolo| {
        rajzolo.render(&mut kep, SZELES);
    });
    let teteje = (app.get_mappafejlec_y() + 22.0) as usize;
    let fenyek: Vec<u32> = (teteje + 2..teteje + 20)
        .flat_map(|y| (45..140).map(move |x| y * SZELES + x))
        .map(|i| {
            let p = kep[i];
            (u32::from(p.r) + u32::from(p.g) + u32::from(p.b)) / 3
        })
        .collect();
    let hatter = fenyek.iter().copied().max().unwrap_or_default();
    let sotet = fenyek.iter().copied().min().unwrap_or_default();
    let felez = (hatter + sotet) / 2;
    (sotet, fenyek.iter().map(|&f| f < felez).collect())
}

/// A lecsatolt mappa felirata a lapos listában és a fa nézetben is halvány és dőlt (#1021).
#[test]
fn a_lecsatolt_sor_halvany_es_dolt_mindket_nezetben() -> Result<(), String> {
    let (ablak, app) = probaablak()?;
    ablak.set_size(PhysicalSize::new(SZELES as u32, MAGAS as u32));
    for fa in [false, true] {
        let (sotet_elotte, alak_elotte) = felirat(&ablak, &app, fa, false);
        let (sotet_utana, alak_utana) = felirat(&ablak, &app, fa, true);
        assert!(
            sotet_elotte < 90 && sotet_utana > 100,
            "fa={fa}: a felirat nem halványult: {sotet_elotte} -> {sotet_utana}"
        );
        let eltero = alak_elotte
            .iter()
            .zip(&alak_utana)
            .filter(|(a, b)| a != b)
            .count();
        assert!(eltero > 30, "fa={fa}: a betűk alakja nem dőlt: {eltero}");
    }
    Ok(())
}

/// A jelölt sorra állva 600 ms után a PicasaPy súgója áll a sor fölött, a rács előtt; a
/// közönséges soron, elmozdulva és kikapcsolt eszköztippekkel nincs (#1021).
#[test]
fn a_lecsatolt_sor_folott_a_picasapy_sugoja_jelenik_meg() -> Result<(), String> {
    let mut proba = ket_mappa("elerhetetlen-sugo-1021")?;
    proba.lecsatol();
    let (helyi, almappa) = (proba.helyi.clone(), proba.almappa.clone());
    let kivar = |ms| ProbaOra::megallit().leptet(Duration::from_millis(ms));

    proba.mutat(&almappa)?;
    let sugo = proba.app.global::<MappaSugoAllapot>();
    kivar(300);
    assert!(!sugo.get_lathato(), "a súgó várakozás nélkül látszik");
    kivar(400);
    assert!(sugo.get_lathato(), "a jelölt sor súgója nem jelent meg");
    assert_eq!(
        sugo.get_szoveg().as_str(),
        format!("{}\n{SUGO}", almappa.display())
    );
    // a buborék krém háttere a mappalistán túl, a rács területén is látszik
    let teteje = proba.sor_teteje(&almappa)? as usize;
    let kep = proba.rajz();
    let krem = (teteje - 36..teteje - 6)
        .flat_map(|y| (250..450).map(move |x| y * SZELES + x))
        .filter(|&i| (kep[i].r, kep[i].g, kep[i].b) == (244, 241, 229))
        .count();
    assert!(krem > 2000, "a súgó nem a rács előtt rajzolódik: {krem}");

    proba.mutat(&helyi)?;
    kivar(700);
    assert!(!sugo.get_lathato(), "elérhető mappán is van súgó");
    assert!(sugo.get_szoveg().is_empty());

    proba
        .app
        .global::<EszkoztippAllapot>()
        .set_engedelyezve(false);
    proba.mutat(&almappa)?;
    kivar(700);
    assert!(!sugo.get_lathato(), "kikapcsolt eszköztippekkel is látszik");
    Ok(())
}
