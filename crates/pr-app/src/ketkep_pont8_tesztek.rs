//! A #955 leletének próbahiányai (3. szakasz), a 2. szakasz felületi kérdései és a
//! Kiegyenesítés mért viselkedése.

use super::*;

const AA_BAL: Pont = (532.0, 398.0);
const AA_JOBB: Pont = (582.0, 398.0);
const AA_MEGSE: Pont = (641.0, 398.0);
const AA_JELOLO: Pont = (343.0, 357.0);
const JELVENY_BAL: Terulet = (489, 136, 86, 26);
// a gombkiemelés (zöld vagy szürke háttér) a felirat feletti sávon mérve: a felirat
// betűrajza a Slint és a Qt között eltér, azt a teljes ablak összevetése fedi
const BAL_GOMB: Terulet = (514, 386, 36, 6);
const JOBB_GOMB: Terulet = (560, 386, 44, 6);

fn beallitasok(keptar: &Keptar) -> String {
    std::fs::read_to_string(keptar.gyorstar.join("beallitasok.ini")).unwrap_or_default()
}

fn bajtok(album: &Path, nev: &str) -> Result<Vec<u8>, String> {
    std::fs::read(album.join(nev)).map_err(|hiba| hiba.to_string())
}

#[test]
fn a_jobb_gomb_es_a_jobb_fokuszu_enter_a_jobb_felet_tartja_meg_955() -> Result<(), String> {
    Keptar::uj("955p-jobb")?.futtat(|mut pad| {
        let kepek = [
            bajtok(&pad.album, "kep-0.jpg")?,
            bajtok(&pad.album, "kep-1.jpg")?,
        ];
        let masik_szakasz = pad.mentett("kep-1.jpg");
        let (bal, jobb) = pad.aa_utkozes()?;
        pad.kattint(BAL_KEP);
        pad.varj_allasra(2, false, 0)?;
        pad.varj_mentesre("kep-0.jpg", |sorok| sorok == bal.as_slice())?;
        pad.kattint(EGY);
        assert_eq!(pad.ketkep().get_kerdes(), 3);
        pad.kattint(AA_JOBB);
        pad.varj_allasra(0, false, 0)?;
        pad.varj_mentesre("kep-0.jpg", |sorok| sorok == jobb.as_slice())?;

        pad.kattint(AA);
        pad.varj_allasra(2, false, 0)?;
        pad.vag(0.2, 0.7)?;
        let uj_bal = pad.varj_mentesre("kep-0.jpg", |sorok| sorok != jobb.as_slice())?;
        pad.kattint(JOBB_KEP);
        pad.varj_allasra(2, true, 0)?;
        pad.varj_mentesre("kep-0.jpg", |sorok| sorok != uj_bal.as_slice())?;
        pad.vag(0.35, 0.95)?;
        let uj_jobb = pad.varj_mentesre("kep-0.jpg", |sorok| {
            sorok != uj_bal.as_slice() && sorok.iter().any(|sor| sor.starts_with("crop="))
        })?;
        pad.kattint(EGY);
        assert_eq!(pad.ketkep().get_kerdes(), 3);
        pad.billentyu(Key::Return);
        pad.varj_allasra(0, true, 0)?;
        pad.proba.varj("a mentések lefutása", |_| true)?;
        assert_eq!(pad.mentett("kep-0.jpg"), uj_jobb);
        assert_eq!(pad.mentett("kep-1.jpg"), masik_szakasz);
        assert_eq!(
            [
                bajtok(&pad.album, "kep-0.jpg")?,
                bajtok(&pad.album, "kep-1.jpg")?
            ],
            kepek,
            "a képfájlok nem változnak"
        );
        Ok(())
    })
}

#[test]
fn az_aa_jeloloje_megse_mellett_nem_mentodik_es_ujrainditas_utan_hat_955() -> Result<(), String> {
    const KULCS: &str = "confirm/DoNotAskOnEnd2Up/remember=true";
    let keptar = Keptar::uj("955p-aa-jelolo")?;
    // minden indítás ugyanarról az ini-ről jöjjön, különben nincs új ütközés
    let ini = keptar.album.join(".picasa.ini");
    let eredeti = std::fs::read(&ini).ok();
    let vissza = || {
        match &eredeti {
            Some(bajtok) => std::fs::write(&ini, bajtok),
            None => std::fs::remove_file(&ini),
        }
        .map_err(|hiba| hiba.to_string())
    };
    keptar.futtat(|mut pad| {
        pad.aa_utkozes()?;
        pad.kattint(EGY);
        assert_eq!(pad.ketkep().get_kerdes(), 3);
        pad.kattint(AA_JELOLO);
        assert!(pad.ketkep().get_ne_kerdezzen());
        pad.kattint(AA_MEGSE);
        assert_eq!(pad.ketkep().get_kerdes(), 0);
        Ok(())
    })?;
    assert!(
        !beallitasok(&keptar).contains(KULCS),
        "Mégse nem jegyez meg"
    );

    vissza()?;
    keptar.futtat(|mut pad| {
        pad.proba.varj("a tárolt jelölők", |_| jelolok_betoltve())?;
        pad.aa_utkozes()?;
        pad.kattint(EGY);
        assert_eq!(pad.ketkep().get_kerdes(), 3, "a Mégse után újra kérdez");
        assert!(!pad.ketkep().get_ne_kerdezzen());
        pad.kattint(AA_JELOLO);
        pad.kattint(AA_BAL);
        pad.varj_allasra(0, true, 0)
    })?;
    assert!(beallitasok(&keptar).contains(KULCS));

    vissza()?;
    keptar.futtat(|mut pad| {
        pad.proba.varj("a tárolt jelölők", |_| jelolok_betoltve())?;
        let (_, jobb) = pad.aa_utkozes()?;
        pad.kattint(EGY);
        assert_eq!(pad.ketkep().get_kerdes(), 0, "nem kérdez újra");
        pad.varj_allasra(0, true, 0)?;
        pad.proba.varj("a mentések lefutása", |_| true)?;
        assert_eq!(pad.mentett("kep-0.jpg"), jobb, "a kijelölt fél marad");
        Ok(())
    })
}

#[test]
fn az_eszkoz_kerdesenek_jeloloje_megse_mellett_nem_mentodik_955() -> Result<(), String> {
    let keptar = Keptar::uj("955p-eszkoz-megse")?;
    keptar.futtat(|mut pad| {
        pad.vagast_huz((500.0, 200.0), (760.0, 400.0))?;
        pad.kattint(AB);
        pad.kattint((437.0, 389.0));
        pad.varj_allasra(1, false, 0)?;
        pad.vagast_huz((330.0, 200.0), (420.0, 260.0))?;
        pad.kattint(JOBB_KEP);
        assert_eq!(pad.ketkep().get_kerdes(), 2);
        pad.kattint((319.0, 348.0));
        assert!(pad.ketkep().get_ne_kerdezzen());
        pad.kattint((660.0, 389.0));
        assert_eq!(pad.ketkep().get_kerdes(), 0);
        // a következő váltás újra kérdez
        pad.kattint(JOBB_KEP);
        assert_eq!(pad.ketkep().get_kerdes(), 2);
        Ok(())
    })?;
    assert!(!beallitasok(&keptar).contains("DoNotAskOnEndEditModality/remember=true"));
    Ok(())
}

/// A terület eltérő képpontjainak aránya a megadott PicasaPy-képtől.
fn eltero_arany(
    pad: &mut Pad,
    minta: &str,
    (x, y, szel, mag): Terulet,
    kuszob: u8,
) -> Result<f64, String> {
    let ut = picasapy_referencia_fajl(&format!("picasapy-ketkep/picasapy-ketkep-{minta}.png"))?;
    let py = image::open(ut)
        .map_err(|hiba| hiba.to_string())?
        .into_rgb8();
    let py = image::imageops::crop_imm(&py, x, y, szel, mag).to_image();
    let kep = pad.proba.rajzol();
    let resz = image::imageops::crop_imm(&kep, x, y, szel, mag).to_image();
    Ok(kepek_osszevetese(&resz, &py, kuszob)?.eltero_arany())
}

#[test]
fn a_jelveny_es_a_zold_gomb_szuk_teruleten_is_egyezik_955() -> Result<(), String> {
    Keptar::uj("955p-szuk")?.futtat(|mut pad| {
        pad.kattint(AB);
        pad.varj_allasra(1, false, 0)?;
        pad.hasonlit_mint("jelveny", "ab", JELVENY_BAL)?;
        // a jelvény (#666) a háttértől (#808080) csak 26 egységre tér el, ezért 64-es küszöbön
        // a hiánya alig látszana: a jelvény téglalapját szűk küszöb őrzi
        let megvan = eltero_arany(&mut pad, "ab", JELVENY_BAL, 16)?;
        assert!(megvan <= 0.15, "a jelvény eltér: {megvan}");
        // ellenpróba: a jobb fókuszos PicasaPy-képen ugyanott nincs jelvény
        let nincs = eltero_arany(&mut pad, "ab-jobb", JELVENY_BAL, 16)?;
        assert!(nincs > 0.8, "a szűk küszöb nem látja a jelvényt: {nincs}");
        pad.kattint(EGY);
        pad.varj_allasra(0, false, 0)?;

        pad.aa_utkozes()?;
        pad.kattint(EGY);
        assert_eq!(pad.ketkep().get_kerdes(), 3);
        pad.hasonlit_mint("kerdes-aa-jobb-gomb", "kerdes-aa", JOBB_GOMB)?;
        pad.hasonlit_mint("kerdes-aa-bal-gomb", "kerdes-aa", BAL_GOMB)?;
        // ellenpróba: bal fókusznál a Bal a zöld, a jobb fókuszos képtől mindkettő eltér
        pad.kattint(AA_MEGSE);
        pad.kattint(BAL_KEP);
        pad.varj_allasra(2, false, 0)?;
        pad.kattint(EGY);
        assert_eq!(pad.ketkep().get_kerdes(), 3);
        for terulet in [JOBB_GOMB, BAL_GOMB] {
            assert!(eltero_arany(&mut pad, "kerdes-aa", terulet, 64)? > 0.5);
        }
        Ok(())
    })
}

#[test]
fn a_shift_tab_visszafele_jar_es_a_rejtett_gombok_nem_hatnak_955() -> Result<(), String> {
    Keptar::uj("955p-billentyu")?.futtat(|mut pad| {
        // egy képes nézetben a fókuszváltó és az elrendezés gomb nem látszik, nem is kattintható
        pad.kattint(FOKUSZ_GOMB);
        pad.kattint(ELRENDEZES_GOMB);
        let ketkep = pad.ketkep();
        assert_eq!((ketkep.get_nezet(), ketkep.get_kerdes()), (0, 0));
        assert!(!ketkep.get_fuggoleges() && !ketkep.get_jobb_fokusz());

        pad.vagast_huz((500.0, 200.0), (760.0, 400.0))?;
        pad.kattint(AB);
        assert_eq!(pad.ketkep().get_kerdes(), 1);
        for vart in [2, 1, 0, 2] {
            pad.billentyu(Key::Backtab);
            assert_eq!(pad.ketkep().get_fokusz(), vart);
        }
        let shift = slint::SharedString::from(Key::Shift);
        let ablak = &pad.proba.ablak;
        ablak.dispatch_event(slint::platform::WindowEvent::KeyPressed {
            text: shift.clone(),
        });
        pad.billentyu(Key::Tab);
        pad.proba
            .ablak
            .dispatch_event(slint::platform::WindowEvent::KeyReleased { text: shift });
        assert_eq!(pad.ketkep().get_fokusz(), 1);
        Ok(())
    })
}

#[test]
fn a_kiegyenesites_mod_es_ab_fokuszvaltaskor_nyitva_marad_955() -> Result<(), String> {
    Keptar::uj("955p-tilt")?.futtat(|mut pad| {
        pad.proba
            .app
            .invoke_szerkeszto_esemeny("tilt-enter".into(), 0.0);
        let _ = pad.proba.rajzol();
        assert_eq!(pad.eszkoz(), "tilt");
        pad.kattint(AB);
        assert_eq!(pad.ketkep().get_kerdes(), 0);
        pad.varj_allasra(1, false, 0)?;
        assert_eq!(pad.eszkoz(), "tilt", "A/B-be lépve");
        pad.kattint(JOBB_KEP);
        pad.varj_allasra(1, true, 1)?;
        assert_eq!(pad.eszkoz(), "tilt", "A/B fókuszváltáskor");
        pad.kattint(BAL_KEP);
        pad.varj_allasra(1, false, 0)?;
        pad.kattint(EGY);
        pad.varj_allasra(0, false, 0)?;
        assert_eq!(pad.eszkoz(), "tilt", "egy képre vissza");
        pad.kattint(AA);
        pad.varj_allasra(2, false, 0)?;
        assert_eq!(pad.eszkoz(), "tilt", "A/A-ba lépve");
        pad.kattint(JOBB_KEP);
        pad.varj_allasra(2, true, 0)?;
        assert_eq!(pad.eszkoz(), "", "az A/A fókuszcsere zárja");
        Ok(())
    })
}
