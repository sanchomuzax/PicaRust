//! A beépített célok, a fő fejléc, a bezárt gyűjtemény, a kérdések billentyűi és a hibás írás
//! (#904) a valódi `Kezelo`-n, valódi egérrel és billentyűvel.

use super::*;

use crate::felulet_generalt::RejtettJelszoAllapot;
use crate::DiavetitesAllapot;

const UTAZAS: &str = "[Picasa]\r\nP2category=Utazás\r\n";
const ATHELYEZES: &str = "Áthelyezés gyűjteménybe";
// a hasáb-kivágás megengedett eltérése; az ellenpróba köti a hibához (mért jó érték 3,7 %,
// egyetlen hiányzó sorral 4,9 %)
const HASAB_KUSZOB: f64 = 0.042;

fn projekt_db(p: &Proba) -> usize {
    p.app
        .global::<ProjektAllapot>()
        .get_projekt_mappak()
        .row_count()
}

fn egyeb_db(p: &Proba) -> usize {
    p.app
        .global::<ProjektAllapot>()
        .get_egyeb_mappak()
        .row_count()
}

/// A jobb kattintás a megadott ponton, majd a menüútvonal tételein bal kattintás.
fn pontrol(p: &mut Proba, pont: (f32, f32), utvonal: &[&str]) -> Eredmeny904 {
    p.menusorok.borrow_mut().clear();
    p.kattint(pont, PointerEventButton::Right);
    for felirat in utvonal {
        // a listán nem szereplő mappa menüje a besorolás beolvasása után nyílik (#904)
        p.var("a helyi menüsor", |p| p.menusor(felirat).is_ok())?;
        let tetel = p.menusor(felirat)?;
        p.kattint(tetel, PointerEventButton::Left);
    }
    Ok(())
}

/// A `.picasa.ini` helyére mappa kerül: a besorolás onnantól nem írható le.
fn irhatatlanna(gyoker: &Path, mappa: &str) -> Eredmeny904 {
    let ini = gyoker.join(mappa).join(".picasa.ini");
    std::fs::remove_file(&ini).map_err(|h| h.to_string())?;
    std::fs::create_dir(&ini).map_err(|h| h.to_string())
}

fn hibasav(p: &Proba) -> String {
    p.app.global::<HibasavAllapot>().get_szoveg().into()
}

/// Két, egy-egy gyűjteménybe sorolt mappa indítása.
fn ket_gyujtemennyel(
    nev: &str,
    elso: &str,
    masodik: &str,
) -> Result<(TesztGyorstar, TesztGyorstar, Proba), String> {
    let ini = |k: &str| format!("[Picasa]\r\nP2category={k}\r\n");
    let gyoker = keptar(nev, [Some(&ini(elso)), Some(&ini(masodik))])?;
    let gyorstar = TesztGyorstar::uj(&format!("{nev}-adat"))?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0)?;
    proba.var("a gyűjtemények betöltése", |p| {
        p.gyujtemenyek()
            .iter()
            .filter(|sor| sor.starts_with("  "))
            .count()
            == 2
    })?;
    Ok((gyoker, gyorstar, proba))
}

#[test]
fn gyujtemeny_904_projektek_es_egyebek_a_menubol_es_vissza() -> Eredmeny904 {
    let gyoker = keptar("904-projektek", [None, None])?;
    let gyorstar = TesztGyorstar::uj("904-projektek-adat")?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0)?;
    let ketto = ["2025-tel", "2026-nyar"];

    // Projektek: a mappa a Mappák listájáról a Projektek alá kerül, a becsukott szakasz kinyílik
    proba.app.global::<ProjektAllapot>().set_csukva(true);
    proba.menubol("folder", "2025-tel", &[ATHELYEZES, "Projektek"])?;
    proba.var("a mappa a Projektek alatt", |p| {
        projekt_db(p) == 1 && p.lista() == ["2026-nyar"]
    })?;
    assert!(ini(&gyoker.0, "2025-tel").contains("P2category=Projects (internal)"));
    assert!(!proba.app.global::<ProjektAllapot>().get_csukva());
    // a Projektek egyetlen sora közvetlenül a Mappák fejléce fölött áll; onnan vissza
    let sor = (60.0, proba.app.get_mappafejlec_y() - 11.0);
    pontrol(&mut proba, sor, &[ATHELYEZES, "Mappák"])?;
    proba.var("vissza a Projektekből", |p| {
        projekt_db(p) == 0 && p.lista() == ketto
    })?;
    // mint a PicasaPy-ban: a „Mappák” célpont a besorolást törli
    assert!(!ini(&gyoker.0, "2025-tel").contains("P2category"));

    // Egyebek: csukva indul, az áthelyezés és a fejléce is nyitja, az állapot mentődik
    assert!(proba.app.global::<ProjektAllapot>().get_egyeb_csukva());
    proba.menubol("folder", "2025-tel", &[ATHELYEZES, "Egyebek"])?;
    proba.var("a mappa az Egyebek alatt", |p| {
        egyeb_db(p) == 1 && p.lista() == ["2026-nyar"]
    })?;
    assert!(ini(&gyoker.0, "2025-tel").contains("P2category=Other Stuff"));
    assert!(!proba.app.global::<ProjektAllapot>().get_egyeb_csukva());
    proba.mentes_bevarasa();
    let csukott = || {
        crate::beallitas_tar::beolvas(&gyorstar.0)
            .opciok
            .gyujtemenyek
            .egyeb_csukott
    };
    assert_eq!(csukott().as_deref(), Some("false"));
    let teteje = proba.sor_teteje(proba.mappak().len());
    for vart in [true, false] {
        proba.kattint((60.0, teteje + 11.0), PointerEventButton::Left);
        assert_eq!(
            proba.app.global::<ProjektAllapot>().get_egyeb_csukva(),
            vart
        );
        proba.mentes_bevarasa();
        assert_eq!(csukott(), Some(vart.to_string()));
    }
    pontrol(&mut proba, (60.0, teteje + 33.0), &[ATHELYEZES, "Mappák"])?;
    proba.var("vissza az Egyebekből", |p| {
        egyeb_db(p) == 0 && p.lista() == ketto
    })
}

#[test]
fn gyujtemeny_904_rejtett_mappak_elrejti_es_a_megjelenites_visszahozza() -> Eredmeny904 {
    let gyoker = keptar("904-rejtett", [None, None])?;
    let gyorstar = TesztGyorstar::uj("904-rejtett-adat")?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0)?;
    proba.var("a két kép", |p| p.lathato() == 2)?;

    proba.menubol("folder", "2025-tel", &[ATHELYEZES, "Rejtett mappák"])?;
    proba.var("a mappa elrejtve", |p| {
        p.lista() == ["2026-nyar"] && p.lathato() == 1
    })?;
    assert!(ini(&gyoker.0, "2025-tel").contains("P2category=Hidden Folders"));

    // a Rejtett képek bekapcsolva: a mappa újra a listán, a menüje megjelenítést kínál
    proba
        .app
        .invoke_nezet_menu_valasztva("menuViewHidden".into());
    proba.var("a rejtett mappa a listán", |p| {
        p.lista() == ["2025-tel", "2026-nyar"]
    })?;
    proba.menubol("folder", "2025-tel", &["Mappa megjelenítése"])?;
    let tel = gyoker.0.clone();
    proba.var("a besorolás visszaállt", move |_| {
        ini(&tel, "2025-tel").contains("P2category=Folders on Disk")
    })?;
    proba
        .app
        .invoke_nezet_menu_valasztva("menuViewHidden".into());
    proba.var("rejtett nézet nélkül is látszik", |p| {
        p.lista() == ["2025-tel", "2026-nyar"] && p.lathato() == 2
    })
}

#[test]
fn gyujtemeny_904_a_fo_fejlec_csukasa_a_sajat_gyujtemenyt_meghagyja() -> Eredmeny904 {
    let gyoker = keptar("904-fejlec", [Some(UTAZAS), None])?;
    let gyorstar = TesztGyorstar::uj("904-fejlec-adat")?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0)?;
    let sajat = ["#Utazás (1)", "  2025-tel"];
    proba.var("a gyűjtemény", |p| p.gyujtemenyek() == sajat)?;

    for nezet in ["menuViewFlatFolderView", "menuViewTreeView"] {
        proba.app.invoke_nezet_menu_valasztva(nezet.into());
        proba.var("a nézet", |p| {
            p.app.get_fa_nezet() == (nezet == "menuViewTreeView") && !p.lista().is_empty()
        })?;
        assert_eq!(proba.gyujtemenyek(), sajat, "{nezet}");

        let fo_fejlec = (60.0, proba.app.get_mappafejlec_y() + 11.0);
        proba.kattint(fo_fejlec, PointerEventButton::Left);
        proba.var("a mappák becsukva", |p| p.lista().is_empty())?;
        assert_eq!(proba.gyujtemenyek(), sajat, "{nezet}");
        // a gyűjtemény sora látszik is: a fejlécére kattintva becsukható
        let sajat_fejlec = proba.sor_kozepe("collection", "Utazás")?;
        proba.kattint(sajat_fejlec, PointerEventButton::Left);
        assert_eq!(proba.gyujtemenyek(), ["#Utazás (1)"], "{nezet}");
        // két külön kattintás: a gyors kettő dupla kattintás, egyetlen váltás
        std::thread::sleep(Duration::from_millis(600));
        proba.kattint(sajat_fejlec, PointerEventButton::Left);
        assert_eq!(proba.gyujtemenyek(), sajat, "{nezet}");

        let fo_fejlec = (60.0, proba.app.get_mappafejlec_y() + 11.0);
        proba.kattint(fo_fejlec, PointerEventButton::Left);
        proba.var("a mappák kinyitva", |p| !p.lista().is_empty())?;
    }
    Ok(())
}

#[test]
fn gyujtemeny_904_a_bezart_gyujtemeny_kepe_az_albumbol_es_a_diavetitesbol_is_kimarad() -> Eredmeny904
{
    let tartalom = |kategoria: &str| {
        format!(
            "[Picasa]\r\nP2category={kategoria}\r\n[.album:alb1]\r\nname=Közös\r\n\
             token=alb1\r\n[kep.jpg]\r\nalbums=alb1\r\n"
        )
    };
    let gyoker = keptar(
        "904-album",
        [Some(&tartalom("Egy")), Some(&tartalom("Kettő"))],
    )?;
    let gyorstar = TesztGyorstar::uj("904-album-adat")?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0)?;
    proba.var("a két gyűjtemény", |p| {
        p.gyujtemenyek().len() == 4 && p.lathato() == 2
    })?;
    proba.jelzore_kattint("Egy")?;
    proba.var("a bezárt gyűjtemény képe eltűnt", |p| p.lathato() == 1)?;

    proba.app.invoke_album_valasztva("alb1".into());
    proba.var("az album nézete", |p| {
        p.kezelo.oldalsav_kezelo.borrow().albumok.aktiv_e()
    })?;
    assert_eq!(proba.lathato(), 1, "az albumban a bezárt képe sem látszik");

    let vetites = proba.app.global::<DiavetitesAllapot>();
    vetites.invoke_indits();
    assert!(vetites.get_nyitva());
    assert_eq!(vetites.get_darab(), 1);
    vetites.invoke_kilepes();
    Ok(())
}

#[test]
fn gyujtemeny_904_a_kerdes_gombjain_tab_utan_hat_az_enter() -> Eredmeny904 {
    let (gyoker, _gyorstar, mut proba) = ket_gyujtemennyel("904-enter", "Egy", "Kettő")?;
    let torles = ["Gyűjtemény eltávolítása"];

    // frissen nyitva nincs aktív gomb, a jelölőn sem tesz semmit az Enter
    proba.menubol("collection", "Egy", &torles)?;
    proba.billentyu(Key::Return.into());
    assert_eq!(proba.parbeszed(), GyujtemenyParbeszedFajta::Torles);
    proba.billentyu(Key::Tab.into());
    proba.billentyu(Key::Return.into());
    assert_eq!(proba.parbeszed(), GyujtemenyParbeszedFajta::Torles);
    // a Mégsén sem
    for _ in 0..3 {
        proba.billentyu(Key::Tab.into());
    }
    proba.billentyu(Key::Return.into());
    assert_eq!(proba.parbeszed(), GyujtemenyParbeszedFajta::Torles);
    // vissza a Nemre: bezár, nem töröl
    proba.billentyu(Key::Backtab.into());
    proba.billentyu(Key::Return.into());
    assert_eq!(proba.parbeszed(), GyujtemenyParbeszedFajta::Nincs);
    assert!(ini(&gyoker.0, "2025-tel").contains("P2category=Egy"));

    // frissen nyitva a Shift+Tab az Igenre lép, az Enter töröl
    proba.menubol("collection", "Egy", &torles)?;
    proba.billentyu(Key::Backtab.into());
    proba.billentyu(Key::Return.into());
    assert_eq!(proba.parbeszed(), GyujtemenyParbeszedFajta::Nincs);
    proba.var("a törlés", |p| {
        !p.sorok().iter().any(|sor| sor.starts_with("#Egy"))
    })?;
    assert!(ini(&gyoker.0, "2025-tel").contains("P2category=Folders on Disk"));
    Ok(())
}

#[test]
fn gyujtemeny_904_a_sajat_gyujtemeny_jelszo_tetele_szurke() -> Eredmeny904 {
    let (_gyoker, _gyorstar, mut proba) = ket_gyujtemennyel("904-jelszo", "Egy", "Kettő")?;
    proba.menubol("collection", "Egy", &["Jelszó megadása/módosítása..."])?;
    assert!(!proba.app.global::<RejtettJelszoAllapot>().get_nyitva());
    Ok(())
}

#[test]
fn gyujtemeny_904_reszben_sikertelen_torles_es_sikertelen_atnevezes() -> Eredmeny904 {
    let (gyoker, _gyorstar, mut proba) = ket_gyujtemennyel("904-torleshiba", "Utazás", "Utazás")?;
    irhatatlanna(&gyoker.0, "2026-nyar")?;
    let maradt = ["#Utazás (1)", "  2026-nyar"];

    proba.menubol("collection", "Utazás", &["Gyűjtemény eltávolítása"])?;
    proba.kattint(
        proba.torles_pontja(IGEN.0, IGEN.1),
        PointerEventButton::Left,
    );
    proba.var("a részleges törlés", |p| p.gyujtemenyek() == maradt)?;
    assert!(hibasav(&proba).contains("2026-nyar"));
    // az írási hibától a látható mappa nem lesz rejtett
    let rejtettek = proba.kezelo.oldalsav_kezelo.borrow().rejtett_mappak.clone();
    assert!(rejtettek.is_empty(), "{rejtettek:?}");
    assert!(ini(&gyoker.0, "2025-tel").contains("P2category=Folders on Disk"));

    proba.app.global::<HibasavAllapot>().set_szoveg("".into());
    proba.menubol("collection", "Utazás", &["Gyűjtemény átnevezése..."])?;
    proba.mindent_kijelol();
    proba.gepel("Más");
    proba.billentyu(Key::Return.into());
    proba.var("a hibaüzenet", |p| !hibasav(p).is_empty())?;
    assert_eq!(proba.gyujtemenyek(), maradt);
    Ok(())
}

#[test]
fn gyujtemeny_904_reszben_sikertelen_atnevezes_mindket_nevet_mutatja() -> Eredmeny904 {
    let (gyoker, _gyorstar, mut proba) = ket_gyujtemennyel("904-atnevhiba", "Utazás", "Utazás")?;
    irhatatlanna(&gyoker.0, "2026-nyar")?;

    proba.menubol("collection", "Utazás", &["Gyűjtemény átnevezése..."])?;
    proba.mindent_kijelol();
    proba.gepel("Más");
    proba.billentyu(Key::Return.into());
    proba.var("a részleges átnevezés", |p| {
        p.gyujtemenyek() == ["#Más (1)", "  2025-tel", "#Utazás (1)", "  2026-nyar"]
    })?;
    assert!(hibasav(&proba).contains("2026-nyar"));
    assert!(ini(&gyoker.0, "2025-tel").contains("P2category=Más"));
    Ok(())
}

#[test]
fn gyujtemeny_904_a_levalasztott_mappat_nem_hozza_letre() -> Eredmeny904 {
    let gyoker = keptar("904-levalasztott", [None, None])?;
    let gyorstar = TesztGyorstar::uj("904-levalasztott-adat")?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0)?;

    // a mappa a nyitott menü mellett tűnik el: ha előbb, a lista frissülése becsukhatja a menüt
    proba.menubol("folder", "2026-nyar", &[ATHELYEZES])?;
    let egyebek = proba.menusor("Egyebek")?;
    std::fs::remove_dir_all(gyoker.0.join("2026-nyar")).map_err(|h| h.to_string())?;
    proba.kattint(egyebek, PointerEventButton::Left);
    proba.var("a hibaüzenet", |p| hibasav(p).contains("2026-nyar"))?;
    // a lista cseréje a nyitott menüt bezárná, ezért a következő kattintás előtt megvárjuk
    proba.var("a leválasztott mappa sora eltűnt", |p| {
        p.lista() == ["2025-tel"]
    })?;
    assert!(!gyoker.0.join("2026-nyar").exists());
    assert_eq!(egyeb_db(&proba), 0);
    Ok(())
}

/// A teljes hasáb képtára, ahogy a referencia-előállítóé: minden szakaszba jut egy mappa.
fn oldalsav_keptar() -> Result<TesztGyorstar, String> {
    let gyoker = TesztGyorstar::uj("904-oldalsav")?;
    for (mappa, kategoria) in [
        ("2022-titkos", Some("Hidden Folders")),
        ("2023-projekt", Some("Projects (internal)")),
        ("2024-egyeb", Some("Other Stuff")),
        ("2025-tel", Some("Utazás")),
        ("2026-nyar", None),
    ] {
        let ut = gyoker.0.join(mappa);
        std::fs::create_dir_all(&ut).map_err(|h| h.to_string())?;
        RgbImage::from_pixel(320, 240, Rgb([120, 160, 210]))
            .save(ut.join("kep.jpg"))
            .map_err(|h| h.to_string())?;
        if let Some(kategoria) = kategoria {
            let ini = format!("[Picasa]\r\nP2category={kategoria}\r\n");
            std::fs::write(ut.join(".picasa.ini"), ini).map_err(|h| h.to_string())?;
        }
    }
    Ok(gyoker)
}

/// A hasáb egybefüggő kivágásának eltérő képpontjai a PicasaPy képétől.
fn hasab_elterese(
    proba: &Proba,
    teteje: u32,
    kimenet: &Path,
) -> Result<crate::kepernyokep::KepElteres, String> {
    let sajat = kimenet.join("picasapy-gyujtemeny-oldalsav.png");
    image::imageops::crop_imm(&proba.kep(), 0, teteje, 240, 242)
        .to_image()
        .save(&sajat)
        .map_err(|h| h.to_string())?;
    let referencia =
        picasapy_referencia_fajl("picasapy-gyujtemeny/picasapy-gyujtemeny-oldalsav.png")?;
    png_osszevetese(&sajat, &referencia, 64)
}

/// A hasáb egy sávjának eltérő és összes képpontja a PicasaPy képétől; a sáv a hasábkivágás
/// bal felső sarkához mérve (x, y, szélesség, magasság). Az egész hasáb 5 %-os küszöbe az
/// 1 képpontos függőleges eltolást átengedné.
fn sav_elterese(
    proba: &Proba,
    teteje: u32,
    kimenet: &Path,
    (x, y, szeles, magas): (u32, u32, u32, u32),
    kuszob: u8,
) -> Result<(usize, usize), String> {
    let referencia =
        picasapy_referencia_fajl("picasapy-gyujtemeny/picasapy-gyujtemeny-oldalsav.png")?;
    let minta = image::open(referencia)
        .map_err(|h| h.to_string())?
        .to_rgb8();
    let minta_ut = kimenet.join("sav-minta.png");
    let sajat_ut = kimenet.join("sav-sajat.png");
    image::imageops::crop_imm(&minta, x, y, szeles, magas)
        .to_image()
        .save(&minta_ut)
        .map_err(|h| h.to_string())?;
    image::imageops::crop_imm(&proba.kep(), x, teteje + y, szeles, magas)
        .to_image()
        .save(&sajat_ut)
        .map_err(|h| h.to_string())?;
    let elteres = png_osszevetese(&sajat_ut, &minta_ut, kuszob)?;
    Ok((elteres.eltero_pixel, elteres.osszes_pixel))
}

#[test]
fn gyujtemeny_904_az_oldalsav_szakaszsorrendje_egyezik_a_picasapy_kepevel() -> Eredmeny904 {
    let gyoker = oldalsav_keptar()?;
    let gyorstar = TesztGyorstar::uj("904-oldalsav-adat")?;
    let kimenet = TesztGyorstar::uj("904-oldalsav-kimenet")?;
    let mut proba = Proba::indit_mappakkal(&gyoker.0, &gyorstar.0, 4)?;
    for menu in ["menuViewHidden", "menuViewSortByName"] {
        proba.app.invoke_nezet_menu_valasztva(menu.into());
    }
    // név szerint, a rejtett mappa a saját csoportjában a lista végén
    let sorrend = [
        "2025-tel",
        "2026-nyar",
        "2022-titkos",
        "#Utazás (1)",
        "  2025-tel",
    ];
    proba.var("a rejtett mappa is a listán", |p| p.sorok() == sorrend)?;
    let teteje_egyeb = proba.sor_teteje(proba.mappak().len());
    proba.kattint((60.0, teteje_egyeb + 11.0), PointerEventButton::Left);
    let titkos = proba.sor_kozepe("folder", "2022-titkos")?;
    proba.kattint(titkos, PointerEventButton::Left);
    let position = LogicalPosition::new(600.0, 600.0);
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::PointerMoved { position });
    let eddig = Instant::now() + Duration::from_secs(2);
    proba.var("a bélyegképek", move |_| Instant::now() > eddig)?;

    // a Projektek fejléce és egy sora áll a Mappák fejléce fölött
    let teteje = (proba.app.get_mappafejlec_y() - 44.0).round() as u32;
    let elteres = hasab_elterese(&proba, teteje, &kimenet.0)?;
    let sor = format!(
        "FELULETHUSEG: oldalsav-szakaszok terulet=0,{teteje},240x242 kuszob=64 eltero={}/{}\n",
        elteres.eltero_pixel, elteres.osszes_pixel
    );
    std::io::Write::write_all(&mut std::io::stdout(), sor.as_bytes()).map_err(|h| h.to_string())?;
    // a lapos mappasorok felirata és a „Rejtett mappák” sor elválasztó vonala, képpontra
    let (betu, osszes) = sav_elterese(&proba, teteje, &kimenet.0, (4, 68, 146, 84), 64)?;
    let lapos = format!(
        "FELULETHUSEG: oldalsav-lapos-mappasorok terulet=4,{},146x84 kuszob=64 eltero={betu}/{osszes}\n",
        teteje + 68
    );
    std::io::Write::write_all(&mut std::io::stdout(), lapos.as_bytes())
        .map_err(|h| h.to_string())?;
    let (vonal, _) = sav_elterese(&proba, teteje, &kimenet.0, (100, 116, 130, 10), 16)?;

    // ellenpróba: egyetlen hiányzó sor (a becsukott saját gyűjteményé) már bukás
    let fejlec = proba.sor_kozepe("collection", "Utazás")?;
    proba.kattint(fejlec, PointerEventButton::Left);
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::PointerMoved { position });
    proba.rajzol();
    let hianyos = hasab_elterese(&proba, teteje, &kimenet.0)?;
    let ellenproba = format!(
        "ELLENPROBA: egy sorral kevesebb eltero={}/{}\n",
        hianyos.eltero_pixel, hianyos.osszes_pixel
    );
    std::io::Write::write_all(&mut std::io::stdout(), ellenproba.as_bytes())
        .map_err(|h| h.to_string())?;
    assert!(elteres.egyezik(HASAB_KUSZOB), "{sor}");
    assert!(betu <= 700 && vonal <= 20, "{lapos} vonal: {vonal}");
    assert!(!hianyos.egyezik(HASAB_KUSZOB), "{ellenproba}");
    Ok(())
}

/// Kivágásonként: a megengedett eltérő képpontok száma (a mért jó érték fölött kevéssel) és a
/// rontásban kitakart felirat helye a kivágáson belül (x, y, szélesség, magasság).
///
/// A kis kivágásokon az 5 % laza: egy hiányzó felirat is beleférhet, ezért szigorúbb keret kell.
fn keret_es_felirat(allapot: &str) -> Result<(usize, [u32; 4]), String> {
    match allapot {
        "gyujtemeny-fejlec" | "gyujtemeny-fejlec-zart" => Ok((180, [14, 3, 76, 16])),
        "gyujtemeny-mappasor" => Ok((150, [14, 3, 68, 16])),
        "uj-gyujtemeny" => Ok((700, [5, 37, 155, 15])),
        "foglalt-nev" => Ok((970, [5, 94, 196, 15])),
        "gyujtemeny-torles" => Ok((1500, [30, 75, 126, 15])),
        "gyujtemeny-bezaras" => Ok((3250, [5, 7, 202, 15])),
        _ => Err(format!("{allapot}: nincs képpontkeret")),
    }
}

/// A rontás: a felirat helyét a saját sorának háttérszíne tölti ki, mintha ki sem íródott volna.
fn felirat_nelkul(kep: &RgbImage, [x, y, szeles, magas]: [u32; 4]) -> RgbImage {
    let hatter_x = kep.width() - 12;
    RgbImage::from_fn(kep.width(), kep.height(), |px, py| {
        let takart = (x..x + szeles).contains(&px) && (y..y + magas).contains(&py);
        *kep.get_pixel(if takart { hatter_x } else { px }, py)
    })
}

/// Egy kivágás összevetése a PicasaPy offscreen képével. Bukik 5 % vagy a saját kerete fölött, és
/// akkor is, ha a felirat nélküli rontás beleférne a keretbe.
pub(super) fn hasonlit(
    kep: &RgbImage,
    allapot: &str,
    fajl: &str,
    (x, y, szeles, magas): (u32, u32, u32, u32),
    kimenet: &Path,
) -> Eredmeny904 {
    let (keret, felirat) = keret_es_felirat(allapot)?;
    let kivagas = image::imageops::crop_imm(kep, x, y, szeles, magas).to_image();
    let referencia = picasapy_referencia_fajl(&format!("picasapy-gyujtemeny/{fajl}"))?;
    let merd = |kep: &RgbImage, nev: String| {
        let ut = kimenet.join(nev);
        kep.save(&ut).map_err(|h| h.to_string())?;
        png_osszevetese(&ut, &referencia, 64)
    };
    let elteres = merd(&kivagas, fajl.to_owned())?;
    let rontas = merd(
        &felirat_nelkul(&kivagas, felirat),
        format!("rontott-{fajl}"),
    )?;
    let terulet = format!("terulet={x},{y},{szeles}x{magas} kuszob=64");
    let sor = format!(
        "FELULETHUSEG: {allapot} {terulet} eltero={}/{}\n\
         FELULETHUSEG-ELLENPROBA: {allapot} kuszob=64 eltero={} rontott={} keret={keret}\n",
        elteres.eltero_pixel, elteres.osszes_pixel, elteres.eltero_pixel, rontas.eltero_pixel
    );
    std::io::Write::write_all(&mut std::io::stdout(), sor.as_bytes()).map_err(|h| h.to_string())?;
    match elteres.egyezik(0.05) && elteres.eltero_pixel <= keret && rontas.eltero_pixel > keret {
        true => Ok(()),
        false => Err(format!(
            "{allapot}: kereten kívüli eltérés vagy vak keret: {sor}"
        )),
    }
}
