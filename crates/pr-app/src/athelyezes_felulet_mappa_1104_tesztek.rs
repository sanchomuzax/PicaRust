//! A mappaáthelyezés alatti kéréssor és írási sorrend próbái (#1104).

use super::allapot_tesztek::kepmenu_sor_tesztek::{album_ini_ir, albumokkal_feltolt, ini_olvas};
use super::allapot_tesztek::{
    billentyu, blokkolo_athelyezes, hibasav, id, kijelolt, kuld, kulon_szalon, lap_var, lezarult,
    mozgatas_szakasz, sor_hossz, sor_ures, torlest_bekot, utem, Eredmeny, FOGLALT,
};
use super::tesztek::{kep, Kornyezet};
use crate::felulet::csoportos_szerkesztes_felulet::{bekot_kezelo, teszt_kesz_sorszam};
use crate::felulet::racs_felulet::FeluletiEsemeny;
use crate::felulet_generalt::{
    ImportalasAllapot, KeptalcaAllapot, MappaMuveletAllapot, MappaParbeszedFajta,
};
use crate::keptalca::felulet::TalcaEsemeny;
use crate::{
    AthelyezesAllapot, AthelyezesLap, GyujtemenyAllapot, GyujtemenyParbeszedFajta, HibasavAllapot,
    MentesAllapot, MenuAllapot, UjMappaAllapot,
};
use pr_index::AllapotAdat;
use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, SharedString};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;
use std::sync::mpsc;
use std::time::{Duration, Instant};

fn modositott_billentyu(k: &Kornyezet, ctrl: bool, shift: bool, betu: &str) {
    let ablak = k.p.app.window();
    if ctrl {
        ablak.dispatch_event(WindowEvent::KeyPressed {
            text: SharedString::from(Key::Control),
        });
    }
    if shift {
        ablak.dispatch_event(WindowEvent::KeyPressed {
            text: SharedString::from(Key::Shift),
        });
    }
    ablak.dispatch_event(WindowEvent::KeyPressed {
        text: SharedString::from(betu),
    });
    ablak.dispatch_event(WindowEvent::KeyReleased {
        text: SharedString::from(betu),
    });
    if shift {
        ablak.dispatch_event(WindowEvent::KeyReleased {
            text: SharedString::from(Key::Shift),
        });
    }
    if ctrl {
        ablak.dispatch_event(WindowEvent::KeyReleased {
            text: SharedString::from(Key::Control),
        });
    }
}

fn nezo_megnyit(k: &mut Kornyezet, ut: &Path) -> Eredmeny {
    let kep_id = id(k, ut)?;
    k.p.app
        .invoke_kep_megnyitva(i32::try_from(kep_id).map_err(|e| e.to_string())?);
    utem(k);
    assert!(k.p.app.get_nezo_nyitva(), "a nézőnek nyitva kell lennie");
    Ok(())
}

#[test]
fn a_sor_nem_indul_el_nyitott_mappa_megerosito_ablak_alatt() -> Eredmeny {
    let mut k = Kornyezet::uj()?;
    let (forras, masik) = (k.mappa("Nyári képek"), k.mappa("Cél mappa"));
    kijelolt(&mut k, &forras.join("a.jpg"))?;
    let valasz = blokkolo_athelyezes(&mut k, &forras, Some(masik.clone()), None)?;
    mozgatas_szakasz(&k);
    billentyu(&k, Key::F2);
    utem(&mut k);
    assert_eq!(sor_hossz(&k), 1);

    // A mappatörlés kérdése valódi jobb kattintásra és menütételre nyílik meg
    k.jobb_kattintas_a_soron(&masik)?;
    k.nyitott_tetel("folderMenuDeleteFolder")?;
    utem(&mut k);
    let parbeszed = k.p.app.global::<MappaMuveletAllapot>().get_parbeszed();
    assert_eq!(parbeszed, MappaParbeszedFajta::Torles, "a kérdés megnyílt");
    valasz.send(())?;
    let uj_a = masik.join("Nyári képek").join("a.jpg");
    k.var("az áthelyezés lezárul", |k| lezarult(k, &uj_a))?;
    assert_eq!(
        sor_hossz(&k),
        1,
        "a sor nem indulhat el nyitott mappatörlési megerősítés alatt"
    );
    assert_eq!(k.lap(), AthelyezesLap::Nincs);

    // Escape bezárja, majd más megerősítő ablak alatt is vár a sor
    billentyu(&k, Key::Escape);
    let parbeszed = k.p.app.global::<MappaMuveletAllapot>().get_parbeszed();
    assert_eq!(parbeszed, MappaParbeszedFajta::Nincs, "Escape bezárta");
    assert!(masik.is_dir(), "a célmappa megmaradt");
    k.p.app
        .global::<GyujtemenyAllapot>()
        .set_parbeszed(GyujtemenyParbeszedFajta::Torles);
    utem(&mut k);
    assert_eq!(
        sor_hossz(&k),
        1,
        "gyűjteménytörlés megerősítése alatt is vár"
    );

    k.p.app
        .global::<GyujtemenyAllapot>()
        .set_parbeszed(GyujtemenyParbeszedFajta::Nincs);
    k.p.app.global::<KeptalcaAllapot>().set_urites_kerdes(true);
    utem(&mut k);
    assert_eq!(sor_hossz(&k), 1, "tálcaürítés megerősítése alatt is vár");

    k.p.app.global::<KeptalcaAllapot>().set_urites_kerdes(false);
    lap_var(&mut k, AthelyezesLap::Atnevezes)?;
    assert!(sor_ures(&k));
    Ok(())
}

#[test]
fn a_lassitott_csoportos_csillagozas_megvarva_a_mozgatas_elott_felulet_szala_nem_all_meg(
) -> Eredmeny {
    let mut k = Kornyezet::felepitve(|gyoker| {
        let forras = gyoker.join("Nyári képek");
        kep(&forras.join("a.jpg"))?;
        kep(&gyoker.join("Cél mappa").join("z.jpg"))
    })?;
    let (forras, masik) = (k.mappa("Nyári képek"), k.mappa("Cél mappa"));
    let _orzo = bekot_kezelo(&k.p.app, &k.p.kezelo, &k.gyorstar);
    let a = forras.join("a.jpg");
    kijelolt(&mut k, &a)?;

    // Lassított csoportos csillagozás + utána sorban álló forgatás
    let (indult_ki, indult_be) = mpsc::channel();
    let (enged_ki, enged_be) = mpsc::channel();
    crate::felulet::csoportos_szerkesztes_felulet::teszt_kovetkezo_munkat_lassit(
        indult_ki, enged_be,
    );
    let kesz_elotte = teszt_kesz_sorszam();
    k.p.app
        .global::<MenuAllapot>()
        .invoke_csoportos_kerve("jelCsillagozas".into());
    k.p.app
        .global::<MenuAllapot>()
        .invoke_csoportos_kerve("menuBatchRotateRight".into());
    indult_be.recv_timeout(Duration::from_secs(5))?;

    let valasz = blokkolo_athelyezes(&mut k, &forras, Some(masik.clone()), None)?;
    let kezdet = Instant::now();
    valasz.send(())?;
    utem(&mut k);
    assert!(
        kezdet.elapsed() < Duration::from_millis(500),
        "a felület szála nem várhat a blokkolt csoportos írásra"
    );
    std::thread::sleep(Duration::from_millis(80));
    utem(&mut k);
    assert!(
        forras.is_dir(),
        "a mappa nem mozdulhat el, amíg a csoportos csillagozás tart"
    );

    enged_ki.send(())?;
    let uj = masik.join("Nyári képek");
    let uj_a = uj.join("a.jpg");
    k.var("az áthelyezés és mindkét csoportos írás vége", |k| {
        lezarult(k, &uj_a) && teszt_kesz_sorszam() >= kesz_elotte + 2
    })?;
    let uj_ini = ini_olvas(&uj);
    assert!(
        uj_ini.contains("star=yes"),
        "csillag az új helyen: {uj_ini}"
    );
    assert!(
        uj_ini.contains("rotate=rotate(1)"),
        "várakozó forgatás is lefutott mozgatás előtt: {uj_ini}"
    );
    assert!(
        !forras.exists(),
        "a régi mappa nem jöhet létre újra az áthelyezés után"
    );
    Ok(())
}

#[test]
fn a_rovid_irok_bevarasa_nem_blokkolja_a_felulet_szalat() -> Eredmeny {
    let mut k = Kornyezet::uj()?;
    let (forras, masik) = (k.mappa("Nyári képek"), k.mappa("Cél mappa"));
    let (indult_ki, indult_be) = mpsc::channel();
    let (enged_ki, enged_be) = mpsc::channel();
    let cel_fajl = forras.join("iro-jel.txt");
    let cel_klon = cel_fajl.clone();
    k.p.kezelo.athelyezes.irok.sorban(move || {
        let _ = indult_ki.send(());
        // engedély nélkül is véget ér, így a bevárás elbukik, nem örökre áll
        let _ = enged_be.recv_timeout(Duration::from_secs(20));
        let _ = fs::write(&cel_klon, b"kesz");
    });
    indult_be.recv_timeout(Duration::from_secs(5))?;

    let valasz = blokkolo_athelyezes(&mut k, &forras, Some(masik.clone()), None)?;
    assert!(
        !cel_fajl.exists(),
        "a mappaáthelyezés indítása nem blokkolhatja a felület szálát az irok.bevar() miatt"
    );
    valasz.send(())?;
    std::thread::sleep(Duration::from_millis(80));
    utem(&mut k);
    assert!(
        forras.is_dir(),
        "a mappa a blokkolt rövid író végéig nem mozdulhat el"
    );

    enged_ki.send(())?;
    let uj = masik.join("Nyári képek");
    let uj_a = uj.join("a.jpg");
    k.var("az áthelyezés vége", |k| lezarult(k, &uj_a))?;
    assert!(uj.join("iro-jel.txt").is_file());
    assert!(!forras.exists(), "a régi mappa nem jöhet létre újra");
    Ok(())
}

#[test]
fn a_nezeten_kivuli_csillagos_kep_sorba_allt_csillagvaltasa_levetelnel_nem_ad_hozza() -> Eredmeny {
    // 1. Sorba állt tálcás csillagváltás, átnevezés és törlés: közben a nézet albumra vált,
    // így a mozgatás nem látja a képeket a rács fotói közt; a levétel nem adhat hozzá csillagot
    let mut k = Kornyezet::uj()?;
    let (forras, masik) = (k.mappa("Nyári képek"), k.mappa("Cél mappa"));
    let _torles = torlest_bekot(&k, None);
    let a = forras.join("a.jpg");
    let b = forras.join("b.jpg");
    kep(&b)?;
    fs::write(
        masik.join(".picasa.ini"),
        "[.album:alb_z]\r\nname=Cél album\r\ntoken=alb_z\r\n[z.jpg]\r\nalbums=alb_z\r\n",
    )?;
    let mappak = pr_scan::fa_beolvas_kizarasokkal(&k.gyoker, &[]);
    let regi = k.p.kezelo.teljes_konyvtar();
    let valtozasok = pr_scan::kulonbseg(&regi, &mappak);
    k.p.kezelo.valtozasok_erkeztek(&k.p.app, valtozasok, mappak);
    albumokkal_feltolt(&mut k);
    utem(&mut k);
    k.p.kezelo.csillagok_beallit(HashSet::from([a.clone()]));

    let valasz = blokkolo_athelyezes(&mut k, &forras, Some(masik.clone()), None)?;
    mozgatas_szakasz(&k);
    kijelolt(&mut k, &a)?;
    utem(&mut k);
    kuld(&k, FeluletiEsemeny::Talca(TalcaEsemeny::Csillag))?;
    utem(&mut k);
    kijelolt(&mut k, &b)?;
    utem(&mut k);
    billentyu(&k, Key::F2);
    kuld(&k, FeluletiEsemeny::TorlesKerelem(vec![b.clone()]))?;
    utem(&mut k);
    assert_eq!(sor_hossz(&k), 3);

    // Az albumnézet csak a Cél mappa z.jpg képét mutatja: az a.jpg és a b.jpg nincs a nézetben
    kuld(&k, FeluletiEsemeny::AlbumValasztva("alb_z".into()))?;
    utem(&mut k);
    assert!(!k.fotok().contains(&a), "a kép nézeten kívülre került");

    valasz.send(())?;
    let uj = masik.join("Nyári képek");
    let uj_a = uj.join("a.jpg");
    let uj_b = uj.join("b.jpg");
    k.var(
        "az átnevezés ablaka megnyílik nézeten kívüli képre",
        |k| !k.p.kezelo.athelyezes.varakozo_iras_fut && k.lap() == AthelyezesLap::Atnevezes,
    )?;
    assert!(
        !ini_olvas(&uj).contains("star=yes"),
        "a nézeten kívüli csillaglevétel nem hagyhatja meg vagy adhatja hozzá a csillagot: {}",
        ini_olvas(&uj)
    );
    assert!(
        !k.p.kezelo.allapot.borrow().csillag_e(&uj_a),
        "a memóriában is lekerült a csillag"
    );

    // Az átnevezés lefut nézeten kívüli b.jpg-re
    k.p.app
        .global::<AthelyezesAllapot>()
        .set_atnevezes_nev("atnevezett".into());
    k.p.app.global::<AthelyezesAllapot>().invoke_valasz(1);
    let uj_atnevezett = uj.join("atnevezett.jpg");
    k.var("átnevezés kész", |_| {
        uj_atnevezett.is_file() && !uj_b.exists()
    })?;

    // 2. Nézeten kívüli törlés és memóriában csillag nélküli (lemezen csillagos) levétel
    kulon_szalon(move || {
        let mut k = Kornyezet::uj()?;
        let (forras, masik) = (k.mappa("Nyári képek"), k.mappa("Cél mappa"));
        let _torles = torlest_bekot(&k, None);
        fs::write(
            masik.join(".picasa.ini"),
            "[.album:alb_z]\r\nname=Cél album\r\ntoken=alb_z\r\n[z.jpg]\r\nalbums=alb_z\r\n",
        )?;
        albumokkal_feltolt(&mut k);
        let a = forras.join("a.jpg");
        let c = forras.join("Al").join("c.jpg");
        let valasz = blokkolo_athelyezes(&mut k, &forras, Some(masik.clone()), None)?;
        mozgatas_szakasz(&k);
        // a.jpg csillagos a lemezen, de a csillagos_kepek halmazból szándékosan kimarad
        k.p.kezelo.csillagok_beallit(HashSet::new());
        k.p.kezelo
            .athelyezes
            .varakozo
            .push_back(FeluletiEsemeny::TalcaCsillagUtak(vec![a.clone()]));
        kijelolt(&mut k, &c)?;
        utem(&mut k);
        billentyu(&k, Key::Delete);
        utem(&mut k);
        kuld(&k, FeluletiEsemeny::AlbumValasztva("alb_z".into()))?;
        utem(&mut k);
        assert!(!k.fotok().contains(&a) && !k.fotok().contains(&c));

        valasz.send(())?;
        lap_var(&mut k, AthelyezesLap::Megerosites)?;
        k.p.app
            .global::<AthelyezesAllapot>()
            .invoke_torles_valasz(1);
        let uj = masik.join("Nyári képek");
        let uj_c = uj.join("Al").join("c.jpg");
        k.var(
            "a nézeten kívüli kép törlődik és a csillag lekerül",
            |k| sor_ures(k) && !k.p.kezelo.athelyezes.varakozo_iras_fut && !uj_c.exists(),
        )?;
        assert!(
            !ini_olvas(&uj).contains("star=yes"),
            "memória nélküli nézeten kívüli levétel sem adhat hozzá csillagot: {}",
            ini_olvas(&uj)
        );
        Ok(())
    })?;
    Ok(())
}

#[test]
fn a_forgatast_a_tukrozest_es_az_effektet_is_sorba_allitja_athelyezes_alatt() -> Eredmeny {
    let mut k = Kornyezet::uj()?;
    let (forras, masik) = (k.mappa("Nyári képek"), k.mappa("Cél mappa"));
    let _orzo = bekot_kezelo(&k.p.app, &k.p.kezelo, &k.gyorstar);
    let a = forras.join("a.jpg");
    kijelolt(&mut k, &a)?;

    let valasz = blokkolo_athelyezes(&mut k, &forras, Some(masik.clone()), None)?;
    // Nyitott választó alatt mindhárom elutasítódik, nem ír a forrásba
    k.p.app
        .global::<MenuAllapot>()
        .invoke_csoportos_kerve("menuBatchRotateRight".into());
    assert_eq!(hibasav(&mut k), FOGLALT, "forgatás választó alatt");
    k.p.app
        .global::<MenuAllapot>()
        .invoke_csoportos_kerve("jelTukrozesVizszintes".into());
    assert_eq!(hibasav(&mut k), FOGLALT, "tükrözés választó alatt");
    k.p.app
        .global::<MenuAllapot>()
        .invoke_csoportos_kerve("menuBatchSepia".into());
    assert_eq!(hibasav(&mut k), FOGLALT, "effekt választó alatt");
    assert!(sor_ures(&k));

    // Mozgatás közben mindhárom sorba áll, forrásba még nem ír
    mozgatas_szakasz(&k);
    let kesz_elotte = teszt_kesz_sorszam();
    k.p.app
        .global::<MenuAllapot>()
        .invoke_csoportos_kerve("menuBatchRotateRight".into());
    k.p.app
        .global::<MenuAllapot>()
        .invoke_csoportos_kerve("jelTukrozesVizszintes".into());
    k.p.app
        .global::<MenuAllapot>()
        .invoke_csoportos_kerve("menuBatchSepia".into());
    utem(&mut k);
    assert_eq!(sor_hossz(&k), 3, "forgatás, tükrözés és effekt sorban");
    let regi_ini = ini_olvas(&forras);
    assert!(!regi_ini.contains("rotate="), "{regi_ini}");
    assert!(!regi_ini.contains("flipped="), "{regi_ini}");
    assert!(!regi_ini.contains("sepia="), "{regi_ini}");

    valasz.send(())?;
    let uj = masik.join("Nyári képek");
    k.var("mindhárom csoportos írás lefutott az új úton", |k| {
        sor_ures(k) && teszt_kesz_sorszam() >= kesz_elotte + 3
    })?;
    let uj_ini = ini_olvas(&uj);
    assert!(uj_ini.contains("rotate=rotate(1)"), "{uj_ini}");
    assert!(uj_ini.contains("flipped=flipped(1)"), "{uj_ini}");
    assert!(uj_ini.contains("sepia=1"), "{uj_ini}");
    Ok(())
}

#[test]
fn a_billentyuvel_inditott_export_importalas_es_beillesztes_sorba_all_es_lefut() -> Eredmeny {
    let mut k = Kornyezet::uj()?;
    let (forras, masik) = (k.mappa("Nyári képek"), k.mappa("Cél mappa"));
    let a = forras.join("a.jpg");
    let z = masik.join("z.jpg");
    kijelolt(&mut k, &a)?;
    let valasz = blokkolo_athelyezes(&mut k, &forras, Some(masik.clone()), None)?;
    mozgatas_szakasz(&k);
    k.p.app
        .global::<AthelyezesAllapot>()
        .set_fajl_vagolap_utak(slint::ModelRc::from([SharedString::from(
            z.to_string_lossy().as_ref(),
        )]));
    utem(&mut k);
    modositott_billentyu(&k, true, true, "S");
    modositott_billentyu(&k, true, false, "M");
    modositott_billentyu(&k, true, false, "V");
    utem(&mut k);
    assert_eq!(
        sor_hossz(&k),
        3,
        "export, import és beillesztés billentyűvel sorban"
    );

    valasz.send(())?;
    k.var("export párbeszéd megnyílt", |k| {
        k.p.app.global::<AthelyezesAllapot>().get_export_nyitva()
    })?;
    k.p.app
        .global::<AthelyezesAllapot>()
        .invoke_export_valasz(0);

    k.var("import párbeszéd megnyílt", |k| {
        k.p.app.global::<ImportalasAllapot>().get_nyitva()
    })?;
    k.p.app.global::<ImportalasAllapot>().set_nyitva(false);

    lap_var(&mut k, AthelyezesLap::Megerosites)?;
    k.p.app.global::<AthelyezesAllapot>().invoke_valasz(1);
    let beillesztett = masik.join("Nyári képek").join("z.jpg");
    k.var("beillesztés megtörtént a mozgatott mappába", |k| {
        sor_ures(k) && beillesztett.is_file()
    })?;
    Ok(())
}

#[test]
fn a_menubol_inditott_atnevezes_keptorles_es_a_nyitott_nezobol_sorba_allt_keres() -> Eredmeny {
    let mut k = Kornyezet::uj()?;
    let (forras, masik) = (k.mappa("Nyári képek"), k.mappa("Cél mappa"));
    let _torles = torlest_bekot(&k, None);
    let _orzo = bekot_kezelo(&k.p.app, &k.p.kezelo, &k.gyorstar);
    let a = forras.join("a.jpg");
    let c = forras.join("Al").join("c.jpg");
    kijelolt(&mut k, &a)?;

    let valasz = blokkolo_athelyezes(&mut k, &forras, Some(masik.clone()), None)?;
    mozgatas_szakasz(&k);
    k.p.menupont_kattintas("menuFile", "menuFileRename")?;
    k.p.menupont_kattintas("menuPicture", "menuBatchRename")?;
    k.p.menupont_kattintas("menuFile", "menuFileDelete")?;
    // Nyitott nézőből sorba állított csillag és forgatás a nézőben lévő c.jpg képre
    nezo_megnyit(&mut k, &c)?;
    k.p.app
        .global::<MenuAllapot>()
        .invoke_csoportos_kerve("menuBatchRotateRight".into());
    utem(&mut k);
    assert_eq!(sor_hossz(&k), 4);

    valasz.send(())?;
    for _ in 0..2 {
        lap_var(&mut k, AthelyezesLap::Atnevezes)?;
        k.p.app.global::<AthelyezesAllapot>().invoke_valasz(0);
    }
    lap_var(&mut k, AthelyezesLap::Megerosites)?;
    k.p.app
        .global::<AthelyezesAllapot>()
        .invoke_torles_valasz(1);

    let uj_al = masik.join("Nyári képek").join("Al");
    let uj_a = masik.join("Nyári képek").join("a.jpg");
    k.var(
        "menüből és nézőből kért műveletek lefutottak",
        |k| sor_ures(k) && !uj_a.exists() && ini_olvas(&uj_al).contains("rotate=rotate(1)"),
    )?;
    Ok(())
}

#[test]
fn a_sorbol_indulo_talcas_uj_album_datummal_beillesztes_es_mappatulajdonsag_vegremegy() -> Eredmeny
{
    let mut k = Kornyezet::uj()?;
    let (forras, masik) = (k.mappa("Nyári képek"), k.mappa("Cél mappa"));
    let a = forras.join("a.jpg");
    let z = masik.join("z.jpg");
    k.p.kezelo
        .allapot
        .borrow_mut()
        .felirat_adatok_beallit(HashMap::from([(
            a.as_os_str().to_owned(),
            AllapotAdat {
                felveteli_ido: Some("2024-05-10T12:00:05".into()),
                ..AllapotAdat::default()
            },
        )]));
    albumokkal_feltolt(&mut k);
    utem(&mut k);
    kijelolt(&mut k, &a)?;
    let valasz = blokkolo_athelyezes(&mut k, &forras, Some(masik.clone()), None)?;
    mozgatas_szakasz(&k);
    k.p.app
        .global::<AthelyezesAllapot>()
        .set_fajl_vagolap_utak(slint::ModelRc::from([SharedString::from(
            z.to_string_lossy().as_ref(),
        )]));
    utem(&mut k);
    kuld(&k, FeluletiEsemeny::FajlmuveletKerelem(0))?;
    kuld(&k, FeluletiEsemeny::Talca(TalcaEsemeny::UjAlbum))?;
    kuld(&k, FeluletiEsemeny::Talca(TalcaEsemeny::KepmenuUjAlbum))?;
    kuld(&k, FeluletiEsemeny::MappaTulajdonsagKerelem(forras.clone()))?;
    utem(&mut k);
    assert_eq!(sor_hossz(&k), 4);

    valasz.send(())?;
    let uj_mappa = masik.join("Nyári képek");
    // 1. Beillesztés az új útra
    lap_var(&mut k, AthelyezesLap::Megerosites)?;
    k.p.app.global::<AthelyezesAllapot>().invoke_valasz(1);
    let beillesztett = uj_mappa.join("z.jpg");
    k.var("beillesztés kész", |_| beillesztett.is_file())?;

    // 2. Tálcás Új album végrehajtása
    lap_var(&mut k, AthelyezesLap::UjMappa)?;
    let album_ablak = k.p.app.global::<UjMappaAllapot>();
    album_ablak.set_nev("SorAlbum".into());
    k.p.app.global::<AthelyezesAllapot>().invoke_valasz(1);
    k.var("tálcás új album beíródott", |_| {
        ini_olvas(&uj_mappa).contains("name=SorAlbum")
    })?;

    // 3. Sorba állt Képmenü Új album dátuma (a kép felvételi dátuma alapján)
    lap_var(&mut k, AthelyezesLap::UjMappa)?;
    assert_eq!(
        k.p.app.global::<UjMappaAllapot>().get_datum().as_str(),
        "2024. 05. 10."
    );
    k.p.app.global::<AthelyezesAllapot>().invoke_valasz(0);

    // 4. Mappatulajdonságok ablak és mentés az új útra
    lap_var(&mut k, AthelyezesLap::UjMappa)?;
    let tul = k.p.app.global::<UjMappaAllapot>();
    assert!(tul.get_meglevo_mappa());
    assert_eq!(tul.get_nev().as_str(), "Nyári képek");
    tul.set_leiras("Mozgatott leírás".into());
    k.p.app.global::<AthelyezesAllapot>().invoke_valasz(1);
    k.var("mappaleírás mentve az új útra", |k| {
        sor_ures(k) && ini_olvas(&uj_mappa).contains("Mozgatott leírás")
    })?;
    Ok(())
}

#[test]
fn a_maradek_1090_hiba_utani_sor_sikertelen_athelyezes_es_talca_csillaggomb() -> Eredmeny {
    // 1. Áthelyezés nélkül az Új album és az albumból kivétel azonnal fut
    let mut k = Kornyezet::uj()?;
    let forras = k.mappa("Nyári képek");
    album_ini_ir(&forras, true)?;
    albumokkal_feltolt(&mut k);
    let a = forras.join("a.jpg");
    kijelolt(&mut k, &a)?;
    kuld(&k, FeluletiEsemeny::Talca(TalcaEsemeny::UjAlbum))?;
    utem(&mut k);
    assert_eq!(k.lap(), AthelyezesLap::UjMappa, "új album azonnal nyílik");
    k.p.app.global::<AthelyezesAllapot>().invoke_valasz(0);
    utem(&mut k);
    kuld(
        &k,
        FeluletiEsemeny::Talca(TalcaEsemeny::AlbumbolKivesz("alb1".into(), vec![a.clone()])),
    )?;
    k.var("albumból kivétel azonnal lefut", |_| {
        !ini_olvas(&forras).contains("[a.jpg]\r\nalbums=alb1")
    })?;

    // 2. Sikertelen áthelyezés (választó Mégse / hiba) után a sor a régi úton fut le + tálca csillaggomb
    k.p.kezelo.csillagok_beallit(HashSet::from([a.clone()]));
    let valasz = blokkolo_athelyezes(&mut k, &forras, None, None)?;
    mozgatas_szakasz(&k);
    k.p.app
        .set_fokuszalt_kep(i32::try_from(id(&k, &a)?).unwrap_or(-1));
    k.p.kezelo
        .kijeloles
        .kattintas(id(&k, &a)?, true, false, None);
    k.p.kezelo.kijeloles_frissites(&k.p.app);
    kuld(&k, FeluletiEsemeny::Talca(TalcaEsemeny::CsillagGomb))?;
    utem(&mut k);
    assert_eq!(sor_hossz(&k), 1);
    valasz.send(())?;
    k.var(
        "sikertelen áthelyezés után régi úton lefut a csillaggomb",
        |k| sor_ures(k) && !ini_olvas(&forras).contains("star=yes"),
    )?;

    // 3. Írási hiba után a sor továbbmegy + törölt képre albumhoz adás elmarad
    kulon_szalon(move || {
        let mut k = Kornyezet::felepitve(|gyoker| {
            let forras = gyoker.join("Nyári képek");
            kep(&forras.join("a.jpg"))?;
            kep(&forras.join("b.jpg"))?;
            kep(&forras.join("c.jpg"))?;
            kep(&gyoker.join("Cél mappa").join("IrasHiba").join("x.jpg"))?;
            kep(&gyoker.join("Cél mappa").join("z.jpg"))
        })?;
        let (forras, masik) = (k.mappa("Nyári képek"), k.mappa("Cél mappa"));
        let hibas_mappa = masik.join("IrasHiba");
        let hibas_kep = hibas_mappa.join("x.jpg");
        let _torles = torlest_bekot(&k, None);
        fs::write(
            forras.join(".picasa.ini"),
            "[.album:alb1]\r\nname=Nyári album\r\ntoken=alb1\r\n[c.jpg]\r\nalbums=alb1\r\n",
        )?;
        albumokkal_feltolt(&mut k);
        let a = forras.join("a.jpg");
        let b = forras.join("b.jpg");

        let valasz = blokkolo_athelyezes(&mut k, &forras, Some(masik.clone()), None)?;
        mozgatas_szakasz(&k);
        // Valódi írási hiba: a .picasa.ini helyén mappa áll, így az albumhoz adás elbukik
        fs::create_dir_all(hibas_mappa.join(".picasa.ini"))?;
        k.p.kezelo
            .athelyezes
            .varakozo
            .push_back(FeluletiEsemeny::AlbumhozAdUtak(
                "alb1".into(),
                vec![hibas_kep],
            ));
        kijelolt(&mut k, &a)?;
        utem(&mut k);
        billentyu(&k, Key::Delete);
        kuld(
            &k,
            FeluletiEsemeny::Talca(TalcaEsemeny::AlbumhozAd("alb1".into(), vec![a.clone()])),
        )?;
        kijelolt(&mut k, &b)?;
        utem(&mut k);
        kuld(&k, FeluletiEsemeny::Talca(TalcaEsemeny::Csillag))?;
        utem(&mut k);
        assert_eq!(sor_hossz(&k), 4);

        valasz.send(())?;
        lap_var(&mut k, AthelyezesLap::Megerosites)?;
        k.p.app
            .global::<AthelyezesAllapot>()
            .invoke_torles_valasz(1);
        let uj = masik.join("Nyári képek");
        k.var(
            "hiba és elmaradt albumhoz adás után a többi tétel lefut",
            |k| {
                sor_ures(k)
                    && !k.p.kezelo.athelyezes.varakozo_iras_fut
                    && ini_olvas(&uj).contains("star=yes")
            },
        )?;
        assert!(!k.p.app.global::<HibasavAllapot>().get_szoveg().is_empty());
        assert!(!uj.join("a.jpg").exists());
        assert!(!ini_olvas(&uj).contains("[a.jpg]"));
        Ok(())
    })?;
    Ok(())
}

#[test]
fn az_osszes_visszavonasa_athelyezes_alatt_sorba_all_es_az_uj_helyen_torol() -> Eredmeny {
    let mut k = Kornyezet::uj()?;
    let (forras, masik) = (k.mappa("Nyári képek"), k.mappa("Cél mappa"));
    let _orzo = bekot_kezelo(&k.p.app, &k.p.kezelo, &k.gyorstar);
    fs::write(
        forras.join(".picasa.ini"),
        "[a.jpg]\r\nfilters=sepia=1;\r\nstar=yes\r\n",
    )?;
    let a = forras.join("a.jpg");
    kijelolt(&mut k, &a)?;
    let valasz = blokkolo_athelyezes(&mut k, &forras, Some(masik.clone()), None)?;
    mozgatas_szakasz(&k);
    let kesz_elotte = teszt_kesz_sorszam();
    k.p.app
        .global::<MenuAllapot>()
        .invoke_csoportos_kerve("menuPictureUndoAllEdits".into());
    k.var("megnyílt a kérdés", |k| {
        k.p.app.global::<MentesAllapot>().get_parbeszed() == 6
    })?;
    k.p.app.global::<MentesAllapot>().invoke_osszes_valasz(true);
    utem(&mut k);
    assert_eq!(sor_hossz(&k), 1, "a törlés a várakozó sorba állt");
    assert!(
        ini_olvas(&forras).contains("filters=sepia=1;"),
        "forrásba még nem írt"
    );
    valasz.send(())?;
    let uj = masik.join("Nyári képek");
    k.var("a törlés lefutott az új úton", |k| {
        sor_ures(k) && teszt_kesz_sorszam() > kesz_elotte
    })?;
    let uj_ini = ini_olvas(&uj);
    assert!(!uj_ini.contains("filters="), "{uj_ini}");
    assert!(uj_ini.contains("star=yes"), "{uj_ini}");
    Ok(())
}
