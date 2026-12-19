//! A háttérből érkező képtárváltozás, albumlista és betöltési darab alkalmazása, album-nézetben
//! is (#362).

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

use pr_scan::Valtozasok;
use slint::Image;

use super::{Kezelo, UtemezettMappa};
use crate::album_nezet::FelretettKonyvtar;
use crate::albumlista::AlbumLista;
use crate::albumok_olvasas::AlbumForras;
use crate::munkasok::{self, Mappa, Munka};
use crate::valtozas_alkalmaz::{self, NezoEredmeny, NezoTeendo};
use crate::AppWindow;

impl Kezelo {
    /// A mappafigyelő változása. Album-nézetben a rács a nézetet kapja, az oldalsáv és a
    /// keresés a teljes képtárat.
    pub(super) fn valtozasok_erkeztek(
        &mut self,
        app: &AppWindow,
        valtozasok: Valtozasok,
        mappak: Vec<Mappa>,
    ) {
        self.mappa_sor.clear();
        if !mappak.is_empty() {
            self.indulo.sikeres_mappabetoltes();
        }
        let nezet = {
            let mut oldalsav = self.oldalsav_kezelo.borrow_mut();
            oldalsav.uj_kepek_erkeztek(&valtozasok.uj_kepek);
            oldalsav.alkalmaz_mappak(app, &mappak);
            oldalsav.albumok.konyvtar_valtozott(&mappak);
            oldalsav.albumok.nezet()
        };
        let mut munkak = self.racsot_cserel(app, &valtozasok, nezet.as_deref().unwrap_or(&mappak));
        if let Some(nezet) = &nezet {
            munkak.extend(nezeten_kivuli_munkak(&valtozasok, &mappak, nezet));
        }
        self.hatterbe_kuld(munkak);
        // album-nézetben a rácson kívüli változás is adhat új borítót, ezért mindig kér (#352)
        self.kuldd_borito_munkakat();
        self.kereses.borrow_mut().mappak_valtoztak(mappak);
    }

    /// A rács csak akkor épül újra, ha a rejtett képek változtak: az újraépítés elveszi a fókuszt a
    /// szerkesztés alatt álló leírásmezőtől.
    pub(super) fn racs_rejtett_adatai(
        &mut self,
        app: &AppWindow,
        rejtettek: HashSet<PathBuf>,
        sajat_rejtettek: HashSet<PathBuf>,
    ) {
        let valtozott = self
            .allapot
            .borrow_mut()
            .rejtett_adatok_beallit(rejtettek, sajat_rejtettek);
        if valtozott {
            self.modell.ujraepit();
            self.kijeloles_frissites(app);
        }
    }

    /// Új albumlista a háttérből; az induló lista hozza a mappafigyelőnek szánt forrást is.
    pub(super) fn album_adat_erkezett(
        &mut self,
        app: &AppWindow,
        lista: AlbumLista,
        forras: Option<AlbumForras>,
        index_frissult: bool,
    ) {
        let frissites_eredmeny = forras.is_none() && index_frissult;
        let rejtett_kepek = lista.rejtettek().clone();
        let rejtett_mappak = lista.rejtett_mappak().clone();
        self.racs_rejtett_adatai(app, rejtett_kepek.clone(), lista.sajat_rejtettek().clone());
        self.oldalsav_kezelo.borrow_mut().rejtett_adatok_beallit(
            app,
            rejtett_mappak,
            rejtett_kepek,
        );
        let indulo_olvasatlan = forras
            .as_ref()
            .map(|albumok| albumok.indulo_olvasatlan().clone())
            .unwrap_or_default();
        let nezet = {
            let mut oldalsav = self.oldalsav_kezelo.borrow_mut();
            if !indulo_olvasatlan.is_empty() {
                oldalsav.olvasatlan_betoltese(&indulo_olvasatlan);
                oldalsav.szinkronizal(app);
            }
            if frissites_eredmeny {
                let lezarhato = !self.kereses.borrow().adatkeres_fuggoben();
                oldalsav.index_frissites_kesz(lezarhato);
            }
            oldalsav.albumok.forras_atvetele(forras);
            oldalsav.albumok.alkalmaz(app, lista);
            oldalsav.albumok.nezet()
        };
        if let Some(nezet) = nezet {
            self.album_nezetet_frissit(app, &nezet);
        }
    }

    /// A teljes képtár: album-nézetben a rács csak az album részhalmaza, a teljes képtár a
    /// félretett könyvtárban van. Az újraolvasás összevetése ezt használja, különben az albumon
    /// kívüli képek újnak látszanának.
    pub(super) fn teljes_konyvtar(&self) -> Vec<Mappa> {
        let felretett = self
            .oldalsav_kezelo
            .borrow()
            .albumok
            .felretett()
            .map(FelretettKonyvtar::mappak_masolata);
        felretett.unwrap_or_else(|| self.allapot.borrow().konyvtar_pillanatkep())
    }

    /// Betöltés album-nézet alatt: a darabok a félretett képtárba kerülnek, a rács az albumé
    /// marad.
    pub(super) fn felvesz_album_mellett(&mut self, app: &AppWindow, mappak: Vec<UtemezettMappa>) {
        let munkak: Vec<Munka> = mappak
            .iter()
            .flat_map(|utemezett| &utemezett.mappa.fotok)
            .map(|foto| gyorstar_munka(foto.clone()))
            .collect();
        let nezet = {
            let mut oldalsav = self.oldalsav_kezelo.borrow_mut();
            oldalsav
                .albumok
                .betoltott(mappak.into_iter().map(|utemezett| utemezett.mappa));
            oldalsav.albumok.nezet()
        };
        self.indulo.sikeres_mappabetoltes();
        if let Some(nezet) = nezet {
            self.album_nezetet_frissit(app, &nezet);
        }
        self.hatterbe_kuld(munkak);
        self.kuldd_borito_munkakat();
    }

    /// Csak akkor cseréli az album-rácsot, ha a képei megváltoztak.
    pub(super) fn album_nezetet_frissit(&mut self, app: &AppWindow, nezet: &[Mappa]) {
        if !self.ugyanazok_a_kepek(nezet) {
            let munkak = self.racsot_cserel(app, &Valtozasok::default(), nezet);
            self.hatterbe_kuld(munkak);
        }
    }

    fn ugyanazok_a_kepek(&self, mappak: &[Mappa]) -> bool {
        let uj = mappak.iter().flat_map(|mappa| &mappa.fotok);
        self.allapot.borrow().fotok.iter().eq(uj)
    }

    /// Lecseréli a rács tartalmát, igazítja a kijelölést és a nézőt, és visszaadja az új és a
    /// módosult képek munkáit.
    fn racsot_cserel(
        &mut self,
        app: &AppWindow,
        valtozasok: &Valtozasok,
        mappak: &[Mappa],
    ) -> Vec<Munka> {
        let mas_kepek = !self.ugyanazok_a_kepek(mappak);
        let alkalmazas = valtozas_alkalmaz::alkalmaz(
            &mut self.allapot.borrow_mut(),
            &mut self.kijeloles,
            valtozasok,
            mappak,
        );
        let kijeloles_sorai = self
            .allapot
            .borrow_mut()
            .kijeloles_frissit(self.kijeloles.kijelolt());
        // a kép helyi menüje a megmaradt kijelöléssel számoljon (#357)
        self.kijeloles_kozzetetele(app);
        if alkalmazas.racs_frissult || mas_kepek {
            self.modell.ujraepit();
            crate::helyimenu_felulet::zarj(app); // a megjelölt sorszám elavulhatott
        } else {
            for sor in kijeloles_sorai {
                self.modell.sor_valtozott(sor);
            }
        }
        self.nezot_igazit(app, &alkalmazas.nezo);
        if app.get_nezo_nyitva() {
            self.allapotsor(app);
        }
        alkalmazas.munkak
    }

    fn nezot_igazit(&self, app: &AppWindow, nezo: &NezoEredmeny) {
        match valtozas_alkalmaz::feluleti_nezo_dontes(nezo, app.get_nezo_nyitva()) {
            NezoTeendo::NemTeendo => {
                if app.get_nezo_nyitva() && matches!(nezo, NezoEredmeny::Valtozatlan) {
                    if let Some(uj_id) = self.allapot.borrow().nezett {
                        let mut szerkeszto = self.szerkeszto.borrow_mut();
                        if szerkeszto.kep_id().is_some() && szerkeszto.kep_id() != Some(uj_id) {
                            szerkeszto.kep_id_frissitese(Some(uj_id));
                        }
                    }
                }
            }
            NezoTeendo::Ujratoltes => {
                if let NezoEredmeny::Ujratoltendo { id, foto } = nezo {
                    let mut szerkeszto = self.szerkeszto.borrow_mut();
                    szerkeszto.betoltes_kezdese(*id);
                    app.set_szerkeszto_allapot(szerkeszto.feluleti_allapot());
                    drop(szerkeszto);
                    app.set_nezo_cim(foto.ut.display().to_string().into());
                    app.set_nezo_kep(Image::default());
                    let (sorszam, szerkesztes) = {
                        let mut allapot = self.allapot.borrow_mut();
                        let sorszam = allapot.nagy_kep_sorszam_novel();
                        let szerkesztes = allapot.fuggoben_levo_szerkesztes(&foto.ut);
                        (sorszam, szerkesztes)
                    };
                    munkasok::nagy_kep(
                        *id,
                        sorszam,
                        foto.clone(),
                        szerkesztes,
                        self.eredmeny_ki.clone(),
                    );
                }
            }
            NezoTeendo::Kiurites => {
                let mut szerkeszto = self.szerkeszto.borrow_mut();
                szerkeszto.uresre();
                app.set_szerkeszto_allapot(szerkeszto.feluleti_allapot());
                drop(szerkeszto);
                app.set_nezo_cim(String::new().into());
                app.set_nezo_kep(Image::default());
            }
        }
    }

    /// Arckeresésre és bélyegképre küldi a képeket.
    fn hatterbe_kuld(&mut self, munkak: Vec<Munka>) {
        for munka in &munkak {
            let foto = &munka.foto;
            if !munkasok::arckeresesbol_kimarad(foto, &self.indulo.arc_kesz_kulcsok) {
                self.arc_szamlalo.osszes.fetch_add(1, Ordering::SeqCst);
                let _ = self.arc_ki.send(foto.clone());
            }
        }
        self.munkak.hatter(munkak);
    }
}

/// A rácsban nem látszó kép munkája: a bélyegkép csak a gyorstárba készül el.
fn gyorstar_munka(foto: munkasok::Foto) -> Munka {
    Munka {
        id: 0,
        foto,
        mutat: false,
    }
}

/// Az album-nézetben nem látszó új és módosult képek munkái.
fn nezeten_kivuli_munkak(valtozasok: &Valtozasok, mappak: &[Mappa], nezet: &[Mappa]) -> Vec<Munka> {
    let latszo: HashSet<&Path> = nezet
        .iter()
        .flat_map(|mappa| &mappa.fotok)
        .map(|foto| foto.ut.as_path())
        .collect();
    let valtozott: HashSet<&Path> = valtozasok
        .uj_kepek
        .iter()
        .chain(&valtozasok.modosult_kepek)
        .map(PathBuf::as_path)
        .collect();
    mappak
        .iter()
        .flat_map(|mappa| &mappa.fotok)
        .filter(|foto| valtozott.contains(foto.ut.as_path()))
        .filter(|foto| !latszo.contains(foto.ut.as_path()))
        .map(|foto| gyorstar_munka(foto.clone()))
        .collect()
}

/// A gyökér közvetlen almappái, amelyek alatt a mappák már ismertek.
pub(super) fn ismert_almappak(gyoker: &Path, mappak: &[Mappa]) -> HashSet<PathBuf> {
    mappak
        .iter()
        .filter_map(|m| m.ut.strip_prefix(gyoker).ok())
        .filter_map(|r| r.components().next())
        .map(|c| gyoker.join(c))
        .collect()
}
