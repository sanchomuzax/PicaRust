//! Képek küldése e-mailben (#983), a PicasaPy `email_controller.py`, `email_send_flow.py` és
//! `mailer/command.py` szerint: mi kerül a levélbe, hogyan készülnek el a mellékletek, és hogyan
//! indul a levelező. A felületi oldal a `level_felulet.rs`.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use crate::exportalas::{Beallitasok, MinosegFokozat};

/// Ennél TÖBB kép elküldése előtt kérdez a program (PicasaPy `MEGEROSITES_HATAR`).
pub(crate) const MEGEROSITES_HATAR: usize = 20;
/// A mellékletek leghosszabb oldala képpontban: a PicasaPy `EMAIL_SIZE_DEFAULT`-ja. A
/// Beállítások E-mail füle még nincs kész, ezért ez a beállított méret.
pub(crate) const ALAPMERET: u32 = 480;
/// A PicasaPy előkészítés jelzése a közös sávban, amíg a levél elindul.
pub(crate) const ELKESZITES: &str = "Mellékletek előkészítése…";

const NINCS_LEVELEZO: &str = "Nem található levelezőprogram.";
const MELLEKLET_NELKUL: &str = "Nem található csatolmányt támogató levelezőprogram; üres \
     levél nyílik, a képek csatolása nélkül.";
const NINCS_MELLEKLET: &str = "A mellékleteket nem sikerült előkészíteni.";

const MAPPA_ELOTAG: &str = "picarust-mail-";
/// Ennél frissebb mappához nem nyúlunk: egy másik példány épp küldhet belőle (PicasaPy).
const MASOLAT_MIN_KOR: Duration = Duration::from_secs(3600);

/// Mi látszik a küldéskor: a rács vagy a néző.
pub(crate) enum Nezet {
    Racs { kijelolt: Vec<PathBuf> },
    Nezo { nezett: Option<PathBuf> },
}

/// Mit visz a levél (PicasaPy `sendSelectionByEmail` és `_resolve_records`, futó PicasaPy-n mérve):
/// kijelölés nélkül a rácsban semmit; egyébként a nem üres tálca nyer (megtartott és kijelölt
/// képek). Nézőben a látott kép kell hozzá.
///
/// Egy szándékos eltérés a PicasaPy-tól: ha a nézőben ellapoztak a tálcán lévő képekről, a PicasaPy a
/// rácskijelölés elavult tükrét küldi, nem a látott képet. Itt ilyenkor a megtartott képek és a látott
/// kép mennek, hogy rossz kép ne mehessen el.
pub(crate) fn kuldendo_utak(
    talca: Vec<PathBuf>,
    megtartott: Vec<PathBuf>,
    nezet: Nezet,
) -> Vec<PathBuf> {
    match nezet {
        Nezet::Racs { kijelolt } if kijelolt.is_empty() => Vec::new(),
        Nezet::Racs { kijelolt } if talca.is_empty() => kijelolt,
        Nezet::Racs { .. } => talca,
        Nezet::Nezo { nezett: None } => Vec::new(),
        Nezet::Nezo {
            nezett: Some(nezett),
        } => {
            if talca.contains(&nezett) {
                return talca;
            }
            megtartott.into_iter().chain([nezett]).collect()
        }
    }
}

/// Él-e az E-mail gomb és menüpont: a rácsban kijelölés, a nézőben látott kép kell hozzá, és a
/// rendszernek csatolmányt kell tudnia küldeni (Windowson a MAPI még hiányzik).
pub(crate) fn engedelyezett(nezo_nyitva: bool, nezo_van_celkep: bool, van_kijeloles: bool) -> bool {
    let van_mit = if nezo_nyitva {
        nezo_van_celkep
    } else {
        van_kijeloles
    };
    van_mit && indito().mellekletet_tud_vinni()
}

/// A levél tárgya a képszám szerint (PicasaPy `mail_subject`, magyarul).
pub(crate) fn targy(darab: usize) -> String {
    if darab == 1 {
        "Küldök egy képet".to_owned()
    } else {
        format!("Küldök {darab} képet")
    }
}

/// A levél törzse a képszám szerint (PicasaPy `mail_body`, magyarul).
pub(crate) fn torzs(darab: usize) -> String {
    format!("Ön {darab} képet kapott.\n\n")
}

/// Az `xdg-email` argumentumai: tárgy, törzs és képenként egy csatolt kép. Lista, nem egyetlen
/// sor, ezért a fájlnevek idézés nélkül is átmennek.
pub(crate) fn parancssor(utak: &[PathBuf]) -> Vec<OsString> {
    let mut sor: Vec<OsString> = vec![
        "--utf8".into(),
        "--subject".into(),
        targy(utak.len()).into(),
        "--body".into(),
        torzs(utak.len()).into(),
    ];
    for ut in utak {
        sor.push("--attach".into());
        sor.push(ut.clone().into_os_string());
    }
    sor
}

/// A `mailto:` cím csatolt kép nélkül, a tárgy és a törzs százalékjellel kódolva.
pub(crate) fn mailto_cim(darab: usize) -> String {
    format!(
        "mailto:?subject={}&body={}",
        szazalek_kodolas(&targy(darab)),
        szazalek_kodolas(&torzs(darab))
    )
}

fn szazalek_kodolas(szoveg: &str) -> String {
    let mut kodolt = String::new();
    for bajt in szoveg.bytes() {
        match bajt {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' => {
                kodolt.push(char::from(bajt));
            }
            _ => kodolt.push_str(&format!("%{bajt:02X}")),
        }
    }
    kodolt
}

/// Az `xdg-email` indításának kimenetele.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum XdgEredmeny {
    Elindult,
    NemNulla,
    Hianyzik,
    Hiba(String),
}

/// A cserélhető indítóréteg: a próbák valódi levelezőprogram nélkül futnak.
pub(crate) trait Indito: Send + Sync {
    /// Tud-e a rendszer mellékletet átadni a levelezőnek.
    fn mellekletet_tud_vinni(&self) -> bool;
    fn xdg_email(&self, argumentumok: &[OsString]) -> XdgEredmeny;
    fn cim_megnyitasa(&self, cim: &str) -> Result<(), String>;
    /// Ide kerülnek az elkészített mellékletek mappái.
    fn ideiglenes_gyoker(&self) -> PathBuf {
        std::env::temp_dir()
    }
}

/// A rendszer valódi levelezőindítója.
pub(crate) struct RendszerIndito {
    pub(crate) program: PathBuf,
    /// Ennyit várunk a kilépési kódra (PicasaPy `_XDG_EMAIL_VARAKOZAS_S`).
    pub(crate) varakozas: Duration,
}

impl Indito for RendszerIndito {
    fn mellekletet_tud_vinni(&self) -> bool {
        !cfg!(windows)
    }

    fn xdg_email(&self, argumentumok: &[OsString]) -> XdgEredmeny {
        let mut folyamat = match Command::new(&self.program).args(argumentumok).spawn() {
            Ok(folyamat) => folyamat,
            Err(hiba) if hiba.kind() == std::io::ErrorKind::NotFound => {
                return XdgEredmeny::Hianyzik
            }
            Err(hiba) => return XdgEredmeny::Hiba(hiba.to_string()),
        };
        let hatarido = Instant::now() + self.varakozas;
        loop {
            match folyamat.try_wait() {
                Ok(Some(allapot)) if allapot.success() => return XdgEredmeny::Elindult,
                Ok(Some(_)) => return XdgEredmeny::NemNulla,
                Ok(None) if Instant::now() < hatarido => {
                    std::thread::sleep(Duration::from_millis(50));
                }
                // a levelezőprogram nyitva tartja: a küldés elindultnak számít, a folyamat
                // lezárását külön szál várja meg
                Ok(None) => {
                    std::thread::spawn(move || {
                        if let Err(hiba) = folyamat.wait() {
                            crate::naplo(&format!("xdg-email lezárása: {hiba}"));
                        }
                    });
                    return XdgEredmeny::Elindult;
                }
                Err(hiba) => return XdgEredmeny::Hiba(hiba.to_string()),
            }
        }
    }

    fn cim_megnyitasa(&self, cim: &str) -> Result<(), String> {
        let mut parancs = if cfg!(windows) {
            let mut parancs = Command::new("rundll32");
            parancs.args(["url.dll,FileProtocolHandler", cim]);
            parancs
        } else {
            let program = if cfg!(target_os = "macos") {
                "open"
            } else {
                "xdg-open"
            };
            let mut parancs = Command::new(program);
            parancs.arg(cim);
            parancs
        };
        parancs.spawn().map(|_| ()).map_err(|hiba| hiba.to_string())
    }
}

#[cfg(not(test))]
fn alap_indito() -> Arc<dyn Indito> {
    Arc::new(RendszerIndito {
        program: PathBuf::from("xdg-email"),
        varakozas: Duration::from_secs(5),
    })
}

/// A próbákban alapból semmi sem indulhat el: aki küld, saját indítót ad.
#[cfg(test)]
fn alap_indito() -> Arc<dyn Indito> {
    Arc::new(tesztek::TiltottIndito)
}

#[cfg(test)]
thread_local! {
    static FELULIRT: std::cell::RefCell<Option<Arc<dyn Indito>>> = const { std::cell::RefCell::new(None) };
}

/// A próba a saját indítóját adja meg erre a szálra.
#[cfg(test)]
pub(crate) fn indito_beallit(indito: Arc<dyn Indito>) {
    FELULIRT.with(|felulirt| *felulirt.borrow_mut() = Some(indito));
}

/// A küldéskor használt indító.
pub(crate) fn indito() -> Arc<dyn Indito> {
    #[cfg(test)]
    if let Some(indito) = FELULIRT.with(|felulirt| felulirt.borrow().clone()) {
        return indito;
    }
    alap_indito()
}

/// A levelező indítása a kész mellékletekkel (PicasaPy `_kuldes`). `Err` a hibasávnak szól; a
/// melléklet nélküli visszaesés is az, mert a képek nem mennek el vele.
pub(crate) fn levelezo_inditas(indito: &dyn Indito, utak: &[PathBuf]) -> Result<(), String> {
    match indito.xdg_email(&parancssor(utak)) {
        XdgEredmeny::Elindult => Ok(()),
        XdgEredmeny::NemNulla => Err(NINCS_LEVELEZO.to_owned()),
        XdgEredmeny::Hianyzik => match indito.cim_megnyitasa(&mailto_cim(utak.len())) {
            Ok(()) => Err(MELLEKLET_NELKUL.to_owned()),
            Err(hiba) => {
                crate::naplo(&format!("mailto megnyitása: {hiba}"));
                Err(NINCS_LEVELEZO.to_owned())
            }
        },
        XdgEredmeny::Hiba(hiba) => Err(hiba),
    }
}

/// Az elkészült mellékletek, és hány kép maradt ki.
pub(crate) struct Mellekletek {
    pub(crate) fajlok: Vec<PathBuf>,
    pub(crate) hibas: usize,
}

/// A mellékletek elkészítése ideiglenes mappába (PicasaPy `_keszitsd_elo`): a szerkesztések a
/// kiírt képbe égnek, a kép a beállított méretre kicsinyül. Az eredeti és az ini nem változik.
pub(crate) fn mellekletek_elokeszitese(
    utak: Vec<PathBuf>,
    gyorstar: Option<&Path>,
    gyoker: &Path,
    meret: u32,
) -> Result<Mellekletek, String> {
    let mappa = uj_mappa(gyoker)?;
    let beallitasok = Beallitasok {
        max_meret: (meret > 0).then_some(meret),
        fokozat: MinosegFokozat::Normal,
        sorszamozas: false,
        vizjel: None,
        film_teljes: false,
    };
    let jelentes = crate::exportalas::exportal_indexbol_haladassal(
        utak,
        gyorstar,
        &mappa,
        &beallitasok,
        false,
        &mut |_, _| {},
        crate::naplo,
    );
    for ok in &jelentes.okok {
        crate::naplo(&format!("e-mail előkészítés: {ok}"));
    }
    Ok(Mellekletek {
        fajlok: jelentes.kesz,
        hibas: jelentes.hibas.len(),
    })
}

/// Előkészítés, majd a levelező indítása: ez fut a háttérszálon.
pub(crate) fn elkuld(
    indito: &dyn Indito,
    utak: Vec<PathBuf>,
    gyorstar: Option<&Path>,
) -> Result<(), String> {
    let gyoker = indito.ideiglenes_gyoker();
    let mellekletek = mellekletek_elokeszitese(utak, gyorstar, &gyoker, ALAPMERET)?;
    if mellekletek.fajlok.is_empty() {
        return Err(NINCS_MELLEKLET.to_owned());
    }
    levelezo_inditas(indito, &mellekletek.fajlok)?;
    if mellekletek.hibas > 0 {
        return Err(format!(
            "{} kép nem csatolható, a többi a levélben van.",
            mellekletek.hibas
        ));
    }
    Ok(())
}

/// Új, csak a tulajdonosnak olvasható mappa; meglévőt nem használ újra.
fn uj_mappa(gyoker: &Path) -> Result<PathBuf, String> {
    static SORSZAM: AtomicU64 = AtomicU64::new(0);
    let ido = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |ido| ido.as_nanos());
    let mappa = gyoker.join(format!(
        "{MAPPA_ELOTAG}{}-{ido}-{}",
        std::process::id(),
        SORSZAM.fetch_add(1, Ordering::Relaxed)
    ));
    #[cfg(unix)]
    let epito = {
        use std::os::unix::fs::DirBuilderExt;
        let mut epito = std::fs::DirBuilder::new();
        epito.mode(0o700);
        epito
    };
    #[cfg(not(unix))]
    let epito = std::fs::DirBuilder::new();
    epito
        .create(&mappa)
        .map_err(|hiba| format!("{NINCS_MELLEKLET} ({hiba})"))?;
    Ok(mappa)
}

/// Az indulás takarítása háttérszálon (PicasaPy `EmailController.__init__`).
pub(crate) fn regi_masolatok_torlese_hatterben() {
    std::thread::spawn(|| {
        regi_masolatok_torlese(&indito().ideiglenes_gyoker(), SystemTime::now());
    });
}

/// A korábbi küldések egy óránál régebbi másolatai törlődnek (PicasaPy
/// `_torold_regi_mail_masolatok`). Linket nem követ, és csak a saját előtagú mappához nyúl.
pub(crate) fn regi_masolatok_torlese(gyoker: &Path, most: SystemTime) {
    let Ok(bejegyzesek) = std::fs::read_dir(gyoker) else {
        return;
    };
    for bejegyzes in bejegyzesek.flatten() {
        let sajat = bejegyzes
            .file_name()
            .to_string_lossy()
            .starts_with(MAPPA_ELOTAG);
        if !sajat || !bejegyzes.file_type().is_ok_and(|tipus| tipus.is_dir()) {
            continue;
        }
        let regi = bejegyzes
            .metadata()
            .and_then(|adatok| adatok.modified())
            .ok()
            .and_then(|ido| most.duration_since(ido).ok())
            .is_some_and(|kor| kor > MASOLAT_MIN_KOR);
        if regi {
            if let Err(hiba) = std::fs::remove_dir_all(bejegyzes.path()) {
                crate::naplo(&format!("régi e-mail-másolat törlése: {hiba}"));
            }
        }
    }
}

#[cfg(test)]
#[path = "level_tesztek.rs"]
pub(crate) mod tesztek;
