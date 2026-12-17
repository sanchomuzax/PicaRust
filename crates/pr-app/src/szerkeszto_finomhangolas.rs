//! A Hangolás-látogatás: egy új `finetune2` réteg, egyetlen visszavonási lépés (#551).
//!
//! A PicasaPy `edit_controller_finetune_visit_mixin.py` mása. Az eredeti Picasában a Hangolás fül
//! csúszkái mindig alaphelyzetben indulnak, a kép viszont a láncot mutatja. A látogatás első
//! mentése új `finetune2` réteget fűz a lánc végére (a betöltött réteg mellé) és egy visszavonási
//! lépést tol; a további húzások és a pipetta ugyanazt a réteget írják, lépés nélkül.
//!
//! A látogatás nyitva van, amíg bármi mással nem módosul a lánc: a Visszavonás, az Újra, másik
//! művelet, fülváltás és képváltás kifejezetten lezárja (`finom_latogatas_lezar`).

use super::{muvelet_neve, Elozmeny, Szerkeszto};
use crate::finomhangolas_minta::szin_becsles;

/// A `finetune2` negyedik mezőjének alapértéke: nincs kijelölt semleges szín.
const SEMLEGES_ALAP: &str = "00000000";

/// A négy csúszka értéke.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct FinomErtekek {
    pub(crate) fill: f64,
    pub(crate) highlights: f64,
    pub(crate) shadows: f64,
    pub(crate) temperature: f64,
}

/// A csúszkák közül az, amelyik mozog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FinomMezo {
    Fill,
    Highlights,
    Shadows,
    Temperature,
}

impl FinomMezo {
    /// A mezőhöz tartozó szerkesztési esemény neve a felületről.
    pub(crate) fn muveletbol(muvelet: &str) -> Option<Self> {
        match muvelet {
            "finom-fill" => Some(Self::Fill),
            "finom-highlights" => Some(Self::Highlights),
            "finom-shadows" => Some(Self::Shadows),
            "finom-temperature" => Some(Self::Temperature),
            _ => None,
        }
    }

    /// A csúszka tartománya (PicasaPy: Derítőfény 0..1, Kiemelések és Árnyékok 0..0,48,
    /// Színhőmérséklet -1..1).
    fn tartomany(self) -> (f64, f64) {
        match self {
            Self::Fill => (0.0, 1.0),
            Self::Highlights | Self::Shadows => (0.0, 0.48),
            Self::Temperature => (-1.0, 1.0),
        }
    }
}

impl FinomErtekek {
    fn nulla(self) -> bool {
        self.fill == 0.0 && self.highlights == 0.0 && self.shadows == 0.0 && self.temperature == 0.0
    }

    fn mezo_beallitva(self, mezo: FinomMezo, ertek: f64) -> Self {
        let (also, felso) = mezo.tartomany();
        // a nem véges érték nulla; a `+ 0.0` a negatív nullát is pozitívvá teszi
        let ertek = if ertek.is_finite() {
            ertek.clamp(also, felso) + 0.0
        } else {
            0.0
        };
        match mezo {
            FinomMezo::Fill => Self {
                fill: ertek,
                ..self
            },
            FinomMezo::Highlights => Self {
                highlights: ertek,
                ..self
            },
            FinomMezo::Shadows => Self {
                shadows: ertek,
                ..self
            },
            FinomMezo::Temperature => Self {
                temperature: ertek,
                ..self
            },
        }
    }

    /// A `finetune2` lánctag szövege, a PicasaPy `append_finetune` formátumában.
    fn reteg(self, semleges: &str) -> String {
        format!(
            "finetune2=1,{:.6},{:.6},{:.6},{semleges},{:.6};",
            self.fill, self.highlights, self.shadows, self.temperature
        )
    }
}

/// Egy nyitott látogatás pillanatképe.
#[derive(Clone)]
pub(super) struct FinomLatogatas {
    /// A lánc a látogatás ELŐTT: a látogatás rétege ehhez fűződik.
    alap: String,
    /// Az Újra-verem a látogatás előtt: a csupa nulla látogatás ezt állítja vissza.
    redo_elotte: Vec<Elozmeny>,
    /// A látogatás rétegének értékei.
    ertekek: FinomErtekek,
    /// A látogatás rétegének semleges színe (`ffRRGGBB` vagy az alapérték).
    semleges: String,
}

impl Szerkeszto {
    fn finom_alap(&self) -> &str {
        self.finom_latogatas
            .as_ref()
            .map_or(self.lanc.as_str(), |latogatas| latogatas.alap.as_str())
    }

    fn finom_semleges(&self) -> &str {
        self.finom_latogatas
            .as_ref()
            .map_or(SEMLEGES_ALAP, |latogatas| latogatas.semleges.as_str())
    }

    /// A látogatás ELŐTTI lánc + egy új `finetune2`. Négy nulla érték és semleges szín nélkül nem
    /// kerül réteg a láncba (alaphelyzet).
    fn finom_lanc(&self, ertekek: FinomErtekek, semleges: &str) -> String {
        let alap = self.finom_alap();
        if ertekek.nulla() && semleges == SEMLEGES_ALAP {
            return alap.to_owned();
        }
        let elvalaszto = if alap.is_empty() || alap.ends_with(';') {
            ""
        } else {
            ";"
        };
        format!("{alap}{elvalaszto}{}", ertekek.reteg(semleges))
    }

    /// Húzás közben: csak a megjelenített előnézet változik, a mentett lánc nem.
    pub(crate) fn finom_elonezet(&mut self, mezo: FinomMezo, ertek: f64) -> String {
        if self.finom_megszakitas_elotti.is_none() {
            self.finom_megszakitas_elotti = Some(self.finom_csuszkak);
        }
        self.finom_csuszkak = self.finom_csuszkak.mezo_beallitva(mezo, ertek);
        self.verzio = self.verzio.wrapping_add(1);
        let semleges = self.finom_semleges().to_owned();
        self.finom_lanc(self.finom_csuszkak, &semleges)
    }

    /// Egy csúszka mozgása a felületi esemény nevével (`finom-fill` stb.): `Some(lánc)`, ha az
    /// esemény a Finomhangolás csúszkáé volt, az előnézeti lánccal.
    pub(crate) fn finom_elonezet_muvelettel(
        &mut self,
        muvelet: &str,
        ertek: f64,
    ) -> Option<String> {
        let mezo = FinomMezo::muveletbol(muvelet)?;
        Some(self.finom_elonezet(mezo, ertek))
    }

    /// Egérfelengedéskor: a csúszkák mostani értéke a látogatás rétegébe kerül. `true`, ha a lánc
    /// megváltozott (mentés kell).
    pub(crate) fn finom_veglegesitese(&mut self) -> bool {
        let semleges = self.finom_semleges().to_owned();
        self.finom_rogzit(self.finom_csuszkak, semleges)
    }

    /// Megszakított húzásnál visszaállítja a húzás előtti csúszkaértékeket.
    pub(crate) fn finom_megszakitasa(&mut self) -> bool {
        let Some(elotte) = self.finom_megszakitas_elotti.take() else {
            return false;
        };
        self.finom_csuszkak = elotte;
        self.verzio = self.verzio.wrapping_add(1);
        true
    }

    /// A pipetta és a szín-pálca színe a látogatás rétegébe: a csúszkák értéke megmarad; nyitatlan
    /// látogatásnál a pipetta kezdi a látogatást, csúszka nélküli új réteggel.
    pub(crate) fn finom_semleges_beallitasa(&mut self, rgb: [u8; 3]) -> bool {
        let ertekek = self
            .finom_latogatas
            .as_ref()
            .map_or_else(FinomErtekek::default, |latogatas| latogatas.ertekek);
        let semleges = format!("ff{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2]);
        self.finom_rogzit(ertekek, semleges)
    }

    /// A szín-pálca: a viszonyítási színt a program választja a forrásképből, és ugyanabba a
    /// mezőbe írja, mint a kézi pipetta.
    pub(crate) fn finom_szin_palca(&mut self) -> bool {
        let Some(rgb) = self
            .eredeti
            .as_ref()
            .map(|elonezet| szin_becsles(&elonezet.kep))
        else {
            return false;
        };
        self.finom_semleges_beallitasa(rgb)
    }

    /// A látogatás rétegének semleges színe, ha van (a színminta korongja).
    pub(crate) fn finom_semleges_szin(&self) -> Option<[u8; 3]> {
        let szoveg = self.finom_latogatas.as_ref()?.semleges.as_str();
        if szoveg == SEMLEGES_ALAP {
            return None;
        }
        let szam = u32::from_str_radix(szoveg, 16).ok()?;
        let [_, r, g, b] = szam.to_be_bytes();
        Some([r, g, b])
    }

    /// A csúszkák mostani állása (húzás közben az előnézeti érték).
    pub(crate) fn finom_csuszkak(&self) -> FinomErtekek {
        self.finom_csuszkak
    }

    /// A lánc a látogatás rétege ELŐTT: ennek a képéből mintáz a pipetta.
    pub(crate) fn finom_minta_alap(&self) -> &str {
        self.finom_alap()
    }

    /// A pipetta mintakérésének mostani generációja: csak az ezzel érkező válasz fogadható el.
    pub(crate) fn minta_generacio(&self) -> u64 {
        self.minta_generacio
    }

    /// Új mintakérés: a generáció lép, így a korábbi kattintások késői válaszai érvénytelenek;
    /// az új kérés a lépett számot viszi magával.
    pub(crate) fn minta_kerese(&mut self) -> u64 {
        self.minta_ervenytelenitese();
        self.minta_generacio
    }

    /// Minden lánc-művelet (Undo, Újra, fülváltás, képváltás, új réteg, mentett húzás) érvényteleníti
    /// a függő mintakéréseket, akkor is, ha a lánc ugyanarra az alapra áll vissza.
    pub(super) fn minta_ervenytelenitese(&mut self) {
        self.minta_generacio = self.minta_generacio.wrapping_add(1);
    }

    /// A Hangolás fül elhagyása és minden más lánc-művelet: a következő húzás új réteget kezd, a
    /// csúszkák alaphelyzetbe állnak.
    pub(crate) fn finom_latogatas_lezar(&mut self) {
        self.minta_ervenytelenitese();
        self.finom_latogatas = None;
        self.finom_csuszkak = FinomErtekek::default();
        self.finom_megszakitas_elotti = None;
    }

    /// A látogatás rétegének mentése a láncba; `false`, ha nincs mit.
    fn finom_rogzit(&mut self, ertekek: FinomErtekek, semleges: String) -> bool {
        self.minta_ervenytelenitese();
        self.finom_megszakitas_elotti = None;
        let nulla = ertekek.nulla() && semleges == SEMLEGES_ALAP;
        let Some(latogatas) = self.finom_latogatas.take() else {
            if nulla {
                self.finom_csuszkak = FinomErtekek::default();
                return false;
            }
            let redo_elotte = self.ujra.clone();
            let alap = self.lanc.clone();
            let uj_lanc = self.finom_lanc(ertekek, &semleges);
            self.rogzit(uj_lanc, muvelet_neve("finetune2"));
            self.finom_latogatas = Some(FinomLatogatas {
                alap,
                redo_elotte,
                ertekek,
                semleges,
            });
            self.finom_csuszkak = ertekek;
            return true;
        };
        if nulla {
            // a csupa nulla látogatás nyom nélkül eltűnik: a lánc, az Undo és az Újra a látogatás
            // előtti állapotra áll vissza, a látogatás lezárul
            self.lanc = latogatas.alap;
            self.visszavonas.pop();
            self.ujra = latogatas.redo_elotte;
            self.finom_csuszkak = FinomErtekek::default();
            self.crop_frissitese();
            self.verzio = self.verzio.wrapping_add(1);
            return true;
        }
        self.finom_latogatas = Some(FinomLatogatas {
            ertekek,
            semleges: semleges.clone(),
            ..latogatas
        });
        self.lanc = self.finom_lanc(ertekek, &semleges);
        self.finom_csuszkak = ertekek;
        self.crop_frissitese();
        self.verzio = self.verzio.wrapping_add(1);
        true
    }
}

#[cfg(test)]
#[path = "szerkeszto_finomhangolas_tesztek.rs"]
mod tesztek;
