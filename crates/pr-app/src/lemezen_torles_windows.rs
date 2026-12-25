//! A Windows rendszer lomtára: a fájl a shell hívásával kerül oda, ahogy a
//! PicasaPy `fileops/trash.py` része teszi. Külső csomag nélkül, a rendszer
//! PowerShellje futtatja; a lemezről jövő út környezeti változóban megy át,
//! aposztróf nem törheti ki. A visszaadott út maga a bemenő út: a fájl a
//! rendszer lomtárban van, onnan a program nem tudja visszahozni.

use slint::ComponentHandle;
#[cfg(windows)]
use std::path::{Path, PathBuf};

/// A parancs eleje: a rendszerhívások bejegyzése és a lemezről jövő út.
#[cfg(any(windows, test))]
const PARANCS_ELEJE: &str = "$ErrorActionPreference='Stop'; try { \
     Add-Type -TypeDefinition 'using System; using System.Text; \
     using System.Runtime.InteropServices; \
     public static class Lomtar { [StructLayout(LayoutKind.Sequential, CharSet=CharSet.Unicode)] \
     public struct Muvelet { public IntPtr hwnd; public uint wFunc; \
     [MarshalAs(UnmanagedType.LPWStr)] public string pFrom; \
     [MarshalAs(UnmanagedType.LPWStr)] public string pTo; public ushort fFlags; \
     public bool fAnyOperationsAborted; public IntPtr hNameMappings; \
     [MarshalAs(UnmanagedType.LPWStr)] public string lpszProgressTitle; } \
     [DllImport(\"shell32.dll\", CharSet=CharSet.Unicode)] \
     public static extern int SHFileOperationW(ref Muvelet muvelet); \
     [DllImport(\"kernel32.dll\", CharSet=CharSet.Unicode)] \
     public static extern bool GetVolumePathNameW(string ut, StringBuilder hely, uint hossz); \
     [DllImport(\"kernel32.dll\", CharSet=CharSet.Unicode)] \
     public static extern uint GetDriveTypeW(string gyoker); \
     [DllImport(\"kernel32.dll\", CharSet=CharSet.Unicode)] \
     public static extern bool GetVolumeNameForVolumeMountPointW(string hely, \
     StringBuilder nev, uint hossz); \
     [DllImport(\"kernel32.dll\", CharSet=CharSet.Unicode)] \
     public static extern uint QueryDosDeviceW(string nev, StringBuilder cel, uint hossz); }'; \
     $ut = $env:PICARUST_TORLES_UT; ";

/// Az őr. A `FOF_NOCONFIRMATION` minden ablakra igent felel, így Lomtár nélkül a shell kérdés
/// nélkül, véglegesen törölne: ezt a törlés ELŐTT kell észrevenni, 15-ös kilépéssel. Lomtár
/// nélkülinek számít a hálózati út, a nem rögzített meghajtó, a `subst`, a kikapcsolt Lomtár
/// és a Lomtár méreténél nagyobb fájl. Ismeretlen meghajtónál hiba jön, a fájl marad. A
/// `subst` vizsgálata az első, mert ott a `GetVolumePathNameW` hibázhat (mérve a CI Windowsán;
/// az őr nélkül a hálózati és a `subst` úton is kérdés nélkül, véglegesen törölt a shell).
#[cfg(any(windows, test))]
const PARANCS_ORZO: &str = "if ($ut.StartsWith('\\\\')) { exit 15 }; \
     $cel = New-Object Text.StringBuilder 1024; \
     if ($ut -match '^[A-Za-z]:' -and [Lomtar]::QueryDosDeviceW($Matches[0], $cel, 1024) -ne 0 \
     -and $cel.ToString().StartsWith('\\??\\')) { exit 15 }; \
     $hely = New-Object Text.StringBuilder 1024; \
     if (-not [Lomtar]::GetVolumePathNameW($ut, $hely, 1024)) { \
     [Console]::Error.WriteLine('GetVolumePathNameW'); exit 2 }; \
     $gyoker = $hely.ToString(); $fajta = [Lomtar]::GetDriveTypeW($gyoker); \
     if ($fajta -lt 2) { [Console]::Error.WriteLine('GetDriveTypeW'); exit 2 }; \
     if ($fajta -ne 3) { exit 15 }; \
     $szabaly = ':\\Software\\Microsoft\\Windows\\CurrentVersion\\Policies\\Explorer'; \
     foreach ($fa in 'HKCU', 'HKLM') { $p = Get-ItemProperty -LiteralPath ($fa + $szabaly) \
     -ErrorAction SilentlyContinue; if ($p.NoRecycleFiles -eq 1) { exit 15 } }; \
     $kotet = New-Object Text.StringBuilder 64; \
     if ([Lomtar]::GetVolumeNameForVolumeMountPointW($gyoker, $kotet, 64) \
     -and $kotet.ToString() -match '\\{[^}]+\\}') { $b = Get-ItemProperty -LiteralPath \
     ('HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\BitBucket\\Volume\\' \
     + $Matches[0]) -ErrorAction SilentlyContinue; \
     if ($b.NukeOnDelete -eq 1) { exit 15 }; \
     if ($null -ne $b.MaxCapacity -and \
     (Get-Item -LiteralPath $ut -Force).Length -gt [int64]$b.MaxCapacity * 1MB) { exit 15 } }; ";

/// Maga a törlés: a jelzők a PicasaPy értékei (visszavonható törlés, kérdés és haladásjelzés
/// nélkül). A shell 15-ös válasza külön kilépési kódot kap.
#[cfg(any(windows, test))]
const PARANCS_TORLES: &str = "$m = New-Object Lomtar+Muvelet; $m.wFunc = 3; \
     $m.pFrom = $ut + [char]0 + [char]0; \
     $m.fFlags = 0x0040 -bor 0x0010 -bor 0x0004; \
     $eredmeny = [Lomtar]::SHFileOperationW([ref]$m); \
     if ($eredmeny -eq 15) { exit 15 } \
     if ($eredmeny -ne 0 -or $m.fAnyOperationsAborted) { \
     [Console]::Error.WriteLine($eredmeny); exit 2 } \
     } catch { [Console]::Error.WriteLine($_); exit 2 }";

/// A PowerShell parancs szövege. A 15-ös kilépésnél a fájl nem kerülhet a lomtárba, és a
/// parancs a fájlhoz nem nyúl.
#[cfg(any(windows, test))]
fn parancs_szovege() -> String {
    [PARANCS_ELEJE, PARANCS_ORZO, PARANCS_TORLES].concat()
}

/// A fájl a rendszer lomtárába kerül; hiba esetén a fájl a helyén marad.
#[cfg(windows)]
pub(crate) fn rendszer_lomtarba(ut: &Path) -> Result<PathBuf, TorlesHiba> {
    // nem `canonicalize`: annak verbatim előtagját a Windows lomtára nem fogadja el
    let abszolut = std::path::absolute(ut).unwrap_or_else(|_| ut.to_path_buf());
    let mut folyamat = std::process::Command::new("powershell.exe");
    folyamat
        .args(["-NoProfile", "-Command", &parancs_szovege()])
        .env("PICARUST_TORLES_UT", &abszolut);
    std::os::windows::process::CommandExt::creation_flags(&mut folyamat, 0x0800_0000);
    let kimenet = folyamat.output().map_err(TorlesHiba::from)?;
    match kimenet.status.code() {
        Some(0) => Ok(ut.to_path_buf()),
        kod => {
            let uzenet = format!(
                "A Lomtárba helyezés nem sikerült (SHFileOperationW={}): {}",
                String::from_utf8_lossy(&kimenet.stderr).trim(),
                ut.display()
            );
            Err((kod, uzenet).into())
        }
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

    /// A mostani jelzőkkel, az őr NÉLKÜL futtatott törlés kilépési kódja: ezt méri a próba.
    #[cfg(windows)]
    fn nyers_torles(ut: &str) -> Result<Option<i32>, String> {
        let parancs = [super::PARANCS_ELEJE, super::PARANCS_TORLES].concat();
        let mut gyerek = std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-Command", &parancs])
            .env("PICARUST_TORLES_UT", ut)
            .spawn()
            .map_err(|hiba| format!("a nyers törlés nem indul: {hiba}"))?;
        let kezdet = std::time::Instant::now();
        while kezdet.elapsed() < std::time::Duration::from_secs(120) {
            if let Some(allapot) = gyerek.try_wait().map_err(|hiba| hiba.to_string())? {
                return Ok(allapot.code());
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        drop(gyerek.kill());
        Err("a nyers törlés 120 mp alatt nem ért véget (párbeszédre várhat)".to_string())
    }

    /// `subst` meghajtó a próba saját mappájára; eldobáskor leválik.
    #[cfg(windows)]
    struct Subst(String);

    #[cfg(windows)]
    impl Drop for Subst {
        fn drop(&mut self) {
            let parancs = [self.0.as_str(), "/D"];
            drop(std::process::Command::new("subst").args(parancs).status());
        }
    }

    #[cfg(windows)]
    fn subst(mappa: &std::path::Path) -> Result<Subst, String> {
        for betu in ('P'..='Z').rev() {
            let meghajto = format!("{betu}:");
            if std::path::Path::new(&format!("{meghajto}\\")).exists() {
                continue;
            }
            let allapot = std::process::Command::new("subst")
                .arg(&meghajto)
                .arg(mappa)
                .status()
                .map_err(|hiba| format!("a subst nem indul: {hiba}"))?;
            if allapot.success() {
                return Ok(Subst(meghajto));
            }
        }
        Err("nincs szabad meghajtóbetű a subst számára".to_string())
    }

    /// Lomtár nélküli úton (a saját ideiglenes mappa UNC-n és `subst` meghajtón) a kép a kérdés
    /// előtt nem törlődhet. A `MERES 722` sorok azt is kiírják, mit tesz a Shell a mostani
    /// jelzőkkel az őr nélkül: a kilépési kódot, és hogy a fájl megmaradt-e.
    #[cfg(windows)]
    #[test]
    fn lomtar_nelkuli_uton_a_kep_a_helyen_marad_es_kerdest_ker() -> Result<(), String> {
        let folyamat = std::process::id();
        let mappa = std::env::temp_dir().join(format!("picarust-lomtar-nelkul-{folyamat}"));
        std::fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
        let teljes = mappa.to_string_lossy().into_owned();
        let (betu, maradek) = teljes
            .split_once(":\\")
            .ok_or("az ideiglenes mappa nem meghajtóbetűs")?;
        let unc = format!("\\\\localhost\\{betu}$\\{maradek}");
        let meghajto = subst(&mappa)?;
        let utak = [("UNC", unc), ("subst", format!("{}\\", meghajto.0))];
        for (fajta, gyoker) in utak {
            let gyoker = gyoker.trim_end_matches('\\');
            let nev = format!("picarust-nyers-{fajta}-{folyamat}.jpg");
            std::fs::write(mappa.join(&nev), b"proba").map_err(|hiba| hiba.to_string())?;
            let kod = nyers_torles(&format!("{gyoker}\\{nev}"))?;
            let a_helyen = mappa.join(&nev).exists();
            let jeloles = nev.trim_end_matches(".jpg");
            let lomtarban = lomtar_elemei()?
                .into_iter()
                .find(|(elem, _, _)| elem.trim_end_matches(".jpg") == jeloles);
            let sor = format!(
                "MERES 722 őr nélkül, {fajta}: kilépési kód={kod:?}, a helyén={a_helyen}, \
                 a Lomtárban={}\n",
                lomtarban.is_some()
            );
            std::io::Write::write_all(&mut std::io::stdout(), sor.as_bytes())
                .map_err(|hiba| hiba.to_string())?;
            if let Some((_, _, lomtar_ut)) = lomtarban {
                sajat_elem_torlese(&lomtar_ut)?;
            }
            // az őrrel: a kép marad, és a hívó külön kérdést kap
            let nev = format!("picarust-orzott-{fajta}-{folyamat}.jpg");
            std::fs::write(mappa.join(&nev), b"proba").map_err(|hiba| hiba.to_string())?;
            let ut = std::path::PathBuf::from(format!("{gyoker}\\{nev}"));
            let eredmeny = super::rendszer_lomtarba(&ut);
            assert!(
                matches!(eredmeny, Err(super::TorlesHiba::Azonnali)),
                "{fajta}: {eredmeny:?}"
            );
            let tartalom = std::fs::read(mappa.join(&nev)).map_err(|hiba| hiba.to_string())?;
            assert_eq!(tartalom, b"proba", "{fajta}: a kép a kérdés előtt eltűnt");
        }
        drop(meghajto);
        drop(std::fs::remove_dir_all(&mappa));
        Ok(())
    }

    /// A Lomtár korlátja fölötti fájl kérdést kér, és a helyén marad. A korlát a
    /// próba saját beállítása a felhasználó Lomtár-bejegyzésében, a végén visszaáll. A
    /// tiltó házirend és a minden fájlra vonatkozó kapcsoló itt nem állítható be, mert a
    /// párhuzamosan futó többi próba törlését is módosítaná, azok kézi mérésre valók.
    /// Csak a CI eldobható gépén fut: a szűkebb korlát egy valódi felhasználó Lomtárát ürítené.
    #[cfg(windows)]
    #[test]
    fn a_lomtar_meretkorlatjanal_nagyobb_fajl_kerdest_ker() -> Result<(), String> {
        if std::env::var_os("GITHUB_ACTIONS").is_none() {
            return Ok(());
        }
        let mappa =
            std::env::temp_dir().join(format!("picarust-lomtar-korlat-{}", std::process::id()));
        std::fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
        let fajl = mappa.join("nagy.jpg");
        std::fs::write(&fajl, vec![7u8; 2 * 1024 * 1024]).map_err(|hiba| hiba.to_string())?;
        let betu = mappa
            .to_string_lossy()
            .chars()
            .next()
            .ok_or("az ideiglenes mappa nem meghajtóbetűs")?;
        let parancs = "$betu = $env:PICARUST_KORLAT_BETU; \
             $azonosito = (Get-Volume -DriveLetter $betu).UniqueId; \
             if ($azonosito -notmatch '\\{[^}]+\\}') { exit 2 }; \
             $ut = 'HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\BitBucket\\Volume\\' + $Matches[0]; \
             if ($env:PICARUST_KORLAT_MUVELET -eq 'olvas') { \
             $regi = (Get-ItemProperty -LiteralPath $ut -ErrorAction SilentlyContinue).MaxCapacity; \
             if ($null -eq $regi) { [Console]::WriteLine('nincs') } \
             else { [Console]::WriteLine($regi) }; exit 0 }; \
             if (-not (Test-Path -LiteralPath $ut)) { New-Item -Path $ut -Force | Out-Null }; \
             if ($env:PICARUST_KORLAT_ERTEK -eq 'nincs') { \
             Remove-ItemProperty -LiteralPath $ut -Name MaxCapacity -ErrorAction SilentlyContinue } \
             else { Set-ItemProperty -LiteralPath $ut -Name MaxCapacity \
             -Value ([int]$env:PICARUST_KORLAT_ERTEK) }";
        let futtat = |muvelet: &str, ertek: &str| -> Result<String, String> {
            let kimenet = std::process::Command::new("powershell.exe")
                .args(["-NoProfile", "-Command", parancs])
                .env("PICARUST_KORLAT_BETU", betu.to_string())
                .env("PICARUST_KORLAT_MUVELET", muvelet)
                .env("PICARUST_KORLAT_ERTEK", ertek)
                .output()
                .map_err(|hiba| format!("a korlát beállítása nem indul: {hiba}"))?;
            if kimenet.status.success() {
                Ok(String::from_utf8_lossy(&kimenet.stdout).trim().to_string())
            } else {
                Err(format!(
                    "a korlát beállítása nem sikerül: {}",
                    String::from_utf8_lossy(&kimenet.stderr).trim()
                ))
            }
        };
        let regi = futtat("olvas", "")?;
        let beallitva = futtat("ir", "1");
        let eredmeny = super::rendszer_lomtarba(&fajl);
        let vissza = futtat("ir", &regi);
        beallitva?;
        assert!(
            matches!(eredmeny, Err(super::TorlesHiba::Azonnali)),
            "{eredmeny:?}"
        );
        assert_eq!(
            std::fs::metadata(&fajl).map(|adat| adat.len()).ok(),
            Some(2 * 1024 * 1024),
            "a kép a kérdés előtt eltűnt vagy megváltozott"
        );
        vissza?;
        drop(std::fs::remove_dir_all(&mappa));
        Ok(())
    }

    #[test]
    fn a_parancs_a_torles_elott_ellenorzi_hogy_van_e_lomtar() {
        let szoveg = parancs_szovege();
        let hivas = szoveg.find("::SHFileOperationW([ref]").unwrap_or(0);
        assert!(hivas > 0, "nincs törlő hívás");
        for ellenorzes in [
            "$ut.StartsWith('\\\\')",
            "::GetVolumePathNameW(",
            "::GetDriveTypeW(",
            "::QueryDosDeviceW(",
            "$fajta -ne 3",
            ".NoRecycleFiles",
            "$p.NoRecycleFiles -eq 1",
            ".NukeOnDelete",
            "$b.NukeOnDelete -eq 1",
            ".MaxCapacity",
            "-gt [int64]$b.MaxCapacity * 1MB",
            "exit 15",
        ] {
            assert!(
                szoveg[..hivas].contains(ellenorzes),
                "a törlés előtt hiányzik: {ellenorzes}"
            );
        }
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
        assert!(szoveg.contains("if ($eredmeny -eq 15) { exit 15 }"));
    }
}

/// A végleges törlést kérő kérdés szövege, ahogy a PicasaPy kérdezi.
pub(crate) fn azonnali_kerdes_mutat(f: &super::AthelyezesAllapot<'_>) {
    f.set_cim("Elemek törlése".into());
    f.set_szoveg(
        "A fájl nem helyezhető át a Kukába, a program azonnal törölni fogja. \
         Biztosan folytatja a műveletet?"
            .into(),
    );
    f.set_gomb("Törlés".into());
    f.set_torles_ne_kerdezzen(false);
    // saját ablaka van (torles_kulon_kerdes.slint), a közös lapot nem foglalja
    f.set_torles_torol_fokusz(false);
    f.set_torles_azonnali(true);
}

pub(crate) fn vegleges_torles_dupla_valasz(
    kod: i32,
    torles_kezdet: Option<std::time::Instant>,
    megse_kezdet: Option<std::time::Instant>,
) -> bool {
    let vedelem = std::time::Duration::from_millis(400);
    (kod == 1 && torles_kezdet.is_some_and(|i| i.elapsed() < vedelem))
        || (kod == 0 && megse_kezdet.is_some_and(|i| i.elapsed() < vedelem))
}

/// Takarja-e most más ablak a végleges törlés kérdését. A jelszóablak a kérdés fölött rajzolódik,
/// ezért alatta a kérdés nem kaphat billentyűt.
pub(crate) fn azonnali_kerdes_takarva(app: &crate::AppWindow) -> bool {
    let f = app.global::<super::AthelyezesAllapot>();
    !app.global::<crate::TarsitasAllapot>().get_hiba().is_empty()
        || f.get_lap() != super::AthelyezesLap::Nincs
        || f.get_export_nyitva()
        || app
            .global::<crate::felulet_generalt::RejtettJelszoAllapot>()
            .get_nyitva()
}

/// Nyílhat-e a végleges törlés külön kérdése. Amíg hibaablak, másik párbeszéd, a jelszóablak
/// vagy az Exportálás látszik, nem; a nyitott kérdés is félreáll előlük, a sorban álló kép kérdése
/// pedig a bezárásuk után nyílik meg újra.
pub(crate) fn azonnali_kerdes_nyilhat(app: &crate::AppWindow) -> bool {
    let f = app.global::<super::AthelyezesAllapot>();
    let takarva = azonnali_kerdes_takarva(app);
    if takarva {
        f.set_torles_azonnali(false);
        // a Másodpéldányok félretett kérdése is újra nyílik, a válasza addig nem övé
        app.global::<crate::felulet_generalt::DuplikatumAllapot>()
            .set_vegleges_torles_kerdes(false);
    }
    !takarva && !f.get_torles_azonnali()
}

/// Jóváhagyás után a kép végleg törlődik; a saját szakasza megmarad, ahogy a PicasaPy
/// `delete_photo_permanently` része is csak a kísérők szakaszát törli.
pub(super) fn azonnali_torlest_indit(
    ut: std::path::PathBuf,
    ki: std::sync::mpsc::Sender<super::TorlesJel>,
) {
    std::thread::spawn(move || {
        // próbában a kép melletti `.varj` fájl tartja nyitva a törlést, amíg a próba el nem veszi
        #[cfg(test)]
        while ut.with_extension("varj").exists() {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let (toroltek, hibak, _) =
            torles_vegrehajt_azonnalival(vec![ut], false, None, &super::lomtarba);
        let uzenet = (!hibak.is_empty()).then(|| hibak.join("\n"));
        drop(ki.send(super::TorlesJel::Kesz(toroltek, uzenet, Vec::new())));
    });
}

pub(super) fn torles_szovege(db: usize, lomtar: bool) -> (&'static str, String, &'static str) {
    let (uzenet, gomb) = match (lomtar, db <= 1) {
        (true, true) => ("Biztosan a Kukába szeretné küldeni a kijelölt fájlt? (Így az összes olyan albumból is el fog tűnni, amelyben eddig látható volt.)".into(), "Kép törlése"),
        (true, false) => (format!("Biztosan a Kukába szeretné küldeni a(z) {db} kijelölt elemet?\n(Így az összes olyan albumból is el fognak tűnni, amelyben eddig láthatók voltak.)"), "Elemek törlése"),
        (false, true) => ("Biztosan végleg törli a kijelölt fájlt? (A művelet nem vonható vissza.)".into(), "Fájl törlése"),
        (false, false) => (format!("Biztosan törli a kijelölt {db} fájlt? (A művelet nem vonható vissza.)"), "Fájlok törlése"),
    };
    ("Elemek törlése", uzenet, gomb)
}
pub(super) fn torles_csoportok(
    utak: Vec<std::path::PathBuf>,
    van_lomtar: impl Fn(&std::path::Path) -> bool,
) -> Vec<(Vec<std::path::PathBuf>, bool)> {
    let (mut lomtaros, mut vegleges) = (Vec::new(), Vec::new());
    for ut in utak {
        if van_lomtar(&ut) {
            lomtaros.push(ut)
        } else {
            vegleges.push(ut)
        }
    }
    [(lomtaros, true), (vegleges, false)]
        .into_iter()
        .filter(|(u, _)| !u.is_empty())
        .collect()
}
pub(super) fn kerdes_mutat(f: &super::AthelyezesAllapot<'_>, db: usize, lomtar: bool) {
    let (cim, uzenet, gomb) = torles_szovege(db, lomtar);
    f.set_cim(cim.into());
    f.set_szoveg(uzenet.into());
    f.set_gomb(gomb.into());
    f.set_torles_ne_kerdezzen(false);
    // beragadt jelző nem viheti a sima kérdést a végleges ágra
    f.set_torles_azonnali(false);
    f.set_torles_jelolo(true);
    f.set_lap(super::AthelyezesLap::Megerosites);
}
pub(super) fn torles_kulcs(lomtar: bool) -> &'static str {
    if lomtar {
        "confirm/delete/remember"
    } else {
        "confirm/deletePermanently/remember"
    }
}

/// A törlés hibája: a 15-ös válasz külön kérdést kér, a többi hibaüzenet.
#[derive(Debug)]
pub(crate) enum TorlesHiba {
    Azonnali,
    Uzenet(String),
}
impl From<String> for TorlesHiba {
    fn from(uzenet: String) -> Self {
        Self::Uzenet(uzenet)
    }
}
/// A parancs kilépési kódja és hibaüzenete: a 15-ös válasznál a fájl érintetlen, és a hívó
/// külön kérdést tesz fel.
impl From<(Option<i32>, String)> for TorlesHiba {
    fn from((kod, uzenet): (Option<i32>, String)) -> Self {
        if kod == Some(15) {
            Self::Azonnali
        } else {
            Self::Uzenet(uzenet)
        }
    }
}
impl From<std::io::Error> for TorlesHiba {
    fn from(hiba: std::io::Error) -> Self {
        Self::Uzenet(hiba.to_string())
    }
}
impl std::fmt::Display for TorlesHiba {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Azonnali => write!(f, "a fájl nem kerülhet a Kukába"),
            Self::Uzenet(uzenet) => write!(f, "{uzenet}"),
        }
    }
}

#[cfg(test)]
pub(super) fn torles_vegrehajt(
    utak: Vec<std::path::PathBuf>,
    lomtar: bool,
    gyoker: Option<std::path::PathBuf>,
) -> (Vec<std::path::PathBuf>, Vec<String>) {
    let (toroltek, hibak, _) = torles_vegrehajt_azonnalival(utak, lomtar, gyoker, &super::lomtarba);
    (toroltek, hibak)
}
/// A 15-ös választ kapott képek külön listában jönnek vissza, külön kérdésre.
pub(super) fn torles_vegrehajt_azonnalival(
    utak: Vec<std::path::PathBuf>,
    lomtar: bool,
    gyoker: Option<std::path::PathBuf>,
    lomtar_fuggveny: &super::LomtarHivas,
) -> (
    Vec<std::path::PathBuf>,
    Vec<String>,
    Vec<std::path::PathBuf>,
) {
    let (mut toroltek, mut hibak, mut azonnali) = (Vec::new(), Vec::new(), Vec::new());
    for ut in &utak {
        if !ut.exists() {
            hibak.push(format!("A fájl nem létezik: {}", ut.display()));
            continue;
        }
        match super::kep_torlese(ut, lomtar, gyoker.as_deref(), lomtar_fuggveny) {
            Ok(uzenet) => {
                toroltek.push(ut.clone());
                hibak.extend(uzenet);
            }
            Err(TorlesHiba::Azonnali) => azonnali.push(ut.clone()),
            Err(TorlesHiba::Uzenet(uzenet)) => hibak.push(uzenet),
        }
    }
    (toroltek, hibak, azonnali)
}

pub(super) fn torlest_indit(
    csoportok: Vec<(Vec<std::path::PathBuf>, bool)>,
    gyoker: Option<std::path::PathBuf>,
    ki: std::sync::mpsc::Sender<super::TorlesJel>,
    lomtar_fuggveny: &super::LomtarFuggveny,
) {
    let lomtar_fuggveny = std::sync::Arc::clone(lomtar_fuggveny);
    std::thread::spawn(move || {
        let (mut toroltek, mut hibak, mut azonnali) = (Vec::new(), Vec::new(), Vec::new());
        for (utak, lomtar) in csoportok {
            let (t, h, a) =
                torles_vegrehajt_azonnalival(utak, lomtar, gyoker.clone(), &*lomtar_fuggveny);
            toroltek.extend(t);
            hibak.extend(h);
            azonnali.extend(a);
        }
        let uzenet = (!hibak.is_empty()).then(|| hibak.join("\n"));
        drop(ki.send(super::TorlesJel::Kesz(toroltek, uzenet, azonnali)));
    });
}
