//! A Szöveg eszköz állapota, rajzolása és mentése (#597, #751): a mentett
//! blokkok betöltése, kattintásos kijelölése, piszkozatkezelés, színkerék/MRU,
//! feliratátvétel rákérdezése, valamint az Alkalmaz ini-írása.

use super::{Allapot, AppWindow, Szerkeszto, SzerkesztoMunkas};
use crate::beallitas_tar::{BeallitasIro, KULCS_FELIRAT_ATVETEL_KIHAGYASA};
use crate::mappalista_nezet::TaroltErtek;
use crate::munkasok::SzovegBetoltes;
pub(crate) use crate::szoveg_betuk::{bekot_rajzolo, betutipusok_szinkron, utem};
use crate::{SzovegAllapot, SzovegBlokkAdat};
use pr_render::lanc::szoveg::{sorosit, SzovegBlokk, SzovegErtek, VALASZTHATO_BETUTIPUSOK};
use slint::{Color, ComponentHandle, VecModel};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// A PicasaPy 16 választható betűmérete.
const MERETEK: [f64; 16] = [
    8.0, 10.0, 12.0, 14.0, 16.0, 18.0, 20.0, 22.0, 26.0, 30.0, 36.0, 48.0, 60.0, 72.0, 84.0, 96.0,
];

#[derive(Clone)]
struct Piszkozat {
    tartalom: String,
    betutipus: String,
    x: f64,
    y: f64,
    meret: f64,
    forgatas: f64,
    felkover: bool,
    dolt: bool,
    alahuzott: bool,
    igazitas: u32,
    kitolto_rgb: u32,
    korvonal_rgb: u32,
    korvonal_vastagsag: f64,
    csak_korvonal: bool,
    atlatszosag: f64,
    kijelolt: Option<usize>,
    van_hely: bool,
    torolve: bool,
    regiek_torolve: bool,
    betutipus_valtozott: bool,
}

impl Default for Piszkozat {
    fn default() -> Self {
        Self {
            tartalom: String::new(),
            betutipus: VALASZTHATO_BETUTIPUSOK[0].to_owned(),
            x: 0.3,
            y: 0.6,
            meret: 12.0,
            forgatas: 0.0,
            felkover: false,
            dolt: false,
            alahuzott: false,
            igazitas: 0,
            kitolto_rgb: 0xff_ffff,
            korvonal_rgb: 0,
            korvonal_vastagsag: 0.0,
            csak_korvonal: false,
            atlatszosag: 1.0,
            kijelolt: None,
            van_hely: false,
            torolve: false,
            regiek_torolve: false,
            betutipus_valtozott: false,
        }
    }
}

impl Piszkozat {
    fn blokkbol(blokk: &SzovegBlokk, index: usize) -> Self {
        Self {
            tartalom: blokk.tartalom.clone(),
            betutipus: blokk.betutipus.clone(),
            x: blokk.x,
            y: blokk.y,
            meret: blokk.meret * 360.0,
            forgatas: blokk.forgatas,
            felkover: blokk.felkover(),
            dolt: blokk.dolt(),
            alahuzott: blokk.alahuzott(),
            igazitas: blokk.igazitas(),
            kitolto_rgb: blokk.kitolto_argb & 0xff_ffff,
            korvonal_rgb: blokk.korvonal_argb & 0xff_ffff,
            korvonal_vastagsag: blokk.korvonal_vastagsag,
            csak_korvonal: blokk.elrendezes & 0xff == 1,
            atlatszosag: blokk.atlatszosag,
            kijelolt: Some(index),
            van_hely: true,
            torolve: false,
            regiek_torolve: false,
            betutipus_valtozott: false,
        }
    }

    /// A piszkozat blokkja; kijelölt blokknál a régi blokk ismeretlen
    /// mezői és bitjei megmaradnak.
    fn blokk(&self, regi: Option<&SzovegBlokk>) -> SzovegBlokk {
        let mut blokk = regi
            .cloned()
            .unwrap_or_else(|| SzovegBlokk::uj(self.tartalom.clone(), self.x, self.y));
        blokk.tartalom = self.tartalom.clone();
        if self.betutipus_valtozott || regi.is_none() {
            blokk.betutipus = self.betutipus.clone();
        }
        blokk.x = self.x;
        blokk.y = self.y;
        blokk.meret = self.meret / 360.0;
        blokk.forgatas = self.forgatas;
        blokk.kitolto_argb = (blokk.kitolto_argb & 0xff00_0000) | self.kitolto_rgb;
        blokk.korvonal_argb = (blokk.korvonal_argb & 0xff00_0000) | self.korvonal_rgb;
        blokk.korvonal_vastagsag = self.korvonal_vastagsag;
        blokk.atlatszosag = self.atlatszosag;
        blokk.stilus_beallitasa(
            self.felkover,
            self.dolt,
            self.alahuzott,
            self.igazitas,
            self.csak_korvonal,
        );
        blokk
    }

    fn alkalmazhato(&self) -> bool {
        self.van_hely && !self.tartalom.trim().is_empty()
    }
}

#[derive(Default)]
struct SzovegAllapotRust {
    foto: Option<PathBuf>,
    blokkok: Vec<SzovegBlokk>,
    aktiv: bool,
    hibas: bool,
    felirat: String,
    piszkozat: Piszkozat,
    kezdeti: Piszkozat,
    fuggoben: Option<(PathBuf, u64, Vec<SzovegBlokk>)>,
    iro: Option<Rc<BeallitasIro>>,
    felirat_atvetel_kihagyva: bool,
}

thread_local! {
    static SZOVEG: RefCell<SzovegAllapotRust> = RefCell::new(SzovegAllapotRust::default());
}

fn szin(rgb: u32) -> Color {
    Color::from_rgb_u8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

fn rgb_hexbol(hex: &str) -> Option<u32> {
    let tiszta = hex.trim().strip_prefix('#').unwrap_or(hex.trim());
    if tiszta.len() != 6 {
        return None;
    }
    u32::from_str_radix(tiszta, 16).ok()
}

/// Az induló beállításokból érkező felirat-átvétel elnyomási jelzője.
pub(crate) fn felirat_atvetel_kihagyva_beallit(app: &AppWindow, ertek: bool) {
    let _ = app;
    SZOVEG.with(|allapot| {
        allapot.borrow_mut().felirat_atvetel_kihagyva = ertek;
    });
}

fn szin_valasztasa(app: &AppWindow, korvonal: bool, hex: &str) {
    let Some(rgb) = rgb_hexbol(hex) else {
        return;
    };
    let iro = SZOVEG.with(|allapot| {
        let mut a = allapot.borrow_mut();
        if korvonal {
            a.piszkozat.korvonal_rgb = rgb;
        } else {
            a.piszkozat.kitolto_rgb = rgb;
        }
        a.iro.clone()
    });
    super::super::szin_mru::frissit(app, hex, iro.as_deref());
    let panel_nyitva = app.get_szerkeszto_allapot().aktiv_eszkoz == "text";
    szinkron(app, panel_nyitva);
}

/// A színkerék, a legutóbbi színek és a felirat-átvétel megerősítésének bekötése.
pub(super) fn bekot(app: &AppWindow, iro: Option<Rc<BeallitasIro>>) {
    bekot_rajzolo(app);
    SZOVEG.with(|allapot| {
        allapot.borrow_mut().iro = iro;
    });

    let gyenge = app.as_weak();
    app.global::<SzovegAllapot>()
        .on_szin_valasztva(move |korvonal, hex| {
            let Some(app) = gyenge.upgrade() else { return };
            szin_valasztasa(&app, korvonal, hex.as_str());
        });

    let gyenge = app.as_weak();
    app.global::<SzovegAllapot>()
        .on_spektrum_valasztva(move |korvonal, x, y| {
            let Some(app) = gyenge.upgrade() else { return };
            let hex = crate::effekt_szinpaletta::szin_at(x.max(0.0) as u32, y.max(0.0) as u32);
            szin_valasztasa(&app, korvonal, &hex);
        });

    let gyenge = app.as_weak();
    app.global::<SzovegAllapot>()
        .on_felirat_megerositve(move |kihagy_ujra| {
            let Some(app) = gyenge.upgrade() else { return };
            let (iro, van_hely) = SZOVEG.with(|allapot| {
                let mut a = allapot.borrow_mut();
                if kihagy_ujra {
                    a.felirat_atvetel_kihagyva = true;
                }
                if !a.felirat.trim().is_empty() {
                    a.piszkozat.tartalom = a.felirat.clone();
                    a.piszkozat.van_hely = true;
                    a.piszkozat.torolve = false;
                }
                (a.iro.clone(), a.piszkozat.van_hely)
            });
            if kihagy_ujra {
                if let Some(iro) = iro {
                    iro.ment(vec![(
                        KULCS_FELIRAT_ATVETEL_KIHAGYASA,
                        TaroltErtek::Logikai(true),
                    )]);
                }
            }
            let globalis = app.global::<SzovegAllapot>();
            globalis.set_felirat_kerdes_nyitva(false);
            szinkron(&app, true);
            if van_hely {
                globalis.set_fokusz_kerelem(globalis.get_fokusz_kerelem() + 1);
            }
        });

    let gyenge = app.as_weak();
    app.global::<SzovegAllapot>()
        .on_felirat_elutasitva(move || {
            let Some(app) = gyenge.upgrade() else { return };
            let van_hely = SZOVEG.with(|allapot| allapot.borrow().piszkozat.van_hely);
            let globalis = app.global::<SzovegAllapot>();
            globalis.set_felirat_kerdes_nyitva(false);
            if van_hely {
                globalis.set_fokusz_kerelem(globalis.get_fokusz_kerelem() + 1);
            }
        });
}

/// A Rust állapot kiírása a felületre. A piszkozat csak nyitott
/// panelnél vagy mentésre várva látszik, a mentett blokkok közül a
/// kijelölt helyett a piszkozat rajzolódik. Kikapcsolt feliratnál
/// (`textactive=0`) a rejtett szövegek nyitott panelnél sem látszanak.
fn szinkron(app: &AppWindow, panel_nyitva: bool) {
    SZOVEG.with(|allapot| {
        let a = allapot.borrow();
        let p = &a.piszkozat;
        let globalis = app.global::<SzovegAllapot>();
        globalis.set_tartalom(p.tartalom.clone().into());
        globalis.set_betutipus(p.betutipus.clone().into());
        globalis.set_van_hely(p.van_hely);
        globalis.set_torolve(p.torolve);
        globalis.set_mentett(a.aktiv && !a.blokkok.is_empty());
        globalis.set_fuggoben(a.fuggoben.is_some());
        globalis.set_hibas(a.hibas);
        globalis.set_felirat_van(!a.felirat.trim().is_empty());
        globalis.set_alkalmazhato(!a.hibas && p.alkalmazhato());
        globalis.set_x(p.x as f32);
        globalis.set_y(p.y as f32);
        globalis.set_meret(p.meret.round() as i32);
        globalis.set_forgatas(p.forgatas as f32);
        globalis.set_felkover(p.felkover);
        globalis.set_dolt(p.dolt);
        globalis.set_alahuzott(p.alahuzott);
        globalis.set_igazitas(p.igazitas as i32);
        globalis.set_kitolto(szin(p.kitolto_rgb));
        globalis.set_korvonal(szin(p.korvonal_rgb));
        globalis.set_korvonal_vastagsag(p.korvonal_vastagsag as f32);
        globalis.set_csak_korvonal(p.csak_korvonal);
        globalis.set_atlatszosag(p.atlatszosag as f32);
        // a mentésre váró felirat az ini-írás visszajelzéséig is látszik
        let fuggo = a
            .fuggoben
            .as_ref()
            .filter(|(ut, _, _)| Some(ut.as_path()) == a.foto.as_deref())
            .map(|(_, _, blokkok)| blokkok);
        let aktiv = a.aktiv || fuggo.is_some();
        let lathato: Vec<SzovegBlokkAdat> =
            if ((p.torolve || p.regiek_torolve) && panel_nyitva) || !aktiv {
                Vec::new()
            } else {
                fuggo
                    .unwrap_or(&a.blokkok)
                    .iter()
                    .enumerate()
                    .filter(|(index, _)| !(panel_nyitva && p.kijelolt == Some(*index)))
                    .map(|(index, blokk)| SzovegBlokkAdat {
                        index: index as i32,
                        tartalom: blokk.tartalom.clone().into(),
                        betutipus: blokk.betutipus.clone().into(),
                        x: blokk.x as f32,
                        y: blokk.y as f32,
                        meret: (blokk.meret * 360.0) as f32,
                        forgatas: blokk.forgatas as f32,
                        felkover: blokk.felkover(),
                        dolt: blokk.dolt(),
                        alahuzott: blokk.alahuzott(),
                        igazitas: blokk.igazitas() as i32,
                        kitolto: szin(blokk.kitolto_argb & 0xff_ffff),
                        korvonal: szin(blokk.korvonal_argb & 0xff_ffff),
                        korvonal_vastagsag: blokk.korvonal_vastagsag as f32,
                        csak_korvonal: blokk.elrendezes & 0xff == 1,
                        atlatszosag: blokk.atlatszosag as f32,
                    })
                    .collect()
            };
        globalis.set_blokkok(Rc::new(VecModel::from(lathato)).into());
    });
}

/// A háttérben beolvasott blokkok átvétele, ha még mindig ezt a képet nézik.
pub(crate) fn nezett_betoltve(
    app: &AppWindow,
    allapot: &Allapot,
    foto: &Path,
    betoltes: SzovegBetoltes,
) {
    let nezett = allapot.nezett.and_then(|id| allapot.fotok.get(id));
    if nezett.is_some_and(|kep| kep.ut == foto) {
        betoltve(app, foto, betoltes);
    }
}

/// A képnyitás háttérszála hozza a mentett blokkokat és a képaláírást.
/// Azonos fotó fájlfigyelős újratöltésekor a nyitott panel piszkozata megmarad.
pub(crate) fn betoltve(app: &AppWindow, foto: &Path, betoltes: SzovegBetoltes) {
    let panel_nyitva = app.get_szerkeszto_allapot().aktiv_eszkoz == "text";
    SZOVEG.with(|allapot| {
        let mut a = allapot.borrow_mut();
        let azonos_foto = a.foto.as_deref() == Some(foto);
        let fuggoben = a.fuggoben.take();
        let sajat_fuggo = fuggoben
            .as_ref()
            .filter(|(ut, _, _)| ut.as_path() == foto)
            .map(|(_, _, blokkok)| blokkok.clone());
        let uj_blokkok = sajat_fuggo.clone().unwrap_or(betoltes.blokkok);
        let uj_aktiv = sajat_fuggo
            .as_ref()
            .map_or(betoltes.aktiv, |blokkok| !blokkok.is_empty());
        if panel_nyitva && azonos_foto {
            a.blokkok = uj_blokkok;
            a.aktiv = uj_aktiv;
            a.hibas = betoltes.hibas;
            a.felirat = betoltes.felirat;
            a.fuggoben = fuggoben;
            if let Some(idx) = a.piszkozat.kijelolt {
                if idx >= a.blokkok.len() {
                    a.piszkozat.kijelolt = None;
                }
            }
            return;
        }
        let mut piszkozat = Piszkozat::default();
        if panel_nyitva && uj_aktiv {
            if let Some(blokk) = uj_blokkok.first().filter(|b| !b.tartalom.is_empty()) {
                piszkozat = Piszkozat::blokkbol(blokk, 0);
            }
        }
        let kezdeti = piszkozat.clone();
        *a = SzovegAllapotRust {
            foto: Some(foto.to_path_buf()),
            blokkok: uj_blokkok,
            aktiv: uj_aktiv,
            hibas: betoltes.hibas,
            felirat: betoltes.felirat,
            piszkozat,
            kezdeti,
            fuggoben,
            iro: a.iro.clone(),
            felirat_atvetel_kihagyva: a.felirat_atvetel_kihagyva,
        };
    });
    szinkron(app, panel_nyitva);
}

/// A néző bezárásakor a piszkozat és a betöltött blokkok is eldobódnak.
pub(crate) fn kep_bezarva(app: &AppWindow) {
    SZOVEG.with(|allapot| {
        let mut a = allapot.borrow_mut();
        let iro = a.iro.clone();
        let kihagyva = a.felirat_atvetel_kihagyva;
        *a = SzovegAllapotRust {
            iro,
            felirat_atvetel_kihagyva: kihagyva,
            ..SzovegAllapotRust::default()
        };
    });
    app.global::<SzovegAllapot>()
        .set_felirat_kerdes_nyitva(false);
    szinkron(app, false);
}

/// Sikeres ini-írás után a mentett jelző és a blokklista csak egyező fotónál frissül.
pub(crate) fn mentes_kesz(app: &AppWindow, foto: &Path, sorszam: u64, sikeres: bool) {
    let panel_nyitva = app.get_szerkeszto_allapot().aktiv_eszkoz == "text";
    SZOVEG.with(|allapot| {
        let mut a = allapot.borrow_mut();
        if let Some((ut, fuggo_sorszam, blokkok)) = a.fuggoben.take() {
            if fuggo_sorszam != sorszam {
                a.fuggoben = Some((ut, fuggo_sorszam, blokkok));
            } else if ut == foto && sikeres {
                if a.foto.as_deref() == Some(foto) {
                    a.aktiv = !blokkok.is_empty();
                    a.blokkok = blokkok;
                    if !panel_nyitva {
                        a.piszkozat = match a.blokkok.first() {
                            Some(blokk) => Piszkozat::blokkbol(blokk, 0),
                            None => Piszkozat::default(),
                        };
                        a.kezdeti = a.piszkozat.clone();
                    }
                }
            } else if ut == foto && !sikeres && a.foto.as_deref() == Some(foto) {
                a.piszkozat = match a.blokkok.first() {
                    Some(blokk) => Piszkozat::blokkbol(blokk, 0),
                    None => Piszkozat::default(),
                };
                a.kezdeti = a.piszkozat.clone();
            }
        }
    });
    szinkron(app, panel_nyitva);
}

pub(super) fn esemeny(
    app: &AppWindow,
    allapot: &RefCell<Allapot>,
    szerkeszto: &RefCell<Szerkeszto>,
    munkas: &SzerkesztoMunkas,
    id: usize,
    muvelet: &str,
    ertek: f32,
) -> Option<bool> {
    match muvelet {
        "text" => {
            let foto = allapot.borrow().fotok.get(id).map(|foto| foto.ut.clone());
            let van_hely = SZOVEG.with(|allapot| {
                let mut a = allapot.borrow_mut();
                if a.foto != foto {
                    let fuggoben = a.fuggoben.take();
                    let iro = a.iro.clone();
                    let kihagyva = a.felirat_atvetel_kihagyva;
                    *a = SzovegAllapotRust {
                        foto,
                        fuggoben,
                        iro,
                        felirat_atvetel_kihagyva: kihagyva,
                        ..SzovegAllapotRust::default()
                    };
                }
                let sajat_fuggo = a
                    .fuggoben
                    .as_ref()
                    .filter(|(ut, _, _)| Some(ut.as_path()) == a.foto.as_deref())
                    .map(|(_, _, blokkok)| blokkok.clone());
                let aktiv = a.aktiv || sajat_fuggo.is_some();
                let forras = sajat_fuggo.unwrap_or_else(|| a.blokkok.clone());
                a.piszkozat = if aktiv {
                    match forras.first() {
                        Some(blokk) if !blokk.tartalom.is_empty() => Piszkozat::blokkbol(blokk, 0),
                        _ => Piszkozat::default(),
                    }
                } else {
                    Piszkozat::default()
                };
                a.kezdeti = a.piszkozat.clone();
                a.piszkozat.van_hely
            });
            let mut sz = szerkeszto.borrow_mut();
            sz.deritofeny_latogatas_lezar();
            sz.set_aktiv_eszkoz("text");
            app.set_szerkeszto_allapot(sz.feluleti_allapot());
            drop(sz);
            betutipusok_szinkron(app);
            let globalis = app.global::<SzovegAllapot>();
            globalis.set_szinvalaszto_nyitva(0);
            globalis.set_felirat_kerdes_nyitva(false);
            szinkron(app, true);
            if van_hely {
                globalis.set_fokusz_kerelem(globalis.get_fokusz_kerelem() + 1);
            }
            Some(false)
        }
        "text-lapozas" => {
            SZOVEG.with(|allapot| {
                let mut a = allapot.borrow_mut();
                let fuggoben = a.fuggoben.take();
                let iro = a.iro.clone();
                let kihagyva = a.felirat_atvetel_kihagyva;
                *a = SzovegAllapotRust {
                    fuggoben,
                    iro,
                    felirat_atvetel_kihagyva: kihagyva,
                    ..SzovegAllapotRust::default()
                };
            });
            let mut sz = szerkeszto.borrow_mut();
            sz.set_aktiv_eszkoz("");
            app.set_szerkeszto_allapot(sz.feluleti_allapot());
            drop(sz);
            let globalis = app.global::<SzovegAllapot>();
            globalis.set_szinvalaszto_nyitva(0);
            globalis.set_felirat_kerdes_nyitva(false);
            szinkron(app, false);
            Some(false)
        }
        "text-cancel" => {
            SZOVEG.with(|allapot| {
                let mut a = allapot.borrow_mut();
                a.piszkozat = a.kezdeti.clone();
            });
            let mut sz = szerkeszto.borrow_mut();
            sz.set_aktiv_eszkoz("");
            app.set_szerkeszto_allapot(sz.feluleti_allapot());
            drop(sz);
            let globalis = app.global::<SzovegAllapot>();
            globalis.set_szinvalaszto_nyitva(0);
            globalis.set_felirat_kerdes_nyitva(false);
            szinkron(app, false);
            Some(false)
        }
        "text-apply" => {
            let (alkalmazhato, torolve) = SZOVEG.with(|allapot| {
                let a = allapot.borrow();
                (!a.hibas && a.piszkozat.alkalmazhato(), a.piszkozat.torolve)
            });
            if !torolve && !alkalmazhato {
                return Some(false);
            }
            let (lanc, crop) = {
                let mut sz = szerkeszto.borrow_mut();
                sz.set_aktiv_eszkoz("");
                app.set_szerkeszto_allapot(sz.feluleti_allapot());
                (sz.lanc().to_owned(), sz.crop().map(str::to_owned))
            };
            let foto = allapot.borrow().fotok.get(id).cloned();
            if let Some(foto) = foto {
                let sorszam = allapot.borrow_mut().szerkesztes_mentese_kerve(
                    &foto.ut,
                    lanc.clone(),
                    crop.clone(),
                );
                let piszkozat = SZOVEG.with(|allapot| {
                    let mut a = allapot.borrow_mut();
                    let uj_blokkok = if a.piszkozat.torolve {
                        Vec::new()
                    } else if a.piszkozat.regiek_torolve {
                        vec![a.piszkozat.blokk(None)]
                    } else {
                        let mut blokkok = a.blokkok.clone();
                        let regi = a
                            .piszkozat
                            .kijelolt
                            .and_then(|index| blokkok.get(index).cloned());
                        let blokk = a.piszkozat.blokk(regi.as_ref());
                        match a.piszkozat.kijelolt {
                            Some(index) if index < blokkok.len() => blokkok[index] = blokk,
                            _ => blokkok.push(blokk),
                        }
                        blokkok
                    };
                    a.fuggoben = Some((foto.ut.clone(), sorszam, uj_blokkok));
                    a.piszkozat.clone()
                });
                munkas.mentes_szoveggel(
                    id,
                    &foto,
                    sorszam,
                    lanc,
                    crop,
                    Some(Box::new(move |ini, szakasz| {
                        szoveg_mentese(ini, szakasz, &piszkozat)
                    })),
                );
            }
            let globalis = app.global::<SzovegAllapot>();
            globalis.set_szinvalaszto_nyitva(0);
            globalis.set_felirat_kerdes_nyitva(false);
            szinkron(app, false);
            Some(false)
        }
        _ if muvelet.starts_with("text-") => {
            let ertek = f64::from(ertek);
            let mut tartalom_valtozott = false;
            let mut fokusz_kell = false;
            let mut rakerdez = false;
            let mut szin_hex: Option<String> = None;
            let iro = SZOVEG.with(|allapot| {
                let mut a = allapot.borrow_mut();
                let felirat = a.felirat.clone();
                let aktiv = a.aktiv;
                let kihagyva = a.felirat_atvetel_kihagyva;
                match muvelet {
                    "text-hely-x" => {
                        let p = &mut a.piszkozat;
                        if p.kijelolt.is_some() {
                            p.tartalom.clear();
                        }
                        p.kijelolt = None;
                        p.forgatas = 0.0;
                        p.van_hely = true;
                        p.torolve = false;
                        p.x = ertek.clamp(0.0, 1.0);
                        tartalom_valtozott = true;
                        fokusz_kell = true;
                    }
                    "text-hely-y" => a.piszkozat.y = ertek.clamp(0.0, 1.0),
                    "text-kijelol" => {
                        let idx = ertek.max(0.0) as usize;
                        if aktiv && !a.piszkozat.regiek_torolve {
                            if let Some(blokk) = a.blokkok.get(idx).cloned() {
                                a.piszkozat = Piszkozat::blokkbol(&blokk, idx);
                                tartalom_valtozott = true;
                                fokusz_kell = true;
                            }
                        }
                    }
                    "text-betutipus" => {
                        let nevek = crate::szoveg_betuk::csalad_nevek();
                        if let Some(nev) = nevek.get(ertek.max(0.0) as usize) {
                            a.piszkozat.betutipus = nev.clone();
                            a.piszkozat.betutipus_valtozott = true;
                        }
                    }
                    "text-meret" => {
                        a.piszkozat.meret = MERETEK
                            .iter()
                            .min_by(|x, y| (*x - ertek).abs().total_cmp(&(*y - ertek).abs()))
                            .copied()
                            .unwrap_or(12.0);
                    }
                    "text-igazitas" => a.piszkozat.igazitas = ertek.clamp(0.0, 2.0) as u32,
                    "text-kitolto-szin" => {
                        let rgb = ertek as u32 & 0xff_ffff;
                        a.piszkozat.kitolto_rgb = rgb;
                        szin_hex = Some(format!("#{rgb:06x}"));
                    }
                    "text-korvonal-szin" => {
                        let rgb = ertek as u32 & 0xff_ffff;
                        a.piszkozat.korvonal_rgb = rgb;
                        szin_hex = Some(format!("#{rgb:06x}"));
                    }
                    "text-korvonal-vastagsag" => {
                        a.piszkozat.korvonal_vastagsag = ertek.clamp(0.0, 1.0);
                    }
                    "text-csak-korvonal" => a.piszkozat.csak_korvonal = ertek > 0.5,
                    "text-atlatszosag" => a.piszkozat.atlatszosag = ertek.clamp(0.0, 1.0),
                    "text-torles" => {
                        let p = &mut a.piszkozat;
                        p.regiek_torolve = true;
                        p.torolve = true;
                        p.tartalom.clear();
                        p.van_hely = false;
                        p.kijelolt = None;
                        p.forgatas = 0.0;
                    }
                    "text-felirat" => {
                        if !felirat.trim().is_empty() {
                            let p = &mut a.piszkozat;
                            if p.tartalom.is_empty() || kihagyva {
                                p.tartalom = felirat;
                                p.van_hely = true;
                                p.torolve = false;
                                tartalom_valtozott = true;
                                fokusz_kell = true;
                            } else {
                                rakerdez = true;
                            }
                        }
                    }
                    "text-stilus" => match ertek as i32 {
                        0 => a.piszkozat.felkover = !a.piszkozat.felkover,
                        1 => a.piszkozat.dolt = !a.piszkozat.dolt,
                        _ => a.piszkozat.alahuzott = !a.piszkozat.alahuzott,
                    },
                    _ => {
                        if let Some(tartalom) = muvelet.strip_prefix("text-tartalom:") {
                            let p = &mut a.piszkozat;
                            if p.van_hely {
                                p.tartalom = tartalom.to_owned();
                            }
                        }
                    }
                }
                a.iro.clone()
            });
            if let Some(hex) = szin_hex {
                super::super::szin_mru::frissit(app, &hex, iro.as_deref());
            }
            if rakerdez {
                app.global::<SzovegAllapot>()
                    .set_felirat_kerdes_nyitva(true);
            } else if muvelet.starts_with("text-tartalom:") {
                // A gépelés közben csak az Alkalmaz engedélye frissül, a
                // mező tartalmát nem írjuk vissza, hogy a kurzor maradjon.
                let alkalmazhato = SZOVEG.with(|allapot| {
                    let a = allapot.borrow();
                    !a.hibas && a.piszkozat.alkalmazhato()
                });
                app.global::<SzovegAllapot>().set_alkalmazhato(alkalmazhato);
            } else if tartalom_valtozott || muvelet != "text-hely-y" {
                szinkron(app, true);
            }
            if fokusz_kell {
                let globalis = app.global::<SzovegAllapot>();
                globalis.set_fokusz_kerelem(globalis.get_fokusz_kerelem() + 1);
            }
            Some(false)
        }
        _ => None,
    }
}

/// Az Alkalmaz ini-írása: csak a text és textactive kulcs változik, a
/// blokklista a záráson belül frissen olvasott értékből készül, így a
/// többi blokk és az ismeretlen mezők megmaradnak.
fn szoveg_mentese(ini: &Path, szakasz: &str, p: &Piszkozat) -> std::io::Result<()> {
    let hibas = std::cell::Cell::new(false);
    let eredmeny = pr_ini::iras::dokumentum_frissit(ini, true, |dokumentum| {
        let regi = dokumentum
            .section(szakasz)
            .and_then(|s| s.get("text"))
            .map(SzovegErtek::ertelmez);
        let mut blokkok = match regi {
            Some(SzovegErtek::Blokkok(blokkok)) => blokkok,
            Some(SzovegErtek::Hibas(_)) => {
                hibas.set(true);
                return Ok(dokumentum.clone());
            }
            None => Vec::new(),
        };
        if p.torolve {
            blokkok.clear();
        } else if p.regiek_torolve {
            blokkok = vec![p.blokk(None)];
        } else {
            let regi_blokk = p.kijelolt.and_then(|index| blokkok.get(index).cloned());
            let blokk = p.blokk(regi_blokk.as_ref());
            match p.kijelolt {
                Some(index) if index < blokkok.len() => blokkok[index] = blokk,
                _ => blokkok.push(blokk),
            }
        }
        if blokkok.is_empty() {
            dokumentum
                .kulcs_torolve(szakasz, "text")?
                .kulcs_torolve(szakasz, "textactive")
        } else {
            dokumentum
                .ertek_beallitva(szakasz, "text", &sorosit(&blokkok))?
                .ertek_beallitva(szakasz, "textactive", "1")
        }
    });
    if hibas.get() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "a mentett text érték hibás, nem írtam felül",
        ));
    }
    eredmeny.map(|_| ())
}
