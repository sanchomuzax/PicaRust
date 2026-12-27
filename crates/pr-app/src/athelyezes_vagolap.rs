//! A fájl-vágólap beillesztésének háttérszálas előkészítése.

use std::path::PathBuf;
use std::sync::mpsc;

use slint::{ComponentHandle, Model};

use crate::athelyezes;
use crate::fajlmuveletek::{InditasMod, MuveletFajta};
use crate::{AppWindow, AthelyezesAllapot, HibasavAllapot};

use super::{AthelyezesKezelo, Szakasz};

impl AthelyezesKezelo {
    /// A vágólap tartalmát az aktív könyvtári mappába illeszti be.
    pub(crate) fn vagolap_beillesztes(&mut self, app: &AppWindow) {
        if !matches!(self.szakasz, Szakasz::Nyugalom) {
            return;
        }
        let allapot = app.global::<AthelyezesAllapot>();
        let vagolap = allapot.get_fajl_vagolap_utak();
        let utak: Vec<PathBuf> = (0..vagolap.row_count())
            .filter_map(|index| vagolap.row_data(index))
            .map(|ut| PathBuf::from(ut.as_str()))
            .collect();
        let Some(cel) = crate::lemezen_megkeres_felulet::megnyitott_mappa(app) else {
            return;
        };
        if utak.is_empty() {
            app.global::<HibasavAllapot>()
                .set_szoveg("Nincs fájl a vágólapon a beillesztéshez.".into());
            return;
        }
        let muvelet = if allapot.get_fajl_vagolap_vagas() {
            MuveletFajta::Athelyezes
        } else {
            MuveletFajta::Masolas
        };
        self.elokeszit(
            utak,
            cel,
            InditasMod::VagolapBeillesztes {
                muvelet,
                kozonseges_mappacel: true,
            },
            false,
        );
    }

    /// A lemezbeolvasás és a bemenet elkészítése háttérszálon fut.
    pub(super) fn elokeszit(
        &mut self,
        utak: Vec<PathBuf>,
        cel: PathBuf,
        inditas: InditasMod,
        szur_sajatutat: bool,
    ) {
        let (ki, be) = mpsc::channel();
        std::thread::spawn(move || {
            let utak = if szur_sajatutat {
                athelyezes::mas_mappaban_levok(utak, &cel)
            } else {
                utak
            };
            let bemenet = if utak.is_empty() {
                Ok(None)
            } else {
                athelyezes::bemenet_beolvas(utak, &cel)
                    .map(Some)
                    .map_err(|hiba| format!("{}: {hiba}", cel.display()))
            };
            let _ = ki.send(bemenet);
        });
        self.szakasz = Szakasz::Elokeszites(be, inditas);
    }
}
