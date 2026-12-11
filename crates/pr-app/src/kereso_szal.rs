//! A keresés háttérszála (#355). Az indexet a keresősávhoz kizárólag ez a szál kérdezi; a
//! felület üzenetet küld, a válasz a többi háttérmunkáéval közös csatornán érkezik. Az indexen
//! az albumfrissítéssel közös sorban dolgozik (`index_sor`).
//!
//! Hogy egy találat látszik-e, azt a `szurogombok` modell dönti el: itt csak az adatai
//! gyűlnek össze az indexből. A bejelölt arcok nincsenek az indexben, ezért az arcadat üres.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};

use pr_index::{Hiba, Index, KepBongeszesiSor};
use pr_scan::fajltipusok::{media_fajta, Fajta};
use pr_thumbs::keresoraszter::{kep_rasztere, nyers_rasztere, RaszterHiba};

use super::{Eredmeny, Mappa};
use crate::szurogombok::{ArcAdat, KepJellemzok, Nezet, SzurhetoKep, SzuroAllapot};
use crate::{index_sor, naplo};

pub enum KeresoKeres {
    /// A bejárás új állapota: az index a következő keresés előtt ehhez igazodik.
    Mappak(Vec<Mappa>),
    /// Az állapotsor adatainak kérése az addig átadott mappaállapot indexéből.
    AllapotAdatok,
    /// A keresősáv állapota; a válasz ugyanezzel a sorszámmal jön.
    Szures { sorszam: u64, szuro: SzuroAllapot },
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
}

struct Kereso {
    index_ut: PathBuf,
    index: Option<Index>,
    konyvtar: Option<Konyvtar>,
}

impl Kereso {
    fn uj(index_ut: PathBuf) -> Self {
        Self {
            index_ut,
            index: None,
            konyvtar: None,
        }
    }

    /// A küldő megszűnéséig fut. A felgyűlt kérések közül csak a legutóbbi számít.
    fn futtat(mut self, be: &Receiver<KeresoKeres>, ki: &Sender<Eredmeny>) {
        while let Ok(elso) = be.recv() {
            let mut mappak = None;
            let mut szures = None;
            let mut adatkeresek = 0;
            for keres in std::iter::once(elso).chain(be.try_iter()) {
                match keres {
                    KeresoKeres::Mappak(uj) => mappak = Some(uj),
                    KeresoKeres::AllapotAdatok => adatkeresek += 1,
                    KeresoKeres::Szures { sorszam, szuro } => szures = Some((sorszam, szuro)),
                }
            }
            if let Some(mappak) = mappak {
                self.frissit(&mappak);
            }
            if adatkeresek > 0 && !self.allapot_adatokat_kuld(ki, adatkeresek) {
                return;
            }
            let Some((sorszam, szuro)) = szures else {
                continue;
            };
            let talalat = self.latszo_utak(&szuro).map_err(|hiba| hiba.to_string());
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

    fn frissit(&mut self, mappak: &[Mappa]) {
        self.konyvtar = None;
        let _sor = index_sor::sorra_var();
        if let Err(hiba) = self.index().and_then(|index| index.frissit(mappak)) {
            naplo(&format!("index-frissitesi hiba a keresonel: {hiba}"));
        }
    }

    /// Hibánál is válaszol, adat nélkül. Hamis, ha már nincs, aki fogadja.
    fn allapot_adatokat_kuld(&mut self, ki: &Sender<Eredmeny>, kerelmek: usize) -> bool {
        let adatok = self
            .index()
            .and_then(|index| super::allapot_adatok(index))
            .map_err(|hiba| naplo(&format!("az allapotsor adatai nem olvashatok: {hiba}")))
            .ok();
        ki.send(Eredmeny::AllapotAdatok { adatok, kerelmek })
            .is_ok()
    }

    /// A rácsban látszó képek útvonalai; `None`, ha nincs szűrés.
    fn latszo_utak(&mut self, szuro: &SzuroAllapot) -> Result<Option<HashSet<PathBuf>>, Hiba> {
        if szuro.nezet() == Nezet::Konyvtar {
            return Ok(None);
        }
        // a szűrés törlése fentebb sorban állás nélkül válaszol
        let _sor = index_sor::sorra_var();
        if szuro.gomb().is_some() && self.konyvtar.is_none() {
            let konyvtar = konyvtarat_gyujt(self.index()?)?;
            self.konyvtar = Some(konyvtar);
        }
        let talalat_utak: Vec<PathBuf> = if szuro.keresoszoveg().is_empty() {
            Vec::new()
        } else {
            let index = self.index()?;
            szinindex_feltoltese(index, szuro.keresoszoveg())?;
            let talalatok = index.keres(szuro.keresoszoveg())?;
            talalatok.into_iter().map(|kep| kep.ut).collect()
        };
        let ures = Konyvtar::default();
        let konyvtar = match (&self.konyvtar, szuro.gomb()) {
            (Some(konyvtar), Some(_)) => konyvtar,
            _ => &ures,
        };
        Ok(Some(modell_szerint(szuro, konyvtar, &talalat_utak)))
    }
}

/// A színtoken-képzés és -mentés kizárólag a kereső háttérszálán történik.
fn szinindex_feltoltese(index: &mut Index, kereses: &str) -> Result<(), Hiba> {
    let feldolgozatlan = index.szinre_varo_kepek(kereses)?;
    let mut adag = Vec::with_capacity(32);
    for kep in feldolgozatlan {
        let Some(tokenek) = szintokenek_a_fajlbol(&kep.ut) else {
            continue;
        };
        adag.push((kep, tokenek));
        if adag.len() == 32 {
            index.szintokeneket_tarol(&adag)?;
            adag.clear();
        }
    }
    index.szintokeneket_tarol(&adag)
}

/// `None`: a fájl most nem olvasható, a következő színkeresés újra próbálja. Üres lista: a
/// tartalom nem dekódolható (a PicasaPy üres sora), a fájl változásáig marad.
fn szintokenek_a_fajlbol(ut: &Path) -> Option<Vec<String>> {
    let nyers = media_fajta(ut) == Some(Fajta::Nyers);
    let raszter = if nyers {
        nyers_rasztere(ut)
    } else {
        kep_rasztere(ut)
    };
    match raszter {
        Ok(kep) => Some(
            pr_render::szintokenek(&kep)
                .into_iter()
                .map(str::to_owned)
                .collect(),
        ),
        Err(RaszterHiba::Olvasas(_)) => None,
        Err(RaszterHiba::Tartalom(hiba)) => {
            // a PicasaPy is csak a nyers fájl sikertelen dekódolását naplózza
            if nyers {
                naplo(&format!("a nyers fajl nem sorolható be: {hiba}"));
            }
            Some(Vec::new())
        }
    }
}

fn konyvtarat_gyujt(index: &Index) -> Result<Konyvtar, Hiba> {
    let mut konyvtar = Konyvtar::default();
    for mappa in index.mappak()? {
        for sor in index.kepek_bongeszeshez(&mappa.ut)? {
            let jellemzok = jellemzok(&sor);
            konyvtar.kepek.push(szurheto(&sor.ut, jellemzok));
            konyvtar.jellemzok.insert(sor.ut, jellemzok);
        }
    }
    Ok(konyvtar)
}

fn jellemzok(sor: &KepBongeszesiSor) -> KepJellemzok {
    KepJellemzok {
        csillag: sor.csillag,
        arcok: ArcAdat::default(),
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
