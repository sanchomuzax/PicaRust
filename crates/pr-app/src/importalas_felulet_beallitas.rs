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

const MAX_ELOZMENY_FORRAS: usize = 8;
const MAX_ELOZMENY_CEL: usize = 5;

/// A PicasaPy `importsource.ATMERETEZES_OPCIOK` képpontértékei.
pub(crate) const ATMERETEZES_OPCIOK: [u32; 5] = [0, 2048, 1600, 1024, 800];

/// A fájltípus-szűrő három fokozata a PicasaPy szerint. Nem tárolt beállítás: a PicasaPy
/// `mediaFilter` értéke is csak a futás idejére él.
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
}

/// A tartós tárból beolvasott importbeállítások.
#[derive(Debug, Clone)]
pub(crate) struct ImportBeallitasok {
    pub(crate) auto_kizaras: bool,
    pub(crate) elozmeny_forrasok: Vec<String>,
    pub(crate) elozmeny_celok: Vec<String>,
    /// A korábbi célok közül azok, amelyek a beolvasáskor nem léteztek: a listából kimaradnak, a
    /// tárolt előzményben megmaradnak (PicasaPy `recentDestinations`).
    pub(crate) hianyzo_celok: Vec<String>,
    pub(crate) alap_cel: String,
    pub(crate) elnevezes: Elnevezes,
    pub(crate) masolas_utan: MasolasUtan,
    pub(crate) atmeretezes_hatar: u32,
}

impl Default for ImportBeallitasok {
    fn default() -> Self {
        Self {
            auto_kizaras: true,
            elozmeny_forrasok: Vec::new(),
            elozmeny_celok: Vec::new(),
            hianyzo_celok: Vec::new(),
            alap_cel: String::new(),
            elnevezes: Elnevezes::default(),
            masolas_utan: MasolasUtan::default(),
            atmeretezes_hatar: 0,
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

        // Üres vagy hiányzó tárolt értéknél a képek mappája, annak híján a saját mappa (PicasaPy
        // `defaultDestination`).
        let alap_cel = beallitas_tar::ertek(gyorstar, KULCS_ALAP_CEL)
            .filter(|tarolt| !tarolt.is_empty())
            .or_else(|| rendszermappak.mypics.clone())
            .or_else(|| {
                beallitas_tar::sajat_mappa().map(|ut| ut.to_string_lossy().into_owned())
            })
            .unwrap_or_default();

        let mut elozmeny_forrasok = beallitas_tar::ertek(gyorstar, KULCS_ELOZMENY_FORRASOK)
            .map(|s| lista_dekodol(&s))
            .unwrap_or_default();
        elozmeny_forrasok.truncate(MAX_ELOZMENY_FORRAS);

        let mut elozmeny_celok = beallitas_tar::ertek(gyorstar, KULCS_ELOZMENY_CELOK)
            .map(|s| lista_dekodol(&s))
            .unwrap_or_default();
        elozmeny_celok.truncate(MAX_ELOZMENY_CEL);
        let hianyzo_celok = elozmeny_celok
            .iter()
            .filter(|cel| !Path::new(cel).is_dir())
            .cloned()
            .collect();

        let atmeretezes_hatar = beallitas_tar::ertek(gyorstar, KULCS_ATMERETEZES_HATAR)
            .and_then(|s| s.parse::<u32>().ok())
            .filter(|hatar| ATMERETEZES_OPCIOK.contains(hatar))
            .unwrap_or(0);

        Self {
            auto_kizaras: logikai(KULCS_AUTO_KIZARAS, true),
            elozmeny_forrasok,
            elozmeny_celok,
            hianyzo_celok,
            alap_cel,
            elnevezes: valasztas.elnevezes,
            masolas_utan: valasztas.masolas_utan,
            atmeretezes_hatar,
        }
    }

    pub(crate) fn meret_index(&self) -> i32 {
        ATMERETEZES_OPCIOK
            .iter()
            .position(|&hatar| hatar == self.atmeretezes_hatar)
            .unwrap_or(0) as i32
    }

    /// A felkínált célok: a még létező korábbi célmappák, a végén az alapértelmezett hely.
    pub(crate) fn cel_lista(&self) -> Vec<String> {
        let mut lista: Vec<String> = self
            .elozmeny_celok
            .iter()
            .filter(|cel| !self.hianyzo_celok.contains(cel))
            .cloned()
            .collect();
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
        // az importálás a célt létrehozza, a most használt cél tehát újra felkínálható
        self.hianyzo_celok.retain(|cel| cel != utvonal);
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

#[cfg(test)]
mod tesztek {
    use std::path::PathBuf;

    use super::*;

    struct Gyorstar(PathBuf);

    impl Gyorstar {
        fn uj(nev: &str) -> Result<Self, String> {
            let ut = std::env::temp_dir().join(format!(
                "picarust-import-beallitas-{nev}-{}",
                std::process::id()
            ));
            std::fs::create_dir_all(&ut).map_err(|e| e.to_string())?;
            Ok(Self(ut))
        }
    }

    impl Drop for Gyorstar {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn kepek_mappaval(mypics: Option<&str>) -> RendszerMappak {
        RendszerMappak {
            mypics: mypics.map(str::to_owned),
            ..RendszerMappak::default()
        }
    }

    /// Az üresen tárolt alapértelmezett cél ugyanúgy a képek mappájára esik vissza, mint a
    /// hiányzó (PicasaPy `defaultDestination`).
    #[test]
    fn az_uresen_tarolt_alap_cel_a_kepek_mappajara_esik_vissza() -> Result<(), String> {
        let gyorstar = Gyorstar::uj("ures-cel")?;
        beallitas_tar::kiir(
            &gyorstar.0,
            &[(KULCS_ALAP_CEL, TaroltErtek::Szoveg(String::new()))],
        )?;

        let beallitas = ImportBeallitasok::beolvas(&gyorstar.0, &kepek_mappaval(Some("kepek")));

        assert_eq!(beallitas.alap_cel, "kepek");
        Ok(())
    }

    /// Képek mappa nélkül a saját mappa az alapértelmezett cél, nem az üres szöveg.
    #[test]
    fn kepek_mappa_nelkul_az_alap_cel_a_sajat_mappa() -> Result<(), String> {
        let gyorstar = Gyorstar::uj("nincs-kepek")?;
        let sajat = std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .map(|ut| PathBuf::from(ut).to_string_lossy().into_owned())
            .ok_or("a próbagépen nincs saját mappa")?;

        let beallitas = ImportBeallitasok::beolvas(&gyorstar.0, &kepek_mappaval(None));

        assert_eq!(beallitas.alap_cel, sajat);
        Ok(())
    }

    /// A tárolt, nem üres cél változatlanul érvényes.
    #[test]
    fn a_tarolt_alap_cel_ervenyes() -> Result<(), String> {
        let gyorstar = Gyorstar::uj("tarolt-cel")?;
        beallitas_tar::kiir(
            &gyorstar.0,
            &[(KULCS_ALAP_CEL, TaroltErtek::Szoveg("sajat-cel".to_owned()))],
        )?;

        let beallitas = ImportBeallitasok::beolvas(&gyorstar.0, &kepek_mappaval(Some("kepek")));

        assert_eq!(beallitas.alap_cel, "sajat-cel");
        Ok(())
    }
}
