//! A saját gyűjtemények kezelése (#904): a helyi menük, a névkérő és a törlés kérdése, a
//! besorolás háttérben írása és a lista mentése. A felület csak a lemezre került besorolást
//! mutatja.

use std::cell::RefCell;
use std::collections::HashSet;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::Sender;

use pr_ini::folder_category::{HIDDEN_FOLDERS_CATEGORY, OTHER_STUFF_CATEGORY, PROJECTS_CATEGORY};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};

use super::super::racs_felulet::FeluletiEsemeny;
use super::*;
use crate::beallitas_tar::gyujtemenyek::{KULCS_GYUJTEMENY_TORLES, KULCS_GYUJTEMENY_ZARAS};
use crate::beallitas_tar::logikai_ertek;
use crate::felulet_generalt::{ExportaltMappa, ProjektAllapot};
use crate::gyujtemeny_lista::{self, MenuMuvelet};
use crate::mappapanel_megerosites::{
    modellez, Elokeszites, GombValasz, Kijeloles, MegerositoParbeszed, Muvelet,
};
use crate::oldalsav::{BeepitettSor, Valtas};
use crate::{GyujtemenyAllapot, GyujtemenyParbeszedFajta, HelyiMenuAllapot, HibasavAllapot};

#[path = "gyujtemeny_iro.rs"]
pub(crate) mod iro;
use iro::{Besorolas, Besorolva, GyujtemenyIro, Utana};

#[path = "gyujtemeny_kovetes.rs"]
pub(crate) mod kovetes;
#[path = "oldalsav_felulet_gyujtemenyek_zaras.rs"]
mod zaras;

/// A törléskor és a rejtett mappa megjelenítésekor ide kerülnek a mappák (PicasaPy
/// `deleteCollection`, `toggleFolderHidden`).
const MAPPAK_A_LEMEZEN: &str = pr_ini::folder_category::FOLDERS_ON_DISK_CATEGORY;

/// Ami a gyűjteményekről a rács eseménysorán érkezik.
pub(crate) enum GyujtemenyEsemeny {
    /// A háttérszál végzett egy besorolással.
    Besorolva(Besorolva),
    /// A bezárt gyűjtemények mappái: a képeik nem látszanak a rácsban.
    ZartMappak(HashSet<PathBuf>),
}

/// A kezelő gyűjteményekhez tartozó állapota.
#[derive(Default)]
pub(super) struct GyujtemenyKezeles {
    felulet_ki: Option<Sender<FeluletiEsemeny>>,
    /// Az író innen tölti és próbálja újra az INI-írás miatt függő rejtéseket.
    gyorstar: Option<PathBuf>,
    /// A bekötéskor indul, hogy a függő rejtés már az induláskor újrapróbálható legyen.
    iro: Option<GyujtemenyIro>,
    /// A nyitott párbeszéd tárgya: új gyűjteménynél a mappa, különben a gyűjtemény neve.
    cel: String,
    /// A beállításfájlba legutóbb írt alak.
    mentett: RefCell<String>,
    /// A nyitott törlési vagy bezárási kérdés; a döntés kimenetét adja.
    kerdes: Option<MegerositoParbeszed>,
    /// Az elhallgattatott kérdések beállításkulcsai.
    elhallgatva: Vec<String>,
    /// A rácsnak legutóbb elküldött bezárt mappák.
    zart: RefCell<HashSet<PathBuf>>,
    /// A figyelő olvasásainak és a saját írásainknak a sorrendje.
    kovetes: kovetes::Kovetes,
    /// Igaz, ha a felhasználó az Egyebeket a tárolt érték megérkezése előtt kapcsolta.
    egyeb_valtott: bool,
}

/// A Projektek és az Egyebek sorai: a kattintás a mappalista sorával azonos úton választ.
fn bekot_szakaszok(
    app: &AppWindow,
    allapot: &Rc<RefCell<Allapot>>,
    kezelo: &Rc<RefCell<OldalsavKezelo>>,
    felulet_ki: &Sender<FeluletiEsemeny>,
) {
    let projekt = app.global::<ProjektAllapot>();
    let (gyenge, a, ok, ki) = (
        app.as_weak(),
        Rc::clone(allapot),
        Rc::clone(kezelo),
        felulet_ki.clone(),
    );
    projekt.on_csoport_valasztva(move |ut| {
        let Some(app) = gyenge.upgrade() else { return };
        {
            let mut ok = ok.borrow_mut();
            ok.valasztas_feljegyzese(&app, &ut);
            ok.modell.kijelol_utat(&ut);
            ok.szinkronizal(&app);
        }
        valasztott_mappara(&app, &a, &ok, &ki, ut.into());
    });
    let ok = Rc::clone(kezelo);
    projekt.on_egyeb_csukva_valtott(move |csukott| {
        let mut ok = ok.borrow_mut();
        ok.gyujtemeny.egyeb_valtott = true;
        if let Some(iro) = &ok.iro {
            iro.ment(vec![(KULCS_EGYEB_CSUKOTT, TaroltErtek::Logikai(csukott))]);
        }
    });
}

pub(super) fn bekot(
    app: &AppWindow,
    a: &Rc<RefCell<Allapot>>,
    kezelo: &Rc<RefCell<OldalsavKezelo>>,
    felulet_ki: &Sender<FeluletiEsemeny>,
) {
    bekot_szakaszok(app, a, kezelo, felulet_ki);
    {
        let mut kezelo = kezelo.borrow_mut();
        kezelo.gyujtemeny.felulet_ki = Some(felulet_ki.clone());
        kezelo.gyujtemeny.iro = Some(GyujtemenyIro::indit(
            felulet_ki.clone(),
            kezelo.gyujtemeny.gyorstar.clone(),
        ));
    }
    let allapot = app.global::<GyujtemenyAllapot>();
    allapot.on_ures(|nev| nev.trim().is_empty());
    let (gyenge, ok) = (app.as_weak(), Rc::clone(kezelo));
    allapot.on_menu(move |azonosito| {
        let Some(app) = gyenge.upgrade() else { return };
        ok.borrow_mut().gyujtemeny_menu(&app, &azonosito);
    });
    let (gyenge, ok) = (app.as_weak(), Rc::clone(kezelo));
    app.global::<HelyiMenuAllapot>()
        .on_racs_mappa_kerve(move |x, y| {
            let Some(app) = gyenge.upgrade() else { return };
            // a kölcsönzés a menü nyitása előtt véget ér
            let van_cel = ok.borrow().racs_menu_celja(&app);
            if van_cel {
                app.global::<HelyiMenuAllapot>().invoke_mappa_kerve(x, y);
            }
        });
    let (gyenge, ok) = (app.as_weak(), Rc::clone(kezelo));
    allapot.on_elfogad(move || {
        let Some(app) = gyenge.upgrade() else { return };
        ok.borrow_mut().gyujtemeny_elfogad(&app);
    });
    let (gyenge, ok) = (app.as_weak(), Rc::clone(kezelo));
    allapot.on_rejtes(move |mappa, rejt| {
        let Some(app) = gyenge.upgrade() else { return };
        ok.borrow_mut().mappa_rejtese(&app, mappa.into(), rejt);
    });
    let (gyenge, ok, racs_allapot) = (app.as_weak(), Rc::clone(kezelo), Rc::clone(a));
    allapot.on_zaras(move |nev| {
        let Some(app) = gyenge.upgrade() else { return };
        let lathato_mappak = zaras::lathato_mappak(&racs_allapot);
        ok.borrow_mut()
            .gyujtemeny_zarasa(&app, nev.into(), &lathato_mappak);
    });
}

impl super::super::Kezelo {
    pub(crate) fn gyujtemeny_esemeny(&mut self, app: &AppWindow, esemeny: GyujtemenyEsemeny) {
        match esemeny {
            GyujtemenyEsemeny::Besorolva(e) => {
                let rejtett = self
                    .oldalsav_kezelo
                    .borrow_mut()
                    .gyujtemeny_besorolva(app, e);
                // a rejtett mappák listáját a megírt ini-kből olvassa újra
                if rejtett {
                    super::super::rejtett_kepek_felulet::rejtett_mappakat_ujraolvas(self);
                }
            }
            GyujtemenyEsemeny::ZartMappak(mappak) => {
                if self.allapot.borrow_mut().zart_mappak_beallit(mappak) {
                    self.modell.ujraepit();
                    self.kijeloles_frissites(app);
                    super::super::nezo_felulet::filmszalag_frissites(app, &self.allapot);
                }
            }
        }
    }
}

impl OldalsavKezelo {
    pub(crate) fn gyujtemeny_gyorstar_beallit(&mut self, gyorstar: Option<PathBuf>) {
        self.gyujtemeny.gyorstar = gyorstar;
    }

    /// A tárolt definíciók, az elhallgatott kérdések és az Egyebek állapota induláskor.
    pub(super) fn gyujtemenyeket_betolt(&mut self, app: &AppWindow, tarolt: &TaroltGyujtemenyek) {
        let definiciok = tarolt.sajat.as_deref().unwrap_or("");
        *self.gyujtemeny.mentett.borrow_mut() = definiciok.to_owned();
        // a betöltés előtt elhallgatott kérdés is megmarad
        let kozben = std::mem::take(&mut self.gyujtemeny.elhallgatva);
        self.gyujtemeny.elhallgatva = kozben
            .into_iter()
            .chain(tarolt.elhallgatva.iter().cloned())
            .collect();
        self.modell.gyujtemenyek_betoltese(definiciok);
        if !self.gyujtemeny.egyeb_valtott {
            app.global::<ProjektAllapot>()
                .set_egyeb_csukva(logikai_ertek(tarolt.egyeb_csukott.as_deref(), true));
        }
    }

    /// A Projektek, az „Exportált képek” és az Egyebek sorai a felületre.
    fn szakaszokat_kozol(&self, app: &AppWindow) {
        let elemek = |sorok: Vec<BeepitettSor>, kategoria: &str| -> Vec<ExportaltMappa> {
            sorok
                .into_iter()
                .map(|sor| ExportaltMappa {
                    nev: sor.nev.into(),
                    ut: sor.ut.into(),
                    db: sor.db,
                    kategoria: kategoria.into(),
                })
                .collect()
        };
        let allapot = app.global::<ProjektAllapot>();
        // minden besorolt mappa: az Exportált képek sora a saját vagy beépített gyűjteményét is
        // pipálja a menüben, és onnan vissza is tehető a Mappákba
        let besorolt: Vec<ExportaltMappa> = self
            .modell
            .besorolt_sorok()
            .into_iter()
            .map(|(ut, kategoria)| ExportaltMappa {
                ut: ut.into(),
                kategoria: kategoria.into(),
                ..ExportaltMappa::default()
            })
            .collect();
        if !allapot.get_besorolt().iter().eq(besorolt.iter().cloned()) {
            allapot.set_besorolt(ModelRc::new(VecModel::from(besorolt)));
            exportaltakat_egyesit(app);
        }
        let projektek = elemek(self.modell.projekt_sorok(), PROJECTS_CATEGORY);
        if !allapot
            .get_projekt_mappak()
            .iter()
            .eq(projektek.iter().cloned())
        {
            allapot.set_projekt_mappak(ModelRc::new(VecModel::from(projektek)));
        }
        let egyebek = elemek(self.modell.egyeb_sorok(), OTHER_STUFF_CATEGORY);
        if !allapot
            .get_egyeb_mappak()
            .iter()
            .eq(egyebek.iter().cloned())
        {
            allapot.set_egyeb_mappak(ModelRc::new(VecModel::from(egyebek)));
        }
    }

    /// A menü, a szakaszok és a mentés a lista mostani alakját látja.
    pub(super) fn gyujtemenyeket_kozol(&self, app: &AppWindow) {
        self.szakaszokat_kozol(app);
        let nevek: Vec<SharedString> = self
            .modell
            .gyujtemenyek()
            .iter()
            .map(|gy| gy.nev.as_str().into())
            .collect();
        let allapot = app.global::<GyujtemenyAllapot>();
        if !allapot.get_nevek().iter().eq(nevek.iter().cloned()) {
            allapot.set_nevek(ModelRc::new(VecModel::from(nevek)));
        }
        let zart = self.modell.zart_mappak();
        if let Some(felulet_ki) = &self.gyujtemeny.felulet_ki {
            if *self.gyujtemeny.zart.borrow() != zart {
                let esemeny = GyujtemenyEsemeny::ZartMappak(zart.clone());
                let _ = felulet_ki.send(FeluletiEsemeny::Gyujtemeny(esemeny));
                *self.gyujtemeny.zart.borrow_mut() = zart;
            }
        }
        let tarolando = gyujtemeny_lista::kodol(self.modell.gyujtemeny_definiciok());
        // a tárolt lista megérkezése előtt nem ment: felülírná a beállítást
        if !self.modell.gyujtemenyek_betoltve() || *self.gyujtemeny.mentett.borrow() == tarolando {
            return;
        }
        self.gyujtemeny_beallitast_ment(KULCS_SAJAT_GYUJTEMENYEK, tarolando.clone());
        *self.gyujtemeny.mentett.borrow_mut() = tarolando;
    }

    fn gyujtemeny_beallitast_ment(&self, kulcs: &'static str, ertek: String) {
        if let Some(iro) = &self.iro {
            iro.ment(vec![(kulcs, TaroltErtek::Szoveg(ertek))]);
        }
    }

    /// A Mappa főmenü Elrejtés és Megjelenítés tétele (#942): csak a mostanitól eltérő
    /// besorolást írja.
    fn mappa_rejtese(&mut self, app: &AppWindow, mappa: String, rejt: bool) {
        // a jelző dönt: a függő rejtés besorolása még nincs a mappa ini-jében
        if self.rejtett_mappa(app, &mappa) == rejt {
            return;
        }
        let uj = match rejt {
            true => HIDDEN_FOLDERS_CATEGORY,
            false => MAPPAK_A_LEMEZEN,
        };
        app.global::<GyujtemenyAllapot>().set_hiba("".into());
        if rejt {
            self.azonnal_elrejt(app, std::slice::from_ref(&mappa));
        }
        self.besorolast_kuld(vec![mappa], Some(uj.to_owned()), Utana::Semmi);
        if rejt {
            self.jelszoajanlatot_kuld();
        }
    }

    fn jelszoajanlatot_kuld(&self) {
        if let Some(ki) = &self.gyujtemeny.felulet_ki {
            let _ = ki.send(FeluletiEsemeny::RejtettJelszoAjanlatKerve);
        }
    }

    /// A mappák a lemezre írás eredményétől függetlenül elrejtve látszanak (#942).
    fn azonnal_elrejt(&mut self, app: &AppWindow, mappak: &[String]) {
        for sor in &mut self.nezet_sorok {
            if mappak.contains(&sor.ut) {
                sor.kategoria = Some(HIDDEN_FOLDERS_CATEGORY.to_owned());
            }
        }
        let mut uj_rejtettek = self.rejtett_mappak.clone();
        uj_rejtettek.extend(mappak.iter().map(PathBuf::from));
        self.aktiv_elrejtesnel(&uj_rejtettek);
        self.rejtett_mappak = uj_rejtettek;
        self.frissit_adatok();
        self.szinkronizal(app);
        self.rejtetteket_kuld();
    }

    fn rejtetteket_kuld(&self) {
        if let Some(ki) = &self.gyujtemeny.felulet_ki {
            let mappak = self.rejtett_mappak.iter().cloned().collect();
            drop(ki.send(FeluletiEsemeny::Mappa(
                crate::mappa_muveletek::MappaEsemeny::RejtettMappak(mappak),
            )));
        }
    }

    /// A rácsból kért mappa-menü célja: a fejléc az útvonalát adja, az üres terület üreset, és
    /// ott a kiválasztott mappa a cél (PicasaPy `openFolderContextMenu`). A besorolás a teljes
    /// mappalistából jön, ezért a csukott szakasz mappájára is nyílik. Hamis, ha nincs célmappa.
    fn racs_menu_celja(&self, app: &AppWindow) -> bool {
        let helyi = app.global::<HelyiMenuAllapot>();
        let kert = helyi.get_mappa_ut();
        let cel = match kert.is_empty() {
            true => self.modell.aktiv_ut(),
            false => Some(kert.as_str()),
        };
        let Some(sor) = cel.and_then(|ut| self.modell.lapos_sorok().iter().find(|s| s.ut == ut))
        else {
            return false;
        };
        helyi.set_mappa_ut(sor.ut.as_str().into());
        // a lapos sor besorolása az indexé; a függő rejtést csak a jelző mutatja
        let kategoria = match self.rejtett_mappa(app, &sor.ut) {
            true => Some(HIDDEN_FOLDERS_CATEGORY),
            false => sor.kategoria.as_deref(),
        };
        helyi.set_mappa_kategoria(kategoria.unwrap_or_default().into());
        // a rácsban csak saját képet tartalmazó mappa áll, köztes mappa soha
        helyi.set_mappa_koztes(false);
        helyi.set_mappa_rejtett(false);
        helyi.set_mappa_gyujtemeny_fejlec(false);
        true
    }

    fn gyujtemeny_menu(&mut self, app: &AppWindow, azonosito: &str) {
        let Some(muvelet) = gyujtemeny_lista::menu_muvelet(azonosito) else {
            return;
        };
        let helyi = app.global::<HelyiMenuAllapot>();
        let mappa = helyi.get_mappa_ut().to_string();
        let nev = helyi.get_mappa_kategoria().to_string();
        // a képtáron kívüli mappa rejtettségét csak a menüben mutatott besorolás tudja
        let rejtett = self.rejtett_mappa(app, &mappa) || gyujtemeny_lista::rejtett_besorolas(&nev);
        let allapot = app.global::<GyujtemenyAllapot>();
        allapot.set_hiba("".into());
        match muvelet {
            MenuMuvelet::Athelyezes(_) if rejtett => rejtett_uzenet(app),
            MenuMuvelet::Athelyezes(kategoria) => {
                let rejtett_cel = kategoria.as_deref() == Some(HIDDEN_FOLDERS_CATEGORY);
                self.szakaszt_kinyit(app, kategoria.as_deref());
                self.besorolast_kuld(vec![mappa], kategoria, Utana::Semmi);
                if rejtett_cel {
                    self.jelszoajanlatot_kuld();
                }
            }
            MenuMuvelet::Uj => {
                self.gyujtemeny.cel = mappa;
                allapot.set_nev("".into());
                allapot.set_kurzor(0);
                allapot.set_parbeszed(GyujtemenyParbeszedFajta::Uj);
            }
            MenuMuvelet::Atnevezes => {
                self.gyujtemeny.cel.clone_from(&nev);
                allapot.set_kurzor(i32::try_from(nev.len()).unwrap_or(0));
                allapot.set_nev(nev.into());
                allapot.set_parbeszed(GyujtemenyParbeszedFajta::Atnevezes);
            }
            MenuMuvelet::Torles => self.torlest_kerdez(app, nev),
            MenuMuvelet::Elrejtes => {
                let uj = match rejtett {
                    true => MAPPAK_A_LEMEZEN,
                    false => HIDDEN_FOLDERS_CATEGORY,
                };
                self.besorolast_kuld(vec![mappa], Some(uj.to_owned()), Utana::Semmi);
                if !rejtett {
                    self.jelszoajanlatot_kuld();
                }
            }
        }
    }

    /// A rejtett mappa nem helyezhető át gyűjteménybe (PicasaPy `hidden-move`).
    fn rejtett_mappa(&self, app: &AppWindow, mappa: &str) -> bool {
        // a képtáron kívüli mappa besorolása az exportált soráról jön (#904)
        let kulso = iro::exportalt_besorolasa(app, mappa);
        self.rejtett_mappak.contains(std::path::Path::new(mappa))
            || kulso
                .as_deref()
                .is_some_and(gyujtemeny_lista::rejtett_besorolas)
            || self.nezet_sorok.iter().any(|sor| {
                sor.ut == mappa
                    && sor
                        .kategoria
                        .as_deref()
                        .is_some_and(gyujtemeny_lista::rejtett_besorolas)
            })
    }

    /// A Projektek vagy az Egyebek szakasza kinyílik, ha mappa kerül bele (PicasaPy
    /// `onMoveToCollectionRequested`), különben a mappa eltűnne a listáról.
    fn szakaszt_kinyit(&mut self, app: &AppWindow, kategoria: Option<&str>) {
        let allapot = app.global::<ProjektAllapot>();
        match kategoria {
            Some(PROJECTS_CATEGORY) => {
                if allapot.get_csukva() {
                    allapot.set_csukva(false);
                    allapot.invoke_csukva_valtott(false);
                }
            }
            Some(OTHER_STUFF_CATEGORY) => {
                allapot.set_egyeb_csukva(false);
                self.gyujtemeny.egyeb_valtott = true;
                if let Some(iro) = &self.iro {
                    iro.ment(vec![(KULCS_EGYEB_CSUKOTT, TaroltErtek::Logikai(false))]);
                }
            }
            _ => {}
        }
    }

    fn elhallgatott(&self, kulcs: &str) -> bool {
        self.gyujtemeny.elhallgatva.iter().any(|k| k == kulcs)
    }

    /// Megerősítendő műveletnél felteszi a kérdést; igaz, ha kérdés nélkül végre kell hajtani.
    fn kerdest_feltesz(
        &mut self,
        app: &AppWindow,
        nev: &str,
        muvelet: Muvelet,
        elhallgatott: &[&str],
        (szoveg, fajta): (String, GyujtemenyParbeszedFajta),
    ) -> bool {
        let kijeloles = Kijeloles::Gyujtemeny(nev.to_owned());
        let kerdes = match modellez(kijeloles, muvelet, elhallgatott) {
            Ok(Elokeszites::Azonnali(_)) => return true,
            Ok(Elokeszites::Megerosites(kerdes)) => kerdes,
            Ok(Elokeszites::MappaValaszto(_)) | Err(_) => return false,
        };
        let allapot = app.global::<GyujtemenyAllapot>();
        allapot.set_kerdes(szoveg.into());
        allapot.set_ne_kerdezzen(false);
        self.gyujtemeny.kerdes = Some(kerdes);
        self.gyujtemeny.cel = nev.to_owned();
        allapot.set_parbeszed(fajta);
        false
    }

    /// A törlés kérdése; elhallgatva rögtön töröl.
    fn torlest_kerdez(&mut self, app: &AppWindow, nev: String) {
        let elhallgatott: &[&str] = match self.elhallgatott(KULCS_GYUJTEMENY_TORLES) {
            true => &["removeCollection"],
            false => &[],
        };
        let szoveg = format!(
            "Biztosan eltávolítod a(z) „{nev}” gyűjteményt? A benne lévő mappák a(z) \
             „Mappák a lemezen” gyűjteménybe kerülnek."
        );
        let kerdes = (szoveg, GyujtemenyParbeszedFajta::Torles);
        let muvelet = Muvelet::GyujtemenyEltavolitasa;
        if self.kerdest_feltesz(app, &nev, muvelet, elhallgatott, kerdes) {
            self.gyujtemenyt_torol(app, nev);
        }
    }

    /// Az Igen a kérdésre; hamis, ha a döntés nem kér műveletet.
    fn kerdest_elfogad(&mut self, app: &AppWindow, kulcs: &'static str) -> bool {
        let Some(kerdes) = self.gyujtemeny.kerdes.take() else {
            return false;
        };
        let ne_kerdezzen = app.global::<GyujtemenyAllapot>().get_ne_kerdezzen();
        let kimenet = kerdes.valaszt(GombValasz::Igen, ne_kerdezzen);
        if kimenet.muvelet.is_none() {
            return false;
        }
        if kimenet.elhallgatas_kulcs.is_some() {
            self.gyujtemeny.elhallgatva.push(kulcs.to_owned());
            self.gyujtemeny_beallitast_ment(kulcs, "true".to_owned());
        }
        true
    }

    fn gyujtemeny_elfogad(&mut self, app: &AppWindow) {
        let allapot = app.global::<GyujtemenyAllapot>();
        let fajta = allapot.get_parbeszed();
        let cel = self.gyujtemeny.cel.clone();
        let nev = allapot.get_nev().to_string();
        match fajta {
            GyujtemenyParbeszedFajta::Nincs => return,
            GyujtemenyParbeszedFajta::Torles => {
                if self.kerdest_elfogad(app, KULCS_GYUJTEMENY_TORLES) {
                    self.gyujtemenyt_torol(app, cel);
                }
            }
            GyujtemenyParbeszedFajta::Bezaras => {
                if self.kerdest_elfogad(app, KULCS_GYUJTEMENY_ZARAS) {
                    self.zarast_valt(app, &cel);
                }
            }
            GyujtemenyParbeszedFajta::Uj | GyujtemenyParbeszedFajta::Atnevezes => {
                // az üres nevet az OK gomb tiltása és az Enter sem fogadja el
                if nev.trim().is_empty() {
                    return;
                }
                let atnevezett =
                    (fajta == GyujtemenyParbeszedFajta::Atnevezes).then_some(cel.as_str());
                match gyujtemeny_lista::nev_ellenorzes(self.modell.gyujtemenyek(), &nev, atnevezett)
                {
                    Err(hiba) => {
                        allapot
                            .set_hiba(gyujtemeny_lista::nev_hiba_szovege(hiba, nev.trim()).into());
                        return;
                    }
                    Ok(uj) if atnevezett.is_some() => self.gyujtemenyt_atnevez(app, cel, uj),
                    Ok(uj) => self.uj_gyujtemeny(app, cel, uj),
                }
            }
        }
        allapot.set_parbeszed(GyujtemenyParbeszedFajta::Nincs);
    }

    fn uj_gyujtemeny(&mut self, app: &AppWindow, mappa: String, nev: String) {
        self.modell.gyujtemeny_valtas(Valtas::Uj(nev.clone()));
        self.szinkronizal(app);
        // a rejtett mappa gyűjteménye üresen jön létre, mint a PicasaPy-ban
        if self.rejtett_mappa(app, &mappa) {
            rejtett_uzenet(app);
        } else if !mappa.is_empty() {
            // a PicasaPy innen nem nyitja ki a szakaszt, csak a menü két beépített céljánál
            let kategoria = gyujtemeny_lista::nev_besorolasa(&nev);
            self.besorolast_kuld(vec![mappa], kategoria, Utana::Semmi);
        }
    }

    fn gyujtemeny_mappai(&self, app: &AppWindow, nev: &str) -> Vec<String> {
        let mut mappak: Vec<String> = self
            .nezet_sorok
            .iter()
            .filter(|sor| gyujtemeny_lista::tagja(sor.kategoria.as_deref(), nev))
            .map(|sor| sor.ut.clone())
            .collect();
        // a gyűjteménybe tett képtáron kívüli mappa is tag (#904)
        for ut in iro::exportalt_tagjai(app, nev) {
            if !mappak.contains(&ut) {
                mappak.push(ut);
            }
        }
        mappak
    }

    fn gyujtemenyt_atnevez(&mut self, app: &AppWindow, regi: String, uj: String) {
        if regi == uj {
            return;
        }
        let mappak = self.gyujtemeny_mappai(app, &regi);
        if mappak.is_empty() {
            self.modell
                .gyujtemeny_valtas(Valtas::Atnevezes { regi, uj });
            self.szinkronizal(app);
            return;
        }
        self.besorolast_kuld(mappak, Some(uj.clone()), Utana::Atnevezes { regi, uj });
    }

    fn gyujtemenyt_torol(&mut self, app: &AppWindow, nev: String) {
        let mappak = self.gyujtemeny_mappai(app, &nev);
        if mappak.is_empty() {
            self.modell.gyujtemeny_valtas(Valtas::Torol(nev));
            self.szinkronizal(app);
            return;
        }
        self.besorolast_kuld(
            mappak,
            Some(MAPPAK_A_LEMEZEN.to_owned()),
            Utana::Torles(nev),
        );
    }

    fn besorolast_kuld(&mut self, mappak: Vec<String>, kategoria: Option<String>, utana: Utana) {
        let Some(felulet_ki) = &self.gyujtemeny.felulet_ki else {
            return;
        };
        let kovetes = &mut self.gyujtemeny.kovetes;
        kovetes.iras_indul(&mappak, kategoria.as_deref());
        if self.gyujtemeny.iro.is_none() {
            self.gyujtemeny.iro = Some(GyujtemenyIro::indit(
                felulet_ki.clone(),
                self.gyujtemeny.gyorstar.clone(),
            ));
        }
        if let Some(iro) = &self.gyujtemeny.iro {
            iro.kuld(Besorolas {
                mappak,
                kategoria,
                utana,
            });
        }
    }

    /// A háttérszál végzett: csak a lemezre került mappák kapnak új besorolást. Igaz, ha a
    /// rejtett mappák köre változott.
    pub(crate) fn gyujtemeny_besorolva(&mut self, app: &AppWindow, eredmeny: Besorolva) -> bool {
        let varakozo = self.gyujtemeny.kovetes.iras_kesz(&eredmeny);
        let rejtett_valtozik = self.besorolast_atvesz(app, eredmeny);
        if let Some(kategoriak) = varakozo {
            self.kategoriakat_frissit(app, kategoriak);
        }
        rejtett_valtozik
    }

    fn besorolast_atvesz(&mut self, app: &AppWindow, eredmeny: Besorolva) -> bool {
        if let Some(hiba) = &eredmeny.hiba {
            crate::naplo(&format!("gyujtemeny-besorolasi hiba: {hiba}"));
            // az elrejtés és a megjelenítés írási hibájánál a PicasaPy saját mondata áll
            let sav = app.global::<HibasavAllapot>();
            let kategoria = eredmeny.kategoria.as_deref();
            if kategoria.is_some_and(gyujtemeny_lista::rejtett_besorolas) {
                let uzenet = "A mappa rejtett, de a Picasa számára nem sikerült rejtettként megjelölni (a .picasa.ini nem írható).";
                sav.set_ertesites_szoveg(uzenet.into());
                sav.set_szoveg(uzenet.into());
            } else if kategoria == Some(MAPPAK_A_LEMEZEN)
                && eredmeny
                    .sikertelen
                    .iter()
                    .any(|ut| self.rejtett_mappa(app, ut))
            {
                sav.set_szoveg("A mappát nem sikerült újra megjeleníteni, mert a .picasa.ini fájlja nem írható. A mappa rejtett marad.".into());
            } else {
                sav.set_szoveg(hiba.as_str().into());
            }
        }
        if !eredmeny.sikertelen.is_empty() {
            match eredmeny.kategoria.as_deref() {
                // a PicasaPy `ini_pending` útja: a rejtés a felületen azonnali
                Some(HIDDEN_FOLDERS_CATEGORY) => self.azonnal_elrejt(app, &eredmeny.sikertelen),
                // a sikertelen megjelenítés után a rejtett mappa rejtett marad; a látható mappa
                // (gyűjtemény törlése, áthelyezés) az írási hibától nem tűnhet el
                Some(MAPPAK_A_LEMEZEN) => {
                    let rejtett = |ut: &&String| {
                        self.nezet_sorok.iter().any(|sor| {
                            let kategoria = sor.kategoria.as_deref();
                            sor.ut == **ut
                                && kategoria.is_some_and(gyujtemeny_lista::rejtett_besorolas)
                        })
                    };
                    let maradnak: Vec<PathBuf> = eredmeny
                        .sikertelen
                        .iter()
                        .filter(rejtett)
                        .map(PathBuf::from)
                        .collect();
                    self.rejtett_mappak.extend(maradnak);
                    self.rejtetteket_kuld();
                }
                _ => {}
            }
        }
        if eredmeny.sikeres.is_empty() && eredmeny.rejtve_maradt.is_empty() {
            return false;
        }
        let rejtett_valtozik = !eredmeny.rejtve_maradt.is_empty()
            || eredmeny
                .kategoria
                .as_deref()
                .is_some_and(gyujtemeny_lista::rejtett_besorolas)
            || eredmeny
                .sikeres
                .iter()
                .any(|ut| self.rejtett_mappak.contains(std::path::Path::new(ut)));
        self.nezet_sorok = self
            .nezet_sorok
            .iter()
            .map(|sor| {
                let kategoria = if eredmeny.sikeres.contains(&sor.ut) {
                    eredmeny.kategoria.clone()
                } else if eredmeny.rejtve_maradt.contains(&sor.ut) {
                    Some(HIDDEN_FOLDERS_CATEGORY.to_owned())
                } else {
                    sor.kategoria.clone()
                };
                MappaRendezesiSor {
                    kategoria,
                    ..sor.clone()
                }
            })
            .collect();
        // a jelzőt az elrejtés sikere azonnal állítja, a megjelenítés sikere azonnal törli,
        // egyik sem várja meg az ini-k újraolvasását; más besorolás, a kategória nélküli is,
        // a függő rejtést nem törli (#1105)
        match eredmeny.kategoria.as_deref() {
            Some(kategoria) if gyujtemeny_lista::rejtett_besorolas(kategoria) => {
                let mut uj_rejtettek = self.rejtett_mappak.clone();
                uj_rejtettek.extend(
                    eredmeny
                        .sikeres
                        .iter()
                        .chain(&eredmeny.rejtve_maradt)
                        .map(PathBuf::from),
                );
                self.aktiv_elrejtesnel(&uj_rejtettek);
                self.rejtett_mappak = uj_rejtettek;
                self.rejtetteket_kuld();
            }
            Some(MAPPAK_A_LEMEZEN) => {
                for ut in &eredmeny.sikeres {
                    self.rejtett_mappak.remove(std::path::Path::new(ut));
                }
            }
            _ => {}
        }
        // előbb a lista, a régi sorokkal: az átnevezendő gyűjtemény még megvan. A frissítés a
        // sikertelenül maradt mappák gyűjteményét a sorokból visszateszi
        match eredmeny.utana {
            // az elrejtés a PicasaPy-ban nem menti a gyűjtemények listáját
            Utana::Semmi if eredmeny.sikeres.is_empty() || rejtett_valtozik => {}
            Utana::Semmi => self.modell.gyujtemeny_valtas(Valtas::Rogzites),
            Utana::Atnevezes { regi, uj } => self
                .modell
                .gyujtemeny_valtas(Valtas::Atnevezes { regi, uj }),
            Utana::Torles(nev) => self.modell.gyujtemeny_valtas(Valtas::Torol(nev)),
        }
        iro::exportalt_besorolast_frissit(app, &eredmeny.sikeres, eredmeny.kategoria.as_deref());
        self.frissit_adatok();
        self.szinkronizal(app);
        rejtett_valtozik
    }
}

/// Az „Exportált képek” sorai a nyilvántartott exportcélok (PicasaPy `exportedFolders`); a mappa
/// besorolása csak a helyi menü pipájához kell.
pub(crate) fn exportaltakat_egyesit(app: &AppWindow) {
    let allapot = app.global::<ProjektAllapot>();
    let besorolt: Vec<ExportaltMappa> = allapot.get_besorolt().iter().collect();
    let sorok: Vec<ExportaltMappa> = allapot
        .get_nyilvantartott()
        .iter()
        .map(|sor| ExportaltMappa {
            // a listában nem álló mappa besorolása a nyilvántartott soré (#904)
            kategoria: besorolt
                .iter()
                .find(|b| b.ut == sor.ut)
                .map(|b| b.kategoria.clone())
                .unwrap_or_else(|| sor.kategoria.clone()),
            ..sor
        })
        .collect();
    if !allapot.get_mappak().iter().eq(sorok.iter().cloned()) {
        allapot.set_mappak(ModelRc::new(VecModel::from(sorok)));
    }
}

/// A PicasaPy `hidden-move` üzenete (`picasapy_hu.ts`).
fn rejtett_uzenet(app: &AppWindow) {
    app.global::<HibasavAllapot>().set_szoveg(
        "Rejtett mappa nem helyezhető át gyűjteménybe. Előbb szüntesse meg a rejtését.".into(),
    );
}

pub(super) use kovetes::besorolasokkal;

#[cfg(test)]
#[path = "gyujtemeny_felulet_tesztek.rs"]
mod tesztek;
