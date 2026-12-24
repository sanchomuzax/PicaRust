//! Alacsony ablakban a Visszavonás sor és a hisztogramdoboz az effektrács utolsó sora fölé kerül.
//! A gombsor mögötti csempe nem érhető el az egérrel (#611). A hisztogramdoboznak nincs
//! egér területe, ahogy a PicasaPy dobozának sincs: a kattintás átmegy rajta a csempére, és
//! az effektje megnyílik (#800). A hatodik fülön a rács a doboz fölött ér véget, ezért az
//! ott takart csempe a dobozon át sem érhető el.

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

/// Megnyitott néző a megadott effektfülön, 1000x680-as ablakban. A harmadik fülön egy
/// felvett effekt is van: a Visszavonás gomb él, az Újra gomb letiltva áll.
fn takart_soru_proba(nev: &str, ful: i32, hely: fn(&Proba) -> (f32, f32)) -> Result<(), String> {
    let (alap, foto) = egy_kepes_album(nev)?;
    let album = alap.0.join("album");
    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album, &[foto])?;
        megnyit(&mut p)?;
        fulre(&mut p, ful)?;
        if ful == 2 {
            kattint_csempe(&mut p, 1);
        }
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
    takart_soru_proba("611-takart-csempe-gomb", 2, |p| (210.0, undo_sor_kozep(p)))
}

#[test]
fn effekt_takart_csempe_nem_erheto_el_a_hisztogramdobozon_at() -> Result<(), String> {
    // A hatodik fülön a görgethető rács a hisztogramdoboz fölött ér véget, ahogy a
    // PicasaPy fül területe is a gombsor fölött: a doboz (y 427-571) mögötti, levágott
    // csempesor közepe kattintással sem érhető el, súgója sem jön fel (#611, #800).
    takart_soru_proba("611-takart-csempe-doboz", 5, |_| csempe_kozep(10))
}

#[test]
fn effekt_csempe_megnyilik_a_hisztogramdobozon_at() -> Result<(), String> {
    // A hisztogramdoboz (y 427-571) felső része mögött a 11. csempe közepe áll.
    // Valódi kattintás a doboz területére: a csempe effektje megnyílik, ahogy a
    // PicasaPyban. A doboz egér területe korábban elnyelte a kattintást, és a
    // rács vágása mellett sem nyílt meg, ezért ez a próba ott piros (#800).
    let (alap, foto) = egy_kepes_album("800-csempe-dobozon-at")?;
    let album = alap.0.join("album");
    std::thread::spawn(move || -> Result<(), String> {
        let mut p = Proba::uj(&album, &[foto])?;
        megnyit(&mut p)?;
        fulre(&mut p, 2)?;
        kattint_csempe(&mut p, 1);
        p.ablak.set_size(PhysicalSize::new(1000, 680));
        let _ = p.rajzol();
        egeret_ravisz(&mut p, 600.0, 500.0);
        let kezdet = allapot(&p);
        let pont = csempe_kozep(10);
        p.kattint(pont.0, pont.1);
        // Nem elég az összesített állapot változása: pontosan a cél csempe, a
        // Fókuszos FF effektje nyílik meg, a saját kulcsával.
        let effekt = p.app.global::<EffektAllapot>();
        let cel_nyitva =
            effekt.get_param_panel_nyitva() && effekt.get_param_panel_kulcs() == "radsat";
        if !cel_nyitva && !lanc(&p).contains("radsat") {
            return Err(format!(
                "a doboz alatti cél csempe effektje nem nyílt meg a(z) {pont:?} ponton: \
                 kezdet [{kezdet}], kattintás után [{}]",
                allapot(&p)
            ));
        }
        Ok(())
    })
    .join()
    .map_err(|_| "a próba szála pánikolt".to_owned())?
}
