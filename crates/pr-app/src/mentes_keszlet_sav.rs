//! A kiadás-panel mentés-módjának sávja és a készlet törlésének megerősítése (#310,
//! `docs/specs/biztonsagi-mentes.md` 10., 10.2 és 15.3).

use super::{szovegek, Keszlet, Mentestipus, Nyelv, Szoveg};

/// A lemezkép mérete CD/DVD típusú készletnél.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Lemezfajta {
    Cd,
    Dvd,
}

/// Mit indít a sáv „mehet” gombja.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Futtatas {
    /// Másolás a készlet célmappájába.
    Mappa,
    /// Lemezképek írása.
    Lemezkep(Lemezfajta),
}

/// A sáv bemenete: a készletek, a választás, a mappalista számai és a futás.
#[derive(Clone, Copy, Debug)]
pub struct MentesSav<'a> {
    pub keszletek: &'a [Keszlet],
    /// A kiválasztott készlet azonosítója.
    pub kivalasztott: Option<i64>,
    /// Hány mappában van még el nem mentett fájl.
    pub mentetlen_mappak: usize,
    pub pipalt_mappak: usize,
    pub fut: bool,
    pub lemezfajta: Lemezfajta,
}

impl MentesSav<'_> {
    fn valasztott(&self) -> Option<&Keszlet> {
        let azonosito = self.kivalasztott?;
        self.keszletek.iter().find(|k| k.azonosito == azonosito)
    }

    /// A spec 15.3 1. és 4. pontja a kiválasztott készlet nem üres nevét nézi.
    fn van_keszletnev(&self) -> bool {
        self.valasztott().is_some_and(|k| !k.nev.is_empty())
    }

    pub fn fejlec(&self) -> Szoveg {
        if self.van_keszletnev() {
            szovegek::SAV_CIM_KIVALASZTVA
        } else {
            szovegek::SAV_CIM_URES
        }
    }

    pub fn mehet_felirat(&self) -> Szoveg {
        if self.van_keszletnev() {
            szovegek::SAV_MEHET_KIVALASZTVA
        } else {
            szovegek::SAV_MEHET_URES
        }
    }

    pub fn mehet_engedelyezett(&self) -> bool {
        self.pipalt_mappak > 0 && !self.fut
    }

    pub fn szerkesztes_engedelyezett(&self) -> bool {
        self.valasztott().is_some()
    }

    /// Az egyetlen készlet nem törölhető (spec 15.3 2. pont).
    pub fn torles_latszik(&self) -> bool {
        self.keszletek.len() > 1
    }

    pub fn torles_engedelyezett(&self) -> bool {
        self.valasztott().is_some()
    }

    /// A spec 15.3 3. pontja.
    pub fn keszletvalaszto_latszik(&self) -> bool {
        !self.keszletek.is_empty()
    }

    pub fn kimenet_latszik(&self) -> bool {
        !self.fut
            && self
                .valasztott()
                .is_some_and(|k| k.tipus == Mentestipus::CdDvd)
    }

    pub fn visszaallitas_latszik(&self) -> bool {
        !self.fut
    }

    pub fn megszakitas_latszik(&self) -> bool {
        self.fut
    }

    pub fn mindet_engedelyezett(&self) -> bool {
        self.mentetlen_mappak > 0
    }

    pub fn egyiket_sem_engedelyezett(&self) -> bool {
        self.pipalt_mappak > 0
    }

    /// A „mehet” gomb hatása; tiltott gombnál vagy választás nélkül semmi.
    pub fn futtatas(&self) -> Option<Futtatas> {
        if !self.mehet_engedelyezett() {
            return None;
        }
        self.valasztott().map(|k| match k.tipus {
            Mentestipus::CdDvd => Futtatas::Lemezkep(self.lemezfajta),
            Mentestipus::Lemez => Futtatas::Mappa,
        })
    }

    /// A „Készlet törlése” gomb kérdése; rejtett vagy tiltott gombnál nincs.
    pub fn torles_megerosites(&self) -> Option<TorlesMegerosites> {
        if !self.torles_latszik() {
            return None;
        }
        self.valasztott().map(|k| TorlesMegerosites {
            azonosito: k.azonosito,
            nev: k.nev.clone(),
        })
    }
}

/// A megerősítő kérdés három válasza.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Valasz {
    Igen,
    Nem,
    Megse,
}

/// A készlet törlésének megerősítő párbeszéde.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TorlesMegerosites {
    azonosito: i64,
    nev: String,
}

impl TorlesMegerosites {
    pub fn cim(&self) -> Szoveg {
        szovegek::TORLES_CIM
    }

    pub fn uzenet(&self, nyelv: Nyelv) -> String {
        szovegek::TORLES_UZENET
            .nyelven(nyelv)
            .replace("%1", &self.nev)
    }

    /// A gombok a megjelenés sorrendjében.
    pub fn gombok(&self) -> [Szoveg; 3] {
        [szovegek::IGEN, szovegek::NEM, szovegek::MEGSE]
    }

    /// A „Ne kérdezze meg újra” jelölő látszik, de ennél a kérdésnél nincs hatása.
    pub fn jelolo(&self) -> Szoveg {
        szovegek::NE_KERDEZZE
    }

    /// A törlendő készlet azonosítója, ha a válasz törlést kér.
    pub fn valaszol(&self, valasz: Valasz) -> Option<i64> {
        (valasz == Valasz::Igen).then_some(self.azonosito)
    }
}
