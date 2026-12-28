//! A rendszer dupla kattintási ideje és távolsága a néző egykattintásos kilépéséhez (#874, #1098).
//!
//! A PicasaPy a `Qt.styleHints.mouseDoubleClickInterval` idejét és a
//! `Qt.styleHints.mouseDoubleClickDistance` távolságát követi; itt Windowson a
//! beállításjegyzékből, Linuxon a GNOME/GTK beállításából olvassuk ki. Ha a rendszer nem ad
//! értéket, a felület alapértékei (400 ms és 5 px, a Qt alapjai) maradnak.

/// Ezen kívüli érték hibás olvasásnak számít (a Windows a 200-5000 ms tartományt engedi,
/// a GNOME legalább 100 ms-ot; a távolságnál 1-200 px érvényes).
#[cfg(any(windows, all(unix, not(target_os = "macos")), test))]
fn tartomanyban(ertek: &str, min: i64, max: i64) -> Option<i64> {
    let szam = ertek.trim().parse().ok()?;
    (min..=max).contains(&szam).then_some(szam)
}

#[cfg(any(windows, test))]
fn regiszterbol_kulcs(kimenet: &str, kulcs: &str, min: i64, max: i64) -> Option<i64> {
    kimenet.lines().find_map(|sor| {
        let mut szavak = sor.split_whitespace();
        if szavak.next()? != kulcs {
            return None;
        }
        // a név után a típus (REG_SZ), majd az érték áll
        tartomanyban(szavak.nth(1)?, min, max)
    })
}

/// A `reg query ... /v DoubleClickSpeed` kimenetének értéke.
#[cfg(any(windows, test))]
fn regiszterbol(kimenet: &str) -> Option<i64> {
    regiszterbol_kulcs(kimenet, "DoubleClickSpeed", 100, 5000)
}

/// A `reg query ...` kimenetéből a dupla kattintás legnagyobb távolsága képpontban.
#[cfg(any(windows, test))]
fn regiszterbol_tavolsag(kimenet: &str) -> Option<i64> {
    let szel = regiszterbol_kulcs(kimenet, "DoubleClickWidth", 1, 200);
    let mag = regiszterbol_kulcs(kimenet, "DoubleClickHeight", 1, 200);
    szel.into_iter().chain(mag).max()
}

/// A `gsettings get org.gnome.desktop.peripherals.mouse double-click` kimenetének értéke.
#[cfg(any(all(unix, not(target_os = "macos")), test))]
fn gsettingsbol(kimenet: &str) -> Option<i64> {
    tartomanyban(kimenet, 100, 5000)
}

/// A GTK `settings.ini` `gtk-double-click-distance` beállítása.
#[cfg(any(all(unix, not(target_os = "macos")), test))]
fn gtk_settingsbol(tartalom: &str) -> Option<i64> {
    tartalom.lines().find_map(|sor| {
        let sor = sor.trim();
        let (kulcs, ertek) = sor.split_once('=')?;
        if kulcs.trim() != "gtk-double-click-distance" {
            return None;
        }
        tartomanyban(ertek, 1, 200)
    })
}

#[cfg(windows)]
fn reg_mouse_leker() -> Option<String> {
    use std::os::windows::process::CommandExt;
    // teljes útvonal: a program mellé tett azonos nevű fájl nem futhat le helyette
    let gyoker = std::env::var_os("SystemRoot").map_or_else(
        || std::path::PathBuf::from(r"C:\Windows"),
        std::path::PathBuf::from,
    );
    let mut parancs = std::process::Command::new(gyoker.join("System32").join("reg.exe"));
    parancs.args(["query", r"HKCU\Control Panel\Mouse"]);
    // CREATE_NO_WINDOW: ne villanjon fel konzolablak
    parancs.creation_flags(0x0800_0000);
    let kimenet = parancs.output().ok()?;
    if !kimenet.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&kimenet.stdout).into_owned())
}

/// A rendszer dupla kattintási ideje ezredmásodpercben; folyamatot indít, háttérszálon hívandó.
#[cfg(windows)]
pub(crate) fn rendszer_ido_ms() -> Option<i64> {
    regiszterbol(&reg_mouse_leker()?)
}

/// A rendszer dupla kattintási távolsága képpontban; folyamatot indít, háttérszálon hívandó.
#[cfg(windows)]
pub(crate) fn rendszer_tavolsag_px() -> Option<i64> {
    regiszterbol_tavolsag(&reg_mouse_leker()?)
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

#[cfg(all(unix, not(target_os = "macos")))]
pub(crate) fn rendszer_tavolsag_px() -> Option<i64> {
    let config_alap = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config"))
        })?;
    ["gtk-4.0/settings.ini", "gtk-3.0/settings.ini"]
        .into_iter()
        .find_map(|rel| {
            let tartalom = std::fs::read_to_string(config_alap.join(rel)).ok()?;
            gtk_settingsbol(&tartalom)
        })
}

#[cfg(not(any(windows, all(unix, not(target_os = "macos")))))]
pub(crate) fn rendszer_ido_ms() -> Option<i64> {
    None
}

#[cfg(not(any(windows, all(unix, not(target_os = "macos")))))]
pub(crate) fn rendszer_tavolsag_px() -> Option<i64> {
    None
}

/// Ennyit vár az indulás a rendszer válaszára.
const HATARIDO: std::time::Duration = std::time::Duration::from_secs(1);

/// A beragadt rendszerfolyamat nem tarthatja fel az induló beállításokat.
pub(crate) fn rendszer_ido_hataridovel() -> Option<i64> {
    hataridovel(HATARIDO, rendszer_ido_ms)
}

/// A rendszer dupla kattintási távolsága határidővel.
pub(crate) fn rendszer_tavolsag_hataridovel() -> Option<i64> {
    hataridovel(HATARIDO, rendszer_tavolsag_px)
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

    #[test]
    fn a_beallitasok_dupla_kattintasi_tavolsaga_a_rendszerbol_olvasodik_1098() {
        let reg = "\r\nHKEY_CURRENT_USER\\Control Panel\\Mouse\r\n    DoubleClickWidth    REG_SZ    6\r\n    DoubleClickHeight    REG_SZ    8\r\n";
        assert_eq!(regiszterbol_tavolsag(reg), Some(8));
        assert_eq!(
            regiszterbol_tavolsag("DoubleClickWidth REG_SZ 0\nDoubleClickHeight REG_SZ 500\n"),
            None
        );
        assert_eq!(
            gtk_settingsbol("[Settings]\ngtk-double-click-distance = 9\n"),
            Some(9)
        );
        assert_eq!(gtk_settingsbol("gtk-double-click-distance = 0\n"), None);
    }
}
