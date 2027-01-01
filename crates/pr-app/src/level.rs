//! Képek küldése e-mailben (#983), a PicasaPy `email_controller.py`, `email_send_flow.py` és
//! `mailer/` szerint: mi kerül a levélbe, hogyan készülnek el a mellékletek, és hogyan indul a
//! levelező. A felületi oldal a `level_felulet.rs`, a windowsos küldés a `level_mapi.rs`.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use crate::exportalas::{Beallitasok, MinosegFokozat};

#[path = "level_beallitas.rs"]
pub(crate) mod beallitas;
#[path = "level_kliens.rs"]
mod kliens;
#[path = "level_mapi.rs"]
mod mapi;

pub(crate) use beallitas::LevelBeallitas;

/// Ennél TÖBB kép elküldése előtt kérdez a program (PicasaPy `MEGEROSITES_HATAR`).
pub(crate) const MEGEROSITES_HATAR: usize = 20;
/// A mellékletek leghosszabb oldalának alapértéke képpontban (PicasaPy `EMAIL_SIZE_DEFAULT`).
pub(crate) const ALAPMERET: u32 = 480;
/// A PicasaPy előkészítés jelzése a közös sávban, amíg a levél elindul.
pub(crate) const ELKESZITES: &str = "Mellékletek előkészítése…";
/// A befejezetlen kollázs tilalma (PicasaPy `CollageDraftGuard`, az eredeti Picasa szövege).
pub(crate) const PISZKOZAT: &str = "Ez a kollázs még nem készült el teljesen. A kollázs \
     befejezéséhez (ami a megosztás és a nyomtatás feltétele) kattintson a „Létrehozás” gombra. \
     Megjegyzendő, hogy később bármikor módosíthatja a kollázst, akár még a mentése után is.";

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

/// A küldendő képek, és hogy a rácsban egynél több sor volt-e kijelölve. A méretszabály ezt nézi,
/// nem a küldött képek számát (PicasaPy `email_send_flow.py`, `multi = len(rows) > 1`).
pub(crate) struct Kuldendo {
    pub(crate) utak: Vec<PathBuf>,
    pub(crate) tobb_sor: bool,
}

/// A levelező átvette-e a levelet: a windowsos levélszerkesztőt küldés nélkül is be lehet zárni.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Atadas {
    Atveve,
    Bezarva,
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

/// Él-e az E-mail gomb és menüpont: a rácsban kijelölés, a nézőben látott kép kell hozzá.
pub(crate) fn engedelyezett(nezo_nyitva: bool, nezo_van_celkep: bool, van_kijeloles: bool) -> bool {
    if nezo_nyitva {
        nezo_van_celkep
    } else {
        van_kijeloles
    }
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
    fn xdg_email(&self, argumentumok: &[OsString]) -> XdgEredmeny;
    fn cim_megnyitasa(&self, cim: &str) -> Result<(), String>;
    /// Windowson a levél a MAPI-n megy (PicasaPy `_kuldes_mapi`); `None`: az `xdg-email` útja.
    fn mapi(
        &self,
        _targy: &str,
        _torzs: &str,
        _utak: &[PathBuf],
    ) -> Option<Result<Atadas, String>> {
        None
    }
    /// Az alapértelmezett levelező neve a választó ablakhoz. Háttérszálon hívandó.
    fn levelezo_neve(&self) -> Option<String> {
        None
    }
    /// Ide kerülnek az elkészített mellékletek mappái.
    fn ideiglenes_gyoker(&self) -> PathBuf {
        std::env::temp_dir()
    }
}

/// A rendszer valódi levelezőindítója.
pub(crate) struct RendszerIndito {
    pub(crate) program: PathBuf,
    /// A `mailto:` cím megnyitója (Windowson a `rundll32` nyit).
    pub(crate) nyito: PathBuf,
    /// Ennyit várunk a kilépési kódra (PicasaPy `_XDG_EMAIL_VARAKOZAS_S`).
    pub(crate) varakozas: Duration,
}

/// Elindítja a parancsot, és legfeljebb `varakozas` ideig vár a kilépési kódra. Ha addig nem lép
/// ki (a levelező nyitva tartja), elindultnak számít, a lezárását külön szál várja meg.
fn futtat_varakozva(mut parancs: Command, varakozas: Duration) -> XdgEredmeny {
    let mut folyamat = match parancs.spawn() {
        Ok(folyamat) => folyamat,
        Err(hiba) if hiba.kind() == std::io::ErrorKind::NotFound => return XdgEredmeny::Hianyzik,
        Err(hiba) => return XdgEredmeny::Hiba(hiba.to_string()),
    };
    let hatarido = Instant::now() + varakozas;
    loop {
        match folyamat.try_wait() {
            Ok(Some(allapot)) if allapot.success() => return XdgEredmeny::Elindult,
            Ok(Some(_)) => return XdgEredmeny::NemNulla,
            Ok(None) if Instant::now() < hatarido => {
                std::thread::sleep(Duration::from_millis(50));
            }
            Ok(None) => {
                std::thread::spawn(move || {
                    if let Err(hiba) = folyamat.wait() {
                        crate::naplo(&format!("levelező lezárása: {hiba}"));
                    }
                });
                return XdgEredmeny::Elindult;
            }
            Err(hiba) => return XdgEredmeny::Hiba(hiba.to_string()),
        }
    }
}

impl Indito for RendszerIndito {
    fn xdg_email(&self, argumentumok: &[OsString]) -> XdgEredmeny {
        let mut parancs = Command::new(&self.program);
        parancs.args(argumentumok);
        futtat_varakozva(parancs, self.varakozas)
    }

    fn cim_megnyitasa(&self, cim: &str) -> Result<(), String> {
        let mut parancs = if cfg!(windows) {
            let mut parancs = Command::new("rundll32");
            parancs.args(["url.dll,FileProtocolHandler", cim]);
            parancs
        } else {
            let mut parancs = Command::new(&self.nyito);
            parancs.arg(cim);
            parancs
        };
        parancs.stdin(std::process::Stdio::null());
        match futtat_varakozva(parancs, self.varakozas) {
            XdgEredmeny::Elindult => Ok(()),
            XdgEredmeny::NemNulla => Err("a megnyitó hibával lépett ki".to_owned()),
            XdgEredmeny::Hianyzik => Err("nincs megnyitó program".to_owned()),
            XdgEredmeny::Hiba(hiba) => Err(hiba),
        }
    }

    fn mapi(&self, targy: &str, torzs: &str, utak: &[PathBuf]) -> Option<Result<Atadas, String>> {
        cfg!(windows).then(|| mapi::kuld(targy, torzs, utak))
    }

    fn levelezo_neve(&self) -> Option<String> {
        kliens::rendszer_neve()
    }
}

#[cfg(not(test))]
fn alap_indito() -> Arc<dyn Indito> {
    let nyito = if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    Arc::new(RendszerIndito {
        program: PathBuf::from("xdg-email"),
        nyito: PathBuf::from(nyito),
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
pub(crate) fn levelezo_inditas(indito: &dyn Indito, utak: &[PathBuf]) -> Result<Atadas, String> {
    if let Some(eredmeny) = indito.mapi(&targy(utak.len()), &torzs(utak.len()), utak) {
        return eredmeny;
    }
    match indito.xdg_email(&parancssor(utak)) {
        XdgEredmeny::Elindult => Ok(Atadas::Atveve),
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

/// A befejezetlen kollázs (PicasaPy `draft_state.is_draft_image`): a képnek nincs saját `.cxf`
/// párja, de a mappájában `autosave.cxf` áll.
pub(crate) fn piszkozat_kollazs(ut: &Path) -> bool {
    ut.is_file()
        && !ut.with_extension("cxf").exists()
        && ut
            .parent()
            .is_some_and(|mappa| mappa.join("autosave.cxf").is_file())
}

/// Az elkészült mellékletek, és hány kép maradt ki.
#[derive(Debug)]
pub(crate) struct Mellekletek {
    pub(crate) fajlok: Vec<PathBuf>,
    pub(crate) hibas: usize,
}

/// A mellékletek elkészítése ideiglenes mappába (PicasaPy `_keszitsd_elo`): a szerkesztések a
/// kiírt képbe égnek, a kép a beállított méretre kicsinyül (`0`: eredeti méret), a videóból az
/// első kocka vagy a teljes film megy. Az eredeti és az ini nem változik.
pub(crate) fn mellekletek_elokeszitese(
    utak: Vec<PathBuf>,
    gyorstar: Option<&Path>,
    gyoker: &Path,
    meret: u32,
    teljes_film: bool,
) -> Result<Mellekletek, String> {
    let mappa = uj_mappa(gyoker)?;
    let beallitasok = Beallitasok {
        max_meret: (meret > 0).then_some(meret),
        fokozat: MinosegFokozat::Normal,
        sorszamozas: false,
        vizjel: None,
        film_teljes: teljes_film,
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

/// A küldés előkészítése (PicasaPy `prepareAttachments`): a piszkozat kollázs az egész küldést
/// megállítja, a méretet a beállítás és a kijelölt sorok száma adja. Háttérszálon hívandó.
pub(crate) fn elokeszit(
    indito: &dyn Indito,
    Kuldendo { utak, tobb_sor }: Kuldendo,
    gyorstar: Option<&Path>,
    beallitas: LevelBeallitas,
) -> Result<Mellekletek, String> {
    if utak.iter().any(|ut| piszkozat_kollazs(ut)) {
        return Err(PISZKOZAT.to_owned());
    }
    let meret = beallitas.kuldesi_meret(tobb_sor);
    let gyoker = indito.ideiglenes_gyoker();
    let mellekletek =
        mellekletek_elokeszitese(utak, gyorstar, &gyoker, meret, beallitas.teljes_film)?;
    if mellekletek.fajlok.is_empty() {
        return Err(NINCS_MELLEKLET.to_owned());
    }
    Ok(mellekletek)
}

/// Az elkészült mellékletek átadása a levelezőnek; a kimaradt képeket is jelzi.
pub(crate) fn elindit(indito: &dyn Indito, mellekletek: &Mellekletek) -> Result<(), String> {
    // a bezárt levélszerkesztőben nincs levél, amelyről a kimaradt képeket jelezni lehetne
    let atadas = levelezo_inditas(indito, &mellekletek.fajlok)?;
    if atadas == Atadas::Atveve && mellekletek.hibas > 0 {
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
#[path = "level_elem_tesztek.rs"]
pub(crate) mod elemek;
#[cfg(test)]
#[path = "level_tesztek.rs"]
pub(crate) mod tesztek;
