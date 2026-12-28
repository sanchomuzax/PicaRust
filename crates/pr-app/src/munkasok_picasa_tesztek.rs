use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;
use std::time::Duration;

use image::{ImageFormat, Rgb, RgbImage};

use super::super::{Eredmeny, Foto, Mappa};
use super::{indit_kizaras_utani_frissites, indit_mappak_ujratoltes, kizaras_szalak};

struct Minta {
    gyoker: PathBuf,
}

impl Minta {
    fn uj() -> Result<Self, String> {
        // a tesztek egy folyamatban, párhuzamosan futnak: a folyamatszám magában közös mappát adna
        static SORSZAM: AtomicU64 = AtomicU64::new(0);
        let sorszam = SORSZAM.fetch_add(1, Ordering::Relaxed);
        let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or_else(|| "nem található a munkafa gyökere".to_string())?
            .join(".tmp")
            .join(format!("pr-333-mappak-{}-{sorszam}", std::process::id()));
        if gyoker.exists() {
            std::fs::remove_dir_all(&gyoker).map_err(|hiba| hiba.to_string())?;
        }
        std::fs::create_dir_all(&gyoker).map_err(|hiba| hiba.to_string())?;
        Ok(Self { gyoker })
    }
}

impl Drop for Minta {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.gyoker);
    }
}

fn foto(ut: &Path) -> Foto {
    Foto {
        ut: ut.to_path_buf(),
        meret: 3,
        mtime_ns: 0,
    }
}

fn mappa_egy_keppel(ut: &Path, kep_neve: &str) -> Mappa {
    Mappa {
        nev: ut
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        ut: ut.to_path_buf(),
        fotok: vec![foto(&ut.join(kep_neve))],
    }
}

#[test]
fn a_kizaras_utani_frissites_a_kizart_agat_es_alfajat_nevezi_meg() -> Result<(), String> {
    let minta = Minta::uj()?;
    let kizart = minta.gyoker.join("keptar").join("kizarando");
    let alfa = kizart.join("alfa");
    let marado = minta.gyoker.join("keptar").join("marado");
    let mappak = vec![
        mappa_egy_keppel(&kizart, "a.jpg"),
        mappa_egy_keppel(&alfa, "b.jpg"),
        mappa_egy_keppel(&marado, "c.jpg"),
    ];
    let mentett = vec![kizart.to_string_lossy().into_owned()];

    let (ki, be) = mpsc::channel();
    indit_kizaras_utani_frissites(mappak, mentett.clone(), Vec::new(), ki);
    // a szál befejezésére vár, nem rögzített ideig: az eredménye ekkor már a csatornában van
    kizaras_szalak::bevar()?;
    let Eredmeny::Kizaras(eredmeny) = be
        .try_recv()
        .map_err(|hiba| format!("nem érkezett meg a kizárás eredménye: {hiba}"))?
    else {
        return Err("a háttérszál nem a kizárás eredményét küldte".to_owned());
    };
    assert_eq!(eredmeny.kizart, mentett);
    assert_eq!(eredmeny.mappak, [kizart, alfa].into_iter().collect());
    Ok(())
}

#[test]
fn ujratoltes_a_mentett_watchedfolders_gyokereit_olvassa() -> Result<(), String> {
    let minta = Minta::uj()?;
    let gyorstar = minta.gyoker.join("gyorstar");
    let atvett = minta.gyoker.join("atvett-kepek");
    let album = atvett.join("2025");
    std::fs::create_dir_all(&gyorstar).map_err(|hiba| hiba.to_string())?;
    std::fs::create_dir_all(&album).map_err(|hiba| hiba.to_string())?;
    RgbImage::from_pixel(16, 12, Rgb([22, 88, 140]))
        .save_with_format(album.join("atvett.png"), ImageFormat::Png)
        .map_err(|hiba| hiba.to_string())?;
    let gyoker_szoveg = atvett.to_string_lossy().into_owned();
    let gyokerek = vec![gyoker_szoveg.clone()];
    std::fs::write(
        gyorstar.join("watchedfolders.txt"),
        pr_scan::watched::write_watched_folders(&gyokerek),
    )
    .map_err(|hiba| hiba.to_string())?;

    let (ki, be) = mpsc::channel();
    indit_mappak_ujratoltes(minta.gyoker.clone(), gyorstar, ki, false);
    let indulo = be
        .recv_timeout(Duration::from_secs(3))
        .map_err(|hiba| format!("nem érkezett meg az új gyökérlista: {hiba}"))?;
    match indulo {
        Eredmeny::InduloBeallitas(adat) => {
            assert_eq!(adat.figyelt_gyokerek, vec![gyoker_szoveg]);
        }
        _ => return Err("az első újratöltési eredmény nem a beállítás volt".to_string()),
    }
    let ujratoltes = be
        .recv_timeout(Duration::from_secs(3))
        .map_err(|hiba| format!("nem érkezett meg az újraolvasott képtár: {hiba}"))?;
    let Eredmeny::MappakUjratoltes(mappak) = ujratoltes else {
        return Err("a második újratöltési eredmény nem a mappafa volt".to_string());
    };
    assert_eq!(mappak.len(), 1);
    assert_eq!(mappak[0].ut, album);
    assert_eq!(mappak[0].fotok.len(), 1);
    assert_eq!(mappak[0].fotok[0].ut, album.join("atvett.png"));
    Ok(())
}

#[test]
fn a_reszfa_ujraolvasas_eltavolitja_a_torolt_almappa_kepeit() -> Result<(), String> {
    let minta = Minta::uj()?;
    let gyoker = minta.gyoker.join("keptar");
    let almappa = gyoker.join("belso");
    std::fs::create_dir_all(&almappa).map_err(|hiba| hiba.to_string())?;
    RgbImage::from_pixel(8, 8, Rgb([33, 44, 55]))
        .save(gyoker.join("marad.png"))
        .map_err(|hiba| hiba.to_string())?;
    let torolt = almappa.join("torolt.png");
    RgbImage::from_pixel(8, 8, Rgb([90, 50, 20]))
        .save(&torolt)
        .map_err(|hiba| hiba.to_string())?;
    let elozo = pr_scan::fa_beolvas(&gyoker);
    std::fs::remove_file(&torolt).map_err(|hiba| hiba.to_string())?;
    let (ki, be) = mpsc::channel();

    super::indit_mappa_reszfa_ujraolvasas(
        gyoker.clone(),
        gyoker.clone(),
        minta.gyoker.join("adat"),
        elozo,
        move |_, valtozasok, friss| drop(ki.send((valtozasok, friss))),
    );

    let (valtozasok, friss) = be
        .recv_timeout(Duration::from_secs(3))
        .map_err(|hiba| hiba.to_string())?;
    assert!(friss.iter().all(|mappa| mappa.ut != almappa));
    assert!(friss
        .iter()
        .flat_map(|mappa| &mappa.fotok)
        .all(|foto| foto.ut != torolt));
    assert!(valtozasok.megszunt_mappak.contains(&almappa));
    assert!(valtozasok.megszunt_kepek.contains(&torolt));
    Ok(())
}

#[test]
#[cfg(unix)]
fn az_olvashatatlan_mappa_ujraolvasasa_megtartja_a_korabbi_kepeket() -> Result<(), String> {
    let minta = Minta::uj()?;
    let gyoker = minta.gyoker.join("keptar");
    std::fs::create_dir_all(&gyoker).map_err(|hiba| hiba.to_string())?;
    let kep = gyoker.join("kep.png");
    RgbImage::from_pixel(8, 8, Rgb([33, 44, 55]))
        .save(&kep)
        .map_err(|hiba| hiba.to_string())?;
    let elozo = pr_scan::fa_beolvas(&gyoker);
    let masik = minta.gyoker.join("atmeneti");
    std::fs::rename(&gyoker, &masik).map_err(|hiba| hiba.to_string())?;
    std::os::unix::fs::symlink(&gyoker, &gyoker).map_err(|hiba| hiba.to_string())?;
    let (ki, be) = mpsc::channel();

    super::indit_mappa_ujraolvasas(
        gyoker.clone(),
        minta.gyoker.clone(),
        minta.gyoker.join("adat"),
        elozo.clone(),
        move |_, _, friss| drop(ki.send(friss)),
    );

    let friss = be
        .recv_timeout(Duration::from_secs(3))
        .map_err(|hiba| hiba.to_string())?;
    assert_eq!(friss, elozo);
    assert!(friss
        .iter()
        .any(|mappa| mappa.fotok.iter().any(|foto| foto.ut == kep)));
    Ok(())
}

/// A közös szabály a mentés utáni frissítésben (#662): a kizárt ős alatti figyelt mappa és az
/// alfája nem kerül a kiveendők közé, a figyelt mappán belül újra kizárt almappa igen.
#[test]
fn a_kizaras_utani_frissites_a_kizart_os_alatti_figyelt_mappat_meghagyja_662() -> Result<(), String>
{
    let minta = Minta::uj()?;
    let kizart = minta.gyoker.join("keptar").join("szulo");
    let figyelt = kizart.join("figyelt");
    let alfa = figyelt.join("alfa");
    let belso_kizart = figyelt.join("titkos");
    let egyeb = kizart.join("egyeb");
    let mappak = [&kizart, &figyelt, &alfa, &belso_kizart, &egyeb]
        .map(|ut| mappa_egy_keppel(ut, "a.jpg"))
        .to_vec();
    let szoveg = |ut: &Path| ut.to_string_lossy().into_owned();
    let mentett_kizart = vec![szoveg(&kizart), szoveg(&belso_kizart)];
    let mentett_figyelt = vec![szoveg(&figyelt)];

    let (ki, be) = mpsc::channel();
    indit_kizaras_utani_frissites(mappak, mentett_kizart, mentett_figyelt.clone(), ki);
    kizaras_szalak::bevar()?;
    let Eredmeny::Kizaras(eredmeny) = be
        .try_recv()
        .map_err(|hiba| format!("nem érkezett meg a kizárás eredménye: {hiba}"))?
    else {
        return Err("a háttérszál nem a kizárás eredményét küldte".to_owned());
    };
    assert_eq!(eredmeny.befoglalo, mentett_figyelt);
    assert_eq!(
        eredmeny.mappak,
        [kizart, belso_kizart, egyeb].into_iter().collect()
    );
    Ok(())
}

/// Az átvétel utáni újratöltés is a közös szabállyal olvas (#662): a kizárt szülő alatti figyelt
/// mappa bekerül, a nem figyelt testvére nem.
#[test]
fn ujratoltes_a_kizart_szulo_alatti_figyelt_mappat_is_hozza_662() -> Result<(), String> {
    let minta = Minta::uj()?;
    // feloldott alap, mert a külön bejárt gyökér útja feloldott
    let alap = crate::munkasok::figyelt_gyokerek::feloldott_utvonal(&minta.gyoker);
    let gyorstar = alap.join("gyorstar");
    let szulo = alap.join("szulo");
    let figyelt = szulo.join("figyelt");
    let egyeb = szulo.join("egyeb");
    std::fs::create_dir_all(&gyorstar).map_err(|hiba| hiba.to_string())?;
    for mappa in [&figyelt, &egyeb] {
        std::fs::create_dir_all(mappa).map_err(|hiba| hiba.to_string())?;
        RgbImage::from_pixel(16, 12, Rgb([22, 88, 140]))
            .save_with_format(mappa.join("kep.png"), ImageFormat::Png)
            .map_err(|hiba| hiba.to_string())?;
    }
    let szoveg = |ut: &Path| ut.to_string_lossy().into_owned();
    std::fs::write(
        gyorstar.join("watchedfolders.txt"),
        pr_scan::watched::write_watched_folders(&[szoveg(&figyelt)]),
    )
    .map_err(|hiba| hiba.to_string())?;
    std::fs::write(
        gyorstar.join("scanlist.txt"),
        pr_scan::scanlist::write_scan_list(&[], &[szoveg(&szulo)], &[]),
    )
    .map_err(|hiba| hiba.to_string())?;

    let (ki, be) = mpsc::channel();
    indit_mappak_ujratoltes(alap, gyorstar, ki, false);
    let mappak = loop {
        let eredmeny = be
            .recv_timeout(Duration::from_secs(3))
            .map_err(|hiba| format!("nem érkezett meg az újraolvasott képtár: {hiba}"))?;
        if let Eredmeny::MappakUjratoltes(mappak) = eredmeny {
            break mappak;
        }
    };
    let utak: Vec<PathBuf> = mappak.into_iter().map(|mappa| mappa.ut).collect();
    assert_eq!(utak, [figyelt]);
    Ok(())
}
