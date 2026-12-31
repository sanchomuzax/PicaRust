//! A #904 maradéka a valódi `Kezelo`-n: írási hiba, késve érkező beolvasás, talált nevek, utolsó
//! gyűjtemény, rejtett mappa menüje, beépített nevek, exportált képek, menüpipa, dupla kattintás,
//! fókuszkeret, törlés utáni újraindítás és az Időrend diavetítése.

use super::meres::{picasapy_keppel_osszevet, szin_befoglalo};
use super::*;

use crate::{DiavetitesAllapot, IdorendAllapot};

const ATHELYEZES: &str = "Áthelyezés gyűjteménybe";
const UTAZAS: &str = "[Picasa]\r\nP2category=Utazás\r\n";
const REJTETT: &str = "[Picasa]\r\nP2category=Hidden Folders\r\n";
/// A PicasaPy `hidden-move` üzenete (`picasapy_hu.ts`).
const REJTETT_NEM_HELYEZHETO: &str =
    "Rejtett mappa nem helyezhető át gyűjteménybe. Előbb szüntesse meg a rejtését.";

fn ini_iras(gyoker: &Path, mappa: &str, tartalom: &str) -> Eredmeny904 {
    std::fs::write(gyoker.join(mappa).join(".picasa.ini"), tartalom).map_err(|h| h.to_string())
}

fn hibasav(p: &Proba) -> String {
    p.app.global::<HibasavAllapot>().get_szoveg().into()
}

fn exportaltak(p: &Proba) -> Vec<String> {
    p.app
        .global::<ProjektAllapot>()
        .get_mappak()
        .iter()
        .map(|sor| sor.nev.to_string())
        .collect()
}

fn tarolt_lista(gyorstar: &Path) -> String {
    crate::beallitas_tar::beolvas(gyorstar)
        .opciok
        .gyujtemenyek
        .sajat
        .unwrap_or_default()
}

/// Néhány ütem, hogy a háttérszálak minden késő eredménye megérkezzen.
fn lecsendesit(p: &mut Proba) {
    for _ in 0..60 {
        p.kezelo.utem(&p.app);
        p.rajzol();
    }
}

#[test]
fn gyujtemeny_904m_irhatatlan_mappa_elrejtese_azonnal_rejti_a_mappat() -> Eredmeny904 {
    let gyoker = keptar("904m-irhatatlan", [None, None])?;
    let gyorstar = TesztGyorstar::uj("904m-irhatatlan-adat")?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0)?;
    proba.var("a két kép", |p| p.lathato() == 2)?;
    for (mappa, utvonal, lista, kepek) in [
        ("2026-nyar", &["Mappa elrejtése"][..], vec!["2025-tel"], 1),
        ("2025-tel", &[ATHELYEZES, "Rejtett mappák"][..], vec![], 0),
    ] {
        // a `.picasa.ini` helyén mappa áll: a lemezre írás hibázik
        std::fs::create_dir(gyoker.0.join(mappa).join(".picasa.ini")).map_err(|h| h.to_string())?;
        proba.app.global::<HibasavAllapot>().set_szoveg("".into());
        proba.menubol("folder", mappa, utvonal)?;
        proba.var("a PicasaPy tájékoztató üzenete", |p| {
            let allapot = p.app.global::<HibasavAllapot>();
            allapot.get_szoveg()
                == "A mappa rejtett, de a Picasa számára nem sikerült rejtettként megjelölni (a .picasa.ini nem írható)."
                && allapot.get_ertesites_szoveg() == allapot.get_szoveg()
        })?;
        if mappa == "2026-nyar" {
            let kep = proba.kep();
            let terulet = szin_befoglalo(&kep, [183, 121, 31])
                .ok_or_else(|| "a kirajzolt borostyán hibaüzenetsáv nem található".to_owned())?;
            let kimenet = TesztGyorstar::uj("904m-hiba-uzenet-kep")?;
            picasapy_keppel_osszevet(
                &kep,
                terulet,
                "picasapy-gyujtemeny-rejtett-uzenet.png",
                "rejtett-mappa-irasi-hiba-uzenet",
                &kimenet.0,
            )?;
        }
        lecsendesit(&mut proba);
        assert_eq!(proba.lista(), lista, "{utvonal:?}");
        assert_eq!(proba.lathato(), kepek, "{utvonal:?}");
        assert!(gyoker.0.join(mappa).join("kep.jpg").is_file());
    }
    Ok(())
}

#[test]
fn gyujtemeny_904m_a_keson_erkezo_indexsorok_nem_hozzak_vissza_a_besorolast() -> Eredmeny904 {
    let gyoker = keptar("904m-indexsorok", [Some(UTAZAS), None])?;
    let gyorstar = TesztGyorstar::uj("904m-indexsorok-adat")?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0)?;
    proba.var("a gyűjtemény", |p| {
        p.gyujtemenyek() == ["#Utazás (1)", "  2025-tel"]
    })?;
    lecsendesit(&mut proba);
    let regi = proba.kezelo.oldalsav_kezelo.borrow().nezet_sorok.clone();

    proba.menubol("folder", "2025-tel", &[ATHELYEZES, "Mappák"])?;
    let ut = gyoker.0.clone();
    proba.var("a mappa kikerült", move |p| {
        !ini(&ut, "2025-tel").contains("P2category")
            && !p.sorok().iter().any(|sor| sor == "  2025-tel")
    })?;

    // az írás előtt beolvasott indexsorok csak most érkeznek meg
    let kezelo = Rc::clone(&proba.kezelo.oldalsav_kezelo);
    kezelo.borrow_mut().alkalmaz_nezet_adat(&proba.app, regi);
    proba.rajzol();
    assert!(
        !proba.sorok().iter().any(|sor| sor == "  2025-tel"),
        "{:?}",
        proba.sorok()
    );
    Ok(())
}

#[test]
fn gyujtemeny_904m_a_talalt_nev_a_picasapy_szerint_marad_vagy_tunik_el() -> Eredmeny904 {
    let gyoker = keptar("904m-talalt", [Some(UTAZAS), None])?;
    let gyorstar = TesztGyorstar::uj("904m-talalt-adat")?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0)?;
    let talalt = ["#Utazás (1)", "  2025-tel"];
    proba.var("a talált gyűjtemény", |p| p.gyujtemenyek() == talalt)?;
    lecsendesit(&mut proba);
    proba.mentes_bevarasa();
    // a PicasaPy a talált nevet magától nem menti
    assert_eq!(tarolt_lista(&gyorstar.0), "");

    ini_iras(&gyoker.0, "2025-tel", "[Picasa]\r\nname=Tél\r\n")?;
    proba.var("a kívül kivett mappa", |p| {
        !p.sorok().iter().any(|sor| sor == "  2025-tel")
    })?;
    assert_eq!(proba.gyujtemenyek(), Vec::<String>::new());

    ini_iras(&gyoker.0, "2025-tel", UTAZAS)?;
    proba.var("a visszatett mappa", |p| p.gyujtemenyek() == talalt)?;
    proba.menubol("folder", "2025-tel", &[ATHELYEZES, "Mappák"])?;
    // a PicasaPy az áthelyezéskor az egész listát elmenti, ezért a név üresen is megmarad (mért)
    proba.var("a menüből kivett mappa gyűjteménye üres", |p| {
        p.gyujtemenyek() == ["#Utazás (0)"]
    })?;
    proba.mentes_bevarasa();
    assert!(tarolt_lista(&gyorstar.0).contains("Utazás"));
    Ok(())
}

#[test]
fn gyujtemeny_904m_az_utolso_gyujtemeny_a_lathato_kepek_szerint() -> Eredmeny904 {
    // az egyik gyűjtemény egyetlen képe rejtett: a másik bezárása után nem maradna látható kép
    let gyoker = keptar(
        "904m-utolso",
        [
            Some("[Picasa]\r\nP2category=Egy\r\n[kep.jpg]\r\nhidden=yes\r\n"),
            Some("[Picasa]\r\nP2category=Kettő\r\n"),
        ],
    )?;
    let gyorstar = TesztGyorstar::uj("904m-utolso-adat")?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0)?;
    proba.var("a két gyűjtemény és egy látható kép", |p| {
        p.sorok().iter().filter(|sor| sor.starts_with('#')).count() == 2 && p.lathato() == 1
    })?;
    lecsendesit(&mut proba);

    proba.jelzore_kattint("Kettő")?;
    assert_eq!(proba.parbeszed(), GyujtemenyParbeszedFajta::Bezaras);
    assert!(!proba.bezart("Kettő"));
    proba.billentyu(Key::Escape.into());

    // a másik oldalon semmi látható nem tűnne el, ott nincs kérdés (mért PicasaPy)
    proba.jelzore_kattint("Egy")?;
    assert_eq!(proba.parbeszed(), GyujtemenyParbeszedFajta::Nincs);
    assert!(proba.bezart("Egy"));
    Ok(())
}

#[test]
fn gyujtemeny_904m_a_rejtett_mappa_menuje_a_picasapy_szerint() -> Eredmeny904 {
    let gyoker = keptar("904m-rejtett", [Some(REJTETT), None])?;
    let gyorstar = TesztGyorstar::uj("904m-rejtett-adat")?;
    let mut proba = Proba::indit_mappakkal(&gyoker.0, &gyorstar.0, 1)?;
    proba
        .app
        .invoke_nezet_menu_valasztva("menuViewHidden".into());
    // nem elég, hogy a két mappa látszik: a rejtett besorolásnak is meg kell érkeznie
    proba.var("a rejtett mappa a saját csoportjában", |p| {
        p.lista() == ["2025-tel", "2026-nyar"] && p.mappak().iter().any(|s| s.fajta == "hidden")
    })?;
    // a beolvasás késői listacseréje a nyitott menüt bezárná
    let eddig = Instant::now() + Duration::from_secs(2);
    proba.var("a lecsendesedett lista", move |_| Instant::now() > eddig)?;

    // a tételek élnek, az áthelyezést a program utasítja el
    proba.menubol("folder", "2025-tel", &[ATHELYEZES, "Egyebek"])?;
    // az üzenet 8 másodperc után magától eltűnik: az eseményre várunk, nem a képkockákra
    proba.var("az elutasítás üzenete", |p| {
        hibasav(p) == REJTETT_NEM_HELYEZHETO
    })?;
    lecsendesit(&mut proba);
    assert_eq!(ini(&gyoker.0, "2025-tel"), REJTETT);

    proba.app.global::<HibasavAllapot>().set_szoveg("".into());
    proba.uj_gyujtemeny("2025-tel")?;
    proba.gepel("Titkos");
    proba.billentyu(Key::Return.into());
    // az üzenet 8 másodperc után magától eltűnik: az eseményre várunk, nem a képkockákra
    proba.var("az elutasítás üzenete", |p| {
        hibasav(p) == REJTETT_NEM_HELYEZHETO
    })?;
    lecsendesit(&mut proba);
    assert_eq!(ini(&gyoker.0, "2025-tel"), REJTETT);
    // a gyűjtemény létrejön, üresen, ahogy a PicasaPy-ban
    assert_eq!(proba.gyujtemenyek(), ["#Titkos (0)"]);
    Ok(())
}

#[test]
fn gyujtemeny_904m_a_beepitett_nev_uj_gyujtemenynek_a_picasapy_szerint() -> Eredmeny904 {
    let gyoker = keptar("904m-nevek", [None, None])?;
    let gyorstar = TesztGyorstar::uj("904m-nevek-adat")?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0)?;
    let uj = |p: &mut Proba, mappa: &str, nev: &str| -> Eredmeny904 {
        p.uj_gyujtemeny(mappa)?;
        p.gepel(nev);
        p.billentyu(Key::Return.into());
        match p.parbeszed() {
            GyujtemenyParbeszedFajta::Nincs => Ok(()),
            _ => Err(format!("{nev}: {}", p.hiba())),
        }
    };

    // a „Mappák” a magyar felirat: közönséges saját gyűjtemény
    uj(&mut proba, "2025-tel", "Mappák")?;
    proba.var("a Mappák nevű gyűjtemény", |p| {
        p.gyujtemenyek() == ["#Mappák (1)", "  2025-tel"]
    })?;
    assert!(ini(&gyoker.0, "2025-tel").contains("P2category=Mappák"));

    // a beépített angol név a beépített célt jelenti
    uj(&mut proba, "2025-tel", "Folders")?;
    let ut = gyoker.0.clone();
    proba.var("a besorolás törlődik", move |p| {
        !ini(&ut, "2025-tel").contains("P2category")
            && p.sorok().contains(&"#Folders (0)".to_owned())
    })?;

    uj(&mut proba, "2026-nyar", "Projects")?;
    let ut = gyoker.0.clone();
    proba.var("a mappa a Projektek alatt", move |p| {
        ini(&ut, "2026-nyar").contains("P2category=Projects (internal)")
            && p.lista() == ["2025-tel"]
            && p.sorok().contains(&"#Projects (0)".to_owned())
    })?;

    // a saját gyűjtemény tétele a menüben ugyanazt teszi
    proba.menubol("folder", "2025-tel", &[ATHELYEZES, "Projects"])?;
    let ut = gyoker.0.clone();
    proba.var("a menütétel is a beépített célt írja", move |p| {
        ini(&ut, "2025-tel").contains("P2category=Projects (internal)") && p.lista().is_empty()
    })
}

#[test]
fn gyujtemeny_904m_a_beepitett_nevu_gyujtemeny_torlese_nem_ir_at_mappat() -> Eredmeny904 {
    let gyoker = keptar("904m-idegen", [None, None])?;
    let gyorstar = TesztGyorstar::uj("904m-idegen-adat")?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0)?;
    proba.uj_gyujtemeny("2025-tel")?;
    proba.gepel("Other Stuff");
    proba.billentyu(Key::Return.into());
    // a mappa az Egyebek szakaszba kerül, a gyűjtemény üres marad (mért PicasaPy)
    let ut = gyoker.0.clone();
    proba.var("a mappa az Egyebek alatt", move |p| {
        ini(&ut, "2025-tel").contains("P2category=Other Stuff")
            && p.gyujtemenyek() == ["#Other Stuff (0)"]
    })?;
    lecsendesit(&mut proba);

    proba.menubol("collection", "Other Stuff", &["Gyűjtemény eltávolítása"])?;
    proba.kattint(
        proba.torles_pontja(IGEN.0, IGEN.1),
        PointerEventButton::Left,
    );
    proba.var("a törlés", |p| p.gyujtemenyek().is_empty())?;
    lecsendesit(&mut proba);
    assert!(ini(&gyoker.0, "2025-tel").contains("P2category=Other Stuff"));
    Ok(())
}

#[test]
fn gyujtemeny_904m_az_exportalt_kepek_kozt_csak_a_nyilvantartott_exportcel_all() -> Eredmeny904 {
    let gyoker = keptar("904m-exportalt", [None, None])?;
    let gyorstar = TesztGyorstar::uj("904m-exportalt-adat")?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0)?;
    proba.menubol("folder", "2025-tel", &[ATHELYEZES, "Exportált képek"])?;
    let ut = gyoker.0.clone();
    proba.var("a besorolás a lemezen", |_| {
        ini(&ut, "2025-tel").contains("P2category=Exported Pictures")
    })?;
    lecsendesit(&mut proba);
    // a PicasaPy listája az export nyilvántartása, a besorolt mappa a Mappák közt marad
    assert!(exportaltak(&proba).is_empty());
    assert_eq!(proba.lista(), ["2025-tel", "2026-nyar"]);
    proba.menubol("folder", "2025-tel", &[ATHELYEZES, "Mappák"])?;
    proba.var("a besorolás törlése", |_| {
        !ini(&ut, "2025-tel").contains("P2category")
    })
}

/// A menüsor pipahelyén a sor hátterétől eltérő képpontok száma.
fn pipa_kepppontok(kep: &RgbImage, (x, y): (f32, f32)) -> usize {
    // a menüsor bal széle a közölt ponttól 12, a teteje 14,5 egység
    let (bal, teteje) = ((x - 12.0).round() as u32, (y - 14.5).round() as u32);
    let hatter = *kep.get_pixel(bal + 3, teteje + 14);
    (0..10)
        .flat_map(|dx| (0..8).map(move |dy| (bal + 6 + dx, teteje + 10 + dy)))
        .filter(|&(px, py)| *kep.get_pixel(px, py) != hatter)
        .count()
}

#[test]
fn gyujtemeny_904m_a_menu_pipaja_a_kirajzolt_kepen_a_mostani_gyujtemenynel() -> Eredmeny904 {
    let gyoker = keptar("904m-pipa", [Some(UTAZAS), None])?;
    let gyorstar = TesztGyorstar::uj("904m-pipa-adat")?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0)?;
    proba.var("a gyűjtemény", |p| {
        p.gyujtemenyek() == ["#Utazás (1)", "  2025-tel"]
    })?;
    lecsendesit(&mut proba);

    for (mappa, pipas) in [("2025-tel", "Utazás"), ("2026-nyar", "Mappák")] {
        proba.menubol("folder", mappa, &[ATHELYEZES])?;
        lecsendesit(&mut proba);
        let kep = proba.kep();
        for felirat in ["Mappák", "Egyebek", "Utazás"] {
            let db = pipa_kepppontok(&kep, proba.menusor(felirat)?);
            let vart = felirat == pipas;
            assert_eq!(db >= 20, vart, "{mappa}: {felirat}: {db}");
            assert_eq!(db == 0, !vart, "{mappa}: {felirat}: {db}");
        }
        if mappa == "2025-tel" {
            let (x, y) = proba.menusor("Utazás")?;
            let terulet = (
                (x - 13.0).round() as u32,
                (y - 189.5).round() as u32,
                202,
                237,
            );
            let kimenet = TesztGyorstar::uj("904m-pipa-kep")?;
            picasapy_keppel_osszevet(
                &kep,
                terulet,
                "picasapy-gyujtemeny-athelyezes-menu.png",
                "gyujtemeny-athelyezes-menu",
                &kimenet.0,
            )?;
        }
        proba.billentyu(Key::Escape.into());
        proba.billentyu(Key::Escape.into());
    }
    Ok(())
}

#[test]
fn gyujtemeny_904m_a_fejlec_dupla_kattintasa_a_picasapy_szerint() -> Eredmeny904 {
    let gyoker = keptar("904m-dupla", [Some(UTAZAS), None])?;
    let gyorstar = TesztGyorstar::uj("904m-dupla-adat")?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0)?;
    let nyitott = ["#Utazás (1)", "  2025-tel"];
    proba.var("a gyűjtemény", |p| p.gyujtemenyek() == nyitott)?;
    lecsendesit(&mut proba);

    // nyitott fejlécen a dupla kattintás egyetlen váltás (mért PicasaPy): becsukódik
    let (_, y) = proba.sor_kozepe("collection", "Utazás")?;
    proba.dupla_kattint((30.0, y));
    lecsendesit(&mut proba);
    assert_eq!(proba.gyujtemenyek(), ["#Utazás (1)"]);
    assert!(!proba.bezart("Utazás"));

    // bezárt fejlécen: megnyílik, és ugyanúgy egyet vált
    proba.jelzore_kattint("Utazás")?;
    assert!(proba.bezart("Utazás"));
    std::thread::sleep(Duration::from_millis(600));
    let (_, y) = proba.sor_kozepe("collection", "Utazás")?;
    proba.dupla_kattint((30.0, y));
    lecsendesit(&mut proba);
    assert!(!proba.bezart("Utazás"));
    assert_eq!(proba.gyujtemenyek(), nyitott);

    // fanézetben is egyetlen váltás, az ág kapcsolója nem vált még egyet
    proba
        .app
        .invoke_nezet_menu_valasztva("menuViewTreeView".into());
    proba.var("fanézet", |p| {
        p.app.get_fa_nezet() && p.gyujtemenyek() == nyitott
    })?;
    std::thread::sleep(Duration::from_millis(600));
    let (_, y) = proba.sor_kozepe("collection", "Utazás")?;
    proba.dupla_kattint((30.0, y));
    lecsendesit(&mut proba);
    assert_eq!(proba.gyujtemenyek(), ["#Utazás (1)"]);
    Ok(())
}

#[test]
fn gyujtemeny_904m_a_torles_utan_az_ujrainditas_nem_hozza_vissza() -> Eredmeny904 {
    let gyoker = keptar("904m-torles", [None, None])?;
    let gyorstar = TesztGyorstar::uj("904m-torles-adat")?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0)?;
    proba.uj_gyujtemeny("2025-tel")?;
    proba.gepel("Utazás");
    proba.billentyu(Key::Return.into());
    proba.var("a gyűjtemény", |p| {
        p.gyujtemenyek() == ["#Utazás (1)", "  2025-tel"]
    })?;
    proba.menubol("collection", "Utazás", &["Gyűjtemény eltávolítása"])?;
    proba.kattint(
        proba.torles_pontja(IGEN.0, IGEN.1),
        PointerEventButton::Left,
    );
    proba.var("a törlés", |p| p.gyujtemenyek().is_empty())?;
    proba.mentes_bevarasa();
    drop(proba);

    let (ut, adat) = (gyoker.0.clone(), gyorstar.0.clone());
    uj_munkamenetben(gyoker.0.clone(), gyorstar.0.clone(), move |mut proba| {
        lecsendesit(&mut proba);
        assert_eq!(proba.gyujtemenyek(), Vec::<String>::new());
        assert_eq!(proba.rendezve(), ["2025-tel", "2026-nyar"]);
        assert!(ini(&ut, "2025-tel").contains("P2category=Folders on Disk"));
        assert!(!tarolt_lista(&adat).contains("Utazás"));
        Ok(())
    })
}

/// A párbeszéd egy részének összevetése a PicasaPy képének ugyanazon részével; a
/// `FELULETHUSEG` sort is kiírja. Visszaadja az eltérő képpontokat a `kuszob` mellett.
fn resz_elterese(
    kep: &RgbImage,
    (sarok_x, sarok_y): (u32, u32),
    fajl: &str,
    (x, y, szeles, magas): (u32, u32, u32, u32),
    (kimenet, allapot, kuszob): (&Path, &str, u8),
) -> Result<usize, String> {
    let referencia = picasapy_referencia_fajl(&format!("picasapy-gyujtemeny/{fajl}"))?;
    let referencia = image::open(referencia)
        .map_err(|h| h.to_string())?
        .into_rgb8();
    let elso = kimenet.join(format!("{allapot}-picarust.png"));
    let masodik = kimenet.join(format!("{allapot}-picasapy.png"));
    image::imageops::crop_imm(kep, sarok_x + x, sarok_y + y, szeles, magas)
        .to_image()
        .save(&elso)
        .map_err(|h| h.to_string())?;
    image::imageops::crop_imm(&referencia, x, y, szeles, magas)
        .to_image()
        .save(&masodik)
        .map_err(|h| h.to_string())?;
    let elteres = png_osszevetese(&elso, &masodik, kuszob)?;
    if kuszob == 64 {
        let sor = format!(
            "FELULETHUSEG: {allapot} terulet={},{},{szeles}x{magas} kuszob=64 eltero={}/{}\n",
            sarok_x + x,
            sarok_y + y,
            elteres.eltero_pixel,
            elteres.osszes_pixel
        );
        std::io::Write::write_all(&mut std::io::stdout(), sor.as_bytes())
            .map_err(|h| h.to_string())?;
    }
    Ok(elteres.eltero_pixel)
}

#[test]
fn gyujtemeny_904m_a_fokuszkeret_es_a_foglalt_nev_uzenete_a_picasapy_kepehez() -> Eredmeny904 {
    let gyoker = keptar("904m-meres", [Some(UTAZAS), None])?;
    let gyorstar = TesztGyorstar::uj("904m-meres-adat")?;
    let kimenet = TesztGyorstar::uj("904m-meres-kimenet")?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0)?;
    proba.var("a gyűjtemény", |p| {
        p.gyujtemenyek() == ["#Utazás (1)", "  2025-tel"]
    })?;
    lecsendesit(&mut proba);

    // a névmező kétképpontos fókuszkerete
    proba.uj_gyujtemeny("2026-nyar")?;
    let kep = proba.kep();
    let fokusz = (3, 58, 266, 30);
    let meres = |kuszob: u8| {
        resz_elterese(
            &kep,
            (364, 276),
            "picasapy-uj-gyujtemeny.png",
            fokusz,
            (&kimenet.0, "uj-gyujtemeny-fokuszkeret", kuszob),
        )
    };
    let (durva, finom) = (meres(64)?, meres(16)?);

    proba.gepel("Utazás");
    proba.billentyu(Key::Return.into());
    let kep = proba.kep();
    let uzenet = (5, 94, 196, 15);
    let uzenet_elterese = resz_elterese(
        &kep,
        (364, 264),
        "picasapy-foglalt-nev.png",
        uzenet,
        (&kimenet.0, "foglalt-nev-uzenet", 64),
    )?;
    assert!(
        durva <= 40 && finom <= 300 && uzenet_elterese <= 330,
        "fókuszkeret: {durva} (64), {finom} (16); üzenet: {uzenet_elterese}"
    );
    Ok(())
}

#[test]
fn gyujtemeny_904m_az_idorend_vetitese_a_zart_gyujtemeny_mappajat_is_lejatssza() -> Eredmeny904 {
    let gyoker = keptar(
        "904m-idorend",
        [
            Some("[Picasa]\r\nP2category=Zárt\r\n"),
            Some("[Picasa]\r\nP2category=Nyitott\r\n"),
        ],
    )?;
    // az Időrendben jobbra a régebbi kártya jön, ezért a 2025-tel itt a régebbi mappa
    let regi = std::time::SystemTime::now() - std::time::Duration::from_secs(86_400);
    std::fs::File::options()
        .write(true)
        .open(gyoker.0.join("2025-tel").join("kep.jpg"))
        .and_then(|kep| kep.set_modified(regi))
        .map_err(|hiba| hiba.to_string())?;
    let gyorstar = TesztGyorstar::uj("904m-idorend-adat")?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0)?;
    proba.var("a két gyűjtemény", |p| {
        p.gyujtemenyek().len() == 4 && p.lathato() == 2
    })?;
    proba.jelzore_kattint("Zárt")?;
    proba.var("a bezárt gyűjtemény képe eltűnt", |p| p.lathato() == 1)?;

    proba.app.global::<IdorendAllapot>().invoke_kapcsol();
    proba.var("a nyitott Időrend", |p| {
        p.app.global::<IdorendAllapot>().get_nyitva()
    })?;
    for _ in 0..4 {
        if proba.app.global::<IdorendAllapot>().get_nev() == "2025-tel" {
            break;
        }
        proba.app.global::<IdorendAllapot>().invoke_billentyu(
            Key::RightArrow.into(),
            false,
            false,
            false,
        );
        // a lapozás valós idejű: gyors gépen kevés képkocka után még a régi kártya látszana
        let vege = std::time::Instant::now() + std::time::Duration::from_secs(2);
        while std::time::Instant::now() < vege {
            lecsendesit(&mut proba);
        }
    }
    assert_eq!(proba.app.global::<IdorendAllapot>().get_nev(), "2025-tel");

    // a PicasaPy az Időrend kártyájának minden képét vetíti, a bezárástól függetlenül
    proba.app.global::<IdorendAllapot>().invoke_lejatszas();
    let vetites = proba.app.global::<DiavetitesAllapot>();
    assert!(vetites.get_nyitva());
    assert_eq!(vetites.get_darab(), 1);
    vetites.invoke_kilepes();
    Ok(())
}

/// Az 5 %-os küszöb a mappaikon hiányzó alsó képpontsorát átengedi, ezért az ikon helyét
/// külön, saját (szigorú) kerettel mérjük.
#[test]
fn gyujtemeny_904m_a_mappasor_ikonja_olyan_magas_mint_a_picasapy_e() -> Eredmeny904 {
    let gyoker = keptar("904m-ikon", [Some(UTAZAS), None])?;
    let gyorstar = TesztGyorstar::uj("904m-ikon-adat")?;
    let kimenet = TesztGyorstar::uj("904m-ikon-kimenet")?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0)?;
    let masik = proba.sor_kozepe("folder", "2026-nyar")?;
    proba.kattint(masik, PointerEventButton::Left);
    let position = LogicalPosition::new(600.0, 600.0);
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::PointerMoved { position });
    lecsendesit(&mut proba);
    let teteje = proba.sor_teteje(proba.tag_sora("2025-tel")?).round() as u32;

    let referencia =
        picasapy_referencia_fajl("picasapy-gyujtemeny/picasapy-gyujtemeny-mappasor.png")?;
    let minta = image::open(referencia)
        .map_err(|h| h.to_string())?
        .to_rgb8();
    let minta_ut = kimenet.0.join("minta.png");
    let sajat_ut = kimenet.0.join("sajat.png");
    image::imageops::crop_imm(&minta, 14, 4, 16, 16)
        .to_image()
        .save(&minta_ut)
        .map_err(|h| h.to_string())?;
    image::imageops::crop_imm(&proba.kep(), 14, teteje + 4, 16, 16)
        .to_image()
        .save(&sajat_ut)
        .map_err(|h| h.to_string())?;
    let elteres = png_osszevetese(&sajat_ut, &minta_ut, 64)?;
    let sor = format!(
        "FELULETHUSEG: gyujtemeny-mappasor-ikon terulet=14,{},16x16 kuszob=64 eltero={}/{}\n",
        teteje + 4,
        elteres.eltero_pixel,
        elteres.osszes_pixel
    );
    std::io::Write::write_all(&mut std::io::stdout(), sor.as_bytes()).map_err(|h| h.to_string())?;
    assert!(elteres.eltero_pixel <= 2, "{sor}");
    Ok(())
}

#[test]
fn gyujtemeny_904m_a_talalt_nev_becsukasa_nem_ment_es_elrejtve_is_eltunik() -> Eredmeny904 {
    let gyoker = keptar("904m-becsukas", [Some(UTAZAS), None])?;
    let gyorstar = TesztGyorstar::uj("904m-becsukas-adat")?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0)?;
    let nyitott = ["#Utazás (1)", "  2025-tel"];
    proba.var("a talált gyűjtemény", |p| p.gyujtemenyek() == nyitott)?;
    lecsendesit(&mut proba);

    // a fejléc becsukása a PicasaPy-ban nem ment nevet
    let fejlec = proba.sor_kozepe("collection", "Utazás")?;
    proba.kattint(fejlec, PointerEventButton::Left);
    assert_eq!(proba.gyujtemenyek(), ["#Utazás (1)"]);
    proba.mentes_bevarasa();
    assert_eq!(tarolt_lista(&gyorstar.0), "");
    // kinyitva a sor visszajön, újra becsukva megint eltűnik a mappasor; a kattintások
    // között várunk, hogy ne dupla kattintás legyen belőlük
    std::thread::sleep(Duration::from_millis(600));
    proba.kattint(fejlec, PointerEventButton::Left);
    assert_eq!(proba.gyujtemenyek(), nyitott);
    std::thread::sleep(Duration::from_millis(600));
    proba.kattint(fejlec, PointerEventButton::Left);
    assert_eq!(proba.gyujtemenyek(), ["#Utazás (1)"]);

    // az utolsó mappa kívül kivéve a név sem marad meg üres fejlécnek
    ini_iras(&gyoker.0, "2025-tel", "[Picasa]\r\nname=Tél\r\n")?;
    proba.var("a név is eltűnt", |p| {
        !p.sorok().iter().any(|sor| sor.starts_with("#Utazás"))
    })?;
    assert_eq!(tarolt_lista(&gyorstar.0), "");

    // a csukottság a pontos névhez tartozik: más írásmóddal a gyűjtemény nyitva jelenik meg
    ini_iras(&gyoker.0, "2025-tel", &UTAZAS.replace("Utazás", "UTAZÁS"))?;
    proba.var("a más írásmódú gyűjtemény nyitva", |p| {
        p.gyujtemenyek() == ["#UTAZÁS (1)", "  2025-tel"]
    })?;

    // újra besorolva a gyűjtemény újra látszik, a mappája elrejtve megint eltűnik névvel együtt
    ini_iras(&gyoker.0, "2025-tel", UTAZAS)?;
    proba.var("a visszatett gyűjtemény", |p| {
        p.sorok().iter().any(|sor| sor == "#Utazás (1)")
    })?;
    lecsendesit(&mut proba);
    std::thread::sleep(Duration::from_millis(600));
    // a PicasaPy a név csukottságát memóriában tartja (FolderPane collapsedCollections),
    // ezért a visszatért gyűjtemény csukva jön vissza
    assert_eq!(proba.gyujtemenyek(), ["#Utazás (1)"]);
    let fejlec = proba.sor_kozepe("collection", "Utazás")?;
    proba.kattint(fejlec, PointerEventButton::Left);
    assert_eq!(proba.gyujtemenyek(), nyitott);
    proba.menubol("folder", "2025-tel", &["Mappa elrejtése"])?;
    proba.var("az elrejtett mappa gyűjteménye eltűnt", |p| {
        p.gyujtemenyek().is_empty() && p.lista() == ["2026-nyar"]
    })?;
    proba.mentes_bevarasa();
    assert_eq!(tarolt_lista(&gyorstar.0), "");
    assert!(ini(&gyoker.0, "2025-tel").contains("P2category=Hidden Folders"));
    Ok(())
}

#[test]
fn gyujtemeny_904m_az_exportcel_sora_a_tenyleges_gyujtemenyt_pipalja() -> Eredmeny904 {
    let gyoker = keptar(
        "904m-exportcel",
        [Some(UTAZAS), Some("[Picasa]\r\nP2category=Other Stuff\r\n")],
    )?;
    let gyorstar = TesztGyorstar::uj("904m-exportcel-adat")?;
    // mindkét mappa nyilvántartott exportcél is
    let lista = ["2025-tel", "2026-nyar"]
        .iter()
        .map(|mappa| {
            gyoker
                .0
                .join(mappa)
                .to_string_lossy()
                .replace('%', "%25")
                .replace('|', "%7C")
                .replace(' ', "%20")
        })
        .collect::<Vec<_>>()
        .join("|");
    crate::beallitas_tar::kiir(
        &gyorstar.0,
        &[(
            "export/exportedfolders",
            crate::mappalista_nezet::TaroltErtek::Szoveg(lista),
        )],
    )?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0)?;
    proba.var("a két exportcél sora", |p| {
        exportaltak(p) == ["2025-tel", "2026-nyar"]
    })?;
    lecsendesit(&mut proba);

    // az Exportált képek sorai a Mappák fejléce fölött állnak, soronként 22 egység
    for (sor, mappa, pipas) in [(0.0, "2025-tel", "Utazás"), (1.0, "2026-nyar", "Egyebek")] {
        let y = proba.app.get_mappafejlec_y() - 11.0 - 22.0 * (1.0 - sor);
        proba.menusorok.borrow_mut().clear();
        proba.kattint((60.0, y), PointerEventButton::Right);
        proba.var("az áthelyezés menüsor kirajzolása", |p| {
            p.menusor(ATHELYEZES).is_ok()
        })?;
        let tetel = proba.menusor(ATHELYEZES)?;
        proba.kattint(tetel, PointerEventButton::Left);
        lecsendesit(&mut proba);
        let kep = proba.kep();
        for felirat in ["Mappák", "Egyebek", "Utazás"] {
            let db = pipa_kepppontok(&kep, proba.menusor(felirat)?);
            assert_eq!(db >= 20, felirat == pipas, "{mappa}: {felirat}: {db}");
            assert_eq!(db == 0, felirat != pipas, "{mappa}: {felirat}: {db}");
        }
        // a Mappák tétel él: a mappa onnan is a Mappákba tehető
        let mappak = proba.menusor("Mappák")?;
        proba.kattint(mappak, PointerEventButton::Left);
        let ut = gyoker.0.clone();
        proba.var("a besorolás törlése", move |_| {
            !ini(&ut, mappa).contains("P2category")
        })?;
        lecsendesit(&mut proba);
    }
    assert_eq!(proba.lista(), ["2025-tel", "2026-nyar"]);
    // a PicasaPy az áthelyezéskor az egész listát elmenti, ezért a név üresen is megmarad (mért)
    assert_eq!(proba.gyujtemenyek(), ["#Utazás (0)"]);
    Ok(())
}

#[path = "gyujtemeny_kulso_904_tesztek.rs"]
mod kulso_904;

#[path = "racs_972_tesztek.rs"]
mod racs_972;
