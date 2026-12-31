//! A #738 maradék pontjai valódi egér- és billentyűeseménnyel: a Projektek fejléce, az exportált
//! mappa sora, a tálcagomb a nézőben, a hibaszövegek, az üres mappanév és a minőséglista.

use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, SharedString};

use super::*;
use crate::{HelyiMenuAllapot, MenuAllapot};

/// A PicasaPy kulcsa a Projektek csukott állapotára (`collections.py`).
const PROJEKT_KULCS: &str = "view/collection/projects/collapsed";
/// A tálca Exportálás gombjának közepe 1000x680-as ablakban.
const TALCA_EXPORT: (f32, f32) = (642.0, 653.0);
/// A minőség-lenyíló és a nyitott lista harmadik tételének közepe.
const MINOSEG_LENYILO: (f32, f32) = (427.0, 333.0);
const MINOSEG_HARMADIK: (f32, f32) = (427.0, 396.0);

fn billentyu(k: &mut Kornyezet, kod: Key) {
    let text: SharedString = kod.into();
    // az eseményhurok a billentyű előtt lefuttatja a változáskezelőket (fókusz-visszaadás)
    slint::platform::update_timers_and_animations();
    let ablak = k.p.app.window();
    ablak.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    ablak.dispatch_event(WindowEvent::KeyReleased { text });
    k.p.kezelo.utem(&k.p.app);
}

fn jobb_kattint(k: &mut Kornyezet, (x, y): (f32, f32)) {
    k.p.menut_rajzol();
    let position = LogicalPosition::new(x, y);
    let button = PointerEventButton::Right;
    let ablak = k.p.app.window();
    ablak.dispatch_event(WindowEvent::PointerMoved { position });
    ablak.dispatch_event(WindowEvent::PointerPressed { position, button });
    ablak.dispatch_event(WindowEvent::PointerReleased { position, button });
    k.p.kezelo.utem(&k.p.app);
    k.p.menut_rajzol();
}

fn var_kicsit(k: &mut Kornyezet) {
    for _ in 0..20 {
        k.p.kezelo.utem(&k.p.app);
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// A párbeszéd nyitása a menüből, a meglévő kijelölés megtartásával.
fn menubol_nyit(k: &mut Kornyezet) -> Eredmeny {
    k.p.menupont_kattintas("menuFile", "menuFileExport")?;
    k.var("a párbeszéd a menüből", |k| f(&k.p).get_export_nyitva())?;
    k.p.menut_rajzol();
    k.p.menut_rajzol();
    Ok(())
}

/// Az első `db` képet egy-egy valódi forrásfájlra állítja, és Ctrl-kattintással kijelöli.
fn tobbet_kijelol(k: &mut Kornyezet, db: usize, tartalom: &[u8]) -> Result<Vec<PathBuf>, String> {
    let mut utak = Vec::new();
    for i in 0..db {
        let ut = k.gyoker.join("Nyaralas").join(format!("{i}.jpg"));
        std::fs::write(&ut, tartalom).map_err(hiba)?;
        k.p.kezelo.allapot.borrow_mut().fotok[i].ut = ut.clone();
        utak.push(ut);
    }
    for i in 0..db {
        let modositok: &[Key] = if i == 0 { &[] } else { &[Key::Control] };
        k.p.kep_kattintas(i, modositok)?;
    }
    k.p.kezelo.utem(&k.p.app);
    Ok(utak)
}

fn csukva(p: &Proba) -> bool {
    p.app.global::<ProjektAllapot>().get_csukva()
}

fn tarolt_csukott(gyorstar: &Path) -> Option<String> {
    beallitas_tar::ertek(gyorstar, PROJEKT_KULCS)
}

/// Új programpéldány: megvárja a tárolt állapotot, majd a fejlécre kattintva átbillenti.
fn ujra_indit_es_atbillent(gyorstar: PathBuf, tarolt: bool) -> Eredmeny {
    let mut p = Proba::uj_gyorstarral(680, gyorstar.clone())?;
    for _ in 0..500 {
        p.kezelo.utem(&p.app);
        if csukva(&p) == tarolt {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(csukva(&p), tarolt, "az állapot nem maradt meg");
    p.menut_rajzol();
    p.kattint(60.0, p.app.get_mappafejlec_y() - 11.0, &[]);
    assert_eq!(csukva(&p), !tarolt, "a fejléc nem kattintható");
    let vart = (!tarolt).to_string();
    for _ in 0..500 {
        p.kezelo.utem(&p.app);
        if tarolt_csukott(&gyorstar).as_deref() == Some(vart.as_str()) {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    Err(format!("nem tárolódott: {vart}"))
}

#[test]
fn a_projektek_fejlece_uresen_is_latszik_es_az_allapota_megmarad() -> Eredmeny {
    let mut k = Kornyezet::uj("fejlec")?;
    k.p.kezelo.utem(&k.p.app);
    k.p.menut_rajzol();
    assert!(projektek(&k.p).is_empty());
    // a PicasaPy-ban a Projektek nyitva indul (`DEFAULT_COLLAPSED`)
    assert!(!csukva(&k.p));
    let fejlec = k.p.app.get_mappafejlec_y();
    k.kattint((60.0, fejlec - 11.0));
    assert!(csukva(&k.p), "az üres gyűjtemény fejléce nem látszik");
    k.var("a csukott állapot tárolása", |k| {
        tarolt_csukott(&k.gyorstar).as_deref() == Some("true")
    })?;
    for tarolt in [true, false] {
        let gyorstar = k.gyorstar.clone();
        std::thread::spawn(move || ujra_indit_es_atbillent(gyorstar, tarolt))
            .join()
            .map_err(|_| "az újraindított program próbája megállt".to_owned())??;
    }
    Ok(())
}

#[test]
fn az_exportalt_sor_menuje_nyilik_es_a_kep_nelkuli_sor_kijelolodik() -> Eredmeny {
    let mut k = Kornyezet::uj("sormenu")?;
    let kepes = k.gyoker.join("ki").join("Kepes");
    let ures = k.gyoker.join("ki").join("Ures");
    std::fs::create_dir_all(&kepes).map_err(hiba)?;
    std::fs::create_dir_all(&ures).map_err(hiba)?;
    std::fs::copy(&k.forras, kepes.join("0.jpg")).map_err(hiba)?;
    let lista = format!("{}|{}", kepes.display(), ures.display());
    beallitas_tar::kiir(
        &k.gyorstar,
        &[("export/exportedfolders", TaroltErtek::Szoveg(lista))],
    )?;
    k.var("a két exportált sor", |k| {
        projektek(&k.p) == ["Kepes", "Ures"]
    })?;
    k.p.app.global::<ProjektAllapot>().set_csukva(false);
    k.p.menut_rajzol();
    let fejlec = k.p.app.get_mappafejlec_y();
    for (mappa, y) in [(&ures, fejlec - 11.0), (&kepes, fejlec - 33.0)] {
        let vart = feloldott_gyoker(mappa).to_string_lossy().into_owned();
        jobb_kattint(&mut k, (60.0, y));
        // a mappa besorolását háttérszál olvassa, a menü és a jele csak a válasz után áll be (#904)
        k.var("az exportált mappa menüje", |k| {
            let nyitott = k.p.app.global::<MenuAllapot>().get_nyitott();
            nyitott != -1 && nyitott == k.p.app.global::<HelyiMenuAllapot>().get_jel()
        })?;
        let jel = k.p.app.global::<HelyiMenuAllapot>().get_jel();
        let ut = k.p.app.global::<HelyiMenuAllapot>().get_mappa_ut();
        assert_eq!(ut.as_str(), vart);
        billentyu(&mut k, Key::Escape);
        assert_ne!(k.p.app.global::<MenuAllapot>().get_nyitott(), jel);
    }
    // a kép nélküli mappa sora kattintásra kijelölődik (PicasaPy `currentFolder`)
    let vart = feloldott_gyoker(&ures).to_string_lossy().into_owned();
    k.kattint((60.0, fejlec - 11.0));
    k.var("a kép nélküli sor kijelölése", |k| {
        k.p.app.global::<ProjektAllapot>().get_aktiv_ut() == vart.as_str()
    })?;
    assert_eq!(k.p.app.get_aktiv_mappa(), -1, "két sor maradt kijelölve");
    Ok(())
}

#[test]
fn a_talca_exportalas_gombja_nyitott_nezoben_tiltott() -> Eredmeny {
    let mut k = Kornyezet::uj("talca-nezo")?;
    k.p.kep_kattintas(0, &[])?;
    k.p.kezelo.utem(&k.p.app);
    assert!(f(&k.p).get_export_engedelyezett());
    dupla_kattintas_az_elso_kepre(&mut k.p)?;
    k.p.kezelo.utem(&k.p.app);
    assert!(k.p.app.get_nezo_nyitva(), "a néző nem nyílt meg");
    assert!(!f(&k.p).get_export_engedelyezett());
    k.kattint(TALCA_EXPORT);
    var_kicsit(&mut k);
    assert!(!f(&k.p).get_export_nyitva(), "a tiltott gomb nyitott");
    billentyu(&mut k, Key::Escape);
    assert!(!k.p.app.get_nezo_nyitva());
    k.p.kezelo.utem(&k.p.app);
    assert!(f(&k.p).get_export_engedelyezett());
    k.kattint(TALCA_EXPORT);
    k.var("a gomb a rácsban nyit", |k| f(&k.p).get_export_nyitva())
}

#[test]
fn keves_szabad_helynel_csak_a_hibauzenet_jon() -> Eredmeny {
    let mut k = Kornyezet::uj("hely")?;
    let cel = regi_cel(&k.gyoker.join("ki"))?;
    k.p.kezelo.athelyezes.export_szabad_hely = Some(|_| Some(0));
    k.nyit()?;
    k.exportal_ide(&k.gyoker.join("ki"));
    k.var("a felülírás kérdése", |k| {
        k.lap() == AthelyezesLap::Megerosites
    })?;
    k.kattint(IGEN_GOMB);
    k.var("a hiba", |k| k.lap() == AthelyezesLap::Hiba)?;
    assert_eq!(f(&k.p).get_cim().as_str(), "Hiba");
    assert_eq!(
        f(&k.p).get_szoveg().as_str(),
        "0 kép exportálva, 1 sikertelen.\n\
         Sajnáljuk, nincs elég szabad lemezhely a képek biztonságos letöltéséhez."
    );
    var_kicsit(&mut k);
    assert!(cel.join("regi.jpg").is_file(), "hely híján is ürített");
    assert!(!cel.join("0.jpg").exists());
    assert!(projektek(&k.p).is_empty());
    assert!(k.nyitottak().is_empty());
    Ok(())
}

#[test]
fn eltunt_forrasoknal_a_nincs_exportalhato_kep_uzenete_jon() -> Eredmeny {
    let mut k = Kornyezet::uj("nincskep")?;
    k.nyit()?;
    std::fs::remove_file(&k.forras).map_err(hiba)?;
    k.exportal_ide(&k.gyoker.join("ki"));
    k.var("a hiba", |k| k.lap() == AthelyezesLap::Hiba)?;
    assert_eq!(f(&k.p).get_cim().as_str(), "Hiba");
    assert_eq!(
        f(&k.p).get_szoveg().as_str(),
        "0 kép exportálva.\nNem állt rendelkezésre kép a küldéshez."
    );
    var_kicsit(&mut k);
    assert!(!k.gyoker.join("ki").exists(), "a cél létrejött");
    assert!(projektek(&k.p).is_empty());
    Ok(())
}

#[test]
fn az_olvashatatlan_forras_a_fajlkereses_hibajat_irja() -> Eredmeny {
    let mut k = Kornyezet::uj("olvashatatlan")?;
    let minta = std::fs::read(&k.forras).map_err(hiba)?;
    let utak = tobbet_kijelol(&mut k, 2, &minta)?;
    menubol_nyit(&mut k)?;
    std::fs::remove_file(&utak[1]).map_err(hiba)?;
    k.exportal_ide(&k.gyoker.join("ki"));
    k.var("a hiba", |k| k.lap() == AthelyezesLap::Hiba)?;
    let szoveg = f(&k.p).get_szoveg().to_string();
    let eleje = "1 kép exportálva, 1 sikertelen.\n\
                 Belső hiba történt a fájlok közötti keresés közben.\n1.jpg: ";
    assert!(szoveg.starts_with(eleje), "{szoveg}");
    Ok(())
}

#[test]
fn tobb_hibas_fajlbol_a_feluleten_ot_latszik() -> Eredmeny {
    let mut k = Kornyezet::uj("sokhiba")?;
    tobbet_kijelol(&mut k, 6, b"nem kep")?;
    menubol_nyit(&mut k)?;
    k.exportal_ide(&k.gyoker.join("ki"));
    k.var("a hiba", |k| k.lap() == AthelyezesLap::Hiba)?;
    let szoveg = f(&k.p).get_szoveg().to_string();
    let sorok: Vec<&str> = szoveg.lines().collect();
    assert_eq!(sorok.len(), 7, "{szoveg}");
    assert_eq!(sorok[0], "0 kép exportálva, 6 sikertelen.");
    assert!(sorok[1].starts_with("Lemezhiba miatt"), "{szoveg}");
    for (i, sor) in sorok[2..].iter().enumerate() {
        assert!(sor.starts_with(&format!("{i}.jpg: ")), "{szoveg}");
    }
    Ok(())
}

#[test]
fn ures_nevnel_a_valasztott_helyre_exportal_es_nem_urit() -> Eredmeny {
    let mut k = Kornyezet::uj("ures-nev")?;
    let hely = k.gyoker.join("hely");
    std::fs::create_dir_all(&hely).map_err(hiba)?;
    std::fs::write(hely.join("regi.jpg"), "régi").map_err(hiba)?;
    k.nyit()?;
    f(&k.p).set_export_nev("".into());
    k.exportal_ide(&hely);
    k.var("a felülírás kérdése", |k| {
        k.lap() == AthelyezesLap::Megerosites
    })?;
    k.kattint(IGEN_GOMB);
    k.var("az összegzés", |k| k.lap() == AthelyezesLap::Osszegzes)?;
    assert!(hely.join("0.jpg").is_file(), "nem a helyre exportált");
    assert!(!hely.join("exportálás").exists());
    // a választott helyet, benne a régi fájlokkal, az Igen sem törli
    assert!(hely.join("regi.jpg").is_file());
    let tarolt = hely.to_string_lossy().into_owned();
    k.var("a hely tárolása", |k| {
        ExportBeallitasok::beolvas(&k.gyorstar).hely == tarolt
    })
}

#[test]
fn nyitott_minoseglistanal_az_esc_csak_a_listat_csukja_be() -> Eredmeny {
    let mut k = Kornyezet::uj("esc-lista")?;
    k.nyit()?;
    // ellenpróba: a nyitott lista tételére kattintva a fokozat vált
    k.kattint(MINOSEG_LENYILO);
    k.kattint(MINOSEG_HARMADIK);
    assert_eq!(f(&k.p).get_export_minoseg(), 2);
    f(&k.p).set_export_minoseg(0);
    k.kattint(MINOSEG_LENYILO);
    billentyu(&mut k, Key::Escape);
    assert!(
        f(&k.p).get_export_nyitva(),
        "az Esc a párbeszédet is bezárta"
    );
    k.kattint(MINOSEG_HARMADIK);
    assert_eq!(f(&k.p).get_export_minoseg(), 0, "a lista nyitva maradt");
    billentyu(&mut k, Key::Escape);
    assert!(!f(&k.p).get_export_nyitva(), "a második Esc nem zárt be");
    Ok(())
}

#[test]
fn a_felulirasi_kerdesen_az_esc_megse_az_enter_igen() -> Eredmeny {
    let mut k = Kornyezet::uj("kerdes-billentyu")?;
    let cel = regi_cel(&k.gyoker.join("ki"))?;
    for (kod, urit) in [(Key::Escape, false), (Key::Return, true)] {
        k.nyit()?;
        k.exportal_ide(&k.gyoker.join("ki"));
        k.var("a felülírás kérdése", |k| {
            k.lap() == AthelyezesLap::Megerosites
        })?;
        billentyu(&mut k, kod);
        if urit {
            k.var("az összegzés", |k| k.lap() == AthelyezesLap::Osszegzes)?;
        } else {
            k.var("a bezárás", |k| k.lap() == AthelyezesLap::Nincs)?;
        }
        assert_eq!(cel.join("regi.jpg").exists(), !urit);
        assert_eq!(cel.join("0.jpg").exists(), urit);
    }
    Ok(())
}
