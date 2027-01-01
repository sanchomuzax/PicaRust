//! A #955-höz tartozó maradék képkattintások próbái.

use super::*;

fn retus_alkalmazasa(pad: &mut Pad, cel_x: f32, folt_x: f32) -> Result<String, String> {
    pad.proba
        .app
        .invoke_szerkeszto_esemeny("retouch".into(), 0.0);
    let _ = pad.proba.rajzol();
    pad.kattint((cel_x, 317.0));
    pad.kattint((folt_x, 317.0));
    pad.proba.varj("a retusfolt", |proba| {
        proba.app.get_szerkeszto_allapot().retouch_alkalmazhato
    })?;
    pad.proba
        .app
        .invoke_szerkeszto_esemeny("retouch-apply".into(), 0.0);
    pad.proba.varj("a retus alkalmazása", |proba| {
        proba.app.get_szerkeszto_allapot().aktiv_eszkoz.is_empty()
    })?;
    Ok(pad.proba.kezelo.szerkeszto.borrow().lanc().to_owned())
}

/// A lánc retusfoltjai (`retouch=2,<folt>,<folt>;`).
fn retus_foltjai(lanc: &str) -> Vec<&str> {
    lanc.split(';')
        .filter_map(|lepes| lepes.strip_prefix("retouch="))
        .flat_map(|mezok| mezok.split(',').skip(1))
        .collect()
}

/// A Finomhangolás fülén bekapcsolt semleges pipetta.
fn pipettat_kapcsol(pad: &Pad) {
    let app = &pad.proba.app;
    app.global::<crate::EffektAllapot>().set_ful(1);
    app.global::<crate::FinomAllapot>().set_pipetta_aktiv(true);
}

fn pipetta_aktiv(pad: &Pad) -> bool {
    pad.proba
        .app
        .global::<crate::FinomAllapot>()
        .get_pipetta_aktiv()
}

#[test]
fn jobb_fokusznal_a_filmszalag_aktualis_kepe_a_jobb_felet_csereli_955() -> Result<(), String> {
    Keptar::uj("955-maradek-filmszalag-jobb")?.futtat(|mut pad| {
        pad.kattint(AB);
        pad.varj_allasra(1, false, 0)?;
        pad.kattint(JOBB_KEP);
        pad.varj_allasra(1, true, 1)?;

        // A középső filmszalagcella a bal kép; jobb fókusznál a jobb félre írjon.
        pad.kattint((640.0, 52.0));

        pad.varj_allasra(1, true, 0)?;
        assert_eq!(pad.szalag(), (vec![0], vec![0]));
        Ok(())
    })
}

#[test]
fn aa_kerdes_alatt_atmozgatott_mappaban_a_kivalasztott_fel_irodik_955() -> Result<(), String> {
    Keptar::uj("955-maradek-mappamozgatas")?.futtat(|mut pad| {
        let (bal, _) = pad.aa_utkozes()?;
        pad.kattint(EGY);
        assert_eq!(pad.ketkep().get_kerdes(), 3);

        let regi = pad.album.clone();
        let uj = regi.with_file_name("mozgatott-keptar");
        crate::lomtar::atnevez_kivarva(&regi, &uj).map_err(|hiba| hiba.to_string())?;
        pad.proba
            .kezelo
            .allapot
            .borrow_mut()
            .mappat_atir(&regi, &uj);
        pad.album = uj;

        pad.kattint((532.0, 398.0));
        pad.varj_mentesre("kep-0.jpg", |sorok| sorok == bal.as_slice())?;
        assert_eq!(pad.ketkep().get_kerdes(), 0, "a válasz lezárta a kérdést");
        Ok(())
    })
}

#[test]
fn a_masik_fel_olvashatatlan_forrasanal_uresen_marad_es_a_nezet_fut_955() -> Result<(), String> {
    Keptar::uj("955-maradek-olvashatatlan-masik-fel")?.futtat(|mut pad| {
        pad.kattint(AB);
        pad.varj_allasra(1, false, 0)?;
        assert!(pad.ketkep().get_masik_kep().size().width > 0);

        std::fs::write(pad.album.join("kep-1.jpg"), b"not an image")
            .map_err(|hiba| hiba.to_string())?;
        pad.proba.varj("az olvashatatlan másik fél", |proba| {
            let ketkep = proba.app.global::<crate::felulet_generalt::KetkepAllapot>();
            ketkep.get_nezet() == 1 && ketkep.get_masik_kep().size().width == 0
        })?;
        assert_eq!(pad.nezett(), Some(0), "a bal fél és a néző nyitva marad");
        Ok(())
    })
}

#[test]
fn aa_fokuszvaltaskor_a_retusfolt_a_sajat_felen_marad_955() -> Result<(), String> {
    Keptar::uj("955-maradek-aa-retus")?.futtat(|mut pad| {
        pad.kattint(AA);
        pad.varj_allasra(2, false, 0)?;
        let bal = retus_alkalmazasa(&mut pad, 465.0, 548.0)?;
        assert!(bal.contains("retouch="), "a bal fél retusa rögzült");

        pad.kattint(JOBB_KEP);
        pad.varj_allasra(2, true, 0)?;
        let jobb = retus_alkalmazasa(&mut pad, 815.0, 720.0)?;
        assert!(jobb.contains("retouch="), "a jobb fél retusa rögzült");
        // az öröklött folt is hiba: a jobb láncban a bal fél egyik foltja sem állhat
        let bal_foltok = retus_foltjai(&bal);
        assert!(!bal_foltok.is_empty(), "a bal láncban nincs folt: {bal}");
        for folt in bal_foltok {
            assert!(!jobb.contains(folt), "a bal fél foltja átkerült: {jobb}");
        }

        pad.kattint(BAL_KEP);
        pad.varj_allasra(2, false, 0)?;
        assert_eq!(pad.proba.kezelo.szerkeszto.borrow().lanc(), bal);

        pad.kattint(JOBB_KEP);
        pad.varj_allasra(2, true, 0)?;
        assert_eq!(pad.proba.kezelo.szerkeszto.borrow().lanc(), jobb);
        Ok(())
    })
}

#[test]
fn a_semleges_pipetta_mellett_a_masik_fel_kattintasa_nem_valt_fokuszt_955() -> Result<(), String> {
    Keptar::uj("955-maradek-semleges-pipetta")?.futtat(|mut pad| {
        pad.kattint(AB);
        pad.varj_allasra(1, false, 0)?;
        pipettat_kapcsol(&pad);

        pad.kattint(JOBB_KEP);

        assert!(
            !pad.ketkep().get_jobb_fokusz(),
            "a fókusz a bal félen marad"
        );
        assert!(pipetta_aktiv(&pad), "a pipetta aktív marad");

        // ellenpróba: a kikapcsolt pipetta után ugyanaz a kattintás vált
        pad.proba
            .app
            .global::<crate::FinomAllapot>()
            .set_pipetta_aktiv(false);
        pad.kattint(JOBB_KEP);
        pad.varj_allasra(1, true, 1)
    })
}

#[test]
fn a_lapozas_kikapcsolja_a_pipettat_es_a_masik_fel_ujra_valaszthato_955() -> Result<(), String> {
    Keptar::uj("955-maradek-pipetta-lapozas")?.futtat(|mut pad| {
        pad.kattint(AB);
        pad.varj_allasra(1, false, 0)?;
        pipettat_kapcsol(&pad);

        pad.kattint(KOVETKEZO);
        pad.varj_allasra(1, false, 1)?;
        assert!(!pipetta_aktiv(&pad), "a lapozás nem engedte fel a pipettát");

        pad.kattint(JOBB_KEP);
        pad.proba.varj("a jobb fél fókusza", |proba| {
            proba
                .app
                .global::<crate::felulet_generalt::KetkepAllapot>()
                .get_jobb_fokusz()
        })
    })
}

#[test]
fn jobb_fokusznal_a_lapozas_bekapcsolva_hagyja_a_pipettat_955() -> Result<(), String> {
    Keptar::uj("955-maradek-pipetta-jobb-lapozas")?.futtat(|mut pad| {
        pad.kattint(AB);
        pad.varj_allasra(1, false, 0)?;
        pad.kattint(JOBB_KEP);
        pad.varj_allasra(1, true, 1)?;
        pipettat_kapcsol(&pad);

        pad.kattint(KOVETKEZO);
        pad.varj_allasra(1, true, 2)?;
        assert!(pipetta_aktiv(&pad), "a jobb fél lapozása kikapcsolta");
        Ok(())
    })
}

#[test]
fn az_effekt_pipetta_mellett_a_masik_fel_kattintasa_nem_valt_fokuszt_955() -> Result<(), String> {
    Keptar::uj("955-maradek-effekt-pipetta")?.futtat(|mut pad| {
        pad.kattint(AB);
        pad.varj_allasra(1, false, 0)?;
        pad.proba
            .app
            .global::<crate::EffektAllapot>()
            .set_param_pipetta_cel(0);

        pad.kattint(JOBB_KEP);

        assert!(
            !pad.ketkep().get_jobb_fokusz(),
            "a fókusz a bal félen marad"
        );
        assert_eq!(
            pad.proba
                .app
                .global::<crate::EffektAllapot>()
                .get_param_pipetta_cel(),
            0,
            "a mintavétel célja aktív marad"
        );
        Ok(())
    })
}
