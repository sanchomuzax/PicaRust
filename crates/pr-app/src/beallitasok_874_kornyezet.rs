//! A #874 maradék pontjait mérő próbák közös környezete.

use std::fs;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use slint::platform::software_renderer::MinimalSoftwareWindow;
use slint::{ComponentHandle, PhysicalSize, Rgb8Pixel};

use super::beallitasok_felulet_tesztek::{ures_rendszer_mappak, MunkaMappa};
use super::{bekot_kezelo, Orzo};
use crate::felulet::Kezelo;
use crate::felulet_generalt::{AppWindow, BeallitasokAllapot};
use crate::mappalista_nezet::TaroltErtek;
use crate::menusor_felulet::{bekot as menu_bekot, vegrehajt, Parancs};
use crate::ures_allapot::tesztek::probaablak;

pub(super) const SZELESSEG: u32 = 1000;
pub(super) const MAGASSAG: u32 = 680;

/// Amíg ez áll a rendszer-utótagban, a megnyitás háttérolvasása még nem érkezett meg.
const MEG_OLVAS: &str = "még olvas";

pub(super) struct Kornyezet {
    pub(super) munka: MunkaMappa,
    pub(super) keptar: PathBuf,
    pub(super) gyorstar: PathBuf,
    pub(super) ablak: Rc<MinimalSoftwareWindow>,
    pub(super) app: AppWindow,
    pub(super) kezelo: Kezelo,
    pub(super) orzo: Orzo,
}

impl Kornyezet {
    pub(super) fn uj(nev: &str) -> Result<Self, String> {
        Self::uj_mentett(nev, &[])
    }

    /// Mint az `uj`, de a `beallitasok.ini` már a program indulásakor tartalmazza a
    /// megadott kulcsokat.
    pub(super) fn uj_mentett(nev: &str, mentett: &[(&str, TaroltErtek)]) -> Result<Self, String> {
        let munka = MunkaMappa::uj(nev)?;
        let keptar = munka.0.join("Kepek");
        let gyorstar = munka.0.join("gyorstar");
        fs::create_dir_all(&keptar).map_err(|h| h.to_string())?;
        fs::create_dir_all(&gyorstar).map_err(|h| h.to_string())?;
        crate::beallitas_tar::kiir(&gyorstar, mentett)?;
        let (ablak, app) = probaablak()?;
        ablak.set_size(PhysicalSize::new(SZELESSEG, MAGASSAG));
        let kezelo = Kezelo::teszt_uj(
            &app,
            keptar.clone(),
            gyorstar.clone(),
            ures_rendszer_mappak(),
            Vec::new(),
        );
        menu_bekot(&app);
        let orzo = bekot_kezelo(&app, &kezelo);
        Ok(Self {
            munka,
            keptar,
            gyorstar,
            ablak,
            app,
            kezelo,
            orzo,
        })
    }

    /// Megnyitja a Beállításokat, és megvárja a háttérolvasás válaszát.
    pub(super) fn nyit(&mut self) {
        self.app
            .global::<BeallitasokAllapot>()
            .set_rendszer_utotag(MEG_OLVAS.into());
        vegrehajt(&self.app, Parancs::Beallitasok, &|| {});
        let hatar = Instant::now() + Duration::from_secs(30);
        while Instant::now() < hatar
            && self
                .app
                .global::<BeallitasokAllapot>()
                .get_rendszer_utotag()
                == MEG_OLVAS
        {
            self.porget(Duration::from_millis(15));
        }
        self.porget(Duration::from_millis(50));
    }

    /// A felület időzítőit és a háttérszálak válaszait dolgozza fel `ideig`.
    pub(super) fn porget(&mut self, ideig: Duration) {
        let hatar = Instant::now() + ideig;
        while Instant::now() < hatar {
            slint::platform::update_timers_and_animations();
            self.kezelo.utem(&self.app);
            std::thread::sleep(Duration::from_millis(15));
        }
    }

    pub(super) fn rajzol(&self) -> Vec<Rgb8Pixel> {
        let meret = self.ablak.size();
        let szel = (meret.width as usize).max(1);
        let mag = (meret.height as usize).max(1);
        let mut kep = vec![Rgb8Pixel::default(); szel * mag];
        self.ablak.request_redraw();
        self.ablak.draw_if_needed(|rajzolo| {
            rajzolo.render(&mut kep, szel);
        });
        kep
    }

    pub(super) fn keppont(&self, x: usize, y: usize) -> (u8, u8, u8) {
        let szel = (self.ablak.size().width as usize).max(1);
        let px = self.rajzol()[y * szel + x];
        (px.r, px.g, px.b)
    }
}
