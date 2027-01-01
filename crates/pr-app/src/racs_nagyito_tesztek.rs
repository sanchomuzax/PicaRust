use super::racs_tesztek::Proba;
use crate::felulet_generalt::{KeresoAllapot, RacsNagyitoAllapot};
use crate::HelyiMenuAllapot;
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition};
use std::time::{Duration, Instant};
const KAPCSOLO: (f32, f32) = (578.5, 606.0);
/// A lencse megjelenésének és eltűnésének ideje, ahogy a PicasaPy.
const MEGJELENES: Duration = Duration::from_millis(120);
const ELTUNES: Duration = Duration::from_millis(360);
fn aktiv(proba: &Proba) -> bool {
    proba.app.global::<RacsNagyitoAllapot>().get_aktiv()
}
fn lathato(proba: &Proba) -> bool {
    proba.app.global::<RacsNagyitoAllapot>().get_lathato()
}
fn mutatott_id(proba: &Proba) -> i32 {
    proba.app.global::<RacsNagyitoAllapot>().get_mutatott_id()
}
fn kep_id(proba: &Proba) -> i32 {
    proba.app.global::<RacsNagyitoAllapot>().get_kep_id()
}
fn rajzolt(proba: &Proba) -> (Vec<slint::Rgb8Pixel>, usize) {
    let (szel, magas) = (
        proba.ablak.size().width as usize,
        proba.ablak.size().height as usize,
    );
    let mut puffer = vec![slint::Rgb8Pixel::default(); szel * magas];
    proba.ablak.request_redraw();
    proba.ablak.draw_if_needed(|rajzolo| {
        rajzolo.render(&mut puffer, szel);
    });
    (puffer, szel)
}
fn utemez(proba: &mut Proba) {
    slint::platform::update_timers_and_animations();
    proba.kezelo.utem(&proba.app);
    std::thread::sleep(Duration::from_millis(10));
}
fn mozgat(proba: &Proba, hely: (f32, f32)) {
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::PointerMoved {
            position: LogicalPosition::new(hely.0, hely.1),
        });
}
fn elenged(proba: &mut Proba, hely: (f32, f32)) {
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::PointerReleased {
            position: LogicalPosition::new(hely.0, hely.1),
            button: PointerEventButton::Left,
        });
    proba.kezelo.utem(&proba.app);
}
fn huzas(proba: &mut Proba, honnan: (f32, f32), hova: (f32, f32), vege: bool) {
    mozgat(proba, honnan);
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::PointerPressed {
            position: LogicalPosition::new(honnan.0, honnan.1),
            button: PointerEventButton::Left,
        });
    mozgat(proba, hova);
    proba.kezelo.utem(&proba.app);
    if vege {
        elenged(proba, hova);
    }
}
/// Az áttűnés két időkorlátja, terhelt gépen is igaz alakban: `meg_folyt` idő múlva a lencse
/// még biztosan áttetsző volt, `kesz` idő múlva pedig már a célértéken állt.
struct Attunes {
    meg_folyt: Duration,
    kesz: Duration,
}
/// Végigviszi az áttűnést a célértékig. Valódi időt mér, mert az ütemek hossza a gép
/// terhelésétől függ. A `kezdet` az áttűnést indító esemény előtti pillanat.
fn attunes(proba: &mut Proba, kezdet: Instant, cel: f32) -> Result<Attunes, String> {
    utemez(proba);
    let elindult = Instant::now();
    let mut elozo = Duration::ZERO;
    let mut meg_folyt = None;
    let mut leghosszabb_utem = Duration::ZERO;
    while kezdet.elapsed() < Duration::from_secs(20) {
        let utem_elott = elindult.elapsed();
        utemez(proba);
        leghosszabb_utem = leghosszabb_utem.max(elindult.elapsed() - utem_elott);
        let ertek = proba
            .app
            .global::<RacsNagyitoAllapot>()
            .get_lencse_atlatszatlansag();
        if ertek > 0.0 && ertek < 1.0 {
            // az érték egy ütemet késhet, ezért az előző ütem kezdete a biztos korlát
            meg_folyt = Some(elozo);
        }
        if (ertek - cel).abs() < f32::EPSILON {
            // egy hosszabb akadás átlépheti a köztes állapotot, rövid ütemek mellett látszania kell
            if meg_folyt.is_none() && leghosszabb_utem < MEGJELENES / 3 {
                return Err("a lencse átlátszatlansága ugrott, nem áttűnt".to_string());
            }
            return Ok(Attunes {
                meg_folyt: meg_folyt.unwrap_or_default(),
                kesz: kezdet.elapsed(),
            });
        }
        elozo = utem_elott;
    }
    Err(format!("a lencse áttűnése nem ért véget, cél: {cel}"))
}
/// A próba ideiglenes fájljai hibánál is eltűnnek.
struct Takaritas(Vec<std::path::PathBuf>);
impl Drop for Takaritas {
    fn drop(&mut self) {
        for ut in &self.0 {
            let _ = std::fs::remove_file(ut);
        }
    }
}
#[test]
fn a_nagyito_kapcsoloja_es_huzasa_mukodik() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    let kep_ut =
        std::env::temp_dir().join(format!("picarust-1015-elso-{}.png", std::process::id()));
    let _takaritas = Takaritas(vec![kep_ut.clone()]);
    image::RgbImage::from_fn(300, 200, |x, y| image::Rgb([x as u8, y as u8, 7]))
        .save(&kep_ut)
        .map_err(|hiba| hiba.to_string())?;
    {
        let mut allapot = proba.kezelo.allapot.borrow_mut();
        allapot.fotok[1].ut = kep_ut.clone();
        allapot.fotok[1].meret = std::fs::metadata(&kep_ut).map_or(0, |m| m.len());
        allapot.fotok[1].mtime_ns = 1;
    }
    if aktiv(&proba) {
        return Err("a nagyító induláskor be van kapcsolva".to_string());
    }
    // a kapcsoló a csúszka bal oldalán áll, rámutatás után buboréksúgóval, ahogy a PicasaPy
    mozgat(&proba, KAPCSOLO);
    for _ in 0..70 {
        utemez(&mut proba);
    }
    let (kep, szel) = rajzolt(&proba);
    let vilagos = kep
        .iter()
        .enumerate()
        .filter(|(i, p)| {
            let (x, y) = (i % szel, i / szel);
            (300..680).contains(&x)
                && (530..605).contains(&y)
                && (240..=248).contains(&p.r)
                && (237..=245).contains(&p.g)
                && (225..=233).contains(&p.b)
        })
        .count();
    if vilagos < 200 {
        return Err("a kapcsoló fölött nem jelent meg a buboréksúgó".to_string());
    }
    let sugo = proba.app.global::<RacsNagyitoAllapot>().get_latott_sugo();
    if sugo != "Ide kattintva és az egérmutatót a fotókra húzva kinagyíthatja a részleteket"
    {
        return Err(format!("a buboréksúgó szövege nem a PicasaPy-é: {sugo:?}"));
    }
    if (proba.app.get_nezo_nagyitas_x() - 598.0).abs() > 1.0 {
        return Err("a csúszka helye nem a várt helyen van az 1000-es ablakban".to_string());
    }
    proba.kattint(KAPCSOLO.0, KAPCSOLO.1, &[]);
    if !aktiv(&proba) {
        return Err("a kapcsolóra kattintás nem kapcsolta be a nagyító módot".to_string());
    }
    proba.ablak.set_size(slint::PhysicalSize::new(800, 680));
    proba.kezelo.utem(&proba.app);
    if (proba.app.get_nezo_nagyitas_x() - 398.0).abs() > 1.0 {
        return Err("a csúszka helye nem követte az ablakméretet".to_string());
    }
    proba.kattint(378.5, KAPCSOLO.1, &[]);
    if aktiv(&proba) {
        return Err("a kapcsoló nem a csúszka bal oldalán áll a 800-as ablakban".to_string());
    }
    proba.ablak.set_size(slint::PhysicalSize::new(1000, 680));
    proba.kezelo.utem(&proba.app);
    proba.kattint(KAPCSOLO.0, KAPCSOLO.1, &[]);
    if !aktiv(&proba) {
        return Err("a kapcsoló nem kapcsolt vissza az 1000-es ablakban".to_string());
    }
    let elso = proba.cella_kozepe(0)?;
    let masodik = proba.cella_kozepe(1)?;
    let kezdet = Instant::now();
    slint::platform::update_timers_and_animations();
    huzas(&mut proba, elso, masodik, false);
    if !lathato(&proba) || mutatott_id(&proba) != 1 {
        return Err(format!(
            "húzás közben a lencse nem a kurzor alatti képet mutatja: látható {}, kép {}",
            lathato(&proba),
            mutatott_id(&proba)
        ));
    }
    if !proba.kijelolt().is_empty() {
        return Err("a nagyító húzása kijelölést változtatott".to_string());
    }
    let megjelenes = attunes(&mut proba, kezdet, 1.0)?;
    if megjelenes.kesz < MEGJELENES || megjelenes.meg_folyt > MEGJELENES {
        return Err(format!(
            "a lencse nem 120 ms alatt jelent meg: {:?} után még áttetsző, {:?} után kész",
            megjelenes.meg_folyt, megjelenes.kesz
        ));
    }
    let nagyito = proba.app.global::<RacsNagyitoAllapot>();
    let kozep = (
        272.0 + nagyito.get_lencse_x() + 51.5,
        90.0 + nagyito.get_lencse_y() + 51.5,
    );
    if nagyito.get_lencse_atlatszatlansag() < 1.0
        || (kozep.0 - masodik.0).abs() > 1.0
        || (kozep.1 - masodik.1).abs() > 1.0
        || nagyito.get_lencse_y() < nagyito.get_csoport_teteje() - 1.0
        || nagyito.get_lencse_y() + 103.0 > nagyito.get_csoport_alja() + 1.0
    {
        return Err(format!(
            "a lencse közepe nem a kurzor mellett áll: {kozep:?}, kurzor {masodik:?}"
        ));
    }
    let jobb = proba.app.get_racs_szelesseg() - 103.0; // a lencse jobb széle a rács jobb széle
    for (hely, jo) in [((300.0, masodik.1), 0.0), ((970.0, masodik.1), jobb)] {
        mozgat(&proba, hely);
        let _ = rajzolt(&proba);
        let lencse_x = proba.app.global::<RacsNagyitoAllapot>().get_lencse_x();
        if (lencse_x - jo).abs() > 1.0 {
            return Err(format!(
                "a lencse nem szorul a rács széléhez vízszintesen: {lencse_x}, várt {jo}"
            ));
        }
    }
    mozgat(&proba, (masodik.0, elso.1 - 70.0));
    let _ = rajzolt(&proba);
    let nagyito = proba.app.global::<RacsNagyitoAllapot>();
    if (nagyito.get_lencse_y() - nagyito.get_csoport_teteje()).abs() > 1.0 {
        return Err("a lencse nem szorul a csoport tetejéhez".to_string());
    }
    mozgat(&proba, (masodik.0, 79.0 + nagyito.get_csoport_alja()));
    let _ = rajzolt(&proba);
    let nagyito = proba.app.global::<RacsNagyitoAllapot>();
    if (nagyito.get_lencse_y() + 103.0 - nagyito.get_csoport_alja()).abs() > 1.0 {
        return Err(format!(
            "a lencse nem szorul a csoport aljához: {}, várt {}",
            nagyito.get_lencse_y() + 103.0,
            nagyito.get_csoport_alja()
        ));
    }
    mozgat(&proba, masodik);
    for _ in 0..300 {
        utemez(&mut proba);
        if kep_id(&proba) == 1 {
            break;
        }
    }
    if kep_id(&proba) != 1 {
        return Err("elengedés előtt nem érkezett meg a kivágat".to_string());
    }
    let kezdet = Instant::now();
    slint::platform::update_timers_and_animations();
    elenged(&mut proba, masodik);
    if lathato(&proba) || mutatott_id(&proba) != 1 || kep_id(&proba) != -1 {
        return Err("elengedéskor a kivágat nem tűnt el azonnal".to_string());
    }
    let eltunes = attunes(&mut proba, kezdet, 0.0)?;
    if eltunes.kesz < ELTUNES || eltunes.meg_folyt > ELTUNES {
        return Err(format!(
            "a lencse nem 360 ms alatt tűnt el: {:?} után még áttetsző, {:?} után kész",
            eltunes.meg_folyt, eltunes.kesz
        ));
    }
    proba.kezelo.utem(&proba.app);
    if !proba.kijelolt().is_empty() {
        return Err("elengedés után kijelölés maradt a nagyító húzása után".to_string());
    }
    proba.kattint(elso.0, elso.1, &[]);
    proba.kattint(elso.0, elso.1, &[]);
    proba.kezelo.utem(&proba.app);
    if !proba.kijelolt().is_empty() || lathato(&proba) || proba.app.get_nezo_nyitva() {
        return Err(
            "bekapcsolt nagyító mellett a kattintás kijelölt, lencse maradt vagy néző nyílt"
                .to_string(),
        );
    }
    huzas(&mut proba, elso, (elso.0, 560.0), false);
    if lathato(&proba)
        || kep_id(&proba) != -1
        || proba.app.global::<RacsNagyitoAllapot>().get_lencse_y() < 250.0
    {
        return Err(
            "érvénytelen helyen a lencse nem követte a kurzort halványulás közben".to_string(),
        );
    }
    elenged(&mut proba, (elso.0, 560.0));
    proba.kattint(KAPCSOLO.0, KAPCSOLO.1, &[]);
    if aktiv(&proba) || lathato(&proba) || mutatott_id(&proba) != -1 || kep_id(&proba) != -1 {
        return Err("kikapcsoláskor a nagyító állapota nem törlődött".to_string());
    }
    proba.app.set_nezo_nyitva(true);
    proba.kezelo.utem(&proba.app);
    proba.kattint(KAPCSOLO.0, KAPCSOLO.1, &[]);
    proba.kezelo.utem(&proba.app);
    if aktiv(&proba) {
        return Err("nézőben is elérhető a nagyító kapcsolója".to_string());
    }
    proba.app.set_nezo_nyitva(false);
    proba.kezelo.utem(&proba.app);
    proba.kattint(KAPCSOLO.0, KAPCSOLO.1, &[]);
    let ablak = proba.app.window();
    let hely = LogicalPosition::new(elso.0, elso.1);
    // a jobb gombos húzás felengedése menüt nyit, ezért Esc zárja, különben a
    // nyitott menü rétege nyelné el a következő jobb kattintást
    ablak.dispatch_event(WindowEvent::PointerMoved { position: hely });
    ablak.dispatch_event(WindowEvent::PointerPressed {
        position: hely,
        button: PointerEventButton::Right,
    });
    mozgat(&proba, masodik);
    proba.kezelo.utem(&proba.app);
    if lathato(&proba) {
        return Err("jobb gombos húzás is elindította a lencsét".to_string());
    }
    ablak.dispatch_event(WindowEvent::PointerReleased {
        position: LogicalPosition::new(masodik.0, masodik.1),
        button: PointerEventButton::Right,
    });
    ablak.dispatch_event(WindowEvent::KeyPressed {
        text: slint::platform::Key::Escape.into(),
    });
    ablak.dispatch_event(WindowEvent::KeyReleased {
        text: slint::platform::Key::Escape.into(),
    });
    proba.kezelo.utem(&proba.app);
    ablak.dispatch_event(WindowEvent::PointerMoved { position: hely });
    ablak.dispatch_event(WindowEvent::PointerPressed {
        position: hely,
        button: PointerEventButton::Right,
    });
    ablak.dispatch_event(WindowEvent::PointerReleased {
        position: hely,
        button: PointerEventButton::Right,
    });
    proba.kezelo.utem(&proba.app);
    if proba.app.global::<HelyiMenuAllapot>().get_kattintott() != 0 {
        return Err("jobb gomb bekapcsolt nagyító mellett nem kérte a kép menüjét".to_string());
    }
    Ok(())
}
#[test]
fn a_nagyito_szurt_racsban_is_a_kep_csoportjahoz_igazodik() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    let talalatok = [std::path::PathBuf::from("album/5.jpg")]
        .into_iter()
        .collect();
    proba.kezelo.allapot.borrow_mut().szurd(Some(talalatok));
    proba.kezelo.modell.ujraepit();
    proba.kattint(KAPCSOLO.0, KAPCSOLO.1, &[]);
    let hely = proba.cella_kozepe(0)?;
    huzas(&mut proba, hely, hely, false);
    let nagyito = proba.app.global::<RacsNagyitoAllapot>();
    if !lathato(&proba)
        || mutatott_id(&proba) != 5
        || nagyito.get_csoport_alja() < nagyito.get_csoport_teteje() + 100.0
        || nagyito.get_lencse_y() < nagyito.get_csoport_teteje() - 1.0
        || nagyito.get_lencse_y() + 103.0 > nagyito.get_csoport_alja() + 1.0
    {
        return Err(format!("szűrt rácsban a lencse nem a kép csoport határán belül marad: kép {}, csoport {}..{}, lencse {}",
            mutatott_id(&proba), nagyito.get_csoport_teteje(), nagyito.get_csoport_alja(),
            nagyito.get_lencse_y()));
    }
    Ok(())
}
#[test]
fn a_nagyito_kereses_kozben_a_kompakt_fejlechez_igazodik() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    let elso = proba.cella_kozepe(0)?;
    // a várt határ a sorokból számol, nem a kész értékből:
    // kompakt fejléc 24 képpont, utána képsorok térköz nélkül
    let (kepsorok, sor_magassag) = {
        let allapot = proba.kezelo.allapot.borrow();
        let mut db = 0_usize;
        for sor in &allapot.sorok {
            match sor {
                crate::elrendezes::SorTipus::Kepek { .. } => db += 1,
                crate::elrendezes::SorTipus::Fejlec { .. } if db > 0 => break,
                crate::elrendezes::SorTipus::Fejlec { .. } => {}
            }
        }
        (db, allapot.sor_magassag())
    };
    proba.kattint(KAPCSOLO.0, KAPCSOLO.1, &[]);
    proba
        .kezelo
        .allapot
        .borrow_mut()
        .szoveges_kereses_beallit(true);
    proba
        .app
        .global::<KeresoAllapot>()
        .set_szoveges_kereses(true);
    proba.kezelo.modell.ujraepit();
    let hely = (elso.0, elso.1 - 111.0);
    huzas(&mut proba, hely, hely, false);
    let nagyito = proba.app.global::<RacsNagyitoAllapot>();
    let vart_alja = 24.0 + kepsorok as f32 * sor_magassag;
    if !lathato(&proba)
        || mutatott_id(&proba) != 0
        || (nagyito.get_csoport_teteje() - 24.0).abs() > 1.0
        || (nagyito.get_csoport_alja() - vart_alja).abs() > 1.0
    {
        return Err(format!("keresés közben a csoport határa nem a kompakt fejlécből számol: {}..{}, várt 24..{vart_alja}",
            nagyito.get_csoport_teteje(), nagyito.get_csoport_alja()));
    }
    Ok(())
}
#[test]
fn a_nagyito_huzasa_sorok_kozott_is_megy() -> Result<(), String> {
    let mut proba = Proba::hosszu_mappa()?;
    proba.kattint(KAPCSOLO.0, KAPCSOLO.1, &[]);
    if !aktiv(&proba) {
        return Err("a kapcsoló nem kapcsolta be a nagyító módot".to_string());
    }
    let elso = proba.cella_kozepe(0)?;
    // a cella_kozepe a sorához görget, ezért a következő sort a modellből vesszük
    let (cel_index, sor_magassag) = {
        let allapot = proba.kezelo.allapot.borrow();
        let mut kepsorok = allapot.sorok.iter().filter_map(|sor| match sor {
            crate::elrendezes::SorTipus::Kepek { elso, .. } => Some(*elso),
            crate::elrendezes::SorTipus::Fejlec { .. } => None,
        });
        kepsorok.next();
        (
            kepsorok
                .next()
                .ok_or_else(|| "nincs következő sor a próbában".to_string())?,
            allapot.sor_magassag(),
        )
    };
    let alatta = (elso.0, elso.1 + sor_magassag);
    let kep_ut = std::env::temp_dir().join(format!("picarust-1015-sor-{}.png", std::process::id()));
    let _takaritas = Takaritas(vec![kep_ut.clone()]);
    image::RgbImage::from_fn(200, 200, |_, _| image::Rgb([10, 200, 30]))
        .save(&kep_ut)
        .map_err(|hiba| hiba.to_string())?;
    {
        let mut allapot = proba.kezelo.allapot.borrow_mut();
        allapot.fotok[cel_index].ut = kep_ut;
        allapot.fotok[cel_index].mtime_ns = 1;
    }
    huzas(&mut proba, elso, alatta, false);
    if !lathato(&proba) || mutatott_id(&proba) != cel_index as i32 {
        return Err(format!(
            "a sor határa után a lencse nem a következő sor képét mutatja: látható {}, kép {}",
            lathato(&proba),
            mutatott_id(&proba)
        ));
    }
    if !proba.kijelolt().is_empty() {
        return Err("a sorok közti nagyító húzás kijelölést változtatott".to_string());
    }
    let mut kozep = None;
    for _ in 0..300 {
        utemez(&mut proba);
        if kep_id(&proba) == cel_index as i32 {
            let kep = proba.app.global::<RacsNagyitoAllapot>().get_kep();
            if let Some(puffer) = kep.to_rgba8() {
                let pont = puffer.as_slice()[(80 * 161 + 80) as usize];
                kozep = Some((pont.r, pont.g, pont.b));
                break;
            }
        }
    }
    if !matches!(kozep, Some((r, g, b)) if r < 60 && g > 150 && b < 90) {
        return Err(format!(
            "a következő sor képe nem került a lencsébe: {kozep:?}"
        ));
    }
    Ok(())
}
#[test]
fn kikapcsolt_nagyitonal_nincs_lencse() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    let elso = proba.cella_kozepe(0)?;
    let masodik = proba.cella_kozepe(1)?;
    huzas(&mut proba, elso, masodik, false);
    if lathato(&proba) {
        return Err("kikapcsolt nagyító mellett húzás közben is megjelent a lencse".to_string());
    }
    elenged(&mut proba, masodik);
    if lathato(&proba) {
        return Err("kikapcsolt nagyító mellett is megjelent a lencse".to_string());
    }
    let mut kijelolt = proba.kijelolt();
    kijelolt.sort_unstable();
    if kijelolt != [0, 1] {
        return Err(format!(
            "kikapcsolt nagyító mellett a kijelölés nem a két kép: {kijelolt:?}"
        ));
    }
    Ok(())
}
#[test]
fn a_lencseben_valodi_kep_jelenik_meg() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    let alap = std::env::temp_dir().join(format!("picarust-1015-{}", std::process::id()));
    let kep_ut = alap.with_extension("png");
    let hibas_ut = alap.with_extension("jpg");
    let video_ut = alap.with_extension("mp4");
    let nagy_ut = alap.with_extension("jpeg");
    let _takaritas = Takaritas(vec![
        kep_ut.clone(),
        hibas_ut.clone(),
        video_ut.clone(),
        nagy_ut.clone(),
    ]);
    image::RgbImage::from_fn(200, 300, |x, y| image::Rgb([x as u8, y as u8, 7]))
        .save(&kep_ut)
        .map_err(|hiba| hiba.to_string())?;
    std::fs::write(&hibas_ut, b"nem kep").map_err(|hiba| hiba.to_string())?;
    std::fs::copy(&kep_ut, &video_ut).map_err(|hiba| hiba.to_string())?;
    image::RgbImage::from_fn(2400, 1600, |x, _| {
        let ertek = if (x / 8) % 2 == 0 { 0 } else { 255 };
        image::Rgb([ertek, ertek, ertek])
    })
    .save(&nagy_ut)
    .map_err(|hiba| hiba.to_string())?;
    {
        let mut allapot = proba.kezelo.allapot.borrow_mut();
        for (index, ut) in [&kep_ut, &hibas_ut, &video_ut, &nagy_ut]
            .into_iter()
            .enumerate()
        {
            allapot.fotok[index].ut = ut.clone();
            allapot.fotok[index].meret = std::fs::metadata(ut).map_or(0, |m| m.len());
            allapot.fotok[index].mtime_ns = index as i128 + 1;
        }
    }
    proba.kattint(KAPCSOLO.0, KAPCSOLO.1, &[]);
    let elso = proba.cella_kozepe(0)?;
    huzas(&mut proba, elso, elso, false);
    elenged(&mut proba, elso);
    for _ in 0..300 {
        utemez(&mut proba);
        if lathato(&proba) || kep_id(&proba) != -1 {
            return Err("elengedés után késve érkező kivágat jelent meg".to_string());
        }
    }
    let haromnegyed = (elso.0 + 36.0, elso.1);
    huzas(&mut proba, haromnegyed, haromnegyed, false);
    let mut kozep = None;
    for _ in 0..300 {
        utemez(&mut proba);
        if kep_id(&proba) == 0 {
            let kep = proba.app.global::<RacsNagyitoAllapot>().get_kep();
            if kep.size().width != 161 || kep.size().height != 161 {
                return Err("a célrajz nem 161x161".to_string());
            }
            if let Some(puffer) = kep.to_rgba8() {
                let pont = puffer.as_slice()[(80 * 161 + 80) as usize];
                if puffer.as_slice()[0].a != 255
                    || puffer.as_slice()[(80 * 161 + 160) as usize].a != 0
                {
                    return Err("a lencse négyzet képe nem tömör".to_string());
                }
                kozep = Some((pont.r, pont.g));
                break;
            }
        }
    }
    let cella_szel = crate::elrendezes::cella_kiosztott_szelesseg(
        proba.app.get_racs_szelesseg(),
        proba.app.get_cella_meret(),
    );
    let vart_r = (((cella_szel / 2.0 + 36.0) / cella_szel * 200.0).round() as i32).clamp(32, 167);
    if !matches!(kozep, Some((r, g)) if (vart_r - 4..=vart_r + 4).contains(&i32::from(r))
        && (147..=153).contains(&g))
    {
        return Err(format!(
            "a lencse közepe nem a kurzor alatti helyet mutatja: {kozep:?}, kép {}",
            kep_id(&proba)
        ));
    }
    elenged(&mut proba, haromnegyed);
    if kep_id(&proba) != -1 {
        return Err("elengedéskor a kép tartalma nem tűnt el azonnal".to_string());
    }
    image::RgbImage::from_fn(200, 300, |_, _| image::Rgb([0, 0, 200]))
        .save(&kep_ut)
        .map_err(|hiba| hiba.to_string())?;
    huzas(&mut proba, elso, elso, false);
    let mut megerkezett = false;
    for _ in 0..300 {
        utemez(&mut proba);
        if kep_id(&proba) == 0 {
            let kep = proba.app.global::<RacsNagyitoAllapot>().get_kep();
            if let Some(puffer) = kep.to_rgba8() {
                if puffer.as_slice()[(80 * 161 + 80) as usize].b > 150
                    && proba
                        .app
                        .global::<RacsNagyitoAllapot>()
                        .get_lencse_atlatszatlansag()
                        >= 1.0
                {
                    megerkezett = true;
                    break;
                }
            }
        }
    }
    if !megerkezett {
        return Err("elengedés után nem dekódolt újra, a régi kép maradt memóriában".to_string());
    }
    let (kep, szel) = rajzolt(&proba);
    let nagyito = proba.app.global::<RacsNagyitoAllapot>();
    let (x, y) = (
        (272.0 + nagyito.get_lencse_x() + 51.0) as usize,
        (90.0 + nagyito.get_lencse_y() + 51.0) as usize,
    );
    let pont = &kep[y * szel + x];
    if pont.b < 120 || pont.r > 60 || pont.g > 60 {
        return Err("a lencse képe nem rajzolódott ki a felületen".to_string());
    }
    mozgat(&proba, (elso.0, 560.0));
    proba.kezelo.utem(&proba.app);
    if lathato(&proba) || kep_id(&proba) != -1 {
        return Err("érvénytelen helyen a régi kivágat a lencsében maradt".to_string());
    }
    elenged(&mut proba, (elso.0, 560.0));
    let masodik = proba.cella_kozepe(1)?;
    huzas(&mut proba, masodik, masodik, false);
    for _ in 0..50 {
        utemez(&mut proba);
    }
    if !lathato(&proba) || mutatott_id(&proba) != 1 || kep_id(&proba) != -1 {
        return Err("nem dekódolható képnél kivágat érkezett vagy lencse sincs".to_string());
    }
    mozgat(&proba, (masodik.0 + 20.0, masodik.1));
    for _ in 0..30 {
        utemez(&mut proba);
    }
    if kep_id(&proba) != -1 || !lathato(&proba) {
        return Err("nem dekódolható képnél mozgás után kivágat érkezett".to_string());
    }
    std::fs::copy(&nagy_ut, &hibas_ut).map_err(|hiba| hiba.to_string())?;
    mozgat(&proba, (masodik.0 + 30.0, masodik.1));
    for _ in 0..200 {
        utemez(&mut proba);
    }
    if kep_id(&proba) != -1 {
        return Err("a hibásnak jelölt képet mozgásnál újra dekódolta".to_string());
    }
    elenged(&mut proba, masodik);
    let harmadik = proba.cella_kozepe(2)?;
    huzas(&mut proba, harmadik, harmadik, false);
    for _ in 0..30 {
        utemez(&mut proba);
    }
    if !lathato(&proba) || mutatott_id(&proba) != 2 || kep_id(&proba) != -1 {
        return Err("videónál kivágat érkezett vagy lencse sincs".to_string());
    }
    elenged(&mut proba, harmadik);
    let negyedik = proba.cella_kozepe(3)?;
    huzas(&mut proba, negyedik, negyedik, false);
    let mut savok = None;
    for _ in 0..300 {
        utemez(&mut proba);
        if kep_id(&proba) == 3 {
            let kep = proba.app.global::<RacsNagyitoAllapot>().get_kep();
            if let Some(puffer) = kep.to_rgba8() {
                let sor = &puffer.as_slice()[(80 * 161) as usize..];
                savok = Some((sor[84].r, sor[92].r));
                break;
            }
        }
    }
    if !matches!(savok, Some((sotet, vilagos)) if sotet < 55 && vilagos > 200) {
        return Err(format!(
            "a nagy JPEG kivágat nem teljes felbontású képből készült: {savok:?}"
        ));
    }
    Ok(())
}
#[test]
fn a_huzas_masik_csoportba_atmenve_eltunteti_a_lencset() -> Result<(), String> {
    let mut proba = Proba::ket_mappas()?;
    proba.kattint(KAPCSOLO.0, KAPCSOLO.1, &[]);
    let elso = proba.cella_kozepe(0)?;
    huzas(&mut proba, elso, elso, false);
    if !lathato(&proba) || mutatott_id(&proba) != 0 {
        return Err("lenyomáskor nem látszik a lencse az első csoportban".to_string());
    }
    for _ in 0..100 {
        utemez(&mut proba);
        if proba
            .app
            .global::<RacsNagyitoAllapot>()
            .get_lencse_atlatszatlansag()
            > 0.0
        {
            break;
        }
    }
    if proba
        .app
        .global::<RacsNagyitoAllapot>()
        .get_lencse_atlatszatlansag()
        <= 0.0
    {
        return Err("a lencse átlátszatlansága nem emelkedett meg húzás közben".to_string());
    }
    let masodik_mappa = proba.cella_kozepe(6)?;
    mozgat(&proba, masodik_mappa);
    proba.kezelo.utem(&proba.app);
    for _ in 0..200 {
        utemez(&mut proba);
        if proba
            .app
            .global::<RacsNagyitoAllapot>()
            .get_lencse_atlatszatlansag()
            <= 0.0
        {
            break;
        }
    }
    if lathato(&proba)
        || proba
            .app
            .global::<RacsNagyitoAllapot>()
            .get_lencse_atlatszatlansag()
            > 0.0
    {
        return Err("másik csoportba húzva is látszik a lencse".to_string());
    }
    Ok(())
}

/// A lassan odahúzott lencse képe az adott kurzorhely mérce-képe.
fn huzott_kep(proba: &mut Proba, hely: (f32, f32)) -> Result<Vec<u8>, String> {
    huzas(proba, hely, hely, false);
    for _ in 0..50 {
        utemez(proba);
    }
    let kep = lencse_kepe(proba)?;
    elenged(proba, hely);
    Ok(kep)
}

fn lencse_kepe(proba: &Proba) -> Result<Vec<u8>, String> {
    if kep_id(proba) != 1 {
        return Err("a kivágat nem érkezett meg".to_string());
    }
    let kep = proba.app.global::<RacsNagyitoAllapot>().get_kep();
    let puffer = kep.to_rgba8().ok_or("a lencse képe nem olvasható")?;
    Ok(puffer.as_bytes().to_vec())
}

#[test]
fn gyors_huzas_utan_a_lencse_a_legutolso_kurzorhely_reszletet_mutatja() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    let kep_ut =
        std::env::temp_dir().join(format!("picarust-1015-gyors-{}.png", std::process::id()));
    let _takaritas = Takaritas(vec![kep_ut.clone()]);
    image::RgbImage::from_fn(300, 200, |x, y| image::Rgb([x as u8, y as u8, 7]))
        .save(&kep_ut)
        .map_err(|hiba| hiba.to_string())?;
    {
        let mut allapot = proba.kezelo.allapot.borrow_mut();
        allapot.fotok[1].meret = std::fs::metadata(&kep_ut).map_or(0, |m| m.len());
        allapot.fotok[1].ut = kep_ut.clone();
        allapot.fotok[1].mtime_ns = 1;
    }
    proba.kattint(KAPCSOLO.0, KAPCSOLO.1, &[]);
    let kozep = proba.cella_kozepe(1)?;
    let elso = (kozep.0 - 60.0, kozep.1 - 30.0);
    let utolso = (kozep.0 + 50.0, kozep.1 + 40.0);
    let merce = huzott_kep(&mut proba, utolso)?;
    if huzott_kep(&mut proba, elso)? == merce {
        return Err("a két kurzorhely ugyanazt a részletet adja, a próba nem mér".to_string());
    }
    // gyors húzás ugyanazon a képen: a mozdulatok között nincs várakozás
    huzas(&mut proba, elso, elso, false);
    for hely in [kozep, utolso, elso, kozep, utolso] {
        mozgat(&proba, hely);
    }
    for _ in 0..80 {
        utemez(&mut proba);
    }
    let kapott = lencse_kepe(&proba)?;
    elenged(&mut proba, utolso);
    if kapott != merce {
        return Err("a lencse nem a legutolsó kurzorhely részletét mutatja".to_string());
    }
    Ok(())
}
