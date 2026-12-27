//! A Szöveg eszköz állapota, rajzolása és mentése (#597, #751): a mentett
//! blokkok betöltése, kattintásos kijelölése, piszkozatkezelés, színkerék/MRU,
//! feliratátvétel rákérdezése, valamint az Alkalmaz ini-írása.

use super::{Allapot, AppWindow, Szerkeszto, SzerkesztoMunkas};
use crate::beallitas_tar::{BeallitasIro, KULCS_FELIRAT_ATVETEL_KIHAGYASA};
use crate::mappalista_nezet::TaroltErtek;
use crate::munkasok::SzovegBetoltes;
use crate::szoveg_betuk::{bekot_rajzolo, betutipusok_szinkron};
use crate::{SzovegAllapot, SzovegBlokkAdat};
use pr_render::lanc::szoveg::SzovegBlokk;
use pr_render::szoveg_horgony::uj_felirat_szoge;
use slint::{Color, ComponentHandle, Model, VecModel};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

#[path = "szerkeszto_szoveg_forgatas.rs"]
mod forgatas;
#[path = "szerkeszto_szoveg_kurzor.rs"]
mod kurzor;
#[path = "szerkeszto_szoveg_piszkozat.rs"]
mod piszkozat;
use kurzor::{fokusz_kerelem, kijelolest_bekot};
use piszkozat::{
    athelyezve, azonos_sorszam, felretesz, legkozelebbi_meret, modositasokkal, nelkule,
    szoveg_mentese, visszahoz, Piszkozat,
};

#[derive(Default)]
struct SzovegAllapotRust {
    foto: Option<PathBuf>,
    blokkok: Vec<SzovegBlokk>,
    aktiv: bool,
    hibas: bool,
    felirat: String,
    piszkozat: Piszkozat,
    kezdeti: Piszkozat,
    /// A kijelölésből elhagyott, de még nem mentett mozgatások és forgatások.
    modositott: Vec<Piszkozat>,
    /// A húzás kezdetén álló mentett pont: ebből jön a megengedett tartomány.
    huzas_kezdet: Option<(f64, f64)>,
    fuggoben: Option<(PathBuf, u64, Vec<SzovegBlokk>)>,
    iro: Option<Rc<BeallitasIro>>,
    felirat_atvetel_kihagyva: bool,
}

impl SzovegAllapotRust {
    /// A fotó mostani blokkjai: az épp mentés alatt álló lista, ha ehhez a fotóhoz
    /// van ilyen, különben a lemezről olvasott. A panel ebből nyílik, és az Alkalmaz
    /// is ebbe ír, különben a mentés alatti második Alkalmaz megkettőzné a feliratot.
    fn mostani_blokkok(&self) -> &[SzovegBlokk] {
        match &self.fuggoben {
            Some((ut, _, blokkok)) if Some(ut.as_path()) == self.foto.as_deref() => blokkok,
            _ => &self.blokkok,
        }
    }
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
pub(crate) fn felirat_atvetel_kihagyva_beallit(
    tarolt: &crate::beallitas_tar::TaroltMappalistaAdat,
) {
    let ertek = tarolt.felirat_atvetel_kihagyva.as_deref() == Some("true");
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

    forgatas_bekotese(app);
    kijelolest_bekot(app);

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
                // a PicasaPy csak a szöveget írja át: helyet az Igen sem ad
                if !a.felirat.trim().is_empty() {
                    a.piszkozat.tartalom = a.felirat.clone();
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
                fokusz_kerelem(&globalis, None);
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
                fokusz_kerelem(&globalis, None);
            }
        });
}

/// A képre kattintás találata és a forgatófogantyú húzása (#725).
fn forgatas_bekotese(app: &AppWindow) {
    let globalis = app.global::<SzovegAllapot>();
    let gyenge = app.as_weak();
    globalis.on_talalat(move |x, y, szel, mag| {
        gyenge.upgrade().map_or(0, |app| {
            let kep = (f64::from(szel), f64::from(mag));
            let sorszam = SZOVEG.with(|allapot| allapot.borrow().piszkozat.kijelolt);
            forgatas::talalat(&app, (f64::from(x), f64::from(y)), kep, sorszam)
        })
    });
    let gyenge = app.as_weak();
    globalis.on_forgatas_kezdet(move |szel, mag| {
        let Some(app) = gyenge.upgrade() else { return };
        forgatas::huzas_kezdet(&app, (f64::from(szel), f64::from(mag)));
    });
    let gyenge = app.as_weak();
    globalis.on_forgatas_huzas(move |nyers| {
        let Some(app) = gyenge.upgrade() else { return };
        let Some((x, y, szog)) = forgatas::huzas(f64::from(nyers)) else {
            return;
        };
        SZOVEG.with(|allapot| {
            let mut a = allapot.borrow_mut();
            a.piszkozat.x = x;
            a.piszkozat.y = y;
            a.piszkozat.forgatas = szog;
        });
        szinkron(&app, true);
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
        globalis.set_kijelolt(p.kijelolt.is_some());
        globalis.set_torolve(p.torolve);
        globalis.set_mentett(a.aktiv && !a.blokkok.is_empty());
        globalis.set_fuggoben(a.fuggoben.is_some());
        globalis.set_hibas(a.hibas);
        globalis.set_felirat_van(!a.felirat.trim().is_empty());
        globalis.set_alkalmazhato(!a.hibas && p.alkalmazhato());
        globalis.set_x(p.x as f32);
        globalis.set_y(p.y as f32);
        globalis.set_meret(p.meret.round() as i32);
        // a lista a legközelebbi értéket mutatja, a rajz is azzal készül
        globalis.set_meret_lista(legkozelebbi_meret(p.meret) as i32);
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
        let latszo: Vec<(usize, SzovegBlokk)> =
            if ((p.torolve || p.regiek_torolve) && panel_nyitva) || !aktiv {
                Vec::new()
            } else {
                modositasokkal(fuggo.unwrap_or(&a.blokkok), &a.modositott)
                    .into_iter()
                    .enumerate()
                    .filter(|(index, _)| !(panel_nyitva && p.kijelolt == Some(*index)))
                    .collect()
            };
        // a néző képébe a közös rajzoló ezeket rajzolja (#815)
        let beegetendo = latszo.iter().map(|(_, blokk)| blokk.clone()).collect();
        crate::nezo_felirat::blokkok_beallit(app, beegetendo);
        let lathato: Vec<SzovegBlokkAdat> = latszo
            .iter()
            .map(|(index, blokk)| SzovegBlokkAdat {
                index: *index as i32,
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
            .collect();
        globalis.set_blokkok(Rc::new(VecModel::from(lathato)).into());
    });
}

/// Kötegelt feliratmutatás vagy -rejtés a nézett képen (#944): csak a láthatóság változik,
/// a kép és a szerkesztő előzménye marad.
pub(crate) fn lathatosag_valtozott(app: &AppWindow, foto: &Path, lathato: bool) {
    let sajat = SZOVEG.with(|allapot| {
        let mut a = allapot.borrow_mut();
        let sajat = a.foto.as_deref() == Some(foto);
        if sajat {
            a.aktiv = lathato;
        }
        sajat
    });
    if sajat {
        let panel_nyitva = app.get_szerkeszto_allapot().aktiv_eszkoz == "text";
        szinkron(app, panel_nyitva);
    }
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
            a.modositott = athelyezve(&a.modositott, &uj_blokkok);
            a.piszkozat = a.piszkozat.ujratoltve(&uj_blokkok);
            a.blokkok = uj_blokkok;
            a.aktiv = uj_aktiv;
            a.hibas = betoltes.hibas;
            a.felirat = betoltes.felirat;
            a.fuggoben = fuggoben;
            return;
        }
        let piszkozat = if panel_nyitva {
            Piszkozat::elso_blokkbol(&uj_blokkok)
        } else {
            Piszkozat::default()
        };
        let kezdeti = piszkozat.clone();
        *a = SzovegAllapotRust {
            foto: Some(foto.to_path_buf()),
            blokkok: uj_blokkok,
            aktiv: uj_aktiv,
            hibas: betoltes.hibas,
            felirat: betoltes.felirat,
            piszkozat,
            kezdeti,
            modositott: Vec::new(),
            huzas_kezdet: None,
            fuggoben,
            iro: a.iro.clone(),
            felirat_atvetel_kihagyva: a.felirat_atvetel_kihagyva,
        };
    });
    szinkron(app, panel_nyitva);
}

/// A nézett fájlt átnevezték: a félbehagyott szöveg a kép új nevéhez tartozik.
pub(crate) fn atnevezve(regi: &Path, uj: &Path) {
    SZOVEG.with(|allapot| {
        let mut a = allapot.borrow_mut();
        if a.foto.as_deref() == Some(regi) {
            a.foto = Some(uj.to_path_buf());
        }
        if let Some(fuggo) = a.fuggoben.as_mut().filter(|fuggo| fuggo.0 == regi) {
            fuggo.0 = uj.to_path_buf();
        }
    });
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

/// Sikeres ini-írás után a mentett jelző és a blokklista csak a még nyitott fotónál frissül. A
/// mentést a sorszáma azonosítja, mert a fájlt közben átnevezhették.
pub(crate) fn mentes_kesz(app: &AppWindow, sorszam: u64, sikeres: bool) {
    let panel_nyitva = app.get_szerkeszto_allapot().aktiv_eszkoz == "text";
    SZOVEG.with(|allapot| {
        let mut a = allapot.borrow_mut();
        if let Some((ut, fuggo_sorszam, blokkok)) = a.fuggoben.take() {
            if fuggo_sorszam != sorszam {
                a.fuggoben = Some((ut, fuggo_sorszam, blokkok));
            } else if sikeres {
                if a.foto.as_ref() == Some(&ut) {
                    a.aktiv = !blokkok.is_empty();
                    a.blokkok = blokkok;
                    if !panel_nyitva {
                        a.piszkozat = Piszkozat::elso_blokkbol(&a.blokkok);
                        a.kezdeti = a.piszkozat.clone();
                    }
                }
            } else if a.foto.as_ref() == Some(&ut) {
                a.piszkozat = Piszkozat::elso_blokkbol(&a.blokkok);
                a.kezdeti = a.piszkozat.clone();
            }
        }
    });
    szinkron(app, panel_nyitva);
}

/// Lapozáskor a nyitott Szöveg eszköz piszkozata elvész, az eszköz nyitva marad.
pub(crate) fn lapozas(app: &AppWindow, sz: &mut Szerkeszto) {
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
    sz.set_aktiv_eszkoz("text");
    app.set_szerkeszto_allapot(sz.feluleti_allapot());
    let globalis = app.global::<SzovegAllapot>();
    globalis.set_szinvalaszto_nyitva(0);
    globalis.set_felirat_kerdes_nyitva(false);
    szinkron(app, false);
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
                let forras = a.mostani_blokkok().to_vec();
                // `textactive=0` mellett is az első blokk töltődik be, ahogy a
                // PicasaPy teszi; az Alkalmaz ezt írja felül.
                a.piszkozat = Piszkozat::elso_blokkbol(&forras);
                a.kezdeti = a.piszkozat.clone();
                a.modositott.clear();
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
                fokusz_kerelem(&globalis, None);
            }
            Some(false)
        }
        "text-lapozas" => {
            lapozas(app, &mut szerkeszto.borrow_mut());
            Some(false)
        }
        "text-cancel" => {
            SZOVEG.with(|allapot| {
                let mut a = allapot.borrow_mut();
                a.piszkozat = a.kezdeti.clone();
                a.modositott.clear();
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
                let (piszkozat, modositott) = SZOVEG.with(|allapot| {
                    let mut a = allapot.borrow_mut();
                    let modositott = std::mem::take(&mut a.modositott);
                    let uj_blokkok = a
                        .piszkozat
                        .alkalmazva_modositasokkal(a.mostani_blokkok(), &modositott);
                    a.fuggoben = Some((foto.ut.clone(), sorszam, uj_blokkok));
                    (a.piszkozat.clone(), modositott)
                });
                munkas.mentes_szoveggel(
                    id,
                    &foto,
                    sorszam,
                    lanc,
                    crop,
                    Some(Box::new(move |ini, szakasz| {
                        szoveg_mentese(ini, szakasz, &piszkozat, &modositott)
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
                // elforgatva a mentett sarok a képen kívül is lehet: a húzás a
                // kiinduló helyig (és a képen belül) mozoghat
                let (kx, ky) = a.huzas_kezdet.unwrap_or((a.piszkozat.x, a.piszkozat.y));
                match muvelet {
                    "text-huzas-kezdet" => {
                        a.huzas_kezdet = Some((a.piszkozat.x, a.piszkozat.y));
                    }
                    "text-mozgatas-x" => {
                        let p = &mut a.piszkozat;
                        p.van_hely = true;
                        p.torolve = false;
                        p.x = ertek.clamp(kx.min(0.0), kx.max(1.0));
                    }
                    "text-mozgatas-y" => {
                        a.piszkozat.y = ertek.clamp(ky.min(0.0), ky.max(1.0));
                    }
                    "text-hely-x" => {
                        let p = &mut a.piszkozat;
                        p.kijelolt = None;
                        p.eredeti = None;
                        p.forgatas = 0.0;
                        p.van_hely = true;
                        p.torolve = false;
                        p.x = ertek.clamp(0.0, 1.0);
                        tartalom_valtozott = true;
                        fokusz_kell = true;
                    }
                    // az új felirat a kép negyedfordulataival ellentétes szöget kap (#843)
                    "text-hely-lepes" => {
                        a.piszkozat.forgatas = uj_felirat_szoge(ertek as u8);
                    }
                    // a hely előbb y-ként érkezik: a régi felirat itt tehető félre
                    "text-hely-y" => {
                        a.modositott = felretesz(&a.modositott, &a.piszkozat);
                        a.piszkozat.y = ertek.clamp(0.0, 1.0);
                    }
                    "text-kijeloles" => {
                        let index = ertek.max(0.0) as usize;
                        // Függő mentés alatt a látszó, függő listából olvasunk.
                        let fuggo = a
                            .fuggoben
                            .as_ref()
                            .filter(|(ut, _, _)| Some(ut.as_path()) == a.foto.as_deref())
                            .map(|(_, _, blokkok)| blokkok);
                        let lathato = fuggo.or(aktiv.then_some(&a.blokkok));
                        let blokk = lathato.and_then(|blokkok| blokkok.get(index).cloned());
                        if let Some(blokk) = blokk.filter(|_| !a.piszkozat.regiek_torolve) {
                            let eredeti_sorszam =
                                lathato.map_or(0, |blokkok| azonos_sorszam(blokkok, index));
                            let felre = felretesz(&a.modositott, &a.piszkozat);
                            // az átlátszóság a PicasaPy-ban nem a felirathoz tartozik
                            let atlatszosag = a.piszkozat.atlatszosag;
                            a.piszkozat = visszahoz(&felre, &blokk, index, eredeti_sorszam);
                            a.piszkozat.atlatszosag = atlatszosag;
                            a.modositott = nelkule(&felre, &blokk, index, eredeti_sorszam);
                            tartalom_valtozott = true;
                            fokusz_kell = true;
                        }
                    }
                    "text-betutipus" => {
                        // a sorszám a látott listára szól: a háttérben közben bővülhetett a tár
                        let nevek = app.global::<SzovegAllapot>().get_betutipusok();
                        if let Some(nev) = nevek.row_data(ertek.max(0.0) as usize) {
                            a.piszkozat.betutipus = nev.to_string();
                            a.piszkozat.betutipus_valtozott = true;
                        }
                    }
                    "text-meret" => {
                        a.piszkozat.meret = legkozelebbi_meret(ertek);
                        a.piszkozat.meret_valtozott = true;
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
                        p.eredeti = None;
                        p.forgatas = 0.0;
                        a.modositott.clear();
                    }
                    "text-felirat" => {
                        if !felirat.trim().is_empty() {
                            let p = &mut a.piszkozat;
                            if p.tartalom.is_empty() || kihagyva {
                                p.tartalom = felirat;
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
            } else if tartalom_valtozott || !matches!(muvelet, "text-hely-y" | "text-huzas-kezdet")
            {
                szinkron(app, true);
            }
            if fokusz_kell {
                let globalis = app.global::<SzovegAllapot>();
                fokusz_kerelem(&globalis, None);
            }
            Some(false)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tesztek {
    use super::*;

    #[test]
    fn tdd751_mentes_alatti_masodik_alkalmaz_nem_kettozi_meg_a_feliratot() {
        let lemezen = SzovegBlokk::uj("Regi".to_owned(), 0.2, 0.2);
        let fuggo = SzovegBlokk::uj("Elso".to_owned(), 0.2, 0.2);
        let mut a = SzovegAllapotRust {
            foto: Some(PathBuf::from("/kepek/a.png")),
            blokkok: vec![lemezen.clone()],
            fuggoben: Some((PathBuf::from("/kepek/a.png"), 1, vec![fuggo])),
            ..SzovegAllapotRust::default()
        };
        a.piszkozat = Piszkozat::elso_blokkbol(a.mostani_blokkok());
        a.piszkozat.tartalom = "Masodik".to_owned();
        let uj = a.piszkozat.alkalmazva(a.mostani_blokkok());
        let tartalmak: Vec<&str> = uj.iter().map(|b| b.tartalom.as_str()).collect();
        assert_eq!(tartalmak, ["Masodik"]);
        // másik fotó függő mentése nem számít
        a.foto = Some(PathBuf::from("/kepek/b.png"));
        assert_eq!(a.mostani_blokkok()[0].tartalom, lemezen.tartalom);
    }
}
