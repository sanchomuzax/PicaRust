//! A #922 próbái: háttérből jövő képváltásnál a Retusálás, a döntés és a Szöveg
//! nyitva marad az új képen, a félbehagyott állapot elvész; az átnevezett kép
//! és videó adatai megmaradnak.

use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::Duration;

use slint::platform::Key;

use super::hatter::{kep_torlodik, nezett_ut};
use super::parancs_718::{atnevezes_a_parbeszedben, atnevezes_erkezik, gepel};
use super::*;
use crate::{KepalairasAllapot, SzovegAllapot, VagasAllapot};

fn csempe_kattint(pad: &mut FelsosavProba, eszkoz: &str) -> Result<(), String> {
    let menumagassag = pad.proba.app.global::<crate::MenuAllapot>().get_magassag();
    let (x, y) = match eszkoz {
        "tilt" => (140.0, menumagassag + 46.0 + 45.0 + 32.0),
        "retouch" => (59.0, menumagassag + 46.0 + 45.0 + 128.0 + 32.0),
        "text" => (140.0, menumagassag + 46.0 + 45.0 + 128.0 + 32.0),
        _ => return Err(format!("ismeretlen próbabeli eszköz: {eszkoz}")),
    };
    pad.proba.kattint(x, y);
    pad.proba
        .varj(&format!("a {eszkoz} eszköz megnyílik"), |proba| {
            proba.app.get_szerkeszto_allapot().aktiv_eszkoz == eszkoz
        })
}

fn festett_doboz(pad: &FelsosavProba) -> (f32, f32, f32, f32) {
    let kep = pad.proba.app.get_nezo_kep();
    let sz = kep.size();
    let kw = (sz.width.max(1)) as f32;
    let kh = (sz.height.max(1)) as f32;
    let meret = pad
        .proba
        .ablak
        .size()
        .to_logical(pad.proba.ablak.scale_factor());
    let menu_mag = pad.proba.app.global::<crate::MenuAllapot>().get_magassag();
    let cw = (meret.width - 280.0 - 28.0).max(1.0);
    let ch = (meret.height - menu_mag - 46.0 - 105.0 - 44.0).max(1.0);
    let skala = (cw / kw).min(ch / kh);
    let fw = (kw * skala).round();
    let fh = (kh * skala).round();
    let fx = 294.0 + (cw - fw) / 2.0;
    let fy = menu_mag + 60.0 + (ch - fh) / 2.0;
    (fx, fy, fw, fh)
}

fn tilt_csuszka_huz(pad: &mut FelsosavProba) -> Result<(), String> {
    let (fx, fy, fw, fh) = festett_doboz(pad);
    let sav_x = fx + (fw - 447.0) / 2.0;
    let sav_y = fy + fh - 38.0;
    let pozitiv_x = sav_x + 7.0 + 253.0 * 0.8;
    pad.proba
        .huz(sav_x + 133.5, sav_y + 14.0, pozitiv_x, sav_y + 14.0);
    pad.proba.varj("a döntés csúszka elmozdul", |proba| {
        proba.app.global::<VagasAllapot>().get_tilt_ertek() > 0.5
    })
}

fn kereses_valtas(pad: &mut FelsosavProba, tartsd: &[usize]) {
    let talalat: HashSet<PathBuf> = tartsd.iter().map(|&i| pad.fotok[i].ut.clone()).collect();
    pad.proba
        .kezelo
        .keresesi_valasz(&pad.proba.app, 0, Ok(Some(talalat)));
}

#[test]
fn hatterbol_jovo_kepvaltaskor_a_retus_nyitva_marad_es_a_cel_elvesz() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("922-hatter-retouch")?;
        let menu = Menu::bekot(&pad);
        csempe_kattint(&mut pad, "retouch")?;
        pad.proba.kattint(600.0, 300.0);
        pad.proba.varj("retus célpont kijelölve", |proba| {
            proba.app.get_szerkeszto_allapot().retouch_cel_van
        })?;

        // 1. Külső törlés: a 0. kép eltűnik, az 1. lép a helyére.
        let torolt = pad.fotok[0].ut.clone();
        kep_torlodik(&mut pad, &torolt)?;
        assert_eq!(nezett_ut(&pad.proba), Some(pad.fotok[1].ut.clone()));
        assert_eq!(
            pad.proba.app.get_szerkeszto_allapot().aktiv_eszkoz.as_str(),
            "retouch",
            "törléskor a Retusálás nyitva marad, mint lapozáskor",
        );
        assert!(
            !pad.proba.app.get_szerkeszto_allapot().retouch_cel_van,
            "a félbehagyott retus-cél elvész",
        );
        varj_szerkesztot(&mut pad)?;
        assert_eq!(
            pad.proba.app.get_szerkeszto_allapot().aktiv_eszkoz.as_str(),
            "retouch",
        );

        // 2. Rejtett képek kapcsolása: félbehagyott folt + függő cél elvész.
        pad.proba.kattint(600.0, 300.0);
        pad.proba.kattint(500.0, 300.0);
        pad.proba.kattint(620.0, 320.0);
        pad.proba.varj("lerakott folt és új cél", |proba| {
            let a = proba.app.get_szerkeszto_allapot();
            a.retouch_alkalmazhato && a.retouch_cel_van
        })?;
        rejtve_es_latszik(&mut pad, &[1]);
        menu.rejtett_kepek(&mut pad)?;
        pad.proba.varj("a 2. kép a sáv közepén", |proba| {
            proba
                .app
                .get_nezo_filmszalag()
                .row_data(3)
                .is_some_and(|c| c.id == 1)
        })?;
        menu.rejtett_kepek(&mut pad)?;
        pad.proba
            .varj("visszakapcsoláskor a 2. kép nyílik meg", |proba| {
                nezett_ut(proba).as_deref() == Some(pad.fotok[2].ut.as_path())
            })?;
        assert_eq!(
            pad.proba.app.get_szerkeszto_allapot().aktiv_eszkoz.as_str(),
            "retouch",
            "Rejtett képek váltásánál a Retusálás nyitva marad",
        );
        assert!(!pad.proba.app.get_szerkeszto_allapot().retouch_cel_van);
        assert!(!pad.proba.app.get_szerkeszto_allapot().retouch_alkalmazhato);
        varj_szerkesztot(&mut pad)?;

        // 3. Keresés: a nézett kép kiesik, majd előtte is kiesik egy -> átvált a 3. képre.
        pad.proba.kattint(600.0, 300.0);
        pad.proba.varj("célpont keresés előtt", |proba| {
            proba.app.get_szerkeszto_allapot().retouch_cel_van
        })?;
        kereses_valtas(&mut pad, &[1, 3, 4]);
        kereses_valtas(&mut pad, &[3, 4]);
        assert_eq!(nezett_ut(&pad.proba), Some(pad.fotok[3].ut.clone()));
        assert_eq!(
            pad.proba.app.get_szerkeszto_allapot().aktiv_eszkoz.as_str(),
            "retouch",
            "kereséskor a Retusálás nyitva marad",
        );
        assert!(!pad.proba.app.get_szerkeszto_allapot().retouch_cel_van);
        Ok(())
    })
}

#[test]
fn hatterbol_jovo_kepvaltaskor_a_dontes_nyitva_marad_es_az_uj_kepre_ment() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("922-hatter-tilt")?;
        let menu = Menu::bekot(&pad);
        let ini = pad.fotok[0].ut.with_file_name(".picasa.ini");

        // 1. Külső törlés: a döntés nyitva marad, a csúszka nullázódik.
        csempe_kattint(&mut pad, "tilt")?;
        tilt_csuszka_huz(&mut pad)?;
        let torolt = pad.fotok[0].ut.clone();
        kep_torlodik(&mut pad, &torolt)?;
        assert_eq!(nezett_ut(&pad.proba), Some(pad.fotok[1].ut.clone()));
        assert_eq!(
            pad.proba.app.get_szerkeszto_allapot().aktiv_eszkoz.as_str(),
            "tilt",
            "döntés törléskor nyitva marad az új képen",
        );
        assert_eq!(
            pad.proba.app.global::<VagasAllapot>().get_tilt_ertek(),
            0.0,
            "a döntés csúszkája 0-ra áll vissza",
        );
        assert!(!ini.exists(), "a félbehagyott döntés nem mentődik");
        varj_szerkesztot(&mut pad)?;

        // 2. Rejtett képek kapcsolása: a nyitva maradt döntés csúszkája újra húzható.
        tilt_csuszka_huz(&mut pad)?;
        rejtve_es_latszik(&mut pad, &[1]);
        menu.rejtett_kepek(&mut pad)?;
        pad.proba.varj("a 2. kép a sáv közepén", |proba| {
            proba
                .app
                .get_nezo_filmszalag()
                .row_data(3)
                .is_some_and(|c| c.id == 1)
        })?;
        menu.rejtett_kepek(&mut pad)?;
        pad.proba
            .varj("visszakapcsoláskor a 2. kép nyílik meg", |proba| {
                nezett_ut(proba).as_deref() == Some(pad.fotok[2].ut.as_path())
            })?;
        assert_eq!(
            pad.proba.app.get_szerkeszto_allapot().aktiv_eszkoz.as_str(),
            "tilt",
            "a döntés nyitva marad az új képen",
        );
        assert_eq!(pad.proba.app.global::<VagasAllapot>().get_tilt_ertek(), 0.0);
        varj_szerkesztot(&mut pad)?;

        // 3. Keresés.
        tilt_csuszka_huz(&mut pad)?;
        kereses_valtas(&mut pad, &[1, 3, 4]);
        kereses_valtas(&mut pad, &[3, 4]);
        assert_eq!(nezett_ut(&pad.proba), Some(pad.fotok[3].ut.clone()));
        assert_eq!(
            pad.proba.app.get_szerkeszto_allapot().aktiv_eszkoz.as_str(),
            "tilt",
            "a döntés nyitva marad az új képen",
        );
        assert_eq!(pad.proba.app.global::<VagasAllapot>().get_tilt_ertek(), 0.0);
        varj_szerkesztot(&mut pad)?;

        // 4. A nyitva maradt döntés Alkalmaz gombja az új kép szakaszába ír.
        assert!(!ini.exists(), "a félbehagyott döntések nem mentődnek");
        tilt_csuszka_huz(&mut pad)?;
        let (fx, fy, fw, fh) = festett_doboz(&pad);
        pad.proba
            .kattint(fx + (fw - 447.0) / 2.0 + 318.0, fy + fh - 24.0);
        pad.proba.varj("a döntés mentése", |_| {
            std::fs::read_to_string(&ini).is_ok_and(|s| s.contains("tilt=1,"))
        })?;
        let szoveg = std::fs::read_to_string(&ini).map_err(|h| h.to_string())?;
        let nev = pad.fotok[3].ut.file_name().and_then(|n| n.to_str());
        let szakasz = format!("[{}]", nev.ok_or("a képnek nincs neve")?);
        let (elotte, utana) = szoveg.split_once(&szakasz).ok_or("nincs szakasz")?;
        assert!(
            !elotte.contains("tilt=1,"),
            "más kép szakaszába írt: {szoveg}"
        );
        assert_eq!(utana.matches("tilt=1,").count(), 1, "{szoveg}");
        Ok(())
    })
}

#[test]
fn hatterbol_jovo_kepvaltaskor_a_szoveg_nyitva_marad_es_a_piszkozat_elvesz() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("922-hatter-szoveg")?;
        let menu = Menu::bekot(&pad);
        let ini_fajl = crate::kepernyokep::picasapy_referencia_fajl(
            "picasapy-szoveg-esc-715/lapozas-ini.txt",
        )?;
        let ini_sorok = std::fs::read_to_string(ini_fajl).map_err(|hiba| hiba.to_string())?;
        std::fs::write(
            pad.fotok[2].ut.with_file_name(".picasa.ini"),
            format!("[kep-2.jpg]\n{ini_sorok}"),
        )
        .map_err(|hiba| hiba.to_string())?;

        // 1. Külső törlés: a piszkozat eltűnik, a Szöveg eszköz nyitva marad.
        csempe_kattint(&mut pad, "text")?;
        pad.proba.kattint(600.0, 300.0);
        pad.idofuttatas(Duration::from_millis(50));
        gepel(&pad, "Piszkozat");
        assert_eq!(
            pad.proba.app.global::<SzovegAllapot>().get_tartalom(),
            "Piszkozat"
        );
        assert!(pad.proba.app.global::<SzovegAllapot>().get_van_hely());

        let torolt = pad.fotok[0].ut.clone();
        kep_torlodik(&mut pad, &torolt)?;
        assert_eq!(nezett_ut(&pad.proba), Some(pad.fotok[1].ut.clone()));
        assert_eq!(
            pad.proba.app.get_szerkeszto_allapot().aktiv_eszkoz.as_str(),
            "text",
            "törléskor a Szöveg nyitva marad",
        );
        assert_eq!(
            pad.proba.app.global::<SzovegAllapot>().get_tartalom(),
            "",
            "a régi kép piszkozata törléskor rögtön eltűnik",
        );
        assert!(!pad.proba.app.global::<SzovegAllapot>().get_van_hely());
        // A billentyűzet nem ragadhat be a rejtett beviteli mezőbe.
        pad.idofuttatas(Duration::from_millis(50));
        pad.proba.billentyu(Key::RightArrow);
        assert_eq!(nezett_ut(&pad.proba), Some(pad.fotok[2].ut.clone()));
        pad.proba.billentyu(Key::LeftArrow);
        assert_eq!(nezett_ut(&pad.proba), Some(pad.fotok[1].ut.clone()));
        varj_szerkesztot(&mut pad)?;
        assert_eq!(pad.proba.app.global::<SzovegAllapot>().get_tartalom(), "");

        // 2. Rejtett képek kapcsolása: a 2. képen a saját mentett felirat töltődik be.
        pad.proba.kattint(600.0, 300.0);
        pad.idofuttatas(Duration::from_millis(50));
        gepel(&pad, "Masik");
        pad.proba
            .app
            .global::<SzovegAllapot>()
            .set_szinvalaszto_nyitva(1);
        rejtve_es_latszik(&mut pad, &[1]);
        menu.rejtett_kepek(&mut pad)?;
        pad.proba.varj("a 2. kép a sáv közepén", |proba| {
            proba
                .app
                .get_nezo_filmszalag()
                .row_data(3)
                .is_some_and(|c| c.id == 1)
        })?;
        menu.rejtett_kepek(&mut pad)?;
        pad.proba
            .varj("visszakapcsoláskor a 2. kép nyílik meg", |proba| {
                nezett_ut(proba).as_deref() == Some(pad.fotok[2].ut.as_path())
            })?;
        assert_eq!(
            pad.proba.app.get_szerkeszto_allapot().aktiv_eszkoz.as_str(),
            "text",
        );
        assert_eq!(
            pad.proba
                .app
                .global::<SzovegAllapot>()
                .get_szinvalaszto_nyitva(),
            0
        );
        pad.proba
            .varj("a 2. kép mentett felirata betöltődik", |proba| {
                proba.app.global::<SzovegAllapot>().get_tartalom() == "Abc"
                    && proba.app.global::<SzovegAllapot>().get_van_hely()
            })?;

        // 3. Keresés: a módosított piszkozat eltűnik, a 3. képen az eszköz nyitva marad.
        pad.proba.kattint(600.0, 300.0);
        pad.idofuttatas(Duration::from_millis(50));
        gepel(&pad, "!");
        assert_eq!(
            pad.proba.app.global::<SzovegAllapot>().get_tartalom(),
            "Abc!"
        );
        kereses_valtas(&mut pad, &[1, 3, 4]);
        kereses_valtas(&mut pad, &[3, 4]);
        assert_eq!(nezett_ut(&pad.proba), Some(pad.fotok[3].ut.clone()));
        assert_eq!(
            pad.proba.app.get_szerkeszto_allapot().aktiv_eszkoz.as_str(),
            "text",
        );
        assert_eq!(pad.proba.app.global::<SzovegAllapot>().get_tartalom(), "");
        assert!(!pad.proba.app.global::<SzovegAllapot>().get_van_hely());
        Ok(())
    })
}

fn adatok_beallitasa(
    pad: &mut FelsosavProba,
    id: usize,
    ut: &Path,
    felirat: &str,
) -> Result<(), String> {
    let mut adatok: HashMap<OsString, pr_index::AllapotAdat> =
        pad.proba.kezelo.allapot.borrow().felirat_adatok().clone();
    adatok.insert(
        ut.as_os_str().to_owned(),
        pr_index::AllapotAdat {
            felirat: Some(felirat.to_owned()),
            ..pr_index::AllapotAdat::default()
        },
    );
    let foto = pad.proba.kezelo.allapot.borrow().fotok[id].clone();
    {
        let mut allapot = pad.proba.kezelo.allapot.borrow_mut();
        allapot.felirat_mod_beallit("caption");
        allapot.csillagok_beallit(HashSet::from([ut.to_path_buf()]));
        let _ = allapot.szerkesztett_erkezett(id, &foto, true);
        allapot.felirat_adatok_beallit(adatok);
        let rejtett = HashSet::from([ut.to_path_buf()]);
        allapot.rejtett_adatok_beallit(rejtett.clone(), rejtett);
        allapot.rejtettek_latszanak(true);
    }
    pad.proba
        .app
        .global::<crate::felulet_generalt::RejtettJelszoAllapot>()
        .set_rejtettek_latszanak(true);
    pad.proba.kezelo.modell.ujraepit();
    crate::felulet::nezo_felulet::filmszalag_frissites(&pad.proba.app, &pad.proba.kezelo.allapot);
    pad.proba
        .app
        .global::<KepalairasAllapot>()
        .invoke_kep_valtott();
    Ok(())
}

fn megmaradt_adatok_ellenorzese(
    pad: &mut FelsosavProba,
    id: usize,
    regi: &Path,
    uj: &Path,
    vart_felirat: &str,
    cimke: &str,
) {
    let mut allapot = pad.proba.kezelo.allapot.borrow_mut();
    assert!(allapot.csillag_e(uj), "{cimke}: csillag az új néven");
    assert!(!allapot.csillag_e(regi), "{cimke}: régi csillag törölve");
    assert!(allapot.rejtett_e(uj), "{cimke}: rejtett az új néven");
    assert!(!allapot.rejtett_e(regi), "{cimke}: régi rejtett törölve");
    assert_eq!(allapot.felirat_utja(uj), vart_felirat, "{cimke}: felirat");
    assert_eq!(
        allapot.felirat_utja(regi),
        "",
        "{cimke}: régi felirat törölve"
    );
    let cella = allapot.cella(id);
    assert!(cella.csillag, "{cimke}: cella csillag");
    assert!(cella.szerkesztett, "{cimke}: cella szerkesztett");
    assert!(cella.rejtett, "{cimke}: cella rejtett");
    assert!(
        cella.felirat.contains(vart_felirat),
        "{cimke}: cella felirat: {}",
        cella.felirat
    );
}

#[test]
fn az_atnevezett_kep_es_video_adatai_az_uj_neven_megmaradnak() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("922-atnevezett-adatok")?;

        // 1. Nézőben átnevezett fotó: csillag, szerkesztett jel, felirat, rejtett jelző.
        let kep_regi = pad.fotok[0].ut.clone();
        let kep_uj = kep_regi.with_file_name("kep-0a.jpg");
        adatok_beallitasa(&mut pad, 0, &kep_regi, "Fotó felirat")?;
        atnevezes_a_parbeszedben(&mut pad, "kep-0a", &kep_uj)?;
        atnevezes_erkezik(&mut pad, &kep_regi, &kep_uj)?;
        pad.idofuttatas(Duration::from_millis(50));
        let kep_id = pad
            .proba
            .kezelo
            .allapot
            .borrow()
            .fotok
            .iter()
            .position(|f| f.ut == kep_uj)
            .ok_or("nincs az átnevezett fotó")?;
        megmaradt_adatok_ellenorzese(
            &mut pad,
            kep_id,
            &kep_regi,
            &kep_uj,
            "Fotó felirat",
            "néző fotó",
        );
        assert_eq!(
            pad.proba.app.global::<KepalairasAllapot>().get_szoveg(),
            "Fotó felirat"
        );

        // 2. Nézőben átnevezett videó: csillag, szerkesztett jel, felirat, rejtett jelző.
        let video_regi = pad.fotok[1].ut.with_file_name("film.mp4");
        let video_uj = video_regi.with_file_name("film-uj.mp4");
        std::fs::write(&video_regi, b"video adat").map_err(|h| h.to_string())?;
        std::fs::remove_file(&pad.fotok[1].ut).map_err(|h| h.to_string())?;
        {
            let mut mappak = pad.proba.kezelo.allapot.borrow().konyvtar_pillanatkep();
            let regi_foto_ut = pad.fotok[1].ut.clone();
            let elem = mappak[0]
                .fotok
                .iter_mut()
                .find(|f| f.ut == regi_foto_ut)
                .ok_or("nincs 1-es kép")?;
            *elem = crate::munkasok::Foto {
                ut: video_regi.clone(),
                meret: 10,
                mtime_ns: 0,
            };
            pad.proba.kezelo.valtozasok_erkeztek(
                &pad.proba.app,
                pr_scan::Valtozasok {
                    uj_kepek: vec![video_regi.clone()],
                    megszunt_kepek: vec![regi_foto_ut],
                    ..Default::default()
                },
                mappak,
            );
        }
        let video_id = pad
            .proba
            .kezelo
            .allapot
            .borrow()
            .fotok
            .iter()
            .position(|f| f.ut == video_regi)
            .ok_or("nincs a videó")?;
        pad.proba.app.invoke_kep_megnyitva(video_id as i32);
        pad.proba.varj("videó megnyitva", |proba| {
            nezett_ut(proba).as_deref() == Some(video_regi.as_path())
                && proba.app.get_nezo_aktualis_video()
        })?;
        adatok_beallitasa(&mut pad, video_id, &video_regi, "Videó felirat")?;
        atnevezes_a_parbeszedben(&mut pad, "film-uj", &video_uj)?;
        atnevezes_erkezik(&mut pad, &video_regi, &video_uj)?;
        pad.idofuttatas(Duration::from_millis(50));
        let video_uj_id = pad
            .proba
            .kezelo
            .allapot
            .borrow()
            .fotok
            .iter()
            .position(|f| f.ut == video_uj)
            .ok_or("nincs az átnevezett videó")?;
        megmaradt_adatok_ellenorzese(
            &mut pad,
            video_uj_id,
            &video_regi,
            &video_uj,
            "Videó felirat",
            "néző videó",
        );
        assert!(pad.proba.app.get_nezo_aktualis_video());
        assert_eq!(
            pad.proba.app.global::<KepalairasAllapot>().get_szoveg(),
            "Videó felirat"
        );

        // 3. Rácsban (zárt nézőnél) átnevezett videó adatai is megmaradnak.
        pad.proba.app.invoke_vissza();
        pad.proba.kezelo.utem(&pad.proba.app);
        assert!(!pad.proba.app.get_nezo_nyitva());
        let video_vegso = video_uj.with_file_name("film-vegso.mp4");
        std::fs::rename(&video_uj, &video_vegso).map_err(|h| h.to_string())?;
        atnevezes_erkezik(&mut pad, &video_uj, &video_vegso)?;
        let video_vegso_id = pad
            .proba
            .kezelo
            .allapot
            .borrow()
            .fotok
            .iter()
            .position(|f| f.ut == video_vegso)
            .ok_or("nincs a végső videó")?;
        megmaradt_adatok_ellenorzese(
            &mut pad,
            video_vegso_id,
            &video_uj,
            &video_vegso,
            "Videó felirat",
            "rács videó",
        );
        Ok(())
    })
}

macro_rules! kell_922 {
    ($kifejezes:expr) => {
        match $kifejezes {
            Ok(ertek) => ertek,
            Err(hiba) => panic!("{hiba}"),
        }
    };
}

fn nagy_vermu_922(proba: impl FnOnce() + Send + 'static) {
    let szal = std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(proba);
    match szal {
        Ok(szal) => match szal.join() {
            Ok(()) => {}
            Err(_) => panic!("a 922-es próba pánikolt"),
        },
        Err(hiba) => panic!("a 922-es próba szála nem indult el: {hiba}"),
    }
}

#[test]
fn a_kulso_atnevezes_az_ini_szakaszt_a_regi_neven_hagyja() {
    nagy_vermu_922(|| {
        let mut pad = kell_922!(FelsosavProba::uj("922-kulso-atnevezes-ini"));
        let regi = pad.fotok[0].ut.clone();
        let uj = regi.with_file_name("kep-0a.jpg");
        let mappa = match regi.parent() {
            Some(mappa) => mappa.to_path_buf(),
            None => panic!("nincs mappa"),
        };
        let ini = mappa.join(".picasa.ini");
        kell_922!(std::fs::write(
            &ini,
            "[kep-0.jpg]\nstar=yes\ncaption=Külső felirat\n",
        ));
        kell_922!(adatok_beallitasa(&mut pad, 0, &regi, "Külső felirat"));

        // más program nevezi át a nézett képet, a változás a háttérből érkezik; a PicasaPy
        // szinkronja ilyenkor új képnek veszi, az ini-t nem írja át (futó programban mérve)
        kell_922!(std::fs::rename(&regi, &uj));
        kell_922!(atnevezes_erkezik(&mut pad, &regi, &uj));
        pad.idofuttatas(Duration::from_millis(300));

        let dokumentum = kell_922!(pr_ini::iras::betolt_vagy_ures(&ini));
        let szakasz = match dokumentum.section("kep-0.jpg") {
            Some(szakasz) => szakasz,
            None => panic!("a régi szakasz eltűnt az ini-ből"),
        };
        assert_eq!(szakasz.get("star"), Some("yes"));
        assert_eq!(szakasz.get("caption"), Some("Külső felirat"));
        assert!(
            dokumentum.section("kep-0a.jpg").is_none(),
            "külső átnevezésnél nem születik új nevű ini-szakasz"
        );
    });
}

#[test]
fn a_felirat_kiirasa_kozbeni_sajat_atnevezes_az_uj_szakaszba_viszi_a_feliratot() {
    nagy_vermu_922(|| {
        let mut pad = kell_922!(FelsosavProba::uj("922-felirat-atnevezes"));
        let regi = pad.fotok[0].ut.clone();
        let uj = regi.with_file_name("kep-0a.jpg");
        let mappa = match regi.parent() {
            Some(mappa) => mappa.to_path_buf(),
            None => panic!("nincs mappa"),
        };
        let ini = mappa.join(".picasa.ini");
        kell_922!(std::fs::write(&ini, "[kep-0.jpg]\nstar=yes\n"));
        kell_922!(adatok_beallitasa(&mut pad, 0, &regi, "Régi felirat"));
        let ettol = pad.proba.kezelo.allapot.borrow().atnevezesek_szama();

        // a program saját átnevezése a párbeszédben: a fájl és a csillag szakasza átkerül
        kell_922!(atnevezes_a_parbeszedben(&mut pad, "kep-0a", &uj));
        // a felirat kiírása még a régi névre futott: régi nevű szakasz születik a felirattal,
        // miközben az új néven már áll a csillag szakasza
        kell_922!(crate::kepalairas_mentes::felirat_mentese(
            &regi,
            "Új felirat",
        ));
        kell_922!(atnevezes_erkezik(&mut pad, &regi, &uj));
        let mentve = crate::kepalairas_mentes::Mentve {
            keres: crate::kepalairas_mentes::Keres {
                sorszam: 1,
                ut: regi.clone(),
                ettol,
                szoveg: "Új felirat".to_owned(),
            },
            eredmeny: Ok(()),
        };
        kell_922!(pad
            .proba
            .kezelo
            .eredmeny_ki
            .send(crate::munkasok::Eredmeny::FeliratMentes(mentve)));

        let ini_varj = ini.clone();
        kell_922!(pad.proba.varj("a felirat az új név szakaszában", |_| {
            pr_ini::iras::betolt_vagy_ures(&ini_varj).is_ok_and(|dokumentum| {
                dokumentum.section("kep-0a.jpg").is_some_and(|szakasz| {
                    szakasz.get("caption") == Some("Új felirat")
                        && szakasz.get("star") == Some("yes")
                }) && dokumentum.section("kep-0.jpg").is_none()
            })
        }));
        // lemezről újraolvasva is az új név szakaszában áll a felirat és a csillag
        let dokumentum = kell_922!(pr_ini::iras::betolt_vagy_ures(&ini));
        let szakasz = match dokumentum.section("kep-0a.jpg") {
            Some(szakasz) => szakasz,
            None => panic!("nincs új nevű szakasz az ini-ben"),
        };
        assert_eq!(szakasz.get("caption"), Some("Új felirat"));
        assert_eq!(szakasz.get("star"), Some("yes"));
    });
}
