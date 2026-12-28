//! A fájl-vágólap teljes felületi útja (#988).

use super::*;
use crate::MenuAllapot;

fn ctrl_billentyu(k: &mut Kepernyo, billentyu: &str) {
    let ablak = k.proba.app.window();
    ablak.dispatch_event(slint::platform::WindowEvent::KeyPressed {
        text: slint::platform::Key::Control.into(),
    });
    let text = slint::SharedString::from(billentyu);
    ablak.dispatch_event(slint::platform::WindowEvent::KeyPressed { text: text.clone() });
    ablak.dispatch_event(slint::platform::WindowEvent::KeyReleased { text });
    ablak.dispatch_event(slint::platform::WindowEvent::KeyReleased {
        text: slint::platform::Key::Control.into(),
    });
    k.proba.kezelo.utem(&k.proba.app);
}

fn mappaba(k: &mut Kepernyo, ut: &Path) -> Eredmeny {
    let (sor, x, y) = k.mappasor(ut)?;
    k.kattint((x, y), &[]);
    k.var("a kattintott célmappa aktív", |k| {
        usize::try_from(k.proba.app.get_aktiv_mappa()).ok() == Some(sor)
    })
}

fn vagolapra(k: &mut Kepernyo, kep: &str, vagas: bool) -> Eredmeny {
    let forras = k.forras.clone();
    mappaba(k, &forras)?;
    let ut = forras.join(kep);
    let pont = k.cella(&ut)?;
    k.kattint(pont, &[]);
    ctrl_billentyu(k, if vagas { "x" } else { "c" });
    let felulet = k.proba.app.global::<AthelyezesAllapot>();
    assert_eq!(
        felulet
            .get_fajl_vagolap_utak()
            .row_data(0)
            .map(|ut| ut.to_string()),
        Some(ut.to_string_lossy().into_owned()),
        "a billentyű a kijelölt fájlt teszi a vágólapra"
    );
    assert_eq!(felulet.get_fajl_vagolap_vagas(), vagas);
    Ok(())
}

fn illeszd_be(k: &mut Kepernyo, elmenti: bool) -> Eredmeny {
    let cel = k.cel.clone();
    mappaba(k, &cel)?;
    ctrl_billentyu(k, "v");
    k.var("a beillesztés megerősítése megjelenik", |k| {
        k.lap() == AthelyezesLap::Megerosites
    })?;
    k.valaszol(if elmenti { ATHELYEZES_GOMB } else { MEGSE_GOMB });
    k.var("a megerősítés bezárul", |k| {
        k.lap() == AthelyezesLap::Nincs
    })
}

#[test]
fn a_vagolap_masol_vag_es_megszakit_valodi_esemenyekkel() -> Eredmeny {
    let mut k = kepernyo("vagolap-988")?;
    let masolt = k.forras.join("a 1.jpg");
    let beillesztett = k.cel.join("a 1.jpg");
    vagolapra(&mut k, "a 1.jpg", false)?;
    illeszd_be(&mut k, true)?;
    // a háttérszál a fájl után írja az ini-szakaszt, ezért mindkettőre várni kell
    k.var(
        "a másolt kép és az ini-szakasza a célmappába került",
        |k| {
            beillesztett.is_file()
                && fs::read_to_string(k.cel.join(".picasa.ini"))
                    .is_ok_and(|ini| ini.contains("[a 1.jpg]"))
        },
    )?;
    assert!(masolt.is_file(), "másoláskor a forrás megmarad");

    vagolapra(&mut k, "a 1.jpg", false)?;
    let cel_mappa = k.cel.clone();
    mappaba(&mut k, &cel_mappa)?;
    ctrl_billentyu(&mut k, "v");
    k.var("a második beillesztés kérdez", |k| {
        k.lap() == AthelyezesLap::Megerosites
    })?;
    k.valaszol(ATHELYEZES_GOMB);
    k.var("a névütközésről kérdez", |k| {
        k.lap() == AthelyezesLap::Utkozes
    })?;
    k.valaszol(ATNEVEZES_GOMB);
    let atnevezett = k.cel.join("a 1-1.jpg");
    k.var("a másolat új nevet kap", |_| atnevezett.is_file())?;
    assert!(masolt.is_file(), "névütközésnél az eredeti megmarad");

    vagolapra(&mut k, "b.jpg", false)?;
    illeszd_be(&mut k, false)?;
    assert!(k.forras.join("b.jpg").is_file());
    assert!(
        !k.cel.join("b.jpg").exists(),
        "megszakításkor nincs másolat"
    );

    vagolapra(&mut k, "b.jpg", true)?;
    illeszd_be(&mut k, true)?;
    let forras = k.forras.join("b.jpg");
    let cel = k.cel.join("b.jpg");
    k.var("a kivágott kép átkerül", |_| {
        !forras.exists() && cel.is_file()
    })?;
    Ok(())
}

/// A tájékoztató ablak sorai egyben.
fn tajekoztato_szovege(k: &Kepernyo) -> String {
    let ablak = k
        .proba
        .app
        .global::<crate::felulet_generalt::EffektusVagolapAllapot>();
    let sorok: Vec<String> = ablak
        .get_sorok()
        .iter()
        .map(|sor| sor.to_string())
        .collect();
    sorok.join(" ")
}

/// A Szerkesztés menü megnyitása valódi kattintással a főmenü címén.
fn menu_nyit(k: &mut Kepernyo) -> Eredmeny {
    let app = &k.proba.app;
    let menu = app.global::<MenuAllapot>();
    if menu.get_nyitott() >= 0 {
        menu.invoke_zarj();
    }
    k.proba.menupontok.borrow_mut().retain(|m| m.0 == -1);
    k.proba.menut_rajzol();
    let cim_sor = menu
        .get_cimek()
        .iter()
        .position(|cim| cim.azonosito == "menuEdit")
        .ok_or_else(|| "nincs Szerkesztés főmenü".to_owned())? as i32;
    let (_, _, x, y, sz, m) = k
        .proba
        .menupontok
        .borrow()
        .iter()
        .find(|(panel, sor, ..)| *panel == -1 && *sor == cim_sor)
        .copied()
        .ok_or_else(|| "a Szerkesztés menücím nem rajzolódott ki".to_owned())?;
    k.proba.kattint(x + sz / 2.0, y + m / 2.0, &[]);
    if k.proba.app.global::<MenuAllapot>().get_nyitott() != cim_sor {
        return Err("a Szerkesztés menü nem nyílt meg valódi kattintásra".to_owned());
    }
    Ok(())
}

/// A menümodell tétele: panel, sor, tiltott.
fn menu_tetel(k: &Kepernyo, azonosito: &str) -> Result<(i32, i32, bool), String> {
    let panelek = k.proba.app.global::<MenuAllapot>().get_panelek();
    for (panel, adatok) in (0..).zip(panelek.iter()) {
        for (sor, tetel) in (0..).zip(adatok.tetelek.iter()) {
            if tetel.azonosito == azonosito {
                return Ok((panel, sor, tetel.tiltott));
            }
        }
    }
    Err(format!("nincs {azonosito} a menümodellben"))
}

fn menu_allapotra_var(k: &mut Kepernyo, azonosito: &str, tiltott: bool) -> Eredmeny {
    k.var(&format!("{azonosito} tiltottsága: {tiltott}"), |k| {
        menu_tetel(k, azonosito).is_ok_and(|tetel| tetel.2 == tiltott)
    })
}

/// Valódi kattintás a nyitott menü élő tételére.
fn tetelre_kattint(k: &mut Kepernyo, azonosito: &str) -> Eredmeny {
    let (panel, sor, tiltott) = menu_tetel(k, azonosito)?;
    if tiltott {
        return Err(format!("{azonosito} tiltott"));
    }
    k.proba.menut_rajzol();
    let (_, _, x, y, sz, m) = k
        .proba
        .menupontok
        .borrow()
        .iter()
        .rfind(|(p, s, ..)| *p == panel && *s == sor)
        .copied()
        .ok_or_else(|| format!("nem rajzolódott ki: {azonosito}"))?;
    k.proba.kattint(x + sz / 2.0, y + m / 2.0, &[]);
    k.utemek(2);
    Ok(())
}

/// Megnyitja a Szerkesztés menüt, megvárja, hogy a tétel éljen, és rákattint.
fn menubol(k: &mut Kepernyo, azonosito: &str) -> Eredmeny {
    menu_nyit(k)?;
    menu_allapotra_var(k, azonosito, false)?;
    tetelre_kattint(k, azonosito)
}

/// A kép ini-szakaszának `text=` sora.
fn reteg(mappa: &Path, kep: &str) -> Option<String> {
    pr_ini::iras::szovegreteg_olvas(&mappa.join(".picasa.ini"), kep)
        .ok()
        .flatten()
}

/// „a 1.jpg” és „b.jpg” saját réteggel, „c.jpg” réteg nélkül.
fn retegek_megirasa(k: &Kepernyo) -> Eredmeny {
    ir(
        &k.forras.join(".picasa.ini"),
        b"[a 1.jpg]\r\ntext=A-reteg\r\ntextactive=1\r\n[b.jpg]\r\ntext=B-reteg\r\ntextactive=1\r\n",
    )
}

/// Kattintás az elsőre, Ctrl+kattintás a többire.
fn kijelol(k: &mut Kepernyo, kepek: &[&str]) -> Eredmeny {
    let forras = k.forras.clone();
    for (sorszam, kep) in kepek.iter().enumerate() {
        let pont = k.cella(&forras.join(kep))?;
        let modositok: &[Key] = if sorszam == 0 { &[] } else { &[Key::Control] };
        k.kattint(pont, modositok);
    }
    Ok(())
}

/// Csak a hamis segédprogramos (unixos) próbák hívják.
#[cfg(unix)]
fn vagolap_parancs(k: &mut Kepernyo, kod: i32) {
    k.proba
        .app
        .global::<AthelyezesAllapot>()
        .invoke_fajlmuvelet_kert(kod);
    k.utemek(2);
}

fn vagolap_db(k: &Kepernyo) -> usize {
    k.proba
        .app
        .global::<AthelyezesAllapot>()
        .get_fajl_vagolap_utak()
        .row_count()
}

#[test]
fn a_sikeres_beillesztes_uriti_a_vagolapot_a_megse_megtartja() -> Eredmeny {
    let mut k = kepernyo("988-urites")?;
    vagolapra(&mut k, "b.jpg", false)?;
    illeszd_be(&mut k, false)?;
    assert_eq!(vagolap_db(&k), 1, "a Mégse megtartja a vágólapot");

    illeszd_be(&mut k, true)?;
    let beillesztett = k.cel.join("b.jpg");
    k.var("a másolat elkészül", |_| beillesztett.is_file())?;

    k.var("a sikeres beillesztés kiüríti a vágólapot", |k| {
        vagolap_db(k) == 0
    })
}

#[test]
fn a_reszben_bukott_beillesztes_megtartja_a_vagolapot() -> Eredmeny {
    let mut k = kepernyo("988-bukas")?;
    let forras = k.forras.clone();
    mappaba(&mut k, &forras)?;
    kijelol(&mut k, &["b.jpg", "c.jpg"])?;
    ctrl_billentyu(&mut k, "c");
    assert_eq!(vagolap_db(&k), 2);
    let cel = k.cel.clone();
    mappaba(&mut k, &cel)?;
    ctrl_billentyu(&mut k, "v");
    k.var("a beillesztés megerősítése megjelenik", |k| {
        k.lap() == AthelyezesLap::Megerosites
    })?;
    // a megerősítés alatt eltűnik a második forrás, ezért a köteg hibával zárul
    fs::remove_file(forras.join("c.jpg")).map_err(|e| e.to_string())?;
    k.valaszol(ATHELYEZES_GOMB);
    k.var("az összegzés jelzi a hibát", |k| {
        k.lap() == AthelyezesLap::Osszegzes
    })?;
    assert_eq!(vagolap_db(&k), 2, "bukás után a lista marad");
    Ok(())
}

#[test]
fn masolasnal_a_halad_szovegei_masolasrol_szolnak() -> Eredmeny {
    let mut k = kepernyo("988-feliratok")?;
    vagolapra(&mut k, "b.jpg", false)?;
    illeszd_be(&mut k, true)?;
    let beillesztett = k.cel.join("b.jpg");
    k.var("a másolat elkészül", |_| beillesztett.is_file())?;

    let felulet = k.proba.app.global::<AthelyezesAllapot>();
    assert_eq!(felulet.get_cim().as_str(), "Fájlok másolása");
    assert!(
        felulet
            .get_cel_szoveg()
            .starts_with("Fájlok másolása ide: "),
        "{}",
        felulet.get_cel_szoveg()
    );
    assert!(
        felulet.get_szamlalo().contains("fájl másolása"),
        "{}",
        felulet.get_szamlalo()
    );
    Ok(())
}

/// Az ablakok másolásnál a PicasaPy paste-ablakaival (`megerosites_masolas_picasapy.py`).
#[test]
#[cfg(unix)]
fn a_masolas_parbeszedei_a_picasapy_kepeivel_egyeznek() -> Eredmeny {
    let proba = Proba::uj(680)?;
    let bemenet = FajlmuveletBemenet::uj(
        vec![PathBuf::from("/kepek/forras/kep-0.jpg")],
        "/kepek/Nyaralas",
        Vec::new(),
        Default::default(),
    );
    let folyamat = FajlmuveletFolyamat::indit(
        InditasMod::VagolapBeillesztes {
            muvelet: MuveletFajta::Masolas,
            kozonseges_mappacel: true,
        },
        bemenet,
    );
    AthelyezesKezelo::default().kovetkezo_lepes(&proba.app, Box::new(folyamat));
    let kep = pillanatkep(&proba)?;
    osszevet(
        "megerosites-masolas",
        &kep,
        (304, 264),
        "megerosites-masolas",
        (304, 264, 392, 112),
    )?;

    let felulet = proba.app.global::<AthelyezesAllapot>();
    let (cim, cel) = halad_feliratok(MuveletFajta::Masolas, Path::new("file:///kepek/Nyaralas"));
    felulet.set_cim(cim.into());
    felulet.set_cel_szoveg(cel.into());
    felulet.set_szamlalo(szamlalo(MuveletFajta::Masolas, 1, 3, 0.0));
    felulet.set_arany(1.0 / 3.0);
    felulet.set_lap(AthelyezesLap::Halad);
    let kep = pillanatkep(&proba)?;
    osszevet(
        "halad-masolas",
        &kep,
        (314, 262),
        "halad-masolas",
        (314, 262, 372, 115),
    )
}

fn vagolap_nevek(k: &Kepernyo) -> Vec<String> {
    let utak = k
        .proba
        .app
        .global::<AthelyezesAllapot>()
        .get_fajl_vagolap_utak();
    (0..utak.row_count())
        .filter_map(|index| utak.row_data(index))
        .filter_map(|ut| Some(Path::new(ut.as_str()).file_name()?.to_str()?.to_owned()))
        .collect()
}

fn hibasav(k: &Kepernyo) -> String {
    k.proba
        .app
        .global::<crate::HibasavAllapot>()
        .get_szoveg()
        .to_string()
}

#[test]
fn a_video_is_masolhato_es_kivaghato() -> Eredmeny {
    let mut k = kepernyo_tovabbival("988-video", &["v.mp4"])?;
    let forras = k.forras.clone();
    mappaba(&mut k, &forras)?;
    kijelol(&mut k, &["b.jpg", "v.mp4"])?;
    ctrl_billentyu(&mut k, "x");
    assert_eq!(vagolap_nevek(&k), ["b.jpg", "v.mp4"]);

    // csak videó van kijelölve: a Másolás akkor is él
    kijelol(&mut k, &["v.mp4"])?;
    ctrl_billentyu(&mut k, "c");
    assert_eq!(vagolap_nevek(&k), ["v.mp4"]);
    assert!(!k
        .proba
        .app
        .global::<AthelyezesAllapot>()
        .get_fajl_vagolap_vagas());
    Ok(())
}

#[test]
fn ures_vagolapnal_a_ctrl_v_megmondja_hogy_nincs_mit_beilleszteni() -> Eredmeny {
    let mut k = kepernyo("988-ures-vagolap")?;
    let cel = k.cel.clone();
    mappaba(&mut k, &cel)?;
    ctrl_billentyu(&mut k, "v");
    k.var("a hibasáv megszólal", |k| {
        hibasav(k) == "Nincs beilleszthető fájl a vágólapon."
    })
}

#[test]
fn mappa_nelkuli_nezetben_a_beillesztes_mappat_ker() -> Eredmeny {
    let mut k = kepernyo("988-nincs-mappa")?;
    vagolapra(&mut k, "b.jpg", false)?;
    k.proba.app.set_aktiv_mappa(-1);
    ctrl_billentyu(&mut k, "v");
    k.var("a tájékoztató ablak megnyílik", |k| {
        k.proba
            .app
            .global::<crate::felulet_generalt::EffektusVagolapAllapot>()
            .get_nyitva()
    })?;
    assert_eq!(
        tajekoztato_szovege(&k),
        "Ennek a műveletnek az elvégzéséhez ki kell jelölnie egy mappát vagy egy albumot."
    );
    assert_eq!(hibasav(&k), "");
    assert_eq!(k.lap(), AthelyezesLap::Nincs);
    Ok(())
}

#[cfg(unix)]
#[path = "athelyezes_rendszer_vagolap_988_tesztek.rs"]
mod rendszer;

#[path = "athelyezes_szoveg_988_tesztek.rs"]
mod szoveg;

#[path = "athelyezes_celmappa_988_tesztek.rs"]
mod celmappa;
