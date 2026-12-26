//! A bal oldalsáv és a nézetmenü Slint-oldali vezérlője (#342).

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{mpsc::Sender, Arc};

use pr_index::mappa_rendezes::MappaRendezesiSor;
use pr_thumbs::belyegkep::Pixelek;
use slint::{ComponentHandle, Image, ModelRc, SharedString, VecModel};

use crate::albumok_felulet::AlbumokKezelo;
use crate::albumok_olvasas::AlbumForras;
use crate::beallitas_tar::{
    BeallitasIro, KILEPESI_VARAKOZASI_KERET, KULCS_OLDALSAV_SZELESSEG,
    KULCS_SAJAT_GYUJTEMENY_CSUKOTT, KULCS_SAJAT_GYUJTEMENY_SORREND,
};
use crate::mappalista_nezet::{RendszerMappak, TaroltBeallitas, TaroltErtek};
use crate::munkasok::figyelt_gyokerek::lathatosag;
use crate::munkasok::{Foto, InduloBeallitas, Mappa, Munka};
use crate::oldalsav::{self, OldalsavModell};
use crate::olvasatlan_torles::{OlvasatlanTorlesVarakozas, OlvasatlanTorlo};
use crate::racsmodell::{kep_slintbe, Allapot};
use crate::{AppWindow, MappaElem};

use super::kereses_felulet::kereses_aktiv;

#[path = "oldalsav_aktiv.rs"]
mod aktiv;
pub(super) use aktiv::aktiv_sorhoz_gorget;
#[path = "oldalsav_rejtett.rs"]
mod rejtett;
pub(crate) use rejtett::rejtett_szerint;
#[path = "oldalsav_felulet_gyujtemenyek.rs"]
mod gyujtemenyek;

/// A mappalista egy sorának magassága az `app.slint` szerint.
const OLDALSAV_SOR: f32 = 22.0;
const OLDALSAV_ALAP: f32 = 240.0;
const OLDALSAV_MAX: f32 = 4000.0;

pub(crate) fn indit_mappafigyelot(
    gyoker: PathBuf,
    figyelt_gyorstar: Option<PathBuf>,
    gyorstar: Option<PathBuf>,
    ismert: HashSet<PathBuf>,
    mappak: Vec<Mappa>,
    ki: Sender<crate::munkasok::Eredmeny>,
    albumok: Option<AlbumForras>,
) -> Arc<crate::ures_allapot::OlvasasJelzo> {
    match figyelt_gyorstar {
        Some(gyorstar) => {
            crate::munkasok::figyelt_gyokerek::indit_mappafigyelot_figyelt_gyokerekkel(
                gyoker, gyorstar, ismert, mappak, ki, albumok,
            )
        }
        None => match gyorstar {
            Some(gyorstar) => crate::munkasok::indit_mappafigyelot_gyorstarral(
                gyoker, gyorstar, ismert, mappak, ki, albumok,
            ),
            None => crate::munkasok::indit_mappafigyelo(gyoker, ismert, mappak, ki, albumok),
        },
    }
}

fn ertelmezett_oldalsav_szelesseg(ertek: Option<&str>) -> f32 {
    let Some(szoveg) = ertek else {
        return OLDALSAV_ALAP;
    };
    let szoveg = szoveg.trim();
    let (negativ, szam) = if let Some(szam) = szoveg.strip_prefix('-') {
        (true, szam)
    } else if let Some(szam) = szoveg.strip_prefix('+') {
        (false, szam)
    } else {
        (false, szoveg)
    };
    if szam.is_empty() {
        return OLDALSAV_ALAP;
    }

    let bajtok = szam.as_bytes();
    let mut tiszta = String::with_capacity(szam.len());
    for (index, bajt) in bajtok.iter().copied().enumerate() {
        if bajt.is_ascii_digit() {
            tiszta.push(char::from(bajt));
        } else if bajt == b'_'
            && index > 0
            && index + 1 < bajtok.len()
            && bajtok[index - 1].is_ascii_digit()
            && bajtok[index + 1].is_ascii_digit()
        {
            continue;
        } else {
            return OLDALSAV_ALAP;
        }
    }

    if negativ {
        return OLDALSAV_ALAP;
    }
    let szam = tiszta.trim_start_matches('0');
    if szam.is_empty() {
        return OLDALSAV_ALAP;
    }
    if szam.len() > 4 || (szam.len() == 4 && szam > "4000") {
        return OLDALSAV_MAX;
    }
    szam.parse::<f32>()
        .unwrap_or(OLDALSAV_MAX)
        .clamp(OLDALSAV_ALAP, OLDALSAV_MAX)
}

/// A bal oldalsáv, a nézetmenü és a háttérbeállítás-író közös felületi állapota.
pub(crate) struct OldalsavKezelo {
    pub(super) modell: OldalsavModell,
    pub(super) lista: Rc<VecModel<MappaElem>>,
    pub(crate) albumok: AlbumokKezelo,
    boritok: HashMap<String, Image>,
    /// Mappánként a legutóbb borítónak kért kép.
    borito_kerve: HashMap<PathBuf, Foto>,
    /// Külön megosztott, hogy a kilépési várakozásnak ne kelljen az oldalsávot kölcsönöznie.
    pub(super) iro: Option<Rc<BeallitasIro>>,
    volt_nezet_adat: bool,
    volt_felhasznaloi_valtas: bool,
    volt_szelesseg_felhasznaloi_valtas: bool,
    nezet_sorok: Vec<MappaRendezesiSor>,
    rejtett_mappak: HashSet<PathBuf>,
    rejtett_kepek: HashSet<PathBuf>,
    rejtettek_latszanak: bool,
    pub(super) kizart_gyokerek: Vec<String>,
    /// A láthatóság befoglaló bejegyzései; a kizárásokkal együtt adják a közös szabályt (#662).
    pub(super) befoglalo_gyokerek: Vec<String>,
    pub(super) felirat_mod_felhasznaloi_valtas: bool,
    /// Az olvasatlan jelölés indexbeli törlése; nincs gyorstár nélkül.
    olvasatlan_torlo: Option<OlvasatlanTorlo>,
    /// Az új kép eseménye óta még lezáratlan indexfrissítésre váró mappák és az új képek útvonalai.
    fuggoben_uj_kep_mappak: HashMap<String, Vec<PathBuf>>,
    pub(super) import_varakozas: Option<crate::importalas_felulet_munkas::ImportVarakozas>,
    utolso: aktiv::UtolsoMappa,
}

impl OldalsavKezelo {
    pub(crate) fn uj(
        tarolt: &TaroltBeallitas<'_>,
        lista: Rc<VecModel<MappaElem>>,
        rendszer_mappak: RendszerMappak,
        figyelt_gyokerek: Vec<String>,
        iro: Option<BeallitasIro>,
    ) -> Self {
        Self {
            modell: OldalsavModell::uj(tarolt, rendszer_mappak, figyelt_gyokerek.clone()),
            lista,
            albumok: AlbumokKezelo::default(),
            boritok: HashMap::new(),
            borito_kerve: HashMap::new(),
            iro: iro.map(Rc::new),
            volt_nezet_adat: false,
            volt_felhasznaloi_valtas: false,
            volt_szelesseg_felhasznaloi_valtas: false,
            nezet_sorok: Vec::new(),
            rejtett_mappak: HashSet::new(),
            rejtett_kepek: HashSet::new(),
            rejtettek_latszanak: false,
            kizart_gyokerek: Vec::new(),
            befoglalo_gyokerek: Vec::new(),
            felirat_mod_felhasznaloi_valtas: false,
            olvasatlan_torlo: None,
            fuggoben_uj_kep_mappak: HashMap::new(),
            import_varakozas: None,
            utolso: aktiv::UtolsoMappa {
                figyelt_gyokerek,
                ..Default::default()
            },
        }
    }

    /// Bekötni az olvasatlan jelölés indexbeli törlését a gyorstár indexfájljára.
    pub(super) fn olvasatlan_torlot_kot(
        &mut self,
        gyorstar: Option<&Path>,
        ki: &Sender<crate::munkasok::Eredmeny>,
    ) {
        self.olvasatlan_torlo = gyorstar.map(|gyorstar| {
            OlvasatlanTorlo::uj(gyorstar.join(crate::munkasok::INDEX_FAJL), ki.clone())
        });
    }

    pub(super) fn kot_app(&self, app: &AppWindow) {
        app.set_mappak(ModelRc::from(Rc::clone(&self.lista)));
        app.set_albumok(ModelRc::from(Rc::clone(&self.albumok.lista)));
        self.szinkronizal(app);
    }

    pub(super) fn szinkronizal(&self, app: &AppWindow) {
        let uj_nezet = app.get_fa_nezet() != self.modell.fa_nezet();
        self.lista_frissit(self.modell.slint_elemek(&self.boritok), uj_nezet);
        app.set_mappafejlec(SharedString::from(self.modell.fejlec_szoveg()));
        app.set_mappa_db(i32::try_from(self.modell.mappa_db()).unwrap_or(i32::MAX));
        app.set_fa_nezet(self.modell.fa_nezet());
        app.set_mappak_csukva(self.modell.csukott());
        app.set_nezet_menu(self.modell.menu_allapot());
        app.set_aktiv_mappa(self.modell.aktiv_sor_index());
        self.albumok.szinkronizal(app);
    }

    /// Csak a megváltozott sorokat írja át: a teljes csere eldobná a
    /// sorelemeket, és velük a folyamatban lévő dupla kattintást is.
    fn lista_frissit(&self, elemek: Vec<MappaElem>, uj_nezet: bool) {
        aktiv::lista_frissit(&self.lista, elemek, uj_nezet, ugyanaz_a_sor);
    }

    pub(super) fn alkalmaz_indulo_beallitas(&mut self, app: &AppWindow, indulo: InduloBeallitas) {
        self.utolso.indulo_beallitas(&indulo);
        self.modell.frissit_kornyezet(
            indulo.rendszer_mappak,
            indulo.fa_rendszermappak,
            indulo.figyelt_gyokerek,
        );
        if !self.volt_felhasznaloi_valtas {
            self.modell.alkalmaz_tarolt(&indulo.tarolt.as_tarolt());
        }
        if let Some(csukott) = indulo.tarolt.sajat_gyujtemeny_csukott.as_deref() {
            self.modell.osszecsukott_gyujtemenyek_betoltese(csukott);
        }
        if let Some(sorrend) = indulo.tarolt.sajat_gyujtemeny_sorrend.as_deref() {
            self.modell.gyujtemeny_sorrend_betoltese(sorrend);
        }
        // a beállítás előtti húzás a később érkező tárolt értéknél erősebb (#432)
        if !self.volt_szelesseg_felhasznaloi_valtas && !app.get_oldalsav_korai_huzas() {
            app.set_oldalsav_szelesseg(ertelmezett_oldalsav_szelesseg(
                indulo.tarolt.oldalsav_szelesseg.as_deref(),
            ));
        }
        app.set_oldalsav_mentes_engedelyezett(true);
        self.kizart_gyokerek = indulo.kizart_gyokerek;
        self.befoglalo_gyokerek = indulo.befoglalo_gyokerek;
        if !self.nezet_sorok.is_empty() {
            self.frissit_adatok();
        }
        self.szinkronizal(app);
    }

    pub(crate) fn alkalmaz_nezet_adat(&mut self, app: &AppWindow, sorok: Vec<MappaRendezesiSor>) {
        let elso = !self.volt_nezet_adat;
        let sorrend_elotte = self.modell.gyujtemeny_sorrend_mentese();
        self.volt_nezet_adat = true;
        self.nezet_sorok = sorok;
        self.frissit_adatok();
        if self.modell.gyujtemeny_sorrend_mentese() != sorrend_elotte {
            self.gyujtemeny_sorrendet_ment();
        }
        self.szinkronizal(app);
        // a tárolt gyorsmappa célsora induláskor is látszik
        if elso && self.modell.rendszer_gyoker_valasztva() {
            aktiv::aktiv_sorhoz_gorget(app);
        }
    }

    pub(super) fn indulo_mappak_ha_nincs_adat(&mut self, app: &AppWindow, mappak: &[Mappa]) {
        if self.volt_nezet_adat || mappak.is_empty() {
            return;
        }
        self.utolso.indulasi_lista = true;
        self.alkalmaz_mappak(app, mappak);
    }

    pub(crate) fn alkalmaz_mappak(&mut self, app: &AppWindow, mappak: &[Mappa]) {
        let sorrend_elotte = self.modell.gyujtemeny_sorrend_mentese();
        self.nezet_sorok = oldalsav::rendezesi_sorok_mappakbol(mappak);
        self.frissit_adatok();
        if self.modell.gyujtemeny_sorrend_mentese() != sorrend_elotte {
            self.gyujtemeny_sorrendet_ment();
        }
        self.szinkronizal(app);
    }

    pub(super) fn uj_kepek_erkeztek(&mut self, kepek: &[PathBuf]) {
        for kep in kepek {
            let Some(mappa) = kep.parent() else {
                continue;
            };
            let kulcs = oldalsav::osszehasonlito_alak(&mappa.to_string_lossy());
            // ha megnyitás után újabb kép érkezett, az új jelölést már nem szabad utólag törölni
            if let Some(torlo) = &self.olvasatlan_torlo {
                torlo.ujratorlendo_torol(&kulcs);
            }
            self.fuggoben_uj_kep_mappak
                .entry(kulcs)
                .or_default()
                .push(kep.clone());
        }
        self.modell.uj_kepek_erkeztek(kepek);
    }

    pub(super) fn olvasatlan_betoltese(&mut self, mappak: &HashSet<PathBuf>) {
        self.modell.olvasatlan_betoltese(mappak);
        if let Some(torlo) = &self.olvasatlan_torlo {
            for mappa in torlo.varakozas().torlesre_varo_mappak() {
                self.modell.megnyitva(&mappa.to_string_lossy());
            }
        }
    }

    /// A megnyitáskor memóriában azonnal töröl, az indexhez háttérmunkát indít.
    pub(super) fn olvasatlan_torlese(&mut self, ut: &str) {
        let Some(mappa) = self.modell.megnyitva(ut) else {
            return;
        };
        if let Some(torlo) = &mut self.olvasatlan_torlo {
            let kulcs = oldalsav::osszehasonlito_alak(ut);
            if let Some(uj_kepek) = self.fuggoben_uj_kep_mappak.get(&kulcs) {
                torlo.ujratorlendo_felvesz(kulcs, mappa.clone(), uj_kepek.clone());
            }
            torlo.torol(mappa);
        }
    }

    /// Az indexfrissítés után újraindítja a megnyitott mappák háttértörlését.
    pub(super) fn index_frissites_kesz(&mut self, fuggoben_lezarhato: bool) {
        if let Some(torlo) = &mut self.olvasatlan_torlo {
            torlo.ujratorlendo_indit();
        }
        if fuggoben_lezarhato {
            self.fuggoben_uj_kep_mappak.clear();
        }
    }

    pub(super) fn olvasottra_allitva(&mut self, eredmeny: &Result<bool, String>) {
        if let Some(torlo) = &mut self.olvasatlan_torlo {
            torlo.kesz(eredmeny);
        }
    }

    #[cfg(test)]
    pub(crate) fn olvasatlan_torles_fuggoben(&self) -> usize {
        self.olvasatlan_torlo
            .as_ref()
            .map_or(0, OlvasatlanTorlo::fuggoben)
    }

    pub(crate) fn olvasatlan_torles_varakozas(&self) -> Option<OlvasatlanTorlesVarakozas> {
        self.olvasatlan_torlo
            .as_ref()
            .map(OlvasatlanTorlo::varakozas)
    }

    pub(crate) fn kilepo_varakozasok(
        &self,
    ) -> (Option<Rc<BeallitasIro>>, Option<OlvasatlanTorlesVarakozas>) {
        (self.iro.clone(), self.olvasatlan_torles_varakozas())
    }

    /// A közös láthatósági szabály a mentett bejegyzésekből (#662).
    pub(super) fn lathatosag(&self) -> pr_scan::Lathatosag {
        lathatosag(&self.befoglalo_gyokerek, &self.kizart_gyokerek)
    }

    pub(super) fn hozzaad_mappak(&mut self, app: &AppWindow, mappak: &[Mappa]) {
        let sorrend_elotte = self.modell.gyujtemeny_sorrend_mentese();
        for sor in oldalsav::rendezesi_sorok_mappakbol(mappak) {
            if let Some(regi) = self.nezet_sorok.iter_mut().find(|elem| elem.ut == sor.ut) {
                *regi = sor;
            } else {
                self.nezet_sorok.push(sor);
            }
        }
        self.frissit_adatok();
        if self.modell.gyujtemeny_sorrend_mentese() != sorrend_elotte {
            self.gyujtemeny_sorrendet_ment();
        }
        self.szinkronizal(app);
    }

    pub(super) fn frissit_adatok(&mut self) {
        let szabaly = self.lathatosag();
        let sorok = self
            .nezet_sorok
            .iter()
            .filter(|sor| szabaly.latszik(Path::new(&sor.ut)));
        let (lathato, rejtett) = rejtett_szerint(
            sorok,
            &self.rejtett_mappak,
            &self.rejtett_kepek,
            self.rejtettek_latszanak,
        );
        if rejtett.is_empty() {
            self.modell.frissit_adatok(lathato);
        } else {
            self.modell.frissit_adatok_csoporttal(lathato, rejtett);
        }
    }

    /// Kívülről (a képernyőkép-módból) kért mappakijelölés.
    pub(super) fn kijelol(&mut self, app: &AppWindow, ut: &str) {
        if self.fokusz_tiltott(app) {
            return;
        }
        self.modell.kijelol_utat(ut);
        self.szinkronizal(app);
    }

    pub(super) fn borito_erkezett(&mut self, ut: String, img: Image) -> bool {
        self.boritok.insert(ut, img);
        self.modell.belyegkepek_latszanak()
    }

    /// Feljegyzi a mappa borítókérését; hamis, ha ugyanezt a képet már kértük. Új kép vagy
    /// módosult fájl (méret, idő) ugyanabban a mappában újra kérésnek számít.
    fn borito_kerese_uj(&mut self, foto: &Foto) -> bool {
        let mappa = foto.ut.parent().map(Path::to_path_buf).unwrap_or_default();
        if self.borito_kerve.get(&mappa) == Some(foto) {
            return false;
        }
        self.borito_kerve.insert(mappa, foto.clone());
        true
    }
}

/// A Slint két üres képet nem tekint egyenlőnek, ezért a borító csak akkor számít,
/// ha a sornak van borítója.
fn ugyanaz_a_sor(a: &MappaElem, b: &MappaElem) -> bool {
    let MappaElem {
        nev,
        db,
        fajta,
        kategoria,
        ut,
        melyseg,
        van_gyerek,
        kibontva,
        olvasatlan,
        borito,
        van_borito,
        koztes,
    } = a;
    *nev == b.nev
        && *db == b.db
        && *fajta == b.fajta
        && *kategoria == b.kategoria
        && *ut == b.ut
        && *melyseg == b.melyseg
        && *van_gyerek == b.van_gyerek
        && *kibontva == b.kibontva
        && *olvasatlan == b.olvasatlan
        && *koztes == b.koztes
        && *van_borito == b.van_borito
        && (!van_borito || *borito == b.borito)
}

impl Default for OldalsavKezelo {
    fn default() -> Self {
        Self::uj(
            &TaroltBeallitas::default(),
            Rc::default(),
            RendszerMappak::default(),
            Vec::new(),
            None,
        )
    }
}

pub(super) fn gorgetes_mappara(app: &AppWindow, allapot: &Rc<RefCell<Allapot>>, ut: &str) {
    let index = allapot.borrow().mappa_index_ut(ut);
    if let Some(index) = index {
        super::racs_felulet::mappa_valasztasa(app, allapot, index);
    }
}

/// Az Időrend a mappalista adataiból él, és kilépéskor a kiválasztott mappára visz (#375).
impl crate::idorend_felulet::Mappaforras for OldalsavKezelo {
    fn mappa_sorok(&self) -> &[MappaRendezesiSor] {
        self.modell.lapos_sorok()
    }

    fn albumlista(&self) -> &crate::albumlista::AlbumLista {
        &self.albumok.albumlista
    }

    fn albumban(&self) -> bool {
        self.albumok.aktiv_e()
    }

    fn rejtettek_latszanak(&self) -> bool {
        self.rejtettek_latszanak
    }

    fn mappa_megnyitva(&mut self, app: &AppWindow, ut: &str) {
        self.olvasatlan_torlese(ut);
        self.szinkronizal(app);
    }

    fn mappat_mutat(&mut self, app: &AppWindow, allapot: &Rc<RefCell<Allapot>>, ut: &str) {
        self.utolso_mappat_ment(ut);
        self.modell.kijelol_utat(ut);
        self.szinkronizal(app);
        gorgetes_mappara(app, allapot, ut);
    }
}

/// Beköti a mappalista, faágak és gyűjtemény-fejléc visszahívásait, valamint az ablak
/// bezárását, amely megvárja a nézetbeállítások mentését.
pub(super) fn bekot_visszahivasok(
    app: &AppWindow,
    allapot: &Rc<RefCell<Allapot>>,
    oldalsav_kezelo: &Rc<RefCell<OldalsavKezelo>>,
    felulet_ki: &Sender<super::FeluletiEsemeny>,
    szerkeszto_munkas: Option<crate::szerkeszto_munkas::SzerkesztoMunkas>,
) {
    let felulet_ki_eredeti = felulet_ki.clone();
    let (gyenge, a, ok, felulet_ki) = (
        app.as_weak(),
        Rc::clone(allapot),
        Rc::clone(oldalsav_kezelo),
        felulet_ki.clone(),
    );
    app.on_mappa_valasztva(move |sor_index| {
        let Some(app) = gyenge.upgrade() else { return };
        let Ok(idx) = usize::try_from(sor_index) else {
            return;
        };
        let ut = {
            let mut ok = ok.borrow_mut();
            let csukott_elotte = ok.modell.osszecsukott_gyujtemenyek_mentese();
            let valasztott = ok.modell.sor_kattintas(idx);
            if ok.modell.osszecsukott_gyujtemenyek_mentese() != csukott_elotte {
                ok.gyujtemeny_csukottsagot_ment();
            }
            if let Some(ut) = valasztott.as_deref() {
                ok.utolso_mappat_ment(ut);
                // aktív keresésnél a PicasaPy `selectFolderKeepSearch`-t hív, az nem töröl
                if !kereses_aktiv(&app) {
                    ok.olvasatlan_torlese(ut);
                }
            }
            ok.szinkronizal(&app);
            valasztott
        };
        if let Some(ut) = ut {
            if ok.borrow().albumok.aktiv_e() {
                let _ = felulet_ki.send(super::FeluletiEsemeny::MappaUtValasztva(ut));
                return;
            }
            if let Some(mappa) = a.borrow().mappa_index_ut(&ut) {
                let _ = felulet_ki.send(super::FeluletiEsemeny::MappaValasztva(mappa));
            }
            gorgetes_mappara(&app, &a, &ut);
        }
    });

    let ok = Rc::clone(oldalsav_kezelo);
    app.on_oldalsav_szelesseg_mentese(move |szelesseg| {
        let iro = {
            let mut ok = ok.borrow_mut();
            ok.volt_szelesseg_felhasznaloi_valtas = true;
            ok.iro.clone()
        };
        if let Some(iro) = iro {
            let szelesseg = szelesseg.clamp(OLDALSAV_ALAP, OLDALSAV_MAX).round();
            iro.ment(vec![(
                KULCS_OLDALSAV_SZELESSEG,
                TaroltErtek::Szoveg(format!("{szelesseg:.0}")),
            )]);
        }
    });

    crate::albumok_felulet::bekot_visszahivasok(app, oldalsav_kezelo, &felulet_ki_eredeti);

    let (gyenge, ok) = (app.as_weak(), Rc::clone(oldalsav_kezelo));
    app.on_fa_ag_kapcsol(move |sor_index| {
        let Some(app) = gyenge.upgrade() else { return };
        let Ok(idx) = usize::try_from(sor_index) else {
            return;
        };
        let mut ok = ok.borrow_mut();
        let csukott_elotte = ok.modell.osszecsukott_gyujtemenyek_mentese();
        ok.modell.ag_kapcsol(idx);
        if ok.modell.osszecsukott_gyujtemenyek_mentese() != csukott_elotte {
            ok.gyujtemeny_csukottsagot_ment();
        }
        ok.szinkronizal(&app);
    });

    let (gyenge, ok) = (app.as_weak(), Rc::clone(oldalsav_kezelo));
    app.on_mappafejlec_kapcsol(move || {
        let Some(app) = gyenge.upgrade() else { return };
        let mut ok = ok.borrow_mut();
        ok.modell.fejlec_kapcsol();
        ok.szinkronizal(&app);
    });

    let (iro, app_gyenge) = (oldalsav_kezelo.borrow().iro.clone(), app.as_weak());
    let (olvasatlan_varakozas, import_varakozas) = (
        oldalsav_kezelo.borrow().olvasatlan_torles_varakozas(),
        oldalsav_kezelo.borrow().import_varakozas.clone(),
    );
    app.window().on_close_requested(move || {
        super::importalas_felulet::bezarasi_keres(&app_gyenge, || {
            kilepesi_kor(
                iro.as_deref(),
                olvasatlan_varakozas.as_ref(),
                szerkeszto_munkas.as_ref(),
                import_varakozas.as_ref(),
                true,
            );
        })
    });
}

/// Végrehajtja egy Nézet ▸ Mappanézet menütétel választását és a beállítás mentését.
/// Görgetni csak akkor görget, ha a tétel egy mappát fed fel; a többi váltás a
/// görgetést megőrzi (`picasa-mappanezet.md` 4.4).
pub(super) fn nezet_menu_valasztas(
    app: &AppWindow,
    allapot: &Rc<RefCell<Allapot>>,
    oldalsav_kezelo: &Rc<RefCell<OldalsavKezelo>>,
    azonosito: &str,
) {
    let felfedett = {
        let mut ok = oldalsav_kezelo.borrow_mut();
        let Some(eredmeny) = ok.modell.valaszt_menu(azonosito) else {
            return;
        };
        ok.volt_felhasznaloi_valtas = true;
        if let Some(ut) = &eredmeny.felfedendo_ut {
            // a gyorsmappa-ugrás mappát nyit meg (PicasaPy `onRootFolderRevealed`)
            ok.utolso_mappat_ment(ut);
            ok.olvasatlan_torlese(ut);
        }
        if let Some(iro) = &ok.iro {
            iro.ment(eredmeny.tarolt_valtozasok);
        }
        ok.szinkronizal(app);
        eredmeny.felfedendo_ut
    };
    if let Some(ut) = felfedett {
        gorgetes_mappara(app, allapot, &ut);
        aktiv::aktiv_sorhoz_gorget(app);
    }
    kuldd_borito_munkakat(allapot, oldalsav_kezelo);
}

pub(super) fn borito_munkak_allapotbol(
    allapot: &RefCell<Allapot>,
    oldalsav_kezelo: &RefCell<OldalsavKezelo>,
) -> Vec<Munka> {
    let ok = oldalsav_kezelo.borrow();
    if !ok.modell.belyegkepek_latszanak() {
        return Vec::new();
    }
    match ok.albumok.felretett() {
        // a kép nincs feltétlenül a rácsban, az eredményt útvonal szerint ismerjük fel
        Some(konyvtar) => konyvtar
            .elso_kepek()
            .map(|foto| Munka {
                id: 0,
                foto: foto.clone(),
                mutat: true,
            })
            .collect(),
        None => allapot.borrow().elso_kepek(),
    }
}

/// A megérkezett bélyegkép a rácsba kerül, és ha egy mappa első képe, az oldalsáv borítója
/// lesz. Visszaadja az érintett rácssort, és hogy változott-e látszó borító.
pub(super) fn belyegkep_erkezett(
    allapot: &RefCell<Allapot>,
    oldalsav_kezelo: &RefCell<OldalsavKezelo>,
    id: usize,
    foto: &Foto,
    kep: Option<Pixelek>,
) -> (Option<usize>, bool) {
    let mut ok = oldalsav_kezelo.borrow_mut();
    // album-nézetben a rács szakaszai nem a mappák, ezért a félretett képtár dönt
    let album_borito = ok.albumok.felretett().map(|konyvtar| {
        let mappa = konyvtar.borito_mappaja(foto)?;
        let kep = kep_slintbe(kep.as_ref()?);
        Some((mappa.to_string_lossy().into_owned(), kep))
    });
    let van_kep = kep.is_some();
    let mut allapot = allapot.borrow_mut();
    let sor = allapot.kep_erkezett(id, foto, kep);
    let borito = album_borito.unwrap_or_else(|| {
        van_kep
            .then(|| allapot.borito_frissites(id, foto))
            .flatten()
    });
    (
        sor,
        borito.is_some_and(|(ut, kep)| ok.borito_erkezett(ut, kep)),
    )
}

pub(super) fn kuldd_borito_munkakat(
    allapot: &RefCell<Allapot>,
    oldalsav_kezelo: &RefCell<OldalsavKezelo>,
) {
    let jeloltek = borito_munkak_allapotbol(allapot, oldalsav_kezelo);
    if jeloltek.is_empty() {
        return;
    }
    let ujak: Vec<Munka> = {
        let mut ok = oldalsav_kezelo.borrow_mut();
        jeloltek
            .into_iter()
            .filter(|m| ok.borito_kerese_uj(&m.foto))
            .collect()
    };
    if !ujak.is_empty() {
        allapot.borrow().munkak().hatter_elore(ujak);
    }
}

/// A bezárás utolsó köre, az eseményhurok után.
#[cfg(test)]
pub(super) fn varj_kilepeskor(
    iro: Option<&BeallitasIro>,
    varakozas: Option<&OlvasatlanTorlesVarakozas>,
    szerkeszto_munkas: Option<&crate::szerkeszto_munkas::SzerkesztoMunkas>,
) {
    kilepesi_kor(iro, varakozas, szerkeszto_munkas, None, false);
}

/// A futó importálás kilépési várakozása a PicasaPy mintájára (30 másodperc, #777).
const IMPORT_KILEPESI_HATARIDO: std::time::Duration = std::time::Duration::from_secs(30);

/// Egy bezárási kör: a futó importálás külön 30 mp-es kerettel fejezi be a másolt fájlt, a többi
/// háttéríró a közös kilépési kereten osztozik.
pub(super) fn kilepesi_kor(
    iro: Option<&BeallitasIro>,
    varakozas: Option<&OlvasatlanTorlesVarakozas>,
    szerkeszto_munkas: Option<&crate::szerkeszto_munkas::SzerkesztoMunkas>,
    import_varakozas: Option<&crate::importalas_felulet_munkas::ImportVarakozas>,
    jon_meg_kor: bool,
) {
    if let Some(varakozas) = varakozas {
        varakozas.kilepo_munkat_indit();
    }
    if let Some(import) = import_varakozas {
        let _ = import.varj_kilepeskor(IMPORT_KILEPESI_HATARIDO);
    }
    let hatar = std::time::Instant::now() + KILEPESI_VARAKOZASI_KERET;
    if let Some(iro) = iro {
        let _ = iro.varj_kilepeskor(hatar.saturating_duration_since(std::time::Instant::now()));
    }
    if let Some(munkas) = szerkeszto_munkas {
        let _ = munkas.varj_kilepeskor(hatar.saturating_duration_since(std::time::Instant::now()));
    }
    if let Some(varakozas) = varakozas {
        let torles_hatar = varakozas.kozos_kilepesi_hatar(hatar);
        let _ = varakozas.kilepo_munkat_varakozas_hatarig(torles_hatar, jon_meg_kor);
    }
}

/// A Kilépés menüpont bezárási esemény nélkül állítja le az eseményhurkot, ezért a hurok után várakozik.
#[cfg(test)]
pub(crate) fn esemenyhurokkal_kilepes(
    esemenyhurok: impl FnOnce() -> Result<(), slint::PlatformError>,
    iro: Option<&BeallitasIro>,
    varakozas: Option<&OlvasatlanTorlesVarakozas>,
    szerkeszto_munkas: Option<&crate::szerkeszto_munkas::SzerkesztoMunkas>,
) -> Result<(), slint::PlatformError> {
    esemenyhurok()?;
    kilepesi_kor(iro, varakozas, szerkeszto_munkas, None, false);
    Ok(())
}

#[cfg(test)]
pub(super) fn varj_beallitas_mentesre(iro: Option<&BeallitasIro>) {
    varj_kilepeskor(iro, None, None);
}

#[cfg(test)]
mod oldalsav_szelesseg_tesztek {
    use super::{ertelmezett_oldalsav_szelesseg, OLDALSAV_ALAP, OLDALSAV_MAX};

    #[test]
    fn a_tarolt_szelesseg_a_picasapy_int_es_hatarait_koveti() {
        assert_eq!(ertelmezett_oldalsav_szelesseg(None), OLDALSAV_ALAP);
        // a futó PicasaPy `folderPaneWidth` olvasójával mérve (#432)
        for s in ["hibas", "420.5", "1e2", "4__20", "-240", "239", "240"] {
            assert_eq!(ertelmezett_oldalsav_szelesseg(Some(s)), OLDALSAV_ALAP);
        }
        for s in ["", "0", "-0", "+0", "_420", "420_"] {
            assert_eq!(ertelmezett_oldalsav_szelesseg(Some(s)), OLDALSAV_ALAP);
        }
        assert_eq!(
            ertelmezett_oldalsav_szelesseg(Some("-999999999999999999999999999999")),
            OLDALSAV_ALAP
        );
        for s in ["4_000", "4000", "4001", "999999999999999999999999999999"] {
            assert_eq!(ertelmezett_oldalsav_szelesseg(Some(s)), OLDALSAV_MAX);
        }
        // az ablakhoz a felület szorítja, az értelmezés nem
        for (s, vart) in [("  +00420  ", 420.0), (" 420 ", 420.0), ("1500", 1500.0)] {
            assert_eq!(ertelmezett_oldalsav_szelesseg(Some(s)), vart);
        }
    }
}
