//! Alacsony ablakban a Visszavonás sor és a hisztogramdoboz az effektrács utolsó sora fölé kerül.
//! A letiltott gomb mögötti csempe nem érhető el az egérrel (#611), a hisztogramdoboz viszont
//! nem fogja el a kattintást (#716): a PicasaPy doboza sem fogja el az egeret.

use super::*;

/// A lánc, a paraméterpanel és a csempesúgó állapota egy sorban, a hibaüzenethez.
fn allapot(p: &Proba) -> String {
    let effekt = p.app.global::<EffektAllapot>();
    format!(
        "lánc={:?} paraméterpanel={} kulcs={:?} csempesúgó={:?}",
        lanc(p),
        effekt.get_param_panel_nyitva(),
        effekt.get_param_panel_kulcs(),
        effekt.get_sugo_szoveg()
    )
}

/// Megnyitott néző az első effektfülön, 1000x680-as ablakban, egy felvett effekttel: a
/// Visszavonás gomb él, az Újra gomb letiltva áll.
fn takart_soru_proba(nev: &str, hely: fn(&Proba) -> (f32, f32)) -> Result<(), String> {
    let (alap, foto) = egy_kepes_album(nev)?;
    let album = alap.0.join("album");
    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album, &[foto])?;
        megnyit(&mut p)?;
        fulre(&mut p, 2)?;
        kattint_csempe(&mut p, 1);
        p.ablak.set_size(PhysicalSize::new(1000, 680));
        let _ = p.rajzol();
        let pont = hely(&p);
        // a kiinduló állapot előtt az egér a képterületre megy, hogy a kattintott csempe
        // saját súgója ne keveredjen a mérésbe
        egeret_ravisz(&mut p, 600.0, 500.0);
        let kezdet = allapot(&p);
        // az egér a takaró elem fölött pihen, a súgók késleltetésén túl
        egeret_ravisz(&mut p, pont.0, pont.1);
        let pihenes = allapot(&p);
        p.kattint(pont.0, pont.1);
        let kattintas = allapot(&p);
        if pihenes != kezdet || kattintas != kezdet {
            return Err(format!(
                "a takart csempe elérhető a(z) {pont:?} ponton: kezdet [{kezdet}], pihenő egér \
                 után [{pihenes}], kattintás után [{kattintas}]"
            ));
        }
        Ok(())
    })
    .join()
    .map_err(|_| "a próba szála pánikolt".to_owned())?
}

#[test]
fn effekt_takart_csempe_nem_erheto_el_a_letiltott_ujra_gombon_at() -> Result<(), String> {
    // a letiltott Újra gomb közepe; mögötte a 12. csempe (Színátmenet) teteje
    takart_soru_proba("611-takart-csempe-gomb", |p| (210.0, undo_sor_kozep(p)))
}

#[test]
fn effekt_takart_csempe_nem_erheto_el_a_hisztogramdobozon_at() -> Result<(), String> {
    // A próba neve a #611-es viselkedést őrzi, a jegy (#716) fordított viselkedést kér:
    // a hisztogramdoboz (y 427-571) felső része mögött a 11. csempe (Fókuszos FF)
    // közepe áll, és a doboz nem fogja el az egeret, ezért a kattintás a csempére jut.
    let (alap, foto) = egy_kepes_album("716-takart-csempe-doboz")?;
    let album = alap.0.join("album");
    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album, &[foto])?;
        megnyit(&mut p)?;
        fulre(&mut p, 2)?;
        kattint_csempe(&mut p, 1);
        p.ablak.set_size(PhysicalSize::new(1000, 680));
        let _ = p.rajzol();
        egeret_ravisz(&mut p, 600.0, 500.0);
        let pont = csempe_kozep(10);
        p.kattint(pont.0, pont.1);
        // A kattintás a 11. csempe effektjét kell megnyitnia: a paraméterpanel
        // a Fókuszos FF kulcsával nyílik.
        let effekt = p.app.global::<EffektAllapot>();
        if !effekt.get_param_panel_nyitva() || effekt.get_param_panel_kulcs().as_str() != "radsat" {
            return Err(format!(
                "a takart csempe nem érhető el a hisztogramdobozon át a(z) {pont:?} ponton: \
                 kattintás után [{}]",
                allapot(&p)
            ));
        }
        Ok(())
    })
    .join()
    .map_err(|_| "a próba szála pánikolt".to_owned())?
}
