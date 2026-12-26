//! A Tulajdonságok panel (#905) felületi állapotának és háttér-szinkronjának koordinátora.

use std::path::{Path, PathBuf};

use pr_index::AllapotAdat;
use slint::{ComponentHandle, ModelRc, VecModel};

use crate::munkasok::{AllapotAdatok, Eredmeny};
use crate::racsmodell::Allapot;
use crate::tulajdonsag_munkas::{TulajdonsagKeres, TulajdonsagMunkas};
use crate::{AppWindow, TulajdonsagAllapot, TulajdonsagSor};

/// A jobb oldali fiók Tulajdonságok lapjának aktív állapota és kérésazonosítója.
pub struct TulajdonsagFelulet {
    munkas: TulajdonsagMunkas,
    keres_id: u64,
    betoltott_ut: Option<PathBuf>,
    betoltott_adat_kulcs: Option<(u64, Option<AllapotAdat>)>,
}

impl TulajdonsagFelulet {
    /// Elindítja a háttérmunkást a felületi eredménycsatornára kötve.
    pub(crate) fn indit(eredmeny_ki: std::sync::mpsc::Sender<Eredmeny>) -> Self {
        Self::uj(TulajdonsagMunkas::indit(eredmeny_ki))
    }

    /// Létrehozza a kezelőt a dedikált háttérmunkással.
    pub fn uj(munkas: TulajdonsagMunkas) -> Self {
        Self {
            munkas,
            keres_id: 0,
            betoltott_ut: None,
            betoltott_adat_kulcs: None,
        }
    }

    /// Megnyitja vagy bezárja a Tulajdonságok panelt, és ha megnyílt, kéri az aktuális kép adatait.
    pub fn kapcsol(
        &mut self,
        app: &AppWindow,
        allapot: &Allapot,
        felirat_adatok: &AllapotAdatok,
        gyorstar: &Path,
    ) {
        let uj_nyitva = !app.global::<TulajdonsagAllapot>().get_nyitva();
        self.allits(app, uj_nyitva, allapot, felirat_adatok, gyorstar);
    }

    /// Beállítja a panel láthatóságát (a nyitott állapot megőrzése rács és néző között közös).
    pub fn allits(
        &mut self,
        app: &AppWindow,
        nyitva: bool,
        allapot: &Allapot,
        felirat_adatok: &AllapotAdatok,
        gyorstar: &Path,
    ) {
        let glob = app.global::<TulajdonsagAllapot>();
        glob.set_nyitva(nyitva);
        if !nyitva {
            self.keres_id = self.keres_id.wrapping_add(1);
            self.betoltott_ut = None;
            self.betoltott_adat_kulcs = None;
            return;
        }
        self.frissit(app, allapot, felirat_adatok, gyorstar);
    }

    /// Frissíti a panelt, ha nyitva van és a kijelölés/nézett kép vagy az indexadat megváltozott.
    pub fn frissit(
        &mut self,
        app: &AppWindow,
        allapot: &Allapot,
        felirat_adatok: &AllapotAdatok,
        gyorstar: &Path,
    ) {
        let glob = app.global::<TulajdonsagAllapot>();
        if !glob.get_nyitva() {
            return;
        }
        let cel = cel_foto(app, allapot);
        let Some(foto) = cel else {
            self.keres_id = self.keres_id.wrapping_add(1);
            self.betoltott_ut = None;
            self.betoltott_adat_kulcs = None;
            glob.set_van_kijeloles(false);
            glob.set_fajl_cim("".into());
            glob.set_sorok(ModelRc::default());
            return;
        };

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
        glob.set_sorok(ModelRc::default());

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
        glob.set_sorok(ModelRc::new(VecModel::from(slint_sorok)));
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

fn cel_foto<'a>(app: &AppWindow, allapot: &'a Allapot) -> Option<&'a crate::tipusok::Foto> {
    if app.get_nezo_nyitva() {
        return allapot.nezo_horgony().and_then(|id| allapot.fotok.get(id));
    }
    if app.get_kijelolt_db() <= 0 {
        return None;
    }
    let idx = app.get_fokuszalt_kep();
    if idx >= 0 {
        if let Some(f) = usize::try_from(idx).ok().and_then(|i| allapot.fotok.get(i)) {
            return Some(f);
        }
    }
    let elso = app.global::<crate::HelyiMenuAllapot>().get_elso_kijelolt();
    usize::try_from(elso)
        .ok()
        .and_then(|i| allapot.fotok.get(i))
}
