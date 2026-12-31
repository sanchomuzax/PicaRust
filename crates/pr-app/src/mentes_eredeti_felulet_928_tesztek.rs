//! A Visszaállítás és Mentés visszavonása #928-as körének felületi próbái: részleges
//! hiba utáni rácsfrissítés, hibarészletek szövege, több képes frissülés, nézőmenü-törlés
//! és a `billentyuk.txt` teljes ellenőrzése.

use super::*;

/// A kérdés megnyitása; amíg az előző művelet lezárása úton van, a menüpont nem hat.
fn kerdes_ujranyitasa(pad: &mut Pad) -> Eredmeny {
    let veg = Instant::now() + Duration::from_secs(30);
    while Instant::now() < veg {
        pad.menubol("menuFileRevert")?;
        if pad.lap() == 4 {
            return Ok(());
        }
        kivar(pad);
    }
    Err("nem nyílt meg a Visszaállítás kérdése".into())
}

#[test]
fn reszleges_hiba_utan_is_frissul_a_belyegkep_es_urul_a_gyorstar() -> Eredmeny {
    reszleges_hiba_utani_frissules("undo", "A visszavonás meghiúsult")
}

#[test]
fn a_visszaallitas_reszleges_hibaja_utan_is_frissul_a_belyegkep_es_urul_a_gyorstar() -> Eredmeny {
    reszleges_hiba_utani_frissules("vissza", "A visszaállítás meghiúsult")
}

/// A `gomb` művelete az ini-nél elbukik, és a kép visszaírása is: a rács ilyenkor a lemezen
/// maradt (már eredeti) képet mutatja.
fn reszleges_hiba_utani_frissules(gomb: &str, mondat: &str) -> Eredmeny {
    let mut pad = Pad::uj(&format!("elter-{gomb}"), &["kep.jpg"], SZEPIA_FORGATVA)?;
    let kep = pad.mappa.join("kep.jpg");
    let gyorstar = pad.mappa.join("gyorstar");
    let adat = jo(fs::metadata(&kep))?;
    let elotte_gyorstar = pr_thumbs::belyegkep::gyorstar_ut(
        &gyorstar,
        &kep,
        adat.len(),
        pr_scan::modositasi_ido_ns(&adat),
    );

    mentve(&pad, "kep.jpg")?;
    crate::munkasok::indit_belyegkep_szalak(
        1,
        &pad.proba.kezelo.munkak,
        &pad.proba.kezelo.eredmeny_ki,
        &gyorstar,
    );
    let cella = pad.proba.cella_kozepe(0)?;
    var_melegseg(&mut pad, cella, "a mentett kép bélyegképe szépia", true)?;
    pad.proba.kep_kattintas(0, &[])?;
    pad.var("engedélyezett a Visszaállítás", Pad::visszaallithato)?;

    // a visszavont fájl méretéhez és idejéhez elavult bejegyzést teszünk a lemezes gyorstárba
    jo(fs::create_dir_all(
        elotte_gyorstar.parent().ok_or("nincs gyorstármappa")?,
    ))?;
    // érvényes, vörös kép: törlés nélkül ez jelenne meg a rácsban
    jo(RgbImage::from_pixel(64, 48, image::Rgb([255, 0, 0])).save(&elotte_gyorstar))?;
    let regi = jo(fs::read(&elotte_gyorstar))?;

    // a művelet az ini-nél elbukik, és a kép visszaírása is
    kapu::hibat_ker(&kep, Pont::Ini);
    kapu::hibat_ker_hanyadik(&kep, Pont::Atnevezes, 1);

    visszaallitas_kerdes_megnyitasa(&mut pad)?;
    pad.egerrel(pad.vissza_gomb_helye(gomb));
    pad.var("megjelent az eltérő állapot hibaablaka", |p| {
        p.lap() == 3
    })?;
    let ablak = pad.proba.app.global::<MentesAllapot>();
    assert_eq!(ablak.get_cim().as_str(), "A fájlművelet nem sikerült");
    let szoveg = ablak.get_szoveg();
    assert!(szoveg.contains(mondat), "{szoveg}");
    pad.billentyu(Key::Return);
    assert_eq!(pad.lap(), 0);

    // a visszavonás a mentés előtti fájlidőt adja vissza, ott a régi kulcs törlendő; a
    // Visszaállítás új fájlidővel ír, annak nincs elavult bejegyzése
    if gomb == "undo" {
        assert_ne!(
            fs::read(&elotte_gyorstar).ok().as_deref(),
            Some(regi.as_slice()),
            "a részleges hiba után a régi gyorstárbejegyzés megmaradt"
        );
    }
    var_melegseg(
        &mut pad,
        cella,
        "Részleges hiba után is az eredeti hűvös bélyegkép jelenik meg a rácsban",
        false,
    )
}

#[test]
fn a_visszavonas_lemezhibaja_a_picasapy_reszletszoveget_adja() -> Eredmeny {
    let mut pad = Pad::mentett_kijelolve("vissza-undo-lemezhiba")?;
    let kep = pad.mappa.join("kep.jpg");
    visszaallitas_kerdes_megnyitasa(&mut pad)?;
    kapu::hibat_ker(&kep, Pont::Ini);

    pad.egerrel(pad.vissza_gomb_helye("undo"));
    pad.var("megjelent a hibaablak", |p| p.lap() == 3)?;

    let ablak = pad.proba.app.global::<MentesAllapot>();
    assert_eq!(ablak.get_cim().as_str(), "A fájlművelet nem sikerült");
    let szoveg = ablak.get_szoveg().to_string();
    assert!(szoveg.starts_with("kep.jpg: "), "{szoveg}");
    assert!(!szoveg.contains("lemezhiba, hiba("), "{szoveg}");
    assert!(szoveg.contains("kért próbahiba"), "{szoveg}");
    Ok(())
}

/// A valódi lemezhiba a PicasaPy `[Errno N] ...: 'útvonal'` alakjában, a ténylegesen hibázó
/// fájl útjával jut a hibaablakba.
#[test]
fn a_valodi_lemezhiba_reszlete_errno_alakban_jelenik_meg() -> Eredmeny {
    let mut pad = Pad::mentett_kijelolve("vissza-errno")?;
    visszaallitas_kerdes_megnyitasa(&mut pad)?;
    // az ini helyén mappa áll: a visszavonás valódi operációs rendszeri hibát kap
    let ini = pad.mappa.join(".picasa.ini");
    jo(fs::remove_file(&ini))?;
    jo(fs::create_dir(&ini))?;

    pad.egerrel(pad.vissza_gomb_helye("undo"));
    pad.var("megjelent a hibaablak", |p| p.lap() == 3)?;

    let ablak = pad.proba.app.global::<MentesAllapot>();
    let szoveg = ablak.get_szoveg().to_string();
    // a PicasaPy a ténylegesen hibázó fájl útját írja ki (mérve: ini helyén mappa)
    if cfg!(windows) {
        assert!(szoveg.starts_with("kep.jpg: "), "{szoveg}");
        assert!(!szoveg.contains("Errno"), "{szoveg}");
        assert!(
            szoveg.ends_with(&format!("'{}'", ini.display())),
            "{szoveg}"
        );
    } else {
        assert_eq!(
            szoveg,
            format!("kep.jpg: [Errno 21] Is a directory: '{}'", ini.display())
        );
    }
    Ok(())
}

#[test]
fn tobb_kep_visszaallitasa_mindket_belyegkepet_frissiti() -> Eredmeny {
    let ini = "[kep.jpg]\nfilters=sepia=1;\n[b.jpg]\nfilters=sepia=1;\n";
    let mut pad = Pad::uj("vissza-tobb-belyeg", &["kep.jpg", "b.jpg"], ini)?;
    crate::munkasok::indit_belyegkep_szalak(
        1,
        &pad.proba.kezelo.munkak,
        &pad.proba.kezelo.eredmeny_ki,
        &pad.mappa.join("gyorstar"),
    );
    let cella0 = pad.proba.cella_kozepe(0)?;
    let cella1 = pad.proba.cella_kozepe(1)?;
    var_melegseg(&mut pad, cella0, "első szépia", true)?;
    var_melegseg(&mut pad, cella1, "második szépia", true)?;

    pad.proba.kep_kattintas(0, &[])?;
    pad.proba.kep_kattintas(1, &[Key::Shift])?;
    pad.var("aktív a mappa Mentés gombja", Pad::fejlec_mentheto)?;
    mentes_a_fajlmenubol(&mut pad)?;
    pad.var("mentés után inaktív a mappa Mentés gombja", |p| {
        !p.fejlec_mentheto() && p.visszaallithato()
    })?;

    visszaallitas_kerdes_megnyitasa(&mut pad)?;
    pad.egerrel(pad.vissza_gomb_helye("vissza"));
    var_melegseg(&mut pad, cella0, "első eredeti bélyegkép", false)?;
    var_melegseg(&mut pad, cella1, "második eredeti bélyegkép", false)
}

#[test]
fn tobb_mentett_kep_kozul_egy_visszavonasa_utan_a_mappafejlec_ujra_mentheto() -> Eredmeny {
    let ini = "[kep.jpg]\nfilters=sepia=1;\n[b.jpg]\nfilters=sepia=1;\n";
    let mut pad = Pad::uj("vissza-tobb-fejlec", &["kep.jpg", "b.jpg"], ini)?;
    pad.proba.kep_kattintas(0, &[])?;
    pad.proba.kep_kattintas(1, &[Key::Shift])?;
    pad.var("aktív a mappa Mentés gombja", Pad::fejlec_mentheto)?;
    mentes_a_fajlmenubol(&mut pad)?;
    pad.var("mentés után inaktív a mappa Mentés gombja", |p| {
        !p.fejlec_mentheto() && p.visszaallithato()
    })?;

    // a visszavonás gombja csak egyetlen kijelölt képnél látszik
    pad.proba.kep_kattintas(1, &[])?;
    pad.var("a b.jpg visszaállítható", Pad::visszaallithato)?;
    visszaallitas_kerdes_megnyitasa(&mut pad)?;
    pad.egerrel(pad.vissza_gomb_helye("undo"));
    pad.var(
        "a visszavonás után újra aktív a Mentés gomb",
        Pad::fejlec_mentheto,
    )?;
    let ini = pad.ini()?;
    assert_eq!(ini.matches("filters=sepia=1;").count(), 1, "{ini}");
    Ok(())
}

#[test]
fn a_nezo_helyi_menujebol_inditott_torles_a_kiseroket_es_allapotot_is_viszi() -> Eredmeny {
    let mut pad = Pad::uj("vissza-nezo-torles", &["kep.jpg"], SZEPIA_FORGATVA)?;
    mentve(&pad, "kep.jpg")?;
    let allapotfajl = pad
        .mappa
        .join(".picasaoriginals/.picasapy-snapshots/kep.1.jpg.picarust-state");
    assert!(allapotfajl.is_file());
    let lomtar = pad.mappa.join("Trash");
    let _torles = crate::lemezen_megkeres_felulet::bekot_inditoval(
        &pad.proba.app,
        &pad.proba.kezelo.allapot,
        crate::lemezen_megkeres::Platform::futo(),
        Arc::new(crate::lemezen_megkeres_felulet::ValodiIndito),
        pad.proba.kezelo.felulet_ki.clone(),
        Some(lomtar.clone()),
        (None, None),
    );
    pad.belyegkep(0, false)?;
    pad.proba.kep_kattintas(0, &[])?;
    pad.proba.app.invoke_kep_megnyitva(0);
    pad.utem();

    jobb_kattintas(&mut pad, (640.0, 330.0));
    menutetelre_kattint(&mut pad, "viewerMenuDelete")?;
    pad.var("megnyílt a törlés megerősítése", |p| {
        p.proba.app.global::<crate::AthelyezesAllapot>().get_lap()
            == crate::AthelyezesLap::Megerosites
    })?;
    pad.proba
        .app
        .global::<crate::AthelyezesAllapot>()
        .invoke_torles_valasz(1);
    pad.var("a kép és az állapotfájl a lomtárba került", |p| {
        !p.mappa.join("kep.jpg").exists()
            && !p.mappa.join(".picasaoriginals/kep.jpg").exists()
            && !allapotfajl.exists()
    })?;
    assert!(lomtar.join("files/kep.jpg").is_file());
    assert!(lomtar.join("files/kep.1.jpg.picarust-state").is_file());
    Ok(())
}

#[test]
fn a_kerdes_billentyui_a_picasapy_billentyuk_txt_meresevel_egyeznek() -> Eredmeny {
    let mut pad = Pad::mentett_kijelolve("vissza-billentyuk-txt")?;
    let eredeti = jo(fs::read(picasapy_referencia_fajl(
        "picasapy-mentes-872/bemenet.jpg",
    )?))?;
    let ut = picasapy_referencia_fajl("picasapy-vissza-873/billentyuk.txt")?;
    let tartalom = jo(fs::read_to_string(ut))?;
    let mut sor_db = 0;

    for sor in tartalom.lines().filter(|s| !s.trim().is_empty()) {
        sor_db += 1;
        let (fej, farok) = sor.split_once(": ").ok_or("hibás sor")?;
        let (mod_nev, kulcsok) = fej.split_once(' ').ok_or("hibás fejléc")?;
        let is_kulso = mod_nev == "kulso";

        // minden eset tiszta mentett állapotból indul, így a Visszaállítás is ismételhető
        jo(fs::write(pad.mappa.join("kep.jpg"), &eredeti))?;
        jo(fs::write(pad.mappa.join(".picasa.ini"), SZEPIA_FORGATVA))?;
        drop(fs::remove_dir_all(pad.mappa.join(".picasaoriginals")));
        mentve(&pad, "kep.jpg")?;
        let mentett = pad.bajtok("kep.jpg")?;
        let mentes = pad.proba.app.global::<MentesAllapot>();
        mentes.set_tartalom(mentes.get_tartalom().wrapping_add(1));
        pad.var("újra visszaállítható", Pad::visszaallithato)?;

        kerdes_ujranyitasa(&mut pad)?;
        if is_kulso {
            jo(fs::write(pad.mappa.join("kep.jpg"), IDEGEN))?;
            pad.egerrel(pad.vissza_gomb_helye("vissza"));
            pad.var("megnyílt a külső kérdés", |p| p.lap() == 5)?;
        }

        for lepes in kulcsok.split('+') {
            match lepes {
                "szokoz" => pad.billentyu(Key::Space),
                "enter" => pad.billentyu(Key::Return),
                "esc" => pad.billentyu(Key::Escape),
                "tab" => pad.billentyu(Key::Tab),
                "shift-tab" => pad.billentyu(Key::Backtab),
                mas => return Err(format!("ismeretlen billentyű: {mas}")),
            }
        }

        let vart_nyitva = farok.contains("nyitva=True");
        if vart_nyitva {
            kivar(&mut pad);
            assert_eq!(pad.lap(), if is_kulso { 5 } else { 4 }, "{sor}");
            pad.billentyu(Key::Escape);
        } else {
            pad.var("bezárult a kérdés", |p| p.lap() == 0)?;
        }

        let vart_muvelet = farok.split("eredmeny=").nth(1).unwrap_or("");
        match vart_muvelet {
            // a lánc különbözteti meg a két műveletet: a kép bájtjai egyformák
            "elfogadva" => pad.var(&format!("visszaállt az eredeti: {sor}"), |p| {
                p.keszen()
                    && p.bajtok("kep.jpg").as_ref() == Ok(&eredeti)
                    && p.ini().is_ok_and(|ini| !ini.contains("filters="))
                    && p.visszaallithato()
            })?,
            "visszavonas" => pad.var(&format!("visszavonódott a mentés: {sor}"), |p| {
                p.bajtok("kep.jpg").as_ref() == Ok(&eredeti)
                    && p.ini().is_ok_and(|ini| ini.contains("filters=sepia=1;"))
                    && !p.visszaallithato()
            })?,
            "elvetve" | "semmi" => {
                kivar(&mut pad);
                let vart_bajtok = if is_kulso { IDEGEN } else { mentett.as_slice() };
                assert_eq!(pad.bajtok("kep.jpg")?, vart_bajtok, "{sor}");
            }
            mas => return Err(format!("ismeretlen eredmény: {mas}")),
        }
    }
    assert_eq!(sor_db, 26);
    Ok(())
}

#[test]
fn a_nem_felejtheto_regi_adat_hibaablakot_ad() -> Eredmeny {
    let mut pad = Pad::mentett_kijelolve("vissza-felejtes")?;
    let kep = pad.mappa.join("kep.jpg");
    let mentett = pad.bajtok("kep.jpg")?;
    visszaallitas_kerdes_megnyitasa(&mut pad)?;
    // a mentés forgatását őrző állapot sem át nem írható, sem nem törölhető
    kapu::hibat_ker(&kep, Pont::AllapotAtnevezes);
    kapu::hibat_ker(&kep, Pont::AllapotTorles);

    pad.egerrel(pad.vissza_gomb_helye("vissza"));
    pad.var("megjelent a hibaablak", |p| p.lap() == 3)?;

    let ablak = pad.proba.app.global::<MentesAllapot>();
    assert_eq!(ablak.get_cim().as_str(), "Visszaállítás");
    let szoveg = ablak.get_szoveg();
    assert!(szoveg.starts_with("Lemezhiba miatt"), "{szoveg}");
    assert_eq!(pad.bajtok("kep.jpg")?, mentett);
    Ok(())
}

/// Ha a mentés nem tudta az állapotfájlt megírni, a külső módosításra akkor is rákérdez.
#[test]
fn allapotfajl_nelkuli_mentes_utan_is_figyelmeztet_a_kulso_modositasra() -> Eredmeny {
    let ini = "[kep.jpg]\nfilters=sepia=1;\n";
    let mut pad = Pad::uj("vissza-allapot-nelkul", &["kep.jpg"], ini)?;
    let kep = pad.mappa.join("kep.jpg");
    let eredeti = pad.bajtok("kep.jpg")?;
    let allapot = crate::mentes_masolat::eredeti::allapotfajl(
        &pad.mappa
            .join(".picasaoriginals")
            .join(".picasapy-snapshots")
            .join("kep.1.jpg"),
    );
    // az állapotfájl helyén mappa áll: nem írható
    jo(fs::create_dir_all(&allapot))?;
    pad.belyegkep(0, false)?;
    pad.proba.kep_kattintas(0, &[])?;
    pad.var("aktív a mappa Mentés gombja", Pad::fejlec_mentheto)?;
    mentes_a_fajlmenubol(&mut pad)?;
    pad.var("mentés után visszaállítható", Pad::visszaallithato)?;
    assert!(allapot.is_dir());
    let mentett = pad.bajtok("kep.jpg")?;

    jo(fs::write(&kep, IDEGEN))?;
    kerdes_ujranyitasa(&mut pad)?;
    pad.egerrel(pad.vissza_gomb_helye("vissza"));
    pad.var("megnyílt a külső kérdés", |p| p.lap() == 5)?;
    let elteres = terulet_elteres(
        &pad.kepernyo(),
        "picasapy-vissza-873/kulso-kerdes.png",
        (304, 252, 392, 135),
    )?;
    let sor = format!(
        "FELULETHUSEG: vissza-kulso-kerdes-allapot-nelkul terulet=304,252,392x135 kuszob=64 \
         eltero={}/{}\n",
        elteres.0, elteres.1
    );
    jo(std::io::stdout().write_all(sor.as_bytes()))?;
    assert!(elteres.0 * 20 <= elteres.1, "{elteres:?}");
    pad.billentyu(Key::Escape);
    pad.var("bezárult a kérdés", |p| p.lap() == 0)?;

    // változatlan képnél nincs második kérdés
    jo(fs::write(&kep, &mentett))?;
    kerdes_ujranyitasa(&mut pad)?;
    pad.egerrel(pad.vissza_gomb_helye("vissza"));
    pad.var("kérdés nélkül visszaállt", |p| {
        p.lap() == 0 && p.bajtok("kep.jpg").as_ref() == Ok(&eredeti)
    })
}

#[test]
fn a_visszaallitas_uriti_a_lemezes_gyorstarat() -> Eredmeny {
    let mut pad = Pad::mentett_kijelolve("vissza-gyorstar")?;
    let kep = pad.mappa.join("kep.jpg");
    let gyorstar = pad.mappa.join("gyorstar");
    visszaallitas_kerdes_megnyitasa(&mut pad)?;
    // a kapu a képcsere után állítja meg: a kép már az eredeti, új fájlidővel
    let (odaert, elenged) = kapu::beallit(&kep);
    pad.egerrel(pad.vissza_gomb_helye("vissza"));
    pad.var("a visszaállítás a képcsere után áll", |_| {
        odaert.try_recv().is_ok()
    })?;
    let adat = jo(fs::metadata(&kep))?;
    let bejegyzes = pr_thumbs::belyegkep::gyorstar_ut(
        &gyorstar,
        &kep,
        adat.len(),
        pr_scan::modositasi_ido_ns(&adat),
    );
    jo(fs::create_dir_all(
        bejegyzes.parent().ok_or("nincs gyorstármappa")?,
    ))?;
    jo(fs::write(&bejegyzes, b"elavult bejegyzes"))?;
    // a 256-os szint elavult fájlja is ott áll, a valódi visszaállítás törli
    let nagy = pr_thumbs::szintek::nagy_szint_utja(&bejegyzes);
    jo(fs::create_dir_all(
        nagy.parent().ok_or("nincs gyorstármappa")?,
    ))?;
    jo(fs::write(&nagy, b"elavult nagy bejegyzes"))?;

    jo(elenged.send(()))?;

    pad.var("a gyorstár elavult bejegyzése törlődött", |_| {
        !bejegyzes.exists() && !nagy.exists()
    })
}

/// A sáv képernyőn látott színe: a kitöltött rész zöld, a hátralévő szürke.
#[test]
fn a_visszaallitas_haladassavja_latszik_halad_es_eltunik() -> Eredmeny {
    const ZOLD: [u8; 3] = [0x3b, 0x8f, 0x00];
    const SZURKE: [u8; 3] = [0xdd, 0xdd, 0xdd];
    // az 1000 széles ablakban a 230 képpontos sáv a 736. oszlopnál kezdődik
    const BAL: (u32, u32) = (786, 386);
    const JOBB: (u32, u32) = (916, 386);
    let ini = "[kep.jpg]\nfilters=sepia=1;\n[b.jpg]\nfilters=sepia=1;\n";
    let mut pad = Pad::uj("vissza-haladas-sav", &["kep.jpg", "b.jpg"], ini)?;
    for nev in ["kep.jpg", "b.jpg"] {
        mentve(&pad, nev)?;
    }
    for id in 0..2 {
        pad.belyegkep(id, false)?;
    }
    pad.proba.kep_kattintas(0, &[])?;
    pad.proba.kep_kattintas(1, &[Key::Shift])?;
    pad.var("a két kép visszaállítható", Pad::visszaallithato)?;
    let (odaert, elenged) = kapu::beallit(&pad.mappa.join("b.jpg"));
    visszaallitas_kerdes_megnyitasa(&mut pad)?;
    pad.egerrel(pad.vissza_gomb_helye("vissza"));
    pad.var("a második kép a kapunál áll", |_| {
        odaert.try_recv().is_ok()
    })?;

    pad.var("a sáv a felénél tart", |p| {
        p.proba.app.global::<HibasavAllapot>().get_mentes_szazalek() >= 50.0
    })?;
    let kozben = pad.kepernyo();
    assert_eq!(kozben.get_pixel(BAL.0, BAL.1).0, ZOLD, "a kész fél zöld");
    assert_eq!(
        kozben.get_pixel(JOBB.0, JOBB.1).0,
        SZURKE,
        "a hátralévő fél"
    );

    jo(elenged.send(()))?;
    pad.var("a haladásjelző eltűnt", |p| {
        p.proba.app.global::<HibasavAllapot>().get_mentes_db() == 0
    })?;
    let utana = pad.kepernyo();
    assert_ne!(utana.get_pixel(BAL.0, BAL.1).0, ZOLD);
    assert_ne!(utana.get_pixel(JOBB.0, JOBB.1).0, SZURKE);
    Ok(())
}
