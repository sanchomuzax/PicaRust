//! A néző sima görgője lapoz, a PicasaPy `wheelStep` szerint (#964).
//!
//! A lapozás a felső sáv gombjának útján megy (`nezo-lapozas`), ezért a nyitott eszköz, a
//! mentési kérdés és a mappa eleje-vége ugyanúgy viselkedik. Külön callback kell hozzá: a
//! lapozás a nyitott eszközt a `szerkeszto-esemeny` újrahívásával zárja, a Slint pedig a saját
//! kezelőjéből újrahívott callbacket eldobja.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use slint::ComponentHandle;

use crate::felulet_generalt::{NezoNagyitasAllapot, SzovegAllapot};
use crate::racsmodell::Allapot;
use crate::{AppWindow, VagasAllapot};

/// Egy görgőfogás a Slint `delta-y` egységében (a PicasaPy `angleDelta` 120 egysége).
const FOGAS: f32 = 60.0;

/// Az egész fogásig gyűjtő maradék. Irányváltáskor, képváltáskor és a néző bezárásakor sem
/// nullázódik, mint a PicasaPy `wheelAccum`-ja.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Gorgogyujto(f32);

impl Gorgogyujto {
    /// Az új gyűjtő és a lépések száma: pozitív előre (lefelé görgetés), negatív vissza.
    fn gorget(self, delta: f32) -> (Self, i32) {
        if !delta.is_finite() {
            return (self, 0);
        }
        let osszeg = self.0 + delta;
        let fogas = (osszeg / FOGAS).trunc();
        (Self(osszeg - fogas * FOGAS), -(fogas as i32))
    }
}

/// Nyitott párbeszéd vagy lenyíló alatt a görgő nem lapoz. A nyitott menüt a menü saját
/// teljes ablakos rétege fogja el (`menusor.slint`).
fn lapozhato(app: &AppWindow) -> bool {
    app.get_nezo_nyitva()
        && !app.get_masik_parbeszed_nyitva()
        && !app.global::<VagasAllapot>().get_lista_nyitva()
        && app.global::<SzovegAllapot>().get_szinvalaszto_nyitva() == 0
}

/// A sima görgő bekötése.
pub(super) fn bekot(app: &AppWindow, allapot: &Rc<RefCell<Allapot>>) {
    let (gyenge, allapot) = (app.as_weak(), Rc::clone(allapot));
    let gyujto = Cell::new(Gorgogyujto::default());
    app.global::<NezoNagyitasAllapot>()
        .on_gorgo_lapozas(move |delta| {
            let Some(app) = gyenge.upgrade() else { return };
            if !lapozhato(&app) {
                return;
            }
            let (uj, lepesek) = gyujto.get().gorget(delta);
            gyujto.set(uj);
            // a görgővel való lapozás is kézi lapozás: a Ctrl+F9 léptetést megállítja,
            // az első képen is, mint a PicasaPy `previous()`; a küszöb alatti delta
            // viszont csak gyűlik, nem állít meg semmit (#1001)
            if lepesek != 0 {
                crate::menusor_felulet::leptetes_leall();
            }
            for _ in 0..lepesek.unsigned_abs() {
                let elozo = allapot.borrow().nezett;
                app.invoke_nezo_lapozas(lepesek.signum());
                // a mappa végén és a mentési kérdésnél nincs több lépés
                if allapot.borrow().nezett == elozo || !lapozhato(&app) {
                    break;
                }
            }
        });
}

#[cfg(test)]
mod tesztek {
    use super::*;

    fn lepesek(deltak: &[f32]) -> (Vec<i32>, f32) {
        let mut gyujto = Gorgogyujto::default();
        let lepesek = deltak
            .iter()
            .map(|&delta| {
                let (uj, lepes) = gyujto.gorget(delta);
                gyujto = uj;
                lepes
            })
            .collect();
        (lepesek, gyujto.0)
    }

    #[test]
    fn gorgo_egy_fogas_le_egy_lepes_elore_fel_egy_vissza() {
        assert_eq!(lepesek(&[-60.0, 60.0]), (vec![1, -1], 0.0));
    }

    #[test]
    fn gorgo_a_maradek_iranyvaltaskor_is_osszeadodik() {
        assert_eq!(lepesek(&[-40.0, 20.0, -40.0]), (vec![0, 0, 1], 0.0));
    }

    #[test]
    fn gorgo_tobb_fogas_egy_esemenyben_tobb_lepes_a_maradek_marad() {
        assert_eq!(lepesek(&[-150.0]), (vec![2], -30.0));
        assert_eq!(lepesek(&[150.0]), (vec![-2], 30.0));
    }

    #[test]
    fn gorgo_nem_veges_elmozdulas_nem_rontja_el_a_gyujtot() {
        assert_eq!(
            lepesek(&[-30.0, f32::NAN, f32::INFINITY, -30.0]),
            (vec![0, 0, 0, 1], 0.0)
        );
    }
}
