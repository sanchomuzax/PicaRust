//! A #904 záró megjegyzésének visszamaradt felületi esetei.

use super::*;

const EGY: &str = "[Picasa]\r\nP2category=Egy\r\n";
const KETTO: &str = "[Picasa]\r\nP2category=Kettő\r\n";
const UTAZAS: &str = "[Picasa]\r\nP2category=Utazás\r\n";

fn albumos_kep(kategoria: &str) -> String {
    format!(
        "[Picasa]\r\nP2category={kategoria}\r\n[.album:alb1]\r\nname=Nyár\r\ntoken=alb1\r\n[kep.jpg]\r\nalbums=alb1\r\n"
    )
}

fn exportaltak(p: &Proba) -> Vec<String> {
    p.app
        .global::<ProjektAllapot>()
        .get_mappak()
        .iter()
        .map(|sor| sor.nev.to_string())
        .collect()
}

fn pipa_kepppontok(kep: &RgbImage, (x, y): (f32, f32)) -> usize {
    let (bal, teteje) = ((x - 12.0).round() as u32, (y - 14.5).round() as u32);
    let hatter = *kep.get_pixel(bal + 3, teteje + 14);
    (0..10)
        .flat_map(|dx| (0..8).map(move |dy| (bal + 6 + dx, teteje + 10 + dy)))
        .filter(|&(px, py)| *kep.get_pixel(px, py) != hatter)
        .count()
}

fn lecsendesit(p: &mut Proba) {
    for _ in 0..60 {
        p.kezelo.utem(&p.app);
        p.rajzol();
    }
}

/// Futó program egy képtáron kívüli, nyilvántartott exportcéllal és annak ini-jével.
struct KulsoCel {
    proba: Proba,
    cel: PathBuf,
    /// A sor közepe, ahol a menü kérhető.
    pont: (f32, f32),
    _mappak: [TesztGyorstar; 2],
}

fn kulso_exportcel(nev: &str, ini: &str) -> Result<KulsoCel, String> {
    let gyoker = keptar(nev, [Some(UTAZAS), None])?;
    let gyorstar = TesztGyorstar::uj(&format!("{nev}-adat"))?;
    let cel = gyorstar.0.join("export-cel");
    std::fs::create_dir_all(&cel).map_err(|hiba| hiba.to_string())?;
    std::fs::write(cel.join(".picasa.ini"), ini).map_err(|hiba| hiba.to_string())?;
    let tarolt = cel
        .to_string_lossy()
        .replace('%', "%25")
        .replace('|', "%7C")
        .replace(' ', "%20")
        .replace('\n', "%0A")
        .replace('\r', "%0D");
    crate::beallitas_tar::kiir(
        &gyorstar.0,
        &[(
            "export/exportedfolders",
            crate::mappalista_nezet::TaroltErtek::Szoveg(tarolt),
        )],
    )?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0)?;
    proba.var("a külső exportcél sora", |p| {
        exportaltak(p) == ["export-cel"]
    })?;
    let pont = (60.0, proba.app.get_mappafejlec_y() - 11.0);
    Ok(KulsoCel {
        proba,
        cel,
        pont,
        _mappak: [gyoker, gyorstar],
    })
}

/// A képtáron kívüli rejtett mappán a menü felirata és a hatása egyezik.
#[test]
fn gyujtemeny_904z_a_rejtett_kulso_exportcel_a_menubol_megjelenitheto() -> Eredmeny904 {
    let KulsoCel {
        mut proba,
        cel,
        pont,
        _mappak,
    } = kulso_exportcel(
        "904z-export-rejtett",
        "[Picasa]\r\nP2category=Hidden Folders\r\n",
    )?;
    proba.menusorok.borrow_mut().clear();
    proba.kattint(pont, PointerEventButton::Right);
    proba.var("a megjelenítés tétele látszik", |p| {
        p.menusor("Mappa megjelenítése").is_ok()
    })?;
    proba.kattint(
        proba.menusor("Mappa megjelenítése")?,
        PointerEventButton::Left,
    );
    proba.var("a rejtett besorolás eltűnt az ini-ből", |_| {
        std::fs::read_to_string(cel.join(".picasa.ini"))
            .is_ok_and(|tartalom| tartalom.contains("P2category=Folders on Disk"))
    })
}

#[test]
fn gyujtemeny_904z_a_nem_listazott_exportcel_ini_besorolasat_pipalja() -> Eredmeny904 {
    let KulsoCel {
        mut proba,
        cel,
        pont,
        _mappak,
    } = kulso_exportcel("904z-export-kulso", UTAZAS)?;
    assert!(!proba.lista().contains(&"export-cel".to_owned()));

    proba.menusorok.borrow_mut().clear();
    proba.kattint(pont, PointerEventButton::Right);
    proba.var("az áthelyezés menü megnyílik", |p| {
        p.menusor("Áthelyezés gyűjteménybe").is_ok()
    })?;
    proba.kattint(
        proba.menusor("Áthelyezés gyűjteménybe")?,
        PointerEventButton::Left,
    );
    lecsendesit(&mut proba);
    let kep = proba.kep();
    let utazas = pipa_kepppontok(&kep, proba.menusor("Utazás")?);
    let mappak = pipa_kepppontok(&kep, proba.menusor("Mappák")?);
    assert!(utazas >= 20, "az Utazás pipa nem látszik: {utazas}");
    assert_eq!(mappak, 0, "a Mappák pipa nem lehet aktív: {mappak}");

    proba.billentyu(Key::Escape.into());
    proba.billentyu(Key::Escape.into());
    std::fs::write(
        cel.join(".picasa.ini"),
        "[Picasa]\r\nP2category=Other Stuff\r\n",
    )
    .map_err(|hiba| hiba.to_string())?;
    proba.menusorok.borrow_mut().clear();
    proba.kattint(pont, PointerEventButton::Right);
    proba.var("a frissen olvasott menü megnyílik", |p| {
        p.menusor("Áthelyezés gyűjteménybe").is_ok()
    })?;
    proba.kattint(
        proba.menusor("Áthelyezés gyűjteménybe")?,
        PointerEventButton::Left,
    );
    lecsendesit(&mut proba);
    let kep = proba.kep();
    let egyebek = pipa_kepppontok(&kep, proba.menusor("Egyebek")?);
    assert!(
        egyebek >= 20,
        "a friss külső besorolás pipája hiányzik: {egyebek}"
    );

    proba.kattint(proba.menusor("Mappák")?, PointerEventButton::Left);
    let cel_ini = cel.clone();
    proba.var("a külső cél visszakerül a Mappákba", move |_| {
        std::fs::read_to_string(cel_ini.join(".picasa.ini"))
            .is_ok_and(|tartalom| !tartalom.contains("P2category"))
    })?;
    Ok(())
}

#[test]
fn gyujtemeny_904z_atnevezes_utan_a_szakasz_kibontva_jelenik_meg() -> Eredmeny904 {
    let gyoker = keptar("904z-atnevezett-kibont", [Some(EGY), Some(KETTO)])?;
    let gyorstar = TesztGyorstar::uj("904z-atnevezett-kibont-adat")?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0)?;
    proba.var("a két gyűjtemény", |p| {
        p.gyujtemenyek() == ["#Egy (1)", "  2025-tel", "#Kettő (1)", "  2026-nyar"]
    })?;

    // a rövid név mellett a sor közepén már a bezáró jelző áll: a névre kattint
    let y = proba.sor_kozepe("collection", "Egy")?.1;
    proba.kattint((25.0, y), PointerEventButton::Left);
    assert!(!proba.bezart("Egy"), "a kattintás becsuk, nem bezár");
    assert_eq!(
        proba.gyujtemenyek(),
        ["#Egy (1)", "#Kettő (1)", "  2026-nyar"]
    );
    proba.menubol("collection", "Egy", &["Gyűjtemény átnevezése..."])?;
    proba.gepel(" utazás");
    proba.billentyu(Key::Return.into());
    proba.var("az átnevezett szakasz nyitva", |p| {
        p.gyujtemenyek() == ["#Egy utazás (1)", "  2025-tel", "#Kettő (1)", "  2026-nyar"]
    })?;

    // a bezárt állapot az átnevezést is túléli (PicasaPy `rename_collection`)
    proba.jelzore_kattint("Egy utazás")?;
    assert!(proba.bezart("Egy utazás"));
    proba.menubol("collection", "Egy utazás", &["Gyűjtemény átnevezése..."])?;
    proba.gepel(" 2");
    proba.billentyu(Key::Return.into());
    proba.var("az átnevezett gyűjtemény zárva marad", |p| {
        p.bezart("Egy utazás 2")
    })
}

#[test]
fn gyujtemeny_904z_az_utolso_lathato_albumkep_bezarasakor_kerdez() -> Eredmeny904 {
    let elso =
        format!("{EGY}[.album:alb1]\r\nname=Nyár\r\ntoken=alb1\r\n[kep.jpg]\r\nalbums=alb1\r\n");
    let gyoker = keptar("904z-album-zaras", [Some(&elso), Some(KETTO)])?;
    let gyorstar = TesztGyorstar::uj("904z-album-zaras-adat")?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0)?;
    proba.app.invoke_album_valasztva("alb1".into());
    proba.var("az album egy képe", |p| p.lathato() == 1)?;
    proba.jelzore_kattint("Egy")?;
    assert_eq!(proba.parbeszed(), GyujtemenyParbeszedFajta::Bezaras);
    assert!(!proba.bezart("Egy"));
    Ok(())
}

#[test]
fn gyujtemeny_904z_az_utolso_lathato_keresesi_kep_bezarasakor_kerdez() -> Eredmeny904 {
    let gyoker = keptar("904z-kereses-zaras", [Some(EGY), Some(KETTO)])?;
    let egyedi = gyoker.0.join("2025-tel").join("egyedi-talalat.png");
    RgbImage::from_pixel(32, 24, Rgb([120, 160, 210]))
        .save(&egyedi)
        .map_err(|hiba| hiba.to_string())?;
    let gyorstar = TesztGyorstar::uj("904z-kereses-zaras-adat")?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0)?;
    proba.var("a képtár beolvasása", |p| p.lathato() == 3)?;
    proba.kezelo.inditsd_a_keresot(&proba.app, &gyorstar.0);
    let mappak = ["2025-tel", "2026-nyar"].map(|nev| {
        let ut = gyoker.0.join(nev);
        let fotok = proba
            .kezelo
            .allapot
            .borrow()
            .fotok
            .iter()
            .filter(|foto| foto.ut.parent() == Some(ut.as_path()))
            .cloned()
            .collect();
        crate::munkasok::Mappa {
            ut,
            nev: nev.to_owned(),
            fotok,
        }
    });
    proba
        .kezelo
        .kereses
        .borrow_mut()
        .mappak_valtoztak(mappak.into());
    proba.kezelo.keress(&proba.app, "egyedi");
    proba
        .var("a keresés egy képe", |p| p.lathato() == 1)
        .map_err(|hiba| {
            let keresoszoveg = proba
                .app
                .global::<crate::felulet_generalt::KeresoAllapot>()
                .get_szoveg()
                .to_string();
            let allapot = proba.kezelo.allapot.borrow();
            let lathato_fajlok: Vec<_> = allapot
                .fotok
                .iter()
                .enumerate()
                .filter(|(id, _)| allapot.foto_helye(*id).is_some())
                .filter_map(|(_, foto)| foto.ut.file_name().map(|nev| nev.to_string_lossy()))
                .map(|nev| nev.into_owned())
                .collect();
            format!(
                "{hiba}; lathato={}; keresoszoveg={keresoszoveg:?}; racsfajlok={lathato_fajlok:?}; sorok={:?}",
                allapot.lathato_db(),
                proba.sorok()
            )
        })?;
    proba.jelzore_kattint("Egy")?;
    assert_eq!(proba.parbeszed(), GyujtemenyParbeszedFajta::Bezaras);
    assert!(!proba.bezart("Egy"));
    Ok(())
}

#[test]
fn gyujtemeny_904z_album_nezetben_a_masik_gyujtemeny_kepe_lathato_marad() -> Eredmeny904 {
    let egy = albumos_kep("Egy");
    let ketto = albumos_kep("Kettő");
    let gyoker = keptar("904z-album-masik-lathato", [Some(&egy), Some(&ketto)])?;
    let gyorstar = TesztGyorstar::uj("904z-album-masik-lathato-adat")?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0)?;
    proba.app.invoke_album_valasztva("alb1".into());
    proba.var("az album mindkét képe", |p| p.lathato() == 2)?;

    proba.jelzore_kattint("Egy")?;
    assert_eq!(proba.parbeszed(), GyujtemenyParbeszedFajta::Nincs);
    assert!(proba.bezart("Egy"));
    assert_eq!(proba.lathato(), 1);
    Ok(())
}

#[test]
fn gyujtemeny_904z_keresesben_a_masik_gyujtemeny_kepe_lathato_marad() -> Eredmeny904 {
    let gyoker = keptar("904z-kereses-masik-lathato", [Some(EGY), Some(KETTO)])?;
    for mappa in ["2025-tel", "2026-nyar"] {
        let ut = gyoker.0.join(mappa).join("egyedi-talalat.png");
        RgbImage::from_pixel(32, 24, Rgb([120, 160, 210]))
            .save(ut)
            .map_err(|hiba| hiba.to_string())?;
    }
    let gyorstar = TesztGyorstar::uj("904z-kereses-masik-lathato-adat")?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0)?;
    proba.var("a képtár beolvasása", |p| p.lathato() == 4)?;
    proba.kezelo.inditsd_a_keresot(&proba.app, &gyorstar.0);
    let mappak = ["2025-tel", "2026-nyar"].map(|nev| {
        let ut = gyoker.0.join(nev);
        let fotok = proba
            .kezelo
            .allapot
            .borrow()
            .fotok
            .iter()
            .filter(|foto| foto.ut.parent() == Some(ut.as_path()))
            .cloned()
            .collect();
        crate::munkasok::Mappa {
            ut,
            nev: nev.to_owned(),
            fotok,
        }
    });
    proba
        .kezelo
        .kereses
        .borrow_mut()
        .mappak_valtoztak(mappak.into());
    proba.kezelo.keress(&proba.app, "egyedi");
    proba
        .var("a keresés mindkét képe", |p| p.lathato() == 2)
        .map_err(|hiba| {
            let szoveg = proba
                .app
                .global::<crate::felulet_generalt::KeresoAllapot>()
                .get_szoveg()
                .to_string();
            format!("{hiba}; keresoszoveg={szoveg:?}; sorok={:?}", proba.sorok())
        })?;

    proba.jelzore_kattint("Egy")?;
    assert_eq!(proba.parbeszed(), GyujtemenyParbeszedFajta::Nincs);
    assert!(proba.bezart("Egy"));
    assert_eq!(proba.lathato(), 1);
    Ok(())
}
