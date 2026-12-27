//! A gyorsnéző nagyított nézetének teljes felbontású képe (#932): háttérszál dekódolja, a
//! megjelenítésig a képterülethez méretezett kép látszik.

use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};

use pr_thumbs::belyegkep::Pixelek;
use slint::{ComponentHandle, Image};

use crate::felulet_generalt::NezoNagyitasAllapot;
use crate::racsmodell::{kep_slintbe, Allapot};
use crate::{AppWindow, GyorsNezoAllapot};

/// A teljes kép, a forgatás előtti (vágott) mérettel.
type Eredmeny = Result<(Pixelek, (u32, u32)), String>;

/// Amelyik kép melyik forgatással látszik; változásakor a teljes kép elavul.
type Kulcs = (PathBuf, u8);

#[derive(Default)]
pub(super) struct TeljesKep {
    kert: Option<Kulcs>,
    varo: Option<Receiver<Eredmeny>>,
    /// A megérkezett teljes kép forgatás előtti mérete.
    meret: Option<(i32, i32)>,
}

impl TeljesKep {
    /// Ütemenként: az elavult kép eldobása, nagyításkor a kérés, a kész kép átvétele.
    pub(super) fn utem(&mut self, app: &AppWindow, allapot: &RefCell<Allapot>) {
        let gyorskep = app.global::<GyorsNezoAllapot>();
        let normal_nezo_nagyitva = !gyorskep.get_aktiv()
            && app.get_nezo_nyitva()
            && app.get_szerkeszto_allapot().aktiv_eszkoz.is_empty()
            && app.global::<NezoNagyitasAllapot>().get_ertek() > 0.0;
        let normal_nezo = !gyorskep.get_aktiv()
            && app.get_nezo_nyitva()
            && app.get_szerkeszto_allapot().aktiv_eszkoz.is_empty();
        let nezett = (gyorskep.get_aktiv() || normal_nezo)
            .then(|| super::nezo_adat(allapot))
            .flatten()
            .filter(|(_, video)| !video)
            .map(|(kep, _)| (kep, app.get_nezo_forgatas().rem_euclid(4) as u8));
        if self.kert.is_some() && self.kert != nezett {
            (self.kert, self.varo, self.meret) = (None, None, None);
            gyorskep.set_teljes_kep(Image::default());
        }
        if self.kert.is_none() && (gyorskep.get_nagyitas() > 0.0 || normal_nezo_nagyitva) {
            if let Some((kep, forgatas)) = nezett {
                self.kert = Some((kep.clone(), forgatas));
                self.varo = Some(betoltes(kep, forgatas));
            }
        }
        match self.varo.as_ref().map(Receiver::try_recv) {
            Some(Ok(Ok((pixelek, (szel, mag))))) => {
                self.varo = None;
                let egesz = |el: u32| i32::try_from(el).unwrap_or(i32::MAX);
                self.meret = Some((egesz(szel), egesz(mag)));
                gyorskep.set_teljes_kep(kep_slintbe(&pixelek));
            }
            Some(Ok(Err(hiba))) => {
                self.varo = None;
                crate::naplo(&format!("gyorsnéző: a teljes kép nem olvasható: {hiba}"));
            }
            Some(Err(TryRecvError::Disconnected)) => self.varo = None,
            Some(Err(TryRecvError::Empty)) | None => {}
        }
        // Az 1:1 mércéje a vágás utáni méret. Ütemenként írjuk, mert az átméretezés utáni
        // újradekódolás a vágatlan fájlméretet teszi vissza.
        if let Some((szel, mag)) = self.meret {
            gyorskep.set_fajl_szel(szel);
            gyorskep.set_fajl_mag(mag);
        }
    }
}

fn betoltes(kep: PathBuf, forgatas: u8) -> Receiver<Eredmeny> {
    let (ki, be) = mpsc::channel();
    std::thread::spawn(move || drop(ki.send(crate::munkasok::teljes_mentett_kep(&kep, forgatas))));
    be
}
