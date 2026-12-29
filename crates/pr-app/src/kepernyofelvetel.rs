//! A Print Screen képernyőfelvétele (#1017, PicasaPy `screen_capture.py`): Windowson
//! háttérszál figyeli a Print Screen és a Print billentyűt. Módosító nélkül az asztal,
//! Ctrl mellett az elöl lévő, Alt mellett a kurzor alatti ablak kerül a Képek `Picasa`
//! almappába 24 bites BMP-ként, cím és helyi dátum-idő nevén, ütközésnél sorszámmal.
//! A `Preferences/EnableScreenCap` alapból bekapcsolt; kikapcsolva és nem Windowson
//! csendben kimarad. A képet a rendszer PowerShellje készíti, az őrző állítja le.
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

use slint::{ComponentHandle, Model, Timer, TimerMode, VecModel};

use crate::{AppWindow, HibasavAllapot, MentesiCella};

const KULCS: &str = "Preferences/EnableScreenCap";
type Be = mpsc::Receiver<(PathBuf, &'static str)>;

/// Az értesítőcella felirata a beállított nyelven, a PicasaPy szövegeivel.
fn felirat(nyelv: Option<&str>) -> &'static str {
    let angol = nyelv.is_some_and(|n| n.trim().to_lowercase().starts_with("en"));
    ["A képernyőfelvétel mentése sikerült", "Screenshot saved"][angol as usize]
}
/// A cím nélküli felvétel neve a beállított nyelven, a PicasaPy szövegeivel.
fn cim_vagy_tartalek(cim: String, nyelv: Option<&str>) -> String {
    let angol = nyelv.is_some_and(|n| n.trim().to_lowercase().starts_with("en"));
    if biztonsagos_nev(&cim).is_empty() {
        ["Teljes képernyő rögzítése", "Fullscreen capture"][angol as usize].into()
    } else {
        cim
    }
}
fn engedelyezve(ertek: Option<&str>) -> bool {
    let ertek = ertek.map(|e| e.trim().to_lowercase());
    !matches!(ertek.as_deref(), Some("0" | "false" | "no" | "off"))
}
fn celmappa(kepek: &Path, nyelv: Option<&str>) -> PathBuf {
    let picasa = kepek.join("Picasa");
    let angol = nyelv.is_some_and(|n| n.to_lowercase().starts_with("en"));
    let sajat = ["Képernyőfelvételek", "Screen Captures"][angol as usize];
    let masik = ["Screen Captures", "Képernyőfelvételek"][angol as usize];
    if !picasa.join(sajat).is_dir() && picasa.join(masik).is_dir() {
        picasa.join(masik)
    } else {
        picasa.join(sajat)
    }
}
fn biztonsagos_nev(ertek: &str) -> String {
    let tiltott = |j: char| (j as u32) < 32 || "<>:\"/\\|?*".contains(j);
    let jelek = ertek.chars().map(|j| if tiltott(j) { '_' } else { j });
    let tisztitott: String = jelek.collect();
    let reszek: Vec<_> = tisztitott.split_whitespace().collect();
    reszek.join(" ").trim_end_matches([' ', '.']).to_owned()
}
/// Az első szabad fájlnév a mappában; ütközésnél `-001` alakú sorszám.
fn szabad_ut(mappa: &Path, cim: &str, ido: &str) -> PathBuf {
    let cim = biztonsagos_nev(cim);
    let alap = if cim.is_empty() {
        "Fullscreen capture".into()
    } else {
        cim
    };
    let torzs = format!("{alap} {}", biztonsagos_nev(ido));
    let torzs = torzs.trim();
    let elso = mappa.join(format!("{torzs}.bmp"));
    if elso.exists() {
        let szabad = (1..).map(|s| mappa.join(format!("{torzs}-{s:03}.bmp")));
        if let Some(ut) = szabad.into_iter().find(|u| !u.exists()) {
            return ut;
        }
    }
    elso
}
/// Az ideiglenes kép végleges neve és a mappa besorolása. Háttérszálon hívandó.
fn veglegesit(mappa: &Path, ideiglenes: &str, cim: &str, ido: &str) -> std::io::Result<PathBuf> {
    use pr_ini::folder_category::{set_folder_category, PROJECTS_CATEGORY};
    std::fs::create_dir_all(mappa)?;
    set_folder_category(mappa, PROJECTS_CATEGORY)?;
    // két egyidejű mentés sem írhatja felül egymást: a létrehozás foglalja le a nevet
    loop {
        let cel_ut = szabad_ut(mappa, cim, ido);
        let mut opcio = std::fs::OpenOptions::new();
        match opcio.write(true).create_new(true).open(&cel_ut) {
            Ok(fajl) => {
                drop(fajl);
                if let Err(hiba) = std::fs::rename(mappa.join(ideiglenes), &cel_ut) {
                    // a PicasaPy hibaága szerint üres cél és ideiglenes fájl sem marad
                    drop(std::fs::remove_file(&cel_ut));
                    drop(std::fs::remove_file(mappa.join(ideiglenes)));
                    return Err(hiba);
                }
                return Ok(cel_ut);
            }
            Err(hiba) if hiba.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(hiba) => return Err(hiba),
        }
    }
}
/// A PowerShell-figyelő egy folyamatban: soronként `MENTVE`, cím és dátum-idő
/// UTF-16 számsora, ideiglenes fájlnév. Alt vagy Ctrl mellett üres ablaknál nincs
/// mentés, ahogy a PicasaPyban; ha a szülő megszűnt, a figyelő kilép.
const FIGYELO: &str = r#"
Add-Type -AssemblyName System.Drawing; Add-Type @'
using System; using System.Runtime.InteropServices; using System.Text;
public static class Kepernyo {
 [DllImport("user32.dll")] public static extern short GetAsyncKeyState(int v); [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
 [StructLayout(LayoutKind.Sequential)] public struct Point { public int X, Y; }
 [DllImport("user32.dll")] public static extern IntPtr WindowFromPoint(Point p); [DllImport("user32.dll")] public static extern bool GetCursorPos(out Point p);
 [DllImport("user32.dll")] public static extern int GetSystemMetrics(int i); [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowTextW(IntPtr h, StringBuilder s, int n);
 [StructLayout(LayoutKind.Sequential)] public struct Rect { public int Bal,Felso,Jobb,Also; } [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out Rect r);
 public static bool Lent(int v) { return (GetAsyncKeyState(v) & 0x8000) != 0; } public static IntPtr KurzorAblaka() { Point p; return GetCursorPos(out p) ? WindowFromPoint(p) : IntPtr.Zero; }
 public static string Cim(IntPtr h) { var s = new StringBuilder(512); return GetWindowTextW(h, s, s.Capacity) > 0 ? s.ToString() : ""; } }
'@
function Kod($t) { (($t.ToCharArray() | ForEach-Object { [int]$_ }) -join ',') }
$mappa = $env:PICARUST_MAPPA; $sorszam = 0; $szulo = [int]$env:PICARUST_SZULO; $kor = 0
while ($true) { $kor++; if (($kor % 50) -eq 0 -and -not (Get-Process -Id $szulo -ErrorAction SilentlyContinue)) { exit }
 if ([Kepernyo]::Lent(0x2C) -or [Kepernyo]::Lent(0x2A)) { try {
   $alt = [Kepernyo]::Lent(0x12); $ctrl = [Kepernyo]::Lent(0x11); $vx=[Kepernyo]::GetSystemMetrics(76); $vy=[Kepernyo]::GetSystemMetrics(77)
   $vjobb=$vx+[Kepernyo]::GetSystemMetrics(78); $valso=$vy+[Kepernyo]::GetSystemMetrics(79); $ablak=[IntPtr]::Zero; $cim=''; $jobb=$null
   if ($alt) { $ablak=[Kepernyo]::KurzorAblaka() } elseif ($ctrl) { $ablak=[Kepernyo]::GetForegroundWindow() }
   if ($alt -or $ctrl) { if ($ablak -ne [IntPtr]::Zero) { $r=New-Object Kepernyo+Rect
     if ([Kepernyo]::GetWindowRect($ablak,[ref]$r)) { $bal=[Math]::Max($r.Bal,$vx); $felso=[Math]::Max($r.Felso,$vy)
      $jobb=[Math]::Min($r.Jobb,$vjobb); $also=[Math]::Min($r.Also,$valso); $cim=[Kepernyo]::Cim($ablak) } } }
   else { $bal=$vx; $felso=$vy; $jobb=$vjobb; $also=$valso }
   if ($null -ne $jobb -and $jobb -gt $bal -and $also -gt $felso) { $szel=$jobb-$bal; $mag=$also-$felso
    [IO.Directory]::CreateDirectory($mappa) | Out-Null; $sorszam++; $nev=".picarust-kepernyo-$PID-$sorszam.tmp"
    $kep=New-Object Drawing.Bitmap($szel,$mag,[Drawing.Imaging.PixelFormat]::Format24bppRgb); $rajz=[Drawing.Graphics]::FromImage($kep); $rajz.CopyFromScreen($bal,$felso,0,0,(New-Object Drawing.Size($szel,$mag)))
    $rajz.Dispose(); $kep.Save((Join-Path $mappa $nev),[Drawing.Imaging.ImageFormat]::Bmp); $kep.Dispose()
    [Console]::Out.WriteLine("MENTVE`t$(Kod $cim)`t$(Kod (Get-Date).ToString('g'))`t$nev"); [Console]::Out.Flush() }
  } catch { if (-not (Get-Process -Id $szulo -ErrorAction SilentlyContinue)) { exit } }
  $hatar=(Get-Date).AddSeconds(2); while (([Kepernyo]::Lent(0x2C) -or [Kepernyo]::Lent(0x2A)) -and (Get-Date) -lt $hatar) { Start-Sleep -Milliseconds 20 } }
 Start-Sleep -Milliseconds 20 }
"#;

/// Egy kódegység-sor szöveggé; hibás sor üres szöveget ad.
fn kodolt_szoveg(ertek: &str) -> String {
    let e: Vec<u16> = ertek
        .split(',')
        .filter_map(|s| s.trim().parse().ok())
        .collect();
    String::from_utf16_lossy(&e)
}
/// A figyelő őrzője: eldobáskor leállítja a gyerekfolyamatot, így kilépés után
/// nem marad életben. A szál és a hívó egy-egy példányt tart belőle.
#[derive(Clone)]
pub(crate) struct Orzo(Arc<Mutex<Option<Child>>>, Arc<AtomicBool>);

impl Orzo {
    fn uj() -> Self {
        Self(Arc::default(), Arc::default())
    }
    /// A frissen indított folyamat rögzítése; ha a leállítás már megtörtént, azonnal áll.
    fn rogzit(&self, gyerek: Child) {
        drop(self.0.lock().map(|mut hely| *hely = Some(gyerek)));
        if self.1.load(Ordering::SeqCst) {
            self.leallit();
        }
    }
    fn leallit(&self) {
        self.1.store(true, Ordering::SeqCst);
        let gyerek = self.0.lock().ok().and_then(|mut hely| hely.take());
        if let Some(mut gyerek) = gyerek {
            drop(gyerek.kill());
            drop(gyerek.wait());
        }
    }
}
impl Drop for Orzo {
    fn drop(&mut self) {
        self.leallit();
    }
}
/// A figyelő indítása; a mentett képek útja és a felirat a csatornán érkezik.
/// Nem Windowson és kikapcsolt beállításnál csendben kimarad.
fn figyelo_indit(gyorstar: &Path) -> Option<(Be, Orzo)> {
    if !cfg!(windows) {
        return None;
    }
    let gyorstar = gyorstar.to_owned();
    let (ki, be) = mpsc::channel();
    let orzo = Orzo::uj();
    let szal_orzo = orzo.clone();
    std::thread::spawn(move || {
        if !engedelyezve(crate::beallitas_tar::ertek(&gyorstar, KULCS).as_deref()) {
            return;
        }
        let kepek = crate::beallitas_tar::rendszermappak_feloldasa().mypics;
        let o = std::env::var_os("USERPROFILE").unwrap_or_default();
        let kepek = kepek
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(o).join("Pictures"));
        let nyelv = crate::beallitas_tar::ertek(&gyorstar, "general/language");
        let mappa = celmappa(&kepek, nyelv.as_deref());
        let felirat = felirat(nyelv.as_deref());
        let gyoker = std::env::var_os("SystemRoot")
            .map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from);
        let ut = gyoker.join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
        let mut parancs = std::process::Command::new(ut);
        parancs.args(["-NoProfile", "-NonInteractive", "-Command", FIGYELO]);
        parancs.env("PICARUST_MAPPA", &mappa);
        parancs.env("PICARUST_SZULO", std::process::id().to_string());
        parancs.stdout(Stdio::piped()).stderr(Stdio::null());
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut parancs, 0x0800_0000);
        let Ok(mut folyamat) = parancs.spawn() else {
            return;
        };
        let Some(kimenet) = folyamat.stdout.take() else {
            szal_orzo.rogzit(folyamat);
            return;
        };
        szal_orzo.rogzit(folyamat);
        for sor in BufReader::new(kimenet).lines().map_while(Result::ok) {
            let mut r = sor.split('\t');
            if r.next() != Some("MENTVE") {
                continue;
            }
            let (Some(c), Some(d), Some(n)) = (r.next(), r.next(), r.next()) else {
                continue;
            };
            let cim = cim_vagy_tartalek(kodolt_szoveg(c), nyelv.as_deref());
            match veglegesit(&mappa, n, &cim, &kodolt_szoveg(d)) {
                Ok(ut) => {
                    if ki.send((ut, felirat)).is_err() {
                        break;
                    }
                }
                Err(hiba) => crate::naplo(&format!("a kepernyofelvetel mentese elbukott: {hiba}")),
            }
        }
        szal_orzo.leallit();
    });
    Some((be, orzo))
}
/// A mentett képek értesítő cellája; a kattintást a meglévő értesítő üteme viszi.
fn cellakat_kot(app: &AppWindow, be: Be) -> Timer {
    let gyenge = app.as_weak();
    let mut kovetkezo = -1_i32;
    let idozito = Timer::default();
    idozito.start(TimerMode::Repeated, Duration::from_millis(200), move || {
        let Some(app) = gyenge.upgrade() else { return };
        while let Ok((ut, felirat)) = be.try_recv() {
            let ablak = app.global::<HibasavAllapot>();
            let modell = ablak.get_mentesi_cellak();
            if let Some(cellak) = modell.as_any().downcast_ref::<VecModel<MentesiCella>>() {
                let mappa = ut.parent().and_then(Path::to_str).unwrap_or_default();
                let szoveg = felirat.into();
                cellak.push(MentesiCella {
                    azonosito: kovetkezo,
                    szoveg,
                    mappa: mappa.into(),
                });
                kovetkezo = kovetkezo.wrapping_sub(1);
            }
            crate::naplo(&format!("a kepernyofelvetel mentve: {}", ut.display()));
        }
    });
    idozito
}
/// A főablakba köti; a visszaadott időzítőt és őrzőt a hívó tartja életben.
pub(crate) fn bekot(app: &AppWindow, gyorstar: &Path) -> Option<(Timer, Orzo)> {
    figyelo_indit(gyorstar).map(|(be, orzo)| (cellakat_kot(app, be), orzo))
}

#[cfg(test)]
mod tesztek {
    use super::*;
    use crate::nezo_kijelzo::tesztek::kirajzol;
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
        let gyoker = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.tmp");
        let mappa = gyoker.join(format!("picarust-1017-{nev}-{}", std::process::id()));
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
        assert!(FIGYELO.contains("Format24bppRgb") && FIGYELO.contains("struct Point"));
        // Alt/Ctrl mellett nincs asztalra visszaesés, ha a szülő megszűnt, a figyelő kilép
        assert!(FIGYELO.contains("out Point") && FIGYELO.contains("$alt -or $ctrl"));
        assert!(FIGYELO.contains("Get-Process -Id $szulo"));
    }

    #[test]
    fn a_beallitas_alapbol_be_es_kikapcsolhato_1017() {
        assert!(engedelyezve(None) && engedelyezve(Some("1")));
        assert!(!engedelyezve(Some("0")) && !engedelyezve(Some(" False ")));
        assert_eq!(felirat(Some("en")), "Screenshot saved");
        assert_eq!(felirat(Some("hu")), "A képernyőfelvétel mentése sikerült");
        assert_eq!(felirat(None), felirat(Some("hu")));
        let nev = |cim: &str, nyelv| cim_vagy_tartalek(cim.into(), nyelv);
        assert_eq!(nev("", Some("hu")), "Teljes képernyő rögzítése");
        assert_eq!(nev(" ", None), "Teljes képernyő rögzítése");
        assert_eq!(nev("", Some("en")), "Fullscreen capture");
        assert_eq!(nev("Jegyzet", Some("en")), "Jegyzet");
    }

    /// Az őrző eldobása után a gyerekfolyamat nem él; cserélhető parancs fut.
    #[cfg(unix)]
    #[test]
    fn az_orzo_leallitja_a_gyerekfolyamatot_1017() -> Result<(), String> {
        let gyerek = jo(std::process::Command::new("sleep").arg("30").spawn())?;
        let azonosito = gyerek.id();
        let orzo = Orzo::uj();
        orzo.rogzit(gyerek);
        drop(orzo);
        let ut = format!("/proc/{azonosito}");
        assert!(!Path::new(&ut).exists(), "a gyerekfolyamat él");
        Ok(())
    }

    #[test]
    fn a_meglevo_honos_mappa_nyer_1017() -> Result<(), String> {
        let kepek = probamappa("mappa")?;
        let vart = kepek.join("Picasa").join("Képernyőfelvételek");
        jo(std::fs::create_dir_all(&vart))?;
        assert_eq!(celmappa(&kepek, Some("en")), vart);
        assert_eq!(celmappa(&kepek, Some("hu")), vart);
        drop(std::fs::remove_dir_all(&kepek));
        Ok(())
    }

    #[test]
    fn a_mentes_neve_utkozese_es_besorolasa_1017() -> Result<(), String> {
        let mappa = probamappa("mentes")?.join("Picasa/Képernyőfelvételek");
        jo(std::fs::create_dir_all(&mappa))?;
        let datum = "2026. 10. 23. 9:08";
        for nev in ["elso.tmp", "masodik.tmp", "harmadik.tmp"] {
            jo(std::fs::write(mappa.join(nev), b"BM-kep"))?;
        }
        let elso = jo(veglegesit(&mappa, "elso.tmp", "", datum))?;
        let masodik = jo(veglegesit(&mappa, "masodik.tmp", "", datum))?;
        let harmadik = jo(veglegesit(&mappa, "harmadik.tmp", "Editor: Photo", datum))?;
        assert_eq!(nev(&elso), "Fullscreen capture 2026. 10. 23. 9_08.bmp");
        let vart = "Fullscreen capture 2026. 10. 23. 9_08-001.bmp";
        assert_eq!(nev(&masodik), vart);
        assert_eq!(nev(&harmadik), "Editor_ Photo 2026. 10. 23. 9_08.bmp");
        let ini = jo(std::fs::read_to_string(mappa.join(".picasa.ini")))?;
        assert!(ini.contains("P2category=Projects (internal)"), "{ini}");
        drop(std::fs::remove_dir_all(mappa.parent().unwrap_or(&mappa)));
        Ok(())
    }

    /// Átnevezés hibájánál a lefoglalt üres cél és az ideiglenes fájl sem marad.
    #[test]
    fn az_atnevezes_hibaja_nem_hagy_fajlt_1017() -> Result<(), String> {
        let mappa = probamappa("hiba")?;
        assert!(veglegesit(&mappa, "hianyzo.tmp", "", "2026. 10. 23. 9:08").is_err());
        let bejegyzesek = jo(std::fs::read_dir(&mappa))?;
        let maradek: Vec<_> = bejegyzesek
            .filter_map(Result::ok)
            .map(|b| b.file_name())
            .collect();
        assert_eq!(maradek.len(), 1, "{maradek:?}");
        assert_eq!(maradek[0].to_string_lossy(), ".picasa.ini");
        drop(std::fs::remove_dir_all(&mappa));
        Ok(())
    }

    /// A mentés értesítő cellája valódi kattintásra a mappát kéri megnyitni.
    #[test]
    fn az_ertesito_cella_kattintasra_mappat_ker_1017() -> Result<(), String> {
        let (ablak_kep, app) = probaablak()?;
        let cellak = std::rc::Rc::new(VecModel::<MentesiCella>::default());
        let modell = slint::ModelRc::from(std::rc::Rc::clone(&cellak));
        app.global::<HibasavAllapot>().set_mentesi_cellak(modell);
        let (ki, be) = mpsc::channel();
        let _idozito = cellakat_kot(&app, be);
        let ora = ProbaOra::megallit();
        let ut = PathBuf::from("kepek/Picasa/Képernyőfelvételek/kep.bmp");
        jo(ki.send((ut, felirat(Some("en")))))?;
        ora.tovabb(Duration::from_millis(250));
        let ablak = app.global::<HibasavAllapot>();
        let cellak = ablak.get_mentesi_cellak();
        assert_eq!(cellak.row_count(), 1);
        let cella = cellak.row_data(0).ok_or("nincs értesítőcella")?;
        assert_eq!(cella.szoveg.as_str(), "Screenshot saved");
        assert_eq!(cella.mappa.as_str(), "kepek/Picasa/Képernyőfelvételek");
        // a cella a jobb szélen, az alsó 144 képpontban áll (1000x680-as ablak)
        // a cella az első rajzoláskor jön létre, és onnan csúszik be (600 ms)
        kirajzol(&ablak_kep);
        ora.tovabb(Duration::from_millis(700));
        kirajzol(&ablak_kep);
        let hely = LogicalPosition::new(850.0, 558.0);
        let gomb = PointerEventButton::Left;
        app.window()
            .dispatch_event(WindowEvent::PointerMoved { position: hely });
        let lenyomas = WindowEvent::PointerPressed {
            position: hely,
            button: gomb,
        };
        app.window().dispatch_event(lenyomas);
        let felengedes = WindowEvent::PointerReleased {
            position: hely,
            button: gomb,
        };
        app.window().dispatch_event(felengedes);
        let megnyitando = app.global::<HibasavAllapot>().get_megnyitando_mappa();
        assert_eq!(megnyitando.as_str(), "kepek/Picasa/Képernyőfelvételek");
        Ok(())
    }
}
