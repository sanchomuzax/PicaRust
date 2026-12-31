//! A rendszer vágólapja külső segédprogramokon át (PicasaPy `_tegyd_a_vagolapra` és
//! `vagolap_fajlok`): szöveg, kép és fájllista. Minden program hibakódját bevárja, és hibánál a
//! következő jön. A `RendszerVagolap` hívásai blokkolnak, a felület a `RendszerAllapot` háttérszálain
//! át éri el őket.

use std::io::{Error, ErrorKind, Read, Write};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use slint::ComponentHandle;

use crate::fajlmuveletek::{file_url_szoveg, url_helyi_utja, UtSzabaly};
use crate::{AppWindow, AthelyezesAllapot};

/// Ennyit vár egy segédprogramra, utána leállítja.
const HATARIDO: Duration = Duration::from_secs(10);
/// A Linux fájlkezelőinek típusa; az első sora `copy` vagy `cut`, utána a fájlok jönnek.
const FAJL_TIPUS: &str = "x-special/gnome-copied-files";
/// Az egyszerű URL-lista, amelyben nincs `copy`/`cut` jelzés.
const URL_TIPUS: &str = "text/uri-list";
/// Az olvasó argumentumában a kért típus helye.
const TIPUS_JEL: &str = "{tipus}";

/// A vágólap fájljai, és igaz, ha kivágás volt.
pub(crate) type Fajlok = (Vec<PathBuf>, bool);

/// Egy segédprogram és az argumentumai.
pub(crate) struct Program {
    nev: &'static str,
    argumentumok: Vec<String>,
}

impl Program {
    pub(crate) fn uj(nev: &'static str, argumentumok: &[&str]) -> Self {
        Self {
            nev,
            argumentumok: argumentumok.iter().map(|&a| a.to_owned()).collect(),
        }
    }

    fn parancs(&self, tipus: &str) -> Command {
        let mut parancs = Command::new(self.nev);
        parancs
            .args(
                self.argumentumok
                    .iter()
                    .map(|a| a.replace(TIPUS_JEL, tipus)),
            )
            .env("LC_ALL", "C")
            .stderr(Stdio::null());
        // az ablakos program indításakor ne villanjon konzolablak
        #[cfg(target_os = "windows")]
        std::os::windows::process::CommandExt::creation_flags(&mut parancs, 0x0800_0000);
        parancs
    }
}

/// A fájllista olvasója: a kínált típusok listája (ha a program megadja) és egy típus tartalma.
pub(crate) struct Olvaso {
    pub(crate) tipusok: Option<Program>,
    pub(crate) tartalom: Program,
}

/// A rendszer segédprogramjai, mindegyik feladathoz a próbálás sorrendjében.
#[derive(Default)]
pub(crate) struct RendszerVagolap {
    pub(crate) szoveg: Vec<Program>,
    pub(crate) kep: Vec<Program>,
    pub(crate) fajl_iras: Vec<Program>,
    pub(crate) fajl_olvasas: Vec<Olvaso>,
    pub(crate) urites: Vec<Program>,
    /// Igaz, ha a fájllista `file:` URL-eket visz, hamis, ha utakat (Windows).
    pub(crate) url_lista: bool,
}

/// X11 alatt a GTK4 `ContentProvider.new_union` az `x-special/gnome-copied-files` és a
/// `text/uri-list` típust egyszerre teszi ki, hogy más programok is átvegyék a fájlokat.
/// A szülő legfeljebb 5 másodpercig várja a háttérfolyamat vágólap-tulajdonát, és hiba vagy
/// elakadás esetén nemnullával lép ki, így a tartalék lánc (`wl-copy`, `xclip`) fut tovább.
#[cfg(any(all(test, unix), target_os = "linux"))]
const LINUX_X11_FAJL_IRAS: &str = r#"import os, select, sys
adat = sys.stdin.buffer.read()
sorok = [s.rstrip(b'\r') for s in adat.split(b'\n') if s]
if len(sorok) < 2 or sorok[0] not in (b'copy', b'cut'):
    sys.exit(1)
r, w = os.pipe()
gyerek = os.fork()
if gyerek:
    os.close(w)
    if not select.select([r], [], [], 5)[0]:
        os.kill(gyerek, 9)
        os._exit(1)
    jel = os.read(r, 1)
    os.close(r)
    os._exit(0 if jel == b'1' else 1)
os.close(r)
try:
    os.setsid()
    os.environ['GDK_BACKEND'] = 'x11'
    import gi
    gi.require_version('Gtk', '4.0')
    gi.require_version('Gdk', '4.0')
    from gi.repository import Gtk, Gdk, GLib
    if not Gtk.init_check():
        os._exit(1)
    d = Gdk.Display.get_default()
    if d is None or 'X11' not in type(d).__name__:
        os._exit(1)
    c = d.get_clipboard()
    b = lambda t, s: Gdk.ContentProvider.new_for_bytes(t, GLib.Bytes.new(s))
    p = Gdk.ContentProvider.new_union([
        b('x-special/gnome-copied-files', b'\n'.join(sorok)),
        b('text/uri-list', b'\r\n'.join(sorok[1:]) + b'\r\n'),
    ])
    if not c.set_content(p):
        os._exit(1)
    l = GLib.MainLoop()
    def ellenoriz(*_):
        if not c.is_local():
            l.quit()
    c.connect('changed', ellenoriz)
    c.connect('notify::local', ellenoriz)
    d.connect('closed', lambda *_: l.quit())
    def kesz():
        d.sync()
        n = os.open(os.devnull, os.O_RDWR)
        for fd in (0, 1, 2):
            if fd != w:
                os.dup2(n, fd)
        if n > 2 and n != w:
            os.close(n)
        os.write(w, b'1')
        os.close(w)
        ellenoriz()
        return False
    GLib.idle_add(kesz)
    l.run()
    os._exit(0)
except BaseException:
    os._exit(1)"#;

#[cfg(target_os = "linux")]
fn x11_munkamenet(
    display: Option<&std::ffi::OsStr>,
    wayland_display: Option<&std::ffi::OsStr>,
) -> bool {
    display.is_some_and(|ertek| !ertek.is_empty())
        && wayland_display.is_none_or(|ertek| ertek.is_empty())
}

#[cfg(target_os = "linux")]
fn linux_programjai(x11: bool) -> RendszerVagolap {
    let wl = |argumentumok: &[&str]| Program::uj("wl-copy", argumentumok);
    let xclip =
        |tobbi: &[&str]| Program::uj("xclip", &[&["-selection", "clipboard"], tobbi].concat());
    let xsel = |argumentum: &str| Program::uj("xsel", &["--clipboard", argumentum]);
    let mut fajl_iras = Vec::new();
    if x11 {
        fajl_iras.push(Program::uj("python3", &["-c", LINUX_X11_FAJL_IRAS]));
    }
    fajl_iras.extend([
        wl(&["--type", FAJL_TIPUS]),
        xclip(&["-t", FAJL_TIPUS, "-i"]),
    ]);
    RendszerVagolap {
        szoveg: vec![wl(&[]), xclip(&[]), xsel("--input")],
        kep: vec![
            wl(&["--type", "image/png"]),
            xclip(&["-t", "image/png", "-i"]),
        ],
        fajl_iras,
        fajl_olvasas: vec![
            Olvaso {
                tipusok: Some(Program::uj("wl-paste", &["--list-types"])),
                tartalom: Program::uj("wl-paste", &["--no-newline", "--type", TIPUS_JEL]),
            },
            Olvaso {
                tipusok: Some(xclip(&["-t", "TARGETS", "-o"])),
                tartalom: xclip(&["-t", TIPUS_JEL, "-o"]),
            },
        ],
        urites: vec![
            wl(&["--clear"]),
            xsel("--clear"),
            xclip(&["-i", "/dev/null"]),
        ],
        url_lista: true,
    }
}

#[cfg(target_os = "linux")]
fn rendszer_programjai() -> RendszerVagolap {
    let x11 = x11_munkamenet(
        std::env::var_os("DISPLAY").as_deref(),
        std::env::var_os("WAYLAND_DISPLAY").as_deref(),
    );
    linux_programjai(x11)
}

/// A PowerShell 5.1 a csövet nem UTF-8-ként olvassa, ezért a bájtokat maga alakítja át.
#[cfg(target_os = "windows")]
const PS_BEMENET: &str = "$ErrorActionPreference = 'Stop'; Add-Type -AssemblyName System.Windows.Forms; $m = New-Object IO.MemoryStream; [Console]::OpenStandardInput().CopyTo($m); ";

#[cfg(target_os = "windows")]
fn rendszer_programjai() -> RendszerVagolap {
    let ps =
        |parancs: String| Program::uj("powershell", &["-NoProfile", "-STA", "-Command", &parancs]);
    let bemenettel = |utana: &str| ps(format!("{PS_BEMENET}{utana}"));
    let olvas = "$ErrorActionPreference = 'Stop'; Add-Type -AssemblyName System.Windows.Forms; $s = @('copy'); $d = [Windows.Forms.Clipboard]::GetDataObject(); $e = $d.GetData('Preferred DropEffect'); if ($e -and ($e.ReadByte() -band 2)) { $s = @('cut') }; foreach ($f in [Windows.Forms.Clipboard]::GetFileDropList()) { if ($f -match '[\\uD800-\\uDFFF]') { $s += 'ut16:' + (($f.ToCharArray() | ForEach-Object { '{0:x4}' -f [int]$_ }) -join '') } else { $s += $f } }; $b = [Text.Encoding]::UTF8.GetBytes($s -join [char]10); [Console]::OpenStandardOutput().Write($b, 0, $b.Length)";
    RendszerVagolap {
        szoveg: vec![bemenettel(
            "Set-Clipboard -Value ([Text.Encoding]::UTF8.GetString($m.ToArray()))",
        )],
        kep: vec![bemenettel(
            "Add-Type -AssemblyName System.Drawing; $m.Position = 0; [Windows.Forms.Clipboard]::SetImage([Drawing.Image]::FromStream($m))",
        )],
        fajl_iras: vec![bemenettel(
            "$s = [Text.Encoding]::UTF8.GetString($m.ToArray()) -split [char]10; $l = New-Object Collections.Specialized.StringCollection; $s | Select-Object -Skip 1 | ForEach-Object { $f = $_; if ($f.StartsWith('ut16:')) { $f = -join (0..(($f.Length - 5) / 4 - 1) | ForEach-Object { [char][Convert]::ToInt32($f.Substring(5 + 4 * $_, 4), 16) }) }; [void]$l.Add($f) }; $d = New-Object Windows.Forms.DataObject; $d.SetFileDropList($l); $e = 5; if ($s[0] -eq 'cut') { $e = 2 }; $d.SetData('Preferred DropEffect', (New-Object IO.MemoryStream (,[BitConverter]::GetBytes([int]$e)))); [Windows.Forms.Clipboard]::SetDataObject($d, $true)",
        )],
        fajl_olvasas: vec![Olvaso {
            tipusok: None,
            tartalom: ps(olvas.to_owned()),
        }],
        urites: vec![ps(
            "Add-Type -AssemblyName System.Windows.Forms; [Windows.Forms.Clipboard]::Clear()"
                .to_owned(),
        )],
        url_lista: false,
    }
}

/// A fájllista soronként kódolt `file:` URL, ezért a szóköz és a sortörés is megmarad. A teljes
/// lista azon a néven is felkerül, amelyen a Qt az `x-special/gnome-copied-files` típust olvassa.
#[cfg(any(all(test, unix), target_os = "macos"))]
const MACOS_FAJL_IRAS: &str = r#"ObjC.import('AppKit');
ObjC.import('Foundation');
function run() {
  var data = $.NSFileHandle.fileHandleWithStandardInput.readDataToEndOfFile;
  var text = ObjC.unwrap($.NSString.alloc.initWithDataEncoding(data, $.NSUTF8StringEncoding)) || '';
  var lines = text.split('\n');
  var pb = $.NSPasteboard.generalPasteboard;
  pb.clearContents;
  var objs = $.NSMutableArray.alloc.init;
  for (var i = 1; i < lines.length; i++) {
    if (lines[i].indexOf('file:///') !== 0) continue;
    objs.addObject($.NSURL.fileURLWithPath($(decodeURIComponent(lines[i].slice(7)))));
  }
  if (objs.count === 0) return;
  pb.writeObjects(objs);
  pb.setStringForType($(lines[0]), $('org.picasapy.file-op'));
  pb.setStringForType($(text), $('com.trolltech.anymime.x-special--gnome-copied-files'));
}"#;

#[cfg(any(all(test, unix), target_os = "macos"))]
const MACOS_FAJL_OLVASAS: &str = r#"ObjC.import('AppKit');
ObjC.import('Foundation');
function run() {
  var pb = $.NSPasteboard.generalPasteboard;
  var urls = pb.readObjectsForClassesOptions($([$.NSURL]), $());
  if (!urls || urls.count === 0) return;
  var jelzes = function (tipus) {
    var ertek = pb.stringForType($(tipus));
    return String((ertek && ObjC.unwrap(ertek)) || '').split('\n')[0].trim();
  };
  var vagas = jelzes('org.picasapy.file-op') === 'cut' ||
    jelzes('com.trolltech.anymime.x-special--gnome-copied-files') === 'cut';
  var out = [vagas ? 'cut' : 'copy'];
  for (var i = 0; i < urls.count; i++) {
    var u = urls.objectAtIndex(i);
    if (u.isFileURL) out.push('file://' + ObjC.unwrap(u.path).split('/').map(encodeURIComponent).join('/'));
  }
  if (out.length > 1) {
    var ns = $(out.join('\n')).dataUsingEncoding($.NSUTF8StringEncoding);
    $.NSFileHandle.fileHandleWithStandardOutput.writeData(ns);
  }
}"#;

/// macOS-en a fájllista `NSPasteboard` URL-ekkel és saját művelet-típussal megy a vágólapra.
#[cfg(target_os = "macos")]
fn rendszer_programjai() -> RendszerVagolap {
    RendszerVagolap {
        szoveg: vec![Program::uj("pbcopy", &[])],
        kep: vec![Program::uj(
            "osascript",
            &[
                "-e",
                "set the clipboard to (read (POSIX file \"/dev/stdin\") as «class PNGf»)",
            ],
        )],
        fajl_iras: vec![Program::uj("osascript", &["-l", "JavaScript", "-e", MACOS_FAJL_IRAS])],
        fajl_olvasas: vec![Olvaso {
            tipusok: None,
            tartalom: Program::uj("osascript", &["-l", "JavaScript", "-e", MACOS_FAJL_OLVASAS]),
        }],
        urites: vec![Program::uj(
            "osascript",
            &[
                "-l",
                "JavaScript",
                "-e",
                "ObjC.import('AppKit'); function run() { $.NSPasteboard.generalPasteboard.clearContents; }",
            ],
        )],
        url_lista: true,
    }
}

impl RendszerVagolap {
    pub(crate) fn szoveg_ir(&self, szoveg: &str) -> std::io::Result<()> {
        sorban(&self.szoveg, szoveg.as_bytes())
    }

    pub(crate) fn kep_ir(&self, png: &[u8]) -> std::io::Result<()> {
        sorban(&self.kep, png)
    }

    /// A létező fájlok listája `copy` vagy `cut` jelzéssel.
    pub(crate) fn fajlok_ir(&self, utak: &[PathBuf], vagas: bool) -> std::io::Result<()> {
        let fajlok = utak
            .iter()
            .filter(|ut| ut.is_file())
            .map(|ut| ut_sor(ut, self.url_lista));
        let sorok: Vec<String> = std::iter::once(if vagas { "cut" } else { "copy" }.to_owned())
            .chain(fajlok)
            .collect();
        if self.fajl_iras.is_empty() || utak.is_empty() {
            return Ok(());
        }
        if sorok.len() < 2 {
            // a régi lista nem maradhat fent: a következő beillesztés azt másolná vagy helyezné át
            self.urit()?;
            return Err(Error::new(
                ErrorKind::NotFound,
                "a fájlok nem érhetők el, a vágólap kiürült",
            ));
        }
        sorban(&self.fajl_iras, sorok.join("\n").as_bytes())
    }

    /// A vágólap fájljai. `None`: a vágólap nem olvasható, ilyenkor a program saját listája
    /// marad érvényben; üres lista: olvasható, fájl nélkül.
    pub(crate) fn fajlok_olvas(&self) -> Option<Fajlok> {
        self.fajl_olvasas
            .iter()
            .find_map(|olvaso| match olvas(olvaso) {
                Ok(fajlok) => Some(fajlok),
                Err(hiba) => {
                    if hiba.kind() != ErrorKind::NotFound {
                        crate::naplo(&format!("a vágólap olvasása nem sikerült: {hiba}"));
                    }
                    None
                }
            })
    }

    pub(crate) fn urit(&self) -> std::io::Result<()> {
        sorban(&self.urites, &[])
    }
}

fn olvas(olvaso: &Olvaso) -> std::io::Result<Fajlok> {
    let tipus = match &olvaso.tipusok {
        None => FAJL_TIPUS,
        Some(program) => {
            let lista = match kimenet(program, "") {
                Ok(lista) => lista,
                Err(hiba) if ures_vagolap_hiba(&hiba) => return Ok((Vec::new(), false)),
                Err(hiba) => return Err(hiba),
            };
            let lista = String::from_utf8_lossy(&lista);
            let kinalja = |tipus: &str| lista.lines().any(|sor| sor.trim() == tipus);
            if kinalja(FAJL_TIPUS) {
                FAJL_TIPUS
            } else if kinalja(URL_TIPUS) {
                URL_TIPUS
            } else {
                return Ok((Vec::new(), false));
            }
        }
    };
    let tartalom = kimenet(&olvaso.tartalom, tipus)?;
    Ok(fajllista(&String::from_utf8_lossy(&tartalom)))
}

fn ures_vagolap_hiba(hiba: &Error) -> bool {
    let szoveg = hiba.to_string();
    // a wl-clipboard 1-es kiadása "No selection" szöveget ír
    szoveg.contains("Nothing is copied")
        || szoveg.contains("No selection")
        || szoveg.contains("target TARGETS not available")
}

/// Egy út sora a segédprogram felé. Windowson a nem UTF-8 név kódolt alakban megy át, mert a
/// segédprogram szövege UTF-8, a név maga viszont nem feltétlenül az.
fn ut_sor(ut: &std::path::Path, url_lista: bool) -> String {
    if url_lista {
        return file_url_szoveg(ut, UtSzabaly::futo());
    }
    #[cfg(target_os = "windows")]
    if ut.to_str().is_none() {
        use std::os::windows::ffi::OsStrExt;
        let kodolt: String = ut
            .as_os_str()
            .encode_wide()
            .map(|egyseg| format!("{egyseg:04x}"))
            .collect();
        return format!("ut16:{kodolt}");
    }
    ut.to_string_lossy().into_owned()
}

/// A kódolt alak visszafejtése; csak Windowson fordul elő, máshol nincs ilyen sor.
fn kodolt_ut(sor: &str) -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::ffi::OsStringExt;
        let hex = sor.strip_prefix("ut16:")?;
        if hex.is_empty() || hex.len() % 4 != 0 {
            return None;
        }
        let mut egysegek = Vec::new();
        let bajtok = hex.as_bytes();
        for negyes in bajtok.chunks(4) {
            let szoveg = std::str::from_utf8(negyes).ok()?;
            egysegek.push(u16::from_str_radix(szoveg, 16).ok()?);
        }
        Some(PathBuf::from(std::ffi::OsString::from_wide(&egysegek)))
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = sor;
        None
    }
}

/// Soronként egy `file:` URL vagy teljes út; a jelzés, a megjegyzés és minden más kimarad.
fn fajllista(szoveg: &str) -> Fajlok {
    let vagas = szoveg.lines().next().map(str::trim) == Some("cut");
    let utak = szoveg
        .lines()
        .filter_map(|sor| {
            let sor = sor.trim_end_matches(['\r', '\0']);
            let ut = match sor.strip_prefix("file:") {
                Some(maradek) => PathBuf::from(url_helyi_utja(maradek)),
                None => kodolt_ut(sor).unwrap_or_else(|| PathBuf::from(sor)),
            };
            ut.is_absolute().then_some(ut)
        })
        .collect();
    (utak, vagas)
}

/// Sorban próbálja a programokat, amíg egy hibátlanul le nem fut.
fn sorban(programok: &[Program], bemenet: &[u8]) -> std::io::Result<()> {
    let mut utolso = Error::new(
        ErrorKind::NotFound,
        "nem található rendszer-vágólap segédprogram",
    );
    for program in programok {
        match futtat(program, bemenet) {
            Ok(()) => return Ok(()),
            Err(hiba) if hiba.kind() == ErrorKind::NotFound => {}
            Err(hiba) => utolso = hiba,
        }
    }
    Err(utolso)
}

fn futtat(program: &Program, bemenet: &[u8]) -> std::io::Result<()> {
    let mut gyerek = program
        .parancs("")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()?;
    // a cső eldobása jelzi a bemenet végét
    let irt = gyerek
        .stdin
        .take()
        .map_or(Ok(()), |mut cso| cso.write_all(bemenet));
    bevar(&mut gyerek, program.nev)?;
    irt
}

fn kimenet(program: &Program, tipus: &str) -> std::io::Result<Vec<u8>> {
    let mut gyerek = program
        .parancs(tipus)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let cso = gyerek.stdout.take();
    let hibacso = gyerek.stderr.take();
    // külön szál olvas, különben egy hosszú lista megtöltené a csövet
    let olvaso = std::thread::spawn(move || {
        let mut adat = Vec::new();
        cso.map_or(Ok(0), |mut cso| cso.read_to_end(&mut adat))
            .map(|_| adat)
    });
    let hibakimenet = std::thread::spawn(move || {
        let mut adat = Vec::new();
        hibacso
            .map_or(Ok(0), |mut cso| cso.read_to_end(&mut adat))
            .map(|_| adat)
    });
    let allapot = bevar(&mut gyerek, program.nev);
    let kimenet = olvaso
        .join()
        .map_err(|_| Error::other("a vágólap olvasója leállt"))??;
    let hibaszoveg = hibakimenet
        .join()
        .map_err(|_| Error::other("a vágólap hibakimenetének olvasója leállt"))??;
    allapot.map_err(|hiba| {
        let hibaszoveg = String::from_utf8_lossy(&hibaszoveg);
        if hibaszoveg.trim().is_empty() {
            hiba
        } else {
            Error::new(hiba.kind(), format!("{hiba}: {}", hibaszoveg.trim()))
        }
    })?;
    Ok(kimenet)
}

/// Bevárja a programot; a hibakód és az időtúllépés is hiba.
fn bevar(gyerek: &mut Child, nev: &str) -> std::io::Result<()> {
    let hatarido = Instant::now() + HATARIDO;
    loop {
        if let Some(statusz) = gyerek.try_wait()? {
            return if statusz.success() {
                Ok(())
            } else {
                Err(Error::other(format!("{nev} hibakóddal állt le: {statusz}")))
            };
        }
        if Instant::now() >= hatarido {
            let _ = gyerek.kill();
            let _ = gyerek.wait();
            return Err(Error::new(
                ErrorKind::TimedOut,
                format!("{nev} nem válaszolt"),
            ));
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// A menünyitás háttérszálas válaszából összeállított vágólap- és azonos-mappa adatok.
pub(crate) struct MenuVagolapEredmeny {
    pub(crate) olvasott: Option<Fajlok>,
    pub(crate) cel_ut: Option<PathBuf>,
    pub(crate) cel_kulcs: String,
    pub(crate) vizsgalt_utak: Vec<PathBuf>,
    pub(crate) szulo_kulcsok: Vec<String>,
}

fn feloldott_cel_kulcs(cel: &std::path::Path) -> String {
    let feloldott = cel.canonicalize().unwrap_or_else(|_| cel.to_path_buf());
    crate::fajlmuveletek::utkulcs(&feloldott, UtSzabaly::futo())
}

fn feloldott_szulo_kulcs(ut: &std::path::Path) -> String {
    let szabaly = UtSzabaly::futo();
    if let Some(szulo) = ut.parent().filter(|p| !p.as_os_str().is_empty()) {
        if let Ok(feloldott) = szulo.canonicalize() {
            return crate::fajlmuveletek::utkulcs(&feloldott, szabaly);
        }
    }
    crate::fajlmuveletek::ut_szulo_kulcs(ut, szabaly).unwrap_or_default()
}

/// A rendszer vágólapjának állapota a felületkezelőben.
#[derive(Default)]
pub(crate) struct RendszerAllapot {
    /// A segédprogramok; a próbákban üres, így a valódi vágólaphoz nem nyúlnak.
    pub(crate) program: Option<Arc<RendszerVagolap>>,
    /// Amit a program utoljára fájllistaként feltett (PicasaPy `ownsClipboard`).
    sajat: Option<Fajlok>,
    /// A futó írás; a következő írás és az olvasás bevárja.
    iras: Option<JoinHandle<()>>,
    /// Az utolsó írás vagy ürítés hibája; a következő sikeres írásig érvényes.
    iras_hiba: Arc<Mutex<Option<IrasHiba>>>,
    /// A menü megnyitásakor induló háttérszálas állapotlekérdezés.
    menu_olvasas: Option<Receiver<MenuVagolapEredmeny>>,
    /// A futó lekérdezés alatt kért újabb: célmappa és saját lista; az előző után indul.
    menu_kovetkezo: Option<(Option<PathBuf>, Vec<PathBuf>)>,
}

/// Hibázott írás vagy ürítés: a rendszer vágólapján ott maradt korábbi lista.
struct IrasHiba {
    /// `None`, ha a vágólap akkor nem volt olvasható.
    maradt: Option<Fajlok>,
}

/// Az olvasott rendszerlista és a program saját listája közül az érvényes. Hibázott írás
/// vagy ürítés után a vágólapon maradt régi lista egyetlen olvasásnál sem használható újra:
/// helyette a saját lista érvényes, annak híján üres. Más, azóta feltett lista érvényes.
fn ervenyes_lista(
    olvasott: Option<Fajlok>,
    sajat: Option<Fajlok>,
    iras_hiba: &Mutex<Option<IrasHiba>>,
) -> Option<Fajlok> {
    let mut hiba = iras_hiba.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(hiba) = hiba.as_mut() else {
        return olvasott;
    };
    // ha a hiba pillanatában a vágólap nem volt olvasható, az első olvasható lista a régi
    if hiba.maradt.is_none() {
        hiba.maradt.clone_from(&olvasott);
    }
    match olvasott {
        Some(lista) if !lista.0.is_empty() && hiba.maradt.as_ref() != Some(&lista) => Some(lista),
        _ => Some(sajat.unwrap_or_default()),
    }
}

/// Megvárja a futó írást, ha van.
fn irast_bevar(iras: Option<JoinHandle<()>>) {
    if let Some(iras) = iras {
        let _ = iras.join();
    }
}

impl RendszerAllapot {
    /// A futó rendszer segédprogramjaival.
    pub(crate) fn valodi() -> Self {
        Self {
            program: Some(Arc::new(rendszer_programjai())),
            ..Self::default()
        }
    }

    /// A menü és a Ctrl+V engedélyezéséhez: van-e rendszer-vágólap.
    pub(crate) fn kozzetesz(&self, app: &AppWindow) {
        app.global::<AthelyezesAllapot>()
            .set_rendszer_vagolap_van(self.program.is_some());
    }

    /// Háttérszálon ír a rendszer vágólapjára, az előző írás után.
    pub(crate) fn irj(
        &mut self,
        mit: &'static str,
        muvelet: impl FnOnce(&RendszerVagolap) -> std::io::Result<()> + Send + 'static,
    ) {
        let Some(program) = self.program.clone() else {
            return;
        };
        self.sajat = None;
        self.menu_olvasas = None;
        self.menu_kovetkezo = None;
        let elozo = self.iras.take();
        let iras_hiba = Arc::clone(&self.iras_hiba);
        self.iras = Some(std::thread::spawn(move || {
            irast_bevar(elozo);
            let uj = muvelet(&program).err().map(|hiba| {
                crate::naplo(&format!("{mit} vágólapra másolása nem sikerült: {hiba}"));
                IrasHiba {
                    maradt: program.fajlok_olvas(),
                }
            });
            *iras_hiba.lock().unwrap_or_else(PoisonError::into_inner) = uj;
        }));
    }

    /// A fájlok a rendszer vágólapjára, `copy` vagy `cut` jelzéssel.
    pub(crate) fn fajlok_vagolapra(&mut self, utak: Vec<PathBuf>, vagas: bool) {
        let sajat = (utak.clone(), vagas);
        self.irj("a fájlok", move |vagolap| vagolap.fajlok_ir(&utak, vagas));
        self.sajat = self.program.is_some().then_some(sajat);
    }

    /// A megjelenített kép; ha sem ez, sem a fájl nem írható fel, a fájl a program listájában marad.
    pub(crate) fn kepet_vagolapra(
        &mut self,
        utak: Vec<PathBuf>,
        muvelet: impl FnOnce(&RendszerVagolap) -> std::io::Result<()> + Send + 'static,
    ) {
        self.irj("a megjelenített kép", muvelet);
        self.sajat = Some((utak, false));
    }

    /// Háttérszálas olvasás; `None`, ha nincs rendszer-vágólap.
    pub(crate) fn olvas(&mut self) -> Option<Receiver<Option<Fajlok>>> {
        let menu_be = self.menu_olvasas.take();
        self.menu_kovetkezo = None;
        let program = self.program.clone()?;
        if let Some(menu_be) = menu_be {
            let (ki, be) = mpsc::channel();
            std::thread::spawn(move || {
                let _ = ki.send(menu_be.recv().ok().and_then(|e| e.olvasott));
            });
            return Some(be);
        }
        let elozo = self.iras.take();
        let (sajat, iras_hiba) = (self.sajat.clone(), Arc::clone(&self.iras_hiba));
        let (ki, be) = mpsc::channel();
        std::thread::spawn(move || {
            irast_bevar(elozo);
            let olvasott = ervenyes_lista(program.fajlok_olvas(), sajat, &iras_hiba);
            let _ = ki.send(olvasott);
        });
        Some(be)
    }

    /// A menünyitás lekérdezését és útvonal-feloldását indítja háttérszálon.
    pub(crate) fn menu_olvasast_indit(&mut self, cel: Option<PathBuf>, sajat_utak: Vec<PathBuf>) {
        if self.menu_olvasas.is_some() {
            // közben más mappa vagy más fájl jöhetett: a futó válasza erre már nem érvényes
            self.menu_kovetkezo = Some((cel, sajat_utak));
            return;
        }
        let program = self.program.clone();
        let elozo = self.iras.take();
        let (sajat, iras_hiba) = (self.sajat.clone(), Arc::clone(&self.iras_hiba));
        let (ki, be) = mpsc::channel();
        std::thread::spawn(move || {
            irast_bevar(elozo);
            let olvasott = program
                .and_then(|program| ervenyes_lista(program.fajlok_olvas(), sajat, &iras_hiba));
            let vizsgalt_utak = olvasott
                .as_ref()
                .map(|(utak, _)| utak.clone())
                .unwrap_or(sajat_utak);
            let cel_kulcs = cel.as_deref().map(feloldott_cel_kulcs).unwrap_or_default();
            let szulo_kulcsok = vizsgalt_utak
                .iter()
                .map(|ut| feloldott_szulo_kulcs(ut))
                .collect();
            let _ = ki.send(MenuVagolapEredmeny {
                olvasott,
                cel_ut: cel,
                cel_kulcs,
                vizsgalt_utak,
                szulo_kulcsok,
            });
        });
        self.menu_olvasas = Some(be);
    }

    /// A menünyitás vágólap-eredménye, ha már megérkezett.
    pub(crate) fn menu_olvasast_felvesz(&mut self) -> Option<MenuVagolapEredmeny> {
        let be = self.menu_olvasas.take()?;
        let eredmeny = match be.try_recv() {
            Ok(eredmeny) => Some(eredmeny),
            Err(TryRecvError::Empty) => {
                self.menu_olvasas = Some(be);
                return None;
            }
            Err(TryRecvError::Disconnected) => None,
        };
        if let Some((cel, sajat_utak)) = self.menu_kovetkezo.take() {
            self.menu_olvasast_indit(cel, sajat_utak);
        }
        eredmeny
    }

    /// A sikeres beillesztés után a rendszer vágólapját is üríti, de csak ha még az a lista van
    /// rajta, amelyet a program tett fel.
    pub(crate) fn urites_ha_sajat(&mut self, beillesztett: &[PathBuf]) {
        let Some(sajat) = self.sajat.take() else {
            return;
        };
        if !beillesztett.iter().all(|ut| sajat.0.contains(ut)) {
            self.sajat = Some(sajat);
            return;
        }
        self.irj("az ürítés", move |vagolap| {
            if vagolap.fajlok_olvas().as_ref() == Some(&sajat) {
                vagolap.urit()
            } else {
                Ok(())
            }
        });
    }
}

#[cfg(all(test, unix))]
#[path = "rendszer_vagolap_tesztek.rs"]
pub(crate) mod tesztek;

#[cfg(all(test, windows))]
#[path = "rendszer_vagolap_windows_tesztek.rs"]
mod windows_tesztek;
