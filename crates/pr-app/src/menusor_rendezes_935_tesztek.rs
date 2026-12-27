//! A Mappa rendezése tíz menüpontjának valódi kattintásos próbája (#935).

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use image::{imageops, RgbImage};
use slint::{ComponentHandle, Model};

use super::probapad::Proba;
use crate::felulet::racs_felulet::FeluletiEsemeny;
use crate::{HelyiMenuAllapot, HibasavAllapot, MenuAllapot};

fn ini_var(mappa: &Path, vart: &[&str]) -> Result<(), String> {
    let ini_ut = mappa.join(".picasa.ini");
    let mut utolso = "az ini még nem olvasható".to_owned();
    for _ in 0..500 {
        if let Ok(ini) = std::fs::read_to_string(&ini_ut) {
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
            helyek.sort_by(|bal, jobb| bal.0.total_cmp(&jobb.0));
            let sor: Vec<_> = helyek.iter().map(|(_, nev)| *nev).collect();
            if sor == vart {
                return Ok(());
            }
            utolso = format!("olvasott sorrend: {sor:?}, tartalom: {ini:?}");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    Err(format!(
        "az ini nem a várt sorrendet írta: {vart:?}; {utolso}"
    ))
}

fn esemeny_var(tar: &Receiver<FeluletiEsemeny>, vart: &[&str]) -> Result<(), String> {
    let esemeny = tar
        .recv_timeout(Duration::from_secs(5))
        .map_err(|hiba| format!("nincs kész rendezési esemény a várt sorhoz {vart:?}: {hiba}"))?;
    let mappa = match esemeny {
        FeluletiEsemeny::MappaRendezesKesz(mappa) => mappa,
        FeluletiEsemeny::MappaRendezesHiba(hiba) => {
            return Err(format!("a rendező hibasáv eseményt küldött: {hiba}"));
        }
        _ => return Err("a rendezés után nem kész esemény érkezett".to_owned()),
    };
    let nevek: Vec<String> = mappa
        .fotok
        .iter()
        .filter_map(|foto| {
            foto.ut
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
        })
        .collect();
    let vart: Vec<String> = vart.iter().map(|nev| (*nev).to_owned()).collect();
    if nevek == vart {
        Ok(())
    } else {
        Err(format!("a rács eseménysora eltér: {nevek:?} != {vart:?}"))
    }
}

fn menupont_kattintas(
    proba: &Proba,
    azonosito: &str,
    helyi: bool,
    vart_helyi_mappa: Option<&Path>,
) -> Result<(), String> {
    let (panel, gyerekek) = if helyi {
        let y = proba.app.get_mappafejlec_y() + 33.0 + 22.0;
        proba.mutat(60.0, y);
        let pozicio = slint::LogicalPosition::new(60.0, y);
        let gomb = slint::platform::PointerEventButton::Right;
        let ablak = proba.app.window();
        ablak.dispatch_event(slint::platform::WindowEvent::PointerPressed {
            position: pozicio,
            button: gomb,
        });
        ablak.dispatch_event(slint::platform::WindowEvent::PointerReleased {
            position: pozicio,
            button: gomb,
        });
        proba.rajz();
        if let Some(vart) = vart_helyi_mappa {
            let tenyleges = proba
                .app
                .global::<HelyiMenuAllapot>()
                .get_mappa_ut()
                .to_string();
            if tenyleges != vart.to_string_lossy() {
                return Err(format!(
                    "a helyi menü célmappája eltér: {tenyleges:?} != {:?}",
                    vart.display()
                ));
            }
        }
        let panel = proba.app.global::<HelyiMenuAllapot>().get_panel();
        let sorok = proba.panel_sorai(panel);
        let rendezes = proba.keresd(&sorok, "folderMenuSortBy")?;
        almenut_var(proba, &rendezes, "a helyi Rendezés almenü nem nyílt meg")?
    } else {
        let sorok = proba.menut_nyit(3)?;
        let rendezes = proba.keresd(&sorok, "menuFolderSortBy")?;
        almenut_var(
            proba,
            &rendezes,
            "a Mappa menü Rendezés almenü nem nyílt meg",
        )?
    };
    let tetel = proba.keresd(&gyerekek, azonosito)?;
    if proba.tetel(panel, tetel.sor)?.tiltott {
        return Err(format!("a menüpont tiltott: {azonosito}"));
    }
    proba.sorra_kattint(&tetel);
    if proba.nyitott() != -1 {
        return Err(format!("a menü nyitva maradt: {azonosito}"));
    }
    Ok(())
}

fn almenut_var(
    proba: &Proba,
    rendezes: &super::probapad::Rajzolt,
    hiba: &str,
) -> Result<(i32, Vec<super::probapad::Rajzolt>), String> {
    let alpanel = proba.tetel(rendezes.panel, rendezes.sor)?.almenu;
    if alpanel < 0 {
        return Err(hiba.to_owned());
    }
    proba.mutat(rendezes.x + 12.0, rendezes.y + rendezes.magassag / 2.0);
    let menu = proba.app.global::<MenuAllapot>();
    let hatarido = Instant::now() + Duration::from_secs(2);
    loop {
        proba.rajz();
        let gyerekek = proba.panel_sorai(alpanel);
        if menu.get_al1() == alpanel && !gyerekek.is_empty() {
            return Ok((alpanel, gyerekek));
        }
        if Instant::now() >= hatarido {
            return Err(hiba.to_owned());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn helyi_rendezes_almenu_kepe(
    proba: &Proba,
) -> Result<(Vec<slint::Rgb8Pixel>, super::probapad::Rajzolt), String> {
    let y = proba.app.get_mappafejlec_y() + 33.0 + 22.0;
    proba.mutat(60.0, y);
    let pozicio = slint::LogicalPosition::new(60.0, y);
    let ablak = proba.app.window();
    ablak.dispatch_event(slint::platform::WindowEvent::PointerPressed {
        position: pozicio,
        button: slint::platform::PointerEventButton::Right,
    });
    ablak.dispatch_event(slint::platform::WindowEvent::PointerReleased {
        position: pozicio,
        button: slint::platform::PointerEventButton::Right,
    });
    proba.rajz();
    let panel = proba.app.global::<HelyiMenuAllapot>().get_panel();
    let sorok = proba.panel_sorai(panel);
    let rendezes = proba.keresd(&sorok, "folderMenuSortBy")?;
    let (alpanel, gyerekek) =
        almenut_var(proba, &rendezes, "a helyi Rendezés almenü nem nyílt meg")?;
    let elso = gyerekek.first().cloned().ok_or("üres a Rendezés almenü")?;
    if proba.app.global::<MenuAllapot>().get_al1() != alpanel {
        return Err("a helyi Rendezés almenü nem maradt nyitva".to_owned());
    }
    Ok((proba.rajz(), elso))
}

#[test]
fn a_nyitott_helyi_rendezes_almenu_ot_szazalek_alatt_egyezik_a_picasapyval() -> Result<(), String> {
    let referencia_ut = crate::kepernyokep::picasapy_referencia_fajl(
        "picasapy-mappa-rendezes/rendezes-almenu.png",
    )?;
    let referencia = image::open(&referencia_ut)
        .map_err(|hiba| format!("{} nem olvasható: {hiba}", referencia_ut.display()))?
        .into_rgb8();
    let (szelesseg, magassag) = referencia.dimensions();
    let munka = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.tmp/mappa-rendezes-935-kep");
    std::fs::create_dir_all(&munka).map_err(|hiba| hiba.to_string())?;
    let proba = Proba::uj_magassag(680)?;

    for ablakmagassag in [675, 680, 685] {
        proba
            .ablak
            .set_size(slint::PhysicalSize::new(1000, ablakmagassag));
        let (puffer, elso) = helyi_rendezes_almenu_kepe(&proba)?;
        let x = (elso.x.floor() as u32)
            .checked_sub(1)
            .ok_or("a menü bal széle kilóg")?;
        let y = (elso.y.floor() as u32)
            .checked_sub(1)
            .ok_or("a menü teteje kilóg")?;
        let kep_magassag = ablakmagassag;
        let nyers: Vec<u8> = puffer
            .iter()
            .flat_map(|pont| [pont.r, pont.g, pont.b])
            .collect();
        let kep = RgbImage::from_raw(1000, kep_magassag, nyers)
            .ok_or("a próbapad puffere nem az ablak mérete")?;
        if x + szelesseg > kep.width() || y + magassag > kep.height() {
            return Err(format!(
                "a menükivágás kilóg az ablakból: {x},{y},{szelesseg}x{magassag}"
            ));
        }
        let resz = imageops::crop_imm(&kep, x, y, szelesseg, magassag).to_image();
        let rust_ut = munka.join(format!("almenu-{ablakmagassag}.png"));
        resz.save(&rust_ut).map_err(|hiba| hiba.to_string())?;
        let elteres = crate::kepernyokep::png_osszevetese(&rust_ut, &referencia_ut, 64)?;
        let sor = format!(
            "FELULETHUSEG: mappa-rendezes-almenu-{ablakmagassag} terulet={x},{y},{szelesseg}x{magassag} kuszob=64 eltero={}/{}\n",
            elteres.eltero_pixel, elteres.osszes_pixel
        );
        std::io::stdout()
            .write_all(sor.as_bytes())
            .map_err(|hiba| hiba.to_string())?;
        assert!(
            szelesseg >= 4 && magassag >= 4,
            "a mért terület nem fedi a menü tartalmát"
        );
        assert!(
            elteres.eltero_pixel * 100 <= elteres.osszes_pixel * 5,
            "a helyi Rendezés almenü eltérése meghaladja az 5%-ot: {}/{}",
            elteres.eltero_pixel,
            elteres.osszes_pixel
        );
        proba.app.global::<MenuAllapot>().invoke_zarj();
        proba.rajz();
    }
    Ok(())
}

fn kezisorrend_kiir(mappa: &Path, bejegyzesek: &[(&str, f64)]) -> Result<(), String> {
    let tartalom: String = bejegyzesek
        .iter()
        .map(|(nev, hely)| format!("[{nev}]\npriority={hely:.1}\n"))
        .collect();
    std::fs::write(mappa.join(".picasa.ini"), tartalom).map_err(|hiba| hiba.to_string())
}

#[test]
fn a_mappa_rendezese_valodi_kattintassal_parancsot_ad() -> Result<(), String> {
    let proba = Proba::uj()?;
    let alap = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../.tmp")
        .join(format!("picarust-935-kattintas-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&alap);
    let mappa = alap.join("kepek");
    let masik = alap.join("masik");
    let irhatatlan = alap.join("irhatatlan");
    let ures = alap.join("ures");
    for mappa in [&mappa, &masik, &irhatatlan, &ures] {
        std::fs::create_dir_all(mappa).map_err(|hiba| hiba.to_string())?;
    }
    std::fs::create_dir(irhatatlan.join(".picasa.ini")).map_err(|hiba| hiba.to_string())?;
    let keszit = |mappa: &Path, kepek: &[(&str, u64)]| -> Result<pr_scan::Mappa, String> {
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
        keszit(&ures, &[])?,
    ];
    index.frissit(&mappak).map_err(|hiba| hiba.to_string())?;
    let szin_jeloltek = index
        .szinindex_jeloltek()
        .map_err(|hiba| hiba.to_string())?;
    let tokenek = szin_jeloltek
        .iter()
        .cloned()
        .map(|kep| (kep, vec!["red".to_owned()]))
        .collect::<Vec<_>>();
    index
        .szintokeneket_tarol(&tokenek)
        .map_err(|hiba| hiba.to_string())?;
    let szinek = index
        .atlagos_szin_jeloltek()
        .map_err(|hiba| hiba.to_string())?
        .into_iter()
        .map(|kep| {
            let nev = kep
                .ut
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let szin: u32 = if nev == "c.jpg" {
                0xff00_ff00
            } else {
                0xffff_0000
            };
            (kep, i64::from(szin))
        })
        .collect::<Vec<_>>();
    index
        .atlagos_szineket_tarol(&szinek)
        .map_err(|hiba| hiba.to_string())?;
    drop(index);
    let index = pr_index::Index::megnyit(&alap.join(crate::munkasok::INDEX_FAJL))
        .map_err(|hiba| hiba.to_string())?;
    let masik_sorok = index
        .mappa_rendezesi_index(&masik)
        .map_err(|hiba| hiba.to_string())?;
    if masik_sorok.len() != 2 {
        return Err(format!(
            "a helyi próba mappája nem került az indexbe: {masik_sorok:?}"
        ));
    }
    drop(index);
    let regi_ini = "[b2.jpg]\npriority=3.0\n[a10.jpg]\npriority=2.0\n[a2.jpg]\npriority=1.0\n";
    std::fs::write(mappa.join(".picasa.ini"), regi_ini).map_err(|hiba| hiba.to_string())?;
    let mut mappak: Vec<crate::MappaElem> = proba.app.get_mappak().iter().collect();
    for (elem, ut) in mappak.iter_mut().zip([&mappa, &masik, &irhatatlan, &ures]) {
        elem.ut = ut.to_string_lossy().into_owned().into();
    }
    proba
        .app
        .set_mappak(slint::ModelRc::new(slint::VecModel::from(mappak)));
    proba.app.set_aktiv_mappa(0);
    let (ki, tar) = std::sync::mpsc::channel();
    let _orzo = crate::felulet::mappa_rendezes_felulet::bekot(ki, alap.clone(), None);

    for (index, (azonosito, vart)) in [
        ("menuFolderSortByDate", ["a2.jpg", "a10.jpg", "b2.jpg"]),
        ("menuFolderSortByName", ["a2.jpg", "a10.jpg", "b2.jpg"]),
        ("menuFolderSortBySize", ["a10.jpg", "a2.jpg", "b2.jpg"]),
    ]
    .into_iter()
    .enumerate()
    {
        if index > 0 {
            std::fs::remove_file(mappa.join(".picasa.ini")).map_err(|hiba| hiba.to_string())?;
        }
        menupont_kattintas(&proba, azonosito, false, None)?;
        esemeny_var(&tar, &vart)?;
        ini_var(&mappa, &vart)?;
    }
    assert_eq!(
        std::fs::read_to_string(mappa.join(".picasa.ini.bak")).map_err(|hiba| hiba.to_string())?,
        regi_ini
    );
    kezisorrend_kiir(
        &mappa,
        &[("b2.jpg", 1.0), ("a2.jpg", 2.0), ("a10.jpg", 3.0)],
    )?;
    menupont_kattintas(&proba, "menuFolderSortReverse", false, None)?;
    esemeny_var(&tar, &["a10.jpg", "a2.jpg", "b2.jpg"])?;
    ini_var(&mappa, &["a10.jpg", "a2.jpg", "b2.jpg"])?;

    for (azonosito, vart, prioritas) in [
        ("folderMenuSortByName", ["c.jpg", "d.jpg"], None),
        ("folderMenuSortByDate", ["c.jpg", "d.jpg"], None),
        ("folderMenuSortBySize", ["d.jpg", "c.jpg"], None),
        ("folderMenuSortByColor", ["d.jpg", "c.jpg"], None),
        (
            "folderMenuSortByPriority",
            ["c.jpg", "d.jpg"],
            Some([("c.jpg", 1.0), ("d.jpg", 2.0)]),
        ),
        (
            "folderMenuSortReverse",
            ["d.jpg", "c.jpg"],
            Some([("c.jpg", 1.0), ("d.jpg", 2.0)]),
        ),
    ] {
        let ini = masik.join(".picasa.ini");
        if ini.exists() {
            std::fs::remove_file(&ini).map_err(|hiba| hiba.to_string())?;
        }
        if let Some(prioritas) = prioritas {
            kezisorrend_kiir(&masik, &prioritas)?;
        }
        menupont_kattintas(&proba, azonosito, true, Some(&masik))?;
        esemeny_var(&tar, &vart)?;
        ini_var(&masik, &vart)?;
    }

    proba.app.set_aktiv_mappa(2);
    menupont_kattintas(&proba, "menuFolderSortBySize", false, None)?;
    let esemeny = tar
        .recv_timeout(Duration::from_secs(5))
        .map_err(|hiba| hiba.to_string())?;
    let FeluletiEsemeny::MappaRendezesHiba(hibasav) = esemeny else {
        return Err("írási hibánál nem hibasáv esemény érkezett".to_owned());
    };
    assert!(
        hibasav.contains(&irhatatlan.display().to_string()),
        "{hibasav}"
    );
    crate::felulet::racs_felulet::mappa_rendezes_hiba(&proba.app, hibasav);
    assert!(proba
        .app
        .global::<HibasavAllapot>()
        .get_szoveg()
        .to_string()
        .contains(&irhatatlan.display().to_string()));
    assert!(
        tar.try_recv().is_err(),
        "írási hibánál a rács nem kap kész eseményt"
    );
    let regi: Vec<String> = pr_scan::mappa_beolvas(&irhatatlan)
        .fotok
        .iter()
        .filter_map(|foto| {
            foto.ut
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
        })
        .collect();
    assert_eq!(regi, ["a.jpg", "b.jpg"]);
    assert!(!irhatatlan.join(".picasa.ini.bak").exists());
    proba.app.set_aktiv_mappa(3);
    menupont_kattintas(&proba, "menuFolderSortByName", false, None)?;
    drop(_orzo);
    assert!(
        !ures.join(".picasa.ini").exists(),
        "az üres mappa nem ír ini-t"
    );
    assert!(
        tar.try_recv().is_err(),
        "üres mappánál nem jön rendezési esemény"
    );
    Ok(())
}
