//! A Szöveg eszköz állapota és mentése (#597): a mentett blokkok
//! betöltése, a piszkozat kezelése és az Alkalmaz ini-írása. A
//! PicasaPy edit_controller_text_mixin.py viselkedését követi: a
//! panel az első mentett blokkot jelöli ki, üres helyre kattintva új
//! blokk készül, a Mégse és az Esc mindent elvet, a törlés csak
//! Az Alkalmaz gombra íródik az inibe.

use super::{Allapot, AppWindow, Szerkeszto, SzerkesztoMunkas};
use crate::munkasok::SzovegBetoltes;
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
    forgatas: f64,
    meret: f64,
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
            forgatas: 0.0,
            meret: 12.0,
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
            forgatas: blokk.forgatas,
            meret: blokk.meret * 360.0,
            felkover: blokk.felkover(),
            dolt: blokk.dolt(),
            alahuzott: blokk.alahuzott(),
            igazitas: blokk.igazitas(),
            kitolto_rgb: blokk.kitolto_argb & 0xff_ffff,
            korvonal_rgb: blokk.korvonal_argb & 0xff_ffff,
            korvonal_vastagsag: blokk.korvonal_vastagsag,
            csak_korvonal: blokk.elrendezes & 0xff == 1,
            atlatszosag: 1.0,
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
        blokk.forgatas = self.forgatas;
        blokk.meret = self.meret / 360.0;
        blokk.kitolto_argb = (blokk.kitolto_argb & 0xff00_0000) | self.kitolto_rgb;
        blokk.korvonal_argb = (blokk.korvonal_argb & 0xff00_0000) | self.korvonal_rgb;
        blokk.korvonal_vastagsag = self.korvonal_vastagsag;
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
}

thread_local! {
    static SZOVEG: RefCell<SzovegAllapotRust> = RefCell::new(SzovegAllapotRust::default());
}

fn szin(rgb: u32) -> Color {
    Color::from_rgb_u8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

fn puha_forgatas_illesztes(fok: f64, periodus: f64, turessel: f64) -> f64 {
    let fok = if fok < 0.0 { fok.rem_euclid(360.0) } else { fok };
    let tobbszoros = (fok / periodus).floor();
    let maradek = fok.rem_euclid(periodus);
    let atmenet = (maradek - turessel) * periodus / (periodus - 2.0 * turessel);
    tobbszoros * periodus + atmenet.clamp(0.0, periodus)
}

fn forgatas_illesztese(radian: f64) -> f64 {
    puha_forgatas_illesztes(
        puha_forgatas_illesztes(radian.to_degrees(), 45.0, 7.0),
        15.0,
        3.0,
    )
    .to_radians()
}

/// A Rust állapot kiírása a felületre. A piszkozat csak nyitott
/// panelnél vagy mentésre várva látszik, a mentett blokkok közül a
/// kijelölt helyett a piszkozat rajzolódik.
fn szinkron(app: &AppWindow, panel_nyitva: bool) {
    SZOVEG.with(|allapot| {
        let a = allapot.borrow();
        let p = &a.piszkozat;
        let globalis = app.global::<SzovegAllapot>();
        globalis.set_tartalom(p.tartalom.clone().into());
        globalis.set_betutipus(p.betutipus.clone().into());
        globalis.set_van_hely(p.van_hely);
        globalis.set_kijelolt(p.kijelolt.is_some());
        globalis.set_torolve(p.torolve);
        globalis.set_mentett(a.aktiv && !a.blokkok.is_empty());
        globalis.set_fuggoben(a.fuggoben.is_some());
        globalis.set_hibas(a.hibas);
        globalis.set_felirat_van(!a.felirat.trim().is_empty());
        globalis.set_alkalmazhato(!a.hibas && p.alkalmazhato());
        globalis.set_x(p.x as f32);
        globalis.set_y(p.y as f32);
        globalis.set_forgatas(p.forgatas as f32);
        globalis.set_meret(p.meret.round() as i32);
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
            if ((p.torolve || p.regiek_torolve) && panel_nyitva) || (!aktiv && !panel_nyitva) {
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
                        betutipus: blokk.rajzolt_betutipus().into(),
                        x: blokk.x as f32,
                        y: blokk.y as f32,
                        forgatas: blokk.forgatas as f32,
                        meret: (blokk.meret * 360.0) as f32,
                        felkover: blokk.felkover(),
                        dolt: blokk.dolt(),
                        alahuzott: blokk.alahuzott(),
                        igazitas: blokk.igazitas() as i32,
                        kitolto: szin(blokk.kitolto_argb & 0xff_ffff),
                        korvonal: szin(blokk.korvonal_argb & 0xff_ffff),
                        csak_korvonal: blokk.elrendezes & 0xff == 1,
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
/// Más képre érkező válasz nem írja felül az aktuális állapotot.
pub(crate) fn betoltve(app: &AppWindow, foto: &Path, betoltes: SzovegBetoltes) {
    SZOVEG.with(|allapot| {
        let mut a = allapot.borrow_mut();
        let fuggoben = a.fuggoben.take();
        let sajat_fuggo = fuggoben
            .as_ref()
            .filter(|(ut, _, _)| ut.as_path() == foto)
            .map(|(_, _, blokkok)| blokkok.clone());
        *a = SzovegAllapotRust {
            foto: Some(foto.to_path_buf()),
            blokkok: sajat_fuggo.clone().unwrap_or(betoltes.blokkok),
            aktiv: sajat_fuggo
                .as_ref()
                .map_or(betoltes.aktiv, |blokkok| !blokkok.is_empty()),
            hibas: betoltes.hibas,
            felirat: betoltes.felirat,
            fuggoben,
            ..SzovegAllapotRust::default()
        };
    });
    szinkron(app, false);
}

/// A néző bezárásakor a piszkozat és a betöltött blokkok is eldobódnak.
pub(crate) fn kep_bezarva(app: &AppWindow) {
    SZOVEG.with(|allapot| *allapot.borrow_mut() = SzovegAllapotRust::default());
    szinkron(app, false);
}

/// Sikeres ini-írás után a mentett jelző és a blokklista frissül.
pub(crate) fn mentes_kesz(app: &AppWindow, foto: &Path, sorszam: u64, sikeres: bool) {
    let panel_nyitva = app.get_szerkeszto_allapot().aktiv_eszkoz == "text";
    SZOVEG.with(|allapot| {
        let mut a = allapot.borrow_mut();
        if let Some((ut, fuggo_sorszam, blokkok)) = a.fuggoben.take() {
            if fuggo_sorszam != sorszam {
                a.fuggoben = Some((ut, fuggo_sorszam, blokkok));
            } else if ut == foto && sikeres {
                a.aktiv = !blokkok.is_empty();
                a.blokkok = blokkok;
                if a.foto.as_deref() == Some(foto) && !panel_nyitva {
                    a.piszkozat = match a.blokkok.first() {
                        Some(blokk) => Piszkozat::blokkbol(blokk, 0),
                        None => Piszkozat::default(),
                    };
                    a.kezdeti = a.piszkozat.clone();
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
            SZOVEG.with(|allapot| {
                let mut a = allapot.borrow_mut();
                if a.foto != foto {
                    let fuggoben = a.fuggoben.take();
                    *a = SzovegAllapotRust {
                        foto,
                        fuggoben,
                        ..SzovegAllapotRust::default()
                    };
                }
                let forras = a
                    .fuggoben
                    .as_ref()
                    .filter(|(ut, _, _)| Some(ut.as_path()) == a.foto.as_deref())
                    .map_or_else(|| a.blokkok.clone(), |(_, _, blokkok)| blokkok.clone());
                a.piszkozat = match forras.first() {
                    Some(blokk) if !blokk.tartalom.is_empty() => Piszkozat::blokkbol(blokk, 0),
                    _ => Piszkozat::default(),
                };
                a.kezdeti = a.piszkozat.clone();
            });
            let mut sz = szerkeszto.borrow_mut();
            sz.deritofeny_latogatas_lezar();
            sz.set_aktiv_eszkoz("text");
            app.set_szerkeszto_allapot(sz.feluleti_allapot());
            drop(sz);
            szinkron(app, true);
            let globalis = app.global::<SzovegAllapot>();
            globalis.set_fokusz_kerelem(globalis.get_fokusz_kerelem() + 1);
            Some(false)
        }
        "text-lapozas" => {
            SZOVEG.with(|allapot| {
                let mut a = allapot.borrow_mut();
                let fuggoben = a.fuggoben.take();
                *a = SzovegAllapotRust {
                    fuggoben,
                    ..SzovegAllapotRust::default()
                };
            });
            let mut sz = szerkeszto.borrow_mut();
            sz.set_aktiv_eszkoz("");
            app.set_szerkeszto_allapot(sz.feluleti_allapot());
            drop(sz);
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
            szinkron(app, false);
            Some(false)
        }
        _ if muvelet.starts_with("text-") => {
            let ertek = f64::from(ertek);
            let mut tartalom_valtozott = false;
            SZOVEG.with(|allapot| {
                let mut a = allapot.borrow_mut();
                let felirat = a.felirat.clone();
                if muvelet == "text-kijeloles" {
                    let index = ertek as usize;
                    // Függő mentés alatt a látszó, függő listából olvasunk.
                    let lathato = a
                        .fuggoben
                        .as_ref()
                        .filter(|(ut, _, _)| Some(ut.as_path()) == a.foto.as_deref())
                        .map(|(_, _, blokkok)| blokkok)
                        .unwrap_or(&a.blokkok);
                    if let Some(blokk) = lathato.get(index).cloned() {
                        a.piszkozat = Piszkozat::blokkbol(&blokk, index);
                    }
                    tartalom_valtozott = true;
                }
                let p = &mut a.piszkozat;
                match muvelet {
                    "text-kijeloles" => {}
                    "text-mozgatas-x" => {
                        p.van_hely = true;
                        p.torolve = false;
                        p.x = ertek.clamp(0.0, 1.0);
                    }
                    "text-mozgatas-y" => p.y = ertek.clamp(0.0, 1.0),
                    "text-forgatas" => p.forgatas = forgatas_illesztese(ertek),
                    "text-hely-x" => {
                        if p.kijelolt.is_some() {
                            p.tartalom.clear();
                        }
                        p.kijelolt = None;
                        p.van_hely = true;
                        p.torolve = false;
                        p.x = ertek.clamp(0.0, 1.0);
                        tartalom_valtozott = true;
                    }
                    "text-hely-y" => p.y = ertek.clamp(0.0, 1.0),
                    "text-betutipus" => {
                        if let Some(nev) = VALASZTHATO_BETUTIPUSOK.get(ertek as usize) {
                            p.betutipus = (*nev).to_owned();
                            p.betutipus_valtozott = true;
                        }
                    }
                    "text-meret" => {
                        p.meret = MERETEK
                            .iter()
                            .min_by(|a, b| (*a - ertek).abs().total_cmp(&(*b - ertek).abs()))
                            .copied()
                            .unwrap_or(12.0)
                    }
                    "text-igazitas" => p.igazitas = ertek.clamp(0.0, 2.0) as u32,
                    "text-kitolto-szin" => p.kitolto_rgb = ertek as u32,
                    "text-korvonal-szin" => p.korvonal_rgb = ertek as u32,
                    "text-korvonal-vastagsag" => p.korvonal_vastagsag = ertek.clamp(0.0, 1.0),
                    "text-csak-korvonal" => p.csak_korvonal = ertek > 0.5,
                    "text-atlatszosag" => p.atlatszosag = ertek.clamp(0.0, 1.0),
                    "text-torles" => {
                        p.regiek_torolve = true;
                        p.torolve = true;
                        p.tartalom.clear();
                        p.van_hely = false;
                        p.kijelolt = None;
                    }
                    "text-felirat" => {
                        if !felirat.trim().is_empty() {
                            p.tartalom = felirat;
                            p.van_hely = true;
                            p.torolve = false;
                            tartalom_valtozott = true;
                        }
                    }
                    "text-stilus" => match ertek as i32 {
                        0 => p.felkover = !p.felkover,
                        1 => p.dolt = !p.dolt,
                        _ => p.alahuzott = !p.alahuzott,
                    },
                    _ => {
                        if let Some(tartalom) = muvelet.strip_prefix("text-tartalom:") {
                            p.tartalom = tartalom.to_owned();
                            if !tartalom.is_empty() {
                                p.torolve = false;
                                p.van_hely = true;
                            }
                        }
                    }
                }
            });
            if muvelet.starts_with("text-tartalom:") {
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
