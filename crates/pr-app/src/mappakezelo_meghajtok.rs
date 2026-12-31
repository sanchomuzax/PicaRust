//! A Mappakezelő fájának Windowsos gyökerei (#360, picasa-mappakezelo.md 13.7/4 és 13.9): a
//! felsoroló C:-től Z:-ig lép (az A: és B: kimarad), és csak a fix (3), a távoli (4) és a
//! cserélhető (2) típusú meghajtót veszi fel. A gyökér neve az `X:\` útvonal.
//!
//! A szűrés tiszta logika: a meghajtótípust a hívó adja, így Linuxon is tesztelhető. A Windowsos
//! lekérdezés a `System.IO.DriveInfo` számértékeit olvassa (azonosak a `GetDriveType`
//! értékeivel), mert `unsafe` és külső csomag nélkül a Win32-hívás nem érhető el.

use std::path::PathBuf;

use super::gyokerek::MeghajtoGyoker;

/// A `GetDriveType` visszatérési értékei, amelyeket a Mappakezelő felvesz.
const CSERELHETO: u32 = 2;
const FIX: u32 = 3;
const TAVOLI: u32 = 4;

/// A fa meghajtó-gyökerei C:-től Z:-ig; a `tipus` a betűjelhez a meghajtó típusát adja, `None`,
/// ha nincs ilyen meghajtó. A program a megosztásnevet is kéri, ez a próbák rövidebb alakja.
#[cfg(test)]
pub(super) fn meghajto_gyokerek(tipus: impl Fn(char) -> Option<u32>) -> Vec<MeghajtoGyoker> {
    meghajto_gyokerek_megosztassal(tipus, |_| None)
}

/// A fa meghajtó-gyökerei C:-től Z:-ig opcionális hálózati megosztásnévvel.
pub(super) fn meghajto_gyokerek_megosztassal(
    tipus: impl Fn(char) -> Option<u32>,
    megosztas: impl Fn(char) -> Option<String>,
) -> Vec<MeghajtoGyoker> {
    ('C'..='Z')
        .filter_map(|betu| match tipus(betu) {
            Some(CSERELHETO | FIX) => Some(MeghajtoGyoker {
                ut: PathBuf::from(format!("{betu}:\\")),
                halozati: false,
                megosztas: None,
            }),
            Some(TAVOLI) => Some(MeghajtoGyoker {
                ut: PathBuf::from(format!("{betu}:\\")),
                halozati: true,
                megosztas: megosztas(betu),
            }),
            _ => None,
        })
        .collect()
}

/// A lekérdezés kimenete: soronként egy betűjel és a típus száma, szóközzel elválasztva.
#[cfg(any(windows, test))]
pub(super) fn tipusok_a_kimenetbol(kimenet: &str) -> std::collections::HashMap<char, u32> {
    kimenet
        .trim_start_matches('\u{feff}')
        .lines()
        .filter_map(|sor| {
            let mut reszek = sor.split_whitespace();
            let betu = reszek.next()?.chars().next()?.to_ascii_uppercase();
            let tipus = reszek.next()?.parse().ok()?;
            betu.is_ascii_alphabetic().then_some((betu, tipus))
        })
        .collect()
}

/// A gép meghajtóinak típusa; `None`, ha a lekérdezés nem sikerült.
#[cfg(windows)]
fn tipusok_lekerdezese() -> Option<std::collections::HashMap<char, u32>> {
    use std::os::windows::process::CommandExt;
    // nem nyit konzolablakot
    const NINCS_ABLAK: u32 = 0x0800_0000;
    let kimenet = std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
        ])
        .arg(utf8_kimenettel(
            "[System.IO.DriveInfo]::GetDrives() | ForEach-Object { $_.Name.Substring(0,1) + ' ' + [int]$_.DriveType }",
        ))
        .creation_flags(NINCS_ABLAK)
        .output()
        .ok()
        .filter(|kimenet| kimenet.status.success())?;
    let tipusok = tipusok_a_kimenetbol(&String::from_utf8_lossy(&kimenet.stdout));
    (!tipusok.is_empty()).then_some(tipusok)
}

/// A Windows PowerShell átirányítva az OEM kódlapon ír, az ékezetes megosztásnév elromlana:
/// a parancs elé BOM nélküli UTF-8 kimenetet állít.
#[cfg(any(windows, test))]
fn utf8_kimenettel(parancs: &str) -> String {
    format!("[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false); {parancs}")
}

/// A `Win32_LogicalDisk` lekérdezés kimenete: soronként `X:`, tabulátor, megosztásnév.
#[cfg(any(windows, test))]
fn megosztasok_a_kimenetbol(kimenet: &str) -> std::collections::HashMap<char, String> {
    let mut eredmeny = std::collections::HashMap::new();
    for sor in kimenet.trim_start_matches('\u{feff}').lines() {
        let mut reszek = sor.splitn(2, '\t');
        let Some(betu_szo) = reszek.next() else {
            continue;
        };
        let Some(megosztas) = reszek.next().map(str::trim).filter(|s| !s.is_empty()) else {
            continue;
        };
        let Some(betu) = betu_szo.trim().chars().next() else {
            continue;
        };
        if betu.is_ascii_alphabetic() {
            eredmeny.insert(betu.to_ascii_uppercase(), megosztas.to_owned());
        }
    }
    eredmeny
}

#[cfg(windows)]
fn megosztasok_lekerdezese() -> std::collections::HashMap<char, String> {
    use std::os::windows::process::CommandExt;
    const NINCS_ABLAK: u32 = 0x0800_0000;
    let Ok(kimenet) = std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
        ])
        .arg(utf8_kimenettel(
            "Get-CimInstance Win32_LogicalDisk -Filter 'DriveType=4' | ForEach-Object { $_.DeviceID + \"`t\" + $_.ProviderName }",
        ))
        .creation_flags(NINCS_ABLAK)
        .output()
    else {
        return std::collections::HashMap::new();
    };
    if !kimenet.status.success() {
        return std::collections::HashMap::new();
    }
    megosztasok_a_kimenetbol(&String::from_utf8_lossy(&kimenet.stdout))
}

/// A Windows gyökerei a valódi meghajtótípusokkal. Ha a lekérdezés nem sikerült, a típus
/// ismeretlen: ilyenkor a létező `X:\` könyvtárak maradnak (a korábbi viselkedés), és a napló jelzi.
#[cfg(windows)]
pub(super) fn windows_gyokerek() -> Vec<MeghajtoGyoker> {
    let megosztasok = megosztasok_lekerdezese();
    match tipusok_lekerdezese() {
        Some(tipusok) => meghajto_gyokerek_megosztassal(
            |betu| tipusok.get(&betu).copied(),
            |betu| megosztasok.get(&betu).cloned(),
        ),
        None => {
            crate::naplo("mappakezelo: a meghajtótípusok lekérdezése nem sikerült");
            meghajto_gyokerek_megosztassal(
                |betu| PathBuf::from(format!("{betu}:\\")).is_dir().then_some(FIX),
                |betu| megosztasok.get(&betu).cloned(),
            )
        }
    }
}

#[cfg(test)]
mod tesztek {
    use std::collections::HashMap;
    use std::path::PathBuf;

    use super::{
        meghajto_gyokerek, meghajto_gyokerek_megosztassal, megosztasok_a_kimenetbol,
        tipusok_a_kimenetbol, utf8_kimenettel,
    };

    fn gyokerek(tipusok: &[(char, u32)]) -> Vec<String> {
        let terkep: HashMap<char, u32> = tipusok.iter().copied().collect();
        meghajto_gyokerek(|betu| terkep.get(&betu).copied())
            .iter()
            .map(|meghajto| meghajto.ut.to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn csak_a_fix_a_tavoli_es_a_cserelheto_meghajto_kerul_a_fara() {
        let tipusok = [
            ('C', 3),
            ('D', 5), // CD-ROM
            ('E', 2),
            ('F', 4),
            ('G', 6), // RAM-lemez
            ('H', 1), // nincs gyökér
            ('I', 0), // ismeretlen
        ];
        assert_eq!(gyokerek(&tipusok), ["C:\\", "E:\\", "F:\\"]);
        let terkep: HashMap<char, u32> = tipusok.into_iter().collect();
        let meghajtok = meghajto_gyokerek(|betu| terkep.get(&betu).copied());
        assert!(meghajtok
            .iter()
            .any(|meghajto| { meghajto.ut.to_str() == Some("F:\\") && meghajto.halozati }));
        assert!(meghajtok
            .iter()
            .any(|meghajto| { meghajto.ut.to_str() == Some("C:\\") && !meghajto.halozati }));
    }

    #[test]
    fn az_a_es_a_b_meghajto_kimarad_a_tobbi_sorrendje_c_tol_z_ig_all() {
        let tipusok = [('A', 2), ('B', 3), ('Z', 4), ('M', 3), ('C', 3)];
        assert_eq!(gyokerek(&tipusok), ["C:\\", "M:\\", "Z:\\"]);
    }

    #[test]
    fn meghajto_nelkul_ures_a_lista() {
        assert!(meghajto_gyokerek(|_| None).is_empty());
        assert_eq!(
            meghajto_gyokerek(|_| Some(3)).len(),
            24,
            "C-től Z-ig 24 betű"
        );
        assert_eq!(
            meghajto_gyokerek(|_| Some(3)).first().map(|m| &m.ut),
            Some(&PathBuf::from("C:\\"))
        );
    }

    #[test]
    fn a_lekerdezes_kimenete_betu_tipus_parokra_bomlik() {
        let kimenet = "C 3\r\nd 5\nZ 4\nrossz sor\n? 3\n\nE x\n";
        let tipusok = tipusok_a_kimenetbol(kimenet);
        let mut parok: Vec<(char, u32)> = tipusok.into_iter().collect();
        parok.sort_unstable();
        assert_eq!(parok, [('C', 3), ('D', 5), ('Z', 4)]);
    }

    #[test]
    fn a_halozati_meghajto_a_megosztas_nevet_kapja_1115() {
        let megosztasok = megosztasok_a_kimenetbol("F:\t\\\\szerver\\megosztas\nZ:\t\n");
        let tipusok = HashMap::from([('C', 3), ('F', 4)]);
        let gyokerek = meghajto_gyokerek_megosztassal(
            |betu| tipusok.get(&betu).copied(),
            |betu| megosztasok.get(&betu).cloned(),
        );
        assert_eq!(gyokerek[0].megosztas, None);
        assert_eq!(
            gyokerek[1].megosztas.as_deref(),
            Some(r"\\szerver\megosztas")
        );
    }

    #[test]
    fn a_powershell_parancs_utf8_kimenetet_ker_1115() {
        let parancs = utf8_kimenettel("Get-Valami");
        assert!(
            parancs.starts_with(
                "[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false); "
            ),
            "{parancs}"
        );
        assert!(parancs.ends_with("Get-Valami"), "{parancs}");
    }

    #[test]
    fn az_ekezetes_megosztasnev_bom_mellett_is_megmarad_1115() {
        let megosztasok = megosztasok_a_kimenetbol("\u{feff}F:\t\\\\szerver\\fotók\r\n");
        assert_eq!(
            megosztasok.get(&'F').map(String::as_str),
            Some(r"\\szerver\fotók")
        );
        assert_eq!(tipusok_a_kimenetbol("\u{feff}F 4\r\n").get(&'F'), Some(&4));
    }
}
