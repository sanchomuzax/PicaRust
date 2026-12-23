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
/// ha nincs ilyen meghajtó.
pub(super) fn meghajto_gyokerek(tipus: impl Fn(char) -> Option<u32>) -> Vec<MeghajtoGyoker> {
    ('C'..='Z')
        .filter_map(|betu| match tipus(betu) {
            Some(CSERELHETO | FIX) => Some(MeghajtoGyoker {
                ut: PathBuf::from(format!("{betu}:\\")),
                halozati: false,
            }),
            Some(TAVOLI) => Some(MeghajtoGyoker {
                ut: PathBuf::from(format!("{betu}:\\")),
                halozati: true,
            }),
            _ => None,
        })
        .collect()
}

/// A lekérdezés kimenete: soronként egy betűjel és a típus száma, szóközzel elválasztva.
#[cfg(any(windows, test))]
pub(super) fn tipusok_a_kimenetbol(kimenet: &str) -> std::collections::HashMap<char, u32> {
    kimenet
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
            "[System.IO.DriveInfo]::GetDrives() | ForEach-Object { $_.Name.Substring(0,1) + ' ' + [int]$_.DriveType }",
        ])
        .creation_flags(NINCS_ABLAK)
        .output()
        .ok()
        .filter(|kimenet| kimenet.status.success())?;
    let tipusok = tipusok_a_kimenetbol(&String::from_utf8_lossy(&kimenet.stdout));
    (!tipusok.is_empty()).then_some(tipusok)
}

/// A Windows gyökerei a valódi meghajtótípusokkal. Ha a lekérdezés nem sikerült, a típus
/// ismeretlen: ilyenkor a létező `X:\` könyvtárak maradnak (a korábbi viselkedés), és a napló jelzi.
#[cfg(windows)]
pub(super) fn windows_gyokerek() -> Vec<MeghajtoGyoker> {
    match tipusok_lekerdezese() {
        Some(tipusok) => meghajto_gyokerek(|betu| tipusok.get(&betu).copied()),
        None => {
            crate::naplo("mappakezelo: a meghajtótípusok lekérdezése nem sikerült");
            meghajto_gyokerek(|betu| PathBuf::from(format!("{betu}:\\")).is_dir().then_some(FIX))
        }
    }
}

#[cfg(test)]
mod tesztek {
    use std::collections::HashMap;
    use std::path::PathBuf;

    use super::{meghajto_gyokerek, tipusok_a_kimenetbol};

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
}
