//! Windows-útvonalas tárolt állapot-keresés (#662).

use super::{tar::SorAdat, tarolt_allapot, Kezelo};
use crate::mappakezelo_megerosites::{Munkamenet, Tarolt};
use pr_scan::mappakezelo::ScanAllapot;
use pr_scan::scanlist::ScanList;
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Model};
use std::path::PathBuf;

#[test]
fn a_windowsos_tarolt_allapot_a_feluleten_es_az_arc_kapcsolon_is_megtalalhato_662(
) -> Result<(), String> {
    let (_ablak, app) = crate::ures_allapot::tesztek::probaablak()?;
    let kezelo = Kezelo::bekot_tesztgyokerekkel(&app, PathBuf::new(), PathBuf::new(), Vec::new());
    let scanlista = ScanList {
        scanned: Vec::new(),
        excluded: Vec::new(),
        included: vec![r"C:\Users\Felhasználó\Pictures".to_owned()],
    };
    let kizart = vec![r"c:/users/felhasználó/pictures/titkos".to_owned()];
    let ut = r"C:/USERS/FELHASZNÁLÓ/Pictures/TITKOS\mely";
    let tarolt = tarolt_allapot(&scanlista, &kizart, ut)
        .ok_or("a tárolt, közelebbi kizárás nem került elő")?;
    let mut kezelo = kezelo.borrow_mut();
    kezelo.scanlista = scanlista;
    kezelo.kizart_gyokerek = kizart;
    kezelo.munkamenet = Some(
        Munkamenet::nyit(&[], &[], &[])
            .valassz(r"C:/USERS/FELHASZNÁLÓ/Pictures", ScanAllapot::Mindig),
    );

    assert_eq!(
        kezelo.allapota(ut),
        ScanAllapot::Kizar,
        "a közelebbi, eltérő írásmódú kizárás nyer"
    );
    let tarolt = Tarolt {
        gyoker: &tarolt.0,
        allapot: tarolt.1,
    };
    assert!(
        !kezelo
            .munkamenet
            .as_ref()
            .is_some_and(|menet| menet.arckapcsolo_elerheto(ut, Some(tarolt))),
        "a kizárt mappa arcfelismerés-kapcsolója nem lehet elérhető"
    );
    let egyszeri = r"c:\users\felhasználó\pictures\once";
    let feluleti_ut = r"C:/USERS/FELHASZNÁLÓ/Pictures/ONCE";
    assert_eq!(
        Munkamenet::nyit(&[], &[], &[]).allapot(
            feluleti_ut,
            Some(Tarolt {
                gyoker: egyszeri,
                allapot: ScanAllapot::Egyszer,
            }),
        ),
        ScanAllapot::Egyszer,
        "az egyszeri tárolt útvonal alakja a Windowsos felületi úttal egyezzen"
    );
    Ok(())
}

/// A Windows-alakú, kis- és nagybetűben/perjelben eltérő egyszeri gyökér almappája valódi UI-kattintással is egyszeri marad.
#[test]
fn a_windowsos_egyszeri_almappa_ikonja_kattintassal_latszik_695() -> Result<(), String> {
    let (_ablak, app) = crate::ures_allapot::tesztek::probaablak()?;
    let gyoker = r"C:\Users\Felhasználó\Pictures\Egyszer";
    let almappa = r"c:/users/felhasználó/pictures/egyszer/Almappa";
    let kezelo =
        Kezelo::bekot_tesztgyokerekkel(&app, PathBuf::from(gyoker), PathBuf::new(), Vec::new());
    {
        let mut kezelo = kezelo.borrow_mut();
        kezelo.scanlista = ScanList {
            scanned: vec![gyoker.to_owned()],
            excluded: Vec::new(),
            included: Vec::new(),
        };
        kezelo.munkamenet = Some(Munkamenet::nyit(&[], &[], &[]));
        kezelo.sorok = vec![SorAdat {
            nev: "Almappa".to_owned(),
            ut: almappa.to_owned(),
            ikon: "",
            melyseg: 1,
            van_gyerek: false,
            nyitva: false,
            gyerekek_betoltve: true,
            betoltes: false,
            gyerekek: Vec::new(),
        }];
        kezelo.kijelolt = almappa.to_owned();
        kezelo.nyitva = true;
        kezelo.frissit_felulet(&app);
    }
    assert_eq!(
        app.get_mappakezelo_sorok()
            .row_data(0)
            .ok_or("hiányzik a Windows-alakú almappa sora")?
            .allapot,
        "once",
        "a képtárban szereplő almappa ne piros X-szel induljon"
    );

    // a kattintás előtt kizárt: az "egyszer" állapotot csak a kattintás állíthatja vissza
    {
        let mut kezelo = kezelo.borrow_mut();
        kezelo.munkamenet =
            Some(Munkamenet::nyit(&[], &[], &[]).valassz(almappa, ScanAllapot::Kizar));
        kezelo.frissit_felulet(&app);
    }
    assert_eq!(app.get_mappakezelo_kijelolt_allapot(), "none");

    let hely = LogicalPosition::new(
        app.get_mappakezelo_egyszer_x(),
        app.get_mappakezelo_egyszer_y(),
    );
    let gomb = PointerEventButton::Left;
    app.window()
        .dispatch_event(WindowEvent::PointerMoved { position: hely });
    app.window().dispatch_event(WindowEvent::PointerPressed {
        position: hely,
        button: gomb,
    });
    app.window().dispatch_event(WindowEvent::PointerReleased {
        position: hely,
        button: gomb,
    });
    slint::platform::update_timers_and_animations();
    assert_eq!(app.get_mappakezelo_kijelolt_allapot(), "once");
    Ok(())
}
