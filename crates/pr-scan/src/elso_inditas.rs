//! Az első indításkor figyelt mappák listájának felület nélküli modellje.
//!
//! A hívó adja át a platformadatokat és a mappa-lekérdezőket. A modell nem
//! olvas környezetet, beállítást vagy fájlrendszert.

/// A PicasaPy első indítási párbeszédének két választása.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElsoInditasValasztas {
    /// A Dokumentumok, Képek és Asztal mappák létező példányai.
    Szuku,
    /// Windows-meghajtók, illetve Linuxon a home és felhasználói csatolások.
    Szeles,
}

/// A Linuxon felderített csatolás megengedett szülőkönyvtára.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CsatolasiGyoker {
    /// A `/media` alatti csatolások.
    Media,
    /// A `/run/media` alatti csatolások.
    RunMedia,
    /// A `/mnt` és más helyek, amelyeket az első indítás kihagy.
    Mnt,
}

/// Egy, a hívó által már felderített Linux-csatolás.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Csatolas<'a> {
    /// A csatolást tartalmazó szülőkönyvtár típusa.
    pub gyoker: CsatolasiGyoker,
    /// A csatolás teljes útvonala.
    pub utvonal: &'a str,
}

/// A platformfüggő adatok, amelyeket a hívó biztosít.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlatformBemenet<'a> {
    /// A meghajtók a PicasaPy Windows-meghajtó-felderítőjének sorrendjében.
    Windows {
        /// A hívó által átadott home útvonal, PicasaPy szerint a `USERPROFILE` értéke.
        home: &'a str,
        /// A hívó által átadott `USERNAME` érték, ha be van állítva.
        username: Option<&'a str>,
        /// A meghajtók teljes útvonala.
        meghajtok: &'a [&'a str],
    },
    /// A home és a `/media`, valamint `/run/media` alatti csatolások Linuxon.
    Linux {
        /// A hívó által átadott home útvonal, PicasaPy szerint a `$HOME` értéke.
        home: &'a str,
        /// A PicasaPy által felderített csatolási útvonalak.
        csatolasok: &'a [Csatolas<'a>],
    },
}

/// Az XDG felhasználói mappaváltozók értékei.
///
/// Hiányzó vagy üres értéknél a szokásos angol mappanév érvényesül.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct XdgMappak<'a> {
    /// Az `XDG_DOCUMENTS_DIR` értéke.
    pub dokumentumok: Option<&'a str>,
    /// Az `XDG_PICTURES_DIR` értéke.
    pub kepek: Option<&'a str>,
    /// Az `XDG_DESKTOP_DIR` értéke.
    pub asztal: Option<&'a str>,
}

/// A PicasaPy nem tudta feloldani az XDG-útvonalban megadott felhasználót.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TildeFeloldasiHiba;

/// A párbeszéd kihagyásának beállításkulcsa.
pub const KIHAGYAS_BEALLITAS_KULCSA: &str = "startup/skipinitialscan";

/// A választás után beírandó beállításérték.
pub const KIHAGYAS_BEALLITAS_ERTEKE: &str = "true";

/// Megmondja, hogy a PicasaPy beállítása szerint ki kell-e hagyni a kérdést.
///
/// A hiányzó érték alapértéke `false`; az összevetés a teljes érték
/// kisbetűs alakját használja, levágás nélkül.
#[must_use]
pub fn kihagyas_beallitva(ertek: Option<&str>) -> bool {
    let ertek = ertek.unwrap_or("false").to_lowercase();
    matches!(ertek.as_str(), "true" | "1" | "yes")
}

/// Korábbi telepítés találatából számolja ki a migrációjelzést.
///
/// A hívó adja át a felderített telepítések számát, vagy `None`-t, ha a
/// felderítés hibázott. A PicasaPy hibát tiszta telepítésként kezeli.
#[must_use]
pub fn migracio_erzekelt(telepitesek: Option<usize>) -> bool {
    telepitesek.is_some_and(|darab| darab > 0)
}

/// Az első indítás felület nélküli állapota.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ElsoInditasAllapot {
    /// A kérdés akkor kell, ha nincs figyelt mappa és a hívó nem kért kihagyást.
    pub kerdes_szukseges: bool,
    /// Korábbi telepítés találatát a hívó adja át a párbeszéd szövegéhez.
    pub migracio_erzekelve: bool,
}

/// Kiszámítja az első indítás kérdésének és migrációjelzésének állapotát.
///
/// A hívó olvassa ki a `startup/skipinitialscan` értékét és adja át a
/// `kihagyas_beallitva` paraméterben. A migrációs jelzés külön adat: a PicasaPy
/// a kérdés megjelenítésétől függetlenül a korábbi telepítés szövegéhez használja.
#[must_use]
pub fn elso_inditas_allapot(
    figyelt_mappak: &[String],
    kihagyas_beallitva: bool,
    migracio_erzekelve: bool,
) -> ElsoInditasAllapot {
    ElsoInditasAllapot {
        kerdes_szukseges: figyelt_mappak.is_empty() && !kihagyas_beallitva,
        migracio_erzekelve,
    }
}

/// A választáshoz tartozó kezdő figyeltmappa-lista.
///
/// A `mappa_letezik` minden útvonalat már a PicasaPy `Path` alakjára
/// normalizálva kap. A `~` a `home` paraméterből oldódik fel; a PicasaPy a
/// környezetből olvassa ki ugyanezt, éles futásban az értékek megegyeznek. A
/// `felhasznalo_home` a Linux `~név` alakjához adhat home útvonalat. Ha a
/// PicasaPy a tilde alakot nem tudja feloldani, a számítás hibával tér vissza.
///
/// A függvény nem vizsgálja meg a lemezt, és az eredeti sorrendet megőrzi.
#[must_use = "a hívónak kezelnie kell a feloldási hibát"]
pub fn kezdo_mappak(
    valasztas: ElsoInditasValasztas,
    platform: PlatformBemenet<'_>,
    xdg: XdgMappak<'_>,
    mappa_letezik: impl Fn(&str) -> bool,
    felhasznalo_home: impl Fn(&str) -> Option<String>,
) -> Result<Vec<String>, TildeFeloldasiHiba> {
    match (valasztas, platform) {
        (ElsoInditasValasztas::Szeles, PlatformBemenet::Windows { meghajtok, .. }) => Ok(meghajtok
            .iter()
            .map(|utvonal| normalizal(utvonal, true))
            .collect()),
        (ElsoInditasValasztas::Szeles, PlatformBemenet::Linux { home, csatolasok }) => {
            Ok(linux_szeles(home, csatolasok, &mappa_letezik))
        }
        (ElsoInditasValasztas::Szuku, PlatformBemenet::Windows { home, username, .. }) => {
            szuku_mappak(home, username, xdg, true, &mappa_letezik, &felhasznalo_home)
        }
        (ElsoInditasValasztas::Szuku, PlatformBemenet::Linux { home, .. }) => {
            szuku_mappak(home, None, xdg, false, &mappa_letezik, &felhasznalo_home)
        }
    }
}

fn linux_szeles(
    home: &str,
    csatolasok: &[Csatolas<'_>],
    mappa_letezik: &impl Fn(&str) -> bool,
) -> Vec<String> {
    let home = normalizal(home, false);
    let mut mappak = Vec::new();
    if mappa_letezik(&home) {
        mappak.push(home.clone());
    }
    let felhasznalo = linux_mappanev(&home);
    for gyoker in [CsatolasiGyoker::Media, CsatolasiGyoker::RunMedia] {
        for csatolas in csatolasok
            .iter()
            .filter(|csatolas| csatolas.gyoker == gyoker)
        {
            let utvonal = normalizal(csatolas.utvonal, false);
            if !felhasznaloi_csatolas_e(&utvonal, gyoker, felhasznalo)
                || !mappa_letezik(&utvonal)
                || mappak.contains(&utvonal)
            {
                continue;
            }
            mappak.push(utvonal);
        }
    }
    mappak
}

fn felhasznaloi_csatolas_e(utvonal: &str, gyoker: CsatolasiGyoker, felhasznalo: &str) -> bool {
    let szulo = match gyoker {
        CsatolasiGyoker::Media => "/media",
        CsatolasiGyoker::RunMedia => "/run/media",
        CsatolasiGyoker::Mnt => return false,
    };
    let prefix = if felhasznalo.is_empty() {
        format!("{szulo}/")
    } else {
        format!("{szulo}/{felhasznalo}/")
    };
    utvonal
        .strip_prefix(&prefix)
        .is_some_and(|maradek| !maradek.is_empty() && !maradek.contains('/'))
}

fn linux_mappanev(utvonal: &str) -> &str {
    utvonal
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or("")
}

fn szuku_mappak(
    home: &str,
    username: Option<&str>,
    xdg: XdgMappak<'_>,
    windows: bool,
    mappa_letezik: &impl Fn(&str) -> bool,
    felhasznalo_home: &impl Fn(&str) -> Option<String>,
) -> Result<Vec<String>, TildeFeloldasiHiba> {
    let normalizalt_home = normalizal(home, windows);
    let mut mappak = Vec::new();
    for (ertek, alapertelmezett) in [
        (xdg.dokumentumok, "Documents"),
        (xdg.kepek, "Pictures"),
        (xdg.asztal, "Desktop"),
    ] {
        let utvonal = xdg_utvonal(
            home,
            &normalizalt_home,
            username,
            ertek,
            alapertelmezett,
            windows,
            felhasznalo_home,
        )?;
        if mappa_letezik(&utvonal) {
            mappak.push(utvonal);
        }
    }
    Ok(mappak)
}

fn xdg_utvonal(
    nyers_home: &str,
    normalizalt_home: &str,
    username: Option<&str>,
    ertek: Option<&str>,
    alapertelmezett: &str,
    windows: bool,
    felhasznalo_home: &impl Fn(&str) -> Option<String>,
) -> Result<String, TildeFeloldasiHiba> {
    let ertek = ertek.unwrap_or("").trim_matches(picasapy_whitespace);
    if ertek.is_empty() {
        return Ok(utvonal_osszeilleszt(
            normalizalt_home,
            alapertelmezett,
            windows,
        ));
    }
    let kibontott = tilde_felold(
        ertek,
        nyers_home,
        normalizalt_home,
        username,
        windows,
        felhasznalo_home,
    )?;
    let normalizalt = normalizal(&kibontott, windows);
    if ut_abszolut_e(&normalizalt, windows) {
        Ok(normalizalt)
    } else {
        Ok(utvonal_osszeilleszt(
            normalizalt_home,
            &normalizalt,
            windows,
        ))
    }
}

fn picasapy_whitespace(karakter: char) -> bool {
    karakter.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&karakter)
}

fn tilde_felold(
    ertek: &str,
    nyers_home: &str,
    normalizalt_home: &str,
    username: Option<&str>,
    windows: bool,
    felhasznalo_home: &impl Fn(&str) -> Option<String>,
) -> Result<String, TildeFeloldasiHiba> {
    if !ertek.starts_with('~') {
        return Ok(ertek.to_owned());
    }
    let hatarolo = |karakter| karakter == '/' || (windows && karakter == '\\');
    let elvalaszto = ertek
        .char_indices()
        .skip(1)
        .find(|(_, karakter)| hatarolo(*karakter));
    let nev_hossza = elvalaszto.map_or(ertek.len(), |(index, _)| index);
    let nev = &ertek[1..nev_hossza];
    let alap = if nev.is_empty() {
        Some(normalizalt_home.to_owned())
    } else if windows {
        windows_home_nev(nyers_home, nev, username)
    } else {
        felhasznalo_home(nev)
    }
    .ok_or(TildeFeloldasiHiba)?;
    let maradek = elvalaszto
        .map_or("", |(index, _)| &ertek[index..])
        .trim_start_matches(|karakter| karakter == '/' || (windows && karakter == '\\'));
    Ok(utvonal_osszeilleszt(
        &normalizal(&alap, windows),
        maradek,
        windows,
    ))
}

fn normalizal(utvonal: &str, windows: bool) -> String {
    if windows {
        normalizal_windows(utvonal)
    } else {
        normalizal_posix(utvonal)
    }
}

fn normalizal_posix(utvonal: &str) -> String {
    let ket_kezdo_perjel = utvonal.starts_with("//") && !utvonal.starts_with("///");
    let gyoker = if ket_kezdo_perjel {
        "//"
    } else if utvonal.starts_with('/') {
        "/"
    } else {
        ""
    };
    let kezdo_resz = utvonal.trim_start_matches('/');
    let reszek = normalizalt_reszek(kezdo_resz, false);
    osszeilleszt_reszek(gyoker, &reszek, "/")
}

#[derive(Clone)]
struct WindowsUtreszek {
    meghajto: String,
    gyoker: bool,
    reszek: Vec<String>,
    unc: bool,
}

fn windows_utreszek(utvonal: &str) -> WindowsUtreszek {
    let utvonal = utvonal.replace('/', "\\");
    let kezdo_perjelek = utvonal
        .chars()
        .take_while(|karakter| *karakter == '\\')
        .count();
    if kezdo_perjelek >= 2 {
        let maradek = &utvonal[kezdo_perjelek..];
        let reszek = maradek
            .split('\\')
            .filter(|resz| !resz.is_empty())
            .collect::<Vec<_>>();
        if kezdo_perjelek > 2 {
            let mut meghajto = "\\".repeat(kezdo_perjelek);
            if let Some(szerver) = reszek.first() {
                meghajto.push_str(szerver);
            }
            return WindowsUtreszek {
                meghajto,
                gyoker: !reszek.is_empty(),
                reszek: windows_maradek_reszek(&reszek.get(1..).unwrap_or_default().join("\\")),
                unc: true,
            };
        }
        return match reszek.as_slice() {
            [] => WindowsUtreszek {
                meghajto: "\\\\".to_owned(),
                gyoker: false,
                reszek: Vec::new(),
                unc: true,
            },
            [szerver] => {
                let mut meghajto = format!("\\\\{szerver}");
                if utvonal.ends_with('\\') {
                    meghajto.push('\\');
                }
                WindowsUtreszek {
                    meghajto,
                    gyoker: false,
                    reszek: Vec::new(),
                    unc: true,
                }
            }
            [szerver, megosztas, maradek @ ..] => WindowsUtreszek {
                meghajto: format!("\\\\{szerver}\\{megosztas}"),
                gyoker: true,
                reszek: windows_maradek_reszek(&maradek.join("\\")),
                unc: true,
            },
        };
    }

    let bajtok = utvonal.as_bytes();
    if bajtok.len() >= 2 && bajtok[0].is_ascii_alphabetic() && bajtok[1] == b':' {
        let meghajto = utvonal[..2].to_owned();
        let utana = &utvonal[2..];
        let gyoker = utana.starts_with('\\');
        return WindowsUtreszek {
            meghajto,
            gyoker,
            reszek: windows_maradek_reszek(utana),
            unc: false,
        };
    }

    let gyoker = utvonal.starts_with('\\');
    WindowsUtreszek {
        meghajto: String::new(),
        gyoker,
        reszek: windows_maradek_reszek(&utvonal),
        unc: false,
    }
}

fn windows_maradek_reszek(utvonal: &str) -> Vec<String> {
    utvonal
        .split('\\')
        .filter(|resz| !resz.is_empty() && *resz != ".")
        .map(str::to_owned)
        .collect()
}

fn windows_utreszek_szovege(utvonal: &WindowsUtreszek) -> String {
    let mut eredmeny = utvonal.meghajto.clone();
    if utvonal.gyoker && (eredmeny.is_empty() || !eredmeny.ends_with('\\')) {
        eredmeny.push('\\');
    }
    let elvalaszto_kell =
        utvonal.gyoker || eredmeny.is_empty() || (utvonal.unc && eredmeny.len() > 2);
    for (index, resz) in utvonal.reszek.iter().enumerate() {
        if index > 0 || (elvalaszto_kell && !eredmeny.is_empty() && !eredmeny.ends_with('\\')) {
            eredmeny.push('\\');
        }
        eredmeny.push_str(resz);
    }
    if eredmeny.is_empty() {
        ".".to_owned()
    } else {
        eredmeny
    }
}

fn windows_elvalaszto(bajt: u8) -> bool {
    bajt == b'/' || bajt == b'\\'
}

fn windows_splitdrive(utvonal: &str) -> (&str, &str) {
    let bajtok = utvonal.as_bytes();
    if bajtok.len() >= 4
        && windows_elvalaszto(bajtok[0])
        && windows_elvalaszto(bajtok[1])
        && matches!(bajtok[2], b'?' | b'.')
        && windows_elvalaszto(bajtok[3])
    {
        if bajtok[2] == b'?'
            && bajtok.len() >= 8
            && bajtok[4..7].eq_ignore_ascii_case(b"UNC")
            && windows_elvalaszto(bajtok[7])
        {
            let Some(szerver_utana) = bajtok[8..]
                .iter()
                .position(|bajt| windows_elvalaszto(*bajt))
            else {
                return (utvonal, "");
            };
            let megosztas_kezdete = 9 + szerver_utana;
            let Some(megosztas_utana) = bajtok[megosztas_kezdete..]
                .iter()
                .position(|bajt| windows_elvalaszto(*bajt))
            else {
                return (utvonal, "");
            };
            let meghajto_hossza = megosztas_kezdete + megosztas_utana;
            return (&utvonal[..meghajto_hossza], &utvonal[meghajto_hossza..]);
        }
        if let Some(meghajto_hossza) = bajtok[4..]
            .iter()
            .position(|bajt| windows_elvalaszto(*bajt))
        {
            let meghajto_hossza = 4 + meghajto_hossza;
            return (&utvonal[..meghajto_hossza], &utvonal[meghajto_hossza..]);
        }
        return (utvonal, "");
    }
    if bajtok.len() >= 2 && windows_elvalaszto(bajtok[0]) && windows_elvalaszto(bajtok[1]) {
        if let Some(szerver_utana) = bajtok[2..]
            .iter()
            .position(|bajt| windows_elvalaszto(*bajt))
        {
            let megosztas_kezdete = 3 + szerver_utana;
            if let Some(megosztas_utana) = bajtok[megosztas_kezdete..]
                .iter()
                .position(|bajt| windows_elvalaszto(*bajt))
            {
                let meghajto_hossza = megosztas_kezdete + megosztas_utana;
                return (&utvonal[..meghajto_hossza], &utvonal[meghajto_hossza..]);
            }
        }
        return (utvonal, "");
    }
    if bajtok.len() >= 2 && bajtok[1] == b':' {
        return (&utvonal[..2], &utvonal[2..]);
    }
    ("", utvonal)
}

fn windows_ntpath_split(utvonal: &str) -> (&str, &str) {
    let (meghajto, maradek) = windows_splitdrive(utvonal);
    let vagas = maradek
        .bytes()
        .rposition(windows_elvalaszto)
        .map_or(0, |index| index + 1);
    let fej = &maradek[..vagas];
    let basename = &maradek[vagas..];
    let fej_vagva = fej.trim_end_matches(['/', '\\']);
    let fej_vegleges = if fej_vagva.is_empty() { fej } else { fej_vagva };
    (&utvonal[..meghajto.len() + fej_vegleges.len()], basename)
}

fn windows_ntpath_join(konyvtar: &str, nev: &str) -> String {
    let (meghajto, alaput) = windows_splitdrive(konyvtar);
    let (uj_meghajto, uj_ut) = windows_splitdrive(nev);
    if uj_ut
        .as_bytes()
        .first()
        .is_some_and(|bajt| windows_elvalaszto(*bajt))
    {
        let meghajto = if uj_meghajto.is_empty() {
            meghajto
        } else {
            uj_meghajto
        };
        let meghajto = windows_ntpath_join_meghajto(meghajto, alaput, uj_ut);
        return format!("{meghajto}{uj_ut}");
    }
    if !uj_meghajto.is_empty() && !uj_meghajto.eq_ignore_ascii_case(meghajto) {
        return format!("{uj_meghajto}{uj_ut}");
    }
    let meghajto = if uj_meghajto.is_empty() {
        meghajto
    } else {
        uj_meghajto
    };
    let meghajto = windows_ntpath_join_meghajto(meghajto, alaput, uj_ut);
    let mut ut = alaput.to_owned();
    if !uj_ut.is_empty() {
        let ut_vege_elvalaszto = ut
            .as_bytes()
            .last()
            .is_some_and(|bajt| windows_elvalaszto(*bajt));
        let meghajto_bajtok = meghajto.as_bytes();
        let meghajto_unc = meghajto_bajtok.len() >= 2
            && windows_elvalaszto(meghajto_bajtok[0])
            && windows_elvalaszto(meghajto_bajtok[1]);
        let meghajto_elvalaszto_kell = ut.is_empty() && meghajto_unc && !meghajto.ends_with(':');
        if !ut_vege_elvalaszto && (!ut.is_empty() || meghajto_elvalaszto_kell) {
            ut.push('\\');
        }
        ut.push_str(uj_ut);
    }
    format!("{meghajto}{ut}")
}

fn windows_ntpath_join_meghajto<'a>(meghajto: &'a str, alaput: &str, nevut: &str) -> &'a str {
    let bajtok = meghajto.as_bytes();
    if !alaput.is_empty()
        || nevut.is_empty()
        || meghajto.ends_with(':')
        || bajtok.len() <= 2
        || !windows_elvalaszto(bajtok[0])
        || !windows_elvalaszto(bajtok[1])
    {
        return meghajto;
    }
    meghajto
        .strip_suffix('\\')
        .or_else(|| meghajto.strip_suffix('/'))
        .unwrap_or(meghajto)
}

fn windows_home_nev(nyers_home: &str, nev: &str, username: Option<&str>) -> Option<String> {
    let jelenlegi = username?;
    if jelenlegi == nev {
        return Some(nyers_home.to_owned());
    }
    let (konyvtar, basename) = windows_ntpath_split(nyers_home);
    if jelenlegi != basename {
        return None;
    }
    Some(windows_ntpath_join(konyvtar, nev))
}

fn normalizal_windows(utvonal: &str) -> String {
    windows_utreszek_szovege(&windows_utreszek(utvonal))
}

fn normalizalt_reszek(utvonal: &str, windows: bool) -> Vec<&str> {
    utvonal
        .split(|karakter| karakter == '/' || (windows && karakter == '\\'))
        .filter(|resz| !resz.is_empty() && *resz != ".")
        .collect()
}

fn osszeilleszt_reszek(gyoker: &str, reszek: &[&str], elvalaszto: &str) -> String {
    if reszek.is_empty() {
        return if gyoker.is_empty() {
            ".".to_owned()
        } else {
            gyoker.to_owned()
        };
    }
    if gyoker.is_empty() {
        reszek.join(elvalaszto)
    } else if gyoker.ends_with(elvalaszto) {
        format!("{gyoker}{}", reszek.join(elvalaszto))
    } else {
        format!("{gyoker}{elvalaszto}{}", reszek.join(elvalaszto))
    }
}

fn ut_abszolut_e(utvonal: &str, windows: bool) -> bool {
    if !windows {
        return utvonal.starts_with('/');
    }
    let utvonal = windows_utreszek(utvonal);
    !utvonal.meghajto.is_empty() && utvonal.gyoker
}

fn utvonal_osszeilleszt(home: &str, relativ: &str, windows: bool) -> String {
    let home = normalizal(home, windows);
    let relativ = normalizal(relativ, windows);
    if ut_abszolut_e(&relativ, windows) {
        return relativ;
    }
    if !windows {
        if relativ == "." {
            return home;
        }
        if home == "/" {
            return format!("/{relativ}");
        }
        return format!("{}/{}", home.trim_end_matches('/'), relativ);
    }

    let mut home = windows_utreszek(&home);
    let relativ = windows_utreszek(&relativ);
    if relativ.unc {
        return windows_utreszek_szovege(&relativ);
    }
    if !relativ.meghajto.is_empty() {
        if home.meghajto.eq_ignore_ascii_case(&relativ.meghajto) {
            if relativ.gyoker {
                return windows_utreszek_szovege(&relativ);
            }
            home.reszek.extend(relativ.reszek);
            return windows_utreszek_szovege(&home);
        }
        return windows_utreszek_szovege(&relativ);
    }
    if relativ.gyoker {
        if home.meghajto.is_empty() {
            return windows_utreszek_szovege(&relativ);
        }
        return windows_utreszek_szovege(&WindowsUtreszek {
            meghajto: home.meghajto,
            gyoker: true,
            reszek: relativ.reszek,
            unc: home.unc,
        });
    }
    home.reszek.extend(relativ.reszek);
    windows_utreszek_szovege(&home)
}

#[cfg(test)]
#[path = "../tests/adatok/elso_inditas_picasapy.rs"]
mod meresi_mintak;
#[cfg(test)]
#[path = "elso_inditas_tesztek.rs"]
mod tesztek;
#[cfg(test)]
#[path = "elso_inditas_windows_284_tesztek.rs"]
mod windows_284_tesztek;
