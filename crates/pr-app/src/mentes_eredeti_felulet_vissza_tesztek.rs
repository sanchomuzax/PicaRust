//! A Visszaállítás és a Mentés visszavonása felületi próbái (#873): valódi egéreseménnyel, a
//! PicasaPy képéhez mérve.

use super::*;
use crate::EffektAllapot;

impl Pad {
    /// A párbeszéd pillanatnyi ablakméretéből számolt valódi gombközép.
    fn vissza_gomb_helye(&self, fajta: &str) -> (f32, f32) {
        let meret = self.proba.ablak.size();
        let (szelesseg, magassag) = (meret.width as f32, meret.height as f32);
        let lap_x = ((szelesseg - 392.0) / 2.0).floor();
        let lap_y = ((magassag - 158.0) / 2.0).floor() - 20.0;
        let allapot = self.proba.app.global::<MentesAllapot>();
        let van_undo = allapot.get_vissza_kijelolt_db() == 1 && allapot.get_visszavonhato_db() > 0;
        let x = match fajta {
            "vissza" if van_undo => 89.0 + 40.0,
            "vissza" => 220.0 + 40.0,
            "undo" => 175.0 + 63.0,
            "cancel" => 306.0 + 40.0,
            _ => 0.0,
        };
        (lap_x + x, lap_y + 158.0 - 31.0 + 12.5)
    }

    fn visszaallithato(&self) -> bool {
        self.proba
            .app
            .global::<MentesAllapot>()
            .get_van_visszaallithato()
    }

    fn kulso_vissza_gomb_helye(&self) -> (f32, f32) {
        let meret = self.proba.ablak.size();
        let lap_x = ((meret.width as f32 - 392.0) / 2.0).floor();
        let lap_y = ((meret.height as f32 - 135.0) / 2.0).floor() - 20.0;
        (lap_x + 140.0 + 80.0, lap_y + 135.0 - 30.0 + 12.5)
    }
}

fn mentes_a_fajlmenubol(pad: &mut Pad) -> Eredmeny {
    pad.menubol("menuFileSave")?;
    pad.var("megnyílt a Mentés kérdése", |p| p.lap() == 1)?;
    pad.egerrel(MENTES_GOMB);
    pad.var("befejeződött a Mentés", |p| {
        p.keszen() && p.ini().is_ok_and(|ini| ini.contains("backuphash="))
    })
}

fn visszaallitas_kerdes_megnyitasa(pad: &mut Pad) -> Eredmeny {
    pad.menubol("menuFileRevert")?;
    pad.var("megnyílt a Visszaállítás kérdése", |p| p.lap() == 4)
}

fn szepia_szerkesztes_egerrel(pad: &mut Pad) -> Eredmeny {
    pad.proba.app.invoke_kep_megnyitva(0);
    pad.var("betöltött a néző", |p| {
        p.proba.kezelo.szerkeszto.borrow().elonezet().is_some()
    })?;
    pad.egerrel((118.0, 97.0));
    pad.var("megnyílt a Szórakoztató effektek fül", |p| {
        p.proba.app.global::<EffektAllapot>().get_ful() == 2
    })?;
    pad.var("kirajzolódott a Szépia csempe", |p| {
        p.proba
            .app
            .global::<EffektAllapot>()
            .get_csempek()
            .iter()
            .nth(1)
            .is_some_and(|csempe| csempe.kep.size().width > 0)
    })?;
    pad.egerrel((139.0, 165.0));
    pad.var(
        "az egérrel választott Szépia megjelent a szerkesztésben",
        |p| p.mentheto() && p.proba.kezelo.szerkeszto.borrow().lanc() == "sepia=1;",
    )
}

#[test]
fn valodi_egerrel_ment_visszavon_ujrament_visszaallit_es_figyelmeztet() -> Eredmeny {
    let mut pad = Pad::felepit("vissza-folyamat", &["kep.jpg"], "[kep.jpg]\n", true)?;
    let eredeti = picasapy_referencia_fajl("picasapy-mentes-872/bemenet.jpg")?;
    let eredeti_bajtok = jo(fs::read(&eredeti))?;
    assert_eq!(pad.bajtok("kep.jpg")?, eredeti_bajtok);
    pad.belyegkep(0, false)?;
    pad.proba.kep_kattintas(0, &[])?;
    szepia_szerkesztes_egerrel(&mut pad)?;
    pad.var("engedélyezett a mappa Mentés gombja", Pad::fejlec_mentheto)?;

    mentes_a_fajlmenubol(&mut pad)?;
    pad.var("engedélyezett a Visszaállítás", Pad::visszaallithato)?;
    pad.var("a mappa Mentés gombja elszürkült", |p| {
        !p.fejlec_mentheto()
    })?;
    // a mentett kép új bélyegképe: a próbában nincs bélyegkép-munkás
    pad.belyegkep(0, false)?;

    visszaallitas_kerdes_megnyitasa(&mut pad)?;
    let ablak = pad.proba.app.global::<MentesAllapot>();
    assert_eq!(
        ablak.get_szoveg().as_str(),
        "Visszatér a fájl eredeti változatához?"
    );
    assert_eq!(
        ablak.get_masodik_sor().as_str(),
        "Ez a művelet nem vonható vissza, és az összes módosítás elvész."
    );
    assert_eq!(
        format!(
            "{} {}",
            ablak.get_ket_sor_elso(),
            ablak.get_ket_sor_masodik()
        ),
        "Az utolsó mentés visszavonásához és a szerkesztések megtartásához kattintson a \"Mentés visszavonása\" gombra."
    );
    assert_eq!(ablak.get_vissza_kijelolt_db(), 1);
    assert_eq!(ablak.get_visszavonhato_db(), 1);
    let terulet = (304, 241, 392, 158);
    let kerdes_elteres =
        terulet_elteres(&pad.kepernyo(), "picasapy-vissza-873/kerdes.png", terulet)?;
    let sor = format!(
        "FELULETHUSEG: vissza-kerdes terulet={},{},{}x{} kuszob=64 eltero={}/{}\n",
        terulet.0, terulet.1, terulet.2, terulet.3, kerdes_elteres.0, kerdes_elteres.1
    );
    jo(std::io::stdout().write_all(sor.as_bytes()))?;

    pad.egerrel(pad.vissza_gomb_helye("undo"));
    pad.var("a Mentés visszavonása befejeződött", |p| {
        p.keszen()
            && p.bajtok("kep.jpg")
                .is_ok_and(|bajtok| bajtok == eredeti_bajtok)
            && p.ini().is_ok_and(|ini| ini.contains("filters=sepia=1;"))
            && p.proba.kezelo.szerkeszto.borrow().lanc() == "sepia=1;"
    })?;
    pad.belyegkep(0, true)?;
    pad.var("a mappa Mentés gombja újra aktív", Pad::fejlec_mentheto)?;
    pad.var("a Mentés menüpont újra engedélyezett", Pad::mentheto)?;
    assert_eq!(
        pad.proba.kezelo.szerkeszto.borrow().lanc(),
        "sepia=1;",
        "a néző megőrizte a szerkesztést"
    );

    mentes_a_fajlmenubol(&mut pad)?;
    let mentett = picasapy_referencia_fajl("picasapy-vissza-873/mentett.jpg")?;
    let elteres = png_osszevetese(&pad.mappa.join("kep.jpg"), &mentett, 8)?;
    assert!(elteres.egyezik(0.01), "a második mentés eltér: {elteres:?}");
    pad.var(
        "a második mentés után is visszaállítható",
        Pad::visszaallithato,
    )?;

    jo(fs::write(
        pad.mappa.join("kep.jpg"),
        b"external program changed the image",
    ))?;
    visszaallitas_kerdes_megnyitasa(&mut pad)?;
    pad.egerrel(pad.vissza_gomb_helye("vissza"));
    pad.var("megnyílt a külső változás kérdése", |p| p.lap() == 5)?;
    let ablak = pad.proba.app.global::<MentesAllapot>();
    assert_eq!(
        ablak.get_szoveg().as_str(),
        "Ez a fájl a PicaRust programon kívül módosult. Ha a visszaállítást választja, a módosítások elvesznek."
    );
    assert_eq!(ablak.get_masodik_sor().as_str(), "Vissza szeretne térni?");
    let kulso = terulet_elteres(
        &pad.kepernyo(),
        "picasapy-vissza-873/kulso-kerdes.png",
        (304, 252, 392, 135),
    )?;
    let sor = format!(
        "FELULETHUSEG: vissza-kulso-kerdes terulet=304,252,392x135 kuszob=64 eltero={}/{}\n",
        kulso.0, kulso.1
    );
    jo(std::io::stdout().write_all(sor.as_bytes()))?;
    pad.egerrel(pad.kulso_vissza_gomb_helye());
    pad.var("visszaállt a PicasaPy eredeti képe", |p| {
        p.keszen()
            && p.bajtok("kep.jpg")
                .is_ok_and(|bajtok| bajtok == eredeti_bajtok)
            && !p.mentheto()
            && p.proba.kezelo.szerkeszto.borrow().lanc().is_empty()
    })?;
    assert_eq!(pad.bajtok("kep.jpg")?, jo(fs::read(&eredeti))?);
    assert!(pad.mappa.join(".picasaoriginals/kep.jpg").is_file());
    assert!(!pad.ini()?.contains("filters="));
    assert!(!pad.ini()?.contains("rotate="));
    assert_eq!(pad.proba.kezelo.szerkeszto.borrow().lanc(), "");
    pad.var("a mappa Mentés gombja inaktív marad", |p| {
        !p.fejlec_mentheto()
    })?;
    assert!(
        kerdes_elteres.0 * 20 <= kerdes_elteres.1,
        "a Visszaállítás kérdése eltér: {kerdes_elteres:?}"
    );
    assert!(
        kulso.0 * 20 <= kulso.1,
        "a külső változás kérdése eltér: {kulso:?}"
    );
    Ok(())
}

#[test]
fn tobb_kijelolt_kep_visszaallitasa_mindket_fajlt_visszahozza() -> Eredmeny {
    let mut pad = Pad::uj("vissza-tobb", &["kep.jpg", "b.jpg"], SZEPIA_FORGATVA)?;
    let eredeti = pad.bajtok("kep.jpg")?;
    for nev in ["kep.jpg", "b.jpg"] {
        crate::mentes_masolat::eredeti::kep_mentese(&pad.mappa.join(nev))
            .map_err(|hiba| format!("{hiba:?}"))?;
    }
    for id in 0..2 {
        pad.belyegkep(id, false)?;
    }
    pad.proba.kep_kattintas(0, &[])?;
    pad.proba.kep_kattintas(1, &[Key::Shift])?;
    pad.var("a két kép visszaállítható", |p| {
        p.proba
            .app
            .global::<MentesAllapot>()
            .get_van_visszaallithato()
    })?;

    visszaallitas_kerdes_megnyitasa(&mut pad)?;
    let ablak = pad.proba.app.global::<MentesAllapot>();
    assert_eq!(ablak.get_vissza_kijelolt_db(), 2);
    assert_eq!(ablak.get_visszaallithato_db(), 2);
    assert_eq!(ablak.get_visszavonhato_db(), 2);
    assert_eq!(
        ablak.get_szoveg().as_str(),
        "Visszatér a fájlok eredeti változatához?"
    );
    pad.egerrel(pad.vissza_gomb_helye("vissza"));
    pad.var("mindkét kép visszaállt", |p| {
        p.keszen()
            && p.bajtok("kep.jpg").is_ok_and(|b| b == eredeti)
            && p.bajtok("b.jpg").is_ok_and(|b| b == eredeti)
    })?;
    assert!(pad.mappa.join(".picasaoriginals/kep.jpg").is_file());
    assert!(pad.mappa.join(".picasaoriginals/b.jpg").is_file());
    Ok(())
}

// Szálanként egy ablak építhető, ezért magasságonként külön próba.
fn a_megse_kattinthato_ablakmagassagnal(magassag: u32) -> Eredmeny {
    let nev = format!("vissza-magassag-{magassag}");
    let mut pad = Pad::felepit_magassag(&nev, &["kep.jpg"], SZEPIA_FORGATVA, false, magassag)?;
    crate::mentes_masolat::eredeti::kep_mentese(&pad.mappa.join("kep.jpg"))
        .map_err(|hiba| format!("{hiba:?}"))?;
    pad.belyegkep(0, false)?;
    pad.proba.kep_kattintas(0, &[])?;
    pad.var("engedélyezett a Visszaállítás", |p| {
        p.proba
            .app
            .global::<MentesAllapot>()
            .get_van_visszaallithato()
    })?;
    visszaallitas_kerdes_megnyitasa(&mut pad)?;
    pad.egerrel(pad.vissza_gomb_helye("cancel"));
    pad.var("bezárult a kérdés", |p| p.lap() == 0)?;
    assert!(pad.mappa.join(".picasaoriginals/kep.jpg").is_file());
    Ok(())
}

#[test]
fn a_visszaallitas_megse_gombja_alacsonyabb_ablakban_is_kattinthato() -> Eredmeny {
    a_megse_kattinthato_ablakmagassagnal(675)
}

#[test]
fn a_visszaallitas_megse_gombja_magasabb_ablakban_is_kattinthato() -> Eredmeny {
    a_megse_kattinthato_ablakmagassagnal(685)
}

#[test]
fn a_visszaallitas_lemezhibaja_a_picasapy_uzenetet_adja_es_a_kep_marad() -> Eredmeny {
    let mut pad = Pad::uj("vissza-lemezhiba", &["kep.jpg"], SZEPIA_FORGATVA)?;
    crate::mentes_masolat::eredeti::kep_mentese(&pad.mappa.join("kep.jpg"))
        .map_err(|hiba| format!("{hiba:?}"))?;
    let mentett = pad.bajtok("kep.jpg")?;
    pad.belyegkep(0, false)?;
    pad.proba.kep_kattintas(0, &[])?;
    pad.var("engedélyezett a Visszaállítás", |p| {
        p.proba
            .app
            .global::<MentesAllapot>()
            .get_van_visszaallithato()
    })?;
    visszaallitas_kerdes_megnyitasa(&mut pad)?;
    // a mappa ini-je helyén könyvtár áll: az ini nem olvasható (rootként is hiba)
    jo(fs::remove_file(pad.mappa.join(".picasa.ini")))?;
    jo(fs::create_dir(pad.mappa.join(".picasa.ini")))?;

    pad.egerrel(pad.vissza_gomb_helye("vissza"));
    pad.var("megjelent a hibaablak", |p| p.lap() == 3)?;

    let ablak = pad.proba.app.global::<MentesAllapot>();
    assert_eq!(ablak.get_cim().as_str(), "Visszaállítás");
    assert_eq!(
        ablak.get_szoveg().as_str(),
        "Lemezhiba miatt nem lehetséges az összes fájl visszaállítása. Lehet, hogy a lemez megtelt vagy írásvédett."
    );
    assert_eq!(pad.bajtok("kep.jpg")?, mentett);
    assert!(pad.mappa.join(".picasaoriginals/kep.jpg").is_file());
    Ok(())
}
