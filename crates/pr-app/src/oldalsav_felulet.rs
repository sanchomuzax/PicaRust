//! A bal oldalsáv és a nézetmenü Slint-oldali vezérlője (#342).

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::Sender;

use pr_index::mappa_rendezes::MappaRendezesiSor;
use slint::{ComponentHandle, Image, Model, SharedString, VecModel};

use crate::beallitas_tar::{BeallitasIro, KILEPESI_MENTES_HATARIDO};
use crate::mappakezelo_felulet::Valtozas;
use crate::mappalista_nezet::{RendszerMappak, TaroltBeallitas};
use crate::munkasok::{Foto, InduloBeallitas, Mappa, Munka};
use crate::oldalsav::{self, OldalsavModell};
use crate::racsmodell::Allapot;
use crate::{AppWindow, MappaElem};

/// A mappalista egy sorának magassága az `app.slint` szerint.
const OLDALSAV_SOR: f32 = 22.0;

/// A bal oldalsáv, a nézetmenü és a háttérbeállítás-író közös felületi állapota.
pub(super) struct OldalsavKezelo {
    pub(super) modell: OldalsavModell,
    pub(super) lista: Rc<VecModel<MappaElem>>,
    boritok: HashMap<String, Image>,
    /// Mappánként a legutóbb borítónak kért kép.
    borito_kerve: HashMap<PathBuf, Foto>,
    /// Külön megosztott, hogy a kilépési várakozásnak ne kelljen az oldalsávot kölcsönöznie.
    pub(super) iro: Option<Rc<BeallitasIro>>,
    volt_nezet_adat: bool,
    volt_felhasznaloi_valtas: bool,
    nezet_sorok: Vec<MappaRendezesiSor>,
    kizart_gyokerek: Vec<String>,
}

impl OldalsavKezelo {
    pub(super) fn uj(
        tarolt: &TaroltBeallitas<'_>,
        lista: Rc<VecModel<MappaElem>>,
        rendszer_mappak: RendszerMappak,
        figyelt_gyokerek: Vec<String>,
        iro: Option<BeallitasIro>,
    ) -> Self {
        Self {
            modell: OldalsavModell::uj(tarolt, rendszer_mappak, figyelt_gyokerek),
            lista,
            boritok: HashMap::new(),
            borito_kerve: HashMap::new(),
            iro: iro.map(Rc::new),
            volt_nezet_adat: false,
            volt_felhasznaloi_valtas: false,
            nezet_sorok: Vec::new(),
            kizart_gyokerek: Vec::new(),
        }
    }

    pub(super) fn szinkronizal(&self, app: &AppWindow) {
        self.lista_frissit(self.modell.slint_elemek(&self.boritok));
        app.set_mappafejlec(SharedString::from(self.modell.fejlec_szoveg()));
        app.set_fa_nezet(self.modell.fa_nezet());
        app.set_mappak_csukva(self.modell.csukott());
        app.set_nezet_menu(self.modell.menu_allapot());
        app.set_aktiv_mappa(self.modell.aktiv_sor_index());
    }

    /// Azonos sorszámnál csak a megváltozott sorokat írja át: a teljes csere eldobná a
    /// sorelemeket, és velük a folyamatban lévő dupla kattintást is.
    fn lista_frissit(&self, elemek: Vec<MappaElem>) {
        if elemek.len() != self.lista.row_count() {
            self.lista.set_vec(elemek);
            return;
        }
        for (index, elem) in elemek.into_iter().enumerate() {
            let regi = self.lista.row_data(index);
            if !regi.is_some_and(|regi| ugyanaz_a_sor(&regi, &elem)) {
                self.lista.set_row_data(index, elem);
            }
        }
    }

    pub(super) fn alkalmaz_indulo_beallitas(&mut self, app: &AppWindow, indulo: InduloBeallitas) {
        self.modell.frissit_kornyezet(
            indulo.rendszer_mappak,
            indulo.fa_rendszermappak,
            indulo.figyelt_gyokerek,
        );
        if !self.volt_felhasznaloi_valtas {
            self.modell.alkalmaz_tarolt(&indulo.tarolt.as_tarolt());
        }
        self.kizart_gyokerek = indulo.kizart_gyokerek;
        if !self.nezet_sorok.is_empty() {
            self.frissit_adatok();
        }
        self.szinkronizal(app);
    }

    pub(super) fn alkalmaz_nezet_adat(&mut self, app: &AppWindow, sorok: Vec<MappaRendezesiSor>) {
        let elso = !self.volt_nezet_adat;
        self.volt_nezet_adat = true;
        self.nezet_sorok = sorok;
        self.frissit_adatok();
        self.szinkronizal(app);
        // a tárolt gyorsmappa célsora induláskor is látszik
        if elso && self.modell.rendszer_gyoker_valasztva() {
            aktiv_sorhoz_gorget(app);
        }
    }

    pub(super) fn indulo_mappak_ha_nincs_adat(&mut self, app: &AppWindow, mappak: &[Mappa]) {
        if self.volt_nezet_adat || mappak.is_empty() {
            return;
        }
        self.alkalmaz_mappak(app, mappak);
    }

    pub(super) fn alkalmaz_mappak(&mut self, app: &AppWindow, mappak: &[Mappa]) {
        self.nezet_sorok = oldalsav::rendezesi_sorok_mappakbol(mappak);
        self.frissit_adatok();
        self.szinkronizal(app);
    }

    fn alkalmaz_mappakezelo(&mut self, app: &AppWindow, figyelt: Vec<String>, kizart: Vec<String>) {
        self.modell.frissit_figyelt_gyokerek(figyelt);
        self.kizart_gyokerek = kizart;
        self.frissit_adatok();
        self.szinkronizal(app);
    }

    fn hozzaad_mappak(&mut self, app: &AppWindow, mappak: &[Mappa]) {
        for sor in oldalsav::rendezesi_sorok_mappakbol(mappak) {
            if let Some(regi) = self.nezet_sorok.iter_mut().find(|elem| elem.ut == sor.ut) {
                *regi = sor;
            } else {
                self.nezet_sorok.push(sor);
            }
        }
        self.frissit_adatok();
        self.szinkronizal(app);
    }

    fn frissit_adatok(&mut self) {
        let lathato = self
            .nezet_sorok
            .iter()
            .filter(|sor| {
                !self
                    .kizart_gyokerek
                    .iter()
                    .any(|gyoker| std::path::Path::new(&sor.ut).starts_with(gyoker))
            })
            .cloned()
            .collect();
        self.modell.frissit_adatok(lathato);
    }

    /// Kívülről (a képernyőkép-módból) kért mappakijelölés.
    pub(super) fn kijelol(&mut self, app: &AppWindow, ut: &str) {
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

impl super::Kezelo {
    /// A Mappakezelő eredményének átvétele: az oldalsáv azonnal követi a beállításokat, a
    /// frissen beolvasott mappák pedig a rácsba is bekerülnek.
    pub(crate) fn mappakezelo_valtozas(&mut self, app: &AppWindow, valtozas: Valtozas) {
        match valtozas {
            Valtozas::Beallitasok(figyelt, kizart) => {
                self.oldalsav_kezelo
                    .borrow_mut()
                    .alkalmaz_mappakezelo(app, figyelt, kizart);
            }
            Valtozas::BeolvasottMappak(mappak) => {
                self.oldalsav_kezelo
                    .borrow_mut()
                    .hozzaad_mappak(app, &mappak);
                self.felvesz(mappak.into_iter().map(super::UtemezettMappa::uj).collect());
            }
        }
    }
}

/// A Slint két üres képet nem tekint egyenlőnek, ezért a borító csak akkor számít,
/// ha a sornak van borítója.
fn ugyanaz_a_sor(a: &MappaElem, b: &MappaElem) -> bool {
    let MappaElem {
        nev,
        db,
        fajta,
        ut,
        melyseg,
        van_gyerek,
        kibontva,
        borito,
        van_borito,
    } = a;
    *nev == b.nev
        && *db == b.db
        && *fajta == b.fajta
        && *ut == b.ut
        && *melyseg == b.melyseg
        && *van_gyerek == b.van_gyerek
        && *kibontva == b.kibontva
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

fn gorgetes_mappara(app: &AppWindow, allapot: &Rc<RefCell<Allapot>>, ut: &str) {
    let index = allapot.borrow().mappa_index_ut(ut);
    if let Some(index) = index {
        super::racs_felulet::mappa_valasztasa(app, allapot, index);
    }
}

/// Beköti a mappalista, faágak és gyűjtemény-fejléc visszahívásait, valamint az ablak
/// bezárását, amely megvárja a nézetbeállítások mentését.
pub(super) fn bekot_visszahivasok(
    app: &AppWindow,
    allapot: &Rc<RefCell<Allapot>>,
    oldalsav_kezelo: &Rc<RefCell<OldalsavKezelo>>,
    felulet_ki: &Sender<super::FeluletiEsemeny>,
) {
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
            let valasztott = ok.modell.sor_kattintas(idx);
            ok.szinkronizal(&app);
            valasztott
        };
        if let Some(ut) = ut {
            if let Some(mappa) = a.borrow().mappa_index_ut(&ut) {
                let _ = felulet_ki.send(super::FeluletiEsemeny::MappaValasztva(mappa));
            }
            gorgetes_mappara(&app, &a, &ut);
        }
    });

    let (gyenge, ok) = (app.as_weak(), Rc::clone(oldalsav_kezelo));
    app.on_fa_ag_kapcsol(move |sor_index| {
        let Some(app) = gyenge.upgrade() else { return };
        let Ok(idx) = usize::try_from(sor_index) else {
            return;
        };
        let mut ok = ok.borrow_mut();
        ok.modell.ag_kapcsol(idx);
        ok.szinkronizal(&app);
    });

    let (gyenge, ok) = (app.as_weak(), Rc::clone(oldalsav_kezelo));
    app.on_mappafejlec_kapcsol(move || {
        let Some(app) = gyenge.upgrade() else { return };
        let mut ok = ok.borrow_mut();
        ok.modell.fejlec_kapcsol();
        ok.szinkronizal(&app);
    });

    let iro = oldalsav_kezelo.borrow().iro.clone();
    app.window().on_close_requested(move || {
        varj_beallitas_mentesre(iro.as_deref());
        slint::CloseRequestResponse::HideWindow
    });
}

/// A kijelölt sort a mappalista látható részébe görgeti.
fn aktiv_sorhoz_gorget(app: &AppWindow) {
    let Ok(index) = u16::try_from(app.get_aktiv_mappa()) else {
        return;
    };
    let sorok = u16::try_from(app.get_mappak().row_count()).unwrap_or(u16::MAX);
    let teteje = f32::from(index) * OLDALSAV_SOR;
    let magassag = app.get_oldalsav_magassag();
    let most = -app.get_oldalsav_gorgetes();
    if teteje >= most && teteje + OLDALSAV_SOR <= most + magassag {
        return;
    }
    let legalul = (f32::from(sorok) * OLDALSAV_SOR - magassag).max(0.0);
    let kozepre = teteje - (magassag - OLDALSAV_SOR) / 2.0;
    app.set_oldalsav_gorgetes(-kozepre.clamp(0.0, legalul));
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
        if let Some(iro) = &ok.iro {
            iro.ment(eredmeny.tarolt_valtozasok);
        }
        ok.szinkronizal(app);
        eredmeny.felfedendo_ut
    };
    if let Some(ut) = felfedett {
        gorgetes_mappara(app, allapot, &ut);
        aktiv_sorhoz_gorget(app);
    }
    kuldd_borito_munkakat(allapot, oldalsav_kezelo);
}

pub(super) fn borito_munkak_allapotbol(
    allapot: &RefCell<Allapot>,
    oldalsav_kezelo: &RefCell<OldalsavKezelo>,
) -> Vec<Munka> {
    if !oldalsav_kezelo.borrow().modell.belyegkepek_latszanak() {
        return Vec::new();
    }
    allapot.borrow().elso_kepek()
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

/// A bezárási esemény és az eseményhurok vége is ezt hívja. Szándékosan magát az írót kapja,
/// nem az oldalsáv állapotát: a bezárás egy módosító kölcsönzés közben is érkezhet.
pub(super) fn varj_beallitas_mentesre(iro: Option<&BeallitasIro>) {
    if let Some(iro) = iro {
        let _ = iro.varj_kilepeskor(KILEPESI_MENTES_HATARIDO);
    }
}
