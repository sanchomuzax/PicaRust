//! A #718 másik fotóra váltó próbái: a néző ugyanúgy áll elő, mint a rendes megnyitáskor, és a
//! lista végén törölt horgony sorszáma megmarad.

use std::path::Path;
use std::time::Duration;

use slint::platform::WindowEvent;
use slint::SharedString;

use super::hatter::{kep_torlodik, nezett_ut, uj_kep_erkezik, varj_nagy_kepre};
use super::*;
use crate::KepalairasAllapot;

fn mezo(pad: &FelsosavProba) -> String {
    pad.proba
        .app
        .global::<KepalairasAllapot>()
        .get_szoveg()
        .into()
}

/// A kép saját szakasza a mappa `.picasa.ini` fájljában; üres, ha nincs ilyen.
fn ini_szakasz(foto: &Path) -> String {
    let nev = foto.file_name().map(|n| n.to_string_lossy().into_owned());
    let fejlec = format!("[{}]", nev.unwrap_or_default());
    let ini = std::fs::read_to_string(foto.with_file_name(".picasa.ini")).unwrap_or_default();
    ini.split_once(&fejlec)
        .and_then(|(_, tobbi)| tobbi.split("\n[").next())
        .unwrap_or_default()
        .to_owned()
}

#[test]
fn masik_fotora_valtaskor_a_kepalairas_az_uj_kepe() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("718-valtas-kepalairas")?;
        pad.proba
            .ablak
            .set_size(slint::PhysicalSize::new(1000, 680));
        let _ = pad.proba.rajzol();
        let adatok = [(2, "a rejtett kép felirata"), (3, "a középső kép felirata")]
            .into_iter()
            .map(|(id, felirat)| {
                let adat = pr_index::AllapotAdat {
                    felirat: Some(felirat.to_owned()),
                    ..pr_index::AllapotAdat::default()
                };
                (pad.fotok[id].ut.clone().into_os_string(), adat)
            })
            .collect();
        pad.proba
            .kezelo
            .allapot
            .borrow_mut()
            .felirat_adatok_beallit(adatok);
        rejtve_es_latszik(&mut pad, &[2]);
        let menu = Menu::bekot(&pad);
        pad.kovetkezo(1)?;
        pad.kovetkezo(2)?;
        varj_szerkesztot(&mut pad)?;
        menu.rejtett_kepek(&mut pad)?;
        pad.proba.varj("a sáv közepére a 3. kép lép", |proba| {
            let cella = proba.app.get_nezo_filmszalag().row_data(3);
            cella.is_some_and(|c| c.id == 3)
        })?;
        assert_eq!(pad.proba.kezelo.allapot.borrow().nezett, Some(2));
        assert_eq!(
            mezo(&pad),
            "a középső kép felirata",
            "a mező a sáv közepén álló képé, a nagy kép a régi marad",
        );

        menu.rejtett_kepek(&mut pad)?;
        pad.proba.varj("a nagy kép a 3. kép", |proba| {
            proba.kezelo.allapot.borrow().nezett == Some(3)
                && proba.app.get_szerkeszto_allapot().szerkesztheto
        })?;
        assert_eq!(
            mezo(&pad),
            "a középső kép felirata",
            "a mező az új kép feliratát mutatja",
        );

        // amit beleírnak, az új képé lesz, a rejtett képé változatlan marad
        let rejtett = pad.fotok[2].ut.clone();
        let uj = pad.fotok[3].ut.clone();
        let rejtett_bajtok = std::fs::read(&rejtett).map_err(|hiba| hiba.to_string())?;
        let rejtett_szakasz = ini_szakasz(&rejtett);
        pad.proba.kattint(960.0, 564.0);
        let text = SharedString::from("!");
        let ablak = pad.proba.app.window();
        ablak.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        ablak.dispatch_event(WindowEvent::KeyReleased { text });
        pad.idofuttatas(Duration::from_millis(100));
        pad.proba.kattint(640.0, 300.0);
        pad.proba.varj("a felirat az új képbe kerül", |_| {
            let felirat = std::fs::read(&uj)
                .ok()
                .and_then(|bajtok| pr_index::iptc::olvas(&bajtok).felirat);
            felirat.as_deref() == Some("a középső kép felirata!")
                && ini_szakasz(&uj).contains("backuphash=")
        })?;
        assert_eq!(
            std::fs::read(&rejtett).map_err(|hiba| hiba.to_string())?,
            rejtett_bajtok,
            "a rejtett kép fájlja változatlan",
        );
        assert_eq!(ini_szakasz(&rejtett), rejtett_szakasz);
        Ok(())
    })
}

#[test]
fn rejtett_kozepso_kep_elrejtese_utan_a_picasapyval_azonos_celra_menti_feliratot(
) -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("718-rejtett-felirat-cel")?;
        let adatok = [(2, "rejtett felirat"), (3, "lathato helyettesito")]
            .into_iter()
            .map(|(id, felirat)| {
                let adat = pr_index::AllapotAdat {
                    felirat: Some(felirat.to_owned()),
                    ..pr_index::AllapotAdat::default()
                };
                (pad.fotok[id].ut.clone().into_os_string(), adat)
            })
            .collect();
        pad.proba
            .kezelo
            .allapot
            .borrow_mut()
            .felirat_adatok_beallit(adatok);
        rejtve_es_latszik(&mut pad, &[2]);
        let menu = Menu::bekot(&pad);
        pad.kovetkezo(1)?;
        pad.kovetkezo(2)?;
        varj_szerkesztot(&mut pad)?;

        let rejtett = pad.fotok[2].ut.clone();
        let helyettesito = pad.fotok[3].ut.clone();
        let rejtett_bajtok = std::fs::read(&rejtett).map_err(|hiba| hiba.to_string())?;
        let rejtett_szakasz = ini_szakasz(&rejtett);
        menu.rejtett_kepek(&mut pad)?;
        pad.proba.varj(
            "a sáv közepére a következő látható kép lép",
            |proba| {
                let cella = proba.app.get_nezo_filmszalag().row_data(3);
                cella.is_some_and(|c| c.id == 3)
            },
        )?;
        assert_eq!(
            pad.proba.kezelo.allapot.borrow().nezett,
            Some(2),
            "a nagy kép a régi marad",
        );
        assert_eq!(mezo(&pad), "lathato helyettesito");

        pad.proba.kattint(960.0, 564.0);
        let text = SharedString::from("!");
        let ablak = pad.proba.app.window();
        ablak.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        ablak.dispatch_event(WindowEvent::KeyReleased { text });
        pad.idofuttatas(Duration::from_millis(100));
        pad.proba.kattint(640.0, 300.0);
        pad.proba.varj(
            "a felirat a látható helyettesítő képre mentődik",
            |_| {
                std::fs::read(&helyettesito)
                    .ok()
                    .and_then(|bajtok| pr_index::iptc::olvas(&bajtok).felirat)
                    .as_deref()
                    == Some("lathato helyettesito!")
            },
        )?;
        assert_eq!(
            std::fs::read(&rejtett).map_err(|hiba| hiba.to_string())?,
            rejtett_bajtok,
            "a rejtett nézett kép bájtjai változatlanok"
        );
        assert_eq!(ini_szakasz(&rejtett), rejtett_szakasz);
        Ok(())
    })
}

/// A törölt kép helyére másik lép: a félbehagyott felirat nem hagy árva szakaszt az ini-ben, amelyet
/// egy később érkező, azonos nevű kép megörökölne.
#[test]
fn a_torolt_kep_felbehagyott_felirata_nem_kerul_lemezre() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("718-torolt-arva-felirat")?;
        pad.kovetkezo(1)?;
        pad.proba.kattint(960.0, 564.0);
        let text = SharedString::from("arva");
        let ablak = pad.proba.app.window();
        ablak.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        ablak.dispatch_event(WindowEvent::KeyReleased { text });
        assert_eq!(mezo(&pad), "arva");
        let torolt = pad.fotok[1].ut.clone();
        kep_torlodik(&mut pad, &torolt)?;
        assert_eq!(nezett_ut(&pad.proba).as_ref(), Some(&pad.fotok[2].ut));
        assert_eq!(mezo(&pad), "", "a mező már a következő képé");
        pad.idofuttatas(Duration::from_millis(300));
        let ini = std::fs::read_to_string(torolt.with_file_name(".picasa.ini")).unwrap_or_default();
        assert!(!ini.contains("arva"), "árva felirat maradt: {ini}");
        Ok(())
    })
}

/// Ha a nézett kép csak a nézetből kerül ki (például egy album változásakor), a félbehagyott
/// képaláírása nem vész el.
#[test]
fn a_nezetbol_kikerulo_kep_felbehagyott_felirata_lemezre_megy() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("718-nezetbol-kikerul")?;
        for lepes in 1..=4 {
            pad.kovetkezo(lepes)?;
        }
        let ut = pad.fotok[4].ut.clone();
        pad.proba.kattint(960.0, 564.0);
        let text = SharedString::from("piszkozat");
        let ablak = pad.proba.app.window();
        ablak.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        ablak.dispatch_event(WindowEvent::KeyReleased { text });
        assert_eq!(mezo(&pad), "piszkozat");

        let mut mappak = pad.proba.kezelo.allapot.borrow().konyvtar_pillanatkep();
        mappak[0].fotok.retain(|foto| foto.ut != ut);
        pad.proba.kezelo.valtozasok_erkeztek(
            &pad.proba.app,
            pr_scan::Valtozasok::default(),
            mappak,
        );
        pad.proba.varj("a félbehagyott felirat lemezre kerül", |_| {
            let bajtok = std::fs::read(&ut).ok();
            let felirat = bajtok.and_then(|b| pr_index::iptc::olvas(&b).felirat);
            felirat.as_deref() == Some("piszkozat")
        })
    })
}

/// Szűretlen rácsban is: a sorszámon nem áll másik kép, ezért a törölt kép látszik tovább, és a
/// később érkező sem nyílik meg magától.
#[test]
fn szuretlen_racsban_az_utolso_kep_torlese_utan_a_nagy_kep_marad() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("718-szuretlen-utolso")?;
        for lepes in 1..=4 {
            pad.kovetkezo(lepes)?;
        }
        varj_szerkesztot(&mut pad)?;
        let cim = pad.proba.app.get_nezo_cim();
        let nagy = nagy_kep_resz(&mut pad);
        let torolt = pad.fotok[4].ut.clone();
        kep_torlodik(&mut pad, &torolt)?;
        assert_eq!(pad.proba.app.get_nezo_cim(), cim);
        assert_eq!(nagy_kep_resz(&mut pad), nagy);
        uj_kep_erkezik(&mut pad, "kep-9.jpg", false)?;
        assert_eq!(nezett_ut(&pad.proba), None);
        assert_eq!(pad.proba.app.get_nezo_cim(), cim);
        assert_eq!(nagy_kep_resz(&mut pad), nagy);
        Ok(())
    })
}

#[test]
fn az_utolso_latszo_kep_kulso_torlese_utan_a_nagy_kep_marad() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("718-utolso-torlese")?;
        rejtve_es_latszik(&mut pad, &[1, 2]);
        let menu = Menu::bekot(&pad);
        menu.rejtett_kepek(&mut pad)?;
        pad.kovetkezo(3)?;
        pad.kovetkezo(4)?;
        varj_szerkesztot(&mut pad)?;
        let cim = pad.proba.app.get_nezo_cim();
        let nagy = nagy_kep_resz(&mut pad);

        let torolt = pad.fotok[4].ut.clone();
        kep_torlodik(&mut pad, &torolt)?;
        assert_eq!(nezett_ut(&pad.proba), None);
        assert_eq!(pad.proba.app.get_nezo_cim(), cim);
        assert_eq!(
            nagy_kep_resz(&mut pad),
            nagy,
            "a sorszámon nem áll másik kép: a PicasaPy a töröltet mutatja tovább"
        );
        Ok(())
    })
}

#[test]
fn torolt_nezett_kep_fuggo_felirata_nem_ad_hibasavot() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("718-torolt-fuggo-felirat")?;
        pad.kovetkezo(1)?;
        rejtve_es_latszik(&mut pad, &[0, 2, 3, 4]);
        let menu = Menu::bekot(&pad);
        menu.rejtett_kepek(&mut pad)?;
        assert_eq!(pad.proba.kezelo.allapot.borrow().nezett, Some(1));
        varj_szerkesztot(&mut pad)?;
        assert_eq!(mezo(&pad), "");
        let nagy = nagy_kep_resz(&mut pad);

        pad.proba.kattint(960.0, 564.0);
        let text = SharedString::from("torolt-piszkozat");
        let ablak = pad.proba.app.window();
        ablak.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        ablak.dispatch_event(WindowEvent::KeyReleased { text });
        assert_eq!(mezo(&pad), "torolt-piszkozat");

        let torolt = pad.fotok[1].ut.clone();
        kep_torlodik(&mut pad, &torolt)?;
        assert_eq!(nezett_ut(&pad.proba), None);
        assert_eq!(mezo(&pad), "");
        assert_eq!(
            nagy_kep_resz(&mut pad),
            nagy,
            "a PicasaPy megtartja a törölt kép nagy képét"
        );

        uj_kep_erkezik(&mut pad, "kep-9.jpg", false)?;
        assert_eq!(
            nezett_ut(&pad.proba),
            None,
            "az új kép nem nyílik meg magától"
        );
        assert_eq!(
            nagy_kep_resz(&mut pad),
            nagy,
            "a PicasaPy nem vált át az üres sáv végére érkező képre",
        );
        // a lap szerint még ütemezett teendők is lefutnak
        pad.idofuttatas(Duration::from_millis(300));
        assert_eq!(
            pad.proba
                .app
                .global::<crate::HibasavAllapot>()
                .get_szoveg()
                .as_str(),
            "",
            "a törölt képen maradt piszkozat nem jelez mentési hibát",
        );
        Ok(())
    })
}

#[test]
fn masik_kepre_valtaskor_a_video_jelzo_friss() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("718-valtas-video")?;
        // a 2-es kép helyén videó áll
        let kep = pad.fotok[2].ut.clone();
        let video = kep.with_extension("mp4");
        std::fs::write(&video, b"nem valodi video").map_err(|hiba| hiba.to_string())?;
        std::fs::remove_file(&kep).map_err(|hiba| hiba.to_string())?;
        let mut mappak = pad.proba.kezelo.allapot.borrow().konyvtar_pillanatkep();
        mappak[0].fotok[2] = Foto {
            ut: video.clone(),
            meret: 16,
            mtime_ns: 0,
        };
        pad.proba.kezelo.valtozasok_erkeztek(
            &pad.proba.app,
            pr_scan::Valtozasok {
                uj_kepek: vec![video.clone()],
                megszunt_kepek: vec![kep],
                ..Default::default()
            },
            mappak,
        );
        pad.kovetkezo(1)?;
        assert!(!pad.proba.app.get_nezo_aktualis_video());

        let nezett = pad.fotok[1].ut.clone();
        kep_torlodik(&mut pad, &nezett)?;
        assert_eq!(nezett_ut(&pad.proba), Some(video.clone()));
        assert!(
            pad.proba.app.get_nezo_aktualis_video(),
            "képről videóra váltva a jelző igaz",
        );
        kep_torlodik(&mut pad, &video)?;
        assert!(
            !pad.proba.app.get_nezo_aktualis_video(),
            "videóról képre váltva a jelző hamis",
        );
        Ok(())
    })
}

/// A Vágás eszköz a PicasaPy szerint nyitva marad az új képen, a félbehagyott kijelölés nem.
#[test]
fn masik_kepre_valtaskor_a_felbehagyott_vagas_nem_marad() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("718-valtas-vagas")?;
        pad.kovetkezo(1)?;
        varj_szerkesztot(&mut pad)?;
        pad.proba
            .app
            .invoke_szerkeszto_esemeny("crop-enter".into(), 0.0);
        pad.proba.varj("a Vágás megnyílik", |proba| {
            proba.app.get_szerkeszto_allapot().aktiv_eszkoz.as_str() == "crop"
        })?;
        {
            let vagas = pad.proba.app.global::<crate::VagasAllapot>();
            vagas.set_sel_bal(0.2);
            vagas.set_sel_felso(0.2);
            vagas.set_sel_szel(0.5);
            vagas.set_sel_mag(0.5);
            vagas.set_sel_van(true);
        }
        let nezett = pad.fotok[1].ut.clone();
        let kovetkezo = pad.fotok[2].ut.clone();
        kep_torlodik(&mut pad, &nezett)?;
        assert_eq!(nezett_ut(&pad.proba), Some(kovetkezo));
        assert!(
            !pad.proba.app.global::<crate::VagasAllapot>().get_sel_van(),
            "a régi kép kijelölése nem marad az új képen",
        );
        Ok(())
    })
}

/// Futó PicasaPy-ban mérve: a lista végén törölt horgony után a sorszám megmarad, a sáv üres,
/// és a később oda kerülő kép lép bele; a nagy kép közben nem vált.
#[test]
fn az_utolso_helyen_torolt_horgony_sorszama_megmarad() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("718-utolso-horgony")?;
        rejtve_es_latszik(&mut pad, &[3]);
        let menu = Menu::bekot(&pad);
        for id in 1..=3 {
            pad.kovetkezo(id)?;
        }
        varj_szerkesztot(&mut pad)?;
        menu.rejtett_kepek(&mut pad)?;
        pad.proba
            .varj("a sáv közepére az utolsó kép lép", |proba| {
                let cella = proba.app.get_nezo_filmszalag().row_data(3);
                cella.is_some_and(|c| c.id == 4)
            })?;
        let nagy = nagy_kep_resz(&mut pad);
        let elso = pad.fotok[0].ut.clone();
        let harmadik = pad.fotok[2].ut.clone();
        let rejtett = pad.fotok[3].ut.clone();
        let utolso = pad.fotok[4].ut.clone();

        kep_torlodik(&mut pad, &utolso)?;
        pad.idofuttatas(Duration::from_millis(200));
        assert!(
            pad.cella_idk().iter().all(|&id| id < 0),
            "a sáv üres, mint a PicasaPy-ban",
        );
        assert_eq!(nezett_ut(&pad.proba), Some(rejtett.clone()));
        assert_eq!(nagy_kep_resz(&mut pad), nagy);

        uj_kep_erkezik(&mut pad, "kep-9.jpg", false)?;
        assert_eq!(pad.cella_idk()[3], 4, "az új kép a megőrzött sorszámra lép",);
        assert_eq!(nezett_ut(&pad.proba), Some(rejtett));
        assert_eq!(nagy_kep_resz(&mut pad), nagy);

        // innen a horgony szabálya él: az előtte törölt kép eltolja a sorszámot
        let uj = utolso.with_file_name("kep-9.jpg");
        kep_torlodik(&mut pad, &elso)?;
        assert_eq!(nezett_ut(&pad.proba), Some(uj.clone()));
        varj_nagy_kepre(&mut pad, &uj)?;
        pad.proba.kattint(513.0, 52.0);
        pad.proba.varj("az előző nyíl a 2-es képre lép", |proba| {
            nezett_ut(proba).as_deref() == Some(harmadik.as_path())
        })
    })
}
