//! Az importálás panel beállításai, előzményei és dátumformázása (#629).

use std::path::Path;
use std::rc::Rc;
use std::time::SystemTime;

use crate::beallitas_tar::{self, BeallitasIro};
use crate::importalas::{Elnevezes, MasolasUtan, TaroltValasztas};
use crate::mappalista_nezet::{RendszerMappak, TaroltErtek};

pub(crate) const KULCS_AUTO_KIZARAS: &str = "import/autoexclude";
pub(crate) const KULCS_ELOZMENY_FORRASOK: &str = "import/recentsources";
pub(crate) const KULCS_ELOZMENY_CELOK: &str = "import/recentdestinations";
pub(crate) const KULCS_ALAP_CEL: &str = "import/defaultdestination";
pub(crate) const KULCS_ELNEVEZES_MOD: &str = "import/namingmode";
pub(crate) const KULCS_MASOLAS_UTAN: &str = "import/aftercopying";
pub(crate) const KULCS_ATMERETEZES_HATAR: &str = "import/resizeLimit";
pub(crate) const KULCS_MEDIA_SZURO: &str = "import/mediafilter";

const MAX_ELOZMENY_FORRAS: usize = 8;
const MAX_ELOZMENY_CEL: usize = 5;

/// A PicasaPy `importsource.ATMERETEZES_OPCIOK` képpontértékei.
pub(crate) const ATMERETEZES_OPCIOK: [u32; 5] = [0, 2048, 1600, 1024, 800];

/// A fájltípus-szűrő három fokozata a PicasaPy szerint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MediaSzuro {
    KepekEsFilmek,
    Kepek,
    Osszes,
}

impl MediaSzuro {
    pub(crate) fn indexbol(index: i32) -> Self {
        match index {
            1 => Self::Kepek,
            2 => Self::Osszes,
            _ => Self::KepekEsFilmek,
        }
    }

    pub(crate) fn indexre(self) -> i32 {
        match self {
            Self::KepekEsFilmek => 0,
            Self::Kepek => 1,
            Self::Osszes => 2,
        }
    }

    pub(crate) fn kulcs(self) -> &'static str {
        match self {
            Self::KepekEsFilmek => "pictures_and_movies",
            Self::Kepek => "pictures",
            Self::Osszes => "all",
        }
    }

    pub(crate) fn azonosito(ertek: Option<&str>) -> Self {
        match ertek.map(str::trim) {
            Some("pictures") => Self::Kepek,
            Some("all") => Self::Osszes,
            _ => Self::KepekEsFilmek,
        }
    }
}

/// A tartós tárból beolvasott importbeállítások.
#[derive(Debug, Clone)]
pub(crate) struct ImportBeallitasok {
    pub(crate) auto_kizaras: bool,
    pub(crate) elozmeny_forrasok: Vec<String>,
    pub(crate) elozmeny_celok: Vec<String>,
    pub(crate) alap_cel: String,
    pub(crate) elnevezes: Elnevezes,
    pub(crate) masolas_utan: MasolasUtan,
    pub(crate) atmeretezes_hatar: u32,
    pub(crate) szuro: MediaSzuro,
}

impl Default for ImportBeallitasok {
    fn default() -> Self {
        Self {
            auto_kizaras: true,
            elozmeny_forrasok: Vec::new(),
            elozmeny_celok: Vec::new(),
            alap_cel: String::new(),
            elnevezes: Elnevezes::default(),
            masolas_utan: MasolasUtan::default(),
            atmeretezes_hatar: 0,
            szuro: MediaSzuro::KepekEsFilmek,
        }
    }
}

impl ImportBeallitasok {
    /// Beolvassa a tárolt importbeállításokat; háttérszálon hívandó.
    pub(crate) fn beolvas(gyorstar: &Path, rendszermappak: &RendszerMappak) -> Self {
        let logikai = |kulcs: &str, alap: bool| -> bool {
            match beallitas_tar::ertek(gyorstar, kulcs).as_deref() {
                Some("true" | "1") => true,
                Some("false" | "0") => false,
                _ => alap,
            }
        };
        let mod_ertek = beallitas_tar::ertek(gyorstar, KULCS_ELNEVEZES_MOD);
        let utan_ertek = beallitas_tar::ertek(gyorstar, KULCS_MASOLAS_UTAN);
        let valasztas = TaroltValasztas::beolvas(mod_ertek.as_deref(), utan_ertek.as_deref());

        let alap_cel = match beallitas_tar::ertek(gyorstar, KULCS_ALAP_CEL) {
            Some(ertek) => ertek,
            None => rendszermappak.mypics.clone().unwrap_or_default(),
        };

        let mut elozmeny_forrasok = beallitas_tar::ertek(gyorstar, KULCS_ELOZMENY_FORRASOK)
            .map(|s| lista_dekodol(&s))
            .unwrap_or_default();
        elozmeny_forrasok.truncate(MAX_ELOZMENY_FORRAS);

        let mut elozmeny_celok = beallitas_tar::ertek(gyorstar, KULCS_ELOZMENY_CELOK)
            .map(|s| lista_dekodol(&s))
            .unwrap_or_default();
        elozmeny_celok.truncate(MAX_ELOZMENY_CEL);

        let atmeretezes_hatar = beallitas_tar::ertek(gyorstar, KULCS_ATMERETEZES_HATAR)
            .and_then(|s| s.parse::<u32>().ok())
            .filter(|hatar| ATMERETEZES_OPCIOK.contains(hatar))
            .unwrap_or(0);

        let szuro = MediaSzuro::azonosito(
            beallitas_tar::ertek(gyorstar, KULCS_MEDIA_SZURO).as_deref(),
        );

        Self {
            auto_kizaras: logikai(KULCS_AUTO_KIZARAS, true),
            elozmeny_forrasok,
            elozmeny_celok,
            alap_cel,
            elnevezes: valasztas.elnevezes,
            masolas_utan: valasztas.masolas_utan,
            atmeretezes_hatar,
            szuro,
        }
    }

    pub(crate) fn meret_index(&self) -> i32 {
        ATMERETEZES_OPCIOK
            .iter()
            .position(|&hatar| hatar == self.atmeretezes_hatar)
            .unwrap_or(0) as i32
    }

    pub(crate) fn cel_lista(&self) -> Vec<String> {
        let mut lista = self.elozmeny_celok.clone();
        if !self.alap_cel.is_empty() && !lista.iter().any(|elem| elem == &self.alap_cel) {
            lista.push(self.alap_cel.clone());
        }
        lista
    }

    pub(crate) fn jegyez_forrast(&mut self, utvonal: &str, iro: Option<&Rc<BeallitasIro>>) {
        if utvonal.is_empty() {
            return;
        }
        mru_beilleszt(&mut self.elozmeny_forrasok, utvonal, MAX_ELOZMENY_FORRAS);
        if let Some(iro) = iro {
            iro.ment(vec![(
                KULCS_ELOZMENY_FORRASOK,
                TaroltErtek::Szoveg(lista_kodol(&self.elozmeny_forrasok)),
            )]);
        }
    }

    pub(crate) fn jegyez_celt(&mut self, utvonal: &str, iro: Option<&Rc<BeallitasIro>>) {
        if utvonal.is_empty() {
            return;
        }
        mru_beilleszt(&mut self.elozmeny_celok, utvonal, MAX_ELOZMENY_CEL);
        if let Some(iro) = iro {
            iro.ment(vec![(
                KULCS_ELOZMENY_CELOK,
                TaroltErtek::Szoveg(lista_kodol(&self.elozmeny_celok)),
            )]);
        }
    }

    pub(crate) fn ment_valasztasokat(
        &mut self,
        elnevezes: Elnevezes,
        masolas_utan: MasolasUtan,
        iro: Option<&Rc<BeallitasIro>>,
    ) {
        self.elnevezes = elnevezes;
        self.masolas_utan = masolas_utan;
        if let Some(iro) = iro {
            iro.ment(vec![
                (
                    KULCS_ELNEVEZES_MOD,
                    TaroltErtek::Szoveg(elnevezes.azonosito().to_owned()),
                ),
                (
                    KULCS_MASOLAS_UTAN,
                    TaroltErtek::Szoveg(masolas_utan.azonosito().to_owned()),
                ),
            ]);
        }
    }
}

fn mru_beilleszt(lista: &mut Vec<String>, uj: &str, korlat: usize) {
    lista.retain(|elem| elem != uj);
    lista.insert(0, uj.to_owned());
    lista.truncate(korlat);
}

/// Egysoros INI-tároláshoz veszteségmentesen kódol egy szöveglistát.
pub(crate) fn lista_kodol(elemek: &[String]) -> String {
    elemek
        .iter()
        .map(|s| s.replace('%', "%25").replace('|', "%7C"))
        .collect::<Vec<_>>()
        .join("|")
}

/// Visszaalakítja a `lista_kodol` által mentett listát.
pub(crate) fn lista_dekodol(szoveg: &str) -> Vec<String> {
    if szoveg.is_empty() {
        return Vec::new();
    }
    szoveg
        .split('|')
        .filter(|darab| !darab.is_empty())
        .map(|darab| darab.replace("%7C", "|").replace("%25", "%"))
        .collect()
}

/// A mai helyi dátum `ÉÉÉÉ-HH-NN` alakban.
pub(crate) fn mai_datum_szoveg(helyi_eltolas_mp: i64) -> String {
    if let Some(datum) = crate::idorend_kartyak::helyi_most(SystemTime::now(), helyi_eltolas_mp) {
        format!("{:04}-{:02}-{:02}", datum.ev(), datum.ho(), datum.nap())
    } else {
        "1970-01-01".to_owned()
    }
}

/// A sebesség olvasható formázása a PicasaPy `formatSpeed` szerint.
pub(crate) fn format_sebesseg(bajt_per_mp: f64) -> String {
    if bajt_per_mp >= 1024.0 * 1024.0 {
        format!("{:.1} MB", bajt_per_mp / (1024.0 * 1024.0))
    } else if bajt_per_mp >= 1024.0 {
        format!("{} KB", (bajt_per_mp / 1024.0).round() as u64)
    } else {
        format!("{} bájt", bajt_per_mp.round() as u64)
    }
}
