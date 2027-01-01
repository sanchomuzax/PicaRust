//! A #944 befejezése: a Mégse után megmaradó visszavonás, a megszakított és
//! a hibás köteg visszavonása, a tíz pont két mappában, és a nem szabályos
//! alakú meglévő lánc írása.

use super::*;
use crate::HibasavAllapot;
use std::sync::mpsc;

/// Az ini bájtjai az időbélyeg sor maszkolásával, ahogy a PicasaPy mintában.
fn maszkolt(mappa: &Path) -> String {
    let nyers = fs::read(mappa.join(".picasa.ini")).unwrap_or_default();
    String::from_utf8_lossy(&nyers)
        .split("\r\n")
        .map(|sor| match sor.strip_prefix("backuphash=") {
            Some(ertek) if ertek.parse::<u16>().is_ok() => "backuphash=X",
            _ => sor,
        })
        .collect::<Vec<_>>()
        .join("\r\n")
}

/// Ha a várakozó effektet a Mégse az első mappa előtt állítja meg, az előző
/// köteg továbbra is visszavonható, és a futó effekt sem ír.
#[test]
fn varakozo_effekt_megse_utan_az_elozo_koteg_visszavonhato() -> Eredmeny {
    let (mut proba, _tar, mappa, _orzo) = felulettel("csoportos-varakozo-megse")?;
    proba.kep_kattintas(2, &[])?;
    proba.menupont_kattintas("menuPicture", "menuBatchSepia")?;
    var(&mut proba, "szépia", |_| van_visszavonas())?;
    assert_eq!(ini(&mappa).matches("sepia=1;").count(), 2);
    // a következő munka a szál elején megáll, a második effekt mögötte várakozik
    let (indult_ki, indult_be) = mpsc::channel();
    let (enged_ki, enged_be) = mpsc::channel();
    crate::felulet::csoportos_szerkesztes_felulet::teszt_kovetkezo_munkat_lassit(
        indult_ki, enged_be,
    );
    proba.menupont_kattintas("menuPicture", "menuBatchWarmify")?;
    indult_be
        .recv_timeout(Duration::from_secs(5))
        .map_err(|hiba| hiba.to_string())?;
    proba.menupont_kattintas("menuPicture", "menuBatchBlackWhite")?;
    assert!(!van_visszavonas(), "függő effekt alatt él a visszavonás");
    proba.kattint(926.0, 314.0, &[]); // a Mégse gomb közepe
    enged_ki.send(()).map_err(|hiba| hiba.to_string())?;
    var(
        &mut proba,
        "az előző visszavonás visszatérése",
        |proba| van_visszavonas() && !panel(proba).get_aktiv(),
    )?;
    let tartalom = ini(&mappa);
    assert!(!tartalom.contains("warm=1;"), "{tartalom}");
    assert!(!tartalom.contains("bw=1;"), "{tartalom}");
    assert_eq!(tartalom.matches("sepia=1;").count(), 2, "{tartalom}");
    proba.menupont_kattintas("menuEdit", "menuEditUndoBatchEdit")?;
    var(&mut proba, "az előző köteg visszavonása", |_| {
        ini(&mappa).matches("sepia=1;").count() == 1
    })
}

/// A megszakított köteg már megírt mappája visszavonható, a ki nem kezdett
/// mappa érintetlen marad.
#[test]
fn a_megszakitott_koteg_megirt_mappaja_visszavonhato() -> Eredmeny {
    let (mut proba, _tar, mappa, _orzo) = felulettel("csoportos-megszakitott-visszavonas")?;
    let mappa2 = mappa.with_file_name("mappa2");
    let nagy = format!("{}\n{}", ini(&mappa), "# sor\n".repeat(60_000));
    ir(&mappa.join(".picasa.ini"), nagy.as_bytes())?;
    ket_mappas_kijeloles(&mut proba, 3);
    proba.menupont_kattintas("menuPicture", "menuBatchSepia")?;
    elso_iras_elindult(&mappa)?;
    proba.kattint(926.0, 314.0, &[]); // a Mégse gomb közepe
    panel_vege(&mut proba)?;
    var(&mut proba, "a megszakított köteg visszavonása", |_| {
        van_visszavonas()
    })?;
    assert!(ini(&mappa).contains("sepia=1;sepia=1;"), "{}", ini(&mappa));
    assert!(!ini(&mappa2).contains("sepia"), "{}", ini(&mappa2));
    proba.menupont_kattintas("menuEdit", "menuEditUndoBatchEdit")?;
    var(&mut proba, "visszavonás", |_| {
        !van_visszavonas() && !ini(&mappa).contains("sepia=1;sepia")
    })?;
    assert_eq!(ini(&mappa2), "[d.jpg]\nfilters=warm=1;\n");
    Ok(())
}

/// A hibás köteg már megírt mappája visszavonható, a hibás mappa ini-je
/// bájtra változatlan marad.
#[test]
fn a_hibas_koteg_megirt_mappaja_visszavonhato() -> Eredmeny {
    let (mut proba, _tar, mappa, _orzo) = felulettel("csoportos-hibas-visszavonas")?;
    let mappa2 = mappa.with_file_name("mappa2");
    fs::create_dir_all(mappa2.join(".picasa.ini.bak")).map_err(|hiba| hiba.to_string())?;
    ket_mappas_kijeloles(&mut proba, 3);
    proba.menupont_kattintas("menuPicture", "menuBatchSepia")?;
    var(&mut proba, "hiba és visszavonás", |proba| {
        van_visszavonas() && !proba.app.global::<HibasavAllapot>().get_szoveg().is_empty()
    })?;
    assert!(ini(&mappa).contains("sepia=1;sepia=1;"), "{}", ini(&mappa));
    assert_eq!(ini(&mappa2), "[d.jpg]\nfilters=warm=1;\n");
    proba.menupont_kattintas("menuEdit", "menuEditUndoBatchEdit")?;
    var(&mut proba, "visszavonás", |_| {
        !van_visszavonas() && !ini(&mappa).contains("sepia=1;sepia")
    })?;
    assert_eq!(ini(&mappa2), "[d.jpg]\nfilters=warm=1;\n");
    Ok(())
}

/// Mind a tíz pont két mappában, valódi menükattintással: az ini bájtjai az
/// alkalmazás és a visszavonás után is a PicasaPy kimenetét adják. A
/// forgatás nem vonható vissza.
#[test]
fn tiz_pont_ket_mappaban_menukattintassal_es_visszavonas_utan() -> Eredmeny {
    allapot_nullazasa();
    let jpg = fs::read(picasapy_referencia_fajl(
        "picasapy-idobelyeg/bemenet_1.jpg",
    )?)
    .map_err(|hiba| hiba.to_string())?;
    let tar = Tar::uj("csoportos-tiz-pont-ket-mappa")?;
    let (lib, gyorstar) = (tar.mappa("keptar")?, tar.mappa("gyorstar")?);
    let pontok = [
        ("menuBatchAutoContrast", "autolight=1;"),
        ("menuBatchAutoColor", "autocolor=1;"),
        ("menuBatchEnhance", "enhance=1;"),
        ("menuBatchSepia", "sepia=1;"),
        ("menuBatchSharpen", "unsharp2=1,0.600000;"),
        ("menuBatchWarmify", "warm=1;"),
        ("menuBatchFilmGrain", "grain2=1;"),
        ("menuBatchBlackWhite", "bw=1;"),
        ("menuBatchRotateRight", "rotate=rotate(1)"),
        ("menuBatchRotateLeft", "rotate=rotate(3)"),
    ];
    let kezdet = "[kep-0.jpg]\r\nfilters=sepia=1;\r\ncrop=rect64(1)\r\n";
    for (pont, _) in &pontok {
        for vege in ["a", "b"] {
            let mappa = lib.join(format!("{pont}-{vege}"));
            ir(&mappa.join("kep-0.jpg"), &jpg)?;
            ir(&mappa.join(".picasa.ini"), kezdet.as_bytes())?;
        }
    }
    let (mut proba, _orzo) = indit_proba(&gyorstar, &lib)?;
    utemek(&mut proba, 4);
    for (pont, tag) in pontok {
        let mappak = [lib.join(format!("{pont}-a")), lib.join(format!("{pont}-b"))];
        let mut indexek = Vec::new();
        for mappa in &mappak {
            let kep = mappa.join("kep-0.jpg");
            indexek.push(
                proba
                    .kezelo
                    .allapot
                    .borrow()
                    .fotok
                    .iter()
                    .position(|foto| foto.ut == kep)
                    .ok_or_else(|| format!("nincs a rácsban: {pont}"))?,
            );
        }
        proba
            .kezelo
            .kijeloles
            .kattintas(indexek[0], false, false, None);
        proba
            .kezelo
            .kijeloles
            .kattintas(indexek[1], true, false, None);
        proba.kezelo.kijeloles_frissites(&proba.app);
        proba.kezelo.utem(&proba.app);
        assert_eq!(proba.kijelolt(), indexek, "{pont}");
        let forgatas = tag.starts_with("rotate=");
        let vart = if forgatas {
            format!(
                "[kep-0.jpg]\r\nfilters=sepia=1;\r\ncrop=rect64(1)\r\n{tag}\r\nbackuphash=X\r\n"
            )
        } else {
            format!("[kep-0.jpg]\r\nfilters=sepia=1;{tag}\r\ncrop=rect64(1)\r\nbackuphash=X\r\n")
        };
        proba.menupont_kattintas("menuPicture", pont)?;
        let cim = format!("{pont} két mappában");
        var(&mut proba, &cim, |_| {
            mappak.iter().all(|mappa| maszkolt(mappa) == vart) && (forgatas || van_visszavonas())
        })?;
        if forgatas {
            assert!(!van_visszavonas(), "{pont} visszavonást adott");
            continue;
        }
        proba.menupont_kattintas("menuEdit", "menuEditUndoBatchEdit")?;
        let vart = "[kep-0.jpg]\r\nfilters=sepia=1;\r\ncrop=rect64(1)\r\nbackuphash=X\r\n";
        let cim = format!("{pont} visszavonása");
        var(&mut proba, &cim, |_| {
            mappak.iter().all(|mappa| maszkolt(mappa) == vart) && !van_visszavonas()
        })?;
    }
    Ok(())
}

/// A nem szabályos alakú meglévő lánc írása a PicasaPy kimenetét adja, a
/// visszavonás a nyers előző értéket adja vissza, az egyenlőségjel nélküli
/// tag mappája pedig nem íródik.
#[test]
fn a_hibas_alaku_lanc_irasa_es_visszavonasa() -> Eredmeny {
    let tar = Tar::uj("csoportos-szabalytalan-lanc")?;
    let (elso, masodik) = (tar.mappa("elso")?, tar.mappa("masodik")?);
    ir(
        &elso.join(".picasa.ini"),
        b"[a.jpg]\r\nfilters=Sepia=1;\r\n",
    )?;
    ir(
        &masodik.join(".picasa.ini"),
        b"[b.jpg]\r\nfilters=colorfix=1,ff8040,0.500000;\r\n",
    )?;
    let utak = vec![elso.join("a.jpg"), masodik.join("b.jpg")];
    let kesz = alkalmaz(&utak, "warm", &AtomicBool::new(false), &|_, _, _, _| {});
    assert!(kesz.hiba.is_none(), "{:?}", kesz.hiba);
    assert_eq!(
        maszkolt(&elso),
        "[a.jpg]\r\nfilters=sepia=1;warm=1;\r\nbackuphash=X\r\n"
    );
    assert_eq!(
        maszkolt(&masodik),
        "[b.jpg]\r\nfilters=colorfix=1,0.500000,ff8040;warm=1;\r\nbackuphash=X\r\n"
    );
    let kesz = visszavonas(&kesz.korabbi, &AtomicBool::new(false), &|_, _, _, _| {});
    assert!(kesz.hiba.is_none(), "{:?}", kesz.hiba);
    assert_eq!(
        maszkolt(&elso),
        "[a.jpg]\r\nfilters=Sepia=1;\r\nbackuphash=X\r\n"
    );
    assert_eq!(
        maszkolt(&masodik),
        "[b.jpg]\r\nfilters=colorfix=1,ff8040,0.500000;\r\nbackuphash=X\r\n"
    );
    // egyenlőségjel nélküli tag: a jó mappa íródik és visszavonható, a hibás
    // mappa ini-je bájtra változatlan
    let (jo, hibas) = (tar.mappa("jo")?, tar.mappa("hibas")?);
    ir(&jo.join(".picasa.ini"), b"[a.jpg]\r\nfilters=sepia=1;\r\n")?;
    let hibas_kezdet = b"[c.jpg]\r\nfilters=sepia;\r\n";
    ir(&hibas.join(".picasa.ini"), hibas_kezdet)?;
    let utak = vec![jo.join("a.jpg"), hibas.join("c.jpg")];
    let kesz = alkalmaz(&utak, "bw", &AtomicBool::new(false), &|_, _, _, _| {});
    assert!(kesz.hiba.is_some(), "a hibás tag nem adott hibát");
    assert_eq!(kesz.utak, utak[..1]);
    assert_eq!(
        fs::read(hibas.join(".picasa.ini"))
            .map_err(|hiba| hiba.to_string())?
            .as_slice(),
        hibas_kezdet.as_slice()
    );
    let kesz = visszavonas(&kesz.korabbi, &AtomicBool::new(false), &|_, _, _, _| {});
    assert!(kesz.hiba.is_none(), "{:?}", kesz.hiba);
    assert_eq!(
        maszkolt(&jo),
        "[a.jpg]\r\nfilters=sepia=1;\r\nbackuphash=X\r\n"
    );
    Ok(())
}

/// A vörösszem kapcsolása a névre illesztve, a futtatott PicasaPy mért
/// kimeneteivel: minden pontosan `redeye` nevű tag törlődik, a paraméteres
/// kézi javítás is, különben `redeye=1` kerül a végére, a `Redeye` név nem
/// egyezik, az írás kanonikusra rendezi. Kiürülő láncnál a `filters` kulcs
/// törlődik, a kézi javítás a visszavonással jön vissza.
#[test]
fn vorosszem_kapcsolasa_bajtra_ket_mappaban() -> Eredmeny {
    let tar = Tar::uj("csoportos-vorosszem-bajt")?;
    let (elso, masodik) = (tar.mappa("elso")?, tar.mappa("masodik")?);
    let (harmadik, negyedik) = (tar.mappa("harmadik")?, tar.mappa("negyedik")?);
    ir(
        &elso.join(".picasa.ini"),
        b"[a.jpg]\r\nfilters=sepia=1;redeye=1,eye64(3f845bcb59418507);\r\ncrop=rect64(1)\r\n",
    )?;
    ir(
        &masodik.join(".picasa.ini"),
        b"[b.jpg]\r\nfilters=redeye=1;sepia=1;redeye=1,eye64(3f845bcb59418507);\r\nstar=yes\r\n",
    )?;
    ir(
        &harmadik.join(".picasa.ini"),
        b"[c.jpg]\r\nfilters=redeye=1,eye64(3f845bcb59418507);\r\nstar=yes\r\n",
    )?;
    ir(
        &negyedik.join(".picasa.ini"),
        b"[d.jpg]\r\nfilters=Redeye=1;sepia=1;\r\n",
    )?;
    let utak = vec![
        elso.join("a.jpg"),
        masodik.join("b.jpg"),
        harmadik.join("c.jpg"),
        negyedik.join("d.jpg"),
    ];
    let kesz = alkalmaz(&utak, "redeye", &AtomicBool::new(false), &|_, _, _, _| {});
    assert!(kesz.hiba.is_none(), "{:?}", kesz.hiba);
    assert_eq!(
        maszkolt(&elso),
        "[a.jpg]\r\nfilters=sepia=1;\r\ncrop=rect64(1)\r\nbackuphash=X\r\n"
    );
    assert_eq!(
        maszkolt(&masodik),
        "[b.jpg]\r\nfilters=sepia=1;\r\nstar=yes\r\nbackuphash=X\r\n"
    );
    assert_eq!(
        maszkolt(&harmadik),
        "[c.jpg]\r\nstar=yes\r\nbackuphash=X\r\n"
    );
    assert!(
        ini(&negyedik).contains("filters=redeye=1;sepia=1;redeye=1;"),
        "{}",
        ini(&negyedik)
    );
    // a kézi javítás a visszavonással jön vissza
    let kesz = visszavonas(&kesz.korabbi, &AtomicBool::new(false), &|_, _, _, _| {});
    assert!(kesz.hiba.is_none(), "{:?}", kesz.hiba);
    assert!(
        ini(&elso).contains("filters=sepia=1;redeye=1,eye64(3f845bcb59418507);"),
        "{}",
        ini(&elso)
    );
    assert!(
        ini(&harmadik).contains("filters=redeye=1,eye64(3f845bcb59418507);"),
        "{}",
        ini(&harmadik)
    );
    let kesz = alkalmaz(&utak, "redeye", &AtomicBool::new(false), &|_, _, _, _| {});
    assert!(kesz.hiba.is_none(), "{:?}", kesz.hiba);
    assert!(ini(&elso).contains("filters=sepia=1;"), "{}", ini(&elso));
    assert!(
        ini(&negyedik).contains("filters=redeye=1;sepia=1;redeye=1;"),
        "{}",
        ini(&negyedik)
    );
    // újra kapcsolva a pontos nevű tagok mind törlődnek, a többi lánc a
    // hiányzó tagot kapja a végére, az egyetlen kézi javítás kulcsa törlődik
    let kesz = alkalmaz(&utak, "redeye", &AtomicBool::new(false), &|_, _, _, _| {});
    assert!(kesz.hiba.is_none(), "{:?}", kesz.hiba);
    assert!(
        ini(&elso).contains("filters=sepia=1;redeye=1;"),
        "{}",
        ini(&elso)
    );
    assert!(
        ini(&masodik).contains("filters=sepia=1;redeye=1;"),
        "{}",
        ini(&masodik)
    );
    assert!(
        ini(&harmadik).contains("filters=redeye=1;"),
        "{}",
        ini(&harmadik)
    );
    assert!(
        ini(&negyedik).contains("filters=sepia=1;"),
        "{}",
        ini(&negyedik)
    );
    Ok(())
}

/// Valódi menükattintással két mappában: a meglévő vörösszem lekerül, a
/// második kattintás visszateszi, a köteg visszavonása az előző láncot adja.
#[test]
fn vorosszem_menupont_ket_mappaban_kapcsol_es_visszavonhato() -> Eredmeny {
    let (mut proba, _tar, mappa, _orzo) = felulettel("csoportos-vorosszem-menu")?;
    let mappa2 = mappa.with_file_name("mappa2");
    ir(
        &mappa.join(".picasa.ini"),
        b"[a.jpg]\nfilters=sepia=1;redeye=1;\n",
    )?;
    ir(
        &mappa2.join(".picasa.ini"),
        b"[d.jpg]\nfilters=warm=1;redeye=1;\n",
    )?;
    ket_mappas_kijeloles(&mut proba, 3);
    assert!(elerheto(&proba, "menuBatchAutoRedeye"));
    proba.menupont_kattintas("menuPicture", "menuBatchAutoRedeye")?;
    var(&mut proba, "vörösszem levétele", |_| {
        van_visszavonas() && !ini(&mappa).contains("redeye") && !ini(&mappa2).contains("redeye")
    })?;
    assert!(ini(&mappa).contains("filters=sepia=1;"), "{}", ini(&mappa));
    assert!(ini(&mappa2).contains("filters=warm=1;"), "{}", ini(&mappa2));
    proba.menupont_kattintas("menuPicture", "menuBatchAutoRedeye")?;
    var(&mut proba, "vörösszem újra", |_| {
        van_visszavonas()
            && !super::super::sor_kapu::fuggo_effekt()
            && ini(&mappa).contains("filters=sepia=1;redeye=1;")
            && ini(&mappa2).contains("filters=warm=1;redeye=1;")
    })?;
    proba.menupont_kattintas("menuEdit", "menuEditUndoBatchEdit")?;
    var(&mut proba, "vörösszem visszavonása", |_| {
        !van_visszavonas()
            && !super::super::sor_kapu::fuggo_effekt()
            && !ini(&mappa).contains("redeye")
            && !ini(&mappa2).contains("redeye")
    })
}
