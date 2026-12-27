//! A színbesorolás felületi állapota (#455, PicasaPy `ColorIndexMixin` és `MainErrorBanner.qml`):
//! indítja és leállítja a háttérmunkást, és a tájékoztató sávot frissíti. A felület szálán fut, az
//! indexet nem éri el.

use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::Sender;
use std::sync::Arc;

use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};

use crate::munkasok::{self, Besorolo, Eredmeny, SzinindexMunkas};
use crate::{AppWindow, HibasavAllapot};

/// Miért ment a legutóbbi keresés: ettől függ, hogy a hiányos gyorsítótár indíthat-e besorolást.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum KeresOka {
    /// A felhasználó gépelt vagy gombot nyomott.
    Felhasznalo,
    /// A képtár változott: új kép érkezhetett.
    Valtozas,
    /// A besorolás végi frissítés, amely nem indít újat.
    Frissites,
}

pub(super) struct SzinFeltoltes {
    /// A kereső indulásakor megkapott index és eredménycsatorna.
    cel: Option<(PathBuf, Sender<Eredmeny>)>,
    pub(super) besorolo: Besorolo,
    munkas: Option<SzinindexMunkas>,
    oka: KeresOka,
    /// A Leállítás gomb a következő saját keresésig tiltja az önműködő újraindítást.
    leallitva: bool,
}

impl SzinFeltoltes {
    pub(super) fn uj() -> Self {
        Self {
            cel: None,
            besorolo: munkasok::fajl_besorolo(),
            munkas: None,
            oka: KeresOka::Felhasznalo,
            leallitva: false,
        }
    }

    pub(super) fn bekot(&mut self, index_ut: PathBuf, ki: Sender<Eredmeny>) {
        self.cel = Some((index_ut, ki));
    }

    pub(super) fn fut(&self) -> bool {
        self.munkas.is_some()
    }

    pub(super) fn felhasznaloi_keres(&mut self) {
        self.oka = KeresOka::Felhasznalo;
        self.leallitva = false;
    }

    /// Nem a felhasználótól induló újrakeresés; a még válaszra váró saját keresés annak marad.
    pub(super) fn belso_keres(&mut self, oka: KeresOka, valaszra_var: bool) {
        if !(valaszra_var && self.oka == KeresOka::Felhasznalo) {
            self.oka = oka;
        }
    }

    /// Hiányos gyorsítótár: a sáv megjelenik, és ha még nem fut, elindul a besorolás.
    pub(super) fn hiany(&mut self, app: &AppWindow, kesz: u64, osszes: u64) {
        if !self.kerheti() {
            return;
        }
        mutat(app, kesz, osszes);
        if self.munkas.is_none() {
            self.indit();
        }
        app.global::<HibasavAllapot>()
            .set_szinindex_aktiv(self.munkas.is_some());
    }

    /// Csak az átlagos színek hiányoznak: a keresés teljes, ezért a pótlás sáv nélkül fut (#935).
    pub(super) fn potlas(&mut self) {
        if self.kerheti() && self.munkas.is_none() {
            self.indit();
        }
    }

    /// A Leállítás után a még úton lévő válasz sem indít semmit, csak új saját keresés.
    fn kerheti(&self) -> bool {
        let oka_szerint = match self.oka {
            KeresOka::Felhasznalo => true,
            KeresOka::Valtozas => self.munkas.is_none(),
            KeresOka::Frissites => false,
        };
        oka_szerint && !self.leallitva
    }

    fn indit(&mut self) {
        let Some((index_ut, ki)) = &self.cel else {
            return;
        };
        self.munkas =
            munkasok::indit_szinindex(index_ut.clone(), Arc::clone(&self.besorolo), ki.clone());
    }

    /// A Bezárás, a Leállítás vagy az időzítő után a haladás nem támasztja fel a sávot.
    pub(super) fn haladas(&self, app: &AppWindow, kesz: u64, osszes: u64) {
        let sav = app.global::<HibasavAllapot>();
        if sav.get_szinindex_aktiv() && sav.get_szinindex_sorok().row_count() > 0 {
            mutat(app, kesz, osszes);
        }
    }

    /// A munkás vége: a Leállítás gomb eltűnik, a szöveg marad. A visszaadott ok szerint fut újra
    /// a nyitott színes keresés.
    pub(super) fn vege(&mut self, app: &AppWindow) -> KeresOka {
        app.global::<HibasavAllapot>().set_szinindex_aktiv(false);
        let leallitott = self.munkas.take().is_some_and(|m| m.megallitott());
        // a Leállítás utáni saját keresés a leálló munkás helyett újat indíthat
        if leallitott && !self.leallitva {
            KeresOka::Valtozas
        } else {
            KeresOka::Frissites
        }
    }

    pub(super) fn leallit(&mut self) {
        self.leallitva = true;
        if let Some(munkas) = &self.munkas {
            munkas.megallit();
        }
    }
}

fn mutat(app: &AppWindow, kesz: u64, osszes: u64) {
    let sorok: Vec<SharedString> = szinindex_sorok(kesz, osszes)
        .into_iter()
        .map(SharedString::from)
        .collect();
    app.global::<HibasavAllapot>()
        .set_szinindex_sorok(ModelRc::from(Rc::new(VecModel::from(sorok))));
}

/// A PicasaPy `colorIndexNoticeText` magyar szövege a 480 px-es Qt-tördelés soraiban. A Slint
/// `Text`-nek nincs sorköz-beállítása, ezért a sorok külön elemek. A töréspont csak a két szám
/// jegyeinek számától függ (az Open Sans számjegyei egyforma szélesek); a Qt-vel mértük.
pub(super) fn szinindex_sorok(kesz: u64, osszes: u64) -> Vec<String> {
    let mondat = format!(
        "A színkeresés adatai még készülnek: {osszes} fényképből eddig {kesz} van feldolgozva. \
         A még fel nem dolgozott képek most nem jelenhetnek meg a találatok között, de amint a \
         feldolgozás elkészül, a lista magától kiegészül."
    );
    let jegyek = kesz.to_string().len() + osszes.to_string().len();
    let (masodik, harmadik) = match jegyek {
        0..=3 => ("nem dolgozott", "feldolgozás elkészül"),
        4..=6 => ("fel nem dolgozott", "feldolgozás elkészül"),
        7..=10 => ("még fel nem", "a feldolgozás elkészül"),
        11 => ("A még fel", "amint a feldolgozás"),
        _ => ("feldolgozva. A még", "között, de amint"),
    };
    let (elso, tobbi) = kette(&mondat, masodik);
    let (kozep, veg) = kette(&tobbi, harmadik);
    vec![elso, kozep, veg]
}

/// A szöveg a `kezdet`-tel induló résznél kettévágva.
fn kette(szoveg: &str, kezdet: &str) -> (String, String) {
    match szoveg.split_once(&format!(" {kezdet}")) {
        Some((elotte, utana)) => (elotte.to_string(), format!("{kezdet}{utana}")),
        None => (szoveg.to_string(), String::new()),
    }
}
