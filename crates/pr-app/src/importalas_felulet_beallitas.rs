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

/// Üres vagy hiányzó importálási célnál a képek mappája, annak híján a saját mappa.
pub(crate) fn alapertelmezett_cel(tarolt: Option<&str>, rendszermappak: &RendszerMappak) -> String {
    tarolt
        .filter(|ertek| !ertek.is_empty())
        .map(str::to_owned)
        .or_else(|| rendszermappak.mypics.clone())
        .or_else(|| beallitas_tar::sajat_mappa().map(|ut| ut.to_string_lossy().into_owned()))
        .unwrap_or_default()
}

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
        let alap_cel = alapertelmezett_cel(
            beallitas_tar::ertek(gyorstar, KULCS_ALAP_CEL).as_deref(),
            rendszermappak,
        );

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

    /// A listák egy sorban tárolódnak: az elemben álló elválasztójel és százalékjel sértetlenül
    /// jön vissza, az üres szöveg üres lista.
    #[test]
    fn a_lista_kodolasa_az_elvalasztot_es_a_szazalekjelet_is_megorzi() {
        let elemek = vec![
            "sima/mappa".to_owned(),
            "fura|nev".to_owned(),
            "50%-os".to_owned(),
            "mar%7Ckodolt".to_owned(),
            "%25|%".to_owned(),
        ];

        let kodolt = lista_kodol(&elemek);

        assert_eq!(kodolt.matches('|').count(), elemek.len() - 1, "{kodolt}");
        assert_eq!(lista_dekodol(&kodolt), elemek);
        assert!(lista_dekodol("").is_empty());
        assert_eq!(lista_kodol(&[]), "");
    }

    fn utak(elotag: &str, darab: usize) -> Vec<String> {
        (0..darab)
            .map(|sorszam| format!("{elotag}{sorszam}"))
            .collect()
    }

    /// A korábbi forrásokból nyolc, a korábbi célokból öt marad meg, a legutóbbi elöl; a már
    /// szereplő útvonal nem kettőződik, hanem előre kerül.
    #[test]
    fn a_korabbi_forrasokbol_nyolc_a_celokbol_ot_marad_a_legutobbi_elol() {
        let mut beallitas = ImportBeallitasok::default();
        for ut in utak("forras", 10) {
            beallitas.jegyez_forrast(&ut, None);
        }
        for ut in utak("cel", 7) {
            beallitas.jegyez_celt(&ut, None);
        }
        let forditva = |elotag: &str, tol: usize, ig: usize| -> Vec<String> {
            (tol..ig)
                .rev()
                .map(|sorszam| format!("{elotag}{sorszam}"))
                .collect()
        };
        assert_eq!(beallitas.elozmeny_forrasok, forditva("forras", 2, 10));
        assert_eq!(beallitas.elozmeny_celok, forditva("cel", 2, 7));

        beallitas.jegyez_forrast("forras5", None);
        beallitas.jegyez_forrast("", None);
        assert_eq!(beallitas.elozmeny_forrasok.len(), 8);
        assert_eq!(beallitas.elozmeny_forrasok[0], "forras5");
        assert_eq!(
            beallitas
                .elozmeny_forrasok
                .iter()
                .filter(|ut| *ut == "forras5")
                .count(),
            1
        );
    }

    /// A túl hosszan tárolt lista beolvasáskor is a korlátra rövidül.
    #[test]
    fn a_tul_hosszu_tarolt_lista_beolvasaskor_a_korlatra_rovidul() -> Result<(), String> {
        let gyorstar = Gyorstar::uj("hosszu-lista")?;
        beallitas_tar::kiir(
            &gyorstar.0,
            &[
                (
                    KULCS_ELOZMENY_FORRASOK,
                    TaroltErtek::Szoveg(lista_kodol(&utak("forras", 12))),
                ),
                (
                    KULCS_ELOZMENY_CELOK,
                    TaroltErtek::Szoveg(lista_kodol(&utak("cel", 12))),
                ),
            ],
        )?;

        let beallitas = ImportBeallitasok::beolvas(&gyorstar.0, &kepek_mappaval(Some("kepek")));

        assert_eq!(beallitas.elozmeny_forrasok, utak("forras", 8));
        assert_eq!(beallitas.elozmeny_celok, utak("cel", 5));
        Ok(())
    }

    /// Amit a panel a háttéríróval elment, azt a következő megnyitás ugyanúgy olvassa vissza: a
    /// korábbi forrást és célt (elválasztó- és százalékjellel a nevében is), az elnevezést, a
    /// másolás utáni módot, a kizárást és a méretkorlátot.
    #[test]
    fn a_mentett_beallitasok_ugyanugy_olvashatok_vissza() -> Result<(), String> {
        let gyorstar = Gyorstar::uj("mentes-visszaolvasas")?;
        let cel = gyorstar.0.join("cel mappa 100%");
        std::fs::create_dir_all(&cel).map_err(|e| e.to_string())?;
        let cel = cel.to_string_lossy().into_owned();
        let iro = Rc::new(BeallitasIro::indit(gyorstar.0.clone()));

        let mut beallitas = ImportBeallitasok::default();
        beallitas.jegyez_forrast("kartya/DCIM 100%", Some(&iro));
        beallitas.jegyez_forrast("masik|forras", Some(&iro));
        beallitas.jegyez_celt(&cel, Some(&iro));
        beallitas.ment_valasztasokat(Elnevezes::Datum, MasolasUtan::MasoltTorlese, Some(&iro));
        iro.ment(vec![
            (KULCS_AUTO_KIZARAS, TaroltErtek::Logikai(false)),
            (
                KULCS_ATMERETEZES_HATAR,
                TaroltErtek::Szoveg("1600".to_owned()),
            ),
        ]);
        iro.kivar();

        let olvasott = ImportBeallitasok::beolvas(&gyorstar.0, &kepek_mappaval(Some("kepek")));

        assert_eq!(
            olvasott.elozmeny_forrasok,
            ["masik|forras", "kartya/DCIM 100%"]
        );
        assert_eq!(olvasott.elozmeny_celok, std::slice::from_ref(&cel));
        assert!(olvasott.hianyzo_celok.is_empty());
        assert_eq!(olvasott.cel_lista(), [cel, "kepek".to_owned()]);
        assert_eq!(olvasott.elnevezes, Elnevezes::Datum);
        assert_eq!(olvasott.masolas_utan, MasolasUtan::MasoltTorlese);
        assert!(!olvasott.auto_kizaras);
        assert_eq!(olvasott.atmeretezes_hatar, 1600);
        assert_eq!(olvasott.meret_index(), 2);
        Ok(())
    }

    /// A tárolt "minden törlése" magától nem tér vissza: helyette a másoltak törlése áll be. Az
    /// ismeretlen elnevezés és a nem felkínált méretkorlát az alapállásra esik.
    #[test]
    fn a_minden_torlese_nem_ter_vissza_a_hibas_ertek_alapra_esik() -> Result<(), String> {
        let gyorstar = Gyorstar::uj("visszalepes")?;
        beallitas_tar::kiir(
            &gyorstar.0,
            &[
                (
                    KULCS_MASOLAS_UTAN,
                    TaroltErtek::Szoveg(MasolasUtan::MindTorlese.azonosito().to_owned()),
                ),
                (
                    KULCS_ELNEVEZES_MOD,
                    TaroltErtek::Szoveg("nincs-ilyen-mod".to_owned()),
                ),
                (
                    KULCS_ATMERETEZES_HATAR,
                    TaroltErtek::Szoveg("1234".to_owned()),
                ),
            ],
        )?;

        let beallitas = ImportBeallitasok::beolvas(&gyorstar.0, &kepek_mappaval(Some("kepek")));

        assert_eq!(beallitas.masolas_utan, MasolasUtan::MasoltTorlese);
        assert_eq!(beallitas.elnevezes, Elnevezes::default());
        assert_eq!(beallitas.atmeretezes_hatar, 0);
        assert_eq!(beallitas.meret_index(), 0);

        beallitas_tar::kiir(
            &gyorstar.0,
            &[(
                KULCS_ATMERETEZES_HATAR,
                TaroltErtek::Szoveg("nem-szam".to_owned()),
            )],
        )?;
        let beallitas = ImportBeallitasok::beolvas(&gyorstar.0, &kepek_mappaval(Some("kepek")));
        assert_eq!(beallitas.atmeretezes_hatar, 0);
        Ok(())
    }
}
