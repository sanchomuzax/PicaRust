//! A címkelista párbeszéd (a PicasaPy `KeywordsDialog.qml` "Tags" ablaka): a kijelölt képek
//! címkéi, hozzáadás, levétel, lezárás.

use std::cmp::Reverse;
use std::collections::{BTreeMap, HashSet};

use super::{szoveg, Gyorscimkek, Iras};

/// Egy kijelölt kép új címkelistája; az üres lista a kép címkéinek törlése.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KepValtozas {
    /// A kép helye a megnyitáskor átadott kijelölésben.
    pub sor: usize,
    pub cimkek: Vec<String>,
}

/// Egy művelet kiírandó eredménye: a változó képek és a beállítások.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Kimenet {
    pub kepek: Vec<KepValtozas>,
    pub irasok: Vec<Iras>,
}

/// A címkelista párbeszéd állapota.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cimkelista {
    gyorscimkek: Gyorscimkek,
    kepek: Vec<Vec<String>>,
    cimkek: Vec<String>,
    kijelolt: Option<usize>,
    mezo: String,
    irasvedett: bool,
    nyitva: bool,
}

impl Cimkelista {
    pub const CIM: &'static str = "Tags";
    pub const FEJLEC: &'static str = "Tags:";
    pub const MEZO_FELIRAT: &'static str = "Add Tag:";
    pub const HOZZAADAS_FELIRAT: &'static str = "Add";
    pub const ELTAVOLITAS_FELIRAT: &'static str = "Remove";
    pub const KESZ_FELIRAT: &'static str = "Done";
    pub const IRASVEDETT_FIGYELMEZTETES: &'static str =
        "Tags cannot be modified because one or more items are read-only.";

    /// Megnyitás a kijelölt képek címkéivel, kijelölési sorrendben. Azt, hogy van-e a
    /// kijelölésben írásvédett elem, a hívó állapítja meg.
    pub fn megnyit(gyorscimkek: Gyorscimkek, kepek: &[Vec<String>], irasvedett: bool) -> Self {
        let kepek = levagott(kepek);
        Self {
            gyorscimkek,
            cimkek: lista(&kepek),
            kepek,
            kijelolt: None,
            mezo: String::new(),
            irasvedett,
            nyitva: true,
        }
    }

    /// A gyorscímke-állapot a párbeszédben történt hozzáadások után.
    pub fn gyorscimkek(&self) -> &Gyorscimkek {
        &self.gyorscimkek
    }

    /// A kijelölt képek jelenlegi címkéi.
    pub fn kepek(&self) -> &[Vec<String>] {
        &self.kepek
    }

    /// A megjelenített címkelista.
    pub fn cimkek(&self) -> &[String] {
        &self.cimkek
    }

    /// A listában kijelölt sor.
    pub fn kijelolt(&self) -> Option<usize> {
        self.kijelolt
    }

    pub fn mezo(&self) -> &str {
        &self.mezo
    }

    pub fn nyitva(&self) -> bool {
        self.nyitva
    }

    pub fn mezo_engedelyezett(&self) -> bool {
        !self.irasvedett
    }

    pub fn hozzaadas_engedelyezett(&self) -> bool {
        !self.irasvedett && !szoveg::qml_ures(&self.mezo)
    }

    pub fn eltavolitas_engedelyezett(&self) -> bool {
        !self.irasvedett && self.kijelolt.is_some()
    }

    pub fn figyelmeztetes_lathato(&self) -> bool {
        self.nyitva && self.irasvedett
    }

    /// Beírás a mezőbe; írásvédett kijelölésen és bezárt párbeszéden hatástalan.
    pub fn beirva(&self, ertek: &str) -> Self {
        let mut uj = self.clone();
        if self.nyitva && self.mezo_engedelyezett() {
            ertek.clone_into(&mut uj.mezo);
        }
        uj
    }

    /// Egy listasor kijelölése.
    pub fn kijelolve(&self, sor: usize) -> Self {
        let mut uj = self.clone();
        if self.nyitva && sor < self.cimkek.len() {
            uj.kijelolt = Some(sor);
        }
        uj
    }

    /// A hozzáadó gomb.
    pub fn hozzaadas(&self) -> (Self, Kimenet) {
        if self.nyitva && self.hozzaadas_engedelyezett() {
            self.mezo_hozzaadasa()
        } else {
            self.valtozatlan()
        }
    }

    /// Enter a beviteli mezőben: a gomb tiltásától függetlenül lefut, üres szövegnél csak a
    /// mezőt és a kijelölést üríti.
    pub fn enter(&self) -> (Self, Kimenet) {
        if self.nyitva && self.mezo_engedelyezett() {
            self.mezo_hozzaadasa()
        } else {
            self.valtozatlan()
        }
    }

    /// Az eltávolító gomb: a kijelölt címke minden képről lekerül, kis- és nagybetűtől
    /// függetlenül.
    pub fn eltavolitas(&self) -> (Self, Kimenet) {
        let kijelolt = self
            .kijelolt
            .filter(|_| self.nyitva && self.eltavolitas_engedelyezett())
            .and_then(|sor| self.cimkek.get(sor));
        let Some(cimke) = kijelolt else {
            return self.valtozatlan();
        };
        // a PicasaPy a keresett címkét tisztítja, a képeken lévőt nem
        let keresett = szoveg::casefold(&szoveg::tisztitott(cimke));
        let valtozasok = self.modositasok(|cimkek| {
            let marad: Vec<String> = cimkek
                .iter()
                .filter(|meglevo| szoveg::casefold(meglevo) != keresett)
                .cloned()
                .collect();
            (marad.len() != cimkek.len()).then_some(marad)
        });
        self.alkalmazva(Kimenet {
            kepek: valtozasok,
            irasok: Vec::new(),
        })
    }

    /// A lezáró gomb.
    pub fn kesz(&self) -> Self {
        Self {
            nyitva: false,
            ..self.clone()
        }
    }

    /// A képek újraolvasott címkéivel frissít (például sikertelen írás után).
    pub fn frissit(&self, kepek: &[Vec<String>]) -> Self {
        let kepek = levagott(kepek);
        Self {
            cimkek: lista(&kepek),
            kepek,
            kijelolt: None,
            ..self.clone()
        }
    }

    /// A hozzáadás kezelője: a teljes mező egyetlen címke, a vessző szóközzé válik.
    fn mezo_hozzaadasa(&self) -> (Self, Kimenet) {
        // kijelölt kép nélkül a kezelő a mezőt sem üríti
        if self.kepek.is_empty() {
            return self.valtozatlan();
        }
        let cimke = szoveg::tisztitott(&self.mezo);
        let (gyorscimkek, iras) = self.gyorscimkek.hozzaadas_utan(&cimke);
        let hajtott = szoveg::casefold(&cimke);
        let valtozasok = self.modositasok(|cimkek| {
            let nincs_mit = cimke.is_empty()
                || cimkek
                    .iter()
                    .any(|meglevo| szoveg::casefold(meglevo) == hajtott);
            (!nincs_mit).then(|| cimkek.iter().chain([&cimke]).cloned().collect())
        });
        let uj = Self {
            gyorscimkek,
            mezo: String::new(),
            ..self.clone()
        };
        uj.alkalmazva(Kimenet {
            kepek: valtozasok,
            irasok: iras.into_iter().collect(),
        })
    }

    /// Az átalakítás eredménye azokra a képekre, amelyeknek a címkéi változnak.
    fn modositasok(&self, atalakit: impl Fn(&[String]) -> Option<Vec<String>>) -> Vec<KepValtozas> {
        self.kepek
            .iter()
            .enumerate()
            .filter_map(|(sor, cimkek)| atalakit(cimkek).map(|cimkek| KepValtozas { sor, cimkek }))
            .collect()
    }

    /// A változások utáni állapot: a lista újraszámolódik, a kijelölés megszűnik.
    fn alkalmazva(&self, kimenet: Kimenet) -> (Self, Kimenet) {
        let kepek: Vec<Vec<String>> = self
            .kepek
            .iter()
            .enumerate()
            .map(|(sor, cimkek)| {
                let uj = kimenet.kepek.iter().find(|valtozas| valtozas.sor == sor);
                uj.map_or(cimkek, |valtozas| &valtozas.cimkek).clone()
            })
            .collect();
        (self.frissit(&kepek), kimenet)
    }

    fn valtozatlan(&self) -> (Self, Kimenet) {
        (self.clone(), Kimenet::default())
    }
}

fn levagott(kepek: &[Vec<String>]) -> Vec<Vec<String>> {
    kepek
        .iter()
        .map(|cimkek| szoveg::kep_cimkei(cimkek).map(str::to_owned).collect())
        .collect()
}

/// A kijelölés címkéi (`keywordsOfRows`): a képek száma szerint csökkenőn, holtversenyben az
/// ASCII kisbetűsített bájtok fordított sorrendjében. Az ASCII kis- és nagybetűs alakok egy
/// címkének számítanak, az először talált alak látszik.
fn lista(kepek: &[Vec<String>]) -> Vec<String> {
    let mut szamlalo: BTreeMap<String, (&str, usize)> = BTreeMap::new();
    for cimkek in kepek {
        let mut kepen = HashSet::new();
        for cimke in cimkek {
            let kulcs = cimke.to_ascii_lowercase();
            if kepen.insert(kulcs.clone()) {
                szamlalo.entry(kulcs).or_insert((cimke.as_str(), 0)).1 += 1;
            }
        }
    }
    // a térkép kulcs szerint növekvő: a megfordítás és a stabil rendezés adja a sorrendet
    let mut rendezett: Vec<(&str, usize)> = szamlalo.into_values().rev().collect();
    rendezett.sort_by_key(|egyik| Reverse(egyik.1));
    rendezett
        .into_iter()
        .map(|(cimke, _)| cimke.to_owned())
        .collect()
}
