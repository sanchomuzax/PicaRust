//! A `.picasa.ini` dokumentumok módosítása és atomikus mentése a PicasaPy szabályai szerint.

use std::collections::HashMap;
use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use crate::{
    is_python_whitespace, python_casefold_eq, Encoding, IniDocument, IniError, IniSection,
    LineEnding,
};

/// Ennyiszer játssza újra a módosítást, ha a fájl a betöltés és a mentés között megváltozott.
const MAX_UJRAPROBA: usize = 3;
const CSERE_UJRAPROBAK: u32 = 8; // a zárolt csere újrapróba száma a PicasaPy szerint
const CSERE_VARAKOZAS: Duration = Duration::from_millis(50);
static ATMENETI_SZAMLALO: AtomicU64 = AtomicU64::new(0);

/// Az azonos útvonalra író szálak sorosítására szolgáló zár.
fn utvonal_zar(cel: &Path) -> Arc<Mutex<()>> {
    static NYILVANTARTAS: OnceLock<Mutex<HashMap<PathBuf, Arc<Mutex<()>>>>> = OnceLock::new();
    let kulcs = match (cel.parent(), cel.file_name()) {
        (Some(szulo), Some(nev)) => {
            let abszolut_szulo = fs::canonicalize(szulo).unwrap_or_else(|_| szulo.to_path_buf());
            abszolut_szulo.join(nev)
        }
        _ => cel.to_path_buf(),
    };
    let nyilvantartas = NYILVANTARTAS.get_or_init(|| Mutex::new(HashMap::new()));
    let mut zarolt = match nyilvantartas.lock() {
        Ok(zarolt) => zarolt,
        Err(megmergezett) => megmergezett.into_inner(),
    };
    Arc::clone(
        zarolt
            .entry(kulcs)
            .or_insert_with(|| Arc::new(Mutex::new(()))),
    )
}

/// Egy szakaszsor szövege, sorvége és (kulcs-érték sornál) a kulcsa.
pub(crate) struct SorElem {
    pub(crate) szoveg: String,
    pub(crate) sorveg: LineEnding,
    pub(crate) kulcs: Option<String>,
}

/// Egy szakasz fejlécsora és a sorai, a módosításhoz szerkeszthető alakban.
pub(crate) struct SzakaszSorok {
    pub(crate) fejlec_szoveg: String,
    pub(crate) fejlec_sorveg: LineEnding,
    pub(crate) sorok: Vec<SorElem>,
}

pub(crate) fn szakaszok_gyujtese(dokumentum: &IniDocument) -> Vec<SzakaszSorok> {
    dokumentum
        .sections()
        .map(|szakasz| SzakaszSorok {
            fejlec_szoveg: szakasz.header().text().to_owned(),
            fejlec_sorveg: szakasz.header().ending(),
            sorok: szakasz
                .lines()
                .map(|sor| SorElem {
                    szoveg: sor.text().to_owned(),
                    sorveg: sor.ending(),
                    kulcs: sor.key_value().map(|(kulcs, _)| kulcs.to_owned()),
                })
                .collect(),
        })
        .collect()
}

fn kulcs_egyezik(elem: &SorElem, kulcs: &str) -> bool {
    elem.kulcs
        .as_deref()
        .is_some_and(|jelolt| python_casefold_eq(jelolt, kulcs))
}

/// A sorvég nélküli sort lezárja, hogy a utána következő sor ne ragadjon hozzá.
fn sor_lezar(sorveg: &mut LineEnding, lezaro: LineEnding) {
    if *sorveg == LineEnding::None {
        *sorveg = lezaro;
    }
}

/// A szakasz utolsó sorát lezárja, hogy utána új fejléc kezdődhessen.
fn utolso_sort_lezar(szakasz: &mut SzakaszSorok, sorveg: LineEnding) {
    match szakasz.sorok.last_mut() {
        Some(sor) => sor_lezar(&mut sor.sorveg, sorveg),
        None => sor_lezar(&mut szakasz.fejlec_sorveg, sorveg),
    }
}

/// Beállítja a kulcsot egy meglévő szakaszban: a meglévő sort felülírja, különben az utolsó
/// kulcs-érték sor után beszúrja.
fn szakaszban_beallit(szakasz: &mut SzakaszSorok, kulcs: &str, ertek: &str, sorveg: LineEnding) {
    if let Some(elem) = szakasz
        .sorok
        .iter_mut()
        .find(|elem| kulcs_egyezik(elem, kulcs))
    {
        let kulcs_neve = elem.kulcs.as_deref().unwrap_or(kulcs);
        elem.szoveg = format!("{kulcs_neve}={ertek}");
        return;
    }
    let beszuras = szakasz
        .sorok
        .iter()
        .rposition(|elem| elem.kulcs.is_some())
        .map_or(0, |hely| hely + 1);
    if beszuras > 0 {
        sor_lezar(&mut szakasz.sorok[beszuras - 1].sorveg, sorveg);
    } else {
        sor_lezar(&mut szakasz.fejlec_sorveg, sorveg);
    }
    szakasz.sorok.insert(
        beszuras,
        SorElem {
            szoveg: format!("{kulcs}={ertek}"),
            sorveg,
            kulcs: Some(kulcs.to_owned()),
        },
    );
}

/// Új szakaszt fűz a dokumentum végére; az addigi utolsó sort előbb lezárja.
fn uj_szakasz_hozzafuz(
    bevezeto: &mut [(String, LineEnding)],
    szakaszok: &mut Vec<SzakaszSorok>,
    szakasz_neve: &str,
    kulcs: &str,
    ertek: &str,
    sorveg: LineEnding,
) {
    if let Some(utolso) = szakaszok.last_mut() {
        match utolso.sorok.last_mut() {
            Some(sor) => sor_lezar(&mut sor.sorveg, sorveg),
            None => sor_lezar(&mut utolso.fejlec_sorveg, sorveg),
        }
    } else if let Some((_, utolso_sorveg)) = bevezeto.last_mut() {
        sor_lezar(utolso_sorveg, sorveg);
    }
    szakaszok.push(SzakaszSorok {
        fejlec_szoveg: format!("[{szakasz_neve}]"),
        fejlec_sorveg: sorveg,
        sorok: vec![SorElem {
            szoveg: format!("{kulcs}={ertek}"),
            sorveg,
            kulcs: Some(kulcs.to_owned()),
        }],
    });
}

impl IniDocument {
    /// Üres UTF-8 dokumentum (még nem létező `.picasa.ini`-hez).
    pub fn ures() -> Self {
        Self {
            text: String::new(),
            encoding: Encoding::Utf8,
            bom: false,
            lines: Vec::new(),
            preamble: 0..0,
            sections: Vec::new(),
        }
    }

    /// A dokumentum domináns sorvégjele; sorvégek híján (új fájl) CRLF.
    pub fn sorveg(&self) -> LineEnding {
        self.line_indices()
            .map(|index| self.lines[index].ending)
            .find(|sorveg| *sorveg != LineEnding::None)
            .unwrap_or(LineEnding::CrLf)
    }

    /// Új dokumentum a megadott szakasz és kulcs beállított értékével; hiányzó szakaszt létrehoz.
    pub fn ertek_beallitva(
        &self,
        szakasz_neve: &str,
        kulcs: &str,
        ertek: &str,
    ) -> Result<Self, IniError> {
        let sorveg = self.sorveg();
        let mut bevezeto = self.bevezeto_sorok();
        let mut szakaszok = szakaszok_gyujtese(self);
        match self.szakasz_indexe(szakasz_neve) {
            Some(index) => szakaszban_beallit(&mut szakaszok[index], kulcs, ertek, sorveg),
            None => uj_szakasz_hozzafuz(
                &mut bevezeto,
                &mut szakaszok,
                szakasz_neve,
                kulcs,
                ertek,
                sorveg,
            ),
        }
        dokumentum_ujraepit(self.encoding, self.bom, bevezeto, szakaszok)
    }

    /// Új dokumentum az első egyező kulcs-sor nélkül; üressé váló szakasz eltűnik.
    pub fn kulcs_torolve(&self, szakasz_neve: &str, kulcs: &str) -> Result<Self, IniError> {
        self.kulcs_torolve_altalanos(szakasz_neve, kulcs, false)
    }

    /// Új dokumentum az első egyező kulcs-sor nélkül, a szakaszt üresen is megtartva,
    /// ahogy a csillag levétele után az eredeti Picasa és a PicasaPy is hagyja.
    pub fn kulcs_torolve_szakaszt_megtartva(
        &self,
        szakasz_neve: &str,
        kulcs: &str,
    ) -> Result<Self, IniError> {
        self.kulcs_torolve_altalanos(szakasz_neve, kulcs, true)
    }

    fn kulcs_torolve_altalanos(
        &self,
        szakasz_neve: &str,
        kulcs: &str,
        szakaszt_megtart: bool,
    ) -> Result<Self, IniError> {
        let Some(index) = self.szakasz_indexe(szakasz_neve) else {
            return Ok(self.clone());
        };
        let mut szakaszok = szakaszok_gyujtese(self);
        let sorok = &mut szakaszok[index].sorok;
        let Some(hely) = sorok.iter().position(|elem| kulcs_egyezik(elem, kulcs)) else {
            return Ok(self.clone());
        };
        sorok.remove(hely);
        let szakasz_ures = sorok.iter().all(|elem| {
            elem.kulcs.is_none() && elem.szoveg.trim_matches(is_python_whitespace).is_empty()
        });
        if szakasz_ures && !szakaszt_megtart {
            szakaszok.remove(index);
        }
        dokumentum_ujraepit(self.encoding, self.bom, self.bevezeto_sorok(), szakaszok)
    }

    /// Új dokumentum a `forras` szakasz soraival `nev` néven: a meglévő azonos nevű szakasz
    /// helyén, különben a végén. A sorok szövege és sorvége változatlan, csak a fejlécben
    /// cserélődhet a név (PicasaPy `with_section`).
    pub fn szakasz_beillesztve(&self, forras: IniSection<'_>, nev: &str) -> Result<Self, IniError> {
        let sorveg = self.sorveg();
        let mut bevezeto = self.bevezeto_sorok();
        let mut szakaszok = szakaszok_gyujtese(self);
        let fejlec_szoveg = if forras.name() == nev {
            forras.header().text().to_owned()
        } else {
            format!("[{nev}]")
        };
        let uj = SzakaszSorok {
            fejlec_szoveg,
            fejlec_sorveg: forras.header().ending(),
            sorok: forras
                .lines()
                .map(|sor| SorElem {
                    szoveg: sor.text().to_owned(),
                    sorveg: sor.ending(),
                    kulcs: sor.key_value().map(|(kulcs, _)| kulcs.to_owned()),
                })
                .collect(),
        };
        match self.szakasz_indexe(nev) {
            Some(index) => {
                let kovet_masik = index + 1 < szakaszok.len();
                szakaszok[index] = uj;
                if kovet_masik {
                    utolso_sort_lezar(&mut szakaszok[index], sorveg);
                }
            }
            None => {
                match szakaszok.last_mut() {
                    Some(utolso) => utolso_sort_lezar(utolso, sorveg),
                    None => {
                        if let Some((_, utolso_sorveg)) = bevezeto.last_mut() {
                            sor_lezar(utolso_sorveg, sorveg);
                        }
                    }
                }
                szakaszok.push(uj);
            }
        }
        dokumentum_ujraepit(self.encoding, self.bom, bevezeto, szakaszok)
    }

    /// Új dokumentum, amelyben a `regi` szakasz a helyén, a soraival együtt az `uj` nevet kapja
    /// (PicasaPy `document.py`, `with_renamed_section`). Ha nincs ilyen szakasz, változatlan; az
    /// `uj` néven álló másik szakasz ütközést jelez, nem esik ki csendben. A saját szakasz
    /// kis- és nagybetűs átírása nem ütközés.
    pub fn szakasz_atnevezve(&self, regi: &str, uj: &str) -> Result<Self, IniError> {
        let Some(index) = self.szakasz_indexe(regi) else {
            return Ok(self.clone());
        };
        if self.szakasz_indexe(uj).is_some_and(|masik| masik != index) {
            return Err(IniError::SectionCollision);
        }
        let mut szakaszok = szakaszok_gyujtese(self);
        szakaszok[index].fejlec_szoveg = format!("[{uj}]");
        dokumentum_ujraepit(self.encoding, self.bom, self.bevezeto_sorok(), szakaszok)
    }

    /// A `cel` néven álló, de nem a `forras` szakasszal azonos szakasz nélkül; ha nincs ilyen,
    /// változatlan.
    fn arva_nelkul(&self, forras: &str, cel: &str) -> Result<Self, IniError> {
        match (self.szakasz_indexe(forras), self.szakasz_indexe(cel)) {
            (Some(sajat), Some(arva)) if sajat != arva => self.szakasz_torolve(cel),
            _ => Ok(self.clone()),
        }
    }

    /// Új dokumentum a megnevezett szakasz nélkül; ha nincs ilyen, változatlan.
    pub fn szakasz_torolve(&self, nev: &str) -> Result<Self, IniError> {
        let Some(index) = self.szakasz_indexe(nev) else {
            return Ok(self.clone());
        };
        let mut szakaszok = szakaszok_gyujtese(self);
        szakaszok.remove(index);
        dokumentum_ujraepit(self.encoding, self.bom, self.bevezeto_sorok(), szakaszok)
    }

    pub(crate) fn bevezeto_sorok(&self) -> Vec<(String, LineEnding)> {
        self.preamble()
            .map(|sor| (sor.text().to_owned(), sor.ending()))
            .collect()
    }

    pub(crate) fn szakasz_indexe(&self, nev: &str) -> Option<usize> {
        let mut kisbetus_talalat = None;
        for (index, szakasz) in self.sections.iter().enumerate() {
            let szakasz_neve = &self.text[szakasz.name.clone()];
            if szakasz_neve == nev {
                return Some(index);
            }
            if kisbetus_talalat.is_none() && python_casefold_eq(szakasz_neve, nev) {
                kisbetus_talalat = Some(index);
            }
        }
        kisbetus_talalat
    }
}

/// A szerkesztett sorokból új dokumentumot épít. Latin-1 fájlba nem illő karakternél UTF-8-ra
/// vált, különben az eredeti kódolás marad (a PicasaPy `save_document` szabálya).
pub(crate) fn dokumentum_ujraepit(
    eredeti_kodolas: Encoding,
    bom: bool,
    bevezeto: Vec<(String, LineEnding)>,
    szakaszok: Vec<SzakaszSorok>,
) -> Result<IniDocument, IniError> {
    let mut sorok = Vec::with_capacity(
        bevezeto.len()
            + szakaszok
                .iter()
                .map(|szakasz| 1 + szakasz.sorok.len())
                .sum::<usize>(),
    );
    sorok.extend(bevezeto);
    for szakasz in szakaszok {
        sorok.push((szakasz.fejlec_szoveg, szakasz.fejlec_sorveg));
        for elem in szakasz.sorok {
            sorok.push((elem.szoveg, elem.sorveg));
        }
    }

    let szoveg_hossz = sorok
        .iter()
        .try_fold(0usize, |osszeg, (szoveg, _)| {
            osszeg.checked_add(szoveg.len())
        })
        .ok_or(IniError::LengthOverflow)?;
    let mut szoveg = String::new();
    szoveg
        .try_reserve_exact(szoveg_hossz)
        .map_err(|_| IniError::AllocationFailed)?;

    let mut dokumentum = IniDocument {
        text: szoveg,
        encoding: eredeti_kodolas,
        bom,
        lines: Vec::new(),
        preamble: 0..0,
        sections: Vec::new(),
    };
    let mut bevezeto_vege = 0;
    let mut aktualis_szakasz = None;
    for (sor_szoveg, sorveg) in sorok {
        let kezdet = dokumentum.text.len();
        dokumentum.text.push_str(&sor_szoveg);
        let veg = dokumentum.text.len();
        dokumentum.push_line(
            kezdet..veg,
            sorveg,
            &mut bevezeto_vege,
            &mut aktualis_szakasz,
        )?;
    }
    dokumentum.preamble = 0..bevezeto_vege;
    if dokumentum.encoding == Encoding::Latin1
        && !dokumentum.text.chars().all(|ch| u32::from(ch) <= 0xff)
    {
        dokumentum.encoding = Encoding::Utf8;
    }
    Ok(dokumentum)
}

/// Az olvasási kiindulópont: `.picasa.ini`, ennek hiányában a régi `Picasa.ini`.
///
/// Ez a PicasaPy viselkedése: a `load_or_empty` (`ini/io.py`) a hiányzó `.picasa.ini` helyett a
/// régi fájlt tölti be, és a mappafejléc leírását is ezen át olvassa. Mérve 2026-12-09-én: csak
/// `Picasa.ini`-t tartalmazó mappánál a PicasaPy fejléce a régi fájl leírását adja vissza.
pub fn forras_utvonal(cel: &Path) -> Option<PathBuf> {
    if cel.is_file() {
        return Some(cel.to_path_buf());
    }
    if cel.file_name() == Some(OsStr::new(".picasa.ini")) {
        let regi = cel.with_file_name("Picasa.ini");
        if regi.is_file() {
            return Some(regi);
        }
    }
    None
}

/// Meglévő `.picasa.ini` (vagy `Picasa.ini`) betöltése, hiányzó fájlnál üres dokumentum.
pub fn betolt_vagy_ures(cel: &Path) -> io::Result<IniDocument> {
    let Some(forras) = forras_utvonal(cel) else {
        return Ok(IniDocument::ures());
    };
    let bajtok = fs::read(&forras)?;
    IniDocument::parse(&bajtok).map_err(|hiba| io::Error::new(io::ErrorKind::InvalidData, hiba))
}

/// Zárolási hiba: a hozzáférés nem engedélyezett, vagy Windows megosztási kód (32 és 33).
fn zarolasi_hiba(hiba: &io::Error) -> bool {
    hiba.kind() == io::ErrorKind::PermissionDenied || matches!(hiba.raw_os_error(), Some(32 | 33))
}

/// A pillanatra zárolt cél cseréje a PicasaPy `_replace_temp` szerint: Windowson a nyitott
/// `.picasa.ini` zárolt lehet, ezért nyolcszor újrapróbál, 50 ms-os lépcsőben növekvő
/// várakozással. Más hiba azonnal visszajön.
pub(crate) fn csere_ujraprobalva(
    mut csere: impl FnMut() -> io::Result<()>,
    mut varakozas: impl FnMut(Duration),
) -> io::Result<()> {
    for probalkozas in 1..=CSERE_UJRAPROBAK {
        match csere() {
            Err(hiba) if zarolasi_hiba(&hiba) => varakozas(CSERE_VARAKOZAS * probalkozas),
            eredmeny => return eredmeny,
        }
    }
    csere()
}

/// A cél mellé írt átmeneti fájlon át, átnevezéssel írja ki a bájtokat, így az olvasó sosem lát
/// félig kész fájlt. A `.picasa.ini` cseréje zárolt cél esetén újrapróbál, a `.bak` nem.
fn atomikus_iras(
    cel: &Path,
    bajtok: &[u8],
    zarra_ujraprobal: bool,
    csere: &dyn Fn(&Path, &Path) -> io::Result<()>,
) -> io::Result<()> {
    let szulo = cel.parent().unwrap_or_else(|| Path::new("."));
    let fajlnev = cel
        .file_name()
        .and_then(|nev| nev.to_str())
        .unwrap_or("picasa.ini");
    let sorszam = ATMENETI_SZAMLALO.fetch_add(1, Ordering::Relaxed);
    let atmeneti = szulo.join(format!(".{fajlnev}.tmp.{}.{sorszam}", std::process::id()));

    let eredmeny = (|| -> io::Result<()> {
        let mut fajl = File::create(&atmeneti)?;
        fajl.write_all(bajtok)?;
        fajl.sync_all()?;
        drop(fajl);
        if zarra_ujraprobal {
            csere_ujraprobalva(|| csere(&atmeneti, cel), std::thread::sleep)
        } else {
            csere(&atmeneti, cel)
        }
    })();
    if eredmeny.is_err() {
        let _ = fs::remove_file(&atmeneti);
    }
    eredmeny
}

/// Párhuzamos módosítások ellen védett betöltés, módosítás és atomikus mentés (`.bak` mentéssel).
///
/// Ha a fájl a betöltés és a mentés között megváltozik, frissen újratölt és újrajátssza a
/// `modosit` függvényt, ezért annak mellékhatásmentesnek kell lennie.
pub fn dokumentum_frissit<F>(
    cel: &Path,
    biztonsagi_mentes: bool,
    modosit: F,
) -> io::Result<IniDocument>
where
    F: FnMut(&IniDocument) -> Result<IniDocument, IniError>,
{
    dokumentum_frissit_cserevel(cel, biztonsagi_mentes, modosit, &|a, b| fs::rename(a, b))
}

/// A `dokumentum_frissit` megadható csere függvénnyel, a 6043-as próbához.
pub(crate) fn dokumentum_frissit_cserevel<F>(
    cel: &Path,
    biztonsagi_mentes: bool,
    mut modosit: F,
    csere: &dyn Fn(&Path, &Path) -> io::Result<()>,
) -> io::Result<IniDocument>
where
    F: FnMut(&IniDocument) -> Result<IniDocument, IniError>,
{
    let zar = utvonal_zar(cel);
    let _zarolt = match zar.lock() {
        Ok(zarolt) => zarolt,
        Err(megmergezett) => megmergezett.into_inner(),
    };

    for _ in 0..=MAX_UJRAPROBA {
        let forras = forras_utvonal(cel);
        let eredeti_bajtok = match &forras {
            Some(ut) => Some(fs::read(ut)?),
            None => None,
        };
        let dokumentum = match &eredeti_bajtok {
            Some(bajtok) => IniDocument::parse(bajtok)
                .map_err(|hiba| io::Error::new(io::ErrorKind::InvalidData, hiba))?,
            None => IniDocument::ures(),
        };
        let modositott = modosit(&dokumentum)
            .map_err(|hiba| io::Error::new(io::ErrorKind::InvalidData, hiba))?;

        let mostani_forras = forras_utvonal(cel);
        let mostani_bajtok = match &mostani_forras {
            Some(ut) => Some(fs::read(ut)?),
            None => None,
        };
        if mostani_forras == forras && mostani_bajtok == eredeti_bajtok {
            let bajtok = modositott
                .serialize()
                .map_err(|hiba| io::Error::new(io::ErrorKind::InvalidData, hiba))?;
            if forras.is_none() && bajtok.is_empty() {
                return Ok(modositott);
            }
            if biztonsagi_mentes && cel.is_file() {
                if let Some(nev) = cel.file_name().and_then(|nev| nev.to_str()) {
                    let mentes_utja = cel.with_file_name(format!("{nev}.bak"));
                    let jelenlegi = fs::read(cel)?;
                    atomikus_iras(&mentes_utja, &jelenlegi, false, csere)?;
                }
            }
            atomikus_iras(cel, &bajtok, true, csere)?;
            return Ok(modositott);
        }
    }

    Err(io::Error::other(
        "a .picasa.ini fájl a betöltés és mentés között megváltozott",
    ))
}

/// Egy elbukott művelet visszavonása: a `cel` ini a korábbi bájtjait kapja vissza, és
/// eltűnik, ha előtte nem létezett.
pub fn visszaallit(cel: &Path, elotte: Option<&[u8]>) -> io::Result<()> {
    let zar = utvonal_zar(cel);
    let _zarolt = match zar.lock() {
        Ok(zarolt) => zarolt,
        Err(megmergezett) => megmergezett.into_inner(),
    };
    match elotte {
        Some(bajtok) => atomikus_iras(cel, bajtok, true, &|a, b| fs::rename(a, b)),
        None => match fs::remove_file(cel) {
            Err(hiba) if hiba.kind() == io::ErrorKind::NotFound => Ok(()),
            eredmeny => eredmeny,
        },
    }
}

/// Van-e `nev` nevű szakasz a mappa ini-jében (`.picasa.ini`, ennek híján `Picasa.ini`).
pub fn van_szakasz(ini: &Path, nev: &str) -> io::Result<bool> {
    Ok(betolt_vagy_ures(ini)?.section(nev).is_some())
}

/// Igaz, ha a két név a mappa ini-jében két külön szakaszt jelöl: az `uj` néven ekkor nem a kép
/// saját szakasza áll, csak betűt váltó átnevezésnél sem.
pub fn kulon_szakaszok(ini: &Path, regi: &str, uj: &str) -> io::Result<bool> {
    let dokumentum = betolt_vagy_ures(ini)?;
    let indexek = (
        dokumentum.szakasz_indexe(regi),
        dokumentum.szakasz_indexe(uj),
    );
    Ok(matches!(indexek, (Some(egyik), Some(masik)) if egyik != masik))
}

/// A szakasz-átvitel hibája: melyik írás bukott el, mert a teendő ettől függ.
#[derive(Debug)]
pub enum SzakaszHiba {
    /// A cél ini-jébe nem került be: a szakasz a forrásban maradt.
    CelIras(io::Error),
    /// A cél ini-jében már benne van, de a forrásból nem sikerült törölni.
    ForrasTorles(io::Error),
}

impl std::fmt::Display for SzakaszHiba {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::CelIras(hiba) => write!(f, "a célmappa .picasa.ini írása nem sikerült: {hiba}"),
            Self::ForrasTorles(hiba) => {
                write!(f, "a forrásmappa .picasa.ini írása nem sikerült: {hiba}")
            }
        }
    }
}

impl std::error::Error for SzakaszHiba {}

/// A `forras_nev` szakaszt a forrás ini-jéből a célébe viszi `cel_nev` néven: előbb a célba
/// írja, és csak utána törli a forrásból (a PicasaPy `move_photo` sorrendje, mert a fordított
/// sorrend bukásnál elveszítené a beállításokat). Hamis, ha a forrásban nincs ilyen szakasz; ekkor
/// egyik fájlhoz sem nyúl.
pub fn szakasz_atvitel(
    forras_ini: &Path,
    cel_ini: &Path,
    forras_nev: &str,
    cel_nev: &str,
) -> Result<bool, SzakaszHiba> {
    if !van_szakasz(forras_ini, forras_nev).map_err(SzakaszHiba::CelIras)? {
        return Ok(false);
    }
    if forras_ini == cel_ini {
        // átnevezés ugyanabban a mappában: egyetlen írás, így a `.bak` az eredeti állapot
        dokumentum_frissit(cel_ini, true, |ini| {
            ini.szakasz_atnevezve(forras_nev, cel_nev)
        })
        .map_err(SzakaszHiba::CelIras)?;
        return Ok(true);
    }
    dokumentum_frissit(cel_ini, true, |cel| {
        // minden próbálkozásnál frissen olvasva: a párhuzamos író módosítása is átmegy
        let forras = betolt_vagy_ures(forras_ini).map_err(|_| IniError::AllocationFailed)?;
        match forras.section(forras_nev) {
            Some(szakasz) => cel.szakasz_beillesztve(szakasz, cel_nev),
            None => Ok(cel.clone()),
        }
    })
    .map_err(SzakaszHiba::CelIras)?;
    dokumentum_frissit(forras_ini, true, |forras| {
        forras.szakasz_torolve(forras_nev)
    })
    .map_err(SzakaszHiba::ForrasTorles)?;
    Ok(true)
}

/// Egy `szakasz_masol` visszavonásához szükséges állapot.
pub struct SzakaszMasolat {
    cel_ini: PathBuf,
    cel_nev: String,
    elotte: IniDocument,
    volt: bool,
}

impl SzakaszMasolat {
    /// Csak a beírt szakaszt veszi vissza, a párhuzamos író egyéb módosítása megmarad; a most
    /// született ini eltűnik.
    pub fn visszavon(&self) -> io::Result<()> {
        celt_visszaallit(&self.cel_ini, &self.cel_nev, &self.elotte, self.volt)
    }
}

/// A forrás `.picasa.ini`-szakaszát a célba másolja, a forrás megtartásával.
///
/// `None`, ha nincs forrásszakasz, vagy a célmappában már van azonos nevű (azt nem írja felül).
pub fn szakasz_masol(
    forras_ini: &Path,
    cel_ini: &Path,
    forras_nev: &str,
    cel_nev: &str,
) -> io::Result<Option<SzakaszMasolat>> {
    let forras = betolt_vagy_ures(forras_ini)?;
    let Some(szakasz) = forras.section(forras_nev) else {
        return Ok(None);
    };
    let volt = cel_ini.is_file();
    let elotte = betolt_vagy_ures(cel_ini)?;
    if elotte.section(cel_nev).is_some() {
        return Ok(None);
    }
    dokumentum_frissit(cel_ini, true, |cel| {
        if cel.section(cel_nev).is_some() {
            Ok(cel.clone())
        } else {
            cel.szakasz_beillesztve(szakasz, cel_nev)
        }
    })?;
    Ok(Some(SzakaszMasolat {
        cel_ini: cel_ini.to_path_buf(),
        cel_nev: cel_nev.to_owned(),
        elotte,
        volt,
    }))
}

/// A Picasa szövegréteg nyers értékét olvassa ki; üres vagy hiányzó értéknél `None`.
pub fn szovegreteg_olvas(ini: &Path, fajlnev: &str) -> io::Result<Option<String>> {
    Ok(betolt_vagy_ures(ini)?
        .section(fajlnev)
        .and_then(|szakasz| szakasz.get("text"))
        .filter(|ertek| !ertek.is_empty())
        .map(str::to_owned))
}

/// A szövegréteg egy mappa képeinek szakaszába, egyetlen írással: a mentés a köteg előtti állapot.
pub fn szovegreteg_ir(ini: &Path, nevek: &[&str], ertek: &str, hash: &str) -> io::Result<()> {
    dokumentum_frissit(ini, true, |dokumentum| {
        nevek.iter().try_fold(dokumentum.clone(), |uj, nev| {
            uj.ertek_beallitva(nev, "text", ertek)?
                .ertek_beallitva(nev, "textactive", "1")?
                .ertek_beallitva(nev, "backuphash", hash)
        })
    })
    .map(drop)
}

/// Mint a `szakasz_atvitel`, de ha a forrásból nem törölhető, a célból is visszaveszi: a célnéven
/// korábban álló szakasz visszakerül, a most született ini eltűnik (PicasaPy `original_ini.py`
/// `_undo`). A megőrzött eredetik ini-jéhez, ahol az egész átvitel visszagörgethető.
pub fn szakasz_atvitel_vagy_semmi(
    forras_ini: &Path,
    cel_ini: &Path,
    forras_nev: &str,
    cel_nev: &str,
) -> Result<bool, SzakaszHiba> {
    let cel_volt = cel_ini.is_file();
    let elotte = betolt_vagy_ures(cel_ini).map_err(SzakaszHiba::CelIras)?;
    if forras_ini == cel_ini {
        // a célnéven álló árva szakasz itt kiesik, mert a megőrzött eredetinek nincs hozzá fájlja
        // (PicasaPy `original_ini.py`, `_dropped_stale`)
        if elotte.section(forras_nev).is_none() {
            return Ok(false);
        }
        dokumentum_frissit(cel_ini, true, |ini| {
            ini.arva_nelkul(forras_nev, cel_nev)?
                .szakasz_atnevezve(forras_nev, cel_nev)
        })
        .map_err(SzakaszHiba::CelIras)?;
        return Ok(true);
    }
    let eredmeny = szakasz_atvitel(forras_ini, cel_ini, forras_nev, cel_nev);
    if matches!(eredmeny, Err(SzakaszHiba::ForrasTorles(_))) {
        // a hívó a törlés hibáját kapja; ha a visszavétel is bukik, a szakasz a célban marad
        let _ = celt_visszaallit(cel_ini, cel_nev, &elotte, cel_volt);
    }
    eredmeny
}

fn celt_visszaallit(cel_ini: &Path, nev: &str, elotte: &IniDocument, volt: bool) -> io::Result<()> {
    let utana = dokumentum_frissit(cel_ini, volt, |cel| match elotte.section(nev) {
        Some(szakasz) => cel.szakasz_beillesztve(szakasz, szakasz.name()),
        None => cel.szakasz_torolve(nev),
    })?;
    // a saját, most született fájlunk csak akkor törölhető, ha más közben nem írt bele
    if !volt && utana.serialize().ok() == elotte.serialize().ok() && cel_ini.is_file() {
        fs::remove_file(cel_ini)?;
    }
    Ok(())
}

/// A mappa `[Picasa]/description` értékének beolvasása (`.picasa.ini` vagy `Picasa.ini`).
pub fn mappa_leiras_olvas(mappa: &Path) -> String {
    let cel = mappa.join(".picasa.ini");
    let Ok(dokumentum) = betolt_vagy_ures(&cel) else {
        return String::new();
    };
    dokumentum
        .section("Picasa")
        .and_then(|szakasz| szakasz.get("description"))
        .unwrap_or("")
        .to_owned()
}

/// A mappa `[Picasa]/description` értékének mentése a PicasaPy szerint: egy sorba húzza, a
/// szélső szóközöket levágja, üres szövegnél törli a kulcsot. A mentett szöveget adja vissza.
pub fn mappa_leiras_ir(mappa: &Path, szoveg: &str) -> io::Result<String> {
    let egy_soros: String = szoveg
        .chars()
        .filter(|ch| *ch != '\r' && *ch != '\n')
        .collect();
    let levagott = egy_soros.trim_matches(is_python_whitespace).to_owned();
    let cel = mappa.join(".picasa.ini");
    dokumentum_frissit(&cel, true, |dokumentum| {
        if levagott.is_empty() {
            dokumentum.kulcs_torolve("Picasa", "description")
        } else {
            dokumentum.ertek_beallitva("Picasa", "description", &levagott)
        }
    })?;
    Ok(levagott)
}
