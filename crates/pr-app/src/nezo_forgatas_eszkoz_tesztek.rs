//! Az egeres eszközök elforgatott képen (#683): a kattintás és a keret a látott helyre esik, a
//! koordináta pedig a forgatás előtti képé, mint a PicasaPyban.
//!
//! Minden próba 600x400-as fotót nyit `rotate(1)` állásban: a látott kép 304x456, a bal felső
//! sarka (488, 89). Látott (u, v) pont forrásbeli helye: x = v, y = 1 - u.

use std::cell::RefCell;
use std::rc::Rc;

use slint::Model as _;

use super::*;
use crate::szerkeszto_vagas::rect64_dekodol;
use crate::{EffektAllapot, EffektParamAdat, FinomAllapot, VorosszemAllapot};

struct Elforgatva {
    p: Proba,
    alap: crate::kepernyokep::racs_tesztek::TesztMappa,
}

impl Elforgatva {
    fn megnyit(nev: &str) -> Result<Self, String> {
        let (alap, fotok) = forgatas_album(nev, &negyedes(600, 400), &["rotate=rotate(1)\r\n"])?;
        let mut p = Proba::uj(&alap.0.join("album"), &fotok)?;
        megnyit(&mut p, 0)?;
        let _ = p.rajzol();
        Ok(Self { p, alap })
    }
}

fn kozel(kapott: f32, vart: f32, mit: &str) -> Result<(), String> {
    if (kapott - vart).abs() <= 0.01 {
        return Ok(());
    }
    Err(format!("{mit}: {kapott}, várt: {vart}"))
}

/// A vágókeret forrásbeli bal, felső, szélesség és magasság értéke.
fn keret(p: &Proba, vart: [f32; 4], mikor: &str) -> Result<(), String> {
    let v = p.app.global::<VagasAllapot>();
    let kapott = [
        v.get_sel_bal(),
        v.get_sel_felso(),
        v.get_sel_szel(),
        v.get_sel_mag(),
    ];
    for (i, nev) in ["bal", "felső", "szélesség", "magasság"].iter().enumerate() {
        kozel(kapott[i], vart[i], &format!("{mikor}, {nev}"))?;
    }
    Ok(())
}

fn feher(keppont: &Rgb<u8>) -> bool {
    keppont.0.iter().all(|&c| c > 225)
}

#[test]
fn a_vagas_kerete_elforgatott_kepen_a_forras_koordinatait_irja_683() -> Result<(), String> {
    let mut e = Elforgatva::megnyit("683-vagas")?;
    let ini = e.alap.0.join("album").join(".picasa.ini");
    let p = &mut e.p;
    // Vágás csempe
    p.kattint(59.0, 152.0);
    p.varj("vágás panel", |p| {
        p.app.get_szerkeszto_allapot().aktiv_eszkoz == "crop"
    })?;
    let _ = p.rajzol();

    // a látott (0,25; 0,25) - (0,5; 0,75) téglalap
    p.huz(564.0, 203.0, 640.0, 431.0);
    keret(p, [0.25, 0.5, 0.5, 0.25], "húzás")?;
    let kep = p.rajzol();
    for x in [565_u32, 639] {
        assert!(
            feher(kep.get_pixel(x, 260)),
            "a keret a látott helyen rajzolódik: ({x}, 260) {:?}",
            kep.get_pixel(x, 260)
        );
    }

    // a jobb alsó sarok fogantyúja: a látott szélesség 0,5-re nő
    p.huz(640.0, 431.0, 716.0, 431.0);
    keret(p, [0.25, 0.25, 0.5, 0.5], "sarokfogantyú")?;

    // mozgatás 30 képponttal jobbra: a forrásban felfelé
    p.huz(640.0, 317.0, 670.0, 317.0);
    let elcsuszas = 30.0 / 304.0;
    keret(p, [0.25, 0.25 - elcsuszas, 0.5, 0.5], "mozgatás")?;

    // Alkalmaz: az ini-be a forgatás előtti kép koordinátái kerülnek
    p.kattint(88.0, 413.0);
    p.varj("a vágás mentése", |_| {
        std::fs::read_to_string(&ini).is_ok_and(|s| s.contains("crop=rect64("))
    })?;
    let mentett = std::fs::read_to_string(&ini).map_err(|h| h.to_string())?;
    let ertek = mentett
        .lines()
        .find_map(|sor| sor.strip_prefix("crop="))
        .ok_or("nincs crop= sor")?;
    let mentett_keret = rect64_dekodol(ertek).ok_or("a crop= érték nem dekódolható")?;
    let elcsuszas = f64::from(elcsuszas);
    for (kapott, vart) in [
        (mentett_keret.bal, 0.25),
        (mentett_keret.felso, 0.25 - elcsuszas),
        (mentett_keret.jobb, 0.75),
        (mentett_keret.also, 0.75 - elcsuszas),
    ] {
        assert!((kapott - vart).abs() < 0.005, "{ertek}: {kapott} != {vart}");
    }
    assert!(mentett.contains("rotate=rotate(1)"), "{mentett}");
    Ok(())
}

#[test]
fn a_retusalas_celja_elforgatott_kepen_a_forrasra_esik_683() -> Result<(), String> {
    let mut e = Elforgatva::megnyit("683-retus")?;
    let p = &mut e.p;
    p.kattint(59.0, 280.0);
    p.varj("retusálás panel", |p| {
        p.app.get_szerkeszto_allapot().aktiv_eszkoz == "retouch"
    })?;
    let _ = p.rajzol();
    p.kattint(564.0, 203.0);
    let allapot = p.app.get_szerkeszto_allapot();
    assert!(allapot.retouch_cel_van);
    kozel(allapot.retouch_cel_x, 0.25, "cél x")?;
    kozel(allapot.retouch_cel_y, 0.75, "cél y")?;
    // a 600x400-as forrás a látott 304x456-os képen 0,76-szoros
    kozel(allapot.retouch_nagyitas, 0.76, "nagyítás")?;

    // a cél gyűrűje a látott helyen marad akkor is, ha az egér odébb megy
    p.app.window().dispatch_event(WindowEvent::PointerMoved {
        position: LogicalPosition::new(700.0, 400.0),
    });
    let kep = p.rajzol();
    let gyuru = (543..=547_u32).any(|x| feher(kep.get_pixel(x, 203)));
    assert!(gyuru, "a célgyűrű bal széle a (545, 203) körül látszik");
    Ok(())
}

#[test]
fn a_vorosszem_kijelolese_elforgatott_kepen_a_forrasra_esik_683() -> Result<(), String> {
    let mut e = Elforgatva::megnyit("683-vorosszem")?;
    let modell = e.alap.0.join("nincs-ilyen-modell.onnx");
    let p = &mut e.p;
    if let Some(munkas) = &p.kezelo.szerkeszto_munkas {
        munkas.modell_beallitasa(modell);
    }
    p.kattint(221.0, 152.0);
    p.varj("vörösszem panel", |p| {
        p.app.get_szerkeszto_allapot().aktiv_eszkoz == "redeye"
            && p.app.global::<VorosszemAllapot>().get_talalt() >= 0
    })?;
    let elotte = p.rajzol();
    // a látott (0,25; 0,25) - (0,5; 0,5) téglalap
    p.huz(564.0, 203.0, 640.0, 317.0);
    p.varj("kézi régió", |p| {
        p.app.global::<VorosszemAllapot>().get_regiok().row_count() == 1
    })?;
    let regio = p
        .app
        .global::<VorosszemAllapot>()
        .get_regiok()
        .row_data(0)
        .ok_or("nincs régió")?;
    kozel(regio.x, 0.25, "régió x")?;
    kozel(regio.y, 0.5, "régió y")?;
    kozel(regio.szel, 0.25, "régió szélesség")?;
    kozel(regio.mag, 0.25, "régió magasság")?;
    let utana = p.rajzol();
    let keret_latszik =
        (563..=566_u32).any(|x| utana.get_pixel(x, 260) != elotte.get_pixel(x, 260));
    assert!(
        keret_latszik,
        "a kézi keret bal széle a látott helyen rajzolódik"
    );
    Ok(())
}

/// A visszahívások által kapott forráskoordináták.
type Pontok = Rc<RefCell<Vec<(f32, f32)>>>;

fn utolso(pontok: &Pontok, vart: (f32, f32), mit: &str) -> Result<(), String> {
    let (x, y) = pontok
        .borrow()
        .last()
        .copied()
        .ok_or_else(|| format!("{mit}: nem érkezett pont"))?;
    kozel(x, vart.0, &format!("{mit} x"))?;
    kozel(y, vart.1, &format!("{mit} y"))
}

#[test]
fn a_pipettak_es_a_fokuszpont_a_forras_pontjat_kapjak_683() -> Result<(), String> {
    let mut e = Elforgatva::megnyit("683-pipetta")?;
    let p = &mut e.p;
    let pontok: Pontok = Rc::default();

    let gyujto = Rc::clone(&pontok);
    p.app
        .global::<FinomAllapot>()
        .on_minta(move |x, y| gyujto.borrow_mut().push((x, y)));
    p.app.global::<FinomAllapot>().set_pipetta_aktiv(true);
    p.app.global::<EffektAllapot>().set_ful(1);
    let _ = p.rajzol();
    p.kattint(564.0, 203.0);
    utolso(&pontok, (0.25, 0.75), "színpipetta")?;

    let effekt = p.app.global::<EffektAllapot>();
    let gyujto = Rc::clone(&pontok);
    effekt.on_param_minta(move |_, x, y| gyujto.borrow_mut().push((x, y)));
    effekt.set_param_panel_nyitva(true);
    effekt.set_param_pipetta_cel(0);
    let _ = p.rajzol();
    p.kattint(640.0, 203.0);
    utolso(&pontok, (0.25, 0.5), "effektpipetta")?;

    // a fókuszpont a forrás (0,25; 0,75) pontján áll, vagyis a látott (0,25; 0,25) helyen
    let effekt = p.app.global::<EffektAllapot>();
    let gyujto = Rc::clone(&pontok);
    effekt.on_param_puck(move |x, y| gyujto.borrow_mut().push((x, y)));
    let adat = |ertek| EffektParamAdat {
        maximum: 1.0,
        ertek,
        ..EffektParamAdat::default()
    };
    effekt.set_param_panel_kulcs("radblur".into());
    effekt.set_parameterek(ModelRc::from(Rc::new(VecModel::from(vec![
        adat(0.25),
        adat(0.75),
    ]))));
    let kep = p.rajzol();
    assert!(
        feher(kep.get_pixel(564, 203)),
        "a fókuszpont a látott helyen: {:?}",
        kep.get_pixel(564, 203)
    );
    p.kattint(640.0, 203.0);
    utolso(&pontok, (0.25, 0.5), "fókuszpont")
}
