//! A rács és az oldalsáv vizuális és navigációs 1115-ös próbái:
//! mappacím színe (#2043), mappapanel és albumok kijelölési színei (#384),
//! szerkesztett sarokjel színe és állapota (test_qml_edits_mark),
//! valamint a nyílbillentyűs lépkedés öt esete (`test_qml_navigation.py`).

use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use slint::platform::{Key, WindowEvent};
use slint::{
    ComponentHandle, Image, LogicalPosition, Model, ModelRc, PhysicalSize, Rgb8Pixel,
    SharedPixelBuffer, VecModel,
};

use super::*;
use crate::elrendezes;
use crate::felulet::racs_tesztek::Proba;
use crate::felulet_generalt::KeptalcaAllapot;
use crate::munkasok::{Foto, Mappa};
use crate::ures_allapot::tesztek::probaablak;
use crate::{AlbumElem, MappaElem, MenuAllapot};

fn egyszinu_rgb(szel: u32, mag: u32, rgb: [u8; 3]) -> Image {
    let mut puffer = SharedPixelBuffer::<Rgb8Pixel>::new(szel, mag);
    puffer.make_mut_slice().fill(Rgb8Pixel {
        r: rgb[0],
        g: rgb[1],
        b: rgb[2],
    });
    Image::from_rgb8(puffer)
}

#[test]
fn a_mappacim_szine_az_eredeti_barna_nem_a_tinta_2043_1115() -> Result<(), String> {
    let (ablak, app) = probaablak()?;
    ablak.set_size(PhysicalSize::new(ABLAK_SZEL as u32, 680));
    let munkak = Arc::new(Sorban::uj());
    let mut allapot = Allapot::uj(4, munkak);
    allapot.hozzaad(
        Mappa {
            ut: PathBuf::from("album"),
            nev: "MMMMM".to_owned(),
            fotok: vec![Foto {
                ut: PathBuf::from("album/a.jpg"),
                meret: 1,
                mtime_ns: 0,
            }],
        },
        1,
    );
    let modell = Rc::new(RacsModell::uj(Rc::new(RefCell::new(allapot))));
    let fejlec = modell.row_data(0).ok_or("nincs fejlécsor")?;
    let kepsor = modell.row_data(1).ok_or("nincs képsor")?;
    sorokat_ad(&app, &fejlec, &kepsor, (120, 90), false);

    let kep = rajz(&ablak, 680);
    let racs_y = (app.global::<MenuAllapot>().get_magassag() + 35.0).round() as usize;
    // A `RacsFejlec` `nev` szövege `x = 272 + 43..400`, `y = racs_y + 10..60`, eredeti színe #634b45.
    let mut van_barna = 0_usize;
    let mut van_tinta = 0_usize;
    for y in (racs_y + 10)..(racs_y + 60) {
        for x in 295..450 {
            let p = szin(&kep, x, y);
            if kulonbseg(p, [0x63, 0x4b, 0x45]) <= 18 {
                van_barna += 1;
            }
            if kulonbseg(p, [0x1c, 0x1b, 0x19]) <= 10 {
                van_tinta += 1;
            }
        }
    }
    assert!(
        van_barna > 20,
        "a mappacím eredeti #634b45 barna képpontjai hiányoznak ({van_barna})"
    );
    assert_eq!(van_tinta, 0, "a mappacím nem lehet fekete tinta");
    Ok(())
}

#[test]
fn az_oldalsav_kijelolt_csillagozott_es_hover_szinei_384_1115() -> Result<(), String> {
    let (ablak, app) = probaablak()?;
    ablak.set_size(PhysicalSize::new(ABLAK_SZEL as u32, 680));
    app.set_albumok(ModelRc::new(VecModel::from(vec![
        AlbumElem {
            token: "]recent".into(),
            nev: "Legutóbb frissítve".into(),
            db: 2,
            kulonleges: true,
            mutat_darab: true,
        },
        AlbumElem {
            token: "]star".into(),
            nev: "Csillagozott képek".into(),
            db: 3,
            kulonleges: true,
            mutat_darab: false,
        },
    ])));
    app.set_mappak(ModelRc::new(VecModel::from(vec![
        MappaElem {
            nev: "kivalasztott".into(),
            ut: "/kivalasztott".into(),
            db: 1,
            fajta: "folder".into(),
            ..MappaElem::default()
        },
        MappaElem {
            nev: "hoverelt".into(),
            ut: "/hoverelt".into(),
            db: 1,
            fajta: "folder".into(),
            ..MappaElem::default()
        },
    ])));
    app.global::<KeptalcaAllapot>().set_van_sajat_album(true);
    app.set_aktiv_album("]star".into());

    // Rámutatás a második mappasorra (a fejléc alatt 22 + 22 + 11 képponttal).
    let y_mappa = app.get_mappafejlec_y() + 22.0 + 22.0 + 11.0;
    let kep_album = rajz(&ablak, 680);

    // Kijelölt csillagozott albumsor háttere #25648b (Menu + Toolbar=35 + AlbumFejlec=22 + 1*22 + 11).
    let album_y = (app.global::<MenuAllapot>().get_magassag() + 35.0 + 22.0 + 22.0 + 11.0) as usize;
    assert_eq!(szin(&kep_album, 180, album_y), [0x25, 0x64, 0x8b]);

    // Albumot elengedve a mappakijelölés és a hover szín is megjelenik.
    app.set_aktiv_album("".into());
    app.set_aktiv_mappa(0);
    ablak.dispatch_event(WindowEvent::PointerMoved {
        position: LogicalPosition::new(80.0, y_mappa),
    });
    let kep = rajz(&ablak, 680);

    // Kijelölt mappasor háttere #25648b.
    let sel_mappa_y = (app.get_mappafejlec_y() + 22.0 + 11.0) as usize;
    assert_eq!(szin(&kep, 180, sel_mappa_y), [0x25, 0x64, 0x8b]);
    // Hoverelt második mappasor háttere #83a7bd.
    assert_eq!(szin(&kep, 180, y_mappa as usize), [0x83, 0xa7, 0xbd]);
    Ok(())
}

#[test]
fn a_szerkesztett_sarokjel_szine_es_kovetese_a_tulajdonsagon_1115() -> Result<(), String> {
    let (ablak, app) = probaablak()?;
    ablak.set_size(PhysicalSize::new(ABLAK_SZEL as u32, 680));
    let mut allapot = Allapot::uj(4, Arc::new(Sorban::uj()));
    allapot.hozzaad(
        Mappa {
            ut: PathBuf::from("album"),
            nev: "album".to_owned(),
            fotok: vec![Foto {
                ut: PathBuf::from("album/a.jpg"),
                meret: 1,
                mtime_ns: 0,
            }],
        },
        1,
    );
    let modell = Rc::new(RacsModell::uj(Rc::new(RefCell::new(allapot))));
    let fejlec = modell.row_data(0).ok_or("nincs fejlécsor")?;
    let mut kepsor = modell.row_data(1).ok_or("nincs képsor")?;

    let belyeg = egyszinu_rgb(120, 90, [255, 255, 255]);
    let egy = kepsor.cellak.row_data(0).ok_or("nincs cella")?;
    let cella_uj = |szerkesztett: bool| {
        ModelRc::new(VecModel::from(vec![Cella {
            kep: belyeg.clone(),
            van: true,
            kep_szel: 120,
            kep_mag: 90,
            szerkesztett,
            ..egy.clone()
        }]))
    };

    // Először nem szerkesztett: nincs #568fb7 sarokjel.
    kepsor.cellak = cella_uj(false);
    app.set_sorok(ModelRc::new(VecModel::from(vec![
        fejlec.clone(),
        kepsor.clone(),
    ])));
    let sima = rajz(&ablak, 680);

    // Szerkesztettre állítva megjelenik az infósáv-kék (#568fb7) sarokjel, nem a kijelölés azúrja (#009eff / #25648b).
    kepsor.cellak = cella_uj(true);
    app.set_sorok(ModelRc::new(VecModel::from(vec![
        fejlec.clone(),
        kepsor.clone(),
    ])));
    let szerk = rajz(&ablak, 680);

    let mut infosav_kek_db = 0_usize;
    let mut azur_db = 0_usize;
    for y in 0..680 {
        for x in 272..500 {
            let p1 = szin(&sima, x, y);
            let p2 = szin(&szerk, x, y);
            if p1 != p2 {
                if kulonbseg(p2, [0x56, 0x8f, 0xb7]) <= 12 {
                    infosav_kek_db += 1;
                }
                if kulonbseg(p2, [0x00, 0x9e, 0xff]) <= 12 {
                    azur_db += 1;
                }
            }
        }
    }
    assert!(
        infosav_kek_db >= 20,
        "a szerkesztett sarokjel kék pixelei hiányoznak: {infosav_kek_db}"
    );
    assert_eq!(azur_db, 0, "a sarokjel nem lehet a kijelölés azúrja");

    // Visszaállítva a jelölő eltűnik.
    kepsor.cellak = cella_uj(false);
    app.set_sorok(ModelRc::new(VecModel::from(vec![fejlec, kepsor])));
    let vissza = rajz(&ablak, 680);
    assert_eq!(sima, vissza, "kikapcsolva a sarokjelnek el kell tűnnie");
    Ok(())
}

fn racs_navigacio_proba(sor_db: usize) -> Result<Proba, String> {
    let mut p = Proba::uj(680)?;
    let fotok: Vec<Foto> = (0..sor_db * 4)
        .map(|i| Foto {
            ut: PathBuf::from(format!("nagy/k{i:02}.jpg")),
            meret: 1,
            mtime_ns: 0,
        })
        .collect();
    p.kezelo.teszt_betolt_figyelo_nelkul(
        &p.app,
        vec![Mappa {
            ut: PathBuf::from("nagy"),
            nev: "nagy".to_owned(),
            fotok,
        }],
    )?;
    let _ = rajz(&p.ablak, 680);
    Ok(p)
}

fn nyom(p: &mut Proba, bill: Key, shift: bool) {
    let ablak = p.app.window();
    if shift {
        ablak.dispatch_event(WindowEvent::KeyPressed {
            text: Key::Shift.into(),
        });
    }
    ablak.dispatch_event(WindowEvent::KeyPressed { text: bill.into() });
    ablak.dispatch_event(WindowEvent::KeyReleased { text: bill.into() });
    if shift {
        ablak.dispatch_event(WindowEvent::KeyReleased {
            text: Key::Shift.into(),
        });
    }
    p.kezelo.utem(&p.app);
}

#[test]
fn a_racs_billentyus_navigacio_ot_esete_egyezik_a_picasapyvel_1115() -> Result<(), String> {
    let mut p = racs_navigacio_proba(10)?; // 40 kép = 10 sor a "nagy" mappában
    let base = p
        .kezelo
        .allapot
        .borrow()
        .fotok
        .iter()
        .position(|f| f.ut.starts_with("nagy"))
        .ok_or("hiányzik a nagy mappa")?;
    let kijelol = |p: &mut Proba, id: usize| {
        p.app.invoke_kep_kattintas(id as i32, false, false);
        p.kezelo.utem(&p.app);
    };
    let kijeloltek = |p: &Proba| -> Vec<usize> {
        let sorok = p.app.get_sorok();
        let mut ki = Vec::new();
        for s in 0..sorok.row_count() {
            if let Some(sor) = sorok.row_data(s) {
                for c in 0..sor.cellak.row_count() {
                    if let Some(cella) = sor.cellak.row_data(c) {
                        if cella.kijelolt && cella.id >= 0 {
                            ki.push(cella.id as usize);
                        }
                    }
                }
            }
        }
        ki
    };

    // 1. Kézi görgetés után is a kijelölt képtől indul a nyíl.
    kijelol(&mut p, base);
    p.app.set_gorgetes(-600.0);
    nyom(&mut p, Key::RightArrow, false);
    assert_eq!(kijeloltek(&p), [base + 1]);

    // 2. Látható célnál a rács nem görget.
    let sor_base = elrendezes::foto_sora(&p.kezelo.allapot.borrow().sorok, base).unwrap_or(0);
    let sor_mag = p.kezelo.allapot.borrow().sor_magassag();
    let base_fent = -elrendezes::sor_teteje(&p.kezelo.allapot.borrow().sorok, sor_base, sor_mag);
    p.app.set_gorgetes(base_fent);
    let gorgetes_elotte = p.app.get_gorgetes();
    nyom(&mut p, Key::RightArrow, false);
    assert_eq!(kijeloltek(&p), [base + 2]);
    assert_eq!(
        p.app.get_gorgetes(),
        gorgetes_elotte,
        "látható célnál a rács ne görgessen"
    );

    // 3. Lefelé lépve csak a szükséges legkisebb mértékben görget, és a célkép látható.
    kijelol(&mut p, base + 3);
    p.app.set_gorgetes(base_fent);
    let korabbi_g = p.app.get_gorgetes();
    for _ in 0..20 {
        nyom(&mut p, Key::DownArrow, false);
        if p.app.get_gorgetes() < korabbi_g {
            break;
        }
    }
    assert!(p.app.get_gorgetes() < korabbi_g, "lefelé nem görgetett");
    assert!(
        (korabbi_g - p.app.get_gorgetes()) <= sor_mag + 1.0,
        "lefelé túl sokat görgetett: {} vs {sor_mag}",
        korabbi_g - p.app.get_gorgetes()
    );
    let cel_id = kijeloltek(&p)[0];
    let sor = elrendezes::foto_sora(&p.kezelo.allapot.borrow().sorok, cel_id)
        .ok_or("hiányzik a célkép sora lefelé lépés után")?;
    let felso = -p.app.get_gorgetes();
    let teteje = elrendezes::sor_teteje(&p.kezelo.allapot.borrow().sorok, sor, sor_mag);
    assert!(
        teteje >= felso - 0.5 && teteje + sor_mag <= felso + p.app.get_racs_magassag() + 0.5,
        "lefelé görgetés után a célkép sora nincs látható helyen: {teteje}..{} vs {felso}..{}",
        teteje + sor_mag,
        felso + p.app.get_racs_magassag()
    );

    // 4. Felfelé lépve is csak a szükséges legkisebb mértékben görget, és a célkép látható.
    let fent = -elrendezes::sor_teteje(&p.kezelo.allapot.borrow().sorok, sor, sor_mag);
    p.app.set_gorgetes(fent);
    nyom(&mut p, Key::UpArrow, false);
    assert!(
        (p.app.get_gorgetes() - fent).abs() <= sor_mag + 1.0,
        "felfelé túl sokat görgetett: {}",
        p.app.get_gorgetes() - fent
    );
    let fel_id = kijeloltek(&p)[0];
    let fel_sor = elrendezes::foto_sora(&p.kezelo.allapot.borrow().sorok, fel_id)
        .ok_or("hiányzik a célkép sora felfelé lépés után")?;
    let fel_felso = -p.app.get_gorgetes();
    let fel_teteje = elrendezes::sor_teteje(&p.kezelo.allapot.borrow().sorok, fel_sor, sor_mag);
    assert!(
        fel_teteje >= fel_felso - 0.5
            && fel_teteje + sor_mag <= fel_felso + p.app.get_racs_magassag() + 0.5,
        "felfelé görgetés után a célkép sora nincs látható helyen: {fel_teteje}..{} vs {fel_felso}..{}",
        fel_teteje + sor_mag,
        fel_felso + p.app.get_racs_magassag()
    );

    // 5. Shift+nyíl bővítése után a sima nyíl egyetlen képre szűkíti a kijelölést.
    kijelol(&mut p, base + 4);
    nyom(&mut p, Key::RightArrow, true);
    assert_eq!(kijeloltek(&p), [base + 4, base + 5]);
    nyom(&mut p, Key::RightArrow, false);
    assert_eq!(kijeloltek(&p), [base + 6]);
    Ok(())
}
