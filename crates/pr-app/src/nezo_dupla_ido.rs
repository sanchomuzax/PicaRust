//! A rendszer dupla kattintási ideje a néző egykattintásos kilépéséhez (#874).
//!
//! A PicasaPy a `Qt.styleHints.mouseDoubleClickInterval` idejét várja ki; itt Windowson a
//! beállításjegyzékből, Linuxon a GNOME beállításából olvassuk ki. Ha a rendszer nem ad
//! értéket, a felület alapértéke (400 ms, a Qt alapja) marad.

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

/// Ennyit vár az indulás a rendszer válaszára.
const HATARIDO: std::time::Duration = std::time::Duration::from_secs(1);

/// A beragadt rendszerfolyamat nem tarthatja fel az induló beállításokat.
pub(crate) fn rendszer_ido_hataridovel() -> Option<i64> {
    hataridovel(HATARIDO, rendszer_ido_ms)
}

fn hataridovel(
    hatarido: std::time::Duration,
    olvas: impl FnOnce() -> Option<i64> + Send + 'static,
) -> Option<i64> {
    let (ki, be) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        // a lejárt határidő után már nincs, aki várja
        let _ = ki.send(olvas());
    });
    be.recv_timeout(hatarido).ok().flatten()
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
        assert_eq!(hataridovel(Duration::from_millis(50), beragadt), None);
        assert!(kezdet.elapsed() < Duration::from_secs(5));
        drop(elenged);
        assert_eq!(hataridovel(Duration::from_secs(5), || Some(250)), Some(250));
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
    }
}
