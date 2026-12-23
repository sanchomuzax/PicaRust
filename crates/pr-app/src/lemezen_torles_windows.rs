//! A Windows rendszer lomtára: a fájl a shell hívásával kerül oda, ahogy a
//! PicasaPy `fileops/trash.py` része teszi. Külső csomag nélkül, a rendszer
//! PowerShellje futtatja; a lemezről jövő út környezeti változóban megy át,
//! aposztróf nem törheti ki. A visszaadott út maga a bemenő út: a fájl a
//! rendszer lomtárban van, onnan a program nem tudja visszahozni.

#[cfg(windows)]
use std::io;
#[cfg(windows)]
use std::path::{Path, PathBuf};

/// A PowerShell parancs szövege. A jelzők a PicasaPy értékei: törlés
/// visszavonható módon, kérdés és haladásjelzés nélkül. A shell 15-ös
/// válasza külön kilépési kódot kap: ilyenkor a fájl nem kerülhet a
/// lomtárba, és a parancs a fájlhoz nem nyúl.
#[cfg(any(windows, test))]
fn parancs_szovege() -> &'static str {
    "$ErrorActionPreference='Stop'; try { \
     Add-Type -TypeDefinition 'using System; using System.Runtime.InteropServices; \
     public static class Lomtar { [StructLayout(LayoutKind.Sequential, CharSet=CharSet.Unicode)] \
     public struct Muvelet { public IntPtr hwnd; public uint wFunc; \
     [MarshalAs(UnmanagedType.LPWStr)] public string pFrom; \
     [MarshalAs(UnmanagedType.LPWStr)] public string pTo; public ushort fFlags; \
     public bool fAnyOperationsAborted; public IntPtr hNameMappings; \
     [MarshalAs(UnmanagedType.LPWStr)] public string lpszProgressTitle; } \
     [DllImport(\"shell32.dll\", CharSet=CharSet.Unicode)] \
     public static extern int SHFileOperationW(ref Muvelet muvelet); }'; \
     $m = New-Object Lomtar+Muvelet; $m.wFunc = 3; \
     $m.pFrom = $env:PICARUST_TORLES_UT + [char]0 + [char]0; \
     $m.fFlags = 0x0040 -bor 0x0010 -bor 0x0004; \
     $eredmeny = [Lomtar]::SHFileOperationW([ref]$m); \
     if ($eredmeny -eq 15) { exit 15 } \
     if ($eredmeny -ne 0 -or $m.fAnyOperationsAborted) { \
     [Console]::Error.WriteLine($eredmeny); exit 2 } \
     } catch { [Console]::Error.WriteLine($_); exit 2 }"
}

/// A fájl a rendszer lomtárába kerül; hiba esetén a fájl a helyén marad.
#[cfg(windows)]
pub fn rendszer_lomtarba(ut: &Path) -> io::Result<PathBuf> {
    // nem `canonicalize`: annak verbatim előtagját a Windows lomtára nem fogadja el
    let abszolut = std::path::absolute(ut).unwrap_or_else(|_| ut.to_path_buf());
    let mut folyamat = std::process::Command::new("powershell.exe");
    folyamat
        .args(["-NoProfile", "-Command", parancs_szovege()])
        .env("PICARUST_TORLES_UT", &abszolut);
    std::os::windows::process::CommandExt::creation_flags(&mut folyamat, 0x0800_0000);
    let kimenet = folyamat.output()?;
    match kimenet.status.code() {
        Some(0) => Ok(ut.to_path_buf()),
        Some(15) => Err(io::Error::other(format!(
            "A fájl nem kerülhet a Lomtárba: {}",
            ut.display()
        ))),
        _kod => Err(io::Error::other(format!(
            "A Lomtárba helyezés nem sikerült (SHFileOperationW={}): {}",
            String::from_utf8_lossy(&kimenet.stderr).trim(),
            ut.display()
        ))),
    }
}

#[cfg(test)]
mod tesztek {
    use super::parancs_szovege;

    /// A Lomtár elemei soronként: név, eredeti hely, a lomtári út.
    #[cfg(windows)]
    fn lomtar_elemei() -> Result<Vec<(String, String, String)>, String> {
        let parancs = "[Console]::OutputEncoding = [Text.Encoding]::UTF8; \
             $shell = New-Object -ComObject Shell.Application; \
             $lomtar = $shell.Namespace(10); \
             foreach ($elem in $lomtar.Items()) { \
             $nev = $lomtar.GetDetailsOf($elem, 0); \
             $hely = $lomtar.GetDetailsOf($elem, 1); \
             [Console]::WriteLine($nev + '|' + $hely + '|' + $elem.Path) }";
        let kimenet = std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-Command", parancs])
            .output()
            .map_err(|hiba| format!("a Lomtár olvasása nem indul: {hiba}"))?;
        if !kimenet.status.success() {
            return Err("a Lomtár olvasása nem sikerül".to_string());
        }
        Ok(String::from_utf8_lossy(&kimenet.stdout)
            .lines()
            .filter_map(|sor| {
                let mut reszek = sor.splitn(3, '|');
                Some((
                    reszek.next()?.to_string(),
                    reszek.next()?.to_string(),
                    reszek.next()?.to_string(),
                ))
            })
            .collect())
    }

    /// Csak a saját elem törlődik a Lomtár elemei közül, a kísérő adataival együtt.
    #[cfg(windows)]
    fn sajat_elem_torlese(lomtar_ut: &str) -> Result<(), String> {
        let parancs = "Remove-Item -LiteralPath $env:PICARUST_LOMTAR_ELEM -Force; \
             $mappa = Split-Path $env:PICARUST_LOMTAR_ELEM; \
             $nev = (Split-Path $env:PICARUST_LOMTAR_ELEM -Leaf) -replace '^\\$R', '$I'; \
             $adat = Join-Path $mappa $nev; \
             if (Test-Path -LiteralPath $adat) { Remove-Item -LiteralPath $adat -Force }";
        let allapot = std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-Command", parancs])
            .env("PICARUST_LOMTAR_ELEM", lomtar_ut)
            .status()
            .map_err(|hiba| format!("a saját elem törlése nem indul: {hiba}"))?;
        if allapot.success() {
            Ok(())
        } else {
            Err("a saját elem törlése nem sikerül".to_string())
        }
    }

    #[cfg(windows)]
    #[test]
    fn a_fajl_a_rendszer_lomtaraba_kerul() -> Result<(), String> {
        use super::rendszer_lomtarba;
        let mappa =
            std::env::temp_dir().join(format!("picarust-lomtar-proba-{}", std::process::id()));
        std::fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
        // ékezetes és szóközös név, egyedi jelöléssel
        let nev = format!("árvíztűrő kép {}.jpg", std::process::id());
        let fajl = mappa.join(&nev);
        std::fs::write(&fajl, b"proba").map_err(|hiba| hiba.to_string())?;
        let eredmeny = rendszer_lomtarba(&fajl);
        assert!(
            eredmeny.is_ok(),
            "a lomtárba helyezés sikerül: {eredmeny:?}"
        );
        assert!(!fajl.exists(), "a fájl eltűnt a helyéről");
        // a Lomtár a rövid mappanevet hosszan írja ki, az ismert kiterjesztést pedig elrejtheti
        let elemek = lomtar_elemei()?;
        let jeloles = nev.trim_end_matches(".jpg");
        let (_, elem_hely, lomtar_ut) = elemek
            .iter()
            .find(|(elem_nev, _, _)| elem_nev.trim_end_matches(".jpg") == jeloles)
            .ok_or_else(|| {
                format!(
                    "a fájl nincs a Lomtár {} eleme között: {:?}",
                    elemek.len(),
                    elemek.iter().rev().take(5).collect::<Vec<_>>()
                )
            })?;
        let valodi = |ut: &std::path::Path| std::fs::canonicalize(ut).map_err(|h| h.to_string());
        assert_eq!(
            valodi(std::path::Path::new(elem_hely))?,
            valodi(&mappa)?,
            "az eredeti hely"
        );
        // a tartalom is megvan: a kép visszaállítható, nem végleg törlődött
        let tartalom = std::fs::read(lomtar_ut).map_err(|hiba| hiba.to_string())?;
        assert_eq!(tartalom, b"proba", "a lomtári fájl tartalma");
        sajat_elem_torlese(lomtar_ut)?;
        let _ = std::fs::remove_dir(&mappa);
        // nem létező út hibát ad, fájl nem keletkezik
        let hianyzo = mappa.join("nincs ilyen fájl.jpg");
        assert!(
            rendszer_lomtarba(&hianyzo).is_err(),
            "a hiányzó út hibát ad"
        );
        assert!(!hianyzo.exists(), "a hiányzó út nem keletkezik");
        Ok(())
    }

    #[cfg(windows)]
    #[test]
    fn a_torles_a_lomtarat_valasztja_es_a_kep_szakasza_megmarad() -> Result<(), String> {
        let mappa =
            std::env::temp_dir().join(format!("picarust-lomtar-szakasz-{}", std::process::id()));
        std::fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
        let kep = mappa.join("kep.jpg");
        let ini = mappa.join(".picasa.ini");
        std::fs::write(&kep, b"proba").map_err(|hiba| hiba.to_string())?;
        std::fs::write(&ini, b"[kep.jpg]\r\nstar=yes\r\n").map_err(|hiba| hiba.to_string())?;
        assert!(
            super::super::lomtarba_kerulhet(&kep, false),
            "végleges törlést kérne"
        );
        let (toroltek, hibak) = super::super::torles_vegrehajt(vec![kep.clone()], true, None);
        assert_eq!((toroltek, hibak), (vec![kep.clone()], Vec::new()));
        assert!(!kep.exists(), "a kép a helyén maradt");
        let szoveg = std::fs::read_to_string(&ini).map_err(|hiba| hiba.to_string())?;
        assert!(szoveg.contains("[kep.jpg]"), "{szoveg}");
        drop(std::fs::remove_dir_all(&mappa));
        Ok(())
    }

    #[test]
    fn a_parancs_a_rendszer_lomtaraba_torol() {
        let szoveg = parancs_szovege();
        // a visszavonható törlés jelzője és a kettős nulla lezárás a lényeg
        assert!(szoveg.contains("0x0040"));
        assert!(szoveg.contains("0x0010"));
        assert!(szoveg.contains("0x0004"));
        assert!(szoveg.contains("$m.wFunc = 3"));
        assert!(szoveg.contains("[char]0 + [char]0"));
        assert!(szoveg.contains("SHFileOperationW"));
        assert!(szoveg.contains("$env:PICARUST_TORLES_UT"));
        assert!(szoveg.contains("exit 15"));
    }
}
