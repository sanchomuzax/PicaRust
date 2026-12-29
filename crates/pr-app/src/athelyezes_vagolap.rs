//! A fájl-vágólap beillesztésének háttérszálas előkészítése.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};

use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};

use crate::athelyezes::{self, Muveletek};
use crate::fajlmuveletek::{utkulcs, InditasMod, KotegEredmeny, MuveletFajta, UtSzabaly};
use crate::felulet::effektus_vagolap_felulet::tajekoztato_nyitasa;
use crate::rendszer_vagolap::{Fajlok, MenuVagolapEredmeny};
use crate::{AppWindow, AthelyezesAllapot, HibasavAllapot};

use super::{AthelyezesKezelo, Szakasz};

/// A fájl-vágólap beillesztésének célja: könyvtári mappa vagy saját album.
pub(super) enum BeillesztesCel {
    Mappa {
        cel: Option<PathBuf>,
        kozonseges_mappacel: bool,
    },
    Album(String),
}

/// PicasaPy `beillesztAVagolaprol`: fájl van a vágólapon, de nincs célmappa.
const MAPPA_KELL: [&str; 2] = [
    "Ennek a műveletnek az elvégzéséhez ki kell jelölnie egy",
    "mappát vagy egy albumot.",
];

fn utak_modell(utak: &[PathBuf]) -> ModelRc<SharedString> {
    let elemek: Vec<SharedString> = utak
        .iter()
        .map(|ut| ut.to_string_lossy().into_owned().into())
        .collect();
    ModelRc::new(VecModel::from(elemek))
}

/// A menünyitás háttérszálas válaszából frissíti a Slint vágólap- és azonos-mappa mezőit.
pub(super) fn menu_vagolap_alkalmaz(app: &AppWindow, eredmeny: MenuVagolapEredmeny) {
    let allapot = app.global::<AthelyezesAllapot>();
    let olvasva = eredmeny.olvasott.is_some();
    let rendszer_utak = eredmeny.olvasott.map(|(utak, _)| utak).unwrap_or_default();
    allapot.set_rendszer_vagolap_olvasva(olvasva);
    allapot.set_rendszer_vagolap_utak(utak_modell(&rendszer_utak));
    allapot.set_vagolap_cel_ut(
        eredmeny
            .cel_ut
            .as_ref()
            .map(|ut| ut.to_string_lossy().into_owned())
            .unwrap_or_default()
            .into(),
    );
    allapot.set_vagolap_cel_kulcs(eredmeny.cel_kulcs.into());
    allapot.set_vagolap_vizsgalt_utak(utak_modell(&eredmeny.vizsgalt_utak));
    let kulcsok: Vec<SharedString> = eredmeny.szulo_kulcsok.into_iter().map(Into::into).collect();
    allapot.set_vagolap_szulo_kulcsok(ModelRc::new(VecModel::from(kulcsok)));
}

#[cfg(test)]
pub(super) fn futo_muveletek(kezelo: &AthelyezesKezelo) -> Muveletek {
    kezelo
        .masolas_teszt_muveletek
        .unwrap_or_else(Muveletek::valodi)
}

#[cfg(not(test))]
pub(super) fn futo_muveletek(_kezelo: &AthelyezesKezelo) -> Muveletek {
    Muveletek::valodi()
}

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
    allapot.set_fajl_vagolap_utak(utak_modell(utak));
    allapot.set_fajl_vagolap_vagas(*vagas);
}

impl AthelyezesKezelo {
    pub(crate) fn album_beillesztes_kivesz(&mut self) -> Option<(String, Vec<PathBuf>)> {
        self.album_beillesztes_keres.take()
    }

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
        let beillesztett: Vec<PathBuf> = eredmeny
            .kesz
            .iter()
            .map(|(forras, _)| forras)
            .chain(&eredmeny.kihagyott)
            .cloned()
            .collect();
        self.urites_sikeres_utak_utan(app, &beillesztett);
    }

    /// Sikeres album-beillesztés után ugyanígy üríti a fájl-vágólapot (#988).
    pub(crate) fn urites_sikeres_album_beillesztes_utan(
        &mut self,
        app: &AppWindow,
        beillesztett: &[PathBuf],
    ) {
        self.urites_sikeres_utak_utan(app, beillesztett);
    }

    fn urites_sikeres_utak_utan(&mut self, app: &AppWindow, beillesztett: &[PathBuf]) {
        if beillesztett.is_empty() {
            return;
        }
        let (vagolap, _) = sajat_lista(app);
        let szabaly = UtSzabaly::futo();
        let egyezik = beillesztett.iter().all(|ut| {
            vagolap.contains(ut) || {
                let k = utkulcs(ut, szabaly);
                vagolap.iter().any(|v| utkulcs(v, szabaly) == k)
            }
        });
        if !egyezik {
            return;
        }
        sajat_lista_beallit(app, &(Vec::new(), false));
        self.rendszer_vagolap.urites_ha_sajat(beillesztett);
    }

    /// Beillesztés a célmappába: a rendszer vágólapjáról, és ha az nem olvasható, a program
    /// saját listájáról.
    pub(crate) fn vagolap_beillesztes(
        &mut self,
        app: &AppWindow,
        cel: Option<PathBuf>,
        kozonseges_mappacel: bool,
    ) {
        self.beillesztes_inditasa_vagy_olvasas(
            app,
            BeillesztesCel::Mappa {
                cel,
                kozonseges_mappacel,
            },
        );
    }

    /// Beillesztés saját albumba: fájlmásolás nélkül, a könyvtári képekből tagot csinál (#988).
    pub(crate) fn vagolap_beillesztes_albumba(&mut self, app: &AppWindow, token: String) {
        self.beillesztes_inditasa_vagy_olvasas(app, BeillesztesCel::Album(token));
    }

    fn beillesztes_inditasa_vagy_olvasas(&mut self, app: &AppWindow, cel: BeillesztesCel) {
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
        cel: BeillesztesCel,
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
    /// üzen; albumban az album-hozzáadási sorba adja át a vágólap fájljait.
    fn beillesztes_inditasa(
        &mut self,
        app: &AppWindow,
        cel: BeillesztesCel,
        (utak, vagas): Fajlok,
    ) {
        if utak.is_empty() {
            app.global::<HibasavAllapot>()
                .set_szoveg("Nincs beilleszthető fájl a vágólapon.".into());
            return;
        }
        match cel {
            BeillesztesCel::Album(token) => {
                self.album_beillesztes_keres = Some((token, utak));
            }
            BeillesztesCel::Mappa {
                cel,
                kozonseges_mappacel,
            } => {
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
                        kozonseges_mappacel,
                    },
                    // a célmappában már ott lévő fájl kimarad (PicasaPy `_paste_sources_outside`)
                    true,
                );
            }
        }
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
