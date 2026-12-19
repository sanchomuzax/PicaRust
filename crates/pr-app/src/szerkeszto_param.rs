//! Paraméteres effektek piszkozatkezelése és láncba írása.

use super::Szerkeszto;
use crate::effekt_parameterek::{self, AlapertekKeplet, Fajta, ParamLeiras, TartomanyKeplet};

#[derive(Clone)]
enum ParamErtek {
    Szam(f64),
    Jelolo(bool),
    Szin(String),
}

#[derive(Clone)]
struct FeloldottParam {
    leiras: &'static ParamLeiras,
    minimum: f64,
    maximum: f64,
    ertek: ParamErtek,
}

pub(super) struct EffektPiszkozat {
    kulcs: String,
    filter_nev: String,
    alap_lanc: String,
    parameterek: Vec<FeloldottParam>,
}

pub(crate) struct EffektParamAllapot {
    pub(crate) kulcs: &'static str,
    pub(crate) felirat: &'static str,
    pub(crate) fajta: Fajta,
    pub(crate) minimum: f64,
    pub(crate) maximum: f64,
    pub(crate) lepes: f64,
    pub(crate) szam: f64,
    pub(crate) jelolo: bool,
    pub(crate) szin: String,
}

impl Szerkeszto {
    pub(crate) fn effekt_piszkozat_aktiv(&self) -> bool {
        self.effekt_piszkozat.is_some()
    }

    pub(crate) fn effekt_piszkozat_nev(&self) -> Option<String> {
        let piszkozat = self.effekt_piszkozat.as_ref()?;
        Some(
            crate::effekt_katalogus::csempe_neve(&piszkozat.kulcs)
                .unwrap_or_else(|| piszkozat.kulcs.clone()),
        )
    }

    pub(crate) fn effekt_piszkozat_kulcs(&self) -> Option<&str> {
        self.effekt_piszkozat
            .as_ref()
            .map(|piszkozat| piszkozat.kulcs.as_str())
    }

    pub(crate) fn effekt_piszkozat_parameterei(&self) -> Vec<EffektParamAllapot> {
        self.effekt_piszkozat
            .as_ref()
            .into_iter()
            .flat_map(|piszkozat| piszkozat.parameterek.iter())
            .map(|param| {
                let (szam, jelolo, szin) = match &param.ertek {
                    ParamErtek::Szam(ertek) => (*ertek, false, String::new()),
                    ParamErtek::Jelolo(ertek) => {
                        (if *ertek { 1.0 } else { 0.0 }, *ertek, String::new())
                    }
                    ParamErtek::Szin(ertek) => (0.0, false, ertek.clone()),
                };
                EffektParamAllapot {
                    kulcs: param.leiras.kulcs,
                    felirat: param.leiras.felirat,
                    fajta: param.leiras.fajta,
                    minimum: param.minimum,
                    maximum: param.maximum,
                    lepes: param.leiras.lepes,
                    szam,
                    jelolo,
                    szin,
                }
            })
            .collect()
    }

    pub(crate) fn effekt_piszkozat_kezdese(&mut self, kulcs: &str, bejegyzes: &str) -> bool {
        let leirasok = effekt_parameterek::parameterek(kulcs);
        let Some((filter_nev, _)) = bejegyzes.split_once('=') else {
            return false;
        };
        if leirasok.is_empty() || self.effekt_piszkozat.is_some() {
            return false;
        }
        self.deritofeny_latogatas_lezar();
        let (szelesseg, magassag) = self.eredeti.as_ref().map_or((1600.0, 1200.0), |_| {
            (
                f64::from(self.forras_meret.0),
                f64::from(self.forras_meret.1),
            )
        });
        let parameterek = leirasok
            .iter()
            .map(|leiras| {
                let mut maximum = leiras.maximum;
                if leiras.tartomany_keplet == TartomanyKeplet::KisebbikFele {
                    maximum = szelesseg.min(magassag) / 2.0;
                } else if leiras.tartomany_keplet == TartomanyKeplet::MagassagHatoda {
                    maximum = magassag / 6.0;
                }
                let alap = match leiras.alap_keplet {
                    AlapertekKeplet::Nincs => leiras.alap,
                    AlapertekKeplet::TartomanyKozepen => {
                        (maximum - leiras.minimum) / 2.0 + leiras.minimum
                    }
                    AlapertekKeplet::KisebbikTizede => szelesseg.min(magassag) / 10.0,
                };
                let ertek = match leiras.fajta {
                    Fajta::Szin => ParamErtek::Szin(if kulcs == "ansel" {
                        ansel_mentett_szin(&self.lanc).unwrap_or_else(|| leiras.szin.to_owned())
                    } else {
                        leiras.szin.to_owned()
                    }),
                    Fajta::Jelolo => ParamErtek::Jelolo(alap != 0.0),
                    Fajta::Csuszka | Fajta::Puck => ParamErtek::Szam(alap),
                };
                FeloldottParam {
                    leiras,
                    minimum: leiras.minimum,
                    maximum,
                    ertek,
                }
            })
            .collect();
        self.effekt_piszkozat = Some(EffektPiszkozat {
            kulcs: kulcs.to_ascii_lowercase(),
            filter_nev: filter_nev.to_owned(),
            alap_lanc: self.lanc.clone(),
            parameterek,
        });
        self.verzio = self.verzio.wrapping_add(1);
        true
    }

    pub(crate) fn effekt_piszkozat_lanc(&self) -> Option<String> {
        Some(piszkozat_lanc(self.effekt_piszkozat.as_ref()?))
    }

    pub(crate) fn effekt_piszkozat_csuszka(&mut self, index: usize, ertek: f64) -> Option<String> {
        let param = self.effekt_piszkozat.as_mut()?.parameterek.get_mut(index)?;
        if !szam_param_beallitasa(param, ertek) {
            return None;
        }
        self.effekt_piszkozat_frissult()
    }

    /// A képen húzott fókuszpont két koordinátáját egy előnézeti kéréssel frissíti.
    pub(crate) fn effekt_piszkozat_puck(&mut self, x: f64, y: f64) -> Option<String> {
        let piszkozat = self.effekt_piszkozat.as_mut()?;
        let (elso, tobbi) = piszkozat.parameterek.split_at_mut(1);
        let masodik = tobbi.first_mut()?;
        if !matches!(elso[0].leiras.fajta, Fajta::Csuszka | Fajta::Puck)
            || !matches!(masodik.leiras.fajta, Fajta::Csuszka | Fajta::Puck)
        {
            return None;
        }
        fokusz_koordinata_beallitasa(&mut elso[0], x);
        fokusz_koordinata_beallitasa(masodik, y);
        self.effekt_piszkozat_frissult()
    }

    pub(crate) fn effekt_piszkozat_jelolo(&mut self, index: usize, ertek: bool) -> Option<String> {
        let param = self.effekt_piszkozat.as_mut()?.parameterek.get_mut(index)?;
        if param.leiras.fajta != Fajta::Jelolo {
            return None;
        }
        param.ertek = ParamErtek::Jelolo(ertek);
        self.effekt_piszkozat_frissult()
    }

    pub(crate) fn effekt_piszkozat_szin(&mut self, index: usize, ertek: &str) -> Option<String> {
        let param = self.effekt_piszkozat.as_mut()?.parameterek.get_mut(index)?;
        let hex = ertek.trim().strip_prefix('#').unwrap_or(ertek.trim());
        if param.leiras.fajta != Fajta::Szin
            || hex.len() != 6
            || !hex.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return None;
        }
        param.ertek = ParamErtek::Szin(format!("#{}", hex.to_ascii_lowercase()));
        self.minta_ervenytelenitese();
        self.effekt_piszkozat_frissult()
    }

    fn effekt_piszkozat_frissult(&mut self) -> Option<String> {
        let lanc = piszkozat_lanc(self.effekt_piszkozat.as_ref()?);
        self.verzio = self.verzio.wrapping_add(1);
        Some(lanc)
    }

    pub(crate) fn effekt_piszkozat_vegleges_elonezet(&mut self) -> Option<String> {
        self.effekt_piszkozat_frissult()
    }

    pub(crate) fn effekt_piszkozat_alkalmazasa(&mut self) -> bool {
        let Some(piszkozat) = self.effekt_piszkozat.take() else {
            return false;
        };
        self.minta_ervenytelenitese();
        let lanc = piszkozat_lanc(&piszkozat);
        self.deritofeny_latogatas_lezar();
        self.rogzit(lanc, super::muvelet_neve(&piszkozat.kulcs));
        self.deritofeny_csuszka = super::fill_ertek(&self.lanc).unwrap_or(0.0);
        true
    }

    pub(crate) fn effekt_piszkozat_megse(&mut self) -> Option<String> {
        self.effekt_piszkozat.take()?;
        self.minta_ervenytelenitese();
        self.verzio = self.verzio.wrapping_add(1);
        Some(self.lanc.clone())
    }
}

fn ansel_mentett_szin(lanc: &str) -> Option<String> {
    lanc.split(';').rev().find_map(|bejegyzes| {
        let (nev, ertek) = bejegyzes.split_once('=')?;
        if !nev.eq_ignore_ascii_case("ansel") {
            return None;
        }
        let mut mezok = ertek.split(',');
        if mezok.next()? != "1" {
            return None;
        }
        let szin = mezok.next()?;
        if mezok.next().is_some() {
            return None;
        }
        let rgb = match szin.len() {
            6 if szin.bytes().all(|b| b.is_ascii_hexdigit()) => szin,
            8 if szin.bytes().all(|b| b.is_ascii_hexdigit()) => &szin[2..],
            _ => return None,
        };
        Some(format!("#{}", rgb.to_ascii_lowercase()))
    })
}

/// A képen húzott fókuszpont a csúszka lépésköze nélkül, a pontos helyével kerül a láncba.
fn fokusz_koordinata_beallitasa(param: &mut FeloldottParam, ertek: f64) {
    param.ertek = ParamErtek::Szam(ertek.clamp(
        param.minimum.min(param.maximum),
        param.minimum.max(param.maximum),
    ));
}

fn szam_param_beallitasa(param: &mut FeloldottParam, ertek: f64) -> bool {
    if !matches!(param.leiras.fajta, Fajta::Csuszka | Fajta::Puck) {
        return false;
    }
    let ertek = ertek.clamp(
        param.minimum.min(param.maximum),
        param.minimum.max(param.maximum),
    );
    let lepes = param.leiras.lepes;
    let ertek = if lepes > 0.0 {
        param.minimum + ((ertek - param.minimum) / lepes).round() * lepes
    } else {
        ertek
    };
    param.ertek = ParamErtek::Szam(ertek.clamp(
        param.minimum.min(param.maximum),
        param.minimum.max(param.maximum),
    ));
    true
}

fn piszkozat_lanc(piszkozat: &EffektPiszkozat) -> String {
    let mut lanc = piszkozat.alap_lanc.clone();
    if !lanc.is_empty() && !lanc.ends_with(';') {
        lanc.push(';');
    }
    lanc.push_str(&piszkozat.filter_nev);
    lanc.push_str("=1");
    for param in &piszkozat.parameterek {
        lanc.push(',');
        match &param.ertek {
            ParamErtek::Szam(ertek) => {
                let tarolt = if param.leiras.tartomany_keplet != TartomanyKeplet::Nincs {
                    let tartomany = param.maximum - param.minimum;
                    if tartomany == 0.0 {
                        0.0
                    } else {
                        ((ertek - param.minimum) / tartomany * 100.0).clamp(0.0, 100.0)
                    }
                } else {
                    *ertek
                };
                lanc.push_str(&format!("{tarolt:.6}"));
            }
            ParamErtek::Jelolo(ertek) => lanc.push_str(if *ertek { "1" } else { "0" }),
            ParamErtek::Szin(ertek) => {
                lanc.push_str(effekt_parameterek::dinamikus_szin_alpha(&piszkozat.kulcs));
                lanc.push_str(ertek.trim_start_matches('#'));
            }
        }
    }
    lanc.push(';');
    lanc
}
