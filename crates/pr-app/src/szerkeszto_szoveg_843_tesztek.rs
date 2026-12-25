//! A felirat helye a szerkesztőben (#843), az eredeti Picasa 3.9 mérése szerint: a mentett pont a
//! doboz bal felső sarka, az igazítás csak a sorokat rendezi, a `rotate=` képre írt új felirat
//! állva látszik, és a kép fordulásával ellentétes szöggel mentődik (974.ini: -1.570796).

use super::szoveg_751::gepel;
use super::szoveg_751_eger::{
    album, allapot, blokk, doboz, felirat_ini, kozel, panelt_es_kepet_nyit, szalon, utem,
};
use super::*;
use std::f32::consts::FRAC_PI_2;

const TURES: f32 = 0.006;

/// A feltételnek megfelelő képpontok befoglalója a kirajzolt kép `[bal, felső, szélesség,
/// magasság]` területén: bal, felső, jobb, alsó.
fn befoglalo(
    kep: &RgbImage,
    [bx, by, szel, mag]: [f32; 4],
    jo: impl Fn([u8; 3]) -> bool,
) -> Result<[f32; 4], String> {
    let mut hatar: Option<[u32; 4]> = None;
    for (x, y, p) in kep.enumerate_pixels() {
        let belul = (bx..bx + szel).contains(&(x as f32)) && (by..by + mag).contains(&(y as f32));
        if belul && jo(p.0) {
            let [a, b, c, d] = hatar.unwrap_or([x, y, x, y]);
            hatar = Some([a.min(x), b.min(y), c.max(x), d.max(y)]);
        }
    }
    hatar
        .map(|h| h.map(|v| v as f32))
        .ok_or_else(|| "nincs festék a nézőben".to_owned())
}

fn sarga([r, g, b]: [u8; 3]) -> bool {
    r > 180 && g > 180 && b < 90
}

#[test]
fn tdd843_az_igazitas_valtasa_nem_mozditja_a_doboz_bal_szelet() -> Result<(), String> {
    // az utolsó sor a legszélesebb: a végén álló kurzor így a doboz jobb szélén marad
    let mut felirat = blokk("FEL\nIRAT abc", 0.3, 0.4, 36.0);
    felirat.kitolto_argb = 0xffff_ff00;
    let (_alap, mappa, foto) = album("843-igazitas", &felirat_ini(&[felirat]))?;
    szalon(move || {
        let mut p = Proba::uj(&mappa, &[foto])?;
        let (bal, felso, szel, mag) = panelt_es_kepet_nyit(&mut p)?;
        let ter = [bal, felso, szel, mag];
        let elotte = befoglalo(&p.rajzol(), ter, sarga)?;
        kozel(
            elotte[0],
            bal + 0.3 * szel,
            6.0,
            "a doboz bal széle a ponton",
        );
        for igazitas in [1.0, 2.0, 0.0] {
            p.app
                .invoke_szerkeszto_esemeny("text-igazitas".into(), igazitas);
            utem(&mut p);
            let utana = befoglalo(&p.rajzol(), ter, sarga)?;
            kozel(utana[0], elotte[0], 1.0, "bal szél");
            kozel(utana[2], elotte[2], 1.0, "jobb szél");
            let (_, x, y, _) = allapot(&p);
            kozel(x, 0.3, 1e-6, "az x nem íródik át");
            kozel(y, 0.4, 1e-6, "az y nem íródik át");
        }
        Ok(())
    })
}

#[test]
fn tdd843_a_kozepre_igazitott_felirat_a_pontjatol_jobbra_kattinthato() -> Result<(), String> {
    let elso = blokk("Elso", 0.1, 0.1, 30.0);
    let mut masik = blokk("Kozepre igazitott", 0.4, 0.5, 30.0);
    masik.elrendezes = 1 << 8;
    let (_alap, mappa, foto) = album("843-talalat", &felirat_ini(&[elso, masik.clone()]))?;
    szalon(move || {
        let mut p = Proba::uj(&mappa, &[foto])?;
        let (bal, felso, szel, mag) = panelt_es_kepet_nyit(&mut p)?;
        let (doboz_szel, doboz_mag) = doboz(&p, &masik, mag);
        p.kattint(
            bal + 0.4 * szel + 0.9 * doboz_szel,
            felso + 0.5 * mag + doboz_mag / 2.0,
        );
        utem(&mut p);
        assert_eq!(allapot(&p).0, "Kozepre igazitott");
        Ok(())
    })
}

#[test]
fn tdd843_forgatott_kepre_irt_uj_felirat_allva_latszik_es_ellentetes_szoggel_mentodik(
) -> Result<(), String> {
    let (_alap, mappa, foto) = album("843-forgatott-uj", "[kep.png]\nrotate=rotate(1)\n")?;
    szalon(move || {
        let mut p = Proba::uj(&mappa, &[foto])?;
        let (bal, felso, szel, mag) = panelt_es_kepet_nyit(&mut p)?;
        assert!(mag > szel, "a kép nem fordult el: {szel}x{mag}");
        let (kx, ky) = (bal + 0.2 * szel, felso + 0.3 * mag);
        p.kattint(kx, ky);
        utem(&mut p);
        gepel(&mut p, "WWWWWW");
        utem(&mut p);
        let (_, x, y, szog) = allapot(&p);
        kozel(szog, -FRAC_PI_2, 1e-4, "a kép fordulásával ellentétes szög");
        kozel(x, 0.3, TURES, "x a forgatás előtti képen");
        kozel(y, 0.8, TURES, "y a forgatás előtti képen");

        p.app.invoke_szerkeszto_esemeny("text-apply".into(), 0.0);
        p.varj("alkalmazás", |p| {
            p.app.get_szerkeszto_allapot().aktiv_eszkoz.is_empty()
                && !p.app.global::<crate::SzovegAllapot>().get_fuggoben()
        })?;
        utem(&mut p);
        let ini = std::fs::read_to_string(mappa.join(".picasa.ini")).map_err(|h| h.to_string())?;
        assert!(ini.contains(",-1.570796;"), "a mentett szög: {ini}");
        // a mentett rajz a nézőben: állva, a kattintás helyétől jobbra és lefelé
        let ter = [bal, felso, szel, mag];
        let [x0, y0, x1, y1] = befoglalo(&p.rajzol(), ter, |c| c.iter().all(|&v| v > 200))?;
        assert!(x1 - x0 > 2.0 * (y1 - y0), "nem áll: {x0},{y0}..{x1},{y1}");
        kozel(x0, kx, 5.0, "a felirat bal széle a kattintásnál");
        assert!(y0 >= ky - 1.0 && y0 <= ky + 8.0, "a teteje: {y0}, {ky}");
        Ok(())
    })
}
