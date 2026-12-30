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
use std::time::{Duration, Instant};

use slint::{ComponentHandle, Model, Timer, TimerMode, VecModel};

use crate::{AppWindow, HibasavAllapot, MentesiCella};

const KULCS: &str = "Preferences/EnableScreenCap";
type Be = mpsc::Receiver<(PathBuf, &'static str, &'static str)>;

fn angol(nyelv: Option<&str>) -> bool {
    nyelv.is_some_and(|n| !n.trim().to_lowercase().starts_with("hu"))
}
/// Az értesítőcella felirata a beállított nyelven, a PicasaPy szövegeivel.
fn felirat(nyelv: Option<&str>) -> &'static str {
    let angol = angol(nyelv);
    ["A képernyőfelvétel mentése sikerült", "Screenshot saved"][angol as usize]
}
/// Az értesítő második sora a beállított nyelven.
fn utasitas(nyelv: Option<&str>) -> &'static str {
    let angol = angol(nyelv);
    ["a megtekintéshez kattintson ide", "click to view"][angol as usize]
}
/// A cím nélküli felvétel neve a beállított nyelven, a PicasaPy szövegeivel.
fn cim_vagy_tartalek(cim: String, nyelv: Option<&str>) -> String {
    let angol = angol(nyelv);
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
    let angol = angol(nyelv);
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
fn projektekre_besorol(mappa: &Path) -> std::io::Result<()> {
    use pr_ini::folder_category::{set_folder_category, PROJECTS_CATEGORY};
    std::fs::create_dir_all(mappa)?;
    let ini = mappa.join(".picasa.ini");
    let mar_besorolt = match std::fs::read(&ini) {
        Ok(bajtok) => {
            let dokumentum = pr_ini::IniDocument::parse(&bajtok)
                .map_err(|hiba| std::io::Error::new(std::io::ErrorKind::InvalidData, hiba))?;
            pr_ini::folder_category::read_folder_category(&dokumentum)
                .is_some_and(|ertek| ertek.eq_ignore_ascii_case(PROJECTS_CATEGORY))
        }
        Err(hiba) if hiba.kind() == std::io::ErrorKind::NotFound => false,
        Err(hiba) => return Err(hiba),
    };
    if mar_besorolt {
        return Ok(());
    }
    set_folder_category(mappa, PROJECTS_CATEGORY)
}

#[cfg(test)]
fn veglegesit(mappa: &Path, ideiglenes: &str, cim: &str, ido: &str) -> std::io::Result<PathBuf> {
    veglegesit_forras(mappa, mappa, ideiglenes, cim, ido)
}

/// A rögzítő átmeneti mappája és a felvételenként újra feloldott célmappa eltérhet.
fn veglegesit_forras(
    mappa: &Path,
    atmeneti_mappa: &Path,
    ideiglenes: &str,
    cim: &str,
    ido: &str,
) -> std::io::Result<PathBuf> {
    let ideiglenes_ut = atmeneti_mappa.join(ideiglenes);
    if let Err(hiba) = projektekre_besorol(mappa) {
        drop(std::fs::remove_file(&ideiglenes_ut));
        return Err(hiba);
    }
    // két egyidejű mentés sem írhatja felül egymást: a létrehozás foglalja le a nevet
    loop {
        let cel_ut = szabad_ut(mappa, cim, ido);
        let mut opcio = std::fs::OpenOptions::new();
        match opcio.write(true).create_new(true).open(&cel_ut) {
            Ok(fajl) => {
                drop(fajl);
                if std::fs::rename(&ideiglenes_ut, &cel_ut).is_err() {
                    if let Err(masolasi_hiba) = std::fs::copy(&ideiglenes_ut, &cel_ut) {
                        // a PicasaPy hibaága szerint üres cél és ideiglenes fájl sem marad
                        drop(std::fs::remove_file(&cel_ut));
                        drop(std::fs::remove_file(&ideiglenes_ut));
                        return Err(masolasi_hiba);
                    }
                    if let Err(hiba) = std::fs::remove_file(&ideiglenes_ut) {
                        drop(std::fs::remove_file(&cel_ut));
                        drop(std::fs::remove_file(&ideiglenes_ut));
                        return Err(hiba);
                    }
                }
                return Ok(cel_ut);
            }
            Err(hiba) if hiba.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(hiba) => {
                drop(std::fs::remove_file(&ideiglenes_ut));
                return Err(hiba);
            }
        }
    }
}

fn kepek_mappa() -> PathBuf {
    let kepek = crate::beallitas_tar::rendszermappak_feloldasa().mypics;
    let o = std::env::var_os("USERPROFILE").unwrap_or_default();
    kepek
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(o).join("Pictures"))
}

fn mappa_ujraolvasast_ker(
    feluleti_ki: &mpsc::Sender<crate::felulet::racs_felulet::FeluletiEsemeny>,
    mappa: &Path,
) -> bool {
    feluleti_ki
        .send(crate::felulet::racs_felulet::FeluletiEsemeny::MappaUjraolvasas(mappa.to_path_buf()))
        .is_ok()
}

fn figyelo_sor_feldolgozasa(
    sor: &str,
    gyorstar: &Path,
    forras_mappa: &Path,
    cel_feloldasa: impl FnOnce() -> (PathBuf, Option<String>),
    feluleti_ki: &mpsc::Sender<crate::felulet::racs_felulet::FeluletiEsemeny>,
    ertesito_ki: &mpsc::Sender<(PathBuf, &'static str, &'static str)>,
) -> bool {
    let mut mezok = sor.split('\t');
    match mezok.next() {
        Some("INDITASI_HIBA") => {
            crate::naplo(
                "a képernyőfelvétel figyelője nem tudta betölteni a Windows képrögzítőjét",
            );
            return false;
        }
        Some("HIBA") => {
            let reszlet = mezok.next().map(kodolt_szoveg).unwrap_or_default();
            crate::naplo(&format!(
                "a képernyőfelvétel rögzítése sikertelen: {reszlet}"
            ));
            return true;
        }
        Some("MENTVE") => {}
        _ => return true,
    }
    let (Some(cim), Some(ido), Some(ideiglenes)) = (mezok.next(), mezok.next(), mezok.next())
    else {
        crate::naplo("a képernyőfelvétel figyelőjének mentési sora hiányos");
        return true;
    };
    let (cel, nyelv) = cel_feloldasa();
    let cim = cim_vagy_tartalek(kodolt_szoveg(cim), nyelv.as_deref());
    match veglegesit_forras(&cel, forras_mappa, ideiglenes, &cim, &kodolt_szoveg(ido)) {
        Ok(ut) => {
            if let Err(hiba) =
                crate::munkasok::figyelt_gyokerek::kepernyofelvetel_gyoker_felvetele(gyorstar, &cel)
            {
                crate::naplo(&format!(
                    "a képernyőfelvétel gyökere nem indexelhető: {hiba}"
                ));
            } else if !mappa_ujraolvasast_ker(feluleti_ki, &cel) {
                crate::naplo("a képernyőfelvétel indexfrissítése nem kérhető");
            }
            if ertesito_ki
                .send((
                    ut.clone(),
                    felirat(nyelv.as_deref()),
                    utasitas(nyelv.as_deref()),
                ))
                .is_err()
            {
                return false;
            }
            crate::naplo(&format!("a képernyőfelvétel mentve: {}", ut.display()));
        }
        Err(hiba) => crate::naplo(&format!("a képernyőfelvétel mentése elbukott: {hiba}")),
    }
    true
}
/// A PicasaPyval azonos képrögzítő. A DPI-tudatosság a méretek lekérése előtt fut.
const ROGZITO: &str = r#"
try {
Add-Type -AssemblyName System.Drawing -ErrorAction Stop; Add-Type @'
using System; using System.Runtime.InteropServices; using System.Text;
public static class Kepernyo {
 [DllImport("user32.dll")] public static extern short GetAsyncKeyState(int v); [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
 [StructLayout(LayoutKind.Sequential)] public struct Point { public int X, Y; }
 [DllImport("user32.dll")] public static extern IntPtr WindowFromPoint(Point p); [DllImport("user32.dll")] public static extern bool GetCursorPos(out Point p);
 [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
 [DllImport("user32.dll")] public static extern int GetSystemMetrics(int i); [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowTextW(IntPtr h, StringBuilder s, int n);
 [StructLayout(LayoutKind.Sequential)] public struct Rect { public int Bal,Felso,Jobb,Also; } [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out Rect r);
 public static void DpiTudatos() { SetProcessDPIAware(); }
 public static bool Lent(int v) { return (GetAsyncKeyState(v) & 0x8000) != 0; } public static IntPtr KurzorAblaka() { Point p; return GetCursorPos(out p) ? WindowFromPoint(p) : IntPtr.Zero; }
 public static string Cim(IntPtr h) { var s = new StringBuilder(512); return GetWindowTextW(h, s, s.Capacity) > 0 ? s.ToString() : ""; } }
'@
[Kepernyo]::DpiTudatos()
} catch {
 [Console]::Out.WriteLine("INDITASI_HIBA"); [Console]::Out.Flush(); exit 1
}
function Kod($t) { (($t.ToCharArray() | ForEach-Object { [int]$_ }) -join ',') }
function Rogzit($mappa,$sorszam,$bal,$felso,$jobb,$also) {
 $szel=$jobb-$bal; $mag=$also-$felso; $nev=".picarust-kepernyo-$PID-$sorszam.tmp"; $ut=Join-Path $mappa $nev; $kep=$null; $rajz=$null
 try { [IO.Directory]::CreateDirectory($mappa) | Out-Null
  $kep=New-Object Drawing.Bitmap($szel,$mag,[Drawing.Imaging.PixelFormat]::Format24bppRgb)
  $rajz=[Drawing.Graphics]::FromImage($kep)
  $rajz.CopyFromScreen($bal,$felso,0,0,(New-Object Drawing.Size($szel,$mag)))
  $rajz.Dispose(); $rajz=$null; $kep.Save($ut,[Drawing.Imaging.ImageFormat]::Bmp); return $nev
 } catch { if (Test-Path -LiteralPath $ut) { Remove-Item -LiteralPath $ut -Force -ErrorAction SilentlyContinue }; throw
 } finally { if ($rajz) { $rajz.Dispose() }; if ($kep) { $kep.Dispose() } }
}
"#;

/// A figyelő felülről kapja a billentyűk állapotát; soronként MENTVE vagy HIBA érkezik.
const FIGYELO: &str = r#"
$mappa = $env:PICARUST_MAPPA; $stop=$env:PICARUST_STOP; $sorszam = 0; $szulo = [int]$env:PICARUST_SZULO; $kor = 0
while ($true) { if (Test-Path -LiteralPath $stop) { exit }; $kor++; if (($kor % 50) -eq 0 -and -not (Get-Process -Id $szulo -ErrorAction SilentlyContinue)) { exit }
 if ([Kepernyo]::Lent(0x2C) -or [Kepernyo]::Lent(0x2A)) { try {
   $alt = [Kepernyo]::Lent(0x12); $ctrl = [Kepernyo]::Lent(0x11); $vx=[Kepernyo]::GetSystemMetrics(76); $vy=[Kepernyo]::GetSystemMetrics(77)
   $vjobb=$vx+[Kepernyo]::GetSystemMetrics(78); $valso=$vy+[Kepernyo]::GetSystemMetrics(79); $ablak=[IntPtr]::Zero; $cim=''; $jobb=$null
   if ($alt) { $ablak=[Kepernyo]::KurzorAblaka() } elseif ($ctrl) { $ablak=[Kepernyo]::GetForegroundWindow() }
   if ($alt -or $ctrl) { if ($ablak -ne [IntPtr]::Zero) { $r=New-Object Kepernyo+Rect
     if ([Kepernyo]::GetWindowRect($ablak,[ref]$r)) { $bal=[Math]::Max($r.Bal,$vx); $felso=[Math]::Max($r.Felso,$vy)
      $jobb=[Math]::Min($r.Jobb,$vjobb); $also=[Math]::Min($r.Also,$valso); $cim=[Kepernyo]::Cim($ablak) } } }
   else { $bal=$vx; $felso=$vy; $jobb=$vjobb; $also=$valso }
   if ($null -ne $jobb -and $jobb -gt $bal -and $also -gt $felso) { $sorszam++
    $nev=Rogzit $mappa $sorszam $bal $felso $jobb $also
    [Console]::Out.WriteLine("MENTVE`t$(Kod $cim)`t$(Kod (Get-Date).ToString('g'))`t$nev"); [Console]::Out.Flush() }
  } catch { [Console]::Out.WriteLine("HIBA`t$(Kod $_.Exception.Message)"); [Console]::Out.Flush(); if (-not (Get-Process -Id $szulo -ErrorAction SilentlyContinue)) { exit } }
  }
 Start-Sleep -Milliseconds 20 }
"#;

fn figyelo_script() -> String {
    format!("{ROGZITO}\n{FIGYELO}")
}

#[cfg(all(test, windows))]
fn egyszeri_script() -> String {
    format!(
        "{ROGZITO}\n$mappa=$env:PICARUST_MAPPA; $vx=[Kepernyo]::GetSystemMetrics(76); $vy=[Kepernyo]::GetSystemMetrics(77); $jobb=$vx+[Kepernyo]::GetSystemMetrics(78); $also=$vy+[Kepernyo]::GetSystemMetrics(79); $nev=Rogzit $mappa 1 $vx $vy $jobb $also; [Console]::Out.WriteLine(\"MERET`t$($jobb-$vx)`t$($also-$vy)`t$nev\")"
    )
}

/// Egy kódegység-sor szöveggé; hibás sor üres szöveget ad.
fn kodolt_szoveg(ertek: &str) -> String {
    let e: Vec<u16> = ertek
        .split(',')
        .filter_map(|s| s.trim().parse().ok())
        .collect();
    String::from_utf16_lossy(&e)
}
/// A figyelő őrzője: eldobáskor szabályosan leállítja a gyerekfolyamatot.
/// A szál és a hívó egy-egy példányt tart belőle.
#[derive(Clone)]
pub(crate) struct Orzo(Arc<Mutex<Option<Child>>>, Arc<AtomicBool>, PathBuf);

impl Orzo {
    fn uj(leallasjel: PathBuf) -> Self {
        Self(Arc::default(), Arc::default(), leallasjel)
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
        let Some(gyerek) = self.0.lock().ok().and_then(|mut hely| hely.take()) else {
            return;
        };
        let gyerek = Arc::new(Mutex::new(Some(gyerek)));
        let szal_gyerek = Arc::clone(&gyerek);
        let leallasjel = self.2.clone();
        if let Err(hiba) = std::thread::Builder::new()
            .name("picarust-kepernyofelvetel-leallitas".into())
            .spawn(move || {
                if let Some(gyerek) = szal_gyerek.lock().ok().and_then(|mut hely| hely.take()) {
                    figyelo_folyamat_leallitasa(gyerek, &leallasjel, Duration::from_secs(2));
                }
            })
        {
            crate::naplo(&format!(
                "a képernyőfelvétel leállító szála nem indult el: {hiba}"
            ));
            if let Some(mut gyerek) = gyerek.lock().ok().and_then(|mut hely| hely.take()) {
                drop(gyerek.kill());
            }
        }
    }
}

fn figyelo_folyamat_leallitasa(mut gyerek: Child, leallasjel: &Path, ido: Duration) {
    if let Err(hiba) = std::fs::write(leallasjel, []) {
        crate::naplo(&format!(
            "a képernyőfelvétel figyelőjének leállítási jele nem írható: {hiba}"
        ));
        drop(gyerek.kill());
    } else {
        let hatarido = Instant::now() + ido;
        loop {
            match gyerek.try_wait() {
                Ok(Some(_)) => break,
                Ok(None) if Instant::now() < hatarido => {
                    std::thread::sleep(Duration::from_millis(20));
                }
                Ok(None) => {
                    crate::naplo(
                        "a képernyőfelvétel figyelője nem állt le a határidőn belül; leállítom",
                    );
                    drop(gyerek.kill());
                    break;
                }
                Err(hiba) => {
                    crate::naplo(&format!(
                        "a képernyőfelvétel figyelőjének állapota nem olvasható: {hiba}"
                    ));
                    drop(gyerek.kill());
                    break;
                }
            }
        }
    }
    drop(gyerek.wait());
    drop(std::fs::remove_file(leallasjel));
}
impl Drop for Orzo {
    fn drop(&mut self) {
        self.leallit();
    }
}
/// A figyelő indítása; a mentett képek útja és a felirat a csatornán érkezik.
/// Nem Windowson és kikapcsolt beállításnál csendben kimarad.
fn figyelo_indit(
    gyorstar: &Path,
    feluleti_ki: mpsc::Sender<crate::felulet::racs_felulet::FeluletiEsemeny>,
) -> Option<(Be, Orzo)> {
    if !cfg!(windows) {
        return None;
    }
    let gyorstar = gyorstar.to_owned();
    let (ki, be) = mpsc::channel();
    let leallasjel = gyorstar.join(format!(
        ".picarust-kepernyo-stop-{}.tmp",
        std::process::id()
    ));
    let orzo = Orzo::uj(leallasjel.clone());
    let szal_orzo = orzo.clone();
    std::thread::spawn(move || {
        if !engedelyezve(crate::beallitas_tar::ertek(&gyorstar, KULCS).as_deref()) {
            return;
        }
        drop(std::fs::remove_file(&leallasjel));
        let kepek = kepek_mappa();
        let nyelv = crate::beallitas_tar::ertek(&gyorstar, "general/language");
        let forras_mappa = celmappa(&kepek, nyelv.as_deref());
        let gyoker = std::env::var_os("SystemRoot")
            .map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from);
        let ut = gyoker.join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
        let mut parancs = std::process::Command::new(ut);
        let script = figyelo_script();
        parancs.args(["-NoProfile", "-NonInteractive", "-Command"]);
        parancs.arg(script);
        parancs.env("PICARUST_MAPPA", &forras_mappa);
        parancs.env("PICARUST_STOP", &leallasjel);
        parancs.env("PICARUST_SZULO", std::process::id().to_string());
        parancs.stdout(Stdio::piped()).stderr(Stdio::piped());
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut parancs, 0x0800_0000);
        let mut folyamat = match parancs.spawn() {
            Ok(folyamat) => folyamat,
            Err(_) => {
                drop(std::fs::remove_file(&leallasjel));
                return;
            }
        };
        let Some(hiba_kimenet) = folyamat.stderr.take() else {
            crate::naplo("a képernyőfelvétel figyelőjének hibakimenete nem olvasható");
            szal_orzo.rogzit(folyamat);
            szal_orzo.leallit();
            return;
        };
        let hiba_szal = std::thread::spawn(move || {
            let mut olvaso = BufReader::new(hiba_kimenet);
            drop(std::io::copy(&mut olvaso, &mut std::io::sink()));
        });
        let Some(kimenet) = folyamat.stdout.take() else {
            crate::naplo("a képernyőfelvétel figyelőjének kimenete nem olvasható");
            szal_orzo.rogzit(folyamat);
            szal_orzo.leallit();
            drop(hiba_szal.join());
            return;
        };
        szal_orzo.rogzit(folyamat);
        for sor in BufReader::new(kimenet).lines() {
            let sor = match sor {
                Ok(sor) => sor,
                Err(hiba) => {
                    crate::naplo(&format!(
                        "a képernyőfelvétel figyelőjének kimenete megszakadt: {hiba}"
                    ));
                    break;
                }
            };
            let cel_feloldasa = || {
                let kepek = kepek_mappa();
                let nyelv = crate::beallitas_tar::ertek(&gyorstar, "general/language");
                (celmappa(&kepek, nyelv.as_deref()), nyelv)
            };
            if !figyelo_sor_feldolgozasa(
                &sor,
                &gyorstar,
                &forras_mappa,
                cel_feloldasa,
                &feluleti_ki,
                &ki,
            ) {
                break;
            }
        }
        szal_orzo.leallit();
        if hiba_szal.join().is_err() {
            crate::naplo("a képernyőfelvétel hibakimenetének olvasója leállt");
        }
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
        while let Ok((ut, felirat, utasitas)) = be.try_recv() {
            let ablak = app.global::<HibasavAllapot>();
            let modell = ablak.get_mentesi_cellak();
            if let Some(cellak) = modell.as_any().downcast_ref::<VecModel<MentesiCella>>() {
                let mappa = ut.parent().and_then(Path::to_str).unwrap_or_default();
                let szoveg = felirat.into();
                cellak.push(MentesiCella {
                    azonosito: kovetkezo,
                    szoveg,
                    utasitas: utasitas.into(),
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
pub(crate) fn bekot(
    app: &AppWindow,
    gyorstar: &Path,
    feluleti_ki: mpsc::Sender<crate::felulet::racs_felulet::FeluletiEsemeny>,
) -> Option<(Timer, Orzo)> {
    figyelo_indit(gyorstar, feluleti_ki).map(|(be, orzo)| (cellakat_kot(app, be), orzo))
}

#[cfg(test)]
#[path = "kepernyofelvetel_tesztek.rs"]
mod tesztek;
