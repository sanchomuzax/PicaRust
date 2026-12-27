//! A nagyított nézet teljes felbontású képe (#932, #965): háttérszál dekódolja, a
//! megjelenítésig a képterülethez méretezett kép látszik. A gyorsnéző a mentett képet, a
//! rendes néző a szerkesztő legutóbbi tartalmát mutatja.

use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};

use pr_render::lanc::szoveg::SzovegBlokk;
use pr_thumbs::belyegkep::Pixelek;
use slint::{ComponentHandle, Image};

use crate::felulet_generalt::NezoNagyitasAllapot;
use crate::nezo_megjelenitett::{self, Megjelenitett};
use crate::racsmodell::{kep_slintbe, Allapot};
use crate::{AppWindow, GyorsNezoAllapot};

/// A teljes kép, a forgatás előtti (vágott) mérettel.
type Eredmeny = Result<(Pixelek, (u32, u32)), String>;

/// A szerkesztett tartalom; változásakor a teljes kép elavul.
#[derive(Clone, PartialEq)]
struct Tartalom {
    lanc: String,
    crop: Option<String>,
    blokkok: Vec<SzovegBlokk>,
}

/// Amelyik kép melyik forgatással és tartalommal látszik. A gyorsnéző a mentett képet
/// mutatja, ott nincs külön tartalom.
#[derive(Clone, PartialEq)]
struct Kulcs {
    kep: PathBuf,
    forgatas: u8,
    tartalom: Option<Tartalom>,
}

#[derive(Default)]
pub(super) struct TeljesKep {
    /// A kint lévő teljes kép kulcsa és forgatás előtti mérete.
    kesz: Option<(Kulcs, (i32, i32))>,
    /// Legfeljebb egy dekódolás képenként: a csúszka húzása nem indít újabb szálakat.
    varo: Option<(Kulcs, Receiver<Eredmeny>)>,
    /// Az olvashatatlannak bizonyult kérés nem indul újra.
    hibas: Option<Kulcs>,
}

impl TeljesKep {
    /// Ütemenként: az elavult kép eldobása, nagyításkor a kérés, a kész kép átvétele.
    pub(super) fn utem(&mut self, app: &AppWindow, allapot: &RefCell<Allapot>) {
        let gyorskep = app.global::<GyorsNezoAllapot>();
        let gyors = gyorskep.get_aktiv();
        let megjelenitett = (!gyors && app.get_nezo_nyitva())
            .then(|| allapot.borrow().nezo_horgony())
            .flatten()
            .and_then(nezo_megjelenitett::utolso);
        let kert = kert_kulcs(app, allapot, gyors, megjelenitett.as_ref());
        if self
            .kesz
            .as_ref()
            .is_some_and(|(kulcs, _)| Some(kulcs) != kert.as_ref())
        {
            self.kesz = None;
            gyorskep.set_teljes_kep(Image::default());
        }
        // más képnél a futó dekódolás eldobható, ugyanannál kivárjuk
        if self
            .varo
            .as_ref()
            .is_some_and(|(kulcs, _)| kert.as_ref().is_none_or(|uj| uj.kep != kulcs.kep))
        {
            self.varo = None;
        }
        self.atvesz(&gyorskep, kert.as_ref());
        let nagyitva = if gyors {
            gyorskep.get_nagyitas() > 0.0
        } else {
            app.global::<NezoNagyitasAllapot>().get_ertek() > 0.0
        };
        if nagyitva && self.varo.is_none() {
            let kesz = self.kesz.as_ref().map(|(kulcs, _)| kulcs);
            if let Some(kulcs) =
                kert.filter(|kulcs| kesz != Some(kulcs) && self.hibas.as_ref() != Some(kulcs))
            {
                self.varo = Some((kulcs.clone(), betoltes(kulcs)));
            }
        }
        // Az 1:1 mércéje a vágás utáni méret. Ütemenként írjuk, mert az átméretezés utáni
        // újradekódolás a vágatlan fájlméretet teszi vissza.
        let meret = self
            .kesz
            .as_ref()
            .map(|(_, meret)| *meret)
            .or_else(|| megjelenitett.map(|m| egesz_meret(m.vagott_meret())));
        if let Some((szel, mag)) = meret {
            gyorskep.set_fajl_szel(szel);
            gyorskep.set_fajl_mag(mag);
        }
    }

    /// A megérkezett kép átvétele; az időközben elavultat eldobja.
    fn atvesz(&mut self, gyorskep: &GyorsNezoAllapot<'_>, kert: Option<&Kulcs>) {
        let Some((kulcs, valasz)) = self.varo.as_ref() else {
            return;
        };
        match valasz.try_recv() {
            Ok(Ok((pixelek, meret))) => {
                if Some(kulcs) == kert {
                    self.kesz = Some((kulcs.clone(), egesz_meret(meret)));
                    gyorskep.set_teljes_kep(kep_slintbe(&pixelek));
                }
                self.varo = None;
            }
            Ok(Err(hiba)) => {
                crate::naplo(&format!(
                    "nagyított nézet: a teljes kép nem olvasható: {hiba}"
                ));
                self.hibas = Some(kulcs.clone());
                self.varo = None;
            }
            Err(TryRecvError::Disconnected) => self.varo = None,
            Err(TryRecvError::Empty) => {}
        }
    }
}

/// A most látszó kép kulcsa; videón, szerkesztőeszköz mellett és betöltés előtt nincs.
fn kert_kulcs(
    app: &AppWindow,
    allapot: &RefCell<Allapot>,
    gyors: bool,
    megjelenitett: Option<&Megjelenitett>,
) -> Option<Kulcs> {
    if !gyors && !app.get_nezo_nyitva() {
        return None;
    }
    let (kep, video) = super::nezo_adat(allapot)?;
    if video {
        return None;
    }
    let tartalom = if gyors {
        None
    } else {
        if !app.get_szerkeszto_allapot().aktiv_eszkoz.is_empty() {
            return None;
        }
        let m = megjelenitett?;
        Some(Tartalom {
            lanc: m.lanc.clone(),
            crop: m.crop.clone(),
            blokkok: crate::nezo_felirat::beegetett_blokkok(),
        })
    };
    Some(Kulcs {
        kep,
        forgatas: app.get_nezo_forgatas().rem_euclid(4) as u8,
        tartalom,
    })
}

fn egesz_meret((szel, mag): (u32, u32)) -> (i32, i32) {
    let egesz = |el: u32| i32::try_from(el).unwrap_or(i32::MAX);
    (egesz(szel), egesz(mag))
}

fn betoltes(kulcs: Kulcs) -> Receiver<Eredmeny> {
    let (ki, be) = mpsc::channel();
    std::thread::spawn(move || {
        let Kulcs {
            kep,
            forgatas,
            tartalom,
        } = kulcs;
        let eredmeny = match tartalom {
            Some(t) => crate::munkasok::teljes_kep_tartalommal(
                &kep,
                forgatas,
                &t.lanc,
                t.crop.as_deref(),
                &t.blokkok,
            ),
            None => crate::munkasok::teljes_mentett_kep(&kep, forgatas),
        };
        drop(ki.send(eredmeny));
    });
    be
}
