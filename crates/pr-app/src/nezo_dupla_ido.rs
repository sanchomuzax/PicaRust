//! A rendszer dupla kattintási ideje és távolsága a néző kilépéséhez (#874, #1099).
//!
//! A PicasaPy a Qt dupla kattintási idejét és a távolság értékét használja, a távolság
//! Windowson a beállításjegyzékből jön, Linuxon mért 5 képpont (#1099).

/// Ezen kívüli érték hibás olvasásnak számít (a Windows a 200-5000 ms tartományt engedi,
/// a GNOME legalább 100 ms-ot).
#[cfg(any(windows, all(unix, not(target_os = "macos")), test))]
fn tartomanyban(ertek: &str) -> Option<i64> {
    let ms = ertek.trim().parse().ok()?;
    (100..=5000).contains(&ms).then_some(ms)
}

/// A `reg query ... /v DoubleClickSpeed` kimenetének értéke.
#[cfg(any(windows, test))]
fn regiszterbol(kimenet: &str) -> Option<i64> {
    kimenet.lines().find_map(|sor| {
        let mut szavak = sor.split_whitespace();
        if szavak.next()? != "DoubleClickSpeed" {
            return None;
        }
        // a név után a típus (REG_SZ), majd az érték áll
        tartomanyban(szavak.nth(1)?)
    })
}

/// A `gsettings get org.gnome.desktop.peripherals.mouse double-click` kimenetének értéke.
#[cfg(any(all(unix, not(target_os = "macos")), test))]
fn gsettingsbol(kimenet: &str) -> Option<i64> {
    tartomanyban(kimenet)
}

/// A rendszer dupla kattintási ideje ezredmásodpercben; folyamatot indít, háttérszálon hívandó.
#[cfg(windows)]
pub(crate) fn rendszer_ido_ms() -> Option<i64> {
    use std::os::windows::process::CommandExt;
    // teljes útvonal: a program mellé tett azonos nevű fájl nem futhat le helyette
    let gyoker = std::env::var_os("SystemRoot").map_or_else(
        || std::path::PathBuf::from(r"C:\Windows"),
        std::path::PathBuf::from,
    );
    let mut parancs = std::process::Command::new(gyoker.join("System32").join("reg.exe"));
    parancs.args([
        "query",
        r"HKCU\Control Panel\Mouse",
        "/v",
        "DoubleClickSpeed",
    ]);
    // CREATE_NO_WINDOW: ne villanjon fel konzolablak
    parancs.creation_flags(0x0800_0000);
    let kimenet = parancs.output().ok()?;
    if !kimenet.status.success() {
        return None;
    }
    regiszterbol(&String::from_utf8_lossy(&kimenet.stdout))
}

#[cfg(all(unix, not(target_os = "macos")))]
pub(crate) fn rendszer_ido_ms() -> Option<i64> {
    let kimenet = std::process::Command::new("gsettings")
        .args(["get", "org.gnome.desktop.peripherals.mouse", "double-click"])
        .output()
        .ok()?;
    if !kimenet.status.success() {
        return None;
    }
    gsettingsbol(&String::from_utf8_lossy(&kimenet.stdout))
}

#[cfg(not(any(windows, all(unix, not(target_os = "macos")))))]
pub(crate) fn rendszer_ido_ms() -> Option<i64> {
    None
}

/// Ezen kívüli távolság hibás olvasásnak számít (#1099).
#[cfg(any(windows, test))]
fn tavolsag_tartomanyban(ertek: &str) -> Option<i64> {
    let kepepont = ertek.trim().parse().ok()?;
    (1..=100).contains(&kepepont).then_some(kepepont)
}

/// A `reg query "HKCU\Control Panel\Mouse" /v DoubleClickWidth` értéke egészben:
/// a Qt vízszintesen és függőlegesen ezt adja, gyári értéke 4 képpont (#1099).
#[cfg(any(windows, test))]
fn tavolsag_regiszterbol(kimenet: &str) -> Option<i64> {
    kimenet.lines().find_map(|sor| {
        let mut szavak = sor.split_whitespace();
        if szavak.next()? != "DoubleClickWidth" {
            return None;
        }
        tavolsag_tartomanyban(szavak.nth(1)?)
    })
}

/// A rendszer dupla kattintási távolsága képpontban; háttérszálon hívandó (#1099).
#[cfg(windows)]
pub(crate) fn rendszer_tavolsag() -> Option<i64> {
    use std::os::windows::process::CommandExt;
    let gyoker = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    let reg = std::path::PathBuf::from(gyoker)
        .join("System32")
        .join("reg.exe");
    let mut parancs = std::process::Command::new(reg);
    parancs.args([
        "query",
        r"HKCU\Control Panel\Mouse",
        "/v",
        "DoubleClickWidth",
    ]);
    // CREATE_NO_WINDOW: ne villanjon fel konzolablak
    parancs.creation_flags(0x0800_0000);
    let kimenet = parancs.output().ok().filter(|k| k.status.success())?;
    tavolsag_regiszterbol(&String::from_utf8_lossy(&kimenet.stdout))
}

#[cfg(all(unix, not(target_os = "macos")))]
pub(crate) fn rendszer_tavolsag() -> Option<i64> {
    // a futó PicasaPy mért értéke 5 képpont, a GTK beállítása nem változtatja (#1099)
    Some(5)
}

#[cfg(not(any(windows, all(unix, not(target_os = "macos")))))]
pub(crate) fn rendszer_tavolsag() -> Option<i64> {
    None
}

/// Ennyit vár az indulás a rendszer válaszára.
const HATARIDO: std::time::Duration = std::time::Duration::from_secs(1);

/// Az idő és a távolság közös határidővel, párhuzamosan olvasva (#1099).
pub(crate) fn rendszer_par_hataridovel() -> (Option<i64>, Option<i64>) {
    let (ido, tavolsag) = par_hataridovel(HATARIDO, rendszer_ido_ms, rendszer_tavolsag);
    (ido, tavolsag_vagy_gyari(tavolsag, cfg!(windows)))
}

/// Windowson olvasási hibánál és időtúllépésnél is a rendszer gyári 4 képpontja érvényes,
/// máshol a felület alapértéke marad (#1099).
fn tavolsag_vagy_gyari(olvasott: Option<i64>, windows: bool) -> Option<i64> {
    olvasott.or(windows.then_some(4))
}

fn par_hataridovel(
    hatarido: std::time::Duration,
    elso: impl FnOnce() -> Option<i64> + Send + 'static,
    masodik: impl FnOnce() -> Option<i64> + Send + 'static,
) -> (Option<i64>, Option<i64>) {
    let (ki1, be1) = std::sync::mpsc::channel();
    let (ki2, be2) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = ki1.send(elso());
    });
    std::thread::spawn(move || {
        let _ = ki2.send(masodik());
    });
    let veg = std::time::Instant::now() + hatarido;
    let ido = be1.recv_timeout(hatarido).ok().flatten();
    let maradek = veg.saturating_duration_since(std::time::Instant::now());
    (ido, be2.recv_timeout(maradek).ok().flatten())
}

thread_local! {
    static NEZETT_FAJL: std::cell::RefCell<(Option<std::path::PathBuf>, i32)> =
        const { std::cell::RefCell::new((None, 0)) };
}

/// A nézett fájl azonosítója az úthoz kötve: a sorszám eltolódása nem számít, átnevezéskor
/// a `fajl_atnevezve` viszi át, másik fájl újat kap (#1099).
pub(crate) fn fajl_azonosito(ut: &std::path::Path) -> i32 {
    NEZETT_FAJL.with(|nezett| {
        let mut nezett = nezett.borrow_mut();
        if nezett.0.as_deref() != Some(ut) {
            nezett.0 = Some(ut.to_path_buf());
            nezett.1 += 1;
        }
        nezett.1
    })
}

/// A néző bezárult: ugyanaz a fájl újranyitva új azonosítót kap, így a bezárás előtti
/// kattintás nem számít bele a dupla kattintásba (#1099).
pub(crate) fn nezo_bezarva() {
    NEZETT_FAJL.with(|nezett| nezett.borrow_mut().0 = None);
}

/// A nézett fájlt átnevezték: az azonosítója marad, csak az útja változik (#1099).
pub(crate) fn fajl_atnevezve(regi: &std::path::Path, uj: &std::path::Path) {
    NEZETT_FAJL.with(|nezett| {
        let mut nezett = nezett.borrow_mut();
        if nezett.0.as_deref() == Some(regi) {
            nezett.0 = Some(uj.to_path_buf());
        }
    });
}

#[cfg(test)]
mod tesztek {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn a_beragadt_rendszerolvasas_nem_tartja_fel_az_indulast_874() {
        let (elenged, var) = std::sync::mpsc::channel::<()>();
        let kezdet = Instant::now();
        let beragadt = move || {
            let _ = var.recv();
            Some(250)
        };
        assert_eq!(
            par_hataridovel(Duration::from_millis(50), beragadt, || Some(5)),
            (None, Some(5))
        );
        assert!(kezdet.elapsed() < Duration::from_secs(5));
        drop(elenged);
        assert_eq!(
            par_hataridovel(Duration::from_secs(5), || Some(250), || Some(5)),
            (Some(250), Some(5))
        );
    }

    #[test]
    fn a_beallitasok_dupla_kattintasi_ideje_a_rendszer_kimenetebol_olvasodik_874() {
        let reg = "\r\nHKEY_CURRENT_USER\\Control Panel\\Mouse\r\n    DoubleClickSpeed    REG_SZ    830\r\n";
        assert_eq!(regiszterbol(reg), Some(830));
        assert_eq!(gsettingsbol("250\n"), Some(250));
        for hibas in [
            "",
            "DoubleClickSpeed REG_SZ 20",
            "DoubleClickSpeed REG_SZ 9000",
            "nincs",
        ] {
            assert_eq!(regiszterbol(hibas), None, "{hibas}");
        }
        assert_eq!(gsettingsbol("uint32 nem\n"), None);
        assert_eq!(
            gsettingsbol("0\n"),
            None,
            "a nulla idő alapértékre esik vissza"
        );
        assert_eq!(regiszterbol("DoubleClickSpeed REG_SZ 0"), None);
    }

    #[test]
    fn a_dupla_kattintasi_tavolsag_a_rendszer_kimenetebol_olvasodik_1099() {
        // a szélesség egészben, vízszintesen és függőlegesen; a magasság nem számít (#1099)
        let reg = "\r\nHKEY_CURRENT_USER\\Control Panel\\Mouse\r\n    DoubleClickHeight    REG_SZ    6\r\n    DoubleClickWidth    REG_SZ    12\r\n";
        assert_eq!(tavolsag_regiszterbol(reg), Some(12));
        let gyari = "    DoubleClickWidth    REG_SZ    4\r\n";
        assert_eq!(tavolsag_regiszterbol(gyari), Some(4), "a gyári érték");
        assert_eq!(tavolsag_regiszterbol("nincs"), None);
        let magassag = "    DoubleClickHeight    REG_SZ    6\r\n";
        assert_eq!(
            tavolsag_regiszterbol(magassag),
            None,
            "magasság önmagában nem"
        );
        for (ertek, vart) in [
            ("0", None),
            ("1", Some(1)),
            ("100", Some(100)),
            ("101", None),
        ] {
            let szoveg = format!("    DoubleClickWidth    REG_SZ    {ertek}\r\n");
            assert_eq!(tavolsag_regiszterbol(&szoveg), vart, "{ertek}");
        }
    }

    #[test]
    fn a_nezett_fajl_azonositoja_atnevezeskor_marad_lapozaskor_valtozik_1099() {
        let a = std::path::Path::new("/keptar/Album/b.mp4");
        let atnevezett = std::path::Path::new("/keptar/Album/c.mp4");
        let masik = std::path::Path::new("/keptar/Masik/b.mp4");
        let elso = fajl_azonosito(a);
        assert_eq!(fajl_azonosito(a), elso, "ugyanaz a fájl");
        fajl_atnevezve(a, atnevezett);
        assert_eq!(fajl_azonosito(atnevezett), elso, "átnevezéskor marad");
        assert_ne!(fajl_azonosito(masik), elso, "másik fájl újat kap");
        assert_ne!(fajl_azonosito(atnevezett), elso, "visszalapozva sem a régi");
        let nyitott = fajl_azonosito(atnevezett);
        nezo_bezarva();
        assert_ne!(fajl_azonosito(atnevezett), nyitott, "újranyitva új");
    }

    #[test]
    fn a_ket_rendszerolvasas_kozos_hataridovel_fut_1099() {
        // mindkét olvasás lassú: a közös határidő egyszer jár le, nem kétszer (#1099)
        let kezdet = Instant::now();
        let lassu_ido = || {
            std::thread::sleep(Duration::from_secs(3));
            Some(400)
        };
        let lassu_tavolsag = || {
            std::thread::sleep(Duration::from_secs(3));
            Some(5)
        };
        let par = par_hataridovel(Duration::from_millis(800), lassu_ido, lassu_tavolsag);
        assert_eq!(par, (None, None));
        assert!(kezdet.elapsed() < Duration::from_millis(1500), "nem közös");
    }

    #[test]
    fn olvasas_nelkul_windowson_a_gyari_tavolsag_ervenyes_1099() {
        assert_eq!(tavolsag_vagy_gyari(None, true), Some(4));
        assert_eq!(tavolsag_vagy_gyari(None, false), None);
        assert_eq!(tavolsag_vagy_gyari(Some(12), true), Some(12));
    }

    #[test]
    fn az_ido_es_a_tavolsag_nem_cserelodik_fel_1099() {
        // az első érték az idő, a második a távolság, felcserélve is látszana (#1099)
        let par = par_hataridovel(Duration::from_secs(5), || Some(830), || Some(12));
        assert_eq!(par, (Some(830), Some(12)));
    }
}
