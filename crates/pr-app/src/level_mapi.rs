//! Windowsos küldés a MAPI-n át (#983, PicasaPy `mailer/mapi.py` és `_kuldes_mapi`). A
//! `mapi32.dll` közvetlen hívása `unsafe` kód volna, ezért a rendszer PowerShellje végzi, ahogy a
//! lemezről törlést is. A tárgy, a törzs és a mellékletek a szabványos bemeneten, tiszta ASCII
//! JSON-ként mennek át, így sem a konzol kódlapja, sem a parancssor hossza nem számít.

use std::path::PathBuf;

use super::{Atadas, NINCS_LEVELEZO};

const TUL_SOK: &str = "Túl sok mellékletet tartalmaz, ezért nem lehet elküldeni.";
const NEM_TALALHATO: &str = "Nem található a melléklet";
const NEM_NYITHATO: &str = "A mellékletet nem sikerült megnyitni.";
const ISMERETLEN_CIMZETT: &str = "Ismeretlen címzett.";
const NEM_KULDHETO: &str = "Az e-mailt nem lehetett elküldeni.";

/// A `winmapi.h` `MapiFileDescW` és `MapiMessageW` elrendezése; a mezők sorrendje kötött.
const TIPUSOK: &str = "$ErrorActionPreference='Stop'; try { \
     Add-Type -TypeDefinition 'using System; using System.Runtime.InteropServices; \
     public static class PicaMapi { [StructLayout(LayoutKind.Sequential, CharSet=CharSet.Unicode)] \
     public class Melleklet { public int Tartalek; public int Jelzok; public int Hely; \
     [MarshalAs(UnmanagedType.LPWStr)] public string Ut; \
     [MarshalAs(UnmanagedType.LPWStr)] public string Nev; public IntPtr Tipus; } \
     [StructLayout(LayoutKind.Sequential, CharSet=CharSet.Unicode)] \
     public class Level { public int Tartalek; \
     [MarshalAs(UnmanagedType.LPWStr)] public string Targy; \
     [MarshalAs(UnmanagedType.LPWStr)] public string Szoveg; \
     [MarshalAs(UnmanagedType.LPWStr)] public string Fajta; \
     [MarshalAs(UnmanagedType.LPWStr)] public string Datum; \
     [MarshalAs(UnmanagedType.LPWStr)] public string Beszelgetes; public int Jelzok; \
     public IntPtr Felado; public int CimzettDarab; public IntPtr Cimzettek; public int Darab; \
     public IntPtr Mellekletek; } \
     [DllImport(\"mapi32.dll\")] public static extern int MAPISendMailW(IntPtr munkamenet, \
     IntPtr ablak, [In] Level level, int jelzok, int tartalek); }'; ";

/// A levél összeállítása a bemenetről; a `Hely = -1` a „nincs pozíció” (`MAPI_NO_POSITION`).
const OSSZEALLITAS: &str = "$adat = [Console]::In.ReadToEnd() | ConvertFrom-Json; \
     $utak = @($adat.utak); \
     $meret = [System.Runtime.InteropServices.Marshal]::SizeOf([type]'PicaMapi+Melleklet'); \
     $hely = [System.Runtime.InteropServices.Marshal]::AllocHGlobal($meret * $utak.Count); \
     for ($i = 0; $i -lt $utak.Count; $i++) { $m = New-Object PicaMapi+Melleklet; $m.Hely = -1; \
     $m.Ut = [string]$utak[$i]; $m.Nev = [IO.Path]::GetFileName($m.Ut); \
     [System.Runtime.InteropServices.Marshal]::StructureToPtr($m, \
     [IntPtr]($hely.ToInt64() + $i * $meret), $false) }; \
     $level = New-Object PicaMapi+Level; $level.Targy = [string]$adat.targy; \
     $level.Szoveg = [string]$adat.torzs; $level.Darab = $utak.Count; \
     $level.Mellekletek = $hely; ";

/// A levélszerkesztő megnyitása (`MAPI_LOGON_UI | MAPI_DIALOG`); a kód a kimeneten jön vissza.
const KULDES: &str = "[Console]::Out.Write([PicaMapi]::MAPISendMailW([IntPtr]::Zero, \
     [IntPtr]::Zero, $level, 9, 0)) \
     } catch { [Console]::Error.WriteLine($_); exit 1 }";

/// JSON szövegérték úgy, hogy csak ASCII marad benne.
fn json_szoveg(szoveg: &str) -> String {
    let mut ki = String::from("\"");
    for egyseg in szoveg.encode_utf16() {
        match u8::try_from(egyseg) {
            Ok(bajt @ 0x20..=0x7e) if bajt != b'"' && bajt != b'\\' => ki.push(char::from(bajt)),
            _ => ki.push_str(&format!("\\u{egyseg:04x}")),
        }
    }
    ki.push('"');
    ki
}

/// A szkript bemenete; a nem szövegként ábrázolható útvonal hiba.
pub(super) fn bemenet(targy: &str, torzs: &str, utak: &[PathBuf]) -> Result<String, String> {
    let utak = utak
        .iter()
        .map(|ut| ut.to_str().map(json_szoveg).ok_or(NEM_NYITHATO))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(format!(
        "{{\"targy\":{},\"torzs\":{},\"utak\":[{}]}}",
        json_szoveg(targy),
        json_szoveg(torzs),
        utak.join(",")
    ))
}

/// A MAPI válasza (PicasaPy `_kuldes_mapi`): a bezárt levélszerkesztő (1) csendes; ha a hívás
/// maga nem futott le, nincs levelezőprogram.
pub(super) fn eredmeny(kimenet: Result<Vec<u8>, String>) -> Result<Atadas, String> {
    let kod = match kimenet {
        Ok(kimenet) => String::from_utf8_lossy(&kimenet).trim().parse::<u32>().ok(),
        Err(hiba) => {
            crate::naplo(&format!("MAPI-küldés: {hiba}"));
            None
        }
    };
    let szoveg = match kod {
        Some(0) => return Ok(Atadas::Atveve),
        Some(1) => return Ok(Atadas::Bezarva),
        Some(9) => TUL_SOK,
        Some(11) => NEM_TALALHATO,
        Some(12) => NEM_NYITHATO,
        Some(14) => ISMERETLEN_CIMZETT,
        Some(_) => NEM_KULDHETO,
        None => NINCS_LEVELEZO,
    };
    Err(szoveg.to_owned())
}

/// A levélszerkesztő megnyitása a mellékletekkel; a hívás a felhasználó válaszáig állhat.
pub(super) fn kuld(targy: &str, torzs: &str, utak: &[PathBuf]) -> Result<Atadas, String> {
    let bemenet = bemenet(targy, torzs, utak)?;
    let parancs = [TIPUSOK, OSSZEALLITAS, KULDES].concat();
    eredmeny(crate::elso_inditas::meghajtok::powershell_kimenet_bemenettel(&parancs, bemenet))
}

#[cfg(test)]
#[path = "level_mapi_tesztek.rs"]
mod tesztek;
