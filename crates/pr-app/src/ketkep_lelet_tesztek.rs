//! A #955 független leletének viselkedési pontjai (1.1-1.9, 1.11 és a nyitott kérdések),
//! valódi egér- és billentyűeseményekkel.

use std::cell::Cell;
use std::io::Write;
use std::rc::Rc;
use std::time::Duration;

use pr_render::lanc::szoveg::{sorosit, SzovegBlokk};
use slint::platform::WindowEvent;

use super::*;
use crate::felulet_generalt::{MenuAllapot, SzovegAllapot, SzovegCsempe, VorosszemAllapot};
use crate::tipusok::Mappa;
use crate::ures_allapot::tesztek::ProbaOra;

const ELOZO: Pont = (512.0, 52.0);
const KEP_KOZEP: Pont = (640.0, 317.0);
const ALKALMAZ: Pont = (437.0, 389.0);
const ELVET: Pont = (553.0, 389.0);
const AA_BAL: Pont = (532.0, 398.0);
const AA_JOBB: Pont = (582.0, 398.0);
const AA_MEGSE: Pont = (641.0, 398.0);

/// Az időzítőket előrébb viszi (egy kattintásos kilépés, gombáttűnés).
fn telik(pad: &mut Pad, ms: u64) -> Result<(), String> {
    ProbaOra::megallit().leptet(Duration::from_millis(ms));
    pad.proba.varj("egy ütem", |_| true)
}

/// A lapozó nyíl 28x28-as képe, az egérrel másutt.
fn nyil(pad: &mut Pad, (x, y): Pont) -> Result<image::RgbImage, String> {
    egeret_mozgat(&pad.proba, 10.0, 600.0);
    telik(pad, 400)?;
    let kep = pad.proba.rajzol();
    Ok(image::imageops::crop_imm(&kep, x as u32 - 14, y as u32 - 14, 28, 28).to_image())
}

fn nezett_nev(proba: &Proba) -> String {
    let allapot = proba.kezelo.allapot.borrow();
    allapot
        .nezett
        .and_then(|id| allapot.fotok.get(id))
        .and_then(|foto| foto.ut.file_name())
        .map(|nev| nev.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn tdd955_aa_nem_lapozo_kepnyitasa_kerdez() -> Result<(), String> {
    Keptar::uj("955l-aa-nem-lapozo")?.futtat(|mut pad| {
        pad.aa_utkozes()?;
        pad.proba.app.invoke_kep_megnyitva(1);
        assert_eq!(pad.ketkep().get_kerdes(), 3, "A/A-ban a nyitás kérdez");
        assert_eq!(pad.nezett(), Some(0), "a kért kép még nem nyílt meg");
        pad.kattint(AA_MEGSE);
        assert_eq!(pad.ketkep().get_nezet(), 2, "Mégse A/A-ban marad");
        assert_eq!(pad.nezett(), Some(0), "Mégse a régi képet tartja");
        Ok(())
    })
}

fn tdd955_aa_mentesi_hibakor_megmarad_a_fel() -> Result<(), String> {
    Keptar::uj("955l-aa-mentesi-hiba")?.futtat(|mut pad| {
        pad.aa_utkozes()?;
        pad.kattint(EGY);
        assert_eq!(pad.ketkep().get_kerdes(), 3);
        let foto = {
            let mut allapot = pad.proba.kezelo.allapot.borrow_mut();
            let foto = allapot.fotok[0].clone();
            allapot.fotok[0].ut = pad.album.join("hianyzo.jpg");
            foto
        };
        pad.kattint(AA_BAL);
        assert_eq!(
            pad.ketkep().get_nezet(),
            2,
            "hiba esetén nem lép ki A/A-ból"
        );
        assert!(
            !pad.proba
                .app
                .global::<crate::HibasavAllapot>()
                .get_szoveg()
                .is_empty(),
            "a sikertelen mentés látható hibát ad"
        );
        pad.proba.kezelo.allapot.borrow_mut().fotok[0] = foto;
        pad.kattint(EGY);
        assert_eq!(pad.ketkep().get_kerdes(), 3, "a fél a munkamenetben maradt");
        Ok(())
    })
}

fn tdd955_torolt_vagas_alkalmazasa_eltavolitja_a_regit() -> Result<(), String> {
    Keptar::uj("955l-vagas-ures-alkalmaz")?.futtat(|mut pad| {
        pad.vag(0.1, 0.6)?;
        pad.varj_mentesre("kep-0.jpg", |sorok| {
            sorok.iter().any(|sor| sor.starts_with("crop="))
        })?;
        pad.proba
            .app
            .invoke_szerkeszto_esemeny("crop-enter".into(), 0.0);
        pad.proba
            .app
            .global::<VagasAllapot>()
            .invoke_torol_kijelolest();
        pad.kattint(AB);
        assert_eq!(pad.ketkep().get_kerdes(), 1);
        pad.kattint(ALKALMAZ);
        pad.varj_allasra(1, false, 0)?;
        pad.varj_mentesre("kep-0.jpg", |sorok| {
            !sorok.iter().any(|sor| sor.starts_with("crop="))
        })?;
        assert_eq!(pad.eszkoz(), "", "az Alkalmaz lezárja a Vágást");
        Ok(())
    })
}

fn tdd955_aa_fokuszvaltas_toltes_utan_is_megtortenik() -> Result<(), String> {
    Keptar::uj("955l-aa-fokusz-toltes")?.futtat(|mut pad| {
        pad.kattint(AA);
        pad.varj_allasra(2, false, 0)?;
        {
            let mut szerkeszto = pad.proba.kezelo.szerkeszto.borrow_mut();
            szerkeszto.set_aktiv_eszkoz("text");
            szerkeszto.betoltes_kezdese(0);
        }
        pad.proba.app.global::<SzovegAllapot>().set_van_hely(true);
        pad.kattint(JOBB_KEP);
        assert_eq!(pad.ketkep().get_kerdes(), 2, "a fókuszváltás kérdez");
        pad.kattint(ELVET);
        assert_eq!(pad.ketkep().get_kerdes(), 0);
        assert!(
            !pad.ketkep().get_jobb_fokusz(),
            "még töltés közben nem vált"
        );

        pad.proba.app.invoke_kep_megnyitva(1);
        pad.proba
            .varj("a válasz után folytatott A/A fókuszváltás", |proba| {
                proba.app.get_szerkeszto_allapot().szerkesztheto
                    && proba.app.global::<KetkepAllapot>().get_jobb_fokusz()
            })?;
        Ok(())
    })
}

fn tdd955_fuggoleges_aa_kerdes_szukuletben_egyezik(magassag: u32) -> Result<(), String> {
    Keptar::uj(&format!("955l-aa-fuggoleges-kerdes-{magassag}"))?.futtat(move |mut pad| {
        pad.proba
            .ablak
            .set_size(slint::PhysicalSize::new(1000, magassag));
        pad.aa_utkozes()?;
        pad.ketkep().set_fuggoleges(true);
        pad.kattint(EGY);
        assert_eq!(pad.ketkep().get_kerdes(), 3);
        assert!(pad.ketkep().get_fuggoleges());
        let felulet = include_str!("../ui/ketkep.slint");
        assert!(felulet.contains("felirat: KetkepAllapot.fuggoleges ? \"Fent\" : \"Bal\";"));
        assert!(felulet.contains("felirat: KetkepAllapot.fuggoleges ? \"Lent\" : \"Jobb\";"));
        let referencia = |nev: &str| -> Result<image::RgbImage, String> {
            let ut = crate::kepernyokep::picasapy_referencia_fajl(&format!(
                "picasapy-ketkep/picasapy-ketkep-{nev}.png"
            ))?;
            image::open(ut)
                .map_err(|hiba| hiba.to_string())
                .map(|kep| kep.into_rgb8())
        };
        let teljes = pad.proba.rajzol();
        let dialog_x = (teljes.width() - 352).div_ceil(2);
        let dialog_y = (teljes.height() - 157).div_ceil(2);
        let x = dialog_x + 231;
        let y = dialog_y + 123;
        const SZEL: u32 = 49;
        const MAG: u32 = 29;
        let aktualis = image::imageops::crop_imm(&teljes, x, y, SZEL, MAG).to_image();
        let vart = image::imageops::crop_imm(
            &referencia("kerdes-aa-fuggoleges")?,
            x + 1,
            (680_u32 - 157).div_ceil(2) + 123,
            SZEL,
            MAG,
        )
        .to_image();
        let ideiglenes = pad
            .album
            .parent()
            .ok_or_else(|| "a kétképes próbamappa szülője hiányzik".to_owned())?;
        let aktualis_ut = ideiglenes.join(format!("955-aa-fuggoleges-aktualis-{magassag}.png"));
        let referencia_ut =
            ideiglenes.join(format!("955-aa-fuggoleges-referencia-{magassag}.png"));
        aktualis
            .save_with_format(&aktualis_ut, image::ImageFormat::Png)
            .map_err(|hiba| hiba.to_string())?;
        vart.save_with_format(&referencia_ut, image::ImageFormat::Png)
            .map_err(|hiba| hiba.to_string())?;
        let jo = crate::kepernyokep::png_osszevetese(&aktualis_ut, &referencia_ut, 64)?;
        let rossz_ref = image::imageops::crop_imm(
            &referencia("kerdes-aa")?,
            x + 1,
            (680_u32 - 157).div_ceil(2) + 123,
            SZEL,
            MAG,
        )
        .to_image();
        rossz_ref
            .save_with_format(&referencia_ut, image::ImageFormat::Png)
            .map_err(|hiba| hiba.to_string())?;
        let rossz = crate::kepernyokep::png_osszevetese(&aktualis_ut, &referencia_ut, 64)?;
        let sor = format!(
            "FELULETHUSEG: ketkep-kerdes-aa-fuggoleges-felirat-{magassag} terulet={x},{y},{SZEL}x{MAG} kuszob=64 eltero={}/{}\n",
            jo.eltero_pixel, jo.osszes_pixel
        );
        std::io::stdout()
            .write_all(sor.as_bytes())
            .map_err(|hiba| hiba.to_string())?;
        assert!(jo.eltero_arany() < 0.05, "a Lent gomb eltér: {jo:?}");
        assert!(
            rossz.eltero_arany() > 0.05,
            "a próba a Jobb feliratot is elfogadja: {rossz:?}"
        );
        Ok(())
    })
}

#[test]
fn tdd955_a_folytatasi_lelet_viselkedesei_es_fuggoleges_felirata() -> Result<(), String> {
    let hibak = [
        (
            "A/A nem lapozó képnyitása",
            tdd955_aa_nem_lapozo_kepnyitasa_kerdez(),
        ),
        (
            "A/A mentési hiba",
            tdd955_aa_mentesi_hibakor_megmarad_a_fel(),
        ),
        (
            "üres Vágás alkalmazása",
            tdd955_torolt_vagas_alkalmazasa_eltavolitja_a_regit(),
        ),
        (
            "A/A fókusz töltés után",
            tdd955_aa_fokuszvaltas_toltes_utan_is_megtortenik(),
        ),
        (
            "függőleges A/A kérdés 675 px",
            tdd955_fuggoleges_aa_kerdes_szukuletben_egyezik(675),
        ),
        (
            "függőleges A/A kérdés 680 px",
            tdd955_fuggoleges_aa_kerdes_szukuletben_egyezik(680),
        ),
        (
            "függőleges A/A kérdés 685 px",
            tdd955_fuggoleges_aa_kerdes_szukuletben_egyezik(685),
        ),
    ]
    .into_iter()
    .filter_map(|(nev, eredmeny)| eredmeny.err().map(|hiba| format!("{nev}: {hiba}")))
    .collect::<Vec<_>>();
    assert!(hibak.is_empty(), "{}", hibak.join("\n"));
    Ok(())
}

/// Sorokat fűz az ini egy kép-szakaszába (külső program módosítása).
fn ini_sorok_beszur(album: &Path, nev: &str, sorok: &str) -> Result<(), String> {
    let ut = album.join(".picasa.ini");
    let ini = std::fs::read_to_string(&ut).unwrap_or_default();
    let fejlec = format!("[{nev}]");
    let uj = if ini.lines().any(|sor| sor.trim() == fejlec) {
        ini.replacen(&fejlec, &format!("{fejlec}\r\n{sorok}"), 1)
    } else {
        format!("{ini}{fejlec}\r\n{sorok}\r\n")
    };
    std::fs::write(&ut, uj).map_err(|hiba| hiba.to_string())
}

#[test]
fn lelet_1_1_az_enter_ket_kepes_nezetben_lapoz_955() -> Result<(), String> {
    Keptar::uj("955l-enter")?.futtat(|mut pad| {
        pad.kattint(AB);
        pad.varj_allasra(1, false, 0)?;
        pad.billentyu(Key::Return);
        assert!(
            pad.proba.app.get_nezo_nyitva(),
            "az Enter A/B-ben nem zár be"
        );
        pad.varj_allasra(1, false, 1)?;
        pad.kattint(EGY);
        pad.varj_allasra(0, false, 1)?;
        pad.kattint(AA);
        pad.varj_allasra(2, false, 1)?;
        pad.billentyu(Key::Return);
        assert!(
            pad.proba.app.get_nezo_nyitva(),
            "az Enter A/A-ban nem zár be"
        );
        pad.varj_allasra(2, false, 2)?;
        // egy képes nézetben az Enter továbbra is bezár
        pad.kattint(EGY);
        pad.varj_allasra(0, false, 2)?;
        pad.billentyu(Key::Return);
        assert!(!pad.proba.app.get_nezo_nyitva());
        Ok(())
    })
}

#[test]
fn lelet_1_2_az_egykattintasos_kilepes_csak_egy_kepnel_el_955() -> Result<(), String> {
    Keptar::uj("955l-egy-kattintas")?.futtat(|mut pad| {
        pad.proba.app.set_nezo_egy_kattintas_kilepes(true);
        for (gomb, nezet) in [(AB, 1), (AA, 2)] {
            pad.kattint(gomb);
            pad.varj_allasra(nezet, false, 0)?;
            pad.kattint(BAL_KEP);
            telik(&mut pad, 600)?;
            assert!(
                pad.proba.app.get_nezo_nyitva(),
                "egy kattintás, mód {nezet}"
            );
            pad.proba.dupla_kattint(BAL_KEP.0, BAL_KEP.1);
            telik(&mut pad, 600)?;
            assert!(
                pad.proba.app.get_nezo_nyitva(),
                "dupla kattintás, mód {nezet}"
            );
        }
        pad.kattint(EGY);
        pad.varj_allasra(0, false, 0)?;
        pad.kattint(KEP_KOZEP);
        telik(&mut pad, 600)?;
        assert!(!pad.proba.app.get_nezo_nyitva(), "egy képnél kilép");
        Ok(())
    })
}

#[test]
fn lelet_1_3_a_lapozo_nyilak_a_kijelolt_fel_kepebol_szamolnak_955() -> Result<(), String> {
    Keptar::uj("955l-nyilak")?.futtat(|mut pad| {
        let elozo_tiltott = nyil(&mut pad, ELOZO)?;
        for hely in 1..5 {
            pad.kattint(KOVETKEZO);
            pad.varj_allasra(0, false, hely)?;
        }
        let elozo_elo = nyil(&mut pad, ELOZO)?;
        let kovetkezo_tiltott = nyil(&mut pad, KOVETKEZO)?;
        assert_ne!(elozo_elo, elozo_tiltott, "a két állapot megkülönböztethető");
        for hely in (0..4).rev() {
            pad.kattint(ELOZO);
            pad.varj_allasra(0, false, hely)?;
        }

        pad.kattint(AB);
        pad.varj_allasra(1, false, 0)?;
        pad.kattint(JOBB_KEP);
        pad.varj_allasra(1, true, 1)?;
        assert_eq!(nyil(&mut pad, ELOZO)?, elozo_elo, "a jobb fél visszaléphet");
        pad.kattint(ELOZO);
        pad.varj_allasra(1, true, 0)?;
        assert_eq!(nyil(&mut pad, ELOZO)?, elozo_tiltott);
        for hely in 1..5 {
            pad.kattint(KOVETKEZO);
            pad.varj_allasra(1, true, hely)?;
        }
        assert_eq!(
            nyil(&mut pad, KOVETKEZO)?,
            kovetkezo_tiltott,
            "az utolsó képről nincs hová lépni"
        );
        Ok(())
    })
}

fn retusalast_nyit(pad: &mut Pad) {
    pad.proba
        .app
        .invoke_szerkeszto_esemeny("retouch".into(), 0.0);
    let _ = pad.proba.rajzol();
}

/// A kérdésben a megadott gombot nyomja, és megvárja az A/B nézetet lezárt eszközzel.
fn kerdesre(pad: &mut Pad, gomb: Pont) -> Result<(), String> {
    pad.kattint(AB);
    assert_eq!(pad.ketkep().get_kerdes(), 1, "módosult eszköznél kérdez");
    pad.kattint(gomb);
    pad.varj_allasra(1, false, 0)?;
    assert_eq!(pad.eszkoz(), "", "a válasz lezárja az eszközt");
    Ok(())
}

fn egy_kepre(pad: &mut Pad) -> Result<(), String> {
    pad.kattint(EGY);
    pad.varj_allasra(0, false, 0)
}

#[test]
fn lelet_1_4_retusalas_fuggo_celponttal_es_folttal_is_lezarul_955() -> Result<(), String> {
    Keptar::uj("955l-retus")?.futtat(|mut pad| {
        // módosítatlan eszköz: kérdés nélkül, csendben zárul
        retusalast_nyit(&mut pad);
        pad.kattint(AB);
        assert_eq!(pad.ketkep().get_kerdes(), 0);
        pad.varj_allasra(1, false, 0)?;
        assert_eq!(pad.eszkoz(), "");

        // csak függő célpont, alkalmazás
        egy_kepre(&mut pad)?;
        retusalast_nyit(&mut pad);
        pad.kattint(KEP_KOZEP);
        assert!(pad.proba.app.get_szerkeszto_allapot().retouch_cel_van);
        kerdesre(&mut pad, ALKALMAZ)?;

        // folt és függő célpont, elvetés
        egy_kepre(&mut pad)?;
        retusalast_nyit(&mut pad);
        pad.kattint(KEP_KOZEP);
        pad.kattint((548.0, 317.0));
        pad.proba.varj("a folt", |proba| {
            proba.app.get_szerkeszto_allapot().retouch_alkalmazhato
        })?;
        pad.kattint((720.0, 250.0));
        assert!(pad.proba.app.get_szerkeszto_allapot().retouch_cel_van);
        kerdesre(&mut pad, ELVET)?;
        assert!(
            !pad.mentett("kep-0.jpg")
                .iter()
                .any(|sor| sor.contains("retouch")),
            "az elvetett folt nem kerül az ini-be"
        );
        Ok(())
    })
}

#[test]
fn lelet_1_4_a_le_nem_zarhato_felirat_is_lezarul_955() -> Result<(), String> {
    Keptar::uj("955l-szoveg")?.futtat(|mut pad| {
        for gomb in [ALKALMAZ, ELVET] {
            pad.proba.app.global::<SzovegCsempe>().set_elerheto(true);
            pad.proba.app.invoke_szerkeszto_esemeny("text".into(), 0.0);
            pad.proba.varj("a szöveg panel", |proba| {
                proba.app.get_szerkeszto_allapot().aktiv_eszkoz == "text"
            })?;
            // hely van, szöveg nincs
            pad.kattint(KEP_KOZEP);
            pad.proba.varj("a felirat helye", |proba| {
                proba.app.global::<SzovegAllapot>().get_van_hely()
            })?;
            kerdesre(&mut pad, gomb)?;
            egy_kepre(&mut pad)?;
        }
        Ok(())
    })
}

#[test]
fn lelet_1_4_a_vorosszem_alkalmazasa_es_elvetese_is_lezar_955() -> Result<(), String> {
    Keptar::uj("955l-vorosszem")?.futtat(|mut pad| {
        if let Some(munkas) = &pad.proba.kezelo.szerkeszto_munkas {
            munkas.modell_beallitasa(pad.album.join("nincs-ilyen-modell.onnx"));
        }
        let megnyit = |pad: &mut Pad| {
            pad.proba
                .app
                .invoke_szerkeszto_esemeny("redeye-enter".into(), 0.0);
            pad.proba.varj("a vörösszem panel", |proba| {
                proba.app.get_szerkeszto_allapot().aktiv_eszkoz == "redeye"
            })
        };
        let regiok = |proba: &mut Proba| {
            proba
                .app
                .global::<VorosszemAllapot>()
                .get_regiok()
                .row_count()
        };
        megnyit(&mut pad)?;
        pad.proba.huz(500.0, 250.0, 560.0, 300.0);
        pad.proba
            .varj("a kézi régió", move |proba| regiok(proba) == 1)?;
        kerdesre(&mut pad, ALKALMAZ)?;
        let mentve = pad.varj_mentesre("kep-0.jpg", |sorok| {
            sorok.iter().any(|sor| sor.contains("redeye"))
        })?;

        egy_kepre(&mut pad)?;
        megnyit(&mut pad)?;
        pad.proba
            .varj("a mentett régió", move |proba| regiok(proba) == 1)?;
        kerdesre(&mut pad, ELVET)?;
        assert_eq!(pad.mentett("kep-0.jpg"), mentve);
        Ok(())
    })
}

#[test]
fn lelet_1_5_elavult_aa_munkamenet_nem_el_tovabb_955() -> Result<(), String> {
    Keptar::uj("955l-elavult")?.futtat(|mut pad| {
        pad.kattint(AA);
        pad.varj_allasra(2, false, 0)?;
        // nyitott, módosult vágás: A/B-be lépve a kérdés idején a mód még A/A
        pad.vagast_huz((350.0, 220.0), (560.0, 400.0))?;
        pad.kattint(AB);
        assert_eq!(pad.ketkep().get_kerdes(), 1);
        pad.proba.varj("egy ütem", |_| true)?;
        pad.kattint(ALKALMAZ);
        pad.varj_allasra(1, false, 0)?;
        let vagott = pad.varj_mentesre("kep-0.jpg", |sorok| {
            sorok.iter().any(|sor| sor.starts_with("crop="))
        })?;
        egy_kepre(&mut pad)?;
        pad.kattint(AA);
        pad.varj_allasra(2, false, 0)?;
        pad.kattint(JOBB_KEP);
        pad.varj_allasra(2, true, 0)?;
        assert!(
            pad.proba.kezelo.szerkeszto.borrow().crop().is_some(),
            "a jobb fél nem a régi, vágatlan lánc"
        );
        pad.kattint(EGY);
        assert_eq!(pad.ketkep().get_kerdes(), 0, "a két fél egyforma");
        pad.varj_allasra(0, true, 0)?;
        assert_eq!(pad.mentett("kep-0.jpg"), vagott);
        Ok(())
    })
}

#[test]
fn lelet_q3_ujratoltes_kozben_sem_veszhet_el_a_memorias_fel_955() -> Result<(), String> {
    Keptar::uj("955l-ujratoltes")?.futtat(|mut pad| {
        let (bal, _) = pad.aa_utkozes()?;
        pad.kattint(KOVETKEZO);
        assert_eq!(pad.ketkep().get_kerdes(), 3);
        // a szerkesztő épp újratölt, amikor a válasz megérkezik
        pad.proba.kezelo.szerkeszto.borrow_mut().betoltes_kezdese(0);
        pad.kattint(AA_BAL);
        pad.varj_mentesre("kep-0.jpg", |sorok| sorok == bal.as_slice())?;
        Ok(())
    })
}

#[test]
fn lelet_q3_ujratoltes_kozben_is_kerdez_ket_modositott_felnel_955() -> Result<(), String> {
    Keptar::uj("955l-ujratoltes-kerdes")?.futtat(|mut pad| {
        let (_, jobb) = pad.aa_utkozes()?;
        pad.proba.kezelo.szerkeszto.borrow_mut().betoltes_kezdese(0);
        pad.kattint(KOVETKEZO);
        assert_eq!(pad.ketkep().get_kerdes(), 3);
        assert_eq!(pad.mentett("kep-0.jpg"), jobb);
        Ok(())
    })
}

#[test]
fn lelet_1_6_a_program_bezarasa_is_kerdez_955() -> Result<(), String> {
    Keptar::uj("955l-bezaras")?.futtat(|mut pad| {
        let (bal, _) = pad.aa_utkozes()?;
        let zarasok = Rc::new(Cell::new(0usize));
        let (gyenge, szamlalo) = (pad.proba.app.as_weak(), Rc::clone(&zarasok));
        pad.proba.app.window().on_close_requested(move || {
            crate::felulet::importalas_felulet::bezarasi_keres(&gyenge, || {
                szamlalo.set(szamlalo.get() + 1);
            });
            // a próba ablaka nyitva marad; a kilépést a számláló mutatja
            slint::CloseRequestResponse::KeepWindowShown
        });
        let szamlalo = Rc::clone(&zarasok);
        crate::menusor_felulet::bekot_kilepessel(&pad.proba.app, move || {
            szamlalo.set(szamlalo.get() + 1);
        });

        pad.proba.ablak.dispatch_event(WindowEvent::CloseRequested);
        assert_eq!((pad.ketkep().get_kerdes(), zarasok.get()), (3, 0));
        pad.kattint(AA_MEGSE);
        assert_eq!((pad.ketkep().get_kerdes(), zarasok.get()), (0, 0));

        // az ablak X gombja: a válasz után a bezárás folytatódik
        pad.proba.ablak.dispatch_event(WindowEvent::CloseRequested);
        assert_eq!((pad.ketkep().get_kerdes(), zarasok.get()), (3, 0));
        pad.kattint(AA_BAL);
        // a bezárás a memóriás fél sikeres kiírása után folytatódik
        let szamlalo = Rc::clone(&zarasok);
        pad.proba
            .varj("a bezárás folytatása", move |_| szamlalo.get() == 1)?;
        pad.varj_mentesre("kep-0.jpg", |sorok| sorok == bal.as_slice())?;

        // a menü Kilépés tétele is kérdez, a válasz után lép ki
        pad.vag(0.2, 0.7)?;
        let jobb = pad.varj_mentesre("kep-0.jpg", |sorok| sorok != bal.as_slice())?;
        pad.kattint(BAL_KEP);
        pad.varj_allasra(2, false, 0)?;
        pad.varj_mentesre("kep-0.jpg", |sorok| sorok == bal.as_slice())?;
        pad.vag(0.35, 0.95)?;
        pad.varj_mentesre("kep-0.jpg", |sorok| {
            sorok != bal.as_slice() && sorok != jobb.as_slice()
        })?;
        pad.proba
            .app
            .global::<MenuAllapot>()
            .invoke_valaszt("menuFileExit".into());
        assert_eq!((pad.ketkep().get_kerdes(), zarasok.get()), (3, 1));
        pad.kattint(AA_JOBB);
        let szamlalo = Rc::clone(&zarasok);
        pad.proba
            .varj("a kilépés folytatása", move |_| szamlalo.get() == 2)?;
        pad.varj_mentesre("kep-0.jpg", |sorok| sorok == jobb.as_slice())?;

        // eltérés nélkül az ablak bezárása nem kérdez
        pad.proba.ablak.dispatch_event(WindowEvent::CloseRequested);
        assert_eq!((pad.ketkep().get_kerdes(), zarasok.get()), (0, 3));
        Ok(())
    })
}

#[test]
fn lelet_q2_atsorszamozas_utan_a_kert_kep_nyilik_955() -> Result<(), String> {
    Keptar::uj("955l-sorszam")?.futtat(|mut pad| {
        let (bal, _) = pad.aa_utkozes()?;
        pad.kattint(KOVETKEZO);
        assert_eq!(pad.ketkep().get_kerdes(), 3);

        // a kérdés alatt a háttérben egy kép kerül a sor elejére
        let uj = pad.album.join("0-uj.jpg");
        std::fs::copy(pad.album.join("kep-4.jpg"), &uj).map_err(|hiba| hiba.to_string())?;
        let mut utak = vec![uj.clone()];
        utak.extend((0..5).map(|sorszam| pad.album.join(format!("kep-{sorszam}.jpg"))));
        let fotok = utak
            .into_iter()
            .map(|ut| {
                let meret = std::fs::metadata(&ut)
                    .map_err(|hiba| hiba.to_string())?
                    .len();
                Ok(Foto {
                    ut,
                    meret,
                    mtime_ns: 0,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        let mappa = Mappa {
            ut: pad.album.clone(),
            nev: "album".to_owned(),
            fotok,
        };
        let valtozasok = pr_scan::Valtozasok {
            uj_kepek: vec![uj],
            ..Default::default()
        };
        pad.proba
            .kezelo
            .valtozasok_erkeztek(&pad.proba.app, valtozasok, vec![mappa]);
        pad.proba.varj("az átsorszámozott kép", |proba| {
            proba.kezelo.allapot.borrow().nezett == Some(1)
                && proba.app.get_szerkeszto_allapot().szerkesztheto
        })?;
        pad.kattint(AA_BAL);
        pad.proba
            .varj("a kért kép", |proba| nezett_nev(proba) == "kep-1.jpg")?;
        pad.varj_mentesre("kep-0.jpg", |sorok| sorok == bal.as_slice())?;
        Ok(())
    })
}

#[test]
fn lelet_1_7_a_jobb_oldali_lapozas_rogziti_a_jobb_kepet_955() -> Result<(), String> {
    Keptar::uj("955l-rogzites")?.futtat(|mut pad| {
        pad.kattint(AB);
        pad.varj_allasra(1, false, 0)?;
        pad.kattint(JOBB_KEP);
        pad.varj_allasra(1, true, 1)?;
        pad.billentyu(Key::RightArrow);
        pad.varj_allasra(1, true, 2)?;
        pad.billentyu(Key::LeftArrow);
        pad.varj_allasra(1, true, 1)?;
        pad.kattint(BAL_KEP);
        pad.varj_allasra(1, false, 0)?;
        pad.billentyu(Key::RightArrow);
        pad.varj_allasra(1, false, 1)?;
        pad.kattint(JOBB_KEP);
        pad.varj_allasra(1, true, 1)
    })
}

/// A kétképes A/A nézet egyik felének képterülete; `bal` a terület bal széle.
fn fel_kepe(kep: &image::RgbImage, bal: u32) -> image::RgbImage {
    image::imageops::crop_imm(kep, bal, 192, 338, 250).to_image()
}

fn feher_pontok(kep: &image::RgbImage) -> usize {
    kep.pixels()
        .filter(|pont| pont.0.iter().all(|&csatorna| csatorna > 200))
        .count()
}

fn varj_egyforma_felekre(pad: &mut Pad) -> Result<(), String> {
    pad.proba.varj("a felirat mindkét félen", |proba| {
        let kep = proba.rajzol();
        let (bal, jobb) = (fel_kepe(&kep, 296), fel_kepe(&kep, 646));
        feher_pontok(&bal) > 300
            && kepek_osszevetese(&bal, &jobb, 64)
                .is_ok_and(|elteres| elteres.eltero_arany() <= 0.01)
    })
}

#[test]
fn lelet_1_8_a_nem_kijelolt_felen_is_latszik_a_mentett_felirat_955() -> Result<(), String> {
    let keptar = Keptar::uj("955l-felirat")?;
    let mut blokk = SzovegBlokk::uj("FELIRAT".to_owned(), 0.2, 0.4);
    blokk.betutipus = "Open Sans".to_owned();
    blokk.meret = 60.0 / 360.0;
    let sorok = format!("text={}\r\ntextactive=1", sorosit(&[blokk]));
    ini_sorok_beszur(&keptar.album, "kep-0.jpg", &sorok)?;
    keptar.futtat(|mut pad| {
        pad.kattint(AA);
        pad.varj_allasra(2, false, 0)?;
        varj_egyforma_felekre(&mut pad)?;
        pad.kattint(JOBB_KEP);
        pad.varj_allasra(2, true, 0)?;
        varj_egyforma_felekre(&mut pad)
    })
}

fn masik_all(proba: &mut Proba) -> bool {
    let meret = proba.app.global::<KetkepAllapot>().get_masik_kep().size();
    meret.width > 0 && meret.height > meret.width
}

#[test]
fn lelet_1_9_a_nem_kijelolt_fel_koveti_a_forgatast_955() -> Result<(), String> {
    Keptar::uj("955l-forgatas")?.futtat(|mut pad| {
        pad.kattint(AB);
        pad.varj_allasra(1, false, 0)?;
        assert!(!masik_all(&mut pad.proba), "a jobb kép fekvő");
        // külső program forgatja a jobb képet
        ini_sorok_beszur(&pad.album, "kep-1.jpg", "rotate=rotate(1)")?;
        pad.proba.varj("a jobb kép elfordul", masik_all)?;

        egy_kepre(&mut pad)?;
        pad.kattint(AA);
        pad.varj_allasra(2, false, 0)?;
        assert!(!masik_all(&mut pad.proba));
        // a kijelölt fél forgatása (Kép menü) a másik felet is forgatja: egy fájl
        let gyorstar = pad.album.parent().and_then(Path::parent);
        let gyorstar = gyorstar.ok_or("nincs gyorstár mappa")?.join("gyorstar");
        let _orzo = crate::felulet::csoportos_szerkesztes_felulet::bekot_kezelo(
            &pad.proba.app,
            &pad.proba.kezelo,
            &gyorstar,
        );
        pad.proba
            .app
            .global::<MenuAllapot>()
            .invoke_csoportos_kerve("menuBatchRotateRight".into());
        pad.proba.varj("a másik fél elfordul", masik_all)
    })
}

#[test]
fn lelet_1_11_bezaras_utan_a_fokusz_es_a_rogzitett_jobb_kep_megmarad_955() -> Result<(), String> {
    Keptar::uj("955l-bezaras-utan")?.futtat(|mut pad| {
        pad.kattint(AB);
        pad.varj_allasra(1, false, 0)?;
        pad.kattint(JOBB_KEP);
        pad.varj_allasra(1, true, 1)?;
        pad.billentyu(Key::RightArrow);
        pad.varj_allasra(1, true, 2)?;
        pad.billentyu(Key::Escape);
        assert!(!pad.proba.app.get_nezo_nyitva());
        assert_eq!(
            pad.proba.kezelo.kijeloles.kijelolt().to_vec(),
            [0],
            "a rácsban a bal kép a kijelölt"
        );
        let cella = crate::elrendezes::cella_kiosztott_szelesseg(722.0, 144.0);
        let _ = pad.proba.rajzol();
        pad.proba.dupla_kattint(272.0 + cella * 3.5, 306.0);
        pad.varj_allasra(1, true, 2)?;
        pad.kattint(BAL_KEP);
        pad.varj_allasra(1, false, 3)
    })
}
