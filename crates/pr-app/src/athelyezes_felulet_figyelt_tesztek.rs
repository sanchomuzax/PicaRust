//! Az Intézőben átnevezett figyelt mappa a felületen (#1021, PicasaPy #6751 és #6762).

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use slint::{ComponentHandle, Model};

use super::super::super::mappalista_felulet_tesztek::TesztGyorstar;
use super::super::super::Kezelo;
use crate::albumok_olvasas::AlbumForras;
use crate::munkasok::figyelt_gyokerek::{fa_beolvas_figyelt_gyokerekkel, feloldott_utvonal};
use crate::ures_allapot::tesztek::probaablak;
use crate::{AppWindow, HibasavAllapot};

fn mappasorok(kezelo: &Kezelo) -> Vec<PathBuf> {
    let modell = kezelo.oldalsav_lista();
    (0..modell.row_count())
        .filter_map(|index| modell.row_data(index))
        .filter(|elem| !elem.ut.is_empty())
        .map(|elem| PathBuf::from(elem.ut.as_str()))
        .collect()
}

/// A futó program ütemei, amíg a mappalistán a `megjelenik` áll, az `eltunik` pedig nem.
fn var_a_listara(
    kezelo: &mut Kezelo,
    app: &AppWindow,
    eltunik: &Path,
    megjelenik: &Path,
) -> Result<(), String> {
    let hatarido = Instant::now() + Duration::from_secs(30);
    while Instant::now() < hatarido {
        kezelo.utem(app);
        let sorok = mappasorok(kezelo);
        let szerepel = |ut: &Path| sorok.iter().any(|sor| sor == ut);
        if kezelo.kesz_az_indulas() && szerepel(megjelenik) && !szerepel(eltunik) {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Err(format!(
        "a mappalista nem követte az átnevezést ({} helyett {}): {:?}",
        eltunik.display(),
        megjelenik.display(),
        mappasorok(kezelo)
    ))
}

/// Zárt program mellett a fő gyökér, futás közben egy másik figyelt mappa nevét változtatják meg:
/// a mappalista mindkétszer az új nevet mutatja, hibasáv nélkül.
#[test]
fn a_gyoker_kovetes_utan_a_felulet_az_uj_neveket_mutatja_hibasav_nelkul() -> Result<(), String> {
    let gyorstar = TesztGyorstar::uj("kovetes-1021")?;
    let hiba = |ok: std::io::Error| ok.to_string();
    for mappa in ["helyi", "kulso"] {
        std::fs::create_dir_all(gyorstar.0.join(mappa)).map_err(hiba)?;
        std::fs::write(gyorstar.0.join(mappa).join(format!("{mappa}.jpg")), b"ke").map_err(hiba)?;
    }
    let alap = feloldott_utvonal(&gyorstar.0);
    let (helyi, kulso) = (alap.join("helyi"), alap.join("kulso"));
    let (helyi_uj, kulso_uj) = (alap.join("helyi-uj"), alap.join("kulso-uj"));
    let figyelt: Vec<String> = [&helyi, &kulso]
        .iter()
        .map(|ut| ut.to_string_lossy().into_owned())
        .collect();
    std::fs::write(
        gyorstar.0.join("watchedfolders.txt"),
        pr_scan::watched::write_watched_folders(&figyelt),
    )
    .map_err(hiba)?;
    AlbumForras::uj_gyokerrel(&gyorstar.0, &helyi).olvas(&fa_beolvas_figyelt_gyokerekkel(
        &helyi,
        &figyelt,
        &[],
    ));
    crate::lomtar::atnevez_kivarva(&helyi, &helyi_uj).map_err(hiba)?;

    let (_ablak, app) = probaablak()?;
    let mut kezelo = Kezelo::teszt_uj_indulo_nelkul(&app, helyi.clone(), gyorstar.0.clone());
    kezelo.olvasd_be(&gyorstar.0, &[helyi.clone(), kulso.clone()], false);
    var_a_listara(&mut kezelo, &app, &helyi, &helyi_uj)?;
    assert_eq!(
        kezelo.gyoker, helyi_uj,
        "a felület a régi fő gyökeret tartja"
    );
    let sav = app.global::<HibasavAllapot>();
    assert!(sav.get_szoveg().is_empty(), "hibasáv: {}", sav.get_szoveg());

    crate::lomtar::atnevez_kivarva(&kulso, &kulso_uj).map_err(hiba)?;
    var_a_listara(&mut kezelo, &app, &kulso, &kulso_uj)?;
    assert!(sav.get_szoveg().is_empty(), "hibasáv: {}", sav.get_szoveg());
    assert!(
        kezelo
            .teljes_konyvtar()
            .iter()
            .any(|mappa| mappa.ut == kulso_uj && !mappa.fotok.is_empty()),
        "a képek nem az új név alatt látszanak"
    );
    Ok(())
}
