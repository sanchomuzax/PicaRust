//! A keresősáv csillagos, arcos és videós szűrőgombjának felülettől független modellje (#268).
//!
//! A mérce az eredeti Picasa (`docs/specs/picasa-kereses-modok.md` 3. pont: a `searchcontainer/*`
//! szűrőkapcsolók). Az átmenetek a futtatott PicasaPy-n mértek (`app/controller_filter_mixin.py`,
//! `app/search_button_filter.py`, `app/search_controller.py`, a gombok kapcsoló-szabálya a
//! `ToolbarFilterControls.qml`-ben); a mért táblát a `tests/szurogombok_meres.py` állítja elő. Egy
//! ponton a modell eltér a PicasaPy-tól: a névjegy nélküli mappa arcai is számítanak.
//!
//! A modell nem olvas lemezt és adatbázist: a képek jellemzőit, a könyvtár rácssorrendjét és a
//! keresés találatait a hívó adja. A rács általános nézetszűrői (rejtett képek, csak a nagy
//! képek, kikapcsolt fájltípusok) nem tartoznak ide.

use pr_scan::fajltipusok::Fajta;

/// A keresősáv egy kapcsolható szűrőgombja. Egyszerre legfeljebb egy aktív.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gomb {
    /// Csillagozott képek (`searchcontainer/starsearch`).
    Csillag,
    /// Arcos képek (`searchcontainer/facesearch`).
    Arc,
    /// Videók (`searchcontainer/moviesearch`).
    Video,
    /// Helyadattal rendelkező képek (`searchcontainer/geotagsearch`).
    Helyadat,
    /// Olyan képek, amelyeknek a Picasa-gyorskulcsa többször szerepel.
    Masodpeldany,
}

/// Egy kép bejelölt arcai a mappa `.picasa.ini` `faces=` sora alapján.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ArcAdat {
    /// A névvel azonosított arcok száma.
    pub megnevezett: usize,
    /// A név nélküli arcok száma: `ffffffffffffffff` vagy ismeretlen azonosító.
    pub megnevezetlen: usize,
}

impl ArcAdat {
    /// Az arcok száma, ahogy az arcgomb látja: minden bejelölt arc számít, a megnevezetlen is,
    /// akkor is, ha a mappához nincs feloldott névjegy.
    ///
    /// A PicasaPy itt eltér: az `index/people.py` `FaceDataCollector` a névjegy nélküli mappa
    /// összes arcát kihagyja. Ezt a modell nem veszi át.
    pub fn latott(&self) -> usize {
        self.megnevezett + self.megnevezetlen
    }
}

/// Egy kép szűréshez szükséges jellemzői.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KepJellemzok {
    /// A `.picasa.ini` csillagjelölése.
    pub csillag: bool,
    /// A kép arcai.
    pub arcok: ArcAdat,
    /// A fájl médiafajtája.
    pub fajta: Fajta,
    /// Van-e legalább egy másik kép azonos Picasa-gyorskulccsal.
    pub masodpeldany: bool,
    /// Van-e érvényes helyadata a képnek, az ini vagy az EXIF alapján.
    pub helyadat: bool,
}

impl Gomb {
    /// Beletartozik-e a kép a gomb szűrésébe.
    pub fn illeszkedik(self, kep: &KepJellemzok) -> bool {
        match self {
            Self::Csillag => kep.csillag,
            Self::Arc => kep.arcok.latott() > 0,
            Self::Video => kep.fajta == Fajta::Video,
            Self::Helyadat => kep.helyadat,
            Self::Masodpeldany => kep.masodpeldany,
        }
    }
}

/// Egy szűrhető kép: a rendezéshez a mappa és a név, a szűréshez a jellemzők.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SzurhetoKep {
    /// A mappa útvonala szövegként. A sorrend bájtonkénti, mint a PicasaPy `ORDER BY f.path`
    /// rendezése; a `PathBuf` összetevőnként rendezne, ezért itt nem az áll.
    pub mappa: String,
    /// A fájlnév.
    pub nev: String,
    /// A szűrés alapja.
    pub jellemzok: KepJellemzok,
}

/// Mit mutat a rács.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nezet {
    /// Nincs keresés és nincs gomb: a teljes könyvtár.
    Konyvtar,
    /// Keresés nélkül bekapcsolt gomb: a gomb saját nézete.
    GombNezet(Gomb),
    /// Szöveges keresés, bekapcsolt gombbal szűkítve vagy anélkül.
    Kereses(Option<Gomb>),
}

/// A keresőszöveg és a bekapcsolt gomb közös állapota. Az átmenetek új állapotot adnak.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SzuroAllapot {
    keresoszoveg: String,
    gomb: Option<Gomb>,
}

impl SzuroAllapot {
    /// Az aktív keresés levágott szövege; üres, ha nincs keresés.
    pub fn keresoszoveg(&self) -> &str {
        &self.keresoszoveg
    }

    /// A bekapcsolt gomb.
    pub fn gomb(&self) -> Option<Gomb> {
        self.gomb
    }

    /// Az állapotból következő nézet.
    pub fn nezet(&self) -> Nezet {
        if !self.keresoszoveg.is_empty() {
            return Nezet::Kereses(self.gomb);
        }
        self.gomb.map_or(Nezet::Konyvtar, Nezet::GombNezet)
    }

    /// Egy gomb lenyomása: a bekapcsolt gomb kikapcsol, egy másik gomb leváltja az előzőt.
    #[must_use]
    pub fn gombnyomas(&self, gomb: Gomb) -> Self {
        if self.gomb == Some(gomb) {
            return self.gomb_ki();
        }
        Self {
            gomb: Some(gomb),
            ..self.clone()
        }
    }

    /// A másodpéldány-nézet önálló mód: bekapcsoláskor törli a keresést és más szűrőt.
    #[must_use]
    pub(crate) fn masodpeldany_nezet(&self) -> Self {
        if self.gomb == Some(Gomb::Masodpeldany) {
            Self::default()
        } else {
            Self {
                gomb: Some(Gomb::Masodpeldany),
                ..Self::default()
            }
        }
    }

    /// A gomb kikapcsolása (`clearButtonFilter`): keresés közben a szöveg megmarad, keresés
    /// nélkül a teljes könyvtár jön vissza.
    #[must_use]
    pub fn gomb_ki(&self) -> Self {
        Self {
            gomb: None,
            ..self.clone()
        }
    }

    /// A keresőmező új tartalma. A bekapcsolt gomb megmarad, üres szövegnél a saját nézete jön.
    /// A másodpéldány-nézet kivétel: a beírt szöveg kilép belőle, nem szűkíti.
    #[must_use]
    pub fn kereses(&self, szoveg: &str) -> Self {
        let keresoszoveg = python_strip(szoveg).to_string();
        let gomb = self
            .gomb
            .filter(|gomb| *gomb != Gomb::Masodpeldany || keresoszoveg.is_empty());
        Self { keresoszoveg, gomb }
    }

    /// A „Back to View All” és a keresőmező törlőgombja (`clearFilter`): a szöveget és a gombot
    /// is törli.
    #[must_use]
    pub fn mindent_torol(&self) -> Self {
        Self::default()
    }

    /// A rácsban látszó képek.
    ///
    /// `konyvtar` a teljes képtár a rács saját sorrendjében. `talalatok` a keresőszöveg
    /// találatai a kereső sorrendjében; keresés nélkül a modell nem olvassa.
    pub fn lathato<'a>(
        &self,
        konyvtar: &'a [SzurhetoKep],
        talalatok: &'a [SzurhetoKep],
    ) -> Vec<&'a SzurhetoKep> {
        match self.nezet() {
            Nezet::Konyvtar => konyvtar.iter().collect(),
            Nezet::GombNezet(gomb) => gomb_nezete(konyvtar, gomb),
            Nezet::Kereses(None) => talalatok.iter().collect(),
            Nezet::Kereses(Some(gomb)) => illeszkedok(talalatok, gomb),
        }
    }
}

/// Az illeszkedő képek a bemenet sorrendjében. Keresés közben ez a találat és a gomb metszete.
fn illeszkedok(kepek: &[SzurhetoKep], gomb: Gomb) -> Vec<&SzurhetoKep> {
    kepek
        .iter()
        .filter(|kep| gomb.illeszkedik(&kep.jellemzok))
        .collect()
}

/// A gomb saját, keresés nélküli nézete: az illeszkedő képek mappa, majd név szerint.
fn gomb_nezete(konyvtar: &[SzurhetoKep], gomb: Gomb) -> Vec<&SzurhetoKep> {
    let mut kepek = illeszkedok(konyvtar, gomb);
    if gomb != Gomb::Masodpeldany {
        kepek.sort_by(|bal, jobb| (&bal.mappa, &bal.nev).cmp(&(&jobb.mappa, &jobb.nev)));
    }
    kepek
}

/// A Python `str.strip()`: a Unicode szóközökön felül a `\x1c` és `\x1f` közötti jeleket is
/// levágja.
fn python_strip(szoveg: &str) -> &str {
    szoveg.trim_matches(|jel: char| jel.is_whitespace() || matches!(jel, '\u{1c}'..='\u{1f}'))
}

#[cfg(test)]
#[path = "szurogombok_tesztek.rs"]
mod tesztek;
