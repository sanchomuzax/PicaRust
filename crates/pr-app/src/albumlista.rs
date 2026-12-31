//! A mappalista Albumok szakaszának felülettől és adatbázistól független modellje.
//!
//! A sorok a PicasaPy hasábját követik (`AlbumsSection.qml`): a nem üres „Recently Updated”
//! (`]updated`), a „Starred photos” (`]star`), majd a felhasználói albumok (`index/albums.py`).
//! Képernyővédő (`]screensaver`) sor nincs: a token és a `saverlist.txt` írója a binárisban
//! igazolt, az viszont nem, hogy a mappalistában sorként állna (PicasaPy
//! `docs/specs/paritas-ellenorzes-archiv-2.md`, „CAlbumList-dupla kattintás”: a beépített sorok
//! leképezése nyitott, `0x004b8470`).
//!
//! A kikapcsolt fájltípusok és a törölt albumok kiszűrése a hívó dolga: csak a megjelenítendő
//! képeket és albumdefiníciókat adja át (a PicasaPy ezt az `index/` lekérdezéseiben és az
//! `ini/albums.py` `albums_of` függvényében végzi). A rejtett mappák képei viszont benne vannak a
//! listában, és a Rejtett képek kapcsoló szerint a lekérdezéskor maradnak ki
//! ([`AlbumLista::sor_tagjai`]). Az egyenként rejtett kép tag, és beleszámít a képszámba
//! (PicasaPy `albums_in_index`), csak a rácsba nem kerül (PicasaPy `_show`).

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const NS_PER_MP: i128 = 1_000_000_000;
const FRISS_ELETKOR_NS: i128 = 7 * 86_400 * NS_PER_MP;
const FRISS_MAXIMUM: usize = 250;

/// A `.picasa.ini` album-szakaszából átvett név és token.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AlbumDefinicio {
    token: String,
    nev: Option<String>,
}

impl AlbumDefinicio {
    /// Létrehoz egy, az INI-olvasó eredményének megfelelő albumdefiníciót.
    pub fn uj(token: &str, nev: Option<&str>) -> Self {
        Self {
            token: token.to_owned(),
            nev: nev.map(str::to_owned),
        }
    }
}

/// Egy kép albumlista-építéshez szükséges, már kiolvasott jellemzői.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AlbumFotoAdat {
    /// A kép stabil útvonala, a mappával együtt.
    pub ut: PathBuf,
    /// A fájl módosítási ideje nanoszekundumban.
    pub modositva_ns: u128,
    /// Az EXIF felvételi dátum (`taken_at`) Unix-időben, egész másodpercben. A hívó a helyi időből
    /// alakítja át; hiányzó vagy hibás értéknél `None`. Az 1970 előtti dátum negatív.
    pub felvetel_mp: Option<i64>,
    /// A kézzel beállított dátum (`taken_at_override`), a felvételi dátummal azonos alakban.
    pub kezi_datum_mp: Option<i64>,
    /// Igaz, ha a képszakasz `star=yes` értéket tartalmaz.
    pub csillagos: bool,
    /// A képszakasz `albums=` mezőjének tokenjei, sorrendben.
    pub album_tokenek: Vec<String>,
    /// A képszakasz opcionális `albumorder=` mezője.
    pub albumorder: Option<String>,
}

/// Egy mappából kiolvasott albumdefiníciók és képek.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct AlbumMappaAdat {
    /// A mappa `.picasa.ini` fájljából kiolvasott albumok.
    pub albumok: Vec<AlbumDefinicio>,
    /// A mappa képei a katalóguson belüli rekordsorrendjükben.
    pub fotok: Vec<AlbumFotoAdat>,
}

/// Az albumlistában megjelenő sor fajtája.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AlbumSorTipus {
    /// A legfeljebb 250, hét napnál frissebb dátumú kép sora.
    LegutobbFrissitett,
    /// A `star=yes` képek virtuális albuma.
    Csillagozott,
    /// Egy `.picasa.ini` album-szakaszból származó album.
    Felhasznaloi,
}

/// Egy album sora és a képeinek rendezett listája.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AlbumSor {
    token: String,
    nev: Option<String>,
    tipus: AlbumSorTipus,
    tagok: Vec<PathBuf>,
    /// Csak a `]updated` sornál: a korláton túli friss képek. Ha a rejtett mappák nem látszanak,
    /// ezek pótolják a kiszűrt tagokat.
    tartalek: Vec<PathBuf>,
}

impl AlbumSor {
    /// Az album egyedi tokenje.
    pub fn token(&self) -> &str {
        &self.token
    }

    /// Az album neve, ha a definíció tartalmaz nevet.
    pub fn nev(&self) -> Option<&str> {
        self.nev.as_deref()
    }

    /// Az album sora által képviselt albumfajta.
    pub fn tipus(&self) -> AlbumSorTipus {
        self.tipus
    }

    /// Az album tagjai a megjelenítési sorrendben.
    pub fn tagok(&self) -> &[PathBuf] {
        &self.tagok
    }

    /// Az album tagjainak száma.
    pub fn kepszam(&self) -> usize {
        self.tagok.len()
    }
}

/// A bal oldali hasábhoz rendezett albumok változtathatatlan listája.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct AlbumLista {
    albumok: Vec<AlbumSor>,
    /// Helyben létrehozott üres albumok, amíg az újraolvasás nem hozza őket.
    helyi_uresek: Vec<(String, Option<String>)>,
    rejtettek: HashSet<PathBuf>,
    sajat_rejtettek: HashSet<PathBuf>,
    rejtett_mappak: HashSet<PathBuf>,
    /// Megosztva, hogy a szálak közt küldött lista kicsi maradjon, és a háttérforrás másolás
    /// nélkül megtarthassa.
    kepidok: Arc<Kepidok>,
}

/// A képek ideje az Időrendhez (#380) és a helyi idő UTC-eltérése.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct Kepidok {
    idok: HashMap<PathBuf, String>,
    helyi_eltolas_mp: i64,
    /// Tokenenként az első tagságkor rögzített Időrend-dátum (#404).
    albumdatumok: HashMap<String, String>,
}

impl AlbumLista {
    /// Az albumok rendezett, változtathatatlan nézete.
    pub fn albumok(&self) -> &[AlbumSor] {
        &self.albumok
    }

    /// A tálcából felvett tagok az újraolvasásig is beleszámítanak a listába (#967).
    pub(crate) fn tagokat_felvesz(&mut self, azonosito: &str, utak: &[PathBuf]) {
        if let Some(sor) = self.albumok.iter_mut().find(|sor| sor.token == azonosito) {
            let mut megvan: HashSet<PathBuf> = sor.tagok.iter().cloned().collect();
            let ujak = utak.iter().filter(|ut| megvan.insert((*ut).clone()));
            sor.tagok.extend(ujak.cloned().collect::<Vec<_>>());
        }
    }

    /// Az albumból kivett képek az újraolvasásig sem látszanak a listában (#990).
    /// A `]updated` tagsága a képek idejéből jön, abból kivenni nem lehet.
    pub(crate) fn tagokat_levesz(&mut self, azonosito: &str, utak: &[PathBuf]) {
        if azonosito == "]updated" {
            return;
        }
        if let Some(sor) = self.albumok.iter_mut().find(|sor| sor.token == azonosito) {
            let kivett: HashSet<&PathBuf> = utak.iter().collect();
            sor.tagok.retain(|ut| !kivett.contains(ut));
        }
    }

    /// A törölt album sora az újraolvasás előtt is eltűnik, és helyi üresként sem éled újra
    /// (#971).
    pub(crate) fn album_torol(&mut self, token: &str) {
        self.albumok.retain(|sor| sor.token != token);
        self.helyi_uresek.retain(|(helyi, _)| helyi != token);
    }

    /// Az áthelyezett mappa tagútvonalai azonnal az új helyre állnak (#1090).
    pub(crate) fn mappat_atir(&mut self, regi: &Path, uj: &Path) {
        for sor in &mut self.albumok {
            for lista in [&mut sor.tagok, &mut sor.tartalek] {
                for tag in lista {
                    if let Some(cel) = crate::athelyezes::mappa::atirt_ut(tag, regi, uj) {
                        *tag = cel;
                    }
                }
            }
        }
    }

    /// Mentett kézi sorrend átvétele (#970), hogy a következő húzás abból induljon.
    pub(crate) fn tag_sorrend_frissit(&mut self, token: &str, sorrend: &[PathBuf]) {
        if let Some(sor) = self.albumok.iter_mut().find(|sor| sor.token == token) {
            let helyek: HashMap<&Path, usize> = sorrend
                .iter()
                .enumerate()
                .map(|(h, ut)| (ut.as_path(), h))
                .collect();
            sor.tagok
                .sort_by_key(|ut| helyek.get(ut.as_path()).copied().unwrap_or(usize::MAX));
        }
    }

    /// Az új üres album sora a többi album közé kerül, a neve szerinti
    /// helyre (#602). A lista új olvasása is ezt a helyet adja.
    pub(crate) fn uj_ures_album(&mut self, azonosito: String, nev: Option<String>) {
        if self.albumok.iter().any(|sor| sor.token == azonosito) {
            return;
        }
        self.helyi_uresek.push((azonosito.clone(), nev.clone()));
        let uj = AlbumSor {
            token: azonosito,
            nev,
            tipus: AlbumSorTipus::Felhasznaloi,
            tagok: Vec::new(),
            tartalek: Vec::new(),
        };
        let hely = self
            .albumok
            .iter()
            .position(|sor| {
                sor.tipus == AlbumSorTipus::Felhasznaloi
                    && album_sorrend(sor, &uj) == Ordering::Greater
            })
            .unwrap_or(self.albumok.len());
        self.albumok.insert(hely, uj);
    }

    /// Az újraolvasott lista a helyben létrehozott üres albumokkal: ha az
    /// olvasás a létrehozás előtt indult, a sor nem tűnik el (#602). Amelyik
    /// albumot az olvasás már hozza, az nem marad helyi.
    pub(crate) fn helyi_uresekkel(mut self, regi: &AlbumLista) -> Self {
        for (azonosito, nev) in &regi.helyi_uresek {
            if !self.albumok.iter().any(|sor| &sor.token == azonosito) {
                self.uj_ures_album(azonosito.clone(), nev.clone());
            }
        }
        self
    }

    /// Az átnevezett album neve azonnal látszik az oldalsávon (#1038).
    pub(crate) fn nevet_frissit(&mut self, token: &str, nev: &str, ures: bool) {
        // a törölt név nem marad a régi néven az oldalsávon (#1038)
        let nev = (!nev.trim().is_empty()).then(|| nev.to_owned());
        if let Some(sor) = self.albumok.iter_mut().find(|sor| sor.token == token) {
            sor.nev = nev.clone();
        }
        match self.helyi_uresek.iter_mut().find(|(a, _)| a == token) {
            Some((_, regi)) => *regi = nev.clone(),
            None if ures => self.helyi_uresek.push((token.into(), nev)),
            None => {}
        }
        // átnevezés után a felhasználói albumok újra név szerint állnak,
        // a beépített sorok elöl maradnak (#1038)
        let elso = self
            .albumok
            .iter()
            .position(|sor| sor.tipus == AlbumSorTipus::Felhasznaloi)
            .unwrap_or(self.albumok.len());
        self.albumok[elso..].sort_by(album_sorrend);
    }

    /// Ugyanez a lista, a megadott képek nélkül a Csillagozott képek albumban.
    pub(crate) fn csillag_nelkul(mut self, kepek: &HashSet<&Path>) -> Self {
        let csillagozott = |sor: &&mut AlbumSor| sor.tipus == AlbumSorTipus::Csillagozott;
        for sor in self.albumok.iter_mut().filter(csillagozott) {
            sor.tagok.retain(|ut| !kepek.contains(ut.as_path()));
        }
        self
    }

    /// Ugyanez a lista a rejtett képek útvonalaival.
    pub fn rejtettekkel(self, rejtettek: HashSet<PathBuf>) -> Self {
        Self {
            sajat_rejtettek: rejtettek.clone(),
            rejtettek,
            ..self
        }
    }

    /// Rejtett mappák képei a rácshoz, és maguk a mappák az oldalsáv szűréséhez.
    pub(crate) fn rejtett_mappakkal(
        mut self,
        mappak: HashSet<PathBuf>,
        kepek: HashSet<PathBuf>,
    ) -> Self {
        self.rejtett_mappak = mappak;
        self.rejtettek.extend(kepek);
        self
    }

    /// A rejtett mappákon belüli, a saját jelzőjükkel is rejtett képek hozzáadása.
    pub(crate) fn sajat_rejtettekkel(mut self, kepek: HashSet<PathBuf>) -> Self {
        self.sajat_rejtettek.extend(kepek);
        self
    }

    /// A rejtett mappák, összes rejtett kép és saját jelzős képek cseréje újraolvasás után.
    pub(crate) fn rejtett_adatokkal(
        mut self,
        mappak: HashSet<PathBuf>,
        kepek: HashSet<PathBuf>,
        sajat: HashSet<PathBuf>,
    ) -> Self {
        self.rejtett_mappak = mappak;
        self.rejtettek = kepek;
        self.sajat_rejtettek = sajat;
        self
    }

    /// Igaz, ha a kép szülőmappája rejtett mappák közé tartozik.
    fn rejtett_mappaban(&self, ut: &Path) -> bool {
        ut.parent()
            .is_some_and(|mappa| self.rejtett_mappak.contains(mappa))
    }

    /// A sor tagjai a rejtett mappák láthatóságával. A `]updated` korlátja a látható mappák képei
    /// közül telik meg (a PicasaPy `_select` a mappákat a `LIMIT` előtt szűri). Az egyenként
    /// rejtett képek benne maradnak, mert a darabszámba beleszámítanak.
    pub(crate) fn sor_tagjai<'a>(
        &'a self,
        sor: &'a AlbumSor,
        rejtettek_latszanak: bool,
    ) -> impl Iterator<Item = &'a PathBuf> {
        let korlat = match sor.tipus {
            AlbumSorTipus::LegutobbFrissitett => FRISS_MAXIMUM,
            AlbumSorTipus::Csillagozott | AlbumSorTipus::Felhasznaloi => usize::MAX,
        };
        sor.tagok
            .iter()
            .chain(&sor.tartalek)
            .filter(move |ut| rejtettek_latszanak || !self.rejtett_mappaban(ut))
            .take(korlat)
    }

    /// Az Időrendben és annak diavetítésében kihagyandó kép: kikapcsolva minden rejtett,
    /// bekapcsolva csak a saját `hidden` jelzőjükkel rejtett képek (#539).
    pub(crate) fn rejtett_idorendben(&self, ut: &Path, rejtettek_latszanak: bool) -> bool {
        if rejtettek_latszanak {
            self.sajat_rejtettek.contains(ut)
        } else {
            self.rejtettek.contains(ut)
        }
    }

    /// A saját `hidden` jelzőjükkel rejtett képek.
    pub(crate) fn sajat_rejtettek(&self) -> &HashSet<PathBuf> {
        &self.sajat_rejtettek
    }

    /// A rejtett mappák útvonalai.
    pub(crate) fn rejtett_mappak(&self) -> &HashSet<PathBuf> {
        &self.rejtett_mappak
    }

    /// Ugyanez a lista a képek idejével és a helyi idő UTC-eltérésével.
    pub fn idokkal(self, idok: Vec<(PathBuf, String)>, helyi_eltolas_mp: i64) -> Self {
        Self {
            kepidok: Arc::new(Kepidok {
                idok: idok.into_iter().collect(),
                helyi_eltolas_mp,
                albumdatumok: HashMap::new(),
            }),
            ..self
        }
    }

    /// Ugyanez a lista az albumok rögzített Időrend-dátumaival.
    pub(crate) fn albumdatumokkal(self, albumdatumok: Vec<(String, String)>) -> Self {
        Self {
            kepidok: Arc::new(Kepidok {
                albumdatumok: albumdatumok.into_iter().collect(),
                ..Arc::unwrap_or_clone(self.kepidok)
            }),
            ..self
        }
    }

    /// Az időadatok, későbbi index nélküli visszaeséshez.
    pub(crate) fn kepidok(&self) -> Arc<Kepidok> {
        Arc::clone(&self.kepidok)
    }

    /// Ugyanez a lista egy korábbi indexolvasás időadataival: ezek csak az indexben élnek,
    /// nélkülük az Időrend albumkártyája a lista végére kerül (#772). Csak a `maradt` képek
    /// ideje megy tovább, hogy a törölt kép ne nyújtsa a dátumsávot.
    pub(crate) fn korabbi_idokkal<'a>(
        self,
        korabbi: &Kepidok,
        maradt: impl Iterator<Item = &'a Path>,
    ) -> Self {
        let idok = maradt
            .filter_map(|ut| korabbi.idok.get_key_value(ut))
            .map(|(ut, ido)| (ut.clone(), ido.clone()))
            .collect();
        Self {
            kepidok: Arc::new(Kepidok {
                idok,
                helyi_eltolas_mp: korabbi.helyi_eltolas_mp,
                albumdatumok: korabbi.albumdatumok.clone(),
            }),
            ..self
        }
    }

    /// Az album rögzített Időrend-dátuma.
    pub(crate) fn albumdatum(&self, token: &str) -> Option<&str> {
        self.kepidok.albumdatumok.get(token).map(String::as_str)
    }

    /// Minden ismert kép útja és ideje.
    pub fn idok(&self) -> impl Iterator<Item = (&Path, &str)> {
        self.kepidok
            .idok
            .iter()
            .map(|(ut, ido)| (ut.as_path(), ido.as_str()))
    }

    /// Egy kép ideje.
    pub fn ido(&self, ut: &Path) -> Option<&str> {
        self.kepidok.idok.get(ut).map(String::as_str)
    }

    /// A rejtett képek útvonalai.
    pub fn rejtettek(&self) -> &HashSet<PathBuf> {
        &self.rejtettek
    }

    /// Igaz, ha a kép rejtett.
    pub fn rejtett(&self, ut: &Path) -> bool {
        self.rejtettek.contains(ut)
    }

    /// A helyi idő eltérése az UTC-től másodpercben.
    pub fn helyi_eltolas_mp(&self) -> i64 {
        self.kepidok.helyi_eltolas_mp
    }

    /// Az album rácsban látszó tagjai; ismeretlen tokennél üres.
    pub fn lathato_tagok(&self, token: &str) -> Vec<PathBuf> {
        self.tagok(token, false)
    }

    /// Az album tagjai a rejtett képek láthatóságával.
    pub(crate) fn tagok(&self, token: &str, rejtettek_latszanak: bool) -> Vec<PathBuf> {
        self.albumok
            .iter()
            .filter(|sor| sor.token == token)
            .flat_map(|sor| self.sor_tagjai(sor, rejtettek_latszanak))
            .filter(|ut| rejtettek_latszanak || !self.rejtettek.contains(*ut))
            .cloned()
            .collect()
    }
}

/// Albumlistát épít a mappánként már kiolvasott adatokból.
///
/// A `]updated` tagja a bemenet dátumkulcsa szerint szigorúan újabb a `most_ns` előtti hét
/// napnál; sorrendje a bemenet fordítottja, legfeljebb 250 kép, és friss kép nélkül a sor
/// elmarad. Az index teljes rekordsorrendjét az [`osszeallit_index_sorrenddel`] változat kapja.
/// A csillagos képek és a kézi hely nélküli albumtagok mappaútvonal, majd fájlnév szerint állnak.
pub fn osszeallit(mappak: &[AlbumMappaAdat], most_ns: u128) -> AlbumLista {
    osszeallit_belso(mappak, most_ns, None)
}

/// Albumlistát épít az indexből kapott globális katalógussorrenddel.
pub(crate) fn osszeallit_index_sorrenddel(
    mappak: &[AlbumMappaAdat],
    most_ns: u128,
    index_sorrend: &[PathBuf],
) -> AlbumLista {
    osszeallit_belso(mappak, most_ns, Some(index_sorrend))
}

fn osszeallit_belso(
    mappak: &[AlbumMappaAdat],
    most_ns: u128,
    index_sorrend: Option<&[PathBuf]>,
) -> AlbumLista {
    let fotok = egyedi_fotok(mappak);
    let albumok = friss_sor(&fotok, most_ns, index_sorrend)
        .into_iter()
        .chain(std::iter::once(csillagos_sor(&fotok)))
        .chain(felhasznaloi_sorok(album_definiciok(mappak), &fotok))
        .collect();
    AlbumLista {
        albumok,
        ..AlbumLista::default()
    }
}

fn egyedi_fotok(mappak: &[AlbumMappaAdat]) -> Vec<&AlbumFotoAdat> {
    let mut utvonalak = HashSet::new();
    mappak
        .iter()
        .flat_map(|mappa| &mappa.fotok)
        .filter(|foto| utvonalak.insert(foto.ut.as_path()))
        .collect()
}

fn friss_sor(
    fotok: &[&AlbumFotoAdat],
    most_ns: u128,
    index_sorrend: Option<&[PathBuf]>,
) -> Option<AlbumSor> {
    let kuszob_ns = elojeles_ns(most_ns) - FRISS_ELETKOR_NS;
    let mut friss: Vec<_> = fotok
        .iter()
        .copied()
        .filter(|foto| datumkulcs_ns(foto) > kuszob_ns)
        .collect();
    if let Some(index_sorrend) = index_sorrend {
        let index_poziciok: HashMap<&Path, usize> = index_sorrend
            .iter()
            .enumerate()
            .map(|(pozicio, ut)| (ut.as_path(), pozicio))
            .collect();
        friss.sort_by(|bal, jobb| {
            index_poziciok
                .get(jobb.ut.as_path())
                .cmp(&index_poziciok.get(bal.ut.as_path()))
        });
    } else {
        friss.reverse();
    }
    let mut tagok: Vec<PathBuf> = friss.into_iter().map(|foto| foto.ut.clone()).collect();
    let tartalek = tagok.split_off(tagok.len().min(FRISS_MAXIMUM));
    (!tagok.is_empty()).then(|| AlbumSor {
        token: "]updated".to_owned(),
        nev: Some("Recently Updated".to_owned()),
        tipus: AlbumSorTipus::LegutobbFrissitett,
        tagok,
        tartalek,
    })
}

/// A PicasaPy `_RECENT_DATE_KEY_SQL` kulcsa nanoszekundumban.
fn datumkulcs_ns(foto: &AlbumFotoAdat) -> i128 {
    match foto.kezi_datum_mp.or(foto.felvetel_mp) {
        Some(masodperc) => i128::from(masodperc) * NS_PER_MP,
        None => elojeles_ns(foto.modositva_ns),
    }
}

fn elojeles_ns(ns: u128) -> i128 {
    i128::try_from(ns).unwrap_or(i128::MAX)
}

fn csillagos_sor(fotok: &[&AlbumFotoAdat]) -> AlbumSor {
    let mut tagok: Vec<PathBuf> = fotok
        .iter()
        .filter(|foto| foto.csillagos)
        .map(|foto| foto.ut.clone())
        .collect();
    tagok.sort_by(|bal, jobb| utvonal_sorrend(bal, jobb));
    AlbumSor {
        token: "]star".to_owned(),
        nev: Some("Starred photos".to_owned()),
        tipus: AlbumSorTipus::Csillagozott,
        tagok,
        tartalek: Vec::new(),
    }
}

fn felhasznaloi_sorok(
    nevek: HashMap<String, Option<String>>,
    fotok: &[&AlbumFotoAdat],
) -> Vec<AlbumSor> {
    let mut sorok: Vec<AlbumSor> = nevek
        .into_iter()
        .map(|(token, nev)| AlbumSor {
            tagok: album_tagjai(fotok, &token),
            token,
            nev,
            tipus: AlbumSorTipus::Felhasznaloi,
            tartalek: Vec::new(),
        })
        .collect();
    sorok.sort_by(album_sorrend);
    sorok
}

fn album_definiciok(mappak: &[AlbumMappaAdat]) -> HashMap<String, Option<String>> {
    let mut albumok = HashMap::<String, Option<String>>::new();
    for definicio in mappak.iter().flat_map(|mappa| &mappa.albumok) {
        let nev = albumok.entry(definicio.token.clone()).or_default();
        if let Some(uj_nev) = &definicio.nev {
            let felulir = match nev.as_ref() {
                Some(regi_nev) => uj_nev > regi_nev,
                None => true,
            };
            if felulir {
                *nev = Some(uj_nev.clone());
            }
        }
    }
    albumok
}

/// Az album tagjai: a tagságot kizárólag az `albums=` adja, az `albumorder=` csak sorrend.
fn album_tagjai(fotok: &[&AlbumFotoAdat], token: &str) -> Vec<PathBuf> {
    let mut tagok: Vec<(Option<f64>, &Path)> = fotok
        .iter()
        .filter(|foto| {
            foto.album_tokenek
                .iter()
                .any(|hivatkozas| hivatkozas == token)
        })
        .map(|foto| (album_hely(foto, token), foto.ut.as_path()))
        .collect();
    tagok.sort_by(albumtag_sorrend);
    tagok.into_iter().map(|(_, ut)| ut.to_path_buf()).collect()
}

/// Az `albumorder=` mező első érvényes helye a tokenhez.
fn album_hely(foto: &AlbumFotoAdat, token: &str) -> Option<f64> {
    let nyers = foto.albumorder.as_deref()?;
    for par in nyers.split(',') {
        let Some((par_token, nyers_hely)) = par.split_once(':') else {
            continue;
        };
        if par_token.trim() != token {
            continue;
        }
        if let Ok(hely) = nyers_hely.trim().parse::<f64>() {
            if hely.is_finite() {
                return Some(hely);
            }
        }
    }
    None
}

pub(crate) fn albumtag_sorrend(
    (bal_hely, bal): &(Option<f64>, &Path),
    (jobb_hely, jobb): &(Option<f64>, &Path),
) -> Ordering {
    match (bal_hely, jobb_hely) {
        (Some(bal_hely), Some(jobb_hely)) => bal_hely.total_cmp(jobb_hely),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
    .then_with(|| utvonal_sorrend(bal, jobb))
}

/// A PicasaPy `ORDER BY f.path, p.name` sorrendje: a mappa útja egyetlen szövegként, bájtonként,
/// majd a fájlnév. A `Path` saját rendezése útkomponensenként hasonlít, ezért az `a-b` és az
/// `a/b` mappánál más sorrendet adna.
fn utvonal_sorrend(bal: &Path, jobb: &Path) -> Ordering {
    mappa_es_nev(bal).cmp(&mappa_es_nev(jobb))
}

fn mappa_es_nev(ut: &Path) -> (Option<&OsStr>, Option<&OsStr>) {
    (ut.parent().map(Path::as_os_str), ut.file_name())
}

fn album_sorrend(bal: &AlbumSor, jobb: &AlbumSor) -> Ordering {
    match (&bal.nev, &jobb.nev) {
        (Some(bal_nev), Some(jobb_nev)) => bal_nev
            .to_ascii_lowercase()
            .cmp(&jobb_nev.to_ascii_lowercase()),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
    .then_with(|| bal.token.cmp(&jobb.token))
}

#[cfg(test)]
mod tesztek {
    use super::{AlbumLista, AlbumSor, AlbumSorTipus};
    use std::collections::HashSet;

    fn sor(azonosito: &str, nev: &str) -> AlbumSor {
        AlbumSor {
            token: azonosito.to_owned(),
            nev: Some(nev.to_owned()),
            tipus: AlbumSorTipus::Felhasznaloi,
            tagok: Vec::new(),
            tartalek: Vec::new(),
        }
    }

    #[test]
    fn az_uj_album_sora_a_neve_szerinti_helyre_kerul() {
        let mut lista = AlbumLista {
            albumok: vec![sor("a1", "Alfa"), sor("z1", "Zsuzsa")],
            helyi_uresek: Vec::new(),
            rejtettek: HashSet::new(),
            sajat_rejtettek: HashSet::new(),
            rejtett_mappak: HashSet::new(),
            kepidok: std::sync::Arc::default(),
        };
        lista.uj_ures_album("k1".to_owned(), Some("Közép".to_owned()));
        let nevek: Vec<&str> = lista
            .albumok()
            .iter()
            .filter_map(|sor| sor.nev.as_deref())
            .collect();
        assert_eq!(nevek, ["Alfa", "Közép", "Zsuzsa"]);
        lista.uj_ures_album("b1".to_owned(), Some("Béta".to_owned()));
        let nevek: Vec<&str> = lista
            .albumok()
            .iter()
            .filter_map(|sor| sor.nev.as_deref())
            .collect();
        assert_eq!(nevek, ["Alfa", "Béta", "Közép", "Zsuzsa"]);
        // Ugyanaz az azonosító nem kerül be kétszer.
        lista.uj_ures_album("k1".to_owned(), Some("Közép".to_owned()));
        assert_eq!(lista.albumok().len(), 4);
        // Azonos névnél az azonosító dönt. A név nélküli album a sor
        // végére megy, ahogy a PicasaPy sorrendjében is.
        lista.uj_ures_album("k0".to_owned(), Some("Közép".to_owned()));
        lista.uj_ures_album("c1".to_owned(), Some("cica".to_owned()));
        lista.uj_ures_album("n1".to_owned(), None);
        let sorrend: Vec<&str> = lista
            .albumok()
            .iter()
            .map(|sor| sor.token.as_str())
            .collect();
        assert_eq!(sorrend, ["a1", "b1", "c1", "k0", "k1", "z1", "n1"]);
    }

    #[test]
    fn a_helyben_letrehozott_ures_album_az_ujraolvasast_is_tuleli() {
        let mut regi = AlbumLista::default();
        regi.uj_ures_album("k1".to_owned(), Some("Közép".to_owned()));
        // A létrehozás előtt indult olvasás még nem hozza az albumot.
        let olvasott = AlbumLista {
            albumok: vec![sor("a1", "Alfa")],
            ..AlbumLista::default()
        }
        .helyi_uresekkel(&regi);
        let sorrend: Vec<&str> = olvasott
            .albumok()
            .iter()
            .map(|sor| sor.token.as_str())
            .collect();
        assert_eq!(sorrend, ["a1", "k1"]);
        // A következő olvasás már hozza: a sor egyszer szerepel, és nem
        // marad helyi, így későbbi törlés után nem éled újra.
        let kesz = AlbumLista {
            albumok: vec![sor("a1", "Alfa"), sor("k1", "Közép")],
            ..AlbumLista::default()
        }
        .helyi_uresekkel(&olvasott);
        assert_eq!(kesz.albumok().len(), 2);
        let torolt = AlbumLista {
            albumok: vec![sor("a1", "Alfa")],
            ..AlbumLista::default()
        }
        .helyi_uresekkel(&kesz);
        assert_eq!(torolt.albumok().len(), 1);
    }
}
