//! A keresés háttérszála (#355). Az indexet a keresősávhoz kizárólag ez a szál kérdezi; a
//! felület üzenetet küld, a válasz a többi háttérmunkáéval közös csatornán érkezik. Az indexen
//! az albumfrissítéssel közös sorban dolgozik (`index_sor`).
//!
//! Hogy egy találat látszik-e, azt a `szurogombok` modell dönti el: az adatai az indexből és a
//! mappák `.picasa.ini` fájljaiból, ezen a szálon gyűlnek össze.

use std::collections::{HashMap, HashSet};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};

use pr_index::{Hiba, Index, KepBongeszesiSor};
use pr_scan::fajltipusok::Fajta;

use super::{Eredmeny, Mappa, SzinindexJel};
use crate::szurogombok::{ArcAdat, Gomb, KepJellemzok, Nezet, SzurhetoKep, SzuroAllapot};
use crate::{index_sor, naplo};

pub enum KeresoKeres {
    /// A bejárás új állapota: az index a következő keresés előtt ehhez igazodik.
    Mappak(Vec<Mappa>),
    /// Az állapotsor adatainak kérése az addig átadott mappaállapot indexéből.
    AllapotAdatok,
    /// A látható helyadatos képek külön kérése, hogy az állapotsor előbb frissülhessen (#974).
    HelyadatAdatok,
    /// A program saját csillagírása: a gyűjtött jellemzők az index frissülése előtt is követik.
    Csillagok(HashMap<PathBuf, bool>),
    /// Egy mappa áthelyezése (#937): az index útvonalai átíródnak, majd a `nyugta` jelez.
    Athelyezes {
        regi: PathBuf,
        uj: PathBuf,
        nyugta: Sender<()>,
    },
    /// Egy kép felirata változott: a kereshető szövege frissül, mielőtt a következő keresés
    /// lefut (#1024).
    KepSzovege(PathBuf),
    /// A keresősáv állapota; a válasz ugyanezzel a sorszámmal jön.
    Szures {
        sorszam: u64,
        szuro: SzuroAllapot,
        rejtettek_latszanak: bool,
    },
}

/// Elindítja a keresés szálát az adott indexfájlra; a kérések a visszaadott küldőn mennek.
pub fn indit_kereso(index_ut: PathBuf, ki: Sender<Eredmeny>) -> Sender<KeresoKeres> {
    let (kuldo, be) = mpsc::channel();
    std::thread::spawn(move || Kereso::uj(index_ut).futtat(&be, &ki));
    kuldo
}

/// A gombokhoz összegyűjtött jellemzők; a bejárás változásakor elévül.
#[derive(Default)]
struct Konyvtar {
    kepek: Vec<SzurhetoKep>,
    jellemzok: HashMap<PathBuf, KepJellemzok>,
    masodpeldanyok_gyujtve: bool,
}

impl Konyvtar {
    fn csillagok_beallit(&mut self, uj: &HashMap<PathBuf, bool>) {
        let mut kulcsok = HashMap::new();
        for (ut, &csillag) in uj {
            if let Some(jellemzok) = self.jellemzok.get_mut(ut) {
                jellemzok.csillag = csillag;
                kulcsok.insert(kulcs(ut), csillag);
            }
        }
        for kep in &mut self.kepek {
            if let Some(&csillag) = kulcsok.get(&(kep.mappa.clone(), kep.nev.clone())) {
                kep.jellemzok.csillag = csillag;
            }
        }
    }
}

struct Kereso {
    index_ut: PathBuf,
    index: Option<Index>,
    konyvtar: Option<Konyvtar>,
    utolso_frissites_hibas: bool,
}

impl Kereso {
    fn uj(index_ut: PathBuf) -> Self {
        Self {
            index_ut,
            index: None,
            konyvtar: None,
            utolso_frissites_hibas: false,
        }
    }

    /// A küldő megszűnéséig fut. A felgyűlt kérések közül csak a legutóbbi számít.
    fn futtat(mut self, be: &Receiver<KeresoKeres>, ki: &Sender<Eredmeny>) {
        while let Ok(elso) = be.recv() {
            let mut mappak = None;
            let mut szures = None;
            let mut adatkeresek = 0;
            let mut helyadatkeresek = 0;
            for keres in std::iter::once(elso).chain(be.try_iter()) {
                match keres {
                    KeresoKeres::Mappak(uj) => mappak = Some(uj),
                    KeresoKeres::AllapotAdatok => adatkeresek += 1,
                    KeresoKeres::HelyadatAdatok => helyadatkeresek += 1,
                    KeresoKeres::KepSzovege(foto) => {
                        // a korábban küldött állapot új képet is hozhat: előbb az íródik be
                        if let Some(korabbi) = mappak.take() {
                            self.utolso_frissites_hibas = !self.frissit(&korabbi);
                        }
                        self.kep_szovege(&foto);
                    }
                    KeresoKeres::Csillagok(uj) => {
                        if let Some(konyvtar) = &mut self.konyvtar {
                            konyvtar.csillagok_beallit(&uj);
                        }
                    }
                    KeresoKeres::Athelyezes { regi, uj, nyugta } => {
                        // a korábban küldött, még a régi utakról szóló állapot előbb íródik be
                        if let Some(korabbi) = mappak.take() {
                            self.frissit(&korabbi);
                        }
                        self.athelyez(&regi, &uj);
                        let _ = nyugta.send(());
                    }
                    KeresoKeres::Szures {
                        sorszam,
                        szuro,
                        rejtettek_latszanak,
                    } => szures = Some((sorszam, szuro, rejtettek_latszanak)),
                }
            }
            if let Some(mappak) = mappak {
                self.utolso_frissites_hibas = !self.frissit(&mappak);
            }
            if adatkeresek > 0
                && !self.allapot_adatokat_kuld(ki, adatkeresek, self.utolso_frissites_hibas)
            {
                return;
            }
            if helyadatkeresek > 0 && !self.helyadatokat_kuld(ki, self.utolso_frissites_hibas) {
                return;
            }
            let Some((sorszam, szuro, rejtettek_latszanak)) = szures else {
                continue;
            };
            let talalat = self
                .latszo_utak(&szuro, rejtettek_latszanak)
                .map_err(|hiba| hiba.to_string());
            // a hiányos színgyorsítótárról a felület a találatok előtt értesül
            if let Some(jel) = self.szin_hiany(sorszam, &szuro) {
                if ki.send(Eredmeny::Szinindex(jel)).is_err() {
                    return;
                }
            }
            if ki.send(Eredmeny::Kereses { sorszam, talalat }).is_err() {
                return;
            }
        }
    }

    fn index(&mut self) -> Result<&mut Index, Hiba> {
        let index = match self.index.take() {
            Some(index) => index,
            None => Index::megnyit(&self.index_ut)?,
        };
        Ok(self.index.insert(index))
    }

    fn frissit(&mut self, mappak: &[Mappa]) -> bool {
        self.konyvtar = None;
        let _sor = index_sor::sorra_var(&self.index_ut);
        if let Err(hiba) = self.index().and_then(|index| index.frissit(mappak)) {
            naplo(&format!("index-frissitesi hiba a keresonel: {hiba}"));
            return false;
        }
        true
    }

    fn kep_szovege(&mut self, foto: &Path) {
        let _sor = index_sor::sorra_var(&self.index_ut);
        if let Err(hiba) = self
            .index()
            .and_then(|index| index.kep_szoveget_frissit(foto))
        {
            naplo(&format!("a felirat nem kerult az indexbe: {hiba}"));
        }
    }

    fn athelyez(&mut self, regi: &Path, uj: &Path) {
        self.konyvtar = None;
        let _sor = index_sor::sorra_var(&self.index_ut);
        if let Err(hiba) = self
            .index()
            .and_then(|index| index.mappat_athelyez(regi, uj))
        {
            naplo(&format!("index-atirasi hiba athelyezesnel: {hiba}"));
        }
    }

    /// Hibánál is válaszol, adat nélkül. Hamis, ha már nincs, aki fogadja.
    fn allapot_adatokat_kuld(
        &mut self,
        ki: &Sender<Eredmeny>,
        kerelmek: usize,
        frissites_hiba: bool,
    ) -> bool {
        let adatok = if frissites_hiba {
            None
        } else {
            self.index()
                .and_then(|index| super::allapot_adatok(index))
                .map_err(|hiba| naplo(&format!("az allapotsor adatai nem olvashatok: {hiba}")))
                .ok()
        };
        ki.send(Eredmeny::AllapotAdatok { adatok, kerelmek })
            .is_ok()
    }

    /// A teljes helyadatlista csak az állapotsor válasza után, ugyanazon a háttérszálon épül.
    fn helyadatokat_kuld(&mut self, ki: &Sender<Eredmeny>, frissites_hiba: bool) -> bool {
        let kepek = if frissites_hiba {
            HashSet::new()
        } else {
            if self.konyvtar.is_none() {
                let _sor = index_sor::sorra_var(&self.index_ut);
                match self
                    .index()
                    .and_then(|index| konyvtarat_gyujt(index, false))
                {
                    Ok(konyvtar) => self.konyvtar = Some(konyvtar),
                    Err(hiba) => naplo(&format!("a helyadatos kepek nem olvashatok: {hiba}")),
                }
            }
            self.konyvtar
                .as_ref()
                .map(|konyvtar| {
                    konyvtar
                        .jellemzok
                        .iter()
                        .filter(|(_, jellemzok)| jellemzok.helyadat)
                        .map(|(ut, _)| ut.clone())
                        .collect()
                })
                .unwrap_or_default()
        };
        ki.send(Eredmeny::HelyadatosKepek(kepek)).is_ok()
    }

    /// A hiány jele, ha színkeresés fut hiányos gyorsítótárral (PicasaPy `_note_color_search`).
    /// A besorolás nem itt, hanem a saját munkásán fut.
    fn szin_hiany(&mut self, sorszam: u64, szuro: &SzuroAllapot) -> Option<SzinindexJel> {
        let szoveg = szuro.keresoszoveg();
        if !pr_index::szintokenes_kereses(szoveg) {
            return None;
        }
        let _sor = index_sor::sorra_var(&self.index_ut);
        self.index()
            .and_then(|index| match index.szinindex_hiany(szoveg)? {
                Some((kesz, osszes)) => Ok(Some(SzinindexJel::Hiany {
                    sorszam,
                    kesz,
                    osszes,
                })),
                None => Ok(index
                    .atlagos_szin_hianyzik(szoveg)?
                    .then_some(SzinindexJel::Potlas { sorszam })),
            })
            .map_err(|hiba| naplo(&format!("a szinindex allapota nem olvashato: {hiba}")))
            .ok()
            .flatten()
    }

    /// A rácsban látszó képek útvonalai; `None`, ha nincs szűrés.
    fn latszo_utak(
        &mut self,
        szuro: &SzuroAllapot,
        rejtettek_latszanak: bool,
    ) -> Result<Option<HashSet<PathBuf>>, Hiba> {
        if szuro.nezet() == Nezet::Konyvtar {
            return Ok(None);
        }
        // a szűrés törlése fentebb sorban állás nélkül válaszol
        let _sor = index_sor::sorra_var(&self.index_ut);
        let masodpeldany_kell = szuro.gomb() == Some(Gomb::Masodpeldany);
        let masodpeldany_hianyzik = self
            .konyvtar
            .as_ref()
            .is_none_or(|konyvtar| masodpeldany_kell && !konyvtar.masodpeldanyok_gyujtve);
        if szuro.gomb().is_some() && (self.konyvtar.is_none() || masodpeldany_hianyzik) {
            let konyvtar = konyvtarat_gyujt(self.index()?, masodpeldany_kell)?;
            self.konyvtar = Some(konyvtar);
        }
        let talalat_utak: Vec<PathBuf> = if szuro.keresoszoveg().is_empty() {
            Vec::new()
        } else {
            let talalatok = self.index()?.keres(szuro.keresoszoveg())?;
            talalatok.into_iter().map(|kep| kep.ut).collect()
        };
        let ures = Konyvtar::default();
        let konyvtar = match (&self.konyvtar, szuro.gomb()) {
            (Some(konyvtar), Some(_)) => konyvtar,
            _ => &ures,
        };
        let talalatok = modell_szerint(szuro, konyvtar, &talalat_utak);
        if rejtettek_latszanak {
            return Ok(Some(talalatok));
        }
        lathato_talalatok(self.index()?, talalatok).map(Some)
    }
}

/// A PicasaPy látható keresési tartománya: rejtett kép és rejtett mappa képe sem találat.
fn lathato_talalatok(index: &Index, talalatok: HashSet<PathBuf>) -> Result<HashSet<PathBuf>, Hiba> {
    let mappak: HashSet<PathBuf> = index
        .mappa_rendezesi_sorok(false)?
        .into_iter()
        .map(|sor| PathBuf::from(sor.ut))
        .collect();
    // csak a találatok mappáit olvassa: nagy gyűjteményben gépelés közben is fut
    let talalat_mappak: HashSet<&Path> = talalatok.iter().filter_map(|ut| ut.parent()).collect();
    let mut rejtett_kepek = HashSet::new();
    for mappa in mappak
        .iter()
        .filter(|mappa| talalat_mappak.contains(mappa.as_path()))
    {
        rejtett_kepek.extend(
            index
                .kepek_bongeszeshez(mappa)?
                .into_iter()
                .filter(|kep| kep.rejtett)
                .map(|kep| kep.ut),
        );
    }
    Ok(talalatok
        .into_iter()
        .filter(|ut| {
            ut.parent().is_some_and(|mappa| mappak.contains(mappa)) && !rejtett_kepek.contains(ut)
        })
        .collect())
}

fn konyvtarat_gyujt(index: &Index, masodpeldanyokkal: bool) -> Result<Konyvtar, Hiba> {
    // a PicasaPy az arcokat és a másodpéldányokat a rejtett mappák nélkül gyűjti
    let lathato_mappak: HashSet<String> = index
        .mappa_rendezesi_sorok(false)?
        .into_iter()
        .map(|sor| sor.ut)
        .collect();
    let lathato = |mappa: &Path| lathato_mappak.contains(mappa.to_string_lossy().as_ref());
    let mut sorok = Vec::new();
    let mut arcadatok = HashMap::new();
    for mappa in &index.mappak()? {
        let mappa_sorok = index.kepek_bongeszeshez(&mappa.ut)?;
        if lathato(&mappa.ut) {
            arcadatok.extend(mappa_arcadatai(&mappa.ut, &mappa_sorok));
        }
        sorok.extend(mappa_sorok);
    }
    let duplikatum_utak = if masodpeldanyokkal {
        masodpeldany_utak(sorok.iter().filter(|sor| lathato(&sor.mappa)))
    } else {
        HashSet::new()
    };
    let mut konyvtar = Konyvtar {
        masodpeldanyok_gyujtve: masodpeldanyokkal,
        ..Konyvtar::default()
    };
    for sor in sorok {
        let jellemzok = jellemzok(
            &sor,
            duplikatum_utak.contains(&sor.ut),
            arcadatok.get(&sor.ut).copied().unwrap_or_default(),
        );
        konyvtar.kepek.push(szurheto(&sor.ut, jellemzok));
        konyvtar.jellemzok.insert(sor.ut, jellemzok);
    }
    Ok(konyvtar)
}

/// A Picasa `originfast` kulcsa legfeljebb 33 672 fájlbájtot olvas, a keresőszálon.
pub(crate) fn picasa_gyorskulcs(ut: &Path) -> Option<u64> {
    const FEJ_MERET: u64 = 16_834;
    const FAROK_HATAR: u64 = 33_668;
    let meret = std::fs::metadata(ut).ok()?.len();
    if meret == 0 {
        return None;
    }
    let fej_meret = meret.min(FEJ_MERET);
    let farok_meret = if meret > FAROK_HATAR {
        FEJ_MERET
    } else {
        meret - fej_meret
    };
    let mut fajl = std::fs::File::open(ut).ok()?;
    let mut adat = Vec::with_capacity(4 + fej_meret as usize + farok_meret as usize);
    adat.extend_from_slice(&(meret as u32).to_le_bytes());
    let mut fej = vec![0; fej_meret as usize];
    fajl.read_exact(&mut fej).ok()?;
    adat.extend_from_slice(&fej);
    if farok_meret > 0 {
        fajl.seek(SeekFrom::Start(meret - farok_meret)).ok()?;
        let mut farok = vec![0; farok_meret as usize];
        fajl.read_exact(&mut farok).ok()?;
        adat.extend_from_slice(&farok);
    }
    let lenyomat = crate::gyujtemeny_jelszo::md5(&adat);
    Some(u64::from_le_bytes(lenyomat[..8].try_into().ok()?))
}

/// A legalább kétszer előforduló gyorskulcs fotói. A rejtett kép beleszámít a csoportba, de
/// maga nem jelenik meg (PicasaPy `_duplicate_records` és a rács rejtett-szűrője).
fn masodpeldany_utak<'a>(sorok: impl Iterator<Item = &'a KepBongeszesiSor>) -> HashSet<PathBuf> {
    let mut kulcsok: HashMap<u64, Vec<&KepBongeszesiSor>> = HashMap::new();
    for sor in sorok {
        if let Some(kulcs) = picasa_gyorskulcs(&sor.ut) {
            kulcsok.entry(kulcs).or_default().push(sor);
        }
    }
    kulcsok
        .into_values()
        .filter(|csoport| csoport.len() > 1)
        .flatten()
        .filter(|sor| !sor.rejtett)
        .map(|sor| sor.ut.clone())
        .collect()
}

/// A PicasaPy a bejelölt arcokat az ini-ből (ennek híján a régi `Picasa.ini`-ből) olvassa; a
/// névjegy nélküli mappa adatát kihagyja. A rejtett kép nem találat.
fn mappa_arcadatai(mappa: &Path, sorok: &[KepBongeszesiSor]) -> HashMap<PathBuf, ArcAdat> {
    let Ok(dokumentum) = pr_ini::iras::betolt_vagy_ures(&mappa.join(".picasa.ini")) else {
        return HashMap::new();
    };
    let Some(contacts) = dokumentum.section("Contacts2") else {
        return HashMap::new();
    };
    let nevek: HashSet<String> = contacts
        .items()
        .filter_map(|(azonosito, ertek)| {
            let mut mezok = ertek.split(';');
            let nev = mezok.next()?;
            let email = mezok.next()?;
            let gaia = mezok.next()?;
            (mezok.next().is_none() && !nev.is_empty()).then_some((azonosito, email, gaia))
        })
        .map(|(azonosito, _, _)| azonosito.to_ascii_lowercase())
        .collect();
    if nevek.is_empty() {
        return HashMap::new();
    }
    sorok
        .iter()
        .filter(|sor| sor.mappa == mappa && !sor.rejtett)
        .filter_map(|sor| {
            let nev = sor.ut.file_name()?.to_str()?;
            let arcok = dokumentum
                .section(nev)
                .and_then(|szakasz| szakasz.get("faces"))
                .map(|ertek| arc_adat(ertek, &nevek))
                .unwrap_or_default();
            (arcok.latott() > 0).then(|| (sor.ut.clone(), arcok))
        })
        .collect()
}

/// A PicasaPy `parse_faces` elfogadási szabálya: rect64 és 1..16 jegyű hex azonosító.
fn arc_adat(ertek: &str, nevek: &HashSet<String>) -> ArcAdat {
    let mut arcok = ArcAdat::default();
    for bejegyzes in ertek.split(';') {
        let Some((teglalap, azonosito)) = bejegyzes.split_once(',') else {
            continue;
        };
        let Some(kod) = teglalap
            .strip_prefix("rect64(")
            .and_then(|resz| resz.strip_suffix(')'))
        else {
            continue;
        };
        if !(1..=16).contains(&kod.len())
            || !kod.bytes().all(|jel| jel.is_ascii_hexdigit())
            || !(1..=16).contains(&azonosito.len())
            || !azonosito.bytes().all(|jel| jel.is_ascii_hexdigit())
        {
            continue;
        }
        if nevek.contains(&azonosito.to_ascii_lowercase()) {
            arcok.megnevezett += 1;
        } else {
            arcok.megnevezetlen += 1;
        }
    }
    arcok
}

/// Érvényes-e a kép helyadata: az ini geocímkéje vagy az EXIF pár, tartományon belül (#974).
pub(crate) fn helyadat_ervenyes(geotag_ini: Option<&str>, exif: Option<(f64, f64)>) -> bool {
    pr_meta::gps::parse_geotag(geotag_ini).is_some()
        || exif.is_some_and(|(szelesseg, hosszusag)| {
            pr_meta::gps::GeoPoint::new(szelesseg, hosszusag).is_some()
        })
}

fn jellemzok(sor: &KepBongeszesiSor, masodpeldany: bool, arcok: ArcAdat) -> KepJellemzok {
    KepJellemzok {
        csillag: sor.csillag,
        arcok,
        masodpeldany,
        helyadat: helyadat_ervenyes(sor.geotag_ini.as_deref(), sor.exif_lat.zip(sor.exif_lon)),
        fajta: match sor.kind.as_str() {
            "video" => Fajta::Video,
            "raw" => Fajta::Nyers,
            _ => Fajta::Foto,
        },
    }
}

/// A modell a képet a mappa és a név szövegével azonosítja.
fn kulcs(ut: &Path) -> (String, String) {
    let szoveg = |resz: Option<&std::ffi::OsStr>| {
        resz.map_or_else(String::new, |r| r.to_string_lossy().into_owned())
    };
    (
        szoveg(ut.parent().map(Path::as_os_str)),
        szoveg(ut.file_name()),
    )
}

fn szurheto(ut: &Path, jellemzok: KepJellemzok) -> SzurhetoKep {
    let (mappa, nev) = kulcs(ut);
    SzurhetoKep {
        mappa,
        nev,
        jellemzok,
    }
}

/// A modell látható képeit visszafordítja útvonalakra.
fn modell_szerint(
    szuro: &SzuroAllapot,
    konyvtar: &Konyvtar,
    talalat_utak: &[PathBuf],
) -> HashSet<PathBuf> {
    // bekapcsolt gomb nélkül a modell a jellemzőket nem olvassa
    let alap = KepJellemzok {
        csillag: false,
        arcok: ArcAdat::default(),
        fajta: Fajta::Foto,
        masodpeldany: false,
        helyadat: false,
    };
    let talalatok: Vec<SzurhetoKep> = talalat_utak
        .iter()
        .map(|ut| szurheto(ut, konyvtar.jellemzok.get(ut).copied().unwrap_or(alap)))
        .collect();
    let mut utak: HashMap<(String, String), Vec<&PathBuf>> = HashMap::new();
    for ut in konyvtar.jellemzok.keys().chain(talalat_utak) {
        utak.entry(kulcs(ut)).or_default().push(ut);
    }
    szuro
        .lathato(&konyvtar.kepek, &talalatok)
        .into_iter()
        .filter_map(|kep| utak.get(&(kep.mappa.clone(), kep.nev.clone())))
        .flatten()
        .map(|ut| (*ut).clone())
        .collect()
}

#[cfg(test)]
#[path = "kereso_szal_tesztek.rs"]
mod tesztek;
