//! A kétképes nézet előtti eszközlezárás (#955): a módosult eszközről a kérdés dönt, és a
//! válasz a saját Alkalmaz vagy Mégse útján mindig lezárja. A Kiegyenesítés nem zárul le:
//! mód- és A/B fókuszváltáskor nyitva marad (PicasaPy-mérés).

use std::sync::atomic::Ordering;

use slint::ComponentHandle;

use super::{kerdest_nyit, Folytatas, Kornyezet, ALLAS};
use crate::szerkeszto::Szerkeszto;
use crate::{AppWindow, SzovegAllapot, VagasAllapot, VorosszemAllapot};

/// Nyitott és módosult-e a modális eszköz (PicasaPy `_nyitottEszkozModosult`).
pub(super) fn modosult(app: &AppWindow, szerkeszto: &Szerkeszto) -> bool {
    match szerkeszto.aktiv_eszkoz() {
        "crop" => vagas_modosult(app, szerkeszto),
        "retouch" => {
            szerkeszto.retouch_alkalmazhato() || app.get_szerkeszto_allapot().retouch_cel_van
        }
        "text" => app.global::<SzovegAllapot>().get_van_hely(),
        "redeye" => slint::Model::row_count(&app.global::<VorosszemAllapot>().get_regiok()) > 0,
        _ => false,
    }
}

/// A vágás akkor módosult, ha a kijelölés eltér a megnyitáskoritól (a mentett vágástól).
fn vagas_modosult(app: &AppWindow, szerkeszto: &Szerkeszto) -> bool {
    let vagas = app.global::<VagasAllapot>();
    let most = vagas.get_sel_van().then(|| {
        [
            vagas.get_sel_bal(),
            vagas.get_sel_felso(),
            vagas.get_sel_szel(),
            vagas.get_sel_mag(),
        ]
    });
    let nyito = szerkeszto.hatalyos_keret().map(|keret| {
        [
            keret.bal as f32,
            keret.felso as f32,
            keret.szelesseg() as f32,
            keret.magassag() as f32,
        ]
    });
    match (most, nyito) {
        (None, None) => false,
        (Some(most), Some(nyito)) => most
            .iter()
            .zip(nyito)
            .any(|(egy, masik)| (egy - masik).abs() > 0.001),
        _ => true,
    }
}

/// `true`, ha a hívó most folytathat. Módosítatlan eszköz csendben, elvetéssel zárul.
pub(super) fn kapu(k: &Kornyezet, app: &AppWindow, folytatas: Folytatas, megsevel: bool) -> bool {
    let modosult = modosult(app, &k.szerkeszto.borrow());
    if !modosult {
        lezar(k, app, false);
        return true;
    }
    if ALLAS.with(|allas| allas.borrow().ne_kerdezzen_eszkoz.load(Ordering::Relaxed)) {
        lezar(k, app, true);
        return true;
    }
    ALLAS.with(|allas| allas.borrow_mut().folytatas = Some(folytatas));
    kerdest_nyit(app, if megsevel { 2 } else { 1 });
    false
}

/// A nyitott eszközt a saját Alkalmaz vagy Mégse útján zárja le.
pub(super) fn lezar(k: &Kornyezet, app: &AppWindow, alkalmaz: bool) {
    let eszkoz = k.szerkeszto.borrow().aktiv_eszkoz().to_owned();
    let esemeny = |muvelet: &str| {
        app.invoke_szerkeszto_esemeny(format!("{eszkoz}-{muvelet}").into(), 0.0);
    };
    let vagas = app.global::<VagasAllapot>();
    match eszkoz.as_str() {
        "crop" if alkalmaz && vagas.get_sel_van() => vagas.invoke_elfogad(
            vagas.get_sel_bal(),
            vagas.get_sel_felso(),
            vagas.get_sel_bal() + vagas.get_sel_szel(),
            vagas.get_sel_felso() + vagas.get_sel_mag(),
            false,
        ),
        "crop" if alkalmaz => esemeny("empty"),
        "crop" => esemeny("cancel"),
        "retouch" | "text" | "redeye" => {
            esemeny(if alkalmaz { "apply" } else { "cancel" });
            // a saját út nyitva hagyhatja (üres felirat, csak függő célpont): a Mégse zárja,
            // Retusálásnál a második (az első csak a függő célpontot dobja el)
            for _ in 0..2 {
                if k.szerkeszto.borrow().aktiv_eszkoz() != eszkoz {
                    break;
                }
                esemeny("cancel");
            }
        }
        _ => {}
    }
}
