//! A mentő szál sora (#943, #1135): a szerkesztések és a velük egy sorrendben futó más
//! ini-írások (effektusok beillesztése, csoportos szerkesztés), a mappamozgatás kapuja mögött.

use super::MentesKapu;
use crate::mentesi_ellenorzes::{self, MentesHiba, MentesHibaFaja};
use crate::munkasok::Eredmeny;
use crate::szerkeszto_tar;
use std::collections::HashSet;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex};

/// Amit egy soros tétel a `filters=` kulcsokon átírt: a kép útja, és hogy ez hány mappamozgatás
/// utáni. A szerkesztő ezekre a képekre még a régi láncával kérhet mentést.
pub(crate) type AtirtLancok = Vec<(PathBuf, usize)>;

/// A szál nyilvántartása az átírt láncokról.
type Atirtak = HashSet<(PathBuf, usize)>;

/// Egy más ini-írás a mentések sorában; a kapun maga vár, és az átírt képeket adja vissza.
pub(crate) type SorIras = Box<dyn FnOnce() -> AtirtLancok + Send>;

pub(super) type SzovegMunka = Box<dyn FnOnce(&Path, &str) -> std::io::Result<()> + Send>;

pub(super) struct MentesMunka {
    pub(super) id: usize,
    pub(super) foto: PathBuf,
    pub(super) mentes_sorszam: u64,
    pub(super) lanc: String,
    pub(super) crop: Option<String>,
    pub(super) szoveg: Option<SzovegMunka>,
    /// A kérés idején a kép lemezre mentése folyt: a régi kép láncát nem írjuk ki.
    pub(super) zarolt: bool,
    /// A kérés útja ennyi mappamozgatás utáni (#1135).
    pub(super) ettol: usize,
    /// A lánc, amelyből a szerkesztő a mostanit előállította; nélküle a lánc felülír.
    pub(super) alap: Option<String>,
}

/// A mentő szál sora.
pub(super) enum MentesTetel {
    Mentes(Box<MentesMunka>),
    Iras(SorIras),
}

/// A sorban álló és futó tételek száma a kilépés bevárásához.
#[derive(Default)]
pub(super) struct MentesSzamlalo {
    pub(super) darab: Mutex<usize>,
    pub(super) valtozas: Condvar,
}

impl MentesSzamlalo {
    pub(super) fn befejez(&self) {
        if let Ok(mut darab) = self.darab.lock() {
            *darab = darab.saturating_sub(1);
            self.valtozas.notify_all();
        }
    }
}

/// A szerkesztés hibája, ha a kép lemezre mentése közben jön (#872).
const MENTES_ALATT: &str = "a kép lemezre mentése folyamatban van, a módosítás nem került mentésre";

/// Ami a mentő szálnak a soron kívül kell.
pub(super) struct MentoSzal {
    pub(super) kapu: MentesKapu,
    pub(super) fuggoben: Arc<MentesSzamlalo>,
    pub(super) naplo: Arc<Mutex<Option<PathBuf>>>,
    pub(super) eredmeny_ki: Sender<Eredmeny>,
    #[cfg(test)]
    pub(super) teszt_kapu: super::MentesTesztKapu,
}

impl MentoSzal {
    pub(super) fn fut(self, be: Receiver<MentesTetel>) {
        // halmaz: egy nagy köteg után is olcsó marad
        let mut atirtak = Atirtak::new();
        while let Ok(tetel) = be.recv() {
            match tetel {
                MentesTetel::Mentes(munka) => self.mentes(*munka, &mut atirtak),
                // az összeomló írás eredményét a kérője pótolja, a szál tovább él
                MentesTetel::Iras(iras) => {
                    if let Ok(ujak) = catch_unwind(AssertUnwindSafe(iras)) {
                        atirtak.extend(ujak);
                    }
                }
            }
            self.fuggoben.befejez();
        }
    }

    fn mentes(&self, mut munka: MentesMunka, atirtak: &mut Atirtak) {
        let szoveg = munka.szoveg.take();
        // a Szöveg a `filters=` lánchoz nem nyúl, ezért nem is naplózzuk
        let lancot_ir = szoveg.is_none();
        // a kép feletti mappa mozgatását itt várja ki, és az új útra ír (#1135)
        let irasjog = self.kapu.iras_kezd(&munka.foto, munka.ettol);
        munka.foto = irasjog.ut().to_path_buf();
        #[cfg(test)]
        if let Some((feloldas, elert)) = self.teszt_kapu.lock().ok().and_then(|mut k| k.take()) {
            let _ = elert.send(());
            let _ = feloldas.recv();
        }
        let iras = crate::sajat_iras::SajatIras::kezd(&munka.foto);
        let atirt = lancot_ir && self.atirt_lancra(&mut munka, atirtak);
        // az összeomló mentés hibaként jelenik meg, a szál tovább él (#658)
        let eredmeny = if munka.zarolt {
            Err(MentesHiba::uj(MentesHibaFaja::Egyeb, MENTES_ALATT))
        } else {
            catch_unwind(AssertUnwindSafe(|| mentes_vegrehajtasa(&munka, szoveg))).unwrap_or_else(
                |_| {
                    let szoveg = szerkeszto_tar::OSSZEOMLOTT;
                    Err(MentesHiba::uj(MentesHibaFaja::Egyeb, szoveg))
                },
            )
        };
        if eredmeny.is_ok() && lancot_ir {
            let gyorstar = self.naplo.lock().ok().and_then(|hely| hely.clone());
            if let Some(gyorstar) = gyorstar {
                crate::figyelmezteto_felulet::naplozas(&gyorstar, &munka.foto, Some(&munka.lanc));
            }
        }
        drop(iras);
        drop(irasjog);
        let (eredmeny, faja) = match eredmeny {
            Ok(()) => (Ok(()), MentesHibaFaja::Egyeb),
            Err(hiba) => (Err(hiba.szoveg), hiba.faja),
        };
        let ini = munka.foto.parent().map_or_else(
            || PathBuf::from(".picasa.ini"),
            |mappa| mappa.join(".picasa.ini"),
        );
        // a felület bezárása után is végigmegy a sor: a mögötte álló írás sem veszhet el (#943)
        let _ = self.eredmeny_ki.send(Eredmeny::SzerkesztoMentes {
            id: munka.id,
            foto: munka.foto,
            mentes_sorszam: munka.mentes_sorszam,
            ini,
            eredmeny,
            faja,
            atirt,
        });
    }

    /// Ha a sor más tétele átírta a kép láncát, miközben a szerkesztő a régin dolgozott, a
    /// szerkesztő változása a lemezen lévő láncra kerül. Igaz, ha a kiírandó lánc más lett.
    fn atirt_lancra(&self, munka: &mut MentesMunka, atirtak: &mut Atirtak) -> bool {
        let Some(alap) = munka.alap.as_deref() else {
            return false;
        };
        let ide_tartozik =
            |(ut, ettol): &(PathBuf, usize)| self.kapu.mai_ut(ut, *ettol) == munka.foto;
        if !atirtak.iter().any(ide_tartozik) {
            return false;
        }
        let (Some(mappa), Some(nev)) = (munka.foto.parent(), munka.foto.file_name()) else {
            return false;
        };
        let ini = mappa.join(".picasa.ini");
        let Ok(lemez) = crate::szerkeszto::filters_olvasasa(&ini, &nev.to_string_lossy()) else {
            return false;
        };
        if lemez == alap {
            // a szerkesztő már az átírt láncról indult
            atirtak.retain(|tetel| !ide_tartozik(tetel));
            return false;
        }
        let lanc = rarakas(&lemez, alap, &munka.lanc);
        if lanc == munka.lanc {
            return false;
        }
        munka.crop = crate::felulet::effektus_vagolap_felulet::vagas_tukre(&lanc);
        munka.lanc = lanc;
        true
    }
}

/// Háromoldalú összefésülés tagonként: ami az `alap` láncból a `uj` lánchoz változott, az a
/// `lemez` láncán változik. Azonos nevű tag cseréje helyben marad, a lemez többi tagja megmarad.
fn rarakas(lemez: &str, alap: &str, uj: &str) -> String {
    let tagok = |lanc: &str| -> Vec<String> {
        let tagok = lanc.split(';').filter(|tag| !tag.is_empty());
        tagok.map(str::to_owned).collect()
    };
    let nev = |tag: &str| tag.split('=').next().unwrap_or_default().to_owned();
    let mut hozzaadott = tagok(uj);
    let mut kivett = Vec::new();
    for tag in tagok(alap) {
        match hozzaadott.iter().position(|jelolt| *jelolt == tag) {
            Some(hely) => {
                hozzaadott.remove(hely);
            }
            None => kivett.push(tag),
        }
    }
    let mut eredmeny = tagok(lemez);
    for regi in kivett {
        let csere = hozzaadott
            .iter()
            .position(|tag| nev(tag) == nev(&regi))
            .map(|hely| hozzaadott.remove(hely));
        match csere {
            Some(csere) => match eredmeny.iter().rposition(|tag| nev(tag) == nev(&regi)) {
                Some(hely) => eredmeny[hely] = csere,
                None => eredmeny.push(csere),
            },
            None => {
                if let Some(hely) = eredmeny.iter().rposition(|tag| *tag == regi) {
                    eredmeny.remove(hely);
                }
            }
        }
    }
    eredmeny.extend(hozzaadott);
    eredmeny.iter().map(|tag| format!("{tag};")).collect()
}

/// A lánc és a vágás kiírása a kép `.picasa.ini` szakaszába; előtte az írható mappa és a láncőr
/// (#931).
fn mentes_vegrehajtasa(munka: &MentesMunka, szoveg: Option<SzovegMunka>) -> Result<(), MentesHiba> {
    #[cfg(test)]
    assert!(
        !munka.lanc.contains(szerkeszto_tar::TESZT_OSSZEOMLAS),
        "próbához kért összeomlás"
    );
    let szakasz = munka
        .foto
        .file_name()
        .map(|nev| nev.to_string_lossy().into_owned());
    let (Some(mappa), Some(szakasz)) = (munka.foto.parent(), szakasz) else {
        return Err(MentesHiba::uj(
            MentesHibaFaja::Egyeb,
            "a kép elérési útjából nem állítható elő az ini-szakasz",
        ));
    };
    let ini = mappa.join(".picasa.ini");
    // csak a mappa számít: írható mappában a csak olvasható kép szerkesztése is menthető (#931)
    mentesi_ellenorzes::mappa_ellenorzese(mappa)?;
    // A Szöveg Alkalmaz csak a text és textactive kulcshoz nyúl.
    match szoveg {
        Some(f) => f(&ini, &szakasz),
        None => {
            mentesi_ellenorzes::lanc_ellenorzese(&ini, &szakasz, &munka.lanc)?;
            crate::szerkeszto::filters_mentese(&ini, &szakasz, &munka.lanc, munka.crop.as_deref())
        }
    }
    .map_err(MentesHiba::irasi)
}

#[cfg(test)]
mod tesztek {
    use super::rarakas;

    #[test]
    fn a_szerkeszto_valtozasa_az_atirt_lancra_kerul() {
        // hozzáadás: a beillesztett lánc megmarad, mögé kerül az új tag
        assert_eq!(
            rarakas("sepia=1;", "enhance=1;", "enhance=1;unsharp=1,0.6;"),
            "sepia=1;unsharp=1,0.6;"
        );
        // helyben módosított tag: a lemez azonos nevű tagja cserélődik, a helye marad
        assert_eq!(
            rarakas("fill=1,0.2;sepia=1;", "fill=1,0.2;", "fill=1,0.5;"),
            "fill=1,0.5;sepia=1;"
        );
        // visszavonás: csak a szerkesztő saját tagja tűnik el
        assert_eq!(
            rarakas("sepia=1;bw=1;", "enhance=1;bw=1;", "enhance=1;"),
            "sepia=1;"
        );
        // a lemezen már nem lévő tag elvétele semmit nem töröl
        assert_eq!(rarakas("sepia=1;", "enhance=1;", ""), "sepia=1;");
        // ismétlődő tag (retusálás) darabra számít
        assert_eq!(
            rarakas("sepia=1;", "retouch=a;", "retouch=a;retouch=b;"),
            "sepia=1;retouch=b;"
        );
    }
}
