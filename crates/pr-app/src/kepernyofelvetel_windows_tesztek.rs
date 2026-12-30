//! A képernyőfelvétel valódi próbái Windowson (#1017): a rendszer PowerShellje, valódi
//! billentyűesemények és a mentett kép.

use super::*;

/// Windowson a külön belépési pont valódi képet ment billentyűesemény nélkül.
#[test]
fn powershell_valodi_24_bites_tomoritetlen_bmp_1017() -> Result<(), String> {
    let kepek = probamappa("powershell")?;
    let mappa = kepek.join("Picasa").join("Képernyőfelvételek");
    let rendszer = std::env::var_os("SystemRoot").unwrap_or_default();
    let powershell = PathBuf::from(rendszer)
        .join("System32")
        .join("WindowsPowerShell")
        .join("v1.0")
        .join("powershell.exe");
    let kimenet = jo(std::process::Command::new(powershell)
        .args(["-NoProfile", "-NonInteractive", "-Command"])
        .arg(egyszeri_script())
        .env("PICARUST_MAPPA", &mappa)
        .output())?;
    let kimeneti_szoveg = String::from_utf8_lossy(&kimenet.stdout);
    if !kimenet.status.success() {
        return Err(format!(
            "a képernyőrögzítő nem futott le: {} {}",
            kimeneti_szoveg,
            String::from_utf8_lossy(&kimenet.stderr)
        ));
    }
    let sor = kimeneti_szoveg
        .lines()
        .find(|sor| sor.starts_with("MERET\t"))
        .ok_or_else(|| format!("hiányzik a rögzített méret: {kimeneti_szoveg}"))?;
    let mut mezo = sor.split('\t');
    assert_eq!(mezo.next(), Some("MERET"));
    let szelesseg: u32 = mezo
        .next()
        .ok_or("hiányzik a kép szélessége")?
        .parse()
        .map_err(|hiba| format!("hibás szélesség: {hiba}"))?;
    let magassag: u32 = mezo
        .next()
        .ok_or("hiányzik a kép magassága")?
        .parse()
        .map_err(|hiba| format!("hibás magasság: {hiba}"))?;
    let nev = mezo.next().ok_or("hiányzik az ideiglenes fájl neve")?;
    let ut = mappa.join(nev);
    let kep = jo(std::fs::read(&ut))?;
    assert!(
        kep.len() > 54,
        "a BMP üres vagy hiányos: {} bájt",
        kep.len()
    );
    assert_eq!(&kep[..2], b"BM", "a fájl nem BMP");
    assert_eq!(
        u32::from_le_bytes([kep[2], kep[3], kep[4], kep[5]]),
        kep.len() as u32
    );
    assert_eq!(
        i32::from_le_bytes([kep[18], kep[19], kep[20], kep[21]]),
        szelesseg as i32
    );
    assert_eq!(
        i32::from_le_bytes([kep[22], kep[23], kep[24], kep[25]]),
        magassag as i32
    );
    assert_eq!(u16::from_le_bytes([kep[28], kep[29]]), 24);
    assert_eq!(u32::from_le_bytes([kep[30], kep[31], kep[32], kep[33]]), 0);
    drop(std::fs::remove_dir_all(kepek));
    Ok(())
}

/// A futó figyelő a szülő oldaláról: a sorai, a bemenete és a leállításjele.
struct Figyelo {
    gyerek: Child,
    bemenet: std::process::ChildStdin,
    sorok: mpsc::Receiver<String>,
    mappa: PathBuf,
    stop: PathBuf,
}

fn powershell() -> PathBuf {
    PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_default())
        .join(r"System32\WindowsPowerShell\v1.0\powershell.exe")
}

fn figyelot_indit(alap: &Path) -> Result<Figyelo, String> {
    let mappa = alap.join("Screen Captures");
    jo(std::fs::create_dir_all(&mappa))?;
    let stop = alap.join("figyelo-stop");
    let mut parancs = std::process::Command::new(powershell());
    parancs
        .args(["-NoProfile", "-NonInteractive", "-Command"])
        .arg(figyelo_script())
        .env("PICARUST_MAPPA", &mappa)
        .env("PICARUST_STOP", &stop)
        .env("PICARUST_SZULO", std::process::id().to_string())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit());
    std::os::windows::process::CommandExt::creation_flags(&mut parancs, 0x0800_0000);
    let mut gyerek = jo(parancs.spawn())?;
    let bemenet = gyerek.stdin.take().ok_or("nincs bemenet")?;
    let kimenet = gyerek.stdout.take().ok_or("nincs kimenet")?;
    let (ki, sorok) = mpsc::channel();
    std::thread::spawn(move || {
        for sor in BufReader::new(kimenet).lines().map_while(Result::ok) {
            if ki.send(sor).is_err() {
                break;
            }
        }
    });
    Ok(Figyelo {
        gyerek,
        bemenet,
        sorok,
        mappa,
        stop,
    })
}

/// Egy 300x200-as, legfelső ablakra kattint, hogy az legyen elöl, és a módosítóval lenyomja a gombot.
const BILLENTYU: &str = r#"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @'
using System; using System.Runtime.InteropServices; using System.Text;
public static class Billentyu1017 {
 [DllImport("user32.dll")] public static extern void keybd_event(byte bVk, byte bScan, uint dwFlags, UIntPtr dwExtraInfo);
 [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
 [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetWindowTextW(IntPtr h, StringBuilder s, int n);
 [StructLayout(LayoutKind.Sequential)] struct Rect { public int Bal, Felso, Jobb, Also; }
 [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out Rect r);
 [DllImport("user32.dll")] static extern int GetSystemMetrics(int i);
 // az elöl lévő ablak címe és a képernyőre vágott mérete
 public static string Elol() {
  IntPtr h = GetForegroundWindow(); var cim = new StringBuilder(512); Rect r; GetWindowTextW(h, cim, 512); GetWindowRect(h, out r);
  int bal = GetSystemMetrics(76), felso = GetSystemMetrics(77);
  int szel = Math.Min(r.Jobb, bal + GetSystemMetrics(78)) - Math.Max(r.Bal, bal), mag = Math.Min(r.Also, felso + GetSystemMetrics(79)) - Math.Max(r.Felso, felso);
  return szel + "\t" + mag + "\t" + cim; }
 [DllImport("user32.dll")] public static extern void mouse_event(uint jel, int dx, int dy, uint adat, UIntPtr extra);
}
'@
$ablak=New-Object Windows.Forms.Form; $ablak.FormBorderStyle='None'; $ablak.StartPosition='Manual'
$ablak.Bounds=New-Object Drawing.Rectangle(120,120,300,200); $ablak.TopMost=$true; $ablak.Text='Print 1017'
$ablak.Show(); $ablak.Activate()
[Windows.Forms.Cursor]::Position=New-Object Drawing.Point(270,220); [Windows.Forms.Application]::DoEvents()
[Billentyu1017]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); [Billentyu1017]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero)
for ($i=0; $i -lt 20; $i++) { [Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 20 }
[Console]::Out.WriteLine([Billentyu1017]::Elol()); $modosito=[byte]$env:PROBA_MODOSITO; $gomb=[byte]$env:PROBA_GOMB
if ($modosito) { [Billentyu1017]::keybd_event($modosito, 0, 0, [UIntPtr]::Zero) }
[Billentyu1017]::keybd_event($gomb, 0, 0, [UIntPtr]::Zero)
for ($i=0; $i -lt 6; $i++) { [Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 20 }
[Billentyu1017]::keybd_event($gomb, 0, 2, [UIntPtr]::Zero)
if ($modosito) { [Billentyu1017]::keybd_event($modosito, 0, 2, [UIntPtr]::Zero) }
for ($i=0; $i -lt 20; $i++) { [Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 20 }
$ablak.Close()
if ($gomb -eq 0x2C) { Start-Sleep -Seconds 1
 [Billentyu1017]::keybd_event(0x1B, 0, 0, [UIntPtr]::Zero); [Billentyu1017]::keybd_event(0x1B, 0, 2, [UIntPtr]::Zero) }
"#;

/// Egy ablak címe, szélessége és magassága.
type Ablak = (String, i32, i32);

/// Egy lenyomás eredménye: a felvétel, és a lenyomáskor elöl lévő ablak.
fn felvetel(figyelo: &mut Figyelo, gomb: u8, modosito: u8) -> Result<(Ablak, Ablak), String> {
    let kuldo = jo(std::process::Command::new(powershell())
        .args(["-NoProfile", "-NonInteractive", "-STA", "-Command"])
        .arg(BILLENTYU)
        .env("PROBA_MODOSITO", modosito.to_string())
        .env("PROBA_GOMB", gomb.to_string())
        .output())?;
    let kimenet = String::from_utf8_lossy(&kuldo.stdout).into_owned();
    let mut elol = kimenet.trim_end().splitn(3, '\t');
    let (Some(szel), Some(mag), Some(cim)) = (elol.next(), elol.next(), elol.next()) else {
        let hiba = String::from_utf8_lossy(&kuldo.stderr);
        return Err(format!("a billentyűküldő nem futott le: {kimenet} {hiba}"));
    };
    let elol = (cim.to_owned(), jo(szel.parse())?, jo(mag.parse())?);
    let sor = figyelo
        .sorok
        .recv_timeout(Duration::from_secs(5))
        .map_err(|hiba| format!("a Print Screen után nem érkezett sor: {hiba}"))?;
    jo(figyelo.bemenet.write_all(b"MENTVE\n"))?;
    jo(figyelo.bemenet.flush())?;
    let mezok: Vec<&str> = sor.split('\t').collect();
    let ["MENTVE", cim, _, nev] = mezok[..] else {
        let reszlet = mezok.get(1).copied().map(kodolt_szoveg).unwrap_or_default();
        return Err(format!("a felvétel nem készült el: {sor} {reszlet}"));
    };
    let kep = jo(std::fs::read(figyelo.mappa.join(nev)))?;
    if kep.len() <= 54 || &kep[..2] != b"BM" || kep[28] != 24 {
        return Err(format!("a kimenet nem 24 bites BMP: {} bájt", kep.len()));
    }
    let szam =
        |hely: usize| i32::from_le_bytes([kep[hely], kep[hely + 1], kep[hely + 2], kep[hely + 3]]);
    Ok(((kodolt_szoveg(cim), szam(18), szam(22)), elol))
}

/// A teljes figyelőszkript valódi billentyűkkel: magában az asztalt, Ctrl mellett az elöl lévő,
/// Alt mellett a kurzor alatti ablakot menti, és a leállításjelre kilép.
#[test]
fn a_teljes_figyelo_valodi_print_screen_esemenyt_rogzit_es_leall_1017() -> Result<(), String> {
    let alap = probamappa("teljes-figyelo")?;
    let mut figyelo = figyelot_indit(&alap)?;
    let indult = figyelo
        .sorok
        .recv_timeout(Duration::from_secs(30))
        .map_err(|hiba| format!("a figyelő nem indult el: {hiba}"))?;
    assert_eq!(indult, "KESZEN");

    // a módosítós esetek a Print billentyűvel: a Print Screenre a Windows 11 a saját kivágóját
    // is megnyitja a teljes képernyőre, ezért az az utolsó, és Escape zárja
    const PRINT: u8 = 0x2A;
    const PRINT_SCREEN: u8 = 0x2C;
    let (alt, _) = felvetel(&mut figyelo, PRINT, 0x12)?;
    assert_eq!(alt, ("Print 1017".to_owned(), 300, 200), "Alt");
    // a futtatógépen a saját ablak nem mindig kerül előre: a tényleg elöl lévőhöz mér
    let (ctrl, elol) = felvetel(&mut figyelo, PRINT, 0x11)?;
    assert_eq!(ctrl, elol, "Ctrl");
    let ((cim, szelesseg, magassag), _) = felvetel(&mut figyelo, PRINT_SCREEN, 0)?;
    assert_eq!(cim, "", "az asztal felvételének nincs címe");
    assert!(szelesseg > 600 && magassag > 400, "{szelesseg}x{magassag}");
    assert!(
        figyelo
            .sorok
            .recv_timeout(Duration::from_millis(150))
            .is_err(),
        "egy lenyomás több felvételt adott"
    );

    jo(std::fs::write(&figyelo.stop, []))?;
    let hatarido = Instant::now() + Duration::from_secs(5);
    let kilepett = loop {
        if let Some(allapot) = jo(figyelo.gyerek.try_wait())? {
            break allapot.success();
        }
        if Instant::now() >= hatarido {
            drop(figyelo.gyerek.kill());
            break false;
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    assert!(kilepett, "a leállításjelre a figyelő nem lépett ki");
    drop(std::fs::remove_dir_all(alap));
    Ok(())
}
