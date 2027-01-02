//! A szövegmezők jobb gombos menüje (#516): a keresőmezőé és a Picasa-adatátvétel mappamezőjéé
//! (a PicasaPy `TextFieldContextMenu.qml` és `TextFieldContextArea.qml` fájlja). A tételeket a
//! `helyimenu.rs` `textFieldContextMenu` modellje adja; a rajz és a választás a kép és a mappa
//! helyi menüjének útján megy (`helyimenu_felulet`, `ui/menusor.slint`). Itt a megnyitás és a hat
//! tétel hatása van. Az Automatikus kitöltés a címzett mezőhöz kötött, ezen a két mezőn nem látszik.
//!
//! A hatás a mezőnek küldött billentyűesemény, ugyanaz, amit a felhasználó nyomna (Ctrl+X, Ctrl+C,
//! Ctrl+V, Ctrl+A, Ctrl+Z, Delete). A Slint `TextInput`-jának `cut()`, `copy()`, `paste()` és
//! `select-all()` függvénye csak az elemen belülről hívható, Rustból nem; a visszavonásnak és a
//! kijelölés törlésének nincs nyilvános hívása. A mező a jobb kattintáskor fókuszt kap, és a menü
//! nyitva tartása alatt is megtartja, ezért az esemény hozzá érkezik.
//!
//! A Visszavonás (#530) saját előzményvermet tart mezőnként (a Slint `TextInput` belső listája nem
//! olvasható ki): a folyamatos gépelést egy lépésbe vonja össze, a Beillesztés, törlés és
//! kurzormozgatás külön lépést nyit, a programból történő írás pedig üríti a vermet. A
//! `visszavonhato` jelző közvetlenül a verem telítettségéből jön.
//!
//! Az Újra ugyanitt él: a Slint saját listája a visszavonás elfogása miatt üres maradna. A
//! visszavont lépés az Újra-verembe kerül, az új szerkesztés és a programból történő írás üríti.
//! Egyetlen Visszavonás vagy Újra billentyű sem juthat el a Slint listájáig: az a saját veremből
//! átírt szövegen összeomolhat.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, SharedString};

use crate::{AppWindow, SzovegMenuAllapot};

/// A modell menüjének azonosítója.
pub(crate) const MENU: &str = "textFieldContextMenu";

/// A menü hat parancsa; az Automatikus kitöltésnek ezen a két mezőn nincs parancsa.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SzovegParancs {
    Visszavonas,
    Kivagas,
    Masolas,
    Beillesztes,
    Torles,
    OsszesKijelolese,
}

impl SzovegParancs {
    /// Megváltoztatná a mező szövegét; csak olvasható mezőn tiltott (PicasaPy `readOnly`).
    pub fn modosit(self) -> bool {
        matches!(
            self,
            Self::Visszavonas | Self::Kivagas | Self::Beillesztes | Self::Torles
        )
    }

    /// Jelszómezőben tilos a vágólapra másolás és a kivágás.
    pub fn jelszo_tiltja(self) -> bool {
        matches!(self, Self::Kivagas | Self::Masolas)
    }
}

/// A tétel parancsa az azonosítója szerint.
pub fn tetel_parancsa(azonosito: &str) -> Option<SzovegParancs> {
    match azonosito {
        "textMenuUndo" => Some(SzovegParancs::Visszavonas),
        "textMenuCut" => Some(SzovegParancs::Kivagas),
        "textMenuCopy" => Some(SzovegParancs::Masolas),
        "textMenuPaste" => Some(SzovegParancs::Beillesztes),
        "textMenuDelete" => Some(SzovegParancs::Torles),
        "textMenuSelectAll" => Some(SzovegParancs::OsszesKijelolese),
        _ => None,
    }
}

/// Elérhető-e a parancs a megnyitáskor rögzített mezőállapotban. A csak olvasható mezőt a `modosit` szűri.
pub fn engedelyezett(
    parancs: SzovegParancs,
    kijelolt: bool,
    nem_ures: bool,
    beillesztheto: bool,
    visszavonhato: bool,
) -> bool {
    match parancs {
        SzovegParancs::Visszavonas => visszavonhato,
        SzovegParancs::Kivagas | SzovegParancs::Masolas | SzovegParancs::Torles => kijelolt,
        SzovegParancs::Beillesztes => beillesztheto,
        SzovegParancs::OsszesKijelolese => nem_ures,
    }
}

/// A mezőnek küldött billentyű: a Ctrl-lal nyomott betű, illetve a Delete.
enum Billentyu {
    CtrlBetu(&'static str),
    Torles,
}

fn billentyuje(parancs: SzovegParancs) -> Billentyu {
    match parancs {
        SzovegParancs::Visszavonas => Billentyu::CtrlBetu("z"),
        SzovegParancs::Kivagas => Billentyu::CtrlBetu("x"),
        SzovegParancs::Masolas => Billentyu::CtrlBetu("c"),
        SzovegParancs::Beillesztes => Billentyu::CtrlBetu("v"),
        SzovegParancs::OsszesKijelolese => Billentyu::CtrlBetu("a"),
        SzovegParancs::Torles => Billentyu::Torles,
    }
}

fn leut(app: &AppWindow, szoveg: SharedString) {
    let ablak = app.window();
    ablak.dispatch_event(WindowEvent::KeyPressed {
        text: szoveg.clone(),
    });
    ablak.dispatch_event(WindowEvent::KeyReleased { text: szoveg });
}

/// A parancs végrehajtása a fókuszban lévő mezőn.
pub fn vegrehajt(app: &AppWindow, parancs: SzovegParancs) {
    match billentyuje(parancs) {
        Billentyu::Torles => leut(app, Key::Delete.into()),
        Billentyu::CtrlBetu(betu) => {
            let ctrl: SharedString = Key::Control.into();
            app.window()
                .dispatch_event(WindowEvent::KeyPressed { text: ctrl.clone() });
            leut(app, betu.into());
            app.window()
                .dispatch_event(WindowEvent::KeyReleased { text: ctrl });
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Lepes {
    szoveg: String,
    kurzor: i32,
}

#[derive(Debug, Default)]
struct MezoVerem {
    aktualis: String,
    kurzor: i32,
    folyamatos_gepeles: bool,
    kovetkezo_nem_gepeles: bool,
    verem: Vec<Lepes>,
    /// A visszavont lépések, a legutóbbi a végén.
    ujra: Vec<Lepes>,
}

/// Az Újra billentyűje, ugyanaz, mint a Slint `TextInput`-jában: Windowson Ctrl+Y, máshol
/// Ctrl+Shift+Z (a Slint az Alt és a Meta állapotát itt sem nézi). A Shift miatt a billentyűzet
/// nagybetűt ad.
fn ujra_billentyu(windows: bool, szoveg: &str, ctrl: bool, shift: bool) -> bool {
    let (betu, kell_shift) = if windows { ("y", false) } else { ("z", true) };
    ctrl && shift == kell_shift && szoveg.eq_ignore_ascii_case(betu)
}

fn egy_karakteres_beszuras(regi: &str, uj: &str, uj_kurzor: i32) -> bool {
    let Ok(kurzor) = usize::try_from(uj_kurzor) else {
        return false;
    };
    let Some(kulonbseg) = uj.len().checked_sub(regi.len()) else {
        return false;
    };
    if kulonbseg == 0 || kurzor < kulonbseg || kurzor > uj.len() {
        return false;
    }
    let kezdet = kurzor - kulonbseg;
    if !uj.is_char_boundary(kezdet) || !uj.is_char_boundary(kurzor) {
        return false;
    }
    uj[kezdet..kurzor].chars().count() == 1
        && regi.starts_with(&uj[..kezdet])
        && regi.ends_with(&uj[kurzor..])
}

fn egy_karakteres_folytatas(regi: &str, regi_kurzor: i32, uj: &str, uj_kurzor: i32) -> bool {
    let Some(kulonbseg) = uj
        .len()
        .checked_sub(regi.len())
        .and_then(|k| i32::try_from(k).ok())
    else {
        return false;
    };
    uj_kurzor == regi_kurzor.saturating_add(kulonbseg)
        && egy_karakteres_beszuras(regi, uj, uj_kurzor)
}

impl MezoVerem {
    fn alaphelyzet(&mut self, szoveg: String) {
        self.kurzor = i32::try_from(szoveg.len()).unwrap_or(0);
        self.aktualis = szoveg;
        self.folyamatos_gepeles = false;
        self.kovetkezo_nem_gepeles = false;
        self.verem.clear();
        self.ujra.clear();
    }

    fn gepeles_megtorve(&mut self, kovetkezo_nem_gepeles: bool) {
        self.folyamatos_gepeles = false;
        self.kovetkezo_nem_gepeles = kovetkezo_nem_gepeles;
    }

    /// A mező kurzora egy billentyű előtt. Ha a szöveg nem változott, de a kurzor elmozdult, a
    /// következő szerkesztés innen indul (a Visszavonás ide áll vissza), és új lépést nyit.
    fn kurzor_allasa(&mut self, szoveg: &str, kurzor: i32) {
        if szoveg == self.aktualis && kurzor != self.kurzor {
            self.kurzor = kurzor;
            self.folyamatos_gepeles = false;
        }
    }

    fn szerkesztve(&mut self, uj: String, uj_kurzor: i32) -> bool {
        if uj == self.aktualis {
            return !self.verem.is_empty();
        }
        self.ujra.clear();
        let nem_gepeles = std::mem::take(&mut self.kovetkezo_nem_gepeles);
        let folytatas = !nem_gepeles
            && self.folyamatos_gepeles
            && egy_karakteres_folytatas(&self.aktualis, self.kurzor, &uj, uj_kurzor);
        if !folytatas {
            self.verem.push(Lepes {
                szoveg: std::mem::take(&mut self.aktualis),
                kurzor: self.kurzor,
            });
        }
        let uj_folyamatos = !nem_gepeles
            && (folytatas
                || egy_karakteres_beszuras(self.aktualis_elotte(folytatas), &uj, uj_kurzor));
        self.aktualis = uj;
        self.kurzor = uj_kurzor;
        self.folyamatos_gepeles = uj_folyamatos;
        !self.verem.is_empty()
    }

    fn aktualis_elotte(&self, folytatas: bool) -> &str {
        if folytatas {
            &self.aktualis
        } else {
            self.verem
                .last()
                .map(|lepes| lepes.szoveg.as_str())
                .unwrap_or("")
        }
    }

    /// A mező állapotát a lépésre állítja, és visszaadja az eddigit.
    fn atall(&mut self, lepes: &Lepes) -> Lepes {
        self.folyamatos_gepeles = false;
        self.kovetkezo_nem_gepeles = false;
        Lepes {
            szoveg: std::mem::replace(&mut self.aktualis, lepes.szoveg.clone()),
            kurzor: std::mem::replace(&mut self.kurzor, lepes.kurzor),
        }
    }

    fn visszavonas(&mut self) -> Option<Lepes> {
        let lepes = self.verem.pop()?;
        let eddigi = self.atall(&lepes);
        self.ujra.push(eddigi);
        Some(lepes)
    }

    fn ujra(&mut self) -> Option<Lepes> {
        let lepes = self.ujra.pop()?;
        let eddigi = self.atall(&lepes);
        self.verem.push(eddigi);
        Some(lepes)
    }

    fn visszavonhato(&self) -> bool {
        !self.verem.is_empty()
    }
}

/// A mezők jobb kattintásának és visszavonási vermének bekötése; a menüsor bekötése hívja.
pub fn bekot(app: &AppWindow) {
    let gyenge = app.as_weak();
    let allapot = app.global::<SzovegMenuAllapot>();
    allapot.on_kerve(
        move |parbeszed, kijelolt, nem_ures, beillesztheto, visszavonhato, x, y| {
            let Some(app) = gyenge.upgrade() else { return };
            let allapot = app.global::<SzovegMenuAllapot>();
            allapot.set_kijelolt(kijelolt);
            allapot.set_nem_ures(nem_ures);
            allapot.set_beillesztheto(beillesztheto);
            allapot.set_visszavonhato(visszavonhato);
            crate::helyimenu_felulet::szoveg_menut_nyit(&app, parbeszed, (x, y));
        },
    );
    bekot_elozmeny(app);
}

/// A mezőnkénti verem, a mező azonosítója szerint.
type Vermek = RefCell<HashMap<i32, MezoVerem>>;

/// Egy előzménylépés (Visszavonás vagy Újra) a mező vermén; az eredmény a Slint közös
/// tulajdonságain jut vissza a mezőhöz. Hamis, ha nem volt mit lépni.
fn mezo_lep(
    app: &slint::Weak<AppWindow>,
    vermek: &Vermek,
    mezo_id: i32,
    muvelet: fn(&mut MezoVerem) -> Option<Lepes>,
) -> bool {
    let Some(app) = app.upgrade() else {
        return false;
    };
    let mut vermek = vermek.borrow_mut();
    let Some(verem) = vermek.get_mut(&mezo_id) else {
        return false;
    };
    let Some(lepes) = muvelet(verem) else {
        return false;
    };
    let allapot = app.global::<SzovegMenuAllapot>();
    allapot.set_visszavont_szoveg(lepes.szoveg.into());
    allapot.set_visszavont_kurzor(lepes.kurzor);
    allapot.set_visszavonas_maradt(verem.visszavonhato());
    true
}

fn bekot_elozmeny(app: &AppWindow) {
    let allapot = app.global::<SzovegMenuAllapot>();
    let vermek: Rc<Vermek> = Rc::default();

    let v = Rc::clone(&vermek);
    allapot.on_mezo_alaphelyzet(move |mezo_id, szoveg| {
        v.borrow_mut()
            .entry(mezo_id)
            .or_default()
            .alaphelyzet(szoveg.into());
    });

    let v = Rc::clone(&vermek);
    allapot.on_mezo_gepeles_megtorve(move |mezo_id, kovetkezo_nem_gepeles| {
        v.borrow_mut()
            .entry(mezo_id)
            .or_default()
            .gepeles_megtorve(kovetkezo_nem_gepeles);
    });

    let v = Rc::clone(&vermek);
    allapot.on_mezo_szerkesztve(move |mezo_id, szoveg, kurzor| {
        v.borrow_mut()
            .entry(mezo_id)
            .or_default()
            .szerkesztve(szoveg.into(), kurzor)
    });

    let v = Rc::clone(&vermek);
    allapot.on_mezo_kurzor(move |mezo_id, szoveg, kurzor| {
        v.borrow_mut()
            .entry(mezo_id)
            .or_default()
            .kurzor_allasa(&szoveg, kurzor);
    });

    let (gyenge, v) = (app.as_weak(), Rc::clone(&vermek));
    allapot
        .on_mezo_visszavonas(move |mezo_id| mezo_lep(&gyenge, &v, mezo_id, MezoVerem::visszavonas));

    let gyenge = app.as_weak();
    allapot.on_mezo_ujra(move |mezo_id| mezo_lep(&gyenge, &vermek, mezo_id, MezoVerem::ujra));

    allapot.on_ujra_billentyu(|szoveg, ctrl, shift| {
        ujra_billentyu(cfg!(target_os = "windows"), &szoveg, ctrl, shift)
    });
}

#[cfg(test)]
mod tesztek {
    use super::{ujra_billentyu, MezoVerem};

    #[test]
    fn az_ujra_billentyuje_platformonkent_a_slinte() {
        // Windowson Ctrl+Y
        assert!(ujra_billentyu(true, "y", true, false));
        assert!(!ujra_billentyu(true, "Z", true, true));
        // máshol Ctrl+Shift+Z
        assert!(ujra_billentyu(false, "Z", true, true));
        assert!(ujra_billentyu(false, "z", true, true));
        assert!(!ujra_billentyu(false, "y", true, false));
        assert!(!ujra_billentyu(false, "z", true, false));
        // Ctrl nélkül sehol
        assert!(!ujra_billentyu(true, "y", false, false));
        assert!(!ujra_billentyu(false, "Z", false, true));
    }

    #[test]
    fn folyamatos_gepeles_egy_lepesbe_vonodik_ossze_majd_kimerul() {
        let mut v = MezoVerem::default();
        for (szoveg, kurzor) in [("a", 1), ("al", 2), ("alm", 3), ("alma", 4)] {
            assert!(v.szerkesztve(szoveg.into(), kurzor));
        }
        assert_eq!(v.visszavonas().map(|l| l.szoveg).as_deref(), Some(""));
        assert!(!v.visszavonhato());
        assert!(v.visszavonas().is_none());
    }

    #[test]
    fn beillesztes_vagy_tores_kulon_lepest_nyit() {
        let mut v = MezoVerem::default();
        v.alaphelyzet("/minta".into());
        assert!(v.szerkesztve("/mintaa".into(), 7));
        v.gepeles_megtorve(true);
        assert!(v.szerkesztve("/mintaab".into(), 8));

        assert_eq!(
            v.visszavonas().map(|l| l.szoveg).as_deref(),
            Some("/mintaa")
        );
        assert!(v.visszavonhato());

        assert_eq!(v.visszavonas().map(|l| l.szoveg).as_deref(), Some("/minta"));
        assert!(!v.visszavonhato());
    }
}
