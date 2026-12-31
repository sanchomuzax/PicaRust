//! A diavetítés képernyő-átmeneteinek állapota és időalapú léptetése (#403).

#[cfg(not(test))]
pub(crate) mod ora {
    use std::sync::OnceLock;
    use std::time::Instant;

    pub(crate) fn most() -> f64 {
        static KEZDET: OnceLock<Instant> = OnceLock::new();
        KEZDET.get_or_init(Instant::now).elapsed().as_secs_f64()
    }
}

#[cfg(test)]
pub(crate) mod ora {
    use std::cell::Cell;

    thread_local!(static MOST: Cell<f64> = const { Cell::new(0.0) });

    pub(crate) fn most() -> f64 {
        MOST.with(Cell::get)
    }

    pub(crate) fn leptet(mp: f64) {
        MOST.with(|most| most.set(most.get() + mp));
    }
}

use slint::{ComponentHandle, Image};

use crate::diavetites::dissolve_alpha256;
use crate::{AppWindow, DiavetitesAllapot};

const NEM_DISSOLVE_ATMENET_MS: f64 = 500.0;
const NORMAL_DISSOLVE_MS: f64 = 1000.0;
/// A fátyollal átvezetett átmenet: fél átmenet fel, fél tartás, fél le.
const FATYOL_MS: f64 = 750.0;

fn atvezetes_fatyollal(kulcs: &str) -> bool {
    matches!(kulcs, "dissolveblack" | "dissolvewhite")
}

#[derive(Debug, Clone)]
pub(super) struct AtmenetAllapot {
    kulcs: &'static str,
    kezdve: f64,
    hossz_ms: f64,
    gorbes_dissolve: bool,
    pub(super) cimkartya: bool,
    elozo_kep: Image,
}

impl AtmenetAllapot {
    pub(super) fn indit(
        app: &AppWindow,
        kulcs: &'static str,
        elozo_kep: Image,
        masodperc: u8,
        idorendbol: bool,
        cimkartya: bool,
    ) -> Option<Self> {
        let f = app.global::<DiavetitesAllapot>();
        f.set_fatyol_opacitas(0.0);
        if kulcs == "cut" {
            f.set_atmenet_fut(false);
            f.set_elozo_opacitas(0.0);
            f.set_kep_opacitas(1.0);
            f.set_kep_eltolas_x(0.0);
            f.set_elozo_eltolas_x(0.0);
            f.set_kep_skala(1.0);
            return None;
        }
        let mp = f64::from(masodperc);
        let gorbes_dissolve = kulcs == "dissolve" && (idorendbol || cimkartya);
        let hossz_ms = if kulcs == "dissolve" {
            if gorbes_dissolve {
                (1000.0 * mp / 1.5).round().max(1.0)
            } else {
                NORMAL_DISSOLVE_MS
            }
        } else if kulcs == "kenburns" {
            (mp * 1000.0).max(1.0)
        } else if atvezetes_fatyollal(kulcs) {
            FATYOL_MS
        } else {
            NEM_DISSOLVE_ATMENET_MS
        };

        f.set_elozo_kep(elozo_kep.clone());
        f.set_elozo_opacitas(1.0);
        f.set_elozo_eltolas_x(0.0);
        f.set_kep_eltolas_x(if kulcs == "pushright" { -1.0 } else { 0.0 });
        f.set_kep_opacitas(match kulcs {
            "dissolve" | "wiperight" | "circleout" | "rect" => 0.0,
            _ => 1.0,
        });
        f.set_kep_skala(match kulcs {
            "circleout" => 0.18,
            "rect" => 0.72,
            _ => 1.0,
        });
        f.set_fatyol_feher(kulcs == "dissolvewhite");
        f.set_cimkartya_feluszas(cimkartya);
        f.set_atmenet_fut(true);

        Some(Self {
            kulcs,
            kezdve: ora::most(),
            hossz_ms,
            gorbes_dissolve,
            cimkartya,
            elozo_kep,
        })
    }

    /// Frissíti a Slint tulajdonságokat az eltelt idő alapján; igazat ad, ha az átmenet véget ért.
    pub(super) fn utem(&self, app: &AppWindow, masodperc: u8) -> bool {
        let eltelt_ms = (ora::most() - self.kezdve).max(0.0) * 1000.0;
        let p = (eltelt_ms / self.hossz_ms).clamp(0.0, 1.0) as f32;
        let f = app.global::<DiavetitesAllapot>();
        match self.kulcs {
            "dissolve" => {
                let alfa = if self.gorbes_dissolve {
                    f32::from(dissolve_alpha256(eltelt_ms / 1000.0, f64::from(masodperc))) / 256.0
                } else {
                    p
                };
                f.set_kep_opacitas(alfa);
                f.set_elozo_opacitas(1.0);
            }
            "wiperight" => {
                f.set_elozo_eltolas_x(-p);
                f.set_elozo_opacitas(1.0);
                f.set_kep_opacitas(p);
            }
            "pushright" => {
                f.set_elozo_eltolas_x(p);
                f.set_kep_eltolas_x(p - 1.0);
                f.set_elozo_opacitas(1.0);
                f.set_kep_opacitas(1.0);
            }
            "circleout" => {
                f.set_kep_skala(0.18 + 0.82 * p);
                f.set_kep_opacitas(p);
                f.set_elozo_opacitas(1.0 - p);
            }
            "rect" => {
                f.set_kep_skala(0.72 + 0.28 * p);
                f.set_kep_opacitas(p);
                f.set_elozo_opacitas(1.0 - p);
            }
            "kenburns" => {
                let eltunas = (1.0 - eltelt_ms / NEM_DISSOLVE_ATMENET_MS).clamp(0.0, 1.0) as f32;
                f.set_kep_skala(1.0 + 0.12 * p);
                f.set_elozo_opacitas(eltunas);
                f.set_kep_opacitas(1.0);
            }
            "dissolveblack" | "dissolvewhite" => {
                // PicasaPy: a kimenő kép elhalványul, a fátyol felúszik, megáll, lefut
                let elozo = (1.0 - eltelt_ms / NEM_DISSOLVE_ATMENET_MS).clamp(0.0, 1.0);
                let fel = eltelt_ms / (NEM_DISSOLVE_ATMENET_MS / 2.0);
                let le = (self.hossz_ms - eltelt_ms) / (NEM_DISSOLVE_ATMENET_MS / 2.0);
                f.set_elozo_opacitas(elozo as f32);
                f.set_kep_opacitas(1.0);
                f.set_fatyol_opacitas(fel.min(le).clamp(0.0, 1.0) as f32);
            }
            _ => {}
        }
        if p >= 1.0 {
            let _ = &self.elozo_kep;
            if self.cimkartya {
                f.set_cimkartya_feluszas(false);
            }
            f.set_atmenet_fut(false);
            f.set_elozo_opacitas(0.0);
            f.set_fatyol_opacitas(0.0);
            f.set_elozo_kep(Image::default());
            f.set_elozo_eltolas_x(0.0);
            f.set_kep_eltolas_x(0.0);
            f.set_kep_opacitas(1.0);
            f.set_kep_skala(1.0);
            return true;
        }
        false
    }
}
