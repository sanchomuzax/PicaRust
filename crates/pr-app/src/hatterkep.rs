//! A kijelölt kép asztali háttérképként (#930), a PicasaPy mérése szerint,
//! felület nélkül: a szerkesztett kép BMP másolata a Képek mappa `Picasa`
//! mappájának nyelv szerinti Hátterek mappájába kerül, középre illesztve.
//! A `.picasa.ini` nem módosul. A menü és a megerősítés a következő szelet.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// A mért fájlnév a Hátterek mappában.
pub const HATTER_FAJL: &str = "picasabackground.bmp";

/// A Hátterek mappa: a létező név marad, különben a nyelv szerinti jön
/// létre. Kollázs célmappa beállítás még nincs, az alaphely számít.
pub fn hatterek_mappa(kepek_mappa: &Path, magyar: bool) -> PathBuf {
    let picasa = kepek_mappa.join("Picasa");
    for nev in ["Hátterek", "Backgrounds"] {
        let jelolt = picasa.join(nev);
        if jelolt.is_dir() {
            return jelolt;
        }
    }
    picasa.join(if magyar { "Hátterek" } else { "Backgrounds" })
}

/// A kép 24 bites BMP-ként, alulról felfelé, soronként négy bájtra
/// kiegészítve. A kép csomag BMP-t nem ír, a fejléc itt készül.
pub fn bmp_bajtok(kep: &image::RgbImage) -> Vec<u8> {
    let (szel, mag) = kep.dimensions();
    let sor_hossz = (szel as usize * 3).div_ceil(4) * 4;
    let kep_meret = sor_hossz * mag as usize;
    let mut bajtok = Vec::with_capacity(54 + kep_meret);
    bajtok.extend_from_slice(b"BM");
    for ertek in [(54 + kep_meret) as u32, 0, 54, 40, szel, mag] {
        bajtok.extend_from_slice(&ertek.to_le_bytes());
    }
    bajtok.extend_from_slice(&1u16.to_le_bytes());
    bajtok.extend_from_slice(&24u16.to_le_bytes());
    bajtok.extend_from_slice(&0u32.to_le_bytes());
    bajtok.extend_from_slice(&(kep_meret as u32).to_le_bytes());
    bajtok.extend_from_slice(&[0; 16]);
    let kitoltes = sor_hossz - szel as usize * 3;
    for y in (0..mag).rev() {
        for x in 0..szel {
            let [r, g, b] = kep.get_pixel(x, y).0;
            bajtok.extend_from_slice(&[b, g, r]);
        }
        bajtok.resize(bajtok.len() + kitoltes, 0);
    }
    bajtok
}

/// A szerkesztett kép BMP másolatának írása a Hátterek mappába, az
/// export közös lépéssorával: forgatás, tükrözés, vágás, szűrők, felirat.
pub fn hatterkep_irasa(forras: &Path, mappa: &Path) -> Result<PathBuf, String> {
    let szerkesztes = crate::exportalas::szerkesztes(forras)
        .map_err(|_| format!("a kép nem olvasható: {}", forras.display()))?;
    let mut szemcsek = 0usize;
    let (kep, _) = crate::exportalas::renderelt(forras, &szerkesztes, &mut szemcsek)
        .map_err(|_| format!("a kép nem olvasható: {}", forras.display()))?;
    std::fs::create_dir_all(mappa)
        .map_err(|hiba| format!("a Hátterek mappa nem hozható létre: {hiba}"))?;
    let cel = mappa.join(HATTER_FAJL);
    std::fs::write(&cel, bmp_bajtok(&kep))
        .map_err(|hiba| format!("a háttérkép kiírása nem sikerült: {hiba}"))?;
    Ok(cel)
}

/// Egy beállító eszköz és a sorban futtatandó parancsai.
pub struct Eszkoz {
    pub nev: &'static str,
    pub parancsok: Vec<Vec<String>>,
}

fn eszkoz(nev: &'static str, sablonok: &[&str], ut: &str) -> Eszkoz {
    Eszkoz {
        nev,
        parancsok: sablonok
            .iter()
            .map(|sablon| {
                sablon
                    .split_whitespace()
                    .map(|resz| resz.replace("{ut}", ut))
                    .collect()
            })
            .collect(),
    }
}

fn asztali_azonosito_van(kornyezet: &str, azonositok: &[&str]) -> bool {
    kornyezet
        .to_lowercase()
        .split([':', ';', ',', ' '])
        .filter(|elem| !elem.is_empty())
        .any(|elem| {
            azonositok
                .iter()
                .any(|azonosito| elem == *azonosito || elem.starts_with(&format!("{azonosito}-")))
        })
}

/// A Linux beállító lánc a PicasaPy sorrendjében, minden ág középre
/// illeszt. A `pcmanfm` csak a saját asztalain szerepel.
pub fn linux_lanc(asztal: &str, bmp: &Path) -> Vec<Eszkoz> {
    let ut = bmp.to_string_lossy();
    if asztali_azonosito_van(asztal, &["kde", "plasma"]) {
        return vec![eszkoz(
            "plasma-apply-wallpaperimage",
            &["plasma-apply-wallpaperimage {ut}"],
            &ut,
        )];
    }
    if asztali_azonosito_van(
        asztal,
        &["wlroots", "labwc", "sway", "hyprland", "wayfire", "river"],
    ) {
        return vec![eszkoz("swaybg", &["swaybg -i {ut} -m center"], &ut)];
    }
    let mut lanc = vec![eszkoz(
        "gsettings",
        &[
            "gsettings set org.gnome.desktop.background picture-uri file://{ut}",
            "gsettings set org.gnome.desktop.background picture-uri-dark file://{ut}",
            "gsettings set org.gnome.desktop.background picture-options centered",
        ],
        &ut,
    )];
    if asztali_azonosito_van(asztal, &["lxde", "raspberrypi", "rpd"]) {
        lanc.push(eszkoz(
            "pcmanfm",
            &["pcmanfm --set-wallpaper={ut} --wallpaper-mode=center"],
            &ut,
        ));
    }
    lanc.push(eszkoz(
        "xfconf-query",
        &[
            "xfconf-query -c xfce4-desktop -p /backdrop/screen0/monitor0/workspace0/last-image -s {ut}",
            "xfconf-query -c xfce4-desktop -p /backdrop/screen0/monitor0/workspace0/image-style -s 1",
        ],
        &ut,
    ));
    lanc.push(eszkoz("feh", &["feh --bg-center {ut}"], &ut));
    lanc
}

/// A lánc végrehajtása adott futtatással: az első teljesen
/// sikerült eszköz neve tér vissza, különben semmi, üzenet a hívónál.
pub fn lanc_vegrehajtasa(
    lanc: &[Eszkoz],
    letezik: &dyn Fn(&str) -> bool,
    futtat: &dyn Fn(&[String]) -> bool,
) -> Option<&'static str> {
    for eszkoz in lanc {
        if !letezik(eszkoz.nev) {
            continue;
        }
        if eszkoz.parancsok.iter().all(|parancs| futtat(parancs)) {
            return Some(eszkoz.nev);
        }
    }
    None
}

/// A Windows beállítás szövege: előbb a rendszerhívás, utána a BMP útja
/// és a két nulla stílus érték. Külső folyamatban fut, új `unsafe` nélkül.
pub fn windows_szoveg(bmp: &Path) -> String {
    let ut = bmp.to_string_lossy().replace('\'', "''");
    format!(
        "Add-Type -TypeDefinition 'using System; using System.Runtime.InteropServices; \
         public class Hatter {{ [DllImport(\"user32.dll\", CharSet=CharSet.Unicode)] \
         public static extern bool SystemParametersInfoW(uint muvelet, uint parameter, \
         string ertek, uint jelzo); }}'; \
         $siker = [Hatter]::SystemParametersInfoW(0x0014, 0, '{ut}', 0); \
         $kulcs = 'HKCU:\\Control Panel\\Desktop'; \
         Set-ItemProperty -Path $kulcs -Name Wallpaper -Value '{ut}'; \
         Set-ItemProperty -Path $kulcs -Name WallpaperStyle -Value '0'; \
         Set-ItemProperty -Path $kulcs -Name TileWallpaper -Value '0'; \
         if (-not $siker) {{ exit 1 }}"
    )
}

fn eszkoz_letezik(nev: &str) -> bool {
    std::env::var_os("PATH")
        .map(|utak| std::env::split_paths(&utak).any(|mappa| mappa.join(nev).is_file()))
        .unwrap_or(false)
}

fn parancs_futtatasa(parancs: &[String]) -> bool {
    let Some((program, ervek)) = parancs.split_first() else {
        return false;
    };
    if program == "swaybg" {
        // A háttér rétegét tartó folyamat futva marad, a gyors kilépés
        // azt jelenti, hogy a réteg nem jött létre.
        let Ok(mut folyamat) = Command::new(program)
            .args(ervek)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        else {
            return false;
        };
        std::thread::sleep(std::time::Duration::from_millis(250));
        return matches!(folyamat.try_wait(), Ok(None));
    }
    Command::new(program)
        .args(ervek)
        .output()
        .is_ok_and(|kimenet| kimenet.status.success())
}

/// A háttérkép beállítása a rendszerben, háttérszálról hívandó. Sikerre
/// az eszköz neve, kudarcra semmi tér vissza, a BMP útját a hívó mutatja.
pub fn beallitas(bmp: &Path) -> Option<&'static str> {
    if cfg!(windows) {
        let szoveg = windows_szoveg(bmp);
        let parancs = vec![
            "powershell.exe".into(),
            "-NoProfile".into(),
            "-Command".into(),
            szoveg,
        ];
        return parancs_futtatasa(&parancs).then_some("windows");
    }
    let asztal = ["XDG_CURRENT_DESKTOP", "XDG_SESSION_DESKTOP"]
        .map(|nev| std::env::var(nev).unwrap_or_default())
        .join(":");
    let lanc = linux_lanc(&asztal, bmp);
    lanc_vegrehajtasa(&lanc, &eszkoz_letezik, &parancs_futtatasa)
}

#[cfg(test)]
#[path = "hatterkep_tesztek.rs"]
mod tesztek;
