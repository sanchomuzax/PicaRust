//! A Print Screen képernyőfelvétele (#1017, PicasaPy `screen_capture.py`): Windowson
//! háttérszál figyeli a Print Screen és a Print billentyűt. Módosító nélkül az asztal, Ctrl
//! mellett az elöl lévő, Alt mellett a kurzor alatti ablak kerül a Képek
//! `Picasa` almappába, 24 bites BMP-ként, cím és helyi dátum-idő nevén, ütközésnél
//! sorszámmal; a mappa a `.picasa.ini` besorolása szerint a Projektek közé kerül,
//! a mentésről az értesítő cellája szól. A `Preferences/EnableScreenCap` alapból bekapcsolt;
//! kikapcsolva és nem Windowson csendben kimarad. A Win32-hívás `unsafe` vagy új
//! csomag volna, ezért a rendszer PowerShellje kérdezi le és készíti a képet.
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use slint::{ComponentHandle, Model, Timer, TimerMode, VecModel};

use crate::{AppWindow, HibasavAllapot, MentesiCella};

const KULCS: &str = "Preferences/EnableScreenCap";
/// Az értesítőcella felirata, a PicasaPy hivatalos magyar szövege.
const FELIRAT: &str = "A képernyőfelvétel mentése sikerült";
const TARTALEK_NEV: &str = "Fullscreen capture";

fn engedelyezve(ertek: Option<&str>) -> bool {
    !matches!(
        ertek.map(|e| e.trim().to_lowercase()).as_deref(),
        Some("0" | "false" | "no" | "off")
    )
}

fn celmappa(kepek: &Path, nyelv: Option<&str>) -> PathBuf {
    let picasa = kepek.join("Picasa");
    let (sajat, masik) = if nyelv.is_some_and(|n| n.to_lowercase().starts_with("en")) {
        ("Screen Captures", "Képernyőfelvételek")
    } else {
        ("Képernyőfelvételek", "Screen Captures")
    };
    if !picasa.join(sajat).is_dir() && picasa.join(masik).is_dir() {
        picasa.join(masik)
    } else {
        picasa.join(sajat)
    }
}

fn biztonsagos_nev(ertek: &str) -> String {
    let tisztitott: String = ertek
        .chars()
        .map(|jel| {
            if (jel as u32) < 32 || "<>:\"/\\|?*".contains(jel) {
                '_'
            } else {
                jel
            }
        })
        .collect();
    tisztitott
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .trim_end_matches([' ', '.'])
        .to_owned()
}

/// Az első szabad fájlnév a mappában; ütközésnél `-001` alakú sorszám.
fn szabad_ut(mappa: &Path, cim: &str, datum_ido: &str) -> PathBuf {
    let cim = biztonsagos_nev(cim);
    let alap = if cim.is_empty() {
        biztonsagos_nev(TARTALEK_NEV)
    } else {
        cim
    };
    let torzs = format!("{alap} {}", biztonsagos_nev(datum_ido))
        .trim()
        .to_owned();
    let elso = mappa.join(format!("{torzs}.bmp"));
    if !elso.exists() {
        return elso;
    }
    (1..)
        .map(|sorszam| mappa.join(format!("{torzs}-{sorszam:03}.bmp")))
        .find(|ut| !ut.exists())
        .unwrap_or(elso)
}

/// Az ideiglenes kép végleges neve és a mappa besorolása a Projektek közé.
/// Háttérszálon hívandó: lemezt ír.
fn veglegesit(
    mappa: &Path,
    ideiglenes: &str,
    cim: &str,
    datum_ido: &str,
) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(mappa)?;
    pr_ini::folder_category::set_folder_category(
        mappa,
        pr_ini::folder_category::PROJECTS_CATEGORY,
    )?;
    // két egyidejű mentés sem írhatja felül egymást: a foglalt nevet a
    // létrehozás foglalja le, ütközésnél a következő sorszám jön
    loop {
        let cel_ut = szabad_ut(mappa, cim, datum_ido);
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&cel_ut)
        {
            Ok(fajl) => {
                drop(fajl);
                std::fs::rename(mappa.join(ideiglenes), &cel_ut)?;
                return Ok(cel_ut);
            }
            Err(hiba) if hiba.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(hiba) => return Err(hiba),
        }
    }
}

/// A PowerShell-figyelő: a billentyű lekérdezése és a képkészítés egy folyamatban.
/// Soronként `MENTVE`, a cím és a dátum-idő UTF-16 számsora, az
/// ideiglenes fájl neve, tabulátorral elválasztva.
const FIGYELO: &str = r#"
Add-Type -AssemblyName System.Drawing; Add-Type @'
using System; using System.Runtime.InteropServices; using System.Text;
public static class Kepernyo {
 [DllImport("user32.dll")] public static extern short GetAsyncKeyState(int v);
 [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
 [DllImport("user32.dll")] public static extern IntPtr WindowFromPoint(int x, int y);
 [DllImport("user32.dll")] public static extern bool GetCursorPos(out int x, out int y);
 [DllImport("user32.dll")] public static extern int GetSystemMetrics(int i);
 [DllImport("user32.dll", CharSet=CharSet.Unicode)]
 public static extern int GetWindowTextW(IntPtr h, StringBuilder s, int n);
 [StructLayout(LayoutKind.Sequential)] public struct Rect { public int Bal,Felso,Jobb,Also; }
 [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out Rect r);
 public static bool Lent(int v) { return (GetAsyncKeyState(v) & 0x8000) != 0; }
 public static IntPtr KurzorAblaka() { int x,y;
  return GetCursorPos(out x, out y) ? WindowFromPoint(x,y) : IntPtr.Zero; }
 public static string Cim(IntPtr h) { var s = new StringBuilder(512);
  return GetWindowTextW(h, s, s.Capacity) > 0 ? s.ToString() : ""; } }
'@
function Kod($t) { (($t.ToCharArray() | ForEach-Object { [int]$_ }) -join ',') }
$mappa = $env:PICARUST_KEPERNYO_MAPPA; $sorszam = 0
while ($true) { if ([Kepernyo]::Lent(0x2C) -or [Kepernyo]::Lent(0x2A)) { try {
   $alt = [Kepernyo]::Lent(0x12); $ctrl = [Kepernyo]::Lent(0x11); $vx=[Kepernyo]::GetSystemMetrics(76); $vy=[Kepernyo]::GetSystemMetrics(77)
   $vjobb=$vx+[Kepernyo]::GetSystemMetrics(78); $valso=$vy+[Kepernyo]::GetSystemMetrics(79)
   $ablak=[IntPtr]::Zero; $cim=''; $jobb=$null
   if ($alt) { $ablak=[Kepernyo]::KurzorAblaka() }
   elseif ($ctrl) { $ablak=[Kepernyo]::GetForegroundWindow() }
   if ($ablak -ne [IntPtr]::Zero) { $r=New-Object Kepernyo+Rect
    if ([Kepernyo]::GetWindowRect($ablak,[ref]$r)) {
     $bal=[Math]::Max($r.Bal,$vx); $felso=[Math]::Max($r.Felso,$vy)
     $jobb=[Math]::Min($r.Jobb,$vjobb); $also=[Math]::Min($r.Also,$valso)
     $cim=[Kepernyo]::Cim($ablak) } }
   if ($null -eq $jobb -or $jobb -le $bal -or $also -le $felso) {
    $bal=$vx; $felso=$vy; $jobb=$vjobb; $also=$valso; $cim='' }
   $szel=$jobb-$bal; $mag=$also-$felso
   if ($szel -gt 0 -and $mag -gt 0) { [IO.Directory]::CreateDirectory($mappa) | Out-Null; $sorszam++; $nev=".picarust-kepernyo-$PID-$sorszam.tmp"
    $kep=New-Object Drawing.Bitmap($szel,$mag,[Drawing.Imaging.PixelFormat]::Format24bppRgb)
    $rajz=[Drawing.Graphics]::FromImage($kep); $rajz.CopyFromScreen($bal,$felso,0,0,(New-Object Drawing.Size($szel,$mag)))
    $rajz.Dispose(); $kep.Save((Join-Path $mappa $nev),[Drawing.Imaging.ImageFormat]::Bmp)
    $kep.Dispose(); [Console]::Out.WriteLine("MENTVE`t$(Kod $cim)`t$(Kod (Get-Date).ToString('g'))`t$nev")
    [Console]::Out.Flush() } } catch { }; $hatar=(Get-Date).AddSeconds(2)
  while (([Kepernyo]::Lent(0x2C) -or [Kepernyo]::Lent(0x2A)) -and (Get-Date) -lt $hatar) {
   Start-Sleep -Milliseconds 20 } }
 Start-Sleep -Milliseconds 20 }
"#;

/// Egy kódegység-sor szöveggé; hibás sor üres szöveget ad.
fn kodolt_szoveg(ertek: &str) -> String {
    let egysegek: Vec<u16> = ertek
        .split(',')
        .filter_map(|szam| szam.trim().parse().ok())
        .collect();
    String::from_utf16_lossy(&egysegek)
}

/// A figyelő indítása, ha a rendszer és a beállítás engedi; a mentett képek
/// útja a csatornán érkezik. Nem Windowson csendben `None`.
fn figyelo_indit(gyorstar: &Path) -> Option<Receiver<PathBuf>> {
    if !cfg!(windows) {
        return None;
    }
    let gyorstar = gyorstar.to_owned();
    let (ki, be) = mpsc::channel();
    std::thread::spawn(move || {
        if !engedelyezve(crate::beallitas_tar::ertek(&gyorstar, KULCS).as_deref()) {
            return;
        }
        let kepek = crate::beallitas_tar::rendszermappak_feloldasa()
            .mypics
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                std::env::var_os("USERPROFILE")
                    .map(PathBuf::from)
                    .unwrap_or_else(|| PathBuf::from("."))
                    .join("Pictures")
            });
        let nyelv = crate::beallitas_tar::ertek(&gyorstar, "general/language");
        let mappa = celmappa(&kepek, nyelv.as_deref());
        let mut parancs = std::process::Command::new(
            std::env::var_os("SystemRoot")
                .map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from)
                .join(r"System32\WindowsPowerShell\v1.0\powershell.exe"),
        );
        parancs
            .args(["-NoProfile", "-NonInteractive", "-Command", FIGYELO])
            .env("PICARUST_KEPERNYO_MAPPA", &mappa)
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null());
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut parancs, 0x0800_0000);
        let Ok(mut folyamat) = parancs.spawn() else {
            return;
        };
        let Some(kimenet) = folyamat.stdout.take() else {
            return;
        };
        for sor in BufReader::new(kimenet).lines().map_while(Result::ok) {
            let mut reszek = sor.split('\t');
            if reszek.next() != Some("MENTVE") {
                continue;
            }
            let (Some(cim), Some(datum), Some(nev)) = (reszek.next(), reszek.next(), reszek.next())
            else {
                continue;
            };
            match veglegesit(&mappa, nev, &kodolt_szoveg(cim), &kodolt_szoveg(datum)) {
                Ok(ut) => {
                    if ki.send(ut).is_err() {
                        break;
                    }
                }
                Err(hiba) => crate::naplo(&format!("a kepernyofelvetel mentese elbukott: {hiba}")),
            }
        }
        drop(folyamat.kill());
    });
    Some(be)
}

/// A mentett képek értesítő cellája; a kattintást a meglévő értesítő üteme viszi.
fn cellakat_kot(app: &AppWindow, be: Receiver<PathBuf>) -> Timer {
    let gyenge = app.as_weak();
    let mut kovetkezo = -1_i32;
    let idozito = Timer::default();
    idozito.start(TimerMode::Repeated, Duration::from_millis(200), move || {
        let Some(app) = gyenge.upgrade() else { return };
        while let Ok(ut) = be.try_recv() {
            let ablak = app.global::<HibasavAllapot>();
            let modell = ablak.get_mentesi_cellak();
            if let Some(cellak) = modell.as_any().downcast_ref::<VecModel<MentesiCella>>() {
                cellak.push(MentesiCella {
                    azonosito: kovetkezo,
                    szoveg: FELIRAT.into(),
                    mappa: ut
                        .parent()
                        .and_then(Path::to_str)
                        .unwrap_or_default()
                        .into(),
                });
                kovetkezo = kovetkezo.wrapping_sub(1);
            }
            crate::naplo(&format!("a kepernyofelvetel mentve: {}", ut.display()));
        }
    });
    idozito
}

/// A főablakba köti; a visszaadott időzítőt a hívó tartja életben.
pub(crate) fn bekot(app: &AppWindow, gyorstar: &Path) -> Option<Timer> {
    figyelo_indit(gyorstar).map(|be| cellakat_kot(app, be))
}

#[cfg(test)]
mod tesztek {
    use super::*;
    use crate::ures_allapot::tesztek::{probaablak, ProbaOra};
    use slint::platform::{PointerEventButton, WindowEvent};
    use slint::{LogicalPosition, Model};

    fn jo<T>(e: Result<T, impl std::fmt::Display>) -> Result<T, String> {
        e.map_err(|h| h.to_string())
    }
    fn nev(ut: &Path) -> &str {
        ut.file_name().and_then(|n| n.to_str()).unwrap_or_default()
    }

    fn probamappa(nev: &str) -> Result<PathBuf, String> {
        let mappa = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../.tmp")
            .join(format!("picarust-1017-{nev}-{}", std::process::id()));
        drop(std::fs::remove_dir_all(&mappa));
        jo(std::fs::create_dir_all(&mappa))?;
        Ok(mappa)
    }

    #[test]
    fn a_figyelo_mindket_billentyut_es_az_altot_elore_veszi_1017() {
        // Print Screen és Print is indít; az Alt ága a Ctrl ága előtt áll
        assert!(FIGYELO.contains("Lent(0x2C) -or [Kepernyo]::Lent(0x2A)"));
        let alt = FIGYELO.find("if ($alt)").unwrap_or(usize::MAX);
        let ctrl = FIGYELO.find("elseif ($ctrl)").unwrap_or(0);
        assert!(alt < ctrl, "az Alt nem előzi meg a Ctrl-t");
        assert!(FIGYELO.contains("Format24bppRgb"));
    }

    #[test]
    fn a_beallitas_alapbol_be_es_kikapcsolhato_1017() {
        assert!(engedelyezve(None) && engedelyezve(Some("1")));
        assert!(!engedelyezve(Some("0")) && !engedelyezve(Some(" False ")));
    }

    #[test]
    fn a_meglevo_honos_mappa_nyer_1017() -> Result<(), String> {
        let kepek = probamappa("mappa")?;
        jo(std::fs::create_dir_all(
            kepek.join("Picasa").join("Képernyőfelvételek"),
        ))?;
        let vart = kepek.join("Picasa").join("Képernyőfelvételek");
        assert_eq!(celmappa(&kepek, Some("en")), vart);
        assert_eq!(celmappa(&kepek, Some("hu")), vart);
        drop(std::fs::remove_dir_all(&kepek));
        Ok(())
    }

    #[test]
    fn a_mentes_neve_utkozese_es_besorolasa_1017() -> Result<(), String> {
        let mappa = probamappa("mentes")?
            .join("Picasa")
            .join("Képernyőfelvételek");
        jo(std::fs::create_dir_all(&mappa))?;
        let datum = "2026. 10. 23. 9:08";
        for nev in ["elso.tmp", "masodik.tmp", "harmadik.tmp"] {
            jo(std::fs::write(mappa.join(nev), b"BM-kep"))?;
        }
        let elso = jo(veglegesit(&mappa, "elso.tmp", "", datum))?;
        let masodik = jo(veglegesit(&mappa, "masodik.tmp", "", datum))?;
        let harmadik = jo(veglegesit(&mappa, "harmadik.tmp", "Editor: Photo", datum))?;
        assert_eq!(nev(&elso), "Fullscreen capture 2026. 10. 23. 9_08.bmp");
        assert_eq!(
            nev(&masodik),
            "Fullscreen capture 2026. 10. 23. 9_08-001.bmp"
        );
        assert_eq!(nev(&harmadik), "Editor_ Photo 2026. 10. 23. 9_08.bmp");
        let ini = jo(std::fs::read_to_string(mappa.join(".picasa.ini")))?;
        assert!(ini.contains("P2category=Projects (internal)"), "{ini}");
        drop(std::fs::remove_dir_all(mappa.parent().unwrap_or(&mappa)));
        Ok(())
    }

    /// A mentés értesítő cellája megjelenik, és valódi kattintásra a mappa
    /// nyílik meg, ahogy a PicasaPy értesítője.
    #[test]
    fn az_ertesito_cella_kattintasra_mappat_ker_1017() -> Result<(), String> {
        let (_ablak, app) = probaablak()?;
        let cellak = std::rc::Rc::new(VecModel::<MentesiCella>::default());
        app.global::<HibasavAllapot>()
            .set_mentesi_cellak(slint::ModelRc::from(std::rc::Rc::clone(&cellak)));
        let (ki, be) = mpsc::channel();
        let _idozito = cellakat_kot(&app, be);
        let ora = ProbaOra::megallit();
        jo(ki.send(PathBuf::from("kepek/Picasa/Képernyőfelvételek/kep.bmp")))?;
        ora.tovabb(Duration::from_millis(250));
        let ablak = app.global::<HibasavAllapot>();
        assert_eq!(ablak.get_mentesi_cellak().row_count(), 1);
        let cella = ablak
            .get_mentesi_cellak()
            .row_data(0)
            .ok_or("nincs értesítőcella")?;
        assert_eq!(cella.szoveg.as_str(), FELIRAT);
        assert_eq!(cella.mappa.as_str(), "kepek/Picasa/Képernyőfelvételek");
        // a cella a jobb szélen, az alsó 144 képpontban áll (1000x680-as ablak)
        ora.tovabb(Duration::from_millis(700));
        for esemeny in [
            WindowEvent::PointerMoved {
                position: LogicalPosition::new(850.0, 558.0),
            },
            WindowEvent::PointerPressed {
                position: LogicalPosition::new(850.0, 558.0),
                button: PointerEventButton::Left,
            },
            WindowEvent::PointerReleased {
                position: LogicalPosition::new(850.0, 558.0),
                button: PointerEventButton::Left,
            },
        ] {
            app.window().dispatch_event(esemeny);
        }
        assert_eq!(
            app.global::<HibasavAllapot>()
                .get_megnyitando_mappa()
                .as_str(),
            "kepek/Picasa/Képernyőfelvételek"
        );
        Ok(())
    }
}
