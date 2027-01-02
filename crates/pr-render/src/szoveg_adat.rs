//! A `.picasa.ini` `text=` feliratának adatmodellje (#597, első szelet).
//! Nem látható alapozás: PicasaPy-alak, dekódolt blokkhossz, hibamegőrzés.

pub const VALASZTHATO_BETUTIPUSOK: &[&str] =
    &["Arial", "Liberation Sans", "DejaVu Sans", "Open Sans"];

/// A betűméret-választó 16 értéke a PicasaPy szerint (#2287). Az ini-be írt
/// szám a választott érték 360-ad része, százalék nincs.
pub const VALASZTHATO_BETUMERETEK: [u32; 16] = [
    8, 10, 12, 14, 16, 18, 20, 22, 26, 30, 36, 48, 60, 72, 84, 96,
];

/// Az alapérték a listából: 12.
pub const ALAP_BETUMERET: u32 = 12;

/// A lista értékéből az ini-be írandó szám.
#[must_use]
pub fn tarolt_betumeret(ertek: u32) -> f64 {
    f64::from(ertek) / 360.0
}

/// A tárolt számból a legközelebbi listaérték. A kézzel méretezett felirat
/// nem listaértéket ad, a választó akkor is a legközelebbi értéket mutatja.
#[must_use]
pub fn betumeret_taroltbol(tarolt: f64) -> u32 {
    let nyers = tarolt * 360.0;
    VALASZTHATO_BETUMERETEK
        .into_iter()
        .min_by(|a, b| {
            (f64::from(*a) - nyers)
                .abs()
                .total_cmp(&(f64::from(*b) - nyers).abs())
        })
        .unwrap_or(ALAP_BETUMERET)
}

#[derive(Clone, Debug, PartialEq)]
pub struct SzovegBlokk {
    pub tartalom: String,
    pub betutipus: String,
    pub x: f64,
    pub y: f64,
    pub meret: f64,
    pub forgatas: f64,
    pub kitolto_argb: u32,
    pub korvonal_argb: u32,
    pub korvonal_vastagsag: f64,
    pub suly: u32,
    pub elrendezes: u32,
    pub jelzok: u32,
    pub valtozat: String,
    pub allando_128: f64,
    pub allando_1a: f64,
    pub allando_1b: f64,
    pub atlatszosag: f64,
}

impl SzovegBlokk {
    pub fn uj(tartalom: String, x: f64, y: f64) -> Self {
        Self {
            tartalom,
            betutipus: VALASZTHATO_BETUTIPUSOK[0].to_owned(),
            x,
            y,
            meret: tarolt_betumeret(ALAP_BETUMERET),
            forgatas: 0.0,
            kitolto_argb: 0xffff_ffff,
            korvonal_argb: 0xff00_0000,
            korvonal_vastagsag: 0.0,
            suly: 400,
            elrendezes: 0,
            jelzok: 49_152,
            valtozat: "v1".to_owned(),
            allando_128: 128.0,
            allando_1a: 1.0,
            allando_1b: 1.0,
            atlatszosag: 1.0,
        }
    }

    pub fn felkover(&self) -> bool {
        self.suly >= 700
    }

    pub fn dolt(&self) -> bool {
        self.jelzok & 0x8 != 0
    }

    pub fn alahuzott(&self) -> bool {
        self.jelzok & 0x1 != 0
    }

    pub fn igazitas(&self) -> u32 {
        (self.elrendezes >> 8) & 0xff
    }

    pub fn rajzolt_betutipus(&self) -> &'static str {
        VALASZTHATO_BETUTIPUSOK
            .iter()
            .find(|nev| **nev == self.betutipus)
            .copied()
            .unwrap_or(VALASZTHATO_BETUTIPUSOK[0])
    }

    pub fn atlatszosag_beallitasa(&mut self, ertek: f64) -> bool {
        if !(0.0..=1.0).contains(&ertek) {
            return false;
        }
        self.atlatszosag = ertek;
        true
    }

    pub fn stilus_beallitasa(
        &mut self,
        felkover: bool,
        dolt: bool,
        alahuzott: bool,
        igazitas: u32,
        kitoltes_nelkul: bool,
    ) {
        self.suly = if felkover { 700 } else { 400 };
        self.jelzok =
            (self.jelzok & !0x9) | if alahuzott { 0x1 } else { 0 } | if dolt { 0x8 } else { 0 };
        let mod_ertek = if kitoltes_nelkul {
            1
        } else if self.korvonal_vastagsag == 0.0 {
            0
        } else {
            2
        };
        self.elrendezes = (self.elrendezes & !0xffff) | ((igazitas & 0xff) << 8) | mod_ertek;
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum SzovegErtek {
    Blokkok(Vec<SzovegBlokk>),
    Hibas(String),
}

impl SzovegErtek {
    pub fn ertelmez(ertek: &str) -> Self {
        match ertelmez(ertek) {
            Some(blokkok) => Self::Blokkok(blokkok),
            None => Self::Hibas(ertek.to_owned()),
        }
    }

    pub fn irhato(&self) -> bool {
        matches!(self, Self::Blokkok(_))
    }

    pub fn blokkok_alkalmazasra(
        &self,
        uj: SzovegBlokk,
        kijelolt: Option<usize>,
    ) -> Option<Vec<SzovegBlokk>> {
        let Self::Blokkok(blokkok) = self else {
            return None;
        };
        let mut eredmeny = blokkok.clone();
        match kijelolt {
            Some(index) => *eredmeny.get_mut(index)? = uj,
            None => eredmeny.push(uj),
        }
        Some(eredmeny)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SzovegPiszkozat {
    pub tartalom: String,
    pub kijelolt: Option<usize>,
    pub fuggo_hely: Option<(f64, f64)>,
}

impl SzovegPiszkozat {
    pub fn megnyitas(blokkok: &[SzovegBlokk]) -> Self {
        match blokkok.first() {
            Some(blokk) if !blokk.tartalom.is_empty() => Self {
                tartalom: blokk.tartalom.clone(),
                kijelolt: Some(0),
                fuggo_hely: None,
            },
            _ => Self::default(),
        }
    }

    pub fn ures_hely_kattintas(&mut self, x: f64, y: f64) {
        self.tartalom.clear();
        self.kijelolt = None;
        self.fuggo_hely = Some((x.clamp(0.0, 1.0), y.clamp(0.0, 1.0)));
    }
}

pub fn aktiv_ertelmezese(ertek: Option<&str>) -> bool {
    !matches!(ertek.map(str::trim), Some("" | "0"))
}

fn dekodol(szoveg: &str) -> String {
    szoveg.replace("&#010;", "\n").replace("&#013;", "\r")
}

fn kodol(szoveg: &str) -> String {
    szoveg.replace('\r', "&#013;").replace('\n', "&#010;")
}

pub fn ertelmez(ertek: &str) -> Option<Vec<SzovegBlokk>> {
    picasa_alak(ertek).or_else(|| orokolt_alak(ertek))
}

fn picasa_alak(ertek: &str) -> Option<Vec<SzovegBlokk>> {
    let (darab, mut maradek) = ertek.split_once(';')?;
    let darab: usize = darab.trim().parse().ok()?;
    let mut blokkok = Vec::new();
    for _ in 0..darab {
        let (_blokkhossz, tovabb) = maradek.split_once(';')?;
        let (szoveghossz, tovabb) = tovabb.split_once(';')?;
        let szoveghossz: usize = szoveghossz.trim().parse().ok()?;
        let (tartalom, tovabb) = szoveg_lelepese(tovabb, szoveghossz)?;
        let (betutipus, tovabb) = tovabb.split_once(';')?;
        let (geometria, tovabb) = tovabb.split_once(';')?;
        let (stilus, tovabb) = tovabb.split_once(';')?;
        maradek = tovabb.strip_prefix(';')?;
        let geo: Vec<f64> = geometria
            .split(',')
            .map(|mezo| mezo.trim().parse().ok())
            .collect::<Option<_>>()?;
        let mezok: Vec<&str> = stilus.split(',').collect();
        if geo.len() != 4 || mezok.len() != 10 {
            return None;
        }
        let szam = |index: usize| mezok[index].trim().parse::<f64>().ok();
        let egesz = |index: usize| mezok[index].trim().parse::<u32>().ok();
        blokkok.push(SzovegBlokk {
            tartalom,
            betutipus: betutipus.to_owned(),
            x: geo[0],
            y: geo[1],
            meret: geo[2],
            forgatas: geo[3],
            kitolto_argb: egesz(1)?,
            korvonal_argb: egesz(2)?,
            allando_128: szam(3)?,
            allando_1a: szam(4)?,
            korvonal_vastagsag: szam(5)?,
            allando_1b: szam(6)?,
            suly: egesz(7)?,
            elrendezes: egesz(8)?,
            jelzok: egesz(9)?,
            valtozat: mezok[0].to_owned(),
            atlatszosag: 1.0,
        });
    }
    maradek.is_empty().then_some(blokkok)
}

fn orokolt_alak(ertek: &str) -> Option<Vec<SzovegBlokk>> {
    let mezok: Vec<&str> = ertek.split(';').collect();
    if mezok.len() != 5 {
        return None;
    }
    let x: i64 = mezok[1].trim().parse().ok()?;
    let y: i64 = mezok[2].trim().parse().ok()?;
    let mut blokk = SzovegBlokk::uj(
        mezok[3].to_owned(),
        x as f64 / 10_000.0,
        y as f64 / 10_000.0,
    );
    blokk.betutipus = mezok[4].to_owned();
    Some(vec![blokk])
}

fn szoveg_lelepese(ertek: &str, dekodolt_hossz: usize) -> Option<(String, &str)> {
    let mut hossz = 0_usize;
    let mut index = 0_usize;
    while hossz < dekodolt_hossz {
        if ertek[index..].starts_with("&#010;") || ertek[index..].starts_with("&#013;") {
            hossz += 1;
            index += 6;
        } else {
            let karakter = ertek.get(index..)?.chars().next()?;
            hossz += karakter.len_utf8();
            index += karakter.len_utf8();
        }
    }
    if hossz != dekodolt_hossz || !ertek[index..].starts_with(';') {
        return None;
    }
    Some((dekodol(&ertek[..index]), &ertek[index + 1..]))
}

pub fn sorosit(blokkok: &[SzovegBlokk]) -> String {
    let mut eredmeny = format!("{};", blokkok.len());
    for blokk in blokkok {
        let geometria = format!(
            "{:.6},{:.6},{:.6},{:.6}",
            blokk.x, blokk.y, blokk.meret, blokk.forgatas
        );
        let stilus = format!(
            "{},{},{},{:.6},{:.6},{:.6},{:.6},{},{},{}",
            blokk.valtozat,
            blokk.kitolto_argb,
            blokk.korvonal_argb,
            blokk.allando_128,
            blokk.allando_1a,
            blokk.korvonal_vastagsag,
            blokk.allando_1b,
            blokk.suly,
            blokk.elrendezes,
            blokk.jelzok
        );
        let szoveghossz = blokk.tartalom.len();
        let blokkhossz = szoveghossz.to_string().len()
            + 1
            + szoveghossz
            + 1
            + blokk.betutipus.len()
            + 1
            + geometria.len()
            + 1
            + stilus.len()
            + 1;
        eredmeny.push_str(&format!(
            "{blokkhossz};{szoveghossz};{};{};{geometria};{stilus};;",
            kodol(&blokk.tartalom),
            blokk.betutipus
        ));
    }
    eredmeny
}

#[cfg(test)]
mod tesztek {
    use super::{
        aktiv_ertelmezese, betumeret_taroltbol, ertelmez, sorosit, tarolt_betumeret, SzovegBlokk,
        SzovegErtek, SzovegPiszkozat, ALAP_BETUMERET, VALASZTHATO_BETUMERETEK,
        VALASZTHATO_BETUTIPUSOK,
    };

    const MERT: &str = "1;139;9;Nyaralás;Liberation Sans;0.300000,0.600000,0.033333,0.000000;\
        v1,4294967295,4278190080,128.000000,1.000000,0.000000,1.000000,400,0,49152;;";
    /// Az alapbetűs új blokk sora: a PicasaPy sorosítója ugyanezt adja.
    const UJ_ALAPBETUVEL: &str = "1;129;9;Nyaralás;Arial;0.300000,0.600000,0.033333,0.000000;\
        v1,4294967295,4278190080,128.000000,1.000000,0.000000,1.000000,400,0,49152;;";

    #[test]
    fn a_mert_picasapy_sor_visszairasa_bajtazonos() {
        let blokkok = ertelmez(MERT).unwrap_or_default();
        assert_eq!(blokkok.len(), 1);
        assert_eq!(blokkok[0].tartalom, "Nyaralás");
        assert_eq!(sorosit(&blokkok), MERT);
        assert_eq!(
            sorosit(&[SzovegBlokk::uj("Nyaralás".to_owned(), 0.3, 0.6)]),
            UJ_ALAPBETUVEL
        );
    }

    #[test]
    fn sortoresnel_a_blokkhossz_a_dekodolt_hosszt_hasznalja() {
        let blokk = SzovegBlokk::uj("első; sor\nmásodik".to_owned(), 0.1, 0.2);
        let sor = sorosit(std::slice::from_ref(&blokk));
        assert!(sor.contains("&#010;"), "{sor}");
        let vissza = ertelmez(&sor).unwrap_or_default();
        assert_eq!(vissza[0].tartalom, blokk.tartalom);
        assert!(!sor.starts_with("1;160;"), "{sor}");
        assert_eq!(sorosit(&vissza), sor);
    }

    #[test]
    fn hibas_es_maradekos_ertek_megorzodik_es_nem_irhato_felul() {
        for ertek in [
            "hibas",
            "1;1;1;A;Arial;0,0,0,0;v1,1,2,3,4,5,6,7,8,9;;maradek",
        ] {
            let tarolt = SzovegErtek::ertelmez(ertek);
            assert_eq!(tarolt, SzovegErtek::Hibas(ertek.to_owned()));
            assert!(!tarolt.irhato());
            assert!(tarolt
                .blokkok_alkalmazasra(SzovegBlokk::uj("Új".to_owned(), 0.0, 0.0), None)
                .is_none());
        }
    }

    #[test]
    fn orokolt_alak_es_mas_betutipusnev_megmarad() {
        let blokkok = ertelmez("1;3000;6000;Nyaralás;Arial").unwrap_or_default();
        assert_eq!(blokkok[0].betutipus, "Arial");
        assert_eq!(blokkok[0].rajzolt_betutipus(), "Arial");
        assert!(sorosit(&blokkok).contains(";Arial;"));
        assert_eq!(
            &VALASZTHATO_BETUTIPUSOK[..3],
            ["Arial", "Liberation Sans", "DejaVu Sans"]
        );
        assert_eq!(
            SzovegBlokk::uj("Új".to_owned(), 0.3, 0.6).betutipus,
            "Arial"
        );
    }

    #[test]
    fn megnyitas_kijelol_ures_hely_nem_masol() {
        let blokkok = vec![SzovegBlokk::uj("Nyaralás".to_owned(), 0.3, 0.6)];
        let mut piszkozat = SzovegPiszkozat::megnyitas(&blokkok);
        assert_eq!(piszkozat.kijelolt, Some(0));
        assert_eq!(piszkozat.tartalom, "Nyaralás");
        piszkozat.ures_hely_kattintas(0.7, 0.2);
        assert_eq!(piszkozat.kijelolt, None);
        assert!(piszkozat.tartalom.is_empty());
        assert_eq!(piszkozat.fuggo_hely, Some((0.7, 0.2)));
        assert_eq!(blokkok.len(), 1);
    }

    #[test]
    fn rejtett_regi_blokk_uj_alkalmazasnal_megmarad() {
        assert!(!aktiv_ertelmezese(Some("0")));
        assert!(aktiv_ertelmezese(None));
        let tarolt = SzovegErtek::ertelmez(MERT);
        let blokkok = tarolt
            .blokkok_alkalmazasra(SzovegBlokk::uj("Új".to_owned(), 0.1, 0.1), None)
            .unwrap_or_default();
        assert_eq!(blokkok.len(), 2);
        assert_eq!(blokkok[0].tartalom, "Nyaralás");
    }

    #[test]
    fn atlatszosag_csak_elonezeti_es_stilusbitek_megmaradnak() {
        let mut blokk = SzovegBlokk::uj("A".to_owned(), 0.0, 0.0);
        assert!(blokk.atlatszosag_beallitasa(0.4));
        assert!(!blokk.atlatszosag_beallitasa(1.5));
        assert_eq!(blokk.atlatszosag, 0.4);
        assert!(!sorosit(std::slice::from_ref(&blokk)).contains("0.400000"));
        blokk.jelzok |= 0x4000;
        blokk.elrendezes |= 0x1234_0000;
        blokk.korvonal_vastagsag = 0.5;
        blokk.stilus_beallitasa(true, true, true, 2, false);
        assert!(blokk.felkover() && blokk.dolt() && blokk.alahuzott());
        assert_eq!(blokk.igazitas(), 2);
        assert_eq!(blokk.jelzok & 0x4000, 0x4000);
        assert_eq!(blokk.elrendezes & 0xffff_0000, 0x1234_0000);
    }

    /// A PicasaPy betűméret-próbái (#2287) szerint: a 16 érték, az
    /// alapérték a listában, a tárolt szám az érték 360-ad része, és az
    /// oda-vissza átváltás a lista minden értékére.
    #[test]
    fn a_betumeret_lista_es_az_atvaltas_a_picasapy_szerint() {
        assert_eq!(
            VALASZTHATO_BETUMERETEK,
            [8, 10, 12, 14, 16, 18, 20, 22, 26, 30, 36, 48, 60, 72, 84, 96]
        );
        assert!(VALASZTHATO_BETUMERETEK.contains(&ALAP_BETUMERET));
        assert_eq!(ALAP_BETUMERET, 12);
        for (ertek, tarolt) in [
            (8, 0.022222),
            (12, 0.033333),
            (22, 0.061111),
            (26, 0.072222),
            (36, 0.1),
            (96, 0.266667),
        ] {
            assert!(
                (tarolt_betumeret(ertek) - tarolt).abs() < 0.0000005,
                "{ertek}: {}",
                tarolt_betumeret(ertek)
            );
        }
        for ertek in VALASZTHATO_BETUMERETEK {
            assert_eq!(betumeret_taroltbol(tarolt_betumeret(ertek)), ertek);
        }
        // a három valódi export tárolt értéke listaértéket ad vissza
        for (tarolt, vart) in [(0.033333, 12), (0.061111, 22), (0.072222, 26)] {
            assert_eq!(betumeret_taroltbol(tarolt), vart);
        }
        // a kézzel méretezett érték a legközelebbi listaértéket adja
        assert_eq!(betumeret_taroltbol(0.051884), 18);
        assert_eq!(betumeret_taroltbol(0.112358), 36);
        assert_eq!(
            SzovegBlokk::uj("A".to_owned(), 0.0, 0.0).meret,
            tarolt_betumeret(ALAP_BETUMERET)
        );
    }

    /// A PicasaPy szövegstílus-próbái (#2271) szerint az alap súly 400,
    /// nem félkövér, a félkövér 700, és a megadott körvonalvastagság a
    /// kiírt sorban marad, a nulla nulla marad.
    #[test]
    fn az_alap_suly_nem_felkover_es_a_korvonalvastagsag_megmarad() {
        let mut blokk = SzovegBlokk::uj("proba".to_owned(), 0.5, 0.5);
        assert_eq!(blokk.suly, 400);
        assert!(!blokk.felkover());
        assert_eq!(blokk.korvonal_vastagsag, 0.0);
        // a nyitott mezők alapértéke változatlan
        assert_eq!(blokk.allando_128, 128.0);
        assert_eq!(blokk.allando_1a, 1.0);
        assert_eq!(blokk.allando_1b, 1.0);
        assert_eq!(blokk.elrendezes, 0);
        assert_eq!(blokk.jelzok, 49_152);
        assert_eq!(blokk.valtozat, "v1");
        blokk.stilus_beallitasa(true, false, false, 0, false);
        assert_eq!(blokk.suly, 700);
        assert!(blokk.felkover());
        let vissza = ertelmez(&sorosit(std::slice::from_ref(&blokk))).unwrap_or_default();
        assert_eq!(vissza.len(), 1);
        assert_eq!(vissza[0].suly, 700);
        blokk.stilus_beallitasa(false, false, false, 0, false);
        assert_eq!(blokk.suly, 400);

        // a hely (x, y) szándékosan más, mint a próbált vastagságok, és a mezőt a
        // stílus változatjele utáni ötödik helyen várjuk (#1116)
        let sor = |vastagsag: f64| {
            let mut blokk = SzovegBlokk::uj("proba".to_owned(), 0.1, 0.2);
            blokk.korvonal_vastagsag = vastagsag;
            sorosit(std::slice::from_ref(&blokk))
        };
        for (vastagsag, mezo) in [(0.0, "0.000000"), (0.25, "0.250000"), (0.5, "0.500000")] {
            let sorositott = sor(vastagsag);
            let otodik = sorositott
                .split("v1,")
                .nth(1)
                .and_then(|stilus| stilus.split(',').nth(4));
            assert_eq!(otodik, Some(mezo), "{sorositott}");
        }
        assert_ne!(sor(0.25), sor(0.5));
        for vastagsag in [0.0, 0.25, 0.5, 1.0] {
            let vissza = ertelmez(&sor(vastagsag)).unwrap_or_default();
            assert_eq!(vissza.len(), 1);
            assert_eq!(vissza[0].korvonal_vastagsag, vastagsag);
            assert_eq!(vissza[0].suly, 400);
        }
    }
}
