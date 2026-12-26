//! A Mappa rendezése valódi kattintásos próbája (#935) a menüsor próbapadján.

use slint::{ComponentHandle, Model};

use super::probapad::Proba;
use crate::{HelyiMenuAllapot, HibasavAllapot, MenuAllapot};

#[test]
fn a_mappa_rendezese_valodi_kattintassal_parancsot_ad() -> Result<(), String> {
    let proba = Proba::uj()?;
    let alap = std::env::temp_dir().join(format!("picarust-935-kattintas-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&alap);
    let mappa = alap.join("kepek");
    let masik = alap.join("masik");
    let irhatatlan = alap.join("irhatatlan");
    for mappa in [&mappa, &masik, &irhatatlan] {
        std::fs::create_dir_all(mappa).map_err(|hiba| hiba.to_string())?;
    }
    std::fs::create_dir(irhatatlan.join(".picasa.ini")).map_err(|hiba| hiba.to_string())?;
    let keszit =
        |mappa: &std::path::Path, kepek: &[(&str, u64)]| -> Result<pr_scan::Mappa, String> {
            let mut fotok = Vec::new();
            for (nev, meret) in kepek {
                std::fs::write(mappa.join(nev), vec![b'x'; *meret as usize])
                    .map_err(|hiba| hiba.to_string())?;
                fotok.push(pr_scan::Foto {
                    ut: mappa.join(nev),
                    meret: *meret,
                    mtime_ns: 1,
                });
            }
            let nev = mappa.file_name().map(|n| n.to_string_lossy().into_owned());
            Ok(pr_scan::Mappa {
                ut: mappa.to_path_buf(),
                nev: nev.unwrap_or_default(),
                fotok,
            })
        };
    let mut index = pr_index::Index::megnyit(&alap.join(crate::munkasok::INDEX_FAJL))
        .map_err(|hiba| hiba.to_string())?;
    let mappak = [
        keszit(&mappa, &[("b2.jpg", 30), ("a10.jpg", 10), ("a2.jpg", 20)])?,
        keszit(&masik, &[("d.jpg", 5), ("c.jpg", 50)])?,
        keszit(&irhatatlan, &[("b.jpg", 30), ("a.jpg", 10)])?,
    ];
    index.frissit(&mappak).map_err(|hiba| hiba.to_string())?;
    drop(index);
    let mut mappak: Vec<crate::MappaElem> = proba.app.get_mappak().iter().collect();
    for (elem, ut) in mappak.iter_mut().zip([&mappa, &masik, &irhatatlan]) {
        elem.ut = ut.to_string_lossy().into_owned().into();
    }
    proba
        .app
        .set_mappak(slint::ModelRc::new(slint::VecModel::from(mappak)));
    proba.app.set_aktiv_mappa(0);
    let (ki, tar) = std::sync::mpsc::channel();
    crate::felulet::mappa_rendezes_felulet::bekot(ki, alap.clone(), None);
    let ini_var = |mappa: &std::path::Path, vart: &[&str]| -> Result<(), String> {
        for _ in 0..500 {
            if let Ok(ini) = std::fs::read_to_string(mappa.join(".picasa.ini")) {
                let mut szakasz = "";
                let mut helyek: Vec<(f64, &str)> = Vec::new();
                for sor in ini.lines() {
                    if let Some(nev) = sor.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
                        szakasz = nev;
                    } else if let Some(ertek) = sor.strip_prefix("priority=") {
                        if let Ok(hely) = ertek.trim().parse::<f64>() {
                            helyek.push((hely, szakasz));
                        }
                    }
                }
                helyek.sort_by(|a, b| a.0.total_cmp(&b.0));
                if helyek.iter().map(|(_, nev)| *nev).collect::<Vec<_>>() == vart {
                    return Ok(());
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        Err(format!("az ini nem a várt sorrendet írta: {vart:?}"))
    };
    let sorok = proba.menut_nyit(3)?;
    let rendezes = proba.keresd(&sorok, "menuFolderSortBy")?;
    proba.mutat(rendezes.x + 12.0, rendezes.y + rendezes.magassag / 2.0);
    proba.rajz();
    let almenu = proba.app.global::<MenuAllapot>().get_al1();
    assert!(
        almenu >= 0,
        "a Rendezés almenü nem nyílt meg rámutatás után"
    );
    let al_sorok = proba.panel_sorai(almenu);
    let nev = proba.keresd(&al_sorok, "menuFolderSortByName")?;
    assert!(!proba.tetel(nev.panel, nev.sor)?.tiltott);
    proba.sorra_kattint(&nev);
    assert_eq!(proba.nyitott(), -1, "a választás után a menü bezár");
    ini_var(&mappa, &["a2.jpg", "a10.jpg", "b2.jpg"])?;
    let y = proba.app.get_mappafejlec_y() + 33.0 + 22.0;
    proba.rajzoltak.borrow_mut().clear();
    proba.mutat(60.0, y);
    let position = slint::LogicalPosition::new(60.0, y);
    let button = slint::platform::PointerEventButton::Right;
    let ablak = proba.app.window();
    ablak.dispatch_event(slint::platform::WindowEvent::PointerPressed { position, button });
    ablak.dispatch_event(slint::platform::WindowEvent::PointerReleased { position, button });
    proba.rajz();
    let panel = proba.app.global::<HelyiMenuAllapot>().get_panel();
    let sorok = proba.panel_sorai(panel);
    let rendezes = proba.keresd(&sorok, "folderMenuSortBy")?;
    proba.mutat(rendezes.x + 12.0, rendezes.y + rendezes.magassag / 2.0);
    proba.rajz();
    let alpanel = proba.tetel(rendezes.panel, rendezes.sor)?.almenu;
    assert!(
        alpanel >= 0,
        "a rendezés almenü nem nyílt meg rámutatás után"
    );
    let al_sorok = proba.panel_sorai(alpanel);
    let meret = proba.keresd(&al_sorok, "folderMenuSortBySize")?;
    assert!(!proba.tetel(meret.panel, meret.sor)?.tiltott);
    proba.sorra_kattint(&meret);
    ini_var(&masik, &["d.jpg", "c.jpg"])?;
    ini_var(&mappa, &["a2.jpg", "a10.jpg", "b2.jpg"])?;
    // a rácsba kerülő sorrend az esemény sorrendje (#935)
    let mut racs_sorrendek = Vec::new();
    for _ in 0..2 {
        let esemeny = tar
            .recv_timeout(std::time::Duration::from_secs(5))
            .map_err(|hiba| hiba.to_string())?;
        let crate::felulet::racs_felulet::FeluletiEsemeny::MappaRendezesKesz(olvasott) = esemeny
        else {
            return Err("nem rendezési esemény érkezett".to_owned());
        };
        racs_sorrendek.push(
            olvasott
                .fotok
                .iter()
                .filter_map(|f| f.ut.file_name().map(|n| n.to_string_lossy().into_owned()))
                .collect::<Vec<_>>()
                .join(","),
        );
    }
    assert_eq!(racs_sorrendek, ["a2.jpg,a10.jpg,b2.jpg", "d.jpg,c.jpg"]);
    // írásvédett mappa: hibasáv a mappa útjával, rács esemény nélkül (#935)
    proba.app.set_aktiv_mappa(2);
    let sorok = proba.menut_nyit(3)?;
    let rendezes = proba.keresd(&sorok, "menuFolderSortBy")?;
    proba.mutat(rendezes.x + 12.0, rendezes.y + rendezes.magassag / 2.0);
    proba.rajz();
    let al_sorok = proba.panel_sorai(proba.app.global::<MenuAllapot>().get_al1());
    let meret = proba.keresd(&al_sorok, "menuFolderSortBySize")?;
    proba.sorra_kattint(&meret);
    let mut hibasav = String::new();
    for _ in 0..500 {
        proba.rajz();
        hibasav = proba
            .app
            .global::<HibasavAllapot>()
            .get_szoveg()
            .to_string();
        if hibasav.contains("nem menthető") {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(
        hibasav.contains(&irhatatlan.display().to_string()),
        "{hibasav}"
    );
    assert!(
        tar.try_recv().is_err(),
        "írási hibánál a rács nem kap új sorrendet"
    );
    // írási hibánál a régi sorrend marad, .bak sem keletkezik (#935)
    let regi: Vec<String> = pr_scan::mappa_beolvas(&irhatatlan)
        .fotok
        .iter()
        .filter_map(|f| f.ut.file_name().map(|n| n.to_string_lossy().into_owned()))
        .collect();
    assert_eq!(regi, ["a.jpg", "b.jpg"]);
    assert!(!irhatatlan.join(".picasa.ini.bak").exists());
    Ok(())
}
