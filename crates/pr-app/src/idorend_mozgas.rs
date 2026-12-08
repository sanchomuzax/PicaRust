//! Az Időrend körhintájának mozgása (#380) a PicasaPy `TimelineView.qml` állapotgépe és a
//! `timeline_motion.py` mért állandói szerint. Az időt másodpercben a hívó adja, itt nincs óra.
//!
//! A menete: nyílra, lapozógombra, görgőre egy lépés 2 másodperc, kártyakattintásra és a
//! dátumsáv elengedésére a célig 4 másodperc. A kijelölés csak a megálláskor vált, utána a
//! háttér és a fejléc 1,4 másodperc alatt úszik át.
//!
//! Nincs itt: a körhinta egérrel húzása és kifutása.

use super::geometria::{fokusz_parameter, gorbe_pontja, FOKUSZ_X, KARTYA_LEPES};

/// Ennél kisebb haladásnál az új réteg és a fejléc még nem látszik (`_ALPHA_THRESHOLD`).
const ALFA_KUSZOB: f64 = 0.680_000_007_152_557_4;
const ALFA_SAV: f64 = 0.319_999_992_847_442_6;
/// Az animátor ennyivel az idő előtt jár.
const ELORETARTAS_MP: f64 = 0.02;
const LEPES_MP: f64 = 2.0;
const UGRAS_MP: f64 = 4.0;
/// A háttér átúszása (`backgroundFadeDurationMs`).
const ATUSZAS_MP: f64 = 1.4;

/// A `slideshow_easing`: gyorsan indul, hosszan fékez.
pub(super) fn easing(haladas: f64) -> f64 {
    if haladas <= 0.0 {
        return 0.0;
    }
    if haladas >= 1.0 {
        return 1.0;
    }
    let g = |ertek: f64| {
        if ertek < 1.0 {
            ertek - 1.0 + (-ertek).exp()
        } else {
            let elso = (-1.0_f64).exp();
            elso + (1.0 - elso) * (1.0 - (-(ertek - 1.0)).exp())
        }
    };
    g(8.0 * haladas) / g(8.0)
}

/// Az átmenet alfája 0..=256 között (`frame_transforms`).
pub(super) fn atmenet_alfa(haladas: f64) -> u16 {
    if haladas > ALFA_KUSZOB {
        (256.0 * (haladas - ALFA_KUSZOB) / ALFA_SAV).clamp(0.0, 256.0) as u16
    } else {
        0
    }
}

/// A fejléc átlátszatlansága 0..=1 között (`timeline_text_alphas`).
pub(super) fn felirat_alfa(alfa: u16) -> f32 {
    (u32::from(alfa) * 255 / 256) as f32 / 255.0
}

/// Egy elindított elmozdulás; az egyidejűek összeadódnak.
#[derive(Debug, Clone, Copy)]
struct Rekord {
    delta: f64,
    kezdet: f64,
    tartam: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fazis {
    Nyugalom,
    Palya,
    Atuszas,
}

/// A körhinta állapota.
#[derive(Debug)]
pub(super) struct Mozgas {
    darab: usize,
    fokusz: f64,
    eltolas: f64,
    alap: f64,
    utolso: f64,
    rekordok: Vec<Rekord>,
    fazis: Fazis,
    inditva: f64,
    tartam: f64,
    haladas: f64,
    kijelolt: usize,
    elozo: usize,
}

impl Mozgas {
    /// Álló körhinta az első kártyán.
    pub(super) fn uj(darab: usize) -> Self {
        let fokusz = fokusz_parameter();
        Self {
            darab,
            fokusz,
            eltolas: fokusz,
            alap: fokusz,
            utolso: fokusz,
            rekordok: Vec::new(),
            fazis: Fazis::Nyugalom,
            inditva: 0.0,
            tartam: 0.0,
            haladas: 1.0,
            kijelolt: 0,
            elozo: 0,
        }
    }

    /// A sáv eltolása a görbén.
    pub(super) fn eltolas(&self) -> f64 {
        self.eltolas
    }

    /// A kijelölt kártya; mozgás közben még a régi.
    pub(super) fn kijelolt(&self) -> usize {
        self.kijelolt
    }

    /// Az átúszás előző kártyája; álló helyzetben a kijelölt.
    pub(super) fn elozo(&self) -> usize {
        self.elozo
    }

    pub(super) fn alfa(&self) -> u16 {
        atmenet_alfa(self.haladas)
    }

    /// Igaz, amíg ütemet kér.
    pub(super) fn mozog(&self) -> bool {
        self.fazis != Fazis::Nyugalom
    }

    /// Egy lépés előre (`irany` pozitív) vagy hátra.
    pub(super) fn lep(&mut self, irany: isize, most: f64) {
        if self.darab == 0 {
            return;
        }
        self.palyara();
        self.frissit(most);
        let delta = -(irany.signum() as f64) * KARTYA_LEPES;
        self.indit(delta, LEPES_MP, most);
    }

    /// A kért kártyára visz; hamis, ha már ott áll.
    pub(super) fn ide(&mut self, cel: usize, most: f64) -> bool {
        let Some(utolso) = self.darab.checked_sub(1) else {
            return false;
        };
        let cel = cel.min(utolso);
        if cel == self.kijelolt && self.fazis == Fazis::Nyugalom {
            return false;
        }
        self.palyara();
        self.frissit(most);
        let celhely = self.szorit(self.fokusz - cel as f64 * KARTYA_LEPES);
        let delta = celhely - self.animator_helye(most);
        self.indit(delta, UGRAS_MP, most);
        true
    }

    /// Egérlenyomás és felengedés a körhintán: a mozgás ott marad, ahol tart. A megállás
    /// kijelölését adja vissza.
    pub(super) fn megall(&mut self, most: f64) -> usize {
        match self.fazis {
            Fazis::Palya => self.frissit(most),
            Fazis::Atuszas => self.atuszas_vege(),
            Fazis::Nyugalom => {}
        }
        self.palya_vege(most)
    }

    /// Egy képkocka. Ha a körhinta most állt meg, az új kijelölést adja.
    pub(super) fn utem(&mut self, most: f64) -> Option<usize> {
        match self.fazis {
            Fazis::Nyugalom => None,
            Fazis::Palya => {
                self.frissit(most);
                self.haladas = easing((most - self.inditva) / self.tartam);
                let fut = self
                    .rekordok
                    .iter()
                    .any(|r| most + ELORETARTAS_MP < r.kezdet + r.tartam);
                (!fut).then(|| self.palya_vege(most))
            }
            Fazis::Atuszas => {
                let arany = ((most - self.inditva) / ATUSZAS_MP).clamp(0.0, 1.0);
                self.haladas = ALFA_KUSZOB + ALFA_SAV * arany;
                if arany >= 1.0 {
                    self.atuszas_vege();
                }
                None
            }
        }
    }

    fn szorit(&self, eltolas: f64) -> f64 {
        if self.darab <= 1 {
            return self.fokusz;
        }
        let also = self.fokusz - (self.darab - 1) as f64 * KARTYA_LEPES;
        eltolas.clamp(also, self.fokusz)
    }

    fn palyara(&mut self) {
        if self.fazis == Fazis::Atuszas {
            self.atuszas_vege();
        }
        if self.fazis == Fazis::Palya {
            return;
        }
        self.fazis = Fazis::Palya;
        self.alap = self.eltolas;
        self.utolso = self.eltolas;
        self.rekordok.clear();
        self.elozo = self.kijelolt;
        self.haladas = 0.0;
    }

    fn indit(&mut self, delta: f64, tartam: f64, most: f64) {
        self.rekordok.push(Rekord {
            delta,
            kezdet: most,
            tartam,
        });
        self.tartam = tartam;
        self.inditva = most;
    }

    fn animator_helye(&self, most: f64) -> f64 {
        self.rekordok.iter().fold(self.alap, |hely, r| {
            hely + easing((most + ELORETARTAS_MP - r.kezdet) / r.tartam) * r.delta
        })
    }

    /// Az eltolás az animátor változását követi, a sáv két végén megállítva.
    fn frissit(&mut self, most: f64) {
        if self.rekordok.is_empty() {
            return;
        }
        let hely = self.animator_helye(most);
        let valtozas = hely - self.utolso;
        self.utolso = hely;
        self.eltolas = self.szorit(self.eltolas + valtozas);
    }

    /// A fókuszhoz legközelebbi kártya; azonos távolságnál a kisebb index.
    fn fokuszban(&self) -> usize {
        (0..self.darab)
            .map(|i| {
                let hely = gorbe_pontja(i as f64 * KARTYA_LEPES + self.eltolas);
                (i, (hely.x - FOKUSZ_X).abs())
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map_or(0, |(i, _)| i)
    }

    fn palya_vege(&mut self, most: f64) -> usize {
        self.eltolas = self.szorit(self.eltolas);
        self.rekordok.clear();
        let uj = self.fokuszban();
        if uj == self.kijelolt {
            self.atuszas_vege();
        } else {
            self.elozo = self.kijelolt;
            self.kijelolt = uj;
            self.fazis = Fazis::Atuszas;
            self.inditva = most;
            self.haladas = ALFA_KUSZOB;
        }
        uj
    }

    fn atuszas_vege(&mut self) {
        self.elozo = self.kijelolt;
        self.haladas = 1.0;
        self.fazis = Fazis::Nyugalom;
    }
}

#[cfg(test)]
#[path = "idorend_mozgas_tesztek.rs"]
mod tesztek;
