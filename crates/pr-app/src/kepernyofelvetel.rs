//! A Print Screen képernyőfelvétele (#1017, PicasaPy `screen_capture.py`): Windowson
//! háttérszál figyeli a Print Screen és a Print billentyűt. Módosító nélkül az asztal,
//! Ctrl mellett az elöl lévő, Alt mellett a kurzor alatti ablak kerül a Képek `Picasa`
//! almappába 24 bites BMP-ként, cím és helyi dátum-idő nevén, ütközésnél sorszámmal.
//! A `Preferences/EnableScreenCap` alapból bekapcsolt; kikapcsolva és nem Windowson
//! csendben kimarad. A képet a rendszer PowerShellje készíti, az őrző állítja le.
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

use slint::{ComponentHandle, Model, Timer, TimerMode, VecModel};

use crate::felulet::racs_felulet::{FeluletiEsemeny, Ujraolvasas};
use crate::munkasok::figyelt_gyokerek::feloldott_utvonal;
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
    // a meglévő fájl akkor is foglalt, ha üres: idegen fájlhoz a program nem nyúl
    let foglalhato = |ut: &Path| !ut.exists();
    let jelolt = mappa.join(format!("{torzs}.bmp"));
    if foglalhato(&jelolt) && !foglalas_ut(&jelolt).exists() {
        return jelolt;
    }
    (1..)
        .map(|s| mappa.join(format!("{torzs}-{s:03}.bmp")))
        .find(|ut| foglalhato(ut) && !foglalas_ut(ut).exists())
        .unwrap_or(jelolt)
}
fn foglalas_ut(cel: &Path) -> PathBuf {
    let nev = cel.file_name().unwrap_or_default().to_string_lossy();
    cel.with_file_name(format!(".{nev}.picarust-foglalas"))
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
    // a külön foglalófájl nem válhat üres BMP-vé, ha a folyamat mentés közben megszakad
    loop {
        let cel_ut = szabad_ut(mappa, cim, ido);
        let foglalas = foglalas_ut(&cel_ut);
        let mut opcio = std::fs::OpenOptions::new();
        match opcio.write(true).create_new(true).open(&foglalas) {
            Ok(fajl) => {
                drop(fajl);
                if let Err(hiba) = std::fs::copy(&ideiglenes_ut, &foglalas) {
                    drop(std::fs::remove_file(&foglalas));
                    drop(std::fs::remove_file(&ideiglenes_ut));
                    return Err(hiba);
                }
                if let Err(hiba) = std::fs::remove_file(&ideiglenes_ut) {
                    drop(std::fs::remove_file(&foglalas));
                    drop(std::fs::remove_file(&ideiglenes_ut));
                    return Err(hiba);
                }
                if let Err(hiba) = std::fs::rename(&foglalas, &cel_ut) {
                    drop(std::fs::remove_file(&foglalas));
                    return Err(hiba);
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

static SCANLIST_SORSZAM: AtomicU64 = AtomicU64::new(0);

/// A képernyőfelvétel mappáját egyszeri, önálló gyökérként veszi fel (#1017).
/// Háttérszálon hívandó; a `watchedfolders.txt` tartalmához nem nyúl.
pub(crate) fn gyoker_felvetele(gyorstar: &Path, mappa: &Path) -> Result<(), String> {
    let _zar = crate::beallitas_tar::scanlista_iras_zar();
    let mappa = feloldott_utvonal(mappa);
    let szoveg = mappa
        .to_str()
        .ok_or_else(|| "a képernyőfelvétel mappájának útja nem szöveg".to_owned())?;
    let mut scanlista = match std::fs::read(gyorstar.join(crate::beallitas_tar::SCANLIST_FAJL)) {
        Ok(bajtok) => pr_scan::scanlist::read_scan_list(&bajtok)
            .map_err(|hiba| format!("a bejárási lista nem olvasható: {hiba}"))?,
        Err(hiba) if hiba.kind() == std::io::ErrorKind::NotFound => {
            pr_scan::scanlist::ScanList::default()
        }
        Err(hiba) => return Err(format!("a bejárási lista nem olvasható: {hiba}")),
    };
    let benne_van = |gyoker: &str| mappa.starts_with(feloldott_utvonal(Path::new(gyoker)));
    if scanlista.excluded.iter().any(|gyoker| benne_van(gyoker)) {
        return Ok(());
    }
    let figyelt = crate::beallitas_tar::figyelt_gyokerek_beolvas(gyorstar, Path::new(""));
    if scanlista
        .scanned
        .iter()
        .chain(&scanlista.included)
        .chain(&figyelt)
        .any(|gyoker| benne_van(gyoker))
    {
        return Ok(());
    }
    let bajtok = pr_scan::mappakezelo::set_scan_state(
        &mut scanlista,
        szoveg,
        pr_scan::mappakezelo::ScanAllapot::Egyszer,
    );
    let cel = gyorstar.join(crate::beallitas_tar::SCANLIST_FAJL);
    let sorszam = SCANLIST_SORSZAM.fetch_add(1, Ordering::Relaxed);
    let ideiglenes = gyorstar.join(format!(
        "{}.kepernyofelvetel.{}.{sorszam}.tmp",
        crate::beallitas_tar::SCANLIST_FAJL,
        std::process::id()
    ));
    if let Err(hiba) =
        std::fs::write(&ideiglenes, bajtok).and_then(|()| std::fs::rename(&ideiglenes, &cel))
    {
        drop(std::fs::remove_file(&ideiglenes));
        return Err(format!(
            "a képernyőfelvétel gyökere nem indexelhető: {hiba}"
        ));
    }
    Ok(())
}

fn kepek_mappa() -> PathBuf {
    let kepek = crate::beallitas_tar::rendszermappak_feloldasa().mypics;
    let o = std::env::var_os("USERPROFILE").unwrap_or_default();
    kepek
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(o).join("Pictures"))
}

fn mappa_ujraolvasast_ker(feluleti_ki: &mpsc::Sender<FeluletiEsemeny>, mappa: &Path) -> bool {
    feluleti_ki
        .send(FeluletiEsemeny::MappaUjraolvasas(
            mappa.to_path_buf(),
            Ujraolvasas::Kepernyofelvetel,
        ))
        .is_ok()
}

fn figyelo_sor_feldolgozasa(
    sor: &str,
    gyorstar: &Path,
    forras_mappa: &Path,
    cel_feloldasa: impl FnOnce() -> (PathBuf, Option<String>),
    feluleti_ki: &mpsc::Sender<FeluletiEsemeny>,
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
            if let Err(hiba) = gyoker_felvetele(gyorstar, &cel) {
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
/// A PowerShell-oldali 24 bites BMP-rögzítés; a DPI-tudatosság méretlekérés előtt fut.
const ROGZITO: &str = r#"
try {
Add-Type -AssemblyName System.Drawing -ErrorAction Stop; Add-Type @'
using System; using System.Runtime.InteropServices; using System.Text;
public static class Kepernyo {
 [DllImport("user32.dll")] public static extern short GetAsyncKeyState(int v); [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
 [StructLayout(LayoutKind.Sequential)] public struct Point { public int X, Y; }
 [DllImport("user32.dll")] public static extern IntPtr GetDesktopWindow();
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

/// A `[Console]::In` olvasása sorig blokkolna, ezért a nyugta saját folyamolvasón jön (#1017).
/// A figyelő a bemeneti nyugtáig vagy két másodpercig vár a következő billentyűfigyeléssel.
const FIGYELO: &str = r#"
$mappa = $env:PICARUST_MAPPA; $stop=$env:PICARUST_STOP; $sorszam = 0; $szulo = [int]$env:PICARUST_SZULO; $kor = 0; $be=New-Object IO.StreamReader([Console]::OpenStandardInput()); $valasz=$be.ReadLineAsync()
[Console]::Out.WriteLine("KESZEN"); [Console]::Out.Flush()
while ($true) { if (Test-Path -LiteralPath $stop) { exit }; $kor++; if (($kor % 50) -eq 0 -and -not (Get-Process -Id $szulo -ErrorAction SilentlyContinue)) { exit }
 if ([Kepernyo]::Lent(0x2C) -or [Kepernyo]::Lent(0x2A)) { try {
   $alt = [Kepernyo]::Lent(0x12); $ctrl = [Kepernyo]::Lent(0x11); $vx=[Kepernyo]::GetSystemMetrics(76); $vy=[Kepernyo]::GetSystemMetrics(77)
   $vjobb=$vx+[Kepernyo]::GetSystemMetrics(78); $valso=$vy+[Kepernyo]::GetSystemMetrics(79); $ablak=[IntPtr]::Zero; $cim=''; $jobb=$null
   if ($alt) { $ablak=[Kepernyo]::KurzorAblaka() } elseif ($ctrl) { $ablak=[Kepernyo]::GetForegroundWindow() }
   if ($alt -or $ctrl) { if ($ablak -ne [IntPtr]::Zero) { $r=New-Object Kepernyo+Rect
     if ([Kepernyo]::GetWindowRect($ablak,[ref]$r)) { $bal=[Math]::Max($r.Bal,$vx); $felso=[Math]::Max($r.Felso,$vy)
      $jobb=[Math]::Min($r.Jobb,$vjobb); $also=[Math]::Min($r.Also,$valso); $cim=[Kepernyo]::Cim($ablak) } } }
   else { $desktop=[Kepernyo]::GetDesktopWindow(); $r=New-Object Kepernyo+Rect
    if ([Kepernyo]::GetWindowRect($desktop,[ref]$r)) { $bal=[Math]::Max($r.Bal,$vx); $felso=[Math]::Max($r.Felso,$vy)
     $jobb=[Math]::Min($r.Jobb,$vjobb); $also=[Math]::Min($r.Also,$valso) } }
   if ($null -ne $jobb -and $jobb -gt $bal -and $also -gt $felso) { $sorszam++
    $nev=Rogzit $mappa $sorszam $bal $felso $jobb $also
    [Console]::Out.WriteLine("MENTVE`t$(Kod $cim)`t$(Kod (Get-Date).ToString('g'))`t$nev"); [Console]::Out.Flush()
    if ($valasz.Wait(2000)) { if ($null -eq $valasz.Result) { exit }; $valasz=$be.ReadLineAsync() } }
  else { [Console]::Out.WriteLine("HIBA`t$(Kod 'Az asztal vagy ablak területe nem olvasható')"); [Console]::Out.Flush()
   if ($valasz.Wait(2000)) { if ($null -eq $valasz.Result) { exit }; $valasz=$be.ReadLineAsync() } }
  } catch { [Console]::Out.WriteLine("HIBA`t$(Kod $_.Exception.Message)"); [Console]::Out.Flush()
   if ($valasz.Wait(2000)) { if ($null -eq $valasz.Result) { exit }; $valasz=$be.ReadLineAsync() }
   if (-not (Get-Process -Id $szulo -ErrorAction SilentlyContinue)) { exit } }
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
struct OrzoAllapot {
    gyerek: Option<Child>,
    forras_mappa: Option<PathBuf>,
}

/// A figyelő őrzője: a felület bezárása után legfeljebb két másodpercig vár a mentésre.
#[derive(Clone)]
pub(crate) struct Orzo {
    allapot: Arc<Mutex<OrzoAllapot>>,
    leallitva: Arc<AtomicBool>,
    leallasjel: PathBuf,
    figyelo_kesz: Arc<Mutex<mpsc::Receiver<()>>>,
}

struct FigyeloKesz(mpsc::Sender<()>);

impl Drop for FigyeloKesz {
    fn drop(&mut self) {
        let _ = self.0.send(());
    }
}

impl Orzo {
    fn uj(leallasjel: PathBuf) -> (Self, mpsc::Sender<()>) {
        let (kesz_ki, kesz_be) = mpsc::channel();
        (
            Self {
                allapot: Arc::new(Mutex::new(OrzoAllapot {
                    gyerek: None,
                    forras_mappa: None,
                })),
                leallitva: Arc::default(),
                leallasjel,
                figyelo_kesz: Arc::new(Mutex::new(kesz_be)),
            },
            kesz_ki,
        )
    }
    fn forras_mappat_beallit(&self, mappa: PathBuf) {
        drop(
            self.allapot
                .lock()
                .map(|mut allapot| allapot.forras_mappa = Some(mappa)),
        );
    }
    /// A frissen indított folyamat rögzítése; ha a leállítás már megtörtént, azonnal áll.
    fn rogzit(&self, gyerek: Child) {
        drop(
            self.allapot
                .lock()
                .map(|mut allapot| allapot.gyerek = Some(gyerek)),
        );
        if self.leallitva.load(Ordering::SeqCst) {
            self.leallit();
        }
    }
    fn leallit(&self) {
        self.leallitva.store(true, Ordering::SeqCst);
        let Some((gyerek, forras_mappa)) = self.allapot.lock().ok().and_then(|mut allapot| {
            allapot
                .gyerek
                .take()
                .map(|gyerek| (gyerek, allapot.forras_mappa.clone()))
        }) else {
            return;
        };
        let gyerek_slot = Arc::new(Mutex::new(Some(gyerek)));
        let szal_gyerek = Arc::clone(&gyerek_slot);
        let szal_forras_mappa = forras_mappa.clone();
        let leallasjel = self.leallasjel.clone();
        let indult = std::thread::Builder::new()
            .name("picarust-kepernyofelvetel-leallitas".into())
            .spawn(move || {
                let Some(gyerek) = szal_gyerek.lock().ok().and_then(|mut hely| hely.take()) else {
                    return;
                };
                figyelo_folyamat_leallitasa(
                    gyerek,
                    &leallasjel,
                    szal_forras_mappa.as_deref(),
                    Instant::now() + Duration::from_secs(2),
                );
            });
        if let Err(hiba) = indult {
            crate::naplo(&format!(
                "a képernyőfelvétel leállító szála nem indult el: {hiba}"
            ));
            if let Some(mut gyerek) = gyerek_slot.lock().ok().and_then(|mut hely| hely.take()) {
                let pid = gyerek.id();
                drop(gyerek.kill());
                drop(gyerek.wait());
                ideiglenes_kepek_takaritasa(forras_mappa.as_deref(), pid);
                drop(std::fs::remove_file(&self.leallasjel));
            }
        }
    }
    /// A főablak már bezárult; a jel kiírása után a teljes mentésre marad a megadott idő.
    pub(crate) fn leallit_es_var(&self, ido: Duration) -> bool {
        self.leallitva.store(true, Ordering::SeqCst);
        let hatarido = Instant::now() + ido;
        if let Some((gyerek, forras_mappa)) = self.allapot.lock().ok().and_then(|mut allapot| {
            allapot
                .gyerek
                .take()
                .map(|gyerek| (gyerek, allapot.forras_mappa.clone()))
        }) {
            figyelo_folyamat_leallitasa(
                gyerek,
                &self.leallasjel,
                forras_mappa.as_deref(),
                hatarido,
            );
        }
        let maradek = hatarido.saturating_duration_since(Instant::now());
        self.figyelo_kesz
            .lock()
            .is_ok_and(|kesz| kesz.recv_timeout(maradek).is_ok())
    }
}

fn ideiglenes_kepek_takaritasa(mappa: Option<&Path>, pid: u32) {
    let Some(mappa) = mappa else { return };
    let prefix = format!(".picarust-kepernyo-{pid}-");
    let Ok(bejegyzesek) = std::fs::read_dir(mappa) else {
        return;
    };
    for bejegyzes in bejegyzesek.flatten() {
        let nev = bejegyzes.file_name();
        let nev = nev.to_string_lossy();
        if nev.starts_with(&prefix) && nev.ends_with(".tmp") {
            drop(std::fs::remove_file(bejegyzes.path()));
        }
    }
}

fn figyelo_folyamat_leallitasa(
    mut gyerek: Child,
    leallasjel: &Path,
    forras_mappa: Option<&Path>,
    hatarido: Instant,
) {
    let pid = gyerek.id();
    let mut kilepett = false;
    if let Err(hiba) = std::fs::write(leallasjel, []) {
        crate::naplo(&format!(
            "a képernyőfelvétel figyelőjének leállítási jele nem írható: {hiba}"
        ));
        drop(gyerek.kill());
    } else {
        loop {
            match gyerek.try_wait() {
                Ok(Some(_)) => {
                    kilepett = true;
                    break;
                }
                Ok(None) if Instant::now() < hatarido => {
                    std::thread::sleep(
                        Duration::from_millis(20)
                            .min(hatarido.saturating_duration_since(Instant::now())),
                    );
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
    if !kilepett {
        crate::naplo("a képernyőfelvétel figyelőjét leállításkor bezártam");
    }
    drop(gyerek.wait());
    ideiglenes_kepek_takaritasa(forras_mappa, pid);
    drop(std::fs::remove_file(leallasjel));
}
impl Drop for Orzo {
    fn drop(&mut self) {
        self.leallit();
    }
}

fn figyelo_inditas_beallitasbol<T>(gyorstar: &Path, inditas: impl FnOnce() -> T) -> Option<T> {
    engedelyezve(crate::beallitas_tar::ertek(gyorstar, KULCS).as_deref()).then(inditas)
}

fn figyelo_hibakimenet(hibakimenet: &str) -> String {
    hibakimenet.chars().take(2_000).collect()
}
/// A figyelő indítása; a mentett képek útja és a felirat a csatornán érkezik.
/// Nem Windowson és kikapcsolt beállításnál csendben kimarad.
fn figyelo_indit(
    gyorstar: &Path,
    feluleti_ki: mpsc::Sender<FeluletiEsemeny>,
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
    let (orzo, kesz_ki) = Orzo::uj(leallasjel.clone());
    let szal_orzo = orzo.clone();
    std::thread::spawn(move || {
        let _kesz = FigyeloKesz(kesz_ki);
        drop(std::fs::remove_file(&leallasjel));
        let kepek = kepek_mappa();
        let nyelv = crate::beallitas_tar::ertek(&gyorstar, "general/language");
        let forras_mappa = celmappa(&kepek, nyelv.as_deref());
        let inditas = figyelo_inditas_beallitasbol(&gyorstar, || {
            let gyoker = std::env::var_os("SystemRoot")
                .map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from);
            let ut = gyoker.join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
            let mut parancs = std::process::Command::new(ut);
            parancs.args(["-NoProfile", "-NonInteractive", "-Command"]);
            parancs.arg(figyelo_script());
            parancs.env("PICARUST_MAPPA", &forras_mappa);
            parancs.env("PICARUST_STOP", &leallasjel);
            parancs.env("PICARUST_SZULO", std::process::id().to_string());
            parancs
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
            #[cfg(windows)]
            std::os::windows::process::CommandExt::creation_flags(&mut parancs, 0x0800_0000);
            (forras_mappa.clone(), parancs.spawn())
        });
        let Some((forras_mappa, folyamat)) = inditas else {
            return;
        };
        let mut folyamat = match folyamat {
            Ok(folyamat) => folyamat,
            Err(_) => {
                drop(std::fs::remove_file(&leallasjel));
                return;
            }
        };
        szal_orzo.forras_mappat_beallit(forras_mappa.clone());
        let Some(mut bemenet) = folyamat.stdin.take() else {
            crate::naplo("a képernyőfelvétel figyelőjének bemenete nem írható");
            szal_orzo.rogzit(folyamat);
            szal_orzo.leallit();
            return;
        };
        let Some(hiba_kimenet) = folyamat.stderr.take() else {
            crate::naplo("a képernyőfelvétel figyelőjének hibakimenete nem olvasható");
            szal_orzo.rogzit(folyamat);
            szal_orzo.leallit();
            return;
        };
        let hiba_szal = std::thread::spawn(move || {
            let olvaso = BufReader::new(hiba_kimenet);
            let mut bajtok = Vec::new();
            drop(olvaso.take(8_000).read_to_end(&mut bajtok));
            figyelo_hibakimenet(&String::from_utf8_lossy(&bajtok))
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
            let nyugtazando = matches!(
                sor.split_once('\t').map(|(fajta, _)| fajta),
                Some("MENTVE" | "HIBA")
            );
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
            if nyugtazando
                && bemenet
                    .write_all(b"MENTVE\n")
                    .and_then(|()| bemenet.flush())
                    .is_err()
            {
                crate::naplo("a képernyőfelvétel figyelőjének visszajelzése nem írható");
                break;
            }
        }
        szal_orzo.leallit();
        match hiba_szal.join() {
            Ok(hiba) if !hiba.trim().is_empty() => {
                crate::naplo(&format!(
                    "a képernyőfelvétel figyelőjének hibakimenete: {hiba}"
                ));
            }
            Ok(_) => {}
            Err(_) => crate::naplo("a képernyőfelvétel hibakimenetének olvasója leállt"),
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
    feluleti_ki: mpsc::Sender<FeluletiEsemeny>,
) -> Option<(Timer, Orzo)> {
    figyelo_indit(gyorstar, feluleti_ki).map(|(be, orzo)| (cellakat_kot(app, be), orzo))
}

#[cfg(test)]
#[path = "kepernyofelvetel_tesztek.rs"]
mod tesztek;
