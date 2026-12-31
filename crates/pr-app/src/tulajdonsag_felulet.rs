//! A Tulajdonságok panel (#905) felületi állapotának és háttér-szinkronjának koordinátora.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use pr_index::AllapotAdat;
use slint::{ComponentHandle, Model, ModelRc, VecModel};

use crate::munkasok::Eredmeny;
use crate::racsmodell::Allapot;
use crate::tulajdonsag_formazas::kulcsszavak_osszesitese;
use crate::tulajdonsag_munkas::{TulajdonsagKeres, TulajdonsagMunkas};
use crate::{AppWindow, TulajdonsagAllapot, TulajdonsagSor};

/// A jobb oldali fiók Tulajdonságok lapjának aktív állapota és kérésazonosítója.
pub struct TulajdonsagFelulet {
    munkas: TulajdonsagMunkas,
    /// A szomszédos Címkék lap ugyanazt a jobb oldali fiókot használja (#973).
    pub(crate) cimkek: Option<crate::cimkepanel_felulet::CimkePanelFelulet>,
    /// A lista egyetlen, megmaradó modellje, csak a tartalma cserélődik: új modell
    /// beállításakor a régi elemek rajzolás közben bomlanának le, amin a Slint 1.14.1
    /// részleges rajzolója pánikol.
    sorok: Rc<VecModel<TulajdonsagSor>>,
    pub(crate) keres_id: u64,
    betoltott_ut: Option<PathBuf>,
    betoltott_adat_kulcs: Option<(u64, Option<AllapotAdat>)>,
    betoltott_kijeloles: Vec<usize>,
    /// Az indexadatok változata, amelyből a kulcsszavak sora készült.
    betoltott_valtozat: u64,
}

/// A menüpont és a billentyű parancsa: a könyvtár menüpontjai a nyitott panelt nyitva hagyják,
/// az Alt+Enter és a néző helyi menüje be is zárja (PicasaPy `valtsFiokLapot`).
pub(crate) fn parancs(app: &AppWindow, kapcsol: bool) {
    let panel = app.global::<TulajdonsagAllapot>();
    panel.set_lap("properties".into());
    if kapcsol || !panel.get_nyitva() {
        panel.invoke_kapcsol();
    }
}

impl TulajdonsagFelulet {
    /// Elindítja a háttérmunkást a felületi eredménycsatornára kötve.
    pub(crate) fn indit(eredmeny_ki: std::sync::mpsc::Sender<Eredmeny>) -> Self {
        let cimkek = crate::cimkepanel_felulet::CimkePanelFelulet::indit(eredmeny_ki.clone());
        let mut felulet = Self::uj(TulajdonsagMunkas::indit(eredmeny_ki));
        felulet.cimkek = Some(cimkek);
        felulet
    }

    /// Létrehozza a kezelőt a dedikált háttérmunkással.
    pub fn uj(munkas: TulajdonsagMunkas) -> Self {
        Self {
            munkas,
            cimkek: None,
            sorok: Rc::default(),
            keres_id: 0,
            betoltott_ut: None,
            betoltott_adat_kulcs: None,
            betoltott_kijeloles: Vec::new(),
            betoltott_valtozat: 0,
        }
    }

    /// Megnyitja vagy bezárja a Tulajdonságok panelt, és ha megnyílt, kéri az aktuális kép adatait.
    pub fn kapcsol(
        &mut self,
        app: &AppWindow,
        allapot: &Allapot,
        kijelolt: &[usize],
        gyorstar: &Path,
    ) {
        let uj_nyitva = !app.global::<TulajdonsagAllapot>().get_nyitva();
        self.allits(app, uj_nyitva, allapot, kijelolt, gyorstar);
    }

    /// Beállítja a panel láthatóságát (a nyitott állapot megőrzése rács és néző között közös).
    pub fn allits(
        &mut self,
        app: &AppWindow,
        nyitva: bool,
        allapot: &Allapot,
        kijelolt: &[usize],
        gyorstar: &Path,
    ) {
        let glob = app.global::<TulajdonsagAllapot>();
        glob.set_nyitva(nyitva);
        if !nyitva {
            self.elfelejt();
            return;
        }
        self.frissit(app, allapot, kijelolt, gyorstar);
    }

    /// Az elavult kérés és a megjelenített adat kulcsainak eldobása.
    fn elfelejt(&mut self) {
        self.keres_id = self.keres_id.wrapping_add(1);
        self.betoltott_ut = None;
        self.betoltott_adat_kulcs = None;
        self.betoltott_kijeloles.clear();
    }

    /// Frissíti a panelt, ha nyitva van és a kijelölés/nézett kép vagy az indexadat megváltozott.
    pub fn frissit(
        &mut self,
        app: &AppWindow,
        allapot: &Allapot,
        kijelolt: &[usize],
        gyorstar: &Path,
    ) {
        let glob = app.global::<TulajdonsagAllapot>();
        if !glob.get_nyitva() {
            return;
        }
        glob.set_sorok(ModelRc::from(self.sorok.clone()));
        let cel = cel_foto(app, allapot);
        let Some(foto) = cel else {
            self.elfelejt();
            glob.set_van_kijeloles(false);
            glob.set_fajl_cim("".into());
            // ütemenként fut: az üres listát nem írja újra, különben üresjáratban is újrarajzolna
            if self.sorok.row_count() > 0 {
                self.sorok.set_vec(Vec::new());
            }
            glob.set_kulcsszavak("".into());
            return;
        };

        let felirat_adatok = allapot.felirat_adatok();
        // nézőben a PicasaPy panelje egyedül a nézett képet tekinti kijelöltnek
        let nezett: Vec<usize> = app
            .get_nezo_nyitva()
            .then(|| allapot.nezo_horgony())
            .flatten()
            .into_iter()
            .collect();
        let kijelolt = if app.get_nezo_nyitva() {
            nezett.as_slice()
        } else {
            kijelolt
        };
        let uj_kep = self.betoltott_ut.as_ref() != Some(&foto.ut);
        if uj_kep {
            glob.set_kep_valtas(glob.get_kep_valtas().wrapping_add(1));
            // a csukott panel nem látja a képváltást, ezért az állás itt is nullázódik
            glob.set_gorgetes(0.0);
        }
        let valtozat = allapot.felirat_adatok_valtozata;
        if uj_kep || self.betoltott_kijeloles != kijelolt || self.betoltott_valtozat != valtozat {
            self.betoltott_kijeloles = kijelolt.to_vec();
            self.betoltott_valtozat = valtozat;
            glob.set_kulcsszavak(kijeloles_kulcsszavai(allapot, kijelolt).into());
        }

        let adat = felirat_adatok.get(foto.ut.as_os_str()).cloned();
        let kulcs = (foto.meret, adat.clone());
        if self.betoltott_ut.as_ref() == Some(&foto.ut)
            && self.betoltott_adat_kulcs.as_ref() == Some(&kulcs)
        {
            return;
        }

        let nev = foto
            .ut
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        glob.set_van_kijeloles(true);
        glob.set_fajl_cim(format!("{nev} tulajdonságai:").into());
        // A régebbi kép sorait azonnal töröljük, amíg az új kép adatai megérkeznek.
        self.sorok.set_vec(Vec::new());

        self.keres_id = self.keres_id.wrapping_add(1);
        self.betoltott_ut = Some(foto.ut.clone());
        self.betoltott_adat_kulcs = Some(kulcs);

        self.munkas.ker(TulajdonsagKeres {
            keres_id: self.keres_id,
            foto_ut: foto.ut.clone(),
            meret: foto.meret,
            video: pr_scan::fajltipusok::media_fajta(&foto.ut)
                == Some(pr_scan::fajltipusok::Fajta::Video),
            allapot: adat,
            gyorstar: gyorstar.to_path_buf(),
        });
    }

    /// Feldolgozza a háttérszálról érkezett sorokat; az elavult kérések eredményét eldobja.
    pub fn eredmeny_erkezett(
        &self,
        app: &AppWindow,
        keres_id: u64,
        foto_ut: &Path,
        sorok: Vec<(String, String)>,
    ) {
        let glob = app.global::<TulajdonsagAllapot>();
        if !glob.get_nyitva()
            || keres_id != self.keres_id
            || self.betoltott_ut.as_deref() != Some(foto_ut)
        {
            return;
        }
        let slint_sorok: Vec<TulajdonsagSor> = sorok
            .into_iter()
            .map(|(cimke, ertek)| TulajdonsagSor {
                cimke: cimke.into(),
                ertek: ertek.into(),
            })
            .collect();
        self.sorok.set_vec(slint_sorok);
    }

    /// Csak a Tulajdonságok háttéreredményét alkalmazza.
    pub(crate) fn eredmeny(&self, app: &AppWindow, eredmeny: Eredmeny) {
        let Eredmeny::Tulajdonsagok {
            keres_id,
            foto_ut,
            sorok,
        } = eredmeny
        else {
            return;
        };
        self.eredmeny_erkezett(app, keres_id, &foto_ut, sorok);
    }
}

fn kijeloles_kulcsszavai(allapot: &Allapot, kijelolt: &[usize]) -> String {
    let adatok = allapot.felirat_adatok();
    let listak: Vec<&str> = kijelolt
        .iter()
        .filter_map(|&id| allapot.fotok.get(id))
        .filter_map(|foto| adatok.get(foto.ut.as_os_str()))
        .filter_map(|adat| adat.kulcsszavak.as_deref())
        .collect();
    kulcsszavak_osszesitese(&listak)
}

fn cel_foto<'a>(app: &AppWindow, allapot: &'a Allapot) -> Option<&'a crate::tipusok::Foto> {
    cel_id(app, allapot).and_then(|id| allapot.fotok.get(id))
}

/// A panelen látott kép azonosítója.
pub(crate) fn cel_id(app: &AppWindow, allapot: &Allapot) -> Option<usize> {
    let letezik = |id: &usize| *id < allapot.fotok.len();
    if app.get_nezo_nyitva() {
        return allapot.nezo_horgony().filter(letezik);
    }
    // a PicasaPy a `selectedIndex` képét mutatja: Ctrl+kattintással leválasztva is az marad
    let fokusz = usize::try_from(app.get_fokuszalt_kep()).ok();
    if let Some(id) = fokusz.filter(letezik) {
        return Some(id);
    }
    if app.get_kijelolt_db() <= 0 {
        return None;
    }
    let elso = app.global::<crate::HelyiMenuAllapot>().get_elso_kijelolt();
    usize::try_from(elso).ok().filter(letezik)
}
