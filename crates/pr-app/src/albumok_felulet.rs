//! A bal oldalsáv Albumok szakaszának Slint-oldali vezérlője (#362).
//!
//! Ez a modul kizárólag a felület szálán futó állapotot és szinkronizálást tartja;
//! lemezműveletet és adatbázis-lekérdezést nem végez.

use std::cell::RefCell;
use std::collections::HashSet;
use std::path::Path;
use std::rc::Rc;
use std::sync::mpsc::Sender;

use pr_scan::Valtozasok;
use slint::{ComponentHandle, Model, SharedString, VecModel};

use crate::album_nezet::FelretettKonyvtar;
use crate::albumlista::{self, AlbumLista, AlbumSor, AlbumSorTipus};
use crate::albumok_olvasas::AlbumForras;
use crate::felulet::{oldalsav_felulet::OldalsavKezelo, racs_felulet::FeluletiEsemeny};
use crate::felulet_generalt::KeptalcaAllapot;
use crate::kijeloles::Kijeloles;
use crate::munkasok::Mappa;
use crate::racsmodell::{Allapot, RacsModell};
use crate::{AlbumElem, AppWindow};

/// A bal oldalsáv Albumok szakaszának felületi állapota.
pub(crate) struct AlbumokKezelo {
    pub(crate) albumlista: AlbumLista,
    /// Az összes album: a menük és a névkeresés ebből dolgozik.
    pub(crate) lista: Rc<VecModel<AlbumElem>>,
    /// Keresés közben a bal hasáb szűrt listája; kereséstől függetlenül üres.
    pub(crate) talalati: Rc<VecModel<AlbumElem>>,
    aktiv_token: Option<String>,
    csukva: bool,
    /// Album-nézet alatt a teljes képtár; könyvtárnézetben üres.
    felretett: FelretettKonyvtar,
    /// A mappafigyelőnek átadandó forrás.
    forras: Option<AlbumForras>,
    rejtettek_latszanak: bool,
}

impl Default for AlbumokKezelo {
    fn default() -> Self {
        Self::uj(Rc::new(VecModel::default()))
    }
}

impl AlbumokKezelo {
    pub(crate) fn uj(lista: Rc<VecModel<AlbumElem>>) -> Self {
        Self {
            albumlista: albumlista::osszeallit(&[], 0),
            lista,
            talalati: Rc::default(),
            aktiv_token: None,
            csukva: false,
            felretett: FelretettKonyvtar::default(),
            forras: None,
            rejtettek_latszanak: false,
        }
    }

    pub(crate) fn szinkronizal(&self, app: &AppWindow) {
        let kereso = app.global::<crate::felulet_generalt::KeresoAllapot>();
        let elemek = self.slint_elemek();
        // a PicasaPy csak a bal hasábot szűri, a menük a teljes listát kapják (#1115)
        let talalati = if kereso.get_szoveges_kereses() {
            keresesi_elemek(&elemek, kereso.get_szoveg().as_str())
        } else {
            Vec::new()
        };
        lista_frissit(&self.lista, elemek);
        lista_frissit(&self.talalati, talalati);
        let aktiv = SharedString::from(self.aktiv_token.as_deref().unwrap_or(""));
        if app.get_aktiv_album() != aktiv {
            app.set_aktiv_album(aktiv);
            // a főmenü címe és a leírás tétele az albumé vagy a mappáé (#1038)
            crate::menusor_felulet::frissits(app);
        }
        app.set_albumok_csukva(self.csukva);
        app.global::<KeptalcaAllapot>().set_van_sajat_album(
            self.albumlista
                .albumok()
                .iter()
                .any(|sor| sor.tipus() == AlbumSorTipus::Felhasznaloi),
        );
    }

    fn slint_elemek(&self) -> Vec<AlbumElem> {
        self.albumlista
            .albumok()
            .iter()
            .filter_map(|sor| {
                let db = self
                    .albumlista
                    .sor_tagjai(sor, self.rejtettek_latszanak)
                    .count();
                if sor.tipus() == AlbumSorTipus::LegutobbFrissitett && db == 0 {
                    return None;
                }
                Some(slint_album_elem(sor, db))
            })
            .collect()
    }

    pub(crate) fn alkalmaz(&mut self, app: &AppWindow, lista: AlbumLista) {
        self.albumlista = lista.helyi_uresekkel(&self.albumlista);
        self.szinkronizal(app);
    }

    /// A megadott képek azonnal kikerülnek a Csillagozott képek albumból (#987).
    pub(crate) fn csillag_levetele(&mut self, app: &AppWindow, kepek: &HashSet<&Path>) {
        self.albumlista = self.albumlista.clone().csillag_nelkul(kepek);
        self.szinkronizal(app);
    }

    pub(crate) fn fejlec_kapcsol(&mut self, app: &AppWindow) {
        self.csukva = !self.csukva;
        self.szinkronizal(app);
    }

    pub(crate) fn aktiv_e(&self) -> bool {
        self.aktiv_token.is_some()
    }

    /// Album-nézetben a félretett teljes képtár: a mappaborítók ebből jönnek (#352).
    pub(crate) fn felretett(&self) -> Option<&FelretettKonyvtar> {
        self.aktiv_e().then_some(&self.felretett)
    }

    /// Album-nézetben a rács tartalma, könyvtárnézetben `None`. Az eltűnt album nézete üres,
    /// mint a PicasaPy-ban.
    pub(crate) fn nezet(&self) -> Option<Vec<Mappa>> {
        let token = self.aktiv_token.as_deref()?;
        Some(
            self.felretett.nezet(
                &self
                    .albumlista
                    .nezeti_tagok(token, self.rejtettek_latszanak),
            ),
        )
    }

    pub(crate) fn rejtettek_latszanak(&mut self, latszanak: bool) {
        self.rejtettek_latszanak = latszanak;
    }

    pub(crate) fn rejtettek_latszanak_e(&self) -> bool {
        self.rejtettek_latszanak
    }

    pub(crate) fn konyvtar_valtozott(&mut self, mappak: &[Mappa]) {
        if self.aktiv_e() {
            self.felretett = FelretettKonyvtar::uj(mappak.to_vec());
        }
    }

    /// Az album-nézet alatt betöltött mappadarabok.
    pub(crate) fn betoltott(&mut self, mappak: impl IntoIterator<Item = Mappa>) {
        for mappa in mappak {
            self.felretett.hozzafuz(mappa);
        }
    }

    pub(crate) fn forras_atvetele(&mut self, forras: Option<AlbumForras>) {
        if forras.is_some() {
            self.forras = forras;
        }
    }

    pub(crate) fn forras_atadasa(&mut self) -> Option<AlbumForras> {
        self.forras.take()
    }

    pub(crate) fn album_valasztas(
        &mut self,
        app: &AppWindow,
        allapot: &mut Allapot,
        kijeloles: &mut Kijeloles,
        modell: &RacsModell,
        token: &str,
    ) {
        if !self.albumlista.albumok().iter().any(|s| s.token() == token) {
            return;
        }
        if !self.aktiv_e() {
            self.felretett = FelretettKonyvtar::uj(allapot.konyvtar_pillanatkep());
        }
        self.aktiv_token = Some(token.to_owned());
        let nezet = self.nezet().unwrap_or_default();
        kijeloles.mappa_valtas();
        let _ = allapot.alkalmaz_valtozasok(&nezet, &Valtozasok::default());
        let _ = allapot.kijeloles_frissit(kijeloles.kijelolt());
        modell.ujraepit();
        app.set_gorgetes(0.0);
        self.szinkronizal(app);
    }

    pub(crate) fn vissza_konyvtarba(
        &mut self,
        app: &AppWindow,
        allapot: &mut Allapot,
        kijeloles: &mut Kijeloles,
        modell: &RacsModell,
    ) -> bool {
        if self.aktiv_token.take().is_none() {
            return false;
        }
        let mappak = std::mem::take(&mut self.felretett).kivesz();
        kijeloles.mappa_valtas();
        let _ = allapot.alkalmaz_valtozasok(&mappak, &Valtozasok::default());
        let _ = allapot.kijeloles_frissit(kijeloles.kijelolt());
        modell.ujraepit();
        self.szinkronizal(app);
        true
    }
}

fn slint_album_elem(sor: &AlbumSor, db: usize) -> AlbumElem {
    let nev = match sor.nev() {
        Some(nev) if !nev.trim().is_empty() => match nev {
            "Recently Updated" => "Legutóbb frissítve".to_owned(),
            "Starred photos" => "Csillagozott képek".to_owned(),
            mas => mas.to_owned(),
        },
        _ => {
            let rovid: String = sor.token().chars().take(8).collect();
            format!("Album {rovid}")
        }
    };
    let kulonleges = matches!(
        sor.tipus(),
        AlbumSorTipus::LegutobbFrissitett | AlbumSorTipus::Csillagozott
    );
    AlbumElem {
        token: SharedString::from(sor.token()),
        nev: SharedString::from(nev),
        db: db.min(i32::MAX as usize) as i32,
        kulonleges,
        mutat_darab: sor.tipus() != AlbumSorTipus::Csillagozott,
    }
}

/// Csak a megváltozott sorokat írja át.
fn lista_frissit(lista: &VecModel<AlbumElem>, elemek: Vec<AlbumElem>) {
    if elemek.len() != lista.row_count() {
        lista.set_vec(elemek);
        return;
    }
    for (index, elem) in elemek.into_iter().enumerate() {
        let egyezik = lista
            .row_data(index)
            .is_some_and(|regi| ugyanaz_az_album(&regi, &elem));
        if !egyezik {
            lista.set_row_data(index, elem);
        }
    }
}

/// Keresés közben a hasábban csak a keresőszóra illő nevű saját albumok maradnak.
fn keresesi_elemek(elemek: &[AlbumElem], keresoszoveg: &str) -> Vec<AlbumElem> {
    elemek
        .iter()
        .filter(|elem| !elem.kulonleges && keresesi_nev_egyezik(elem.nev.as_str(), keresoszoveg))
        .cloned()
        .collect()
}

fn ugyanaz_az_album(a: &AlbumElem, b: &AlbumElem) -> bool {
    a.token == b.token
        && a.nev == b.nev
        && a.db == b.db
        && a.kulonleges == b.kulonleges
        && a.mutat_darab == b.mutat_darab
}

/// PicasaPy `FolderPane._matchesSearchName`: minden szóközzel elválasztott kisbetűs
/// keresőszónak szerepelnie kell az album megjelenített nevében.
fn keresesi_nev_egyezik(nev: &str, keresoszoveg: &str) -> bool {
    let tisztitott = keresoszoveg.trim().to_lowercase();
    if tisztitott.is_empty() {
        return false;
    }
    let nev_kis = nev.to_lowercase();
    tisztitott
        .split_whitespace()
        .all(|szo| nev_kis.contains(szo))
}

/// Beköti az Albumok szakasz fejlécének és sorainak visszahívásait.
pub(crate) fn bekot_visszahivasok(
    app: &AppWindow,
    oldalsav_kezelo: &Rc<RefCell<OldalsavKezelo>>,
    felulet_ki: &Sender<FeluletiEsemeny>,
) {
    let ki = felulet_ki.clone();
    app.on_album_valasztva(move |token| {
        let _ = ki.send(FeluletiEsemeny::AlbumValasztva(token.into()));
    });

    let (gyenge, ok) = (app.as_weak(), Rc::clone(oldalsav_kezelo));
    app.on_albumfejlec_kapcsol(move || {
        let Some(app) = gyenge.upgrade() else { return };
        ok.borrow_mut().albumok.fejlec_kapcsol(&app);
    });
}

#[cfg(test)]
#[path = "albumok_felulet_tesztek.rs"]
mod tesztek;
