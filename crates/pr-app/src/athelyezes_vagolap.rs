//! A fájl-vágólap beillesztésének háttérszálas előkészítése.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};

use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};

use crate::athelyezes;
use crate::fajlmuveletek::{InditasMod, KotegEredmeny, MuveletFajta};
use crate::felulet::effektus_vagolap_felulet::tajekoztato_nyitasa;
use crate::rendszer_vagolap::Fajlok;
use crate::{AppWindow, AthelyezesAllapot, HibasavAllapot};

use super::{AthelyezesKezelo, Szakasz};

/// PicasaPy `beillesztAVagolaprol`: fájl van a vágólapon, de nincs célmappa.
const MAPPA_KELL: [&str; 2] = [
    "Ennek a műveletnek az elvégzéséhez ki kell jelölnie egy",
    "mappát vagy egy albumot.",
];

/// A program saját fájllistája: a menü engedélyezése ebből dolgozik, és ez él, ha a rendszer
/// vágólapja nem olvasható.
fn sajat_lista(app: &AppWindow) -> Fajlok {
    let allapot = app.global::<AthelyezesAllapot>();
    let utak = allapot
        .get_fajl_vagolap_utak()
        .iter()
        .map(|ut| PathBuf::from(ut.as_str()))
        .collect();
    (utak, allapot.get_fajl_vagolap_vagas())
}

fn sajat_lista_beallit(app: &AppWindow, (utak, vagas): &Fajlok) {
    let allapot = app.global::<AthelyezesAllapot>();
    let utak: Vec<SharedString> = utak
        .iter()
        .map(|ut| ut.to_string_lossy().into_owned().into())
        .collect();
    allapot.set_fajl_vagolap_utak(ModelRc::new(VecModel::from(utak)));
    allapot.set_fajl_vagolap_vagas(*vagas);
}

impl AthelyezesKezelo {
    /// A hibátlanul lefutott beillesztés után a fájl-vágólap kiürül (PicasaPy
    /// `_urit_sikeres_beillesztes_utan`): a kivágott fájlok útja már nem létezik, a másoltakat
    /// nem illesztik be kétszer véletlenül. Hiba vagy közben történt új másolás után a lista
    /// marad.
    pub(super) fn urites_sikeres_beillesztes_utan(
        &mut self,
        app: &AppWindow,
        eredmeny: &KotegEredmeny,
    ) {
        if !eredmeny.hibas.is_empty() || !eredmeny.meg_sem_probalva.is_empty() {
            return;
        }
        let (vagolap, _) = sajat_lista(app);
        let beillesztett: Vec<PathBuf> = eredmeny
            .kesz
            .iter()
            .map(|(forras, _)| forras)
            .chain(&eredmeny.kihagyott)
            .cloned()
            .collect();
        if beillesztett.is_empty() || !beillesztett.iter().all(|ut| vagolap.contains(ut)) {
            return;
        }
        sajat_lista_beallit(app, &(Vec::new(), false));
        self.rendszer_vagolap.urites_ha_sajat(&beillesztett);
    }

    /// Beillesztés a célmappába: a rendszer vágólapjáról, és ha az nem olvasható, a program
    /// saját listájáról.
    pub(crate) fn vagolap_beillesztes(&mut self, app: &AppWindow, cel: Option<PathBuf>) {
        if !matches!(self.szakasz, Szakasz::Nyugalom) {
            return;
        }
        match self.rendszer_vagolap.olvas() {
            Some(be) => self.szakasz = Szakasz::VagolapOlvasas(be, cel),
            None => self.beillesztes_inditasa(app, cel, sajat_lista(app)),
        }
    }

    pub(super) fn vagolap_olvasas_utem(
        &mut self,
        app: &AppWindow,
        be: Receiver<Option<Fajlok>>,
        cel: Option<PathBuf>,
    ) {
        match be.try_recv() {
            Ok(Some(olvasott)) => {
                sajat_lista_beallit(app, &olvasott);
                self.beillesztes_inditasa(app, cel, olvasott);
            }
            Ok(None) => self.beillesztes_inditasa(app, cel, sajat_lista(app)),
            Err(TryRecvError::Empty) => self.szakasz = Szakasz::VagolapOlvasas(be, cel),
            Err(TryRecvError::Disconnected) => {
                self.hiba(app, "a vágólap olvasása megszakadt".to_owned());
            }
        }
    }

    /// PicasaPy `beillesztAVagolaprol`: üres vágólapnál a sávon, célmappa nélkül ablakban
    /// üzen.
    fn beillesztes_inditasa(
        &mut self,
        app: &AppWindow,
        cel: Option<PathBuf>,
        (utak, vagas): Fajlok,
    ) {
        if utak.is_empty() {
            app.global::<HibasavAllapot>()
                .set_szoveg("Nincs beilleszthető fájl a vágólapon.".into());
            return;
        }
        let Some(cel) = cel else {
            tajekoztato_nyitasa(app, MAPPA_KELL);
            return;
        };
        let muvelet = if vagas {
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
            // a célmappában már ott lévő fájl kimarad (PicasaPy `_paste_sources_outside`)
            true,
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
