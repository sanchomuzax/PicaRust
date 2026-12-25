//! A #902 próbái: a Szöveg eszköz Enterje és Escape-je a PicasaPy szerint.

use super::*;

fn tartalom(pad: &FelsosavProba) -> String {
    pad.proba
        .app
        .global::<crate::SzovegAllapot>()
        .get_tartalom()
        .to_string()
}

fn gepelt_szoveg(pad: &mut FelsosavProba) -> Result<(), String> {
    eszkoz_csempe_kattint(pad, "text")?;
    pad.proba.kattint(600.0, 300.0);
    pad.idofuttatas(std::time::Duration::from_millis(50));
    super::super::szoveg_751::gepel(&mut pad.proba, "Abc");
    assert_eq!(tartalom(pad), "Abc", "a kattintás a mezőnek adja a fókuszt");
    Ok(())
}

/// Fókuszált mezőnél az Enter sortörést ír és nem lapoz, mentett feliratra lapozás után sem.
/// A PicasaPy egysoros mezője itt szándékosan nem minta: az eredeti Picasa felirata többsoros (#902).
#[test]
fn fokuszalt_mezoben_az_enter_sortorest_ir_es_nem_lapoz() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("902-szoveg-enter")?;
        let ini_fajl = crate::kepernyokep::picasapy_referencia_fajl(
            "picasapy-szoveg-esc-715/lapozas-ini.txt",
        )?;
        let ini_sorok = std::fs::read_to_string(ini_fajl).map_err(|hiba| hiba.to_string())?;
        std::fs::write(
            pad.fotok[1].ut.with_file_name(".picasa.ini"),
            format!("[kep-1.jpg]\n{ini_sorok}"),
        )
        .map_err(|hiba| hiba.to_string())?;
        eszkoz_csempe_kattint(&mut pad, "text")?;
        pad.kovetkezo(1)?;
        pad.proba.varj("a mentett felirat az új képen", |proba| {
            proba.app.global::<crate::SzovegAllapot>().get_tartalom() == "Abc"
        })?;
        pad.idofuttatas(std::time::Duration::from_millis(50));
        pad.proba.billentyu(slint::platform::Key::Return);
        pad.idofuttatas(std::time::Duration::from_millis(50));
        let irt = tartalom(&pad);
        assert_eq!(irt.matches('\n').count(), 1, "az Enter egy sortörést ír");
        assert_eq!(irt.replace('\n', ""), "Abc", "a felirat többi része marad");
        assert_eq!(
            pad.proba.kezelo.allapot.borrow().nezett,
            Some(1),
            "az Enter fókuszált mezőnél nem lapoz"
        );
        assert!(pad.proba.app.get_nezo_nyitva(), "a néző nyitva marad");
        Ok(())
    })
}

/// Videón nyitott Szöveg eszközzel az Enter lapoz: a mező rejtett, a
/// billentyűzet a gazdáé. Álló képen ugyanez az Enter fókuszált mezőnél nem
/// lapoz, azt a fenti próba védi pozitív kontrollként (#902).
#[test]
fn videon_nyitott_szoveggel_az_enter_lapoz() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("902-video-szoveg-enter")?;
        gepelt_szoveg(&mut pad)?;
        videokocka_erkezik(&mut pad)?;
        assert!(pad.proba.app.get_nezo_aktualis_video());
        pad.idofuttatas(std::time::Duration::from_millis(50));
        pad.proba.billentyu(slint::platform::Key::Return);
        pad.proba
            .varj("az Enter videóról a következő képre lép", |proba| {
                proba.kezelo.allapot.borrow().nezett == Some(2)
            })
    })
}

/// A Félkövér gomb után az Escape nem zár be semmit, a felirat megmarad
/// (a PicasaPy mérése szerint a fókusz a mezőn marad, #902).
#[test]
fn felkover_utan_az_escape_nem_zar_be_semmit() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("902-felkover-esc")?;
        gepelt_szoveg(&mut pad)?;
        // a stílusgombok sora a menüsorral együtt y=231-en áll
        pad.proba.kattint(191.0, 231.0);
        pad.proba.varj("a Félkövér bekapcsol", |proba| {
            proba.app.global::<crate::SzovegAllapot>().get_felkover()
        })?;
        pad.idofuttatas(std::time::Duration::from_millis(50));
        pad.proba.billentyu(slint::platform::Key::Escape);
        assert!(
            pad.proba.app.get_nezo_nyitva(),
            "Félkövér után az Escape nem zárja be a nézőt"
        );
        assert_eq!(
            pad.proba.app.get_szerkeszto_allapot().aktiv_eszkoz,
            "text",
            "az eszköz nyitva marad"
        );
        assert_eq!(tartalom(&pad), "Abc", "a felirat megmarad");
        Ok(())
    })
}

/// Gépelés után videóra lapozva az Esc közvetlenül, vissza lapozás nélkül is a
/// nézőt zárja be. Szándékos eltérés: a PicasaPy rejtett mezője megtartja a
/// fókuszt és elnyeli az Esc-et, ezt a hibát nem vesszük át (#902).
#[test]
fn videon_a_rejtett_mezo_escape_kozvetlenul_a_nezot_zarja_be() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("902-video-szoveg-esc")?;
        gepelt_szoveg(&mut pad)?;
        videokocka_erkezik(&mut pad)?;
        assert!(pad.proba.app.get_nezo_aktualis_video());
        pad.idofuttatas(std::time::Duration::from_millis(50));
        pad.proba.billentyu(slint::platform::Key::Escape);
        assert!(
            !pad.proba.app.get_nezo_nyitva(),
            "videón az Esc közvetlenül a nézőt zárja be"
        );
        Ok(())
    })
}

/// Gépelés után videóra lapozva a jobb nyíl is lapoz, a rejtett mező nem
/// nyeli el. Szándékos eltérés a PicasaPy rejtett mezőjéhez képest (#902).
#[test]
fn videon_a_rejtett_mezo_jobb_nyila_lapoz() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("902-video-szoveg-nyil")?;
        gepelt_szoveg(&mut pad)?;
        videokocka_erkezik(&mut pad)?;
        pad.idofuttatas(std::time::Duration::from_millis(50));
        pad.proba.billentyu(slint::platform::Key::RightArrow);
        pad.proba.varj(
            "a jobb nyíl videóról a következő képre lép",
            |proba| proba.kezelo.allapot.borrow().nezett == Some(2),
        )
    })
}

/// Álló képen a Vágás húzásra kijelölést vesz fel: ez a videós próba pozitív
/// kontrollja, a réteg letiltása álló képen is elbukna rajta (#902).
#[test]
fn kepen_a_vagas_huzassal_kijelolest_vesz_fel() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("902-vagas-kep")?;
        eszkoz_csempe_kattint(&mut pad, "crop")?;
        pad.proba.huz(480.0, 300.0, 620.0, 420.0);
        assert!(
            pad.proba.app.global::<crate::VagasAllapot>().get_sel_van(),
            "álló képen a Vágás kijelölést vesz fel"
        );
        Ok(())
    })
}

/// Álló képen a Retusálás első kattintásra függő foltot jelöl ki, a második
/// lerakja, de még nem alkalmazza; ekkor az Esc a nézőt zárja be, ahogy a
/// PicasaPy is csak a félbehagyott foltot törli Esc-re (#902).
#[test]
fn lerakott_folttal_az_escape_a_nezot_zarja_be() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("902-retus-esc")?;
        eszkoz_csempe_kattint(&mut pad, "retouch")?;
        pad.proba.kattint(600.0, 300.0);
        assert!(
            pad.proba.app.get_szerkeszto_allapot().retouch_cel_van,
            "álló képen az első kattintás függő foltot jelöl ki"
        );
        pad.proba.kattint(500.0, 300.0);
        let allapot = pad.proba.app.get_szerkeszto_allapot();
        assert!(allapot.retouch_alkalmazhato, "a folt lerakva");
        assert!(!allapot.retouch_cel_van, "a folt nem félbehagyott");
        pad.proba.billentyu(slint::platform::Key::Escape);
        assert!(
            !pad.proba.app.get_nezo_nyitva(),
            "lerakott, nem alkalmazott folttal az Esc a nézőt zárja be"
        );
        Ok(())
    })
}
