//! A regisztrációs adatbázis lekérdezése PowerShellel (#395). A szkript semmit nem értelmez,
//! csak adatot gyűjt: a kiterjesztés négy forráskulcsát, majd minden ott megnevezett program és
//! ProgID parancsának kulcsait írja ki a `megnyitas_ezzel_regiszter.rs` kivonatalakjában. Az
//! értelmezés ott van, rögzített bemenettel tesztelve.
//!
//! A szkript `-EncodedCommand` kapcsolóval megy (UTF-16LE, base64), így a parancssori
//! idézőjelezés nem számít, és a kimenet nyers UTF-8 bájtokban jön a szabványos kimenetre, így
//! az ékezetes nevek a konzol kódlapjától függetlenül épek. A rendszerhívás platformfüggetlenül
//! fordul (máshol a `powershell` nem található, a lekérdezés `None`); a valódi próbát a
//! windowsos CI-láb futtatja.

use std::process::{Command, Stdio};

/// A kiterjesztés (a ponton túl) legfeljebb ennyi jele lehet.
const KITERJESZTES_MAX: usize = 40;

/// A kivonatot gyűjtő szkript; a `$ext` változót a hívó állítja be előtte.
const GYUJTO: &str = r#"
$ErrorActionPreference = 'SilentlyContinue'
$roots = @{ HKCR = [Microsoft.Win32.Registry]::ClassesRoot; HKCU = [Microsoft.Win32.Registry]::CurrentUser }
$t = [string][char]9
$n = [string][char]10
$sb = New-Object System.Text.StringBuilder
$cands = New-Object System.Collections.ArrayList
function Clean([string]$s) { return ($s -replace '[\t\r\n]', ' ') }
function Dump([string]$path, [bool]$collect) {
  $key = $null
  try {
    $i = $path.IndexOf('\')
    $key = $roots[$path.Substring(0, $i)].OpenSubKey($path.Substring($i + 1))
  } catch { return }
  if ($null -eq $key) { return }
  [void]$sb.Append('K' + $t + (Clean $path) + $n)
  foreach ($name in $key.GetValueNames()) {
    $data = ''
    $kind = $key.GetValueKind($name)
    if ($kind -eq [Microsoft.Win32.RegistryValueKind]::String -or $kind -eq [Microsoft.Win32.RegistryValueKind]::ExpandString) {
      $data = [string]$key.GetValue($name)
    }
    [void]$sb.Append('V' + $t + (Clean $name) + $t + (Clean $data) + $n)
    if ($collect) {
      [void]$cands.Add($name)
      if ($data.Length -gt 0) { [void]$cands.Add($data) }
    }
  }
  foreach ($sub in $key.GetSubKeyNames()) {
    [void]$sb.Append('S' + $t + (Clean $sub) + $n)
    if ($collect) { [void]$cands.Add($sub) }
  }
  $key.Close()
}
$fe = 'HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts\' + $ext
Dump ($fe + '\OpenWithList') $true
Dump ($fe + '\OpenWithProgids') $true
Dump ('HKCR\' + $ext + '\OpenWithProgids') $true
Dump ('HKCR\' + $ext + '\OpenWithList') $true
foreach ($c in ($cands | Select-Object -Unique)) {
  if ($c.Length -eq 0 -or $c.Length -gt 200 -or $c.Contains('\')) { continue }
  Dump ('HKCR\Applications\' + $c) $false
  Dump ('HKCR\Applications\' + $c + '\shell\open\command') $false
  Dump ('HKCR\' + $c + '\shell\open') $false
  Dump ('HKCR\' + $c + '\shell\open\command') $false
}
$bytes = [System.Text.Encoding]::UTF8.GetBytes($sb.ToString())
$out = [Console]::OpenStandardOutput()
$out.Write($bytes, 0, $bytes.Length)
$out.Flush()
"#;

/// Egyidézőjeles PowerShell-szöveg: a PowerShell idézőjelként kezeli a típusos aposztrófokat is,
/// ezért mindegyik megkettőzve kerül bele.
pub fn ps_szoveg(szoveg: &str) -> String {
    let mut ki = String::from("'");
    for jel in szoveg.chars() {
        ki.push(jel);
        if matches!(
            jel,
            '\'' | '\u{2018}' | '\u{2019}' | '\u{201A}' | '\u{201B}'
        ) {
            ki.push(jel);
        }
    }
    ki.push('\'');
    ki
}

/// Olyan kiterjesztés, amely nem törheti ki a szkriptből: pont, majd betűk, számjegyek, `_`,
/// `-` és `+`. A fájlnévből jön, tehát megbízhatatlan.
fn veszelytelen(kiterjesztes: &str) -> bool {
    let Some(nev) = kiterjesztes.strip_prefix('.') else {
        return false;
    };
    (1..=KITERJESZTES_MAX).contains(&nev.chars().count())
        && nev
            .chars()
            .all(|jel| jel.is_alphanumeric() || matches!(jel, '_' | '-' | '+'))
}

/// A lekérdező szkript a kiterjesztésre (ponttal); `None`, ha a kiterjesztés nem veszélytelen.
pub fn szkript(kiterjesztes: &str) -> Option<String> {
    veszelytelen(kiterjesztes).then(|| format!("$ext = {}\n{GYUJTO}", ps_szoveg(kiterjesztes)))
}

const BASE64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// A PowerShell `-EncodedCommand` kapcsolójának szövege: a szkript UTF-16LE bájtjai, base64-ben.
pub fn kodolt(szkript: &str) -> String {
    let bajtok: Vec<u8> = szkript.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let mut ki = String::with_capacity(bajtok.len().div_ceil(3) * 4);
    for darab in bajtok.chunks(3) {
        let bajt = |hely: usize| u32::from(darab.get(hely).copied().unwrap_or(0));
        let ertek = (bajt(0) << 16) | (bajt(1) << 8) | bajt(2);
        for (hely, eltolas) in [18_u32, 12, 6, 0].into_iter().enumerate() {
            // egy bájt két jelet ad, kettő hármat, három négyet; a többi helyen `=` áll
            if hely <= darab.len() {
                let jel = usize::try_from((ertek >> eltolas) & 63).unwrap_or(0);
                ki.push(char::from(BASE64.get(jel).copied().unwrap_or(b'A')));
            } else {
                ki.push('=');
            }
        }
    }
    ki
}

/// A szkript futtatása PowerShellben; a szabványos kimenet UTF-8 szövegként. `None`, ha a
/// PowerShell nem indult el vagy hibával lépett ki.
pub fn futtat(szkript: &str) -> Option<String> {
    let mut parancs = Command::new("powershell");
    parancs
        .args(["-NoProfile", "-NonInteractive", "-EncodedCommand"])
        .arg(kodolt(szkript))
        .stdin(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // nem nyit konzolablakot
        parancs.creation_flags(0x0800_0000);
    }
    let kimenet = parancs
        .output()
        .ok()
        .filter(|kimenet| kimenet.status.success())?;
    Some(String::from_utf8_lossy(&kimenet.stdout).into_owned())
}

/// A regisztrációs adatbázis kivonata a kiterjesztésre (ponttal); `None`, ha a lekérdezés nem
/// sikerült.
pub fn kivonat(kiterjesztes: &str) -> Option<String> {
    futtat(&szkript(kiterjesztes)?)
}

#[cfg(test)]
#[path = "megnyitas_ezzel_regiszter_lekerdezes_tesztek.rs"]
mod tesztek;
