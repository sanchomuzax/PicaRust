//! Windows-útvonalas tárolt állapot-keresés (#662).

use super::{tarolt_allapot, Kezelo};
use crate::mappakezelo_megerosites::{Munkamenet, Tarolt};
use pr_scan::mappakezelo::ScanAllapot;
use pr_scan::scanlist::ScanList;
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
