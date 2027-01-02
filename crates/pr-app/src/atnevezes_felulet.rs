//! Az Átnevezés (F2) párbeszéde és végrehajtása (#599), a PicasaPy szerint: F2, Fájl és
//! Kép menü, nézőben a látott képre; névmező, Dátum és Képfelbontás jelölő Példa-mintával,
//! a jelölők állása beállításban marad meg. Végrehajtás háttérszálon, ütközésnél -001-től
//! keres, az ini-szakasz és a kísérők a képpel mozognak; visszavonás nincs.

use super::{athelyezes, bezar, AthelyezesKezelo, Szakasz};
use crate::beallitas_tar;
use crate::fajlmuveletek::{FajlTeendo, FajlTerv, MuveletFajta, UtkozesHazirend, VegrehajtasiTerv};
use crate::felulet::Kezelo;
use crate::mappalista_nezet::TaroltErtek;
use crate::{AppWindow, AthelyezesAllapot, AthelyezesLap};
use slint::ComponentHandle;
use std::{
    io::ErrorKind,
    path::{Path, PathBuf},
    sync::mpsc,
};

#[path = "atnevezes_datum.rs"]
mod datum;

/// A jelölők tárolt állásának kulcsai, a PicasaPy QSettings-kulcsaival egyezően.
const KULCS_DATUM: &str = "RenameUseDate";
const KULCS_MERET: &str = "RenameUseSize";
/// Ennél a hibánál a köteg leáll, mert a többi kép neve sem lenne megtalálható (rename.py).
const KERET_HIBA: &str = "a névkeresés kimerítette a 4096 próbálkozásos keretet";

/// Egy átnevezendő kép a dátum- és méretutótaghoz ismert metaadatokkal.
pub(super) struct Atnevezendo {
    ut: PathBuf,
    datum: Option<String>,
    meret: Option<(u32, u32)>,
}

pub(super) fn szures(uj: &str, regi: &str) -> String {
    if uj.chars().any(|c| "\\/:*?\"<>|".contains(c)) {
        regi.to_owned()
    } else {
        uj.chars().take(200).collect()
    }
}

fn engedelyezett(nev: &str, nyitott: &str, jelolok: (bool, bool)) -> bool {
    !nev.trim().is_empty() && (nev.trim() != nyitott.trim() || jelolok.0 || jelolok.1)
}

/// A Példa sor rögzített mintákkal, mint a PicasaPy `renameSamplePreview`-ja.
fn minta(nev: &str, jelolok: (bool, bool)) -> String {
    if nev.trim().is_empty() {
        return String::new();
    }
    let datum = if jelolok.0 {
        " 08-01-2004 2-30-45 PM"
    } else {
        ""
    };
    let meret = if jelolok.1 { " 640x480" } else { "" };
    format!("Példa: {}{datum}{meret}.jpg", nev.trim())
}

pub(super) fn allapot_frissit(app: &AppWindow, nev: &str) {
    let f = app.global::<AthelyezesAllapot>();
    let jelolok = (f.get_atnevezes_datum(), f.get_atnevezes_meret());
    f.set_atnevezes_engedelyezett(engedelyezett(nev, &f.get_atnevezes_nyitott_nev(), jelolok));
    f.set_atnevezes_minta(minta(nev, jelolok).into());
}

/// A tárolt jelölőállás alkalmazása a nyitott párbeszédre is.
pub(super) fn jelolok_frissit(app: &AppWindow, jelolok: (bool, bool)) {
    let f = app.global::<AthelyezesAllapot>();
    f.set_atnevezes_datum(jelolok.0);
    f.set_atnevezes_meret(jelolok.1);
    if f.get_lap() == AthelyezesLap::Atnevezes {
        allapot_frissit(app, &f.get_atnevezes_nev().clone());
    }
}

/// A területi beállítás választása: Windows a rendszerkultúrát, máshol LC_ALL, LC_TIME, LANG.
fn nyelv_valasztas(
    kornyezet: [Option<String>; 3],
    rendszer: Option<String>,
    windows: bool,
) -> String {
    let kivalasztott = if windows {
        rendszer.filter(|ertek| !ertek.trim().is_empty())
    } else {
        kornyezet
            .into_iter()
            .chain([rendszer])
            .flatten()
            .find(|ertek| !ertek.trim().is_empty())
    };
    kivalasztott
        .map(|ertek| ertek.trim().replace('-', "_"))
        .unwrap_or_else(|| "hu".to_owned())
}

/// Windows a futó felhasználó rövid dátum- és időmintáit is a kultúrából veszi.
#[cfg(windows)]
fn rendszer_beallitas() -> datum::Beallitas {
    match windows_kimenet() {
        Ok(kimenet) => kimenet.beallitas,
        Err(hiba) => {
            crate::naplo(&format!(
                "átnevezés: a Windows rövid formájának lekérdezése nem sikerült: {hiba}"
            ));
            windows_tartalek(windows_rendszer_nyelv().as_deref())
        }
    }
}

#[cfg(windows)]
struct WindowsKimenet {
    beallitas: datum::Beallitas,
    /// A Windows saját szövege a próba dátumára.
    #[cfg(test)]
    minta: String,
}

#[cfg(windows)]
fn windows_kimenet() -> Result<WindowsKimenet, String> {
    use crate::elso_inditas::meghajtok::powershell_kimenet;
    const PARANCS: &str = "[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false); $ci = [Globalization.CultureInfo]::CurrentCulture; $d = $ci.DateTimeFormat; $dp = [regex]::Replace($d.ShortDatePattern, '(?<!y)yy(?!y)', 'yyyy'); $tp = [regex]::Replace($d.ShortTimePattern, '(?<!m)(\\W?)(m{1,2})(?!m)', '$1$2$1ss', 1); $sample = [datetime]::ParseExact('2004-08-01T14:30:45', \"yyyy-MM-dd'T'HH:mm:ss\", [Globalization.CultureInfo]::InvariantCulture).ToString($dp + ' ' + $tp, $ci); $fields = @($ci.Name, $d.ShortDatePattern, $d.ShortTimePattern, $d.DateSeparator, $d.TimeSeparator, $d.AMDesignator, $d.PMDesignator, ($d.AbbreviatedMonthNames -join [char]30), ($d.MonthNames -join [char]30), ($d.AbbreviatedDayNames -join [char]30), ($d.DayNames -join [char]30), ($d.AbbreviatedMonthGenitiveNames -join [char]30), ($d.MonthGenitiveNames -join [char]30), $sample); [Console]::WriteLine($fields -join [char]31)";
    let kimenet = powershell_kimenet(PARANCS)?;
    let szoveg = String::from_utf8_lossy(&kimenet);
    let mezok: Vec<&str> = szoveg
        .trim_end_matches(['\r', '\n'])
        .split('\x1f')
        .collect();
    if mezok.len() != 14 {
        return Err(format!(
            "a Windows formaválasza {} mezőt tartalmaz",
            mezok.len()
        ));
    }
    let nev = mezok[0];
    let datum = mezok[1];
    let ido = mezok[2];
    let datum_elvalaszto = mezok[3];
    let ido_elvalaszto = mezok[4];
    let delelott = mezok[5];
    let delutan = mezok[6];
    let nevek = |index: usize| mezok[index].split('\x1e').map(str::to_owned).collect();
    let nyelv = nyelv_valasztas([None, None, None], Some(nev.to_owned()), true);
    let beallitas = datum::windows_beallitas(datum::WindowsMinta {
        datum: datum.to_owned(),
        ido: ido.to_owned(),
        datum_elvalaszto: datum_elvalaszto.to_owned(),
        ido_elvalaszto: ido_elvalaszto.to_owned(),
        delelott: delelott.to_owned(),
        delutan: delutan.to_owned(),
        honap_rovid: nevek(7),
        honap_hosszu: nevek(8),
        honap_rovid_ragozott: nevek(11),
        honap_hosszu_ragozott: nevek(12),
        hetnap_rovid: nevek(9),
        hetnap_hosszu: nevek(10),
    })
    .ok_or_else(|| format!("a Windows dátum- vagy időmintája értelmezhetetlen: {nyelv}"))?;
    Ok(WindowsKimenet {
        beallitas,
        #[cfg(test)]
        minta: mezok[13].to_owned(),
    })
}

#[cfg(any(windows, test))]
fn windows_regiszter_nyelv(kimenet: &str) -> Option<String> {
    kimenet.lines().find_map(|sor| {
        let mut mezok = sor.split_whitespace();
        let nev = mezok.next()?;
        (nev.eq_ignore_ascii_case("LocaleName")).then(|| mezok.last().map(str::to_owned))?
    })
}

#[cfg(any(windows, test))]
fn windows_tartalek(nyelv: Option<&str>) -> datum::Beallitas {
    datum::beallitas(nyelv.unwrap_or("C"))
}

#[cfg(windows)]
fn windows_rendszer_nyelv() -> Option<String> {
    use std::process::Command;
    // teljes útvonal: a program mellé tett azonos nevű fájl nem futhat le helyette
    let gyoker =
        std::env::var_os("SystemRoot").map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from);
    let mut parancs = Command::new(gyoker.join("System32").join("reg.exe"));
    parancs.args([
        "query",
        r"HKCU\Control Panel\International",
        "/v",
        "LocaleName",
    ]);
    // CREATE_NO_WINDOW: ne villanjon fel konzolablak
    std::os::windows::process::CommandExt::creation_flags(&mut parancs, 0x0800_0000);
    let kimenet = parancs.output().ok()?;
    if !kimenet.status.success() {
        return None;
    }
    windows_regiszter_nyelv(&String::from_utf8_lossy(&kimenet.stdout))
}

#[cfg(not(windows))]
fn rendszer_beallitas() -> datum::Beallitas {
    let kornyezet = [
        std::env::var("LC_ALL").ok(),
        std::env::var("LC_TIME").ok(),
        std::env::var("LANG").ok(),
    ];
    datum::beallitas(&nyelv_valasztas(kornyezet, None, false))
}

pub(super) struct VegrehajtasEredmeny {
    pub(super) hiba: Option<String>,
    pub(super) celok: Vec<PathBuf>,
    pub(super) parok: Vec<(PathBuf, PathBuf)>,
}

pub(super) struct KijelolesPillanatkep {
    kijelolt: Vec<PathBuf>,
    kurzor: Option<PathBuf>,
    horgony: Option<PathBuf>,
}

/// Megkapta-e a régi nevet ugyanannak az átnevezésnek egy másik képe.
fn ujra_kiosztott(parok: &[(PathBuf, PathBuf)], regi: &Path) -> bool {
    parok.iter().any(|(_, uj)| uj == regi)
}

fn kijeloles_atnevezes_utan(
    fotok: &[crate::munkasok::Foto],
    jelenlegi: &crate::kijeloles::Kijeloles,
    pillanatkep: Option<&KijelolesPillanatkep>,
    parok: &[(PathBuf, PathBuf)],
) -> Option<(Vec<usize>, Option<usize>, Option<usize>)> {
    if parok.is_empty() {
        return None;
    }
    let sorszam = |ut: &Path| fotok.iter().position(|foto| foto.ut == ut);
    let atnevezett_cel = |ut: &Path| {
        parok
            .iter()
            .find(|(regi, _)| regi == ut)
            .filter(|(regi, uj)| {
                // a felszabadult régi nevet a sorozat egy későbbi képe is megkaphatta
                let mas_kapta = pillanatkep.is_some() && ujra_kiosztott(parok, regi);
                (mas_kapta || sorszam(regi).is_none()) && sorszam(uj).is_some()
            })
            .map(|(_, uj)| uj)
    };
    let alap_kijelolt;
    let alap_kurzor;
    let alap_horgony;
    let (kijelolt_utak, kurzor_ut, horgony_ut) = match pillanatkep {
        Some(p) => (&p.kijelolt, p.kurzor.as_ref(), p.horgony.as_ref()),
        None => {
            let ut_indexbol =
                |id: Option<usize>| id.and_then(|i| fotok.get(i).map(|f| f.ut.clone()));
            alap_kijelolt = jelenlegi
                .kijelolt()
                .iter()
                .filter_map(|&id| fotok.get(id).map(|f| f.ut.clone()))
                .collect();
            alap_kurzor = ut_indexbol(jelenlegi.kurzor());
            alap_horgony = ut_indexbol(jelenlegi.horgony());
            (&alap_kijelolt, alap_kurzor.as_ref(), alap_horgony.as_ref())
        }
    };
    let mut cserelt_kijelolt = false;
    let mut idk = Vec::new();
    for ut in kijelolt_utak {
        if let Some(uj_ut) = atnevezett_cel(ut) {
            cserelt_kijelolt = true;
            if let Some(id) = sorszam(uj_ut) {
                idk.push(id);
            }
        } else if let Some(id) = sorszam(ut) {
            idk.push(id);
        }
    }
    let uj_kijelolt = if cserelt_kijelolt {
        idk.sort_unstable();
        idk.dedup();
        idk
    } else {
        jelenlegi.kijelolt().to_vec()
    };
    let mut cserelt_mutato = false;
    let uj_kurzor = match kurzor_ut
        .and_then(|ut| atnevezett_cel(ut))
        .and_then(|uj| sorszam(uj))
    {
        Some(id) => {
            cserelt_mutato = true;
            Some(id)
        }
        None => jelenlegi.kurzor(),
    };
    let uj_horgony = match horgony_ut
        .and_then(|ut| atnevezett_cel(ut))
        .and_then(|uj| sorszam(uj))
    {
        Some(id) => {
            cserelt_mutato = true;
            Some(id)
        }
        None => jelenlegi.horgony(),
    };
    (cserelt_kijelolt || cserelt_mutato).then_some((uj_kijelolt, uj_kurzor, uj_horgony))
}

/// Az alapnév a jelölők utótagjaival; hiányzó metaadatnál az utótag kimarad.
fn torzs(
    alap: &str,
    kep: &Atnevezendo,
    jelolok: (bool, bool),
    beallitas: Option<&datum::Beallitas>,
) -> String {
    let mut reszek = vec![alap.to_owned()];
    if let (true, Some(felvetel), Some(beallitas)) = (jelolok.0, &kep.datum, beallitas) {
        reszek.push(datum::datum_utotag_beallitassal(felvetel, beallitas));
    }
    if let (true, Some((szel, mag))) = (jelolok.1, kep.meret) {
        if szel > 0 && mag > 0 {
            reszek.push(format!("{szel}x{mag}"));
        }
    }
    reszek.join(" ")
}

fn cel_nev(
    alap: &str,
    ut: &Path,
    szabad: &dyn Fn(&Path) -> Result<bool, String>,
) -> Result<String, String> {
    let ext = ut
        .extension()
        .map_or_else(String::new, |e| format!(".{}", e.to_string_lossy()));
    let nev = |torzs: &str| format!("{torzs}{ext}");
    // csak kis- és nagybetűs változásnál Windowson a cél maga a forrás,
    // ezért nem jár sorszám-utótag; máshol a külön létező cél foglalt
    #[cfg(windows)]
    let csak_betu = nev(alap).to_lowercase() == fajlnev(ut).to_lowercase();
    #[cfg(not(windows))]
    let csak_betu = nev(alap) == fajlnev(ut);
    if csak_betu || szabad(&ut.with_file_name(nev(alap)))? {
        return Ok(nev(alap));
    }
    let (gyoker, elso) = alap
        .rsplit_once('-')
        .and_then(|(g, sz)| sz.parse::<u32>().ok().map(|n| (g.to_owned(), n + 1)))
        .unwrap_or_else(|| (alap.to_owned(), 1));
    for szam in elso..4096 {
        let jelolt = format!("{gyoker}-{szam:03}");
        if szabad(&ut.with_file_name(nev(&jelolt)))? {
            return Ok(nev(&jelolt));
        }
    }
    Err(KERET_HIBA.to_owned())
}

fn fajlnev(ut: &Path) -> String {
    ut.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}
/// Végrehajtás háttérszálon; visszaadja a kihagyottak üzenetét és a célutakat.
#[cfg(test)]
fn vegrehajt(
    kepek: &[Atnevezendo],
    alap: &str,
    jelolok: (bool, bool),
) -> (Option<String>, Vec<PathBuf>) {
    let eredmeny = vegrehajt_parokkal(kepek, alap, jelolok);
    (eredmeny.hiba, eredmeny.celok)
}

fn vegrehajt_parokkal(
    kepek: &[Atnevezendo],
    alap: &str,
    jelolok: (bool, bool),
) -> VegrehajtasEredmeny {
    let szabad = |ut: &Path| match ut.symlink_metadata() {
        Ok(_) => Ok(false),
        Err(hiba) if hiba.kind() == ErrorKind::NotFound => Ok(true),
        Err(hiba) => Err(format!("{}: {hiba}", ut.display())),
    };
    // a területi beállítás csak a dátumhoz kell, Windowson folyamatot indít
    let beallitas = jelolok.0.then(rendszer_beallitas);
    let mut kihagyott = Vec::new();
    let mut celok = Vec::new();
    let mut parok = Vec::new();
    for (sorszam, kep) in kepek.iter().enumerate() {
        let ut = &kep.ut;
        let nev = match cel_nev(&torzs(alap, kep, jelolok, beallitas.as_ref()), ut, &szabad) {
            Ok(nev) => nev,
            // a cél ellenőrzésének hibája csak ezt a fájlt hagyja ki, a
            // köteg a következő fájllal folytatódik
            Err(hiba) => {
                crate::naplo(&format!("atnevezes: {}: {hiba}", ut.display()));
                if hiba == KERET_HIBA {
                    for maradek in &kepek[sorszam..] {
                        kihagyott.push(&maradek.ut);
                        if maradek.ut.exists() {
                            celok.push(maradek.ut.clone());
                        }
                    }
                    break;
                }
                kihagyott.push(ut);
                if ut.exists() {
                    celok.push(ut.clone());
                }
                continue;
            }
        };
        let cel = ut.with_file_name(&nev);
        if cel == *ut {
            celok.push(cel);
            continue;
        }
        // árva ini-szakasz célja elutasítva, az idegen adat nem kerül a képre;
        // csak betűt váltó átnevezésnél a kép saját szakasza nem akadály
        let foglalt = if athelyezes::sajat_nev(ut, &cel) {
            athelyezes::mas_szakasz_all(ut, &cel)
        } else {
            pr_ini::iras::van_szakasz(&cel.with_file_name(".picasa.ini"), &nev)
        };
        if foglalt.unwrap_or(true) {
            kihagyott.push(ut);
            if ut.exists() {
                celok.push(ut.clone());
            }
            continue;
        }
        let terv = VegrehajtasiTerv {
            muvelet: MuveletFajta::Athelyezes,
            hazirend: UtkozesHazirend::Atnevezes,
            celmappa: ut.parent().map(PathBuf::from).unwrap_or_default(),
            megall_hibanal: false,
            felosztas_kiserok: None,
            lepesek: vec![FajlTerv {
                forras: ut.clone(),
                teendo: FajlTeendo::Athelyezes,
                celnev: Some(nev),
                cel_ut: Some(cel.clone()),
            }],
        };
        let eredmeny =
            athelyezes::vegrehajt(&terv, &athelyezes::Muveletek::valodi(), &mut |_, _| {});
        if eredmeny.hibas.is_empty() {
            parok.push((ut.clone(), cel.clone()));
            celok.push(cel);
        } else {
            for (forras, hiba) in &eredmeny.hibas {
                crate::naplo(&format!("atnevezes: {}: {hiba}", forras.display()));
            }
            kihagyott.push(ut);
            if ut.exists() {
                celok.push(ut.clone());
            }
        }
    }
    let nevek: Vec<String> = kihagyott.iter().map(|ut| fajlnev(ut)).collect();
    let hiba = (!nevek.is_empty()).then(|| format!("Kihagyva: {}", nevek.join(", ")));
    // a célok a források sorrendjében állnak: a kihagyott képek maradnak, az eltűntek kimaradnak; ha
    // semmi nem változott, az üres lista érintetlenül hagyja a kijelölést
    if kihagyott.len() == kepek.len() {
        celok.clear();
        parok.clear();
    }
    VegrehajtasEredmeny { hiba, celok, parok }
}

pub(super) fn ablak(app: &AppWindow, kezelo: &mut AthelyezesKezelo, kepek: Vec<Atnevezendo>) {
    let f = app.global::<AthelyezesAllapot>();
    let nev = match kepek.as_slice() {
        [egy] => egy
            .ut
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        _ => String::new(),
    };
    f.set_atnevezes_nyitott_nev(nev.clone().into());
    f.set_atnevezes_nev(nev.clone().into());
    f.set_atnevezes_db(i32::try_from(kepek.len()).unwrap_or(0));
    jelolok_frissit(app, kezelo.jelolok);
    allapot_frissit(app, &nev);
    f.set_lap(AthelyezesLap::Atnevezes);
    kezelo.szakasz = Szakasz::Atnevezes(kepek);
}

/// Párbeszédválasz: 0 Mégse, 1 Átnevezés, 4 Dátum-jelölő, 5 Képfelbontás-jelölő.
pub(super) fn valasz(
    kezelo: &mut AthelyezesKezelo,
    app: &AppWindow,
    kepek: Vec<Atnevezendo>,
    kod: i32,
) {
    let f = app.global::<AthelyezesAllapot>();
    let alap = f.get_atnevezes_nev().trim().to_owned();
    match kod {
        4 | 5 => {
            if kod == 4 {
                kezelo.jelolok.0 = !kezelo.jelolok.0;
            } else {
                kezelo.jelolok.1 = !kezelo.jelolok.1;
            }
            jelolok_frissit(app, kezelo.jelolok);
            kezelo.szakasz = Szakasz::Atnevezes(kepek);
        }
        0 => bezar(app),
        _ if !engedelyezett(&alap, &f.get_atnevezes_nyitott_nev(), kezelo.jelolok) => {
            kezelo.szakasz = Szakasz::Atnevezes(kepek);
        }
        _ => {
            bezar(app);
            let jelolok = kezelo.jelolok;
            let (ki, be) = mpsc::channel();
            kezelo.szal = Some(std::thread::spawn(move || {
                let _ = ki.send(vegrehajt_parokkal(&kepek, &alap, jelolok));
            }));
            kezelo.szakasz = Szakasz::AtnevezesVegrehajtas(be);
        }
    }
}

impl Kezelo {
    pub(crate) fn atnevezes_nyitas(&mut self, app: &AppWindow) {
        let utak = {
            let allapot = self.allapot.borrow();
            if app.get_nezo_nyitva() {
                allapot.nezo_celkep_ut().into_iter().collect()
            } else {
                allapot.kijelolt_utak()
            }
        };
        self.atnevezes_nyitas_utak(app, utak);
    }
    pub(crate) fn atnevezes_nyitas_utak(&mut self, app: &AppWindow, utak: Vec<PathBuf>) {
        if !matches!(self.athelyezes.szakasz, Szakasz::Nyugalom) {
            return;
        }
        let nezo = app.get_nezo_nyitva()
            && self
                .allapot
                .borrow()
                .nezo_celkep_ut()
                .is_some_and(|ut| utak.contains(&ut));
        let kepek: Vec<Atnevezendo> = {
            let allapot = self.allapot.borrow();
            utak.into_iter()
                .map(|ut| {
                    let adat = allapot.felirat_adatok().get(ut.as_os_str());
                    Atnevezendo {
                        datum: adat.and_then(|a| a.felveteli_ido.clone()),
                        meret: adat.and_then(|a| match (a.szelesseg, a.magassag) {
                            (Some(szel), Some(mag)) => Some((szel, mag)),
                            _ => None,
                        }),
                        ut,
                    }
                })
                .collect()
        };
        if kepek.is_empty() {
            return;
        }
        if !self.athelyezes.kijeloles_celok.is_empty() {
            // a rács még az előző átnevezés előtti nevet mutatja: azon a képen nincs mit kezdeni
            let elavult = kepek.iter().any(|kep| {
                self.athelyezes.atnevezendo_eredeti_utak.contains(&kep.ut)
                    && !self.athelyezes.kijeloles_celok.contains(&kep.ut)
            });
            if elavult {
                return;
            }
            self.visszaallitas_elvetese();
        }
        self.athelyezes.atnevezendo_eredeti_utak = kepek.iter().map(|kep| kep.ut.clone()).collect();
        self.allapot
            .borrow_mut()
            .sajat_atnevezes_indul(&self.athelyezes.atnevezendo_eredeti_utak);
        self.athelyezes.atnevezes_parok.clear();
        self.athelyezes.modellcsere_pillanatkep = None;
        self.athelyezes.nezo_atnevezes = nezo;
        self.athelyezes.nezo_elhagyva = false;
        // a jelölők tárolt állása az első nyitáskor, háttérszálon töltődik
        if self.athelyezes.jelolo_mentett.is_none() && self.athelyezes.jelolo_betoltes.is_none() {
            match self.gyorstar.clone() {
                Some(gyorstar) => {
                    let (ki, be) = mpsc::channel();
                    let _ = std::thread::spawn(move || {
                        let igaz = |kulcs: &str| {
                            beallitas_tar::ertek(&gyorstar, kulcs)
                                .is_some_and(|ertek| ertek.eq_ignore_ascii_case("true"))
                        };
                        let _ = ki.send((igaz(KULCS_DATUM), igaz(KULCS_MERET)));
                    });
                    self.athelyezes.jelolo_betoltes = Some(be);
                }
                None => self.athelyezes.jelolo_mentett = Some(self.athelyezes.jelolok),
            }
        }
        ablak(app, &mut self.athelyezes, kepek);
    }

    /// Az áthelyezés üteme, a jelölők mentésével és a kijelölés visszaállításával.
    pub(crate) fn atnevezes_utem(&mut self, app: &AppWindow) {
        // a késve kiírt felirat csak a saját átnevezés párjai szerint követi a fájlt (#922)
        let parok = std::mem::take(&mut self.athelyezes.atadando_parok);
        if !parok.is_empty() {
            self.allapot.borrow_mut().sajat_atnevezes_kesz(&parok);
        }
        // az áthelyezés ütemét ütemenként egyszer a felület hívja, így az új album nem vész el
        // kapcsoláskor mentődik, háttérszálon, mint a PicasaPy QSettings-írása
        if self
            .athelyezes
            .jelolo_mentett
            .is_some_and(|mentett| mentett != self.athelyezes.jelolok)
        {
            let jelolok = self.athelyezes.jelolok;
            self.athelyezes.jelolo_mentett = Some(jelolok);
            if let Some(gyorstar) = self.gyorstar.clone() {
                let _ = std::thread::spawn(move || {
                    let _ = beallitas_tar::kiir(
                        &gyorstar,
                        &[
                            (KULCS_DATUM, TaroltErtek::Logikai(jelolok.0)),
                            (KULCS_MERET, TaroltErtek::Logikai(jelolok.1)),
                        ],
                    );
                });
            }
        }
        // a kijelölés a célutakra áll vissza, amint a rács frissülése megérkezik
        if self.athelyezes.kijeloles_celok.is_empty() {
            return;
        }
        if self
            .athelyezes
            .kijeloles_hatarido
            .is_some_and(|hatarido| std::time::Instant::now() > hatarido)
        {
            self.visszaallitas_elvetese();
            return;
        }
        // az elhagyott néző nem nyílik vissza, de a rács kijelölése akkor is az új névre vált
        let elhagyva = self.nezo_kozben_elhagyva(app);
        self.athelyezes.nezo_elhagyva |= elhagyva;
        let nezo_atnevezes = self.athelyezes.nezo_atnevezes;
        let nezo_nyitando = nezo_atnevezes && !self.athelyezes.nezo_elhagyva;
        let (uj_kijeloles, nezo_id) = {
            let allapot = self.allapot.borrow();
            let sorszam = |cel: &PathBuf| allapot.fotok.iter().position(|foto| &foto.ut == cel);
            let parok = &self.athelyezes.atnevezes_parok;
            let kesz = self
                .athelyezes
                .kijeloles_celok
                .iter()
                .all(|cel| sorszam(cel).is_some())
                && parok
                    .iter()
                    .all(|(regi, _)| ujra_kiosztott(parok, regi) || sorszam(regi).is_none());
            if !kesz {
                return; // a rács még nem frissült
            }
            let uj_kijeloles = kijeloles_atnevezes_utan(
                &allapot.fotok,
                &self.kijeloles,
                self.athelyezes.modellcsere_pillanatkep.as_ref(),
                &self.athelyezes.atnevezes_parok,
            );
            let nezo_cel = self
                .athelyezes
                .kijeloles_celok
                .first()
                .filter(|_| nezo_nyitando);
            (uj_kijeloles, nezo_cel.and_then(sorszam))
        };
        self.visszaallitas_elvetese();
        if let Some((idk, kurzor, horgony)) = uj_kijeloles {
            self.kijeloles.kijelol_allapotot(idk, kurzor, horgony);
            self.kijeloles_frissites(app);
        }
        if let Some(id) = nezo_id {
            self.nezett_atnevezve(app, id);
        }
    }

    /// A modellcsere pillanatában olvassa ki a kijelölést, ha egy átnevezett kép eltűnik.
    pub(in crate::felulet) fn atnevezes_modellcsere_elott(
        &mut self,
        mappak: &[crate::munkasok::Mappa],
    ) {
        let folyamatban = matches!(self.athelyezes.szakasz, Szakasz::AtnevezesVegrehajtas(_))
            || !self.athelyezes.kijeloles_celok.is_empty();
        if !folyamatban || self.athelyezes.modellcsere_pillanatkep.is_some() {
            return;
        }
        let allapot = self.allapot.borrow();
        let eredeti_latszik = |ut: &PathBuf| allapot.fotok.iter().any(|foto| &foto.ut == ut);
        let uj_benne_van = |ut: &PathBuf| {
            mappak
                .iter()
                .any(|mappa| mappa.fotok.iter().any(|foto| &foto.ut == ut))
        };
        let regi_eltunt = self
            .athelyezes
            .atnevezendo_eredeti_utak
            .iter()
            .any(|ut| eredeti_latszik(ut) && !uj_benne_van(ut));
        if !regi_eltunt {
            return;
        }
        let ut_indexbol = |index: Option<usize>| {
            index.and_then(|id| allapot.fotok.get(id).map(|foto| foto.ut.clone()))
        };
        self.athelyezes.modellcsere_pillanatkep = Some(KijelolesPillanatkep {
            kijelolt: self
                .kijeloles
                .kijelolt()
                .iter()
                .filter_map(|&id| allapot.fotok.get(id).map(|foto| foto.ut.clone()))
                .collect(),
            kurzor: ut_indexbol(self.kijeloles.kurzor()),
            horgony: ut_indexbol(self.kijeloles.horgony()),
        });
    }

    pub(in crate::felulet) fn van_atnevezes_pillanatkep(&self) -> bool {
        self.athelyezes.modellcsere_pillanatkep.is_some()
    }

    pub(in crate::felulet) fn csere_utani_kijeloles_elvetese(&mut self) {
        if self.athelyezes.modellcsere_pillanatkep.is_some() {
            self.visszaallitas_elvetese();
        }
    }

    fn visszaallitas_elvetese(&mut self) {
        self.athelyezes.kijeloles_celok.clear();
        self.athelyezes.atnevezes_parok.clear();
        self.athelyezes.modellcsere_pillanatkep = None;
        self.athelyezes.atnevezendo_eredeti_utak.clear();
        self.athelyezes.nezo_atnevezes = false;
        self.athelyezes.nezo_elhagyva = false;
    }

    /// A nézőbeli átnevezés után, a rács frissülése előtt bezárta-e a nézőt, vagy másik képre
    /// lapozott-e a felhasználó. Ha a régi név már nincs a rácsban, a váltást a frissülés okozta.
    fn nezo_kozben_elhagyva(&self, app: &AppWindow) -> bool {
        if !self.athelyezes.nezo_atnevezes {
            return false;
        }
        if !app.get_nezo_nyitva() {
            return true;
        }
        let allapot = self.allapot.borrow();
        let eredeti = &self.athelyezes.atnevezendo_eredeti_utak;
        let regi_a_racsban = allapot.fotok.iter().any(|foto| eredeti.contains(&foto.ut));
        let nezett = allapot.nezett.and_then(|id| allapot.fotok.get(id));
        regi_a_racsban && nezett.is_some_and(|foto| !eredeti.contains(&foto.ut))
    }

    /// Fut-e még az átnevezés háttérszála, vagy vár-e az eredménye feldolgozásra.
    #[cfg(test)]
    pub(crate) fn atnevezes_fut(&self) -> bool {
        matches!(self.athelyezes.szakasz, Szakasz::AtnevezesVegrehajtas(_))
    }

    /// A nézőben átnevezett kép nyitva marad; a rács kijelölése útvonal szerint tér vissza.
    fn nezett_atnevezve(&self, app: &AppWindow, id: usize) {
        // a változás már követte az átnevezést (#718); a kép csak akkor nyílik újra, ha a
        // párosítás nem sikerült
        let nyitando = {
            let allapot = self.allapot.borrow();
            allapot.nezett != Some(id) && allapot.nezo_rejtett_hely().is_none()
        };
        if let Some(id) = i32::try_from(id).ok().filter(|_| nyitando) {
            app.invoke_kep_megnyitva(id);
        }
    }
}

#[cfg(test)]
#[path = "atnevezes_felulet_tesztek.rs"]
mod tesztek;
