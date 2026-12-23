//! A Windows rendszer lomtára: a fájl a shell hívásával kerül oda, ahogy a
//! PicasaPy `fileops/trash.py` része teszi. Külső csomag nélkül, a rendszer
//! PowerShellje futtatja; a lemezről jövő út környezeti változóban megy át,
//! aposztróf nem törheti ki. A visszaadott út maga a bemenő út: a fájl a
//! rendszer lomtárában van, onnan a program nem tudja visszahozni.

#[cfg(windows)]
use std::io;
#[cfg(windows)]
use std::path::{Path, PathBuf};

/// A PowerShell parancs szövege. A jelzők a PicasaPy értékei: törlés
/// visszavonható módon, kérdés és haladásjelzés nélkül. A shell 15-ös
/// válasza külön kilépési kódot kap: ilyenkor a fájl nem helyezhető a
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
            "A fájl nem helyezhető a Lomtárba: {}",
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
