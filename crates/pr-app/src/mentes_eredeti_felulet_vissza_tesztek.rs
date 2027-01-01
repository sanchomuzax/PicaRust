//! A Visszaállítás és a Mentés visszavonása felületi próbái (#873): valódi egéreseménnyel, a
//! PicasaPy képéhez mérve.

use super::*;
use crate::mentes_masolat::eredeti::{kapu, Pont};
use crate::EffektAllapot;

/// A kérdés alatt egy másik program ezt írja a kép helyére.
const IDEGEN: &[u8] = b"external program changed the image";
const LEMEZ_SZOVEG: &str = "Lemezhiba miatt nem lehetséges az összes fájl visszaállítása. Lehet, hogy a lemez megtelt vagy írásvédett.";

/// A gombsor eltérése a PicasaPy képétől, és ugyanez gombok nélkül (a sor a lap színével
/// kifestve): a küszöbnek a kettő közé kell esnie, különben a mérés nem veszi észre a hiányt.
fn gombsor_meres(
    kep: &RgbImage,
    referencia: &str,
    nev: &str,
    terulet: (u32, u32, u32, u32),
) -> Eredmeny {
    let (x, y, sz, ma) = terulet;
    let gombokkal = terulet_elteres(kep, referencia, terulet)?;
    let gomb_nelkul = RgbImage::from_fn(kep.width(), kep.height(), |px, py| {
        if (x..x + sz).contains(&px) && (y..y + ma).contains(&py) {
            image::Rgb([0xea, 0xea, 0xea])
        } else {
            *kep.get_pixel(px, py)
        }
    });
    let nelkule = terulet_elteres(&gomb_nelkul, referencia, terulet)?;
    let sor = format!(
        "FELULETHUSEG: {nev} terulet={x},{y},{sz}x{ma} kuszob=64 eltero={}/{}\nellenproba {nev} gomb nelkul: {}/{}\n",
        gombokkal.0, gombokkal.1, nelkule.0, nelkule.1
    );
    jo(std::io::stdout().write_all(sor.as_bytes()))?;
    assert!(
        gombokkal.0 * 100 <= gombokkal.1 * GOMBSOR_HATAR_SZAZALEK,
        "{nev}: a gombsor eltér: {gombokkal:?}"
    );
    assert!(
        nelkule.0 * 100 > nelkule.1 * GOMBSOR_HATAR_SZAZALEK,
        "{nev}: a küszöb a hiányzó gombokat is átengedi: {nelkule:?}"
    );
    Ok(())
}

const GOMBSOR_HATAR_SZAZALEK: usize = 6;

impl Pad {
    /// A párbeszéd pillanatnyi ablakméretéből számolt valódi gombközép.
    fn vissza_gomb_helye(&self, fajta: &str) -> (f32, f32) {
        let meret = self.proba.ablak.size();
        let (szelesseg, magassag) = (meret.width as f32, meret.height as f32);
        let lap_x = ((szelesseg - 392.0) / 2.0).floor();
        let allapot = self.proba.app.global::<MentesAllapot>();
        let van_undo = allapot.get_vissza_kijelolt_db() == 1;
        // a magyarázó sor nélkül alacsonyabb a lap (PicasaPy: 158 és 118 képpont)
        let lap_magassag = if van_undo { 158.0 } else { 118.0 };
        let lap_y = ((magassag - lap_magassag) / 2.0).floor() - 20.0;
        let x = match fajta {
            "vissza" if van_undo => 89.0 + 40.0,
            "vissza" => 220.0 + 40.0,
            "undo" => 175.0 + 63.0,
            "cancel" => 306.0 + 40.0,
            _ => 0.0,
        };
        (lap_x + x, lap_y + lap_magassag - 31.0 + 12.5)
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

    fn kulso_megse_helye(&self) -> (f32, f32) {
        let (x, y) = self.kulso_vissza_gomb_helye();
        (x - 220.0 + 346.0, y)
    }

    /// Mentett, kijelölt kép, amelyre a Visszaállítás már engedélyezett.
    fn mentett_kijelolve(nev: &str) -> Result<Self, String> {
        let mut pad = Self::uj(nev, &["kep.jpg"], SZEPIA_FORGATVA)?;
        crate::mentes_masolat::eredeti::kep_mentese(&pad.mappa.join("kep.jpg"))
            .map_err(|hiba| format!("{hiba:?}"))?;
        pad.belyegkep(0, false)?;
        pad.proba.kep_kattintas(0, &[])?;
        pad.var("engedélyezett a Visszaállítás", Pad::visszaallithato)?;
        Ok(pad)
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
    let terulet = (304, 241, 392, 158);
    let kerdes_elteres =
        terulet_elteres(&pad.kepernyo(), "picasapy-vissza-873/kerdes.png", terulet)?;
    let sor = format!(
        "FELULETHUSEG: vissza-kerdes terulet={},{},{}x{} kuszob=64 eltero={}/{}\n",
        terulet.0, terulet.1, terulet.2, terulet.3, kerdes_elteres.0, kerdes_elteres.1
    );
    jo(std::io::stdout().write_all(sor.as_bytes()))?;
    gombsor_meres(
        &pad.kepernyo(),
        "picasapy-vissza-873/kerdes.png",
        "vissza-kerdes-gombsor",
        (304, 368, 392, 25),
    )?;

    pad.egerrel(pad.vissza_gomb_helye("undo"));
    pad.var("a Mentés visszavonása befejeződött", |p| {
        p.keszen()
            && p.bajtok("kep.jpg")
                .is_ok_and(|bajtok| bajtok == eredeti_bajtok)
            && p.ini().is_ok_and(|ini| ini.contains("filters=sepia=1;"))
            && p.proba.kezelo.szerkeszto.borrow().lanc() == "sepia=1;"
    })?;
    // a visszahozott lánc bekerül a szerkesztés-naplóba, tehát innentől védett (#931)
    pad.var("a visszahozott lánc naplózva van", |p| {
        pr_index::szerkesztes_naplo::naplozott_mappak(&p.szerkesztes_naplo()).contains(&p.mappa)
    })?;
    pad.belyegkep(0, true)?;
    pad.var("a mappa Mentés gombja újra aktív", Pad::fejlec_mentheto)?;
    pad.var("a Mentés menüpont újra engedélyezett", Pad::mentheto)?;
    pad.var("a Visszaállítás menüpontja újra szürke", |p| {
        !p.visszaallithato()
    })?;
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

    // a módosítás a már nyitott kérdés alatt érkezik: a gombnyomás veszi észre
    visszaallitas_kerdes_megnyitasa(&mut pad)?;
    jo(fs::write(pad.mappa.join("kep.jpg"), IDEGEN))?;
    pad.egerrel(pad.vissza_gomb_helye("vissza"));
    pad.var("megnyílt a külső változás kérdése", |p| p.lap() == 5)?;
    pad.egerrel(pad.kulso_megse_helye());
    pad.var("bezárult a külső változás kérdése", |p| p.lap() == 0)?;
    // új kérdés csak akkor nyílik, ha nem indult művelet
    visszaallitas_kerdes_megnyitasa(&mut pad)?;
    assert_eq!(pad.bajtok("kep.jpg")?, IDEGEN, "a Mégse nem írhat");
    pad.egerrel(pad.vissza_gomb_helye("vissza"));
    pad.var("újra megnyílt a külső változás kérdése", |p| {
        p.lap() == 5
    })?;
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
    gombsor_meres(
        &pad.kepernyo(),
        "picasapy-vissza-873/kulso-kerdes.png",
        "vissza-kulso-gombsor",
        (304, 357, 392, 25),
    )?;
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
    assert!(pad
        .proba
        .app
        .global::<HibasavAllapot>()
        .get_mentes_visszaallitas());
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
    assert_eq!(
        ablak.get_szoveg().as_str(),
        "Visszatér a fájlok eredeti változatához?"
    );
    let terulet = (304, 261, 392, 118);
    let tobb = terulet_elteres(
        &pad.kepernyo(),
        "picasapy-vissza-873/kerdes-tobb.png",
        terulet,
    )?;
    let sor = format!(
        "FELULETHUSEG: vissza-kerdes-tobb terulet=304,261,392x118 kuszob=64 eltero={}/{}\n",
        tobb.0, tobb.1
    );
    jo(std::io::stdout().write_all(sor.as_bytes()))?;
    gombsor_meres(
        &pad.kepernyo(),
        "picasapy-vissza-873/kerdes-tobb.png",
        "vissza-kerdes-tobb-gombsor",
        (304, 348, 392, 25),
    )?;
    assert!(tobb.0 * 20 <= tobb.1, "a több képes kérdés eltér: {tobb:?}");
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
    let mentett = pad.bajtok("kep.jpg")?;
    visszaallitas_kerdes_megnyitasa(&mut pad)?;
    pad.egerrel(pad.vissza_gomb_helye("cancel"));
    pad.var("bezárult a kérdés", |p| p.lap() == 0)?;
    // új kérdés csak akkor nyílik, ha a kattintás nem indított műveletet
    visszaallitas_kerdes_megnyitasa(&mut pad)?;
    assert_eq!(pad.bajtok("kep.jpg")?, mentett, "a Mégse nem írhat");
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
    let mut pad = Pad::mentett_kijelolve("vissza-lemezhiba")?;
    let (mentett, ini) = (pad.bajtok("kep.jpg")?, pad.ini()?);
    visszaallitas_kerdes_megnyitasa(&mut pad)?;
    // a hiba akkor jön, amikor a kép és a mappa ini-je már átíródott
    kapu::hibat_ker(&pad.mappa.join("kep.jpg"), Pont::Ini);

    pad.egerrel(pad.vissza_gomb_helye("vissza"));
    pad.var("megjelent a hibaablak", |p| p.lap() == 3)?;

    let ablak = pad.proba.app.global::<MentesAllapot>();
    assert_eq!(ablak.get_cim().as_str(), "Visszaállítás");
    assert_eq!(ablak.get_szoveg().as_str(), LEMEZ_SZOVEG);
    assert_eq!(pad.bajtok("kep.jpg")?, mentett);
    assert_eq!(pad.ini()?, ini);
    assert!(pad.mappa.join(".picasaoriginals/kep.jpg").is_file());
    Ok(())
}

#[test]
fn az_eredeti_nelkuli_kijelolt_kep_hibakent_jelenik_meg() -> Eredmeny {
    let mut pad = Pad::uj(
        "vissza-nincs-eredeti",
        &["kep.jpg", "b.jpg"],
        SZEPIA_FORGATVA,
    )?;
    let eredeti = pad.bajtok("kep.jpg")?;
    crate::mentes_masolat::eredeti::kep_mentese(&pad.mappa.join("kep.jpg"))
        .map_err(|hiba| format!("{hiba:?}"))?;
    for id in 0..2 {
        pad.belyegkep(id, false)?;
    }
    pad.proba.kep_kattintas(0, &[])?;
    pad.proba.kep_kattintas(1, &[Key::Shift])?;
    pad.var("engedélyezett a Visszaállítás", Pad::visszaallithato)?;

    visszaallitas_kerdes_megnyitasa(&mut pad)?;
    pad.egerrel(pad.vissza_gomb_helye("vissza"));
    pad.var("megjelent a hibaablak", |p| p.lap() == 3)?;

    let ablak = pad.proba.app.global::<MentesAllapot>();
    assert_eq!(ablak.get_cim().as_str(), "A fájlművelet nem sikerült");
    let szoveg = ablak.get_szoveg().to_string();
    assert!(
        szoveg.starts_with("b.jpg: Ehhez a képhez nincs megőrzött eredeti"),
        "{szoveg}"
    );
    assert_eq!(pad.bajtok("kep.jpg")?, eredeti, "a másik kép visszaállt");
    assert_eq!(pad.bajtok("b.jpg")?, eredeti);
    Ok(())
}

#[test]
fn a_visszavonas_hibaja_reszletezo_ablak_es_nincs_haladasjelzo() -> Eredmeny {
    let mut pad = Pad::mentett_kijelolve("vissza-nincs-mentes")?;
    let mentett = pad.bajtok("kep.jpg")?;
    visszaallitas_kerdes_megnyitasa(&mut pad)?;
    jo(fs::remove_file(
        pad.mappa
            .join(".picasaoriginals/.picasapy-snapshots/kep.1.jpg"),
    ))?;

    pad.egerrel(pad.vissza_gomb_helye("undo"));
    assert_eq!(pad.haladas().0, 0, "visszavonásnál nincs haladásjelző");
    pad.var("megjelent a hibaablak", |p| p.lap() == 3)?;

    let ablak = pad.proba.app.global::<MentesAllapot>();
    assert_eq!(ablak.get_cim().as_str(), "A fájlművelet nem sikerült");
    assert_eq!(
        ablak.get_szoveg().as_str(),
        "kep.jpg: Nincs visszavonható mentés: kep.jpg (.picasaoriginals üres vagy hiányzik)"
    );
    assert_eq!(pad.bajtok("kep.jpg")?, mentett);
    Ok(())
}

/// A két kérdést az Esc, a szóköz és az Enter is a biztonságos (Mégse) ágon zárja.
#[test]
fn a_ket_kerdest_az_esc_a_szokoz_es_az_enter_is_megsevel_zarja() -> Eredmeny {
    let mut pad = Pad::mentett_kijelolve("vissza-billentyu")?;
    let mentett = pad.bajtok("kep.jpg")?;
    for billentyu in [Key::Escape, Key::Space, Key::Return] {
        visszaallitas_kerdes_megnyitasa(&mut pad)?;
        pad.billentyu(billentyu);
        pad.var("a billentyű bezárta a kérdést", |p| p.lap() == 0)?;
    }
    for billentyu in [Key::Escape, Key::Space, Key::Return] {
        visszaallitas_kerdes_megnyitasa(&mut pad)?;
        assert_eq!(pad.bajtok("kep.jpg")?, mentett);
        jo(fs::write(pad.mappa.join("kep.jpg"), IDEGEN))?;
        pad.egerrel(pad.vissza_gomb_helye("vissza"));
        pad.var("megnyílt a külső változás kérdése", |p| p.lap() == 5)?;
        pad.billentyu(billentyu);
        pad.var("a billentyű bezárta a második kérdést", |p| {
            p.lap() == 0
        })?;
        visszaallitas_kerdes_megnyitasa(&mut pad)?;
        assert_eq!(pad.bajtok("kep.jpg")?, IDEGEN, "a billentyű nem írhat");
        pad.billentyu(Key::Escape);
        jo(fs::write(pad.mappa.join("kep.jpg"), &mentett))?;
    }
    Ok(())
}

#[path = "mentes_eredeti_felulet_lelet_tesztek.rs"]
mod lelet;

#[path = "mentes_osszes_1000_tesztek.rs"]
mod osszes;
