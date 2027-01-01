//! A lecsatolt meghajtó mappáinak próbái a mappalistán (#1021).

use crate::kepernyokep::oldalsav_olvasatlan_tesztek::ketiranyu_kepek;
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
use crate::felulet_generalt::{
    EszkoztippAllapot, ImportalasAllapot, KeresoAllapot, MappaSugoAllapot, MenuAllapot,
};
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
/// közönséges sor súgója az elérési út, kikapcsolt eszköztippekkel nincs (#1021, #1261).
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

    // elérhető mappasoron is súgó van: maga az elérési út (#1261)
    proba.mutat(&helyi)?;
    kivar(700);
    assert!(sugo.get_lathato(), "az elérhető sor súgója nem jelent meg");
    assert_eq!(sugo.get_szoveg().as_str(), helyi.display().to_string());

    // a sort takaró felület fölött nem állhat a súgó, a bezárása után visszajön (#1261)
    let takar = |nev: &str, be: bool| match nev {
        "menü" => proba
            .app
            .global::<MenuAllapot>()
            .set_nyitott(if be { 0 } else { -1 }),
        "néző" => proba.app.set_nezo_nyitva(be),
        "importálás" => proba.app.global::<ImportalasAllapot>().set_nyitva(be),
        _ => proba.app.global::<crate::TomoritAllapot>().set_nyitva(be),
    };
    for nev in ["menü", "néző", "importálás", "tömörítés"] {
        takar(nev, true);
        kivar(700);
        assert!(!sugo.get_lathato(), "{nev} fölött is látszik a súgó");
        takar(nev, false);
        proba.mutat(&helyi)?;
        kivar(700);
        assert!(sugo.get_lathato(), "{nev} bezárása után nem jött vissza");
    }
    proba
        .app
        .global::<EszkoztippAllapot>()
        .set_engedelyezve(false);
    proba.mutat(&almappa)?;
    kivar(700);
    assert!(!sugo.get_lathato(), "kikapcsolt eszköztippekkel is látszik");
    Ok(())
}

/// Az eltűnt figyelt gyökér piros hibasávot kap; csak a gyökér számít, az
/// elérhetetlen almappa és az üres csatolási pont nem szól (#1261).
#[test]
fn az_eltunt_figyelt_gyoker_piros_hibasavot_kap_1261() -> Result<(), String> {
    let mut proba = ket_mappa("elerhetetlen-sav-1261")?;
    let (helyi, almappa) = (proba.helyi.clone(), proba.almappa.clone());
    let kulso = almappa
        .parent()
        .ok_or_else(|| "az almappa szülője hiányzik".to_owned())?
        .to_path_buf();
    let almappa_el = kulso.with_file_name("almappa-el");
    let szoveg = |ut: &Path| ut.to_string_lossy().into_owned();
    let mut figyelo = ElerhetetlenFigyelo::uj();
    figyelo.gyokerek_beallit(vec![szoveg(&helyi), szoveg(&kulso)]);
    let kezdet = Instant::now();
    let masodperc = |s| kezdet + Duration::from_secs(s);
    // másik mappa van nyitva, a gyökér eltűnése mégis szól
    let (index, _) = sor(&proba.kezelo, &helyi.to_string_lossy())?;
    kattint_a_sorra(&proba.ablak, &proba.app, index);
    proba.kezelo.utem(&proba.app);

    // ellenpróba: a gyökér megvan, csak az almappa tűnik el valóban, piros sáv nincs
    std::fs::rename(&almappa, &almappa_el).map_err(|hiba| hiba.to_string())?;
    assert_eq!(figyelo.eltunt_frissites(kezdet), None, "első mérés");
    proba.lecsatol();
    assert!(
        proba.app.global::<HibasavAllapot>().get_szoveg().is_empty(),
        "elérhetetlen almappára piros sáv jelent meg"
    );

    // az almappa után a gyökér is valóban eltűnik: piros sáv a gyökér nevével
    std::fs::remove_dir(&kulso).map_err(|hiba| hiba.to_string())?;
    assert_eq!(figyelo.eltunt_frissites(masodperc(10)), None, "jelölt");
    let ujak = figyelo
        .eltunt_frissites(masodperc(11))
        .ok_or_else(|| "az eltűnt gyökér mérése üzenet nélkül".to_owned())?;
    assert_eq!(ujak, vec![kulso.clone()], "nem a gyökér eltűnése jött");
    proba
        .kezelo
        .egy_eredmeny(&proba.app, Eredmeny::EltuntFigyeltGyokerek(ujak));
    let vart = format!(
        "{0}: A szkennelendő gyökér nem létezik: {0}",
        kulso.display()
    );
    {
        let sav = proba.app.global::<HibasavAllapot>();
        assert_eq!(sav.get_szoveg().as_str(), vart, "nem a gyökér sávja áll");
        assert!(sav.get_ertesites_szoveg().is_empty(), "tájékoztató színű");
        sav.set_szoveg(Default::default());
    }
    // változatlan állapot nem hozza fel újra a sávot
    assert_eq!(figyelo.eltunt_frissites(masodperc(22)), None, "változatlan");
    assert!(
        proba.app.global::<HibasavAllapot>().get_szoveg().is_empty(),
        "változatlan mérés újra felhozta a hibasávot"
    );

    // ellenpróba: üres csatolási pont áll a gyökér helyén, piros sáv nincs,
    // a visszatérés üres listával üzen
    std::fs::create_dir(&kulso).map_err(|hiba| hiba.to_string())?;
    assert_eq!(figyelo.eltunt_frissites(masodperc(33)), Some(Vec::new()));
    assert!(
        proba.app.global::<HibasavAllapot>().get_szoveg().is_empty(),
        "üres csatolási pontra piros sáv jelent meg"
    );

    // a gyökér újra eltűnik: a változás újra szól
    std::fs::remove_dir(&kulso).map_err(|hiba| hiba.to_string())?;
    assert_eq!(figyelo.eltunt_frissites(masodperc(44)), None, "jelölt");
    let ujak = figyelo
        .eltunt_frissites(masodperc(45))
        .ok_or_else(|| "az új eltűnés mérése üzenet nélkül".to_owned())?;
    assert_eq!(ujak, vec![kulso.clone()]);
    proba
        .kezelo
        .egy_eredmeny(&proba.app, Eredmeny::EltuntFigyeltGyokerek(ujak));
    assert_eq!(
        proba.app.global::<HibasavAllapot>().get_szoveg().as_str(),
        vart
    );

    // soha nem indexelt gyökér is szól, ha a figyelt listára kerül eltűnt állapotban
    let soha = kulso.with_file_name("soha-nem-indexelt");
    figyelo.gyokerek_beallit(vec![szoveg(&helyi), szoveg(&kulso), szoveg(&soha)]);
    assert_eq!(figyelo.eltunt_frissites(masodperc(56)), None, "jelölt");
    // a sáv minden most hiányzó gyökeret felsorol, nem csak az újat
    assert_eq!(
        figyelo.eltunt_frissites(masodperc(57)),
        Some(vec![kulso, soha])
    );
    Ok(())
}

/// A borostyán tájékoztató csak mappa választáskor jön, és látszó hibaüzenetet nem
/// ír felül (#1261).
#[test]
fn a_tajekoztato_nem_ir_felul_hibauzenetet_1261() -> Result<(), String> {
    let mut proba = ket_mappa("elerhetetlen-tajekoztato-1261")?;
    let (helyi, almappa) = (proba.helyi.clone(), proba.almappa.clone());
    proba.lecsatol();
    assert!(
        proba.app.global::<HibasavAllapot>().get_szoveg().is_empty(),
        "a tájékoztató magától megjelent"
    );
    let (almappa_index, _) = sor(&proba.kezelo, &almappa.to_string_lossy())?;
    kattint_a_sorra(&proba.ablak, &proba.app, almappa_index);
    proba.kezelo.utem(&proba.app);
    assert_eq!(
        proba.app.global::<HibasavAllapot>().get_szoveg().as_str(),
        SZOVEG,
        "választáskor nem jött a tájékoztató"
    );

    let (helyi_index, _) = sor(&proba.kezelo, &helyi.to_string_lossy())?;
    kattint_a_sorra(&proba.ablak, &proba.app, helyi_index);
    proba.kezelo.utem(&proba.app);
    {
        let sav = proba.app.global::<HibasavAllapot>();
        sav.set_ertesites_szoveg(Default::default());
        sav.set_szoveg("látszó hiba".into());
    }
    kattint_a_sorra(&proba.ablak, &proba.app, almappa_index);
    proba.kezelo.utem(&proba.app);
    assert_eq!(
        proba.app.global::<HibasavAllapot>().get_szoveg().as_str(),
        "látszó hiba",
        "a tájékoztató felülírta a hibaüzenetet"
    );
    Ok(())
}

/// A súgó nem ragad be: a sor adata cserélődik a mutató alatt, a buborék frissül, a
/// sor megszűnik, a buborék eltűnik; fanézetben és saját gyűjtemény során nincs súgó (#1261).
#[test]
fn a_sugo_nem_ragad_be_es_csak_lapos_listan_van_1261() -> Result<(), String> {
    let proba = ket_mappa("sugo-ragadas-1261")?;
    let (helyi, almappa) = (proba.helyi.clone(), proba.almappa.clone());
    let kivar = |ms| ProbaOra::megallit().leptet(Duration::from_millis(ms));
    let sor_elem = |ut: &std::path::Path, gyujtemenyben: bool| MappaElem {
        nev: "mappa".into(),
        db: 1,
        fajta: "folder".into(),
        ut: ut.to_string_lossy().into_owned().into(),
        gyujtemenyben,
        ..MappaElem::default()
    };
    let mutat = |proba: &KetMappa| {
        let position = LogicalPosition::new(60.0, proba.app.get_mappafejlec_y() + 33.0);
        proba
            .app
            .window()
            .dispatch_event(WindowEvent::PointerMoved { position });
        slint::platform::update_timers_and_animations();
    };

    // a sorok a valódi listamodellen cserélődik
    let lista = proba.kezelo.oldalsav_lista();
    lista.set_vec(vec![sor_elem(&helyi, false)]);
    mutat(&proba);
    kivar(700);
    let sugo = proba.app.global::<MappaSugoAllapot>();
    assert!(sugo.get_lathato(), "a lapos sor súgója nem jelent meg");
    assert_eq!(sugo.get_szoveg().as_str(), helyi.display().to_string());

    // a sor adata cserélődik a mutató alatt: a buborék az új sor útját mutatja
    lista.set_row_data(0, sor_elem(&almappa, false));
    slint::platform::update_timers_and_animations();
    assert_eq!(
        sugo.get_szoveg().as_str(),
        almappa.display().to_string(),
        "a buborék a régi sor szövegén ragadt"
    );
    kivar(700);
    assert!(sugo.get_lathato(), "a frissült súgó nem jelent meg újra");

    // a sor megszűnik a mutató alatt: a buborék eltűnik
    lista.remove(0);
    slint::platform::update_timers_and_animations();
    assert!(sugo.get_szoveg().is_empty(), "a buborék beragadt");
    kivar(700);
    assert!(!sugo.get_lathato(), "a beragadt buborék látszik");

    // teljes listacsere látszó súgó mellett: a Rust oldal a csere előtt elrejti,
    // a buborék nem ragad be az új sorelemeken (#1261)
    lista.set_vec(vec![sor_elem(&helyi, false)]);
    mutat(&proba);
    kivar(700);
    assert!(sugo.get_lathato(), "a csere előtti súgó nem jelent meg");
    proba.app.set_fa_nezet(true);
    proba
        .kezelo
        .oldalsav_kezelo
        .borrow()
        .szinkronizal(&proba.app);
    assert!(
        sugo.get_szoveg().is_empty(),
        "a listacsere után beragadt a súgó szövege"
    );
    kivar(700);
    assert!(!sugo.get_lathato(), "a listacsere után látszik a súgó");

    // saját gyűjtemény során nincs súgó
    lista.set_vec(vec![sor_elem(&helyi, true)]);
    mutat(&proba);
    kivar(700);
    assert!(
        sugo.get_szoveg().is_empty() && !sugo.get_lathato(),
        "gyűjtemény során is van súgó"
    );

    // fanézetben nincs súgó
    proba.app.set_fa_nezet(true);
    lista.set_vec(vec![sor_elem(&helyi, false)]);
    mutat(&proba);
    kivar(700);
    assert!(
        sugo.get_szoveg().is_empty() && !sugo.get_lathato(),
        "fanézetben is van súgó"
    );
    Ok(())
}

/// A súgó buborékja a PicasaPy képéhez mérve (#1261): a PicasaPy referenciája
/// 197x20 képpont ugyanazzal a szöveggel, teljes téglalap 64-es küszöbbel,
/// háttér és keret külön, keret nélküli ellenpróba.
#[test]
fn a_sugo_buborekja_a_picasapyhez_merheto_1261() -> Result<(), String> {
    use std::io::Write;
    let referencia =
        crate::kepernyokep::picasapy_referencia_fajl("picasapy-mappa-sugo-1261/sugo.png")?;
    let proba = ket_mappa("sugo-kep-1261")?;
    // ugyanaz a szöveg, mint a referencián: a sor elérési útja
    let ut = std::path::Path::new("/tmp/meres-1261/keptar/2024-nyar");
    let lista = proba.kezelo.oldalsav_lista();
    lista.set_vec(vec![MappaElem {
        nev: "2024-nyar".into(),
        db: 1,
        fajta: "folder".into(),
        ut: ut.to_string_lossy().into_owned().into(),
        ..MappaElem::default()
    }]);
    let position = LogicalPosition::new(60.0, proba.app.get_mappafejlec_y() + 33.0);
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::PointerMoved { position });
    slint::platform::update_timers_and_animations();
    ProbaOra::megallit().leptet(Duration::from_millis(700));
    assert!(
        proba.app.global::<MappaSugoAllapot>().get_lathato(),
        "a súgó nem jelent meg a méréshez"
    );
    assert_eq!(
        proba.app.global::<MappaSugoAllapot>().get_szoveg().as_str(),
        "/tmp/meres-1261/keptar/2024-nyar",
        "a buborék szövege nem a referencia szövege"
    );
    let kep = proba.rajz();
    // a krém buborék befoglaló téglalapja; a keret egy képponttal kijjebb áll
    let krem = |p: &Rgb8Pixel| (p.r, p.g, p.b) == (244, 241, 229);
    let mut hatar: Option<(usize, usize, usize, usize)> = None;
    for (index, pixel) in kep.iter().enumerate() {
        if krem(pixel) {
            let (x, y) = (index % SZELES, index / SZELES);
            hatar = Some(match hatar {
                None => (x, y, x, y),
                Some((x0, y0, x1, y1)) => (x0.min(x), y0.min(y), x1.max(x), y1.max(y)),
            });
        }
    }
    let (x0, y0, x1, y1) = hatar.ok_or_else(|| "nincs krém buborék a képen".to_owned())?;
    let (x, y) = (x0.saturating_sub(1), y0.saturating_sub(1));
    let (szel, mag) = (x1 + 2 - x, y1 + 2 - y);
    let mut buborek = image::RgbImage::new(szel as u32, mag as u32);
    for sor_y in 0..mag {
        for sor_x in 0..szel {
            let p = kep[(y + sor_y) * SZELES + x + sor_x];
            buborek.put_pixel(sor_x as u32, sor_y as u32, image::Rgb([p.r, p.g, p.b]));
        }
    }
    let minta = image::open(&referencia)
        .map_err(|hiba| hiba.to_string())?
        .into_rgb8();
    assert_eq!(
        (buborek.width(), buborek.height()),
        (minta.width(), minta.height()),
        "a buborék mérete eltér a referenciától"
    );
    assert_eq!(
        (minta.width(), minta.height()),
        (197, 20),
        "a referencia nem a mért 197x20-as buborék"
    );
    // a háttér és a keret szűk küszöbbel, a szöveg a két rajzoló betűközének fél képpontos
    // eltérése miatt kétirányú, 1 képpontos tűréssel; a szoros szám is kiírva
    let kozel = |x: u32, y: u32| {
        let (a, b) = (buborek.get_pixel(x, y), minta.get_pixel(x, y));
        a.0.iter().zip(&b.0).all(|(u, v)| u.abs_diff(*v) <= 16)
    };
    assert!(kozel(2, 2), "a buborék háttere eltér a referenciától");
    for (x, y) in [(98, 0), (98, 19), (0, 10), (196, 10)] {
        assert!(kozel(x, y), "a buborék kerete eltér itt: {x},{y}");
    }
    let szoros = crate::kepernyokep::kepek_osszevetese(&minta, &buborek, 64)?;
    let (eltero, osszes) = ketiranyu_kepek(&buborek, &minta)?;
    writeln!(
        std::io::stdout(),
        "FELULETHUSEG: mappa-sugo-1261 terulet={x},{y},197x20 kuszob=64 eltero={}/{osszes} ketiranyu-1px={eltero}/{osszes}",
        szoros.eltero_pixel
    )
    .map_err(|hiba| hiba.to_string())?;
    assert!(
        eltero * 100 <= osszes * 2,
        "a súgó eltér: {eltero}/{osszes}"
    );
    // ellenpróba: az útvonal vége nélküli buborék ugyanígy mérve bukik
    let mut csonka = buborek.clone();
    let hatter = *buborek.get_pixel(2, 2);
    for (x, y) in (150..196).flat_map(|x| (1..19).map(move |y| (x, y))) {
        csonka.put_pixel(x, y, hatter);
    }
    let (eltero, _) = ketiranyu_kepek(&csonka, &minta)?;
    assert!(
        eltero * 100 > osszes * 2,
        "a csonka szöveg is átment: {eltero}"
    );
    Ok(())
}
