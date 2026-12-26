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

/// Az egeret kiviszi az ablakból: sem ecsetkör, sem rámutatási kiemelés nem marad.
fn eger_kivisz(pad: &FelsosavProba) {
    pad.proba
        .app
        .window()
        .dispatch_event(slint::platform::WindowEvent::PointerExited);
}

/// A (600; 300) célpont körüli 40x40 képpont, egér nélkül, megnyugodott képen.
fn cel_kivagat(pad: &mut FelsosavProba) -> Result<image::RgbImage, String> {
    eger_kivisz(pad);
    let kep = nyugvo_rajz(pad)?;
    Ok(image::imageops::crop_imm(&kep, 580, 280, 40, 40).to_image())
}

/// A teljes ablak egér nélkül: bezárt nézőnél ez a rács a bélyegképekkel.
fn racs_eger_nelkul(pad: &mut FelsosavProba) -> Result<image::RgbImage, String> {
    eger_kivisz(pad);
    nyugvo_rajz(pad)
}

/// A rács első celláján dupla kattintással újranyitja a nézőt, és a Retusálást választja.
fn retusalas_ujranyitasa(pad: &mut FelsosavProba) -> Result<(), String> {
    let cella_szel = crate::elrendezes::cella_kiosztott_szelesseg(1000.0 - 278.0, 144.0);
    pad.proba
        .dupla_kattint(272.0 + cella_szel / 2.0, 90.0 + 135.0 + 9.0 + 72.0);
    pad.proba.varj("a néző újranyílik", |proba| {
        proba.app.get_nezo_nyitva()
            && proba.kezelo.allapot.borrow().nezett == Some(0)
            && proba.app.get_szerkeszto_allapot().szerkesztheto
    })?;
    eszkoz_csempe_kattint(pad, "retouch")
}

/// A `meres.txt` egy sora a PicaRust mostani állapotából.
fn retus_sor(pad: &FelsosavProba, eset: &str) -> String {
    let allapot = pad.proba.app.get_szerkeszto_allapot();
    let ini =
        std::fs::read_to_string(pad.fotok[0].ut.with_file_name(".picasa.ini")).unwrap_or_default();
    format!(
        "eset={eset} nezo_nyitva={} eszkoz_aktiv={} fuggofolt={} foltok={} ini_retouch={}",
        u8::from(pad.proba.app.get_nezo_nyitva()),
        u8::from(allapot.aktiv_eszkoz == "retouch"),
        u8::from(allapot.retouch_cel_van),
        u8::from(allapot.retouch_alkalmazhato),
        u8::from(ini.contains("retouch=")),
    )
}

/// Lerakott, nem alkalmazott retusfolttal az Esc egyből a nézőt zárja be, és a folt
/// elvész; félbehagyott (csak kijelölt) foltnál az első Esc csak a célt törli. A lépések
/// és a várt sorok a futó PicasaPy mérése (`picasapy-retus-esc-902/meres.txt`, #902);
/// a PicaRustban itt nincs kérdező ablak, ezért a `parbeszed=-` mező marad ki.
#[test]
fn lerakott_retusfolttal_az_escape_a_picasapy_merese_szerint_mukodik() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let meres =
            crate::kepernyokep::picasapy_referencia_fajl("picasapy-retus-esc-902/meres.txt")?;
        let vart = std::fs::read_to_string(meres).map_err(|hiba| hiba.to_string())?;
        let mut pad = FelsosavProba::uj_mintafoto("902-retus-esc", Some(0))?;
        let kep_fajl = pad.fotok[0].ut.clone();
        let kep_eredetileg = std::fs::read(&kep_fajl).map_err(|hiba| hiba.to_string())?;
        let mut sorok = Vec::new();

        pad.proba.billentyu(slint::platform::Key::Escape);
        let racs_elotte = racs_eger_nelkul(&mut pad)?;
        retusalas_ujranyitasa(&mut pad)?;
        let folt_nelkul = cel_kivagat(&mut pad)?;
        pad.proba.kattint(600.0, 300.0);
        pad.proba.kattint(500.0, 300.0);
        eger_kivisz(&pad);
        pad.proba.varj("a folt megjelenik az előnézeten", |proba| {
            let kep = proba.rajzol();
            image::imageops::crop_imm(&kep, 580, 280, 40, 40).to_image() != folt_nelkul
        })?;
        let folttal = cel_kivagat(&mut pad)?;
        sorok.push(format!(
            "{} folt_az_elonezeten={}",
            retus_sor(&pad, "lerakott_elotte"),
            u8::from(folttal != folt_nelkul)
        ));

        pad.proba.billentyu(slint::platform::Key::Escape);
        let racs_utana = racs_eger_nelkul(&mut pad)?;
        let kep_most = std::fs::read(&kep_fajl).map_err(|hiba| hiba.to_string())?;
        sorok.push(format!(
            "{} kepfajl_valtozott={} racs_valtozatlan={}",
            retus_sor(&pad, "lerakott_esc"),
            u8::from(kep_most != kep_eredetileg),
            u8::from(racs_utana == racs_elotte)
        ));

        retusalas_ujranyitasa(&mut pad)?;
        let ujra = cel_kivagat(&mut pad)?;
        sorok.push(format!(
            "{} kep_eredeti={}",
            retus_sor(&pad, "lerakott_ujranyitas"),
            u8::from(ujra == folt_nelkul)
        ));

        pad.proba.kattint(600.0, 300.0);
        sorok.push(retus_sor(&pad, "fuggo_elotte"));
        for eset in ["fuggo_esc1", "fuggo_esc2"] {
            pad.proba.billentyu(slint::platform::Key::Escape);
            sorok.push(retus_sor(&pad, eset));
        }

        assert_eq!(
            sorok.join("\n") + "\n",
            vart.replace(" parbeszed=-", ""),
            "a PicaRust a PicasaPy mérését követi"
        );
        Ok(())
    })
}

/// A két kép eltérő képpontjainak befoglalója: bal, felső, jobb, alsó.
fn eltero_doboz(a: &image::RgbImage, b: &image::RgbImage) -> Option<(u32, u32, u32, u32)> {
    a.enumerate_pixels()
        .filter(|&(x, y, pixel)| b.get_pixel(x, y) != pixel)
        .fold(None, |doboz, (x, y, _)| {
            Some(match doboz {
                None => (x, y, x, y),
                Some((bal, felso, jobb, also)) => {
                    (bal.min(x), felso.min(y), jobb.max(x), also.max(y))
                }
            })
        })
}

/// Álló képen a Retusálás ecsetköre az egér körül kirajzolódik: ez a videós próba
/// (`videon_nyitott_retusnal_nem_latszik_az_ecsetkurzor`) pozitív kontrollja (#902).
#[test]
fn kepen_a_retus_ecsetkurzora_latszik() -> Result<(), String> {
    nagy_vermu_proba(|| {
        let mut pad = FelsosavProba::uj("902-retus-kurzor")?;
        eszkoz_csempe_kattint(&mut pad, "retouch")?;
        eger_kivisz(&pad);
        let nelkule = nyugvo_rajz(&mut pad)?;
        egeret_mozgat(&pad.proba, 500.0, 300.0);
        let vele = nyugvo_rajz(&mut pad)?;
        let (bal, felso, jobb, also) = eltero_doboz(&nelkule, &vele)
            .ok_or("álló képen a Retusálás ecsetkurzora nem rajzolódott ki")?;
        let kozep = ((bal + jobb).div_ceil(2), (felso + also).div_ceil(2));
        assert!(
            kozep.0.abs_diff(500) <= 1 && kozep.1.abs_diff(300) <= 1,
            "a kör az egér körül áll, a mért közepe {kozep:?}"
        );
        assert!(
            (5..100).contains(&(jobb - bal)) && (jobb - bal).abs_diff(also - felso) <= 1,
            "kör alakú, ecsetméretű rajz: {bal},{felso} - {jobb},{also}"
        );
        Ok(())
    })
}
