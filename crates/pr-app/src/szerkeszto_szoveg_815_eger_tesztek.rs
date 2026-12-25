//! Elforgatott (`rotate=rotate(1)`) képen a #751 egész nézőt lefedő egérterülete valódi egérrel
//! (#815): kijelölés, kurzor a kattintott helyre, húzás és forgatófogantyú. A forráskép `u`
//! tengelye a képernyőn lefelé, a `v` tengelye balra tart.

use super::szoveg_751::gepel;
use super::szoveg_751_eger::{
    album, allapot, blokk, doboz, felirat_ini, huzas, kozel, panelt_es_kepet_nyit, szalon, utem,
};
use super::*;
use pr_render::lanc::szoveg::SzovegBlokk;
use std::f32::consts::FRAC_PI_2;

const TURES: f32 = 0.006;

/// A kirajzolt, elforgatott kép: bal, fent, szélesség, magasság a képernyőn.
#[derive(Clone, Copy)]
struct Latott(f32, f32, f32, f32);

impl Latott {
    /// A forráskép szélessége és magassága képpontban.
    fn forras(self) -> (f32, f32) {
        (self.3, self.2)
    }

    /// A forráskép képpontja a képernyőn.
    fn kepernyore(self, (u, v): (f32, f32)) -> (f32, f32) {
        (self.0 + self.2 - v, self.1 + u)
    }
}

fn nyit(p: &mut Proba) -> Result<Latott, String> {
    let (bal, felso, szel, mag) = panelt_es_kepet_nyit(p)?;
    assert!(mag > szel, "a kép nem fordult el: {szel}x{mag}");
    Ok(Latott(bal, felso, szel, mag))
}

/// A felirat mentett sarka a forráskép képpontjaiban.
fn sarok(kep: Latott, (x, y): (f32, f32)) -> (f32, f32) {
    (x * kep.forras().0, y * kep.forras().1)
}

/// Önálló kattintás: gyors gépen a szünet nélkül egymás után, ugyanoda eső két kattintás dupla
/// kattintásnak számítana, és a szót jelölné ki.
fn kattint(p: &mut Proba, (x, y): (f32, f32)) {
    std::thread::sleep(std::time::Duration::from_millis(550));
    p.kattint(x, y);
    utem(p);
}

fn rotate_ini(blokkok: &[SzovegBlokk]) -> String {
    format!("{}rotate=rotate(1)\n", felirat_ini(blokkok))
}

#[test]
fn tdd815_eger_forgatott_kepen_kijeloles_kurzor_huzas_es_fogantyu() -> Result<(), String> {
    let elso = blokk("ABCDEFGHIJ", 0.2, 0.3, 30.0);
    let masik = blokk("Masik felirat", 0.2, 0.7, 30.0);
    let (_alap, mappa, foto) = album("815-eger", &rotate_ini(&[elso.clone(), masik.clone()]))?;
    szalon(move || {
        let mut p = Proba::uj(&mappa, &[foto])?;
        let kep = nyit(&mut p)?;
        let (_, forras_mag) = kep.forras();
        let kozepe = |p: &Proba, b: &SzovegBlokk, hely: (f32, f32)| {
            let (szel, mag) = doboz(p, b, forras_mag);
            let (u, v) = sarok(kep, hely);
            (u + szel / 2.0, v + mag / 2.0)
        };
        let elso_hely = (elso.x as f32, elso.y as f32);

        // kijelölés: a másik feliratra, majd vissza az elsőre
        let cel = kozepe(&p, &masik, (masik.x as f32, masik.y as f32));
        kattint(&mut p, kep.kepernyore(cel));
        assert_eq!(allapot(&p).0, "Masik felirat", "kijelölés");
        let cel = kozepe(&p, &elso, elso_hely);
        kattint(&mut p, kep.kepernyore(cel));
        assert_eq!(allapot(&p).0, "ABCDEFGHIJ", "visszajelölés");

        // kurzor: az ötödik betű utáni határ a látott, elforgatott dobozon
        let (ot_betu, _) = doboz(&p, &blokk("ABCDE", 0.0, 0.0, 30.0), forras_mag);
        let (u, v) = sarok(kep, elso_hely);
        let (_, doboz_mag) = doboz(&p, &elso, forras_mag);
        kattint(&mut p, kep.kepernyore((u + ot_betu, v + doboz_mag / 2.0)));
        gepel(&mut p, "X");
        utem(&mut p);
        let (tartalom, x0, y0, szog) = allapot(&p);
        assert_eq!(tartalom, "ABCDEXFGHIJ", "a kurzor a kattintás helyén");
        kozel(x0, elso_hely.0, 1e-4, "x a kattintás után");
        kozel(y0, elso_hely.1, 1e-4, "y a kattintás után");
        kozel(szog, 0.0, 1e-4, "szög a kattintás után");

        // a belsejében húzva az első öt betű jelölődik ki: a gépelés azt cseréli le
        let kozepvonal = v + doboz_mag / 2.0;
        huzas(
            &mut p,
            kep.kepernyore((u + 1.0, kozepvonal)),
            kep.kepernyore((u + ot_betu, kozepvonal)),
        );
        gepel(&mut p, "ABCDE");
        utem(&mut p);
        let kijelolve = allapot(&p);
        assert_eq!(kijelolve.0, tartalom, "a kijelölt betűk cseréje");
        kozel(kijelolve.1, x0, 1e-4, "x a kijelölés után");
        kozel(kijelolve.2, y0, 1e-4, "y a kijelölés után");

        // húzás a felirat elejének széléről: a képernyőn jobbra és lefelé
        let uj = blokk(&tartalom, 0.0, 0.0, 30.0);
        let (cx, cy) = kep.kepernyore(kozepe(&p, &uj, (x0, y0)));
        let szel = (cx, cy - doboz(&p, &uj, forras_mag).0 / 2.0 - 3.0);
        huzas(&mut p, szel, (szel.0 + 30.0, szel.1 + 20.0));
        let (utana, x, y, _) = allapot(&p);
        assert_eq!(utana, tartalom, "a húzás nem ír");
        let (forras_szel, forras_mag) = kep.forras();
        kozel(x, x0 + 20.0 / forras_szel, TURES, "húzás x");
        kozel(y, y0 - 30.0 / forras_mag, TURES, "húzás y");

        // fogantyú: 81 képpontra a felirat látott irányában (lefelé), negyedfordulattal
        let kozep = kozepe(&p, &uj, (x, y));
        let (cx, cy) = kep.kepernyore(kozep);
        huzas(&mut p, (cx, cy + 81.0), (cx - 81.0, cy));
        let (utana, x1, y1, szog) = allapot(&p);
        assert_eq!(utana, tartalom, "a forgatás nem ír");
        kozel(szog, FRAC_PI_2, 0.01, "a fogantyú szöge");
        // elforgatva a mentett pont a doboz bal felső sarka, amely a forgatással a
        // doboz jobb felső helyére került; a közép helyben marad (#843)
        let (szel, mag) = doboz(&p, &uj, forras_mag);
        kozel(x1, (kozep.0 + mag / 2.0) / forras_szel, TURES, "forgatás x");
        kozel(y1, (kozep.1 - szel / 2.0) / forras_mag, TURES, "forgatás y");
        Ok(())
    })
}

#[test]
fn tdd815_eger_allonak_latszo_forgatott_feliraton_kurzor_es_szelhuzas() -> Result<(), String> {
    // a képpel együtt fordulva állva látszik: a mentett szög háromnegyed fordulat
    let mut felirat = blokk("ABCDEFGHIJ", 0.3, 0.8, 30.0);
    felirat.forgatas = 3.0 * std::f64::consts::FRAC_PI_2;
    let (_alap, mappa, foto) = album("815-eger-allo", &rotate_ini(&[felirat.clone()]))?;
    szalon(move || {
        let mut p = Proba::uj(&mappa, &[foto])?;
        let kep = nyit(&mut p)?;
        let (forras_szel, forras_mag) = kep.forras();
        let (szel, mag) = doboz(&p, &felirat, forras_mag);
        let (u, v) = sarok(kep, (felirat.x as f32, felirat.y as f32));
        // a háromnegyed fordulattal a doboz a pontjától a forráskép tetejének tart (#843)
        let (cx, cy) = kep.kepernyore((u + mag / 2.0, v - szel / 2.0));
        let (ot_betu, _) = doboz(&p, &blokk("ABCDE", 0.0, 0.0, 30.0), forras_mag);
        let (_, x0, y0, szog0) = allapot(&p);

        kattint(&mut p, (cx - szel / 2.0 + ot_betu, cy));
        gepel(&mut p, "X");
        utem(&mut p);
        let (tartalom, x, y, szog) = allapot(&p);
        assert_eq!(tartalom, "ABCDEXFGHIJ", "a kurzor a kattintás helyén");
        kozel(x, x0, 1e-4, "x a kattintás után");
        kozel(y, y0, 1e-4, "y a kattintás után");
        kozel(szog, szog0, 1e-4, "szög a kattintás után");

        // a doboz bal széle mellől jobbra és lefelé húzva; a doboz a mentett sarkától, a
        // képernyőn jobbra nő, a bal széle helyben marad (#843)
        let bal_szel = (cx - szel / 2.0 - 3.0, cy);
        huzas(&mut p, bal_szel, (bal_szel.0 + 30.0, bal_szel.1 + 20.0));
        let (utana, x, y, _) = allapot(&p);
        assert_eq!(utana, tartalom, "a húzás nem ír");
        kozel(x, x0 + 20.0 / forras_szel, TURES, "szélhúzás x");
        kozel(y, y0 - 30.0 / forras_mag, TURES, "szélhúzás y");
        Ok(())
    })
}
