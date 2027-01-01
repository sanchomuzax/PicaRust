//! A Mappa felosztása itt sora (#1000): megnyitott mappa nélkül nem látszik, a sora és a
//! Mentés sora a PicasaPy képével egyezik.

use super::*;
#[cfg(unix)]
use crate::MentesAllapot;
#[cfg(unix)]
use image::{imageops::crop_imm, RgbImage};

#[test]
fn megnyitott_mappa_nelkul_a_felosztas_sora_nem_latszik() -> Result<(), String> {
    let helyi = Helyi::uj()?;
    helyi.proba.app.set_aktiv_mappa(-1);
    let sorok = helyi.menut_nyit(kep_kozepe(0))?;
    let feliratok: Vec<&str> = sorok.iter().map(|r| r.felirat.as_str()).collect();
    assert!(
        !feliratok.iter().any(|f| f.contains("Mappa felosztása")),
        "megnyitott mappa nélkül is látszik: {feliratok:?}"
    );
    assert!(
        feliratok
            .iter()
            .any(|f| f.contains("Áthelyezés új mappába")),
        "a többi sor megmarad: {feliratok:?}"
    );
    helyi.proba.billentyuzik("Esc")?;
    helyi.proba.app.set_aktiv_mappa(0);
    let sorok = helyi.menut_nyit(kep_kozepe(0))?;
    assert!(
        sorok.iter().any(|r| r.felirat.contains("Mappa felosztása")),
        "megnyitott mappával sem látszik"
    );
    Ok(())
}

#[test]
#[cfg(unix)]
fn a_felosztas_es_a_mentes_sora_a_picasapy_kepevel_egyezik() -> Result<(), String> {
    let helyi = Helyi::uj()?;
    let sorok = helyi.menut_nyit(kep_kozepe(0))?;
    // a háttérben futó próba válasza: a jobb kattintott képen van mentendő szerkesztés (#1000)
    helyi
        .proba
        .app
        .global::<MentesAllapot>()
        .set_van_helyi_mentendo(true);
    crate::helyimenu_felulet::visszaallitas_engedelye(&helyi.proba.app);
    helyi.proba.mutat(5.0, 5.0);
    let puffer = helyi.proba.rajz();
    let nyers: Vec<u8> = puffer.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
    let kep = RgbImage::from_raw(SZELES as u32, MAGAS as u32, nyers)
        .ok_or_else(|| "hibás puffer".to_owned())?;
    let ut =
        crate::kepernyokep::picasapy_referencia_fajl("picasapy-helyimenuk-1086/photo-root.png")?;
    let minta = image::open(ut).map_err(|h| h.to_string())?.into_rgb8();
    let elso = sorok.first().ok_or("a menünek nincs sora")?;
    let sarok = (
        (elso.x.floor() as u32).saturating_sub(1),
        (elso.y.floor() as u32).saturating_sub(1),
    );
    for (azonosito, nev) in [
        ("contextMenuSplitFolder", "felosztas-sor"),
        ("contextMenuSave", "mentes-sor"),
    ] {
        let sor = helyi.proba.keresd(&sorok, azonosito)?;
        assert!(
            !helyi.proba.tetel(sor.panel, sor.sor)?.tiltott,
            "{azonosito} szürke a méréshez"
        );
        let (x, y) = (sor.x.round() as u32, sor.y.round() as u32);
        // a sor tartalma; a panel jobb széle a két rajzolóban egy képponttal eltérhet
        let (szel, mag) = (
            sor.szelesseg.round() as u32 - 8,
            sor.magassag.round() as u32,
        );
        let elteres = crate::kepernyokep::kepek_osszevetese(
            &crop_imm(&kep, x, y, szel, mag).to_image(),
            &crop_imm(&minta, x - sarok.0, y - sarok.1, szel, mag).to_image(),
            64,
        )?;
        let sor_szoveg = format!(
            "FELULETHUSEG: {nev} terulet={},{},{szel}x{mag} kuszob=64 eltero={}/{}\n",
            x - sarok.0,
            y - sarok.1,
            elteres.eltero_pixel,
            elteres.osszes_pixel
        );
        std::io::Write::write_all(&mut std::io::stdout(), sor_szoveg.as_bytes())
            .map_err(|h| h.to_string())?;
        if elteres.eltero_pixel * 20 > elteres.osszes_pixel {
            return Err(sor_szoveg);
        }
    }
    Ok(())
}
