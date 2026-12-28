//! A rendszer vágólapja külső segédprogramokon át (PicasaPy `_tegyd_a_vagolapra` és
//! `vagolap_fajlok`): szöveg, kép és fájllista. Minden program hibakódját bevárja, és hibánál a
//! következő jön. A `RendszerVagolap` hívásai blokkolnak, a felület a `RendszerAllapot` háttérszálain
//! át éri el őket.

use std::io::{Error, ErrorKind, Read, Write};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Arc;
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

#[cfg(target_os = "linux")]
const LINUX_VAGOLAP_SZKRIPT: &str = r#"import os, sys
nyers = sys.stdin.buffer.read().decode('utf-8', 'surrogateescape')
sorok = [s for s in nyers.splitlines() if s]
if len(sorok) < 2:
    sys.exit(0)
try:
    import gi
    gi.require_version('Gtk', '3.0')
    from gi.repository import Gdk, Gtk
except Exception:
    sys.exit(1)
r, w = os.pipe()
pid = os.fork()
if pid > 0:
    os.close(w)
    adat = os.read(r, 1)
    os.close(r)
    os._exit(0 if adat == b'1' else 1)
os.close(r)
try:
    os.setsid()
    if not Gtk.init_check([])[0]:
        os.write(w, b'0')
        os.close(w)
        os._exit(1)
    devnull = os.open(os.devnull, os.O_RDWR)
    for fd in (0, 1, 2):
        os.dup2(devnull, fd)
    os.close(devnull)
    gnome_adat = '\n'.join(sorok).encode('utf-8', 'surrogateescape')
    uri_adat = ('\r\n'.join(sorok[1:]) + '\r\n').encode('utf-8', 'surrogateescape')
    celok = [
        Gtk.TargetEntry.new('x-special/gnome-copied-files', 0, 0),
        Gtk.TargetEntry.new('text/uri-list', 0, 1),
    ]
    def ad(vagolap, kijeloles, info, *_):
        tipus = 'x-special/gnome-copied-files' if info == 0 else 'text/uri-list'
        kijeloles.set(Gdk.Atom.intern(tipus, False), 8, gnome_adat if info == 0 else uri_adat)
    def torol(*_):
        Gtk.main_quit()
    vagolap = Gtk.Clipboard.get(Gdk.SELECTION_CLIPBOARD)
    try:
        ok = vagolap.set_with_data(celok, ad, torol, None)
    except TypeError:
        ok = vagolap.set_with_data(celok, ad, torol)
    os.write(w, b'1' if ok else b'0')
    os.close(w)
    if not ok:
        os._exit(1)
    Gtk.main()
except Exception:
    try:
        os.write(w, b'0')
        os.close(w)
    except Exception:
        pass
    os._exit(1)
"#;

#[cfg(target_os = "linux")]
fn rendszer_programjai() -> RendszerVagolap {
    let wl = |argumentumok: &[&str]| Program::uj("wl-copy", argumentumok);
    let xclip =
        |tobbi: &[&str]| Program::uj("xclip", &[&["-selection", "clipboard"], tobbi].concat());
    let xsel = |argumentum: &str| Program::uj("xsel", &["--clipboard", argumentum]);
    RendszerVagolap {
        szoveg: vec![wl(&[]), xclip(&[]), xsel("--input")],
        kep: vec![
            wl(&["--type", "image/png"]),
            xclip(&["-t", "image/png", "-i"]),
        ],
        fajl_iras: vec![
            Program::uj("python3", &["-c", LINUX_VAGOLAP_SZKRIPT]),
            wl(&["--type", FAJL_TIPUS]),
            xclip(&["-t", FAJL_TIPUS, "-i"]),
        ],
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

/// A PowerShell 5.1 a csövet nem UTF-8-ként olvassa, ezért a bájtokat maga alakítja át.
#[cfg(target_os = "windows")]
const PS_BEMENET: &str = "$ErrorActionPreference = 'Stop'; Add-Type -AssemblyName System.Windows.Forms; $m = New-Object IO.MemoryStream; [Console]::OpenStandardInput().CopyTo($m); ";

#[cfg(target_os = "windows")]
fn rendszer_programjai() -> RendszerVagolap {
    let ps =
        |parancs: String| Program::uj("powershell", &["-NoProfile", "-STA", "-Command", &parancs]);
    let bemenettel = |utana: &str| ps(format!("{PS_BEMENET}{utana}"));
    let olvas = "$ErrorActionPreference = 'Stop'; Add-Type -AssemblyName System.Windows.Forms; $s = @('copy'); $d = [Windows.Forms.Clipboard]::GetDataObject(); $e = $d.GetData('Preferred DropEffect'); if ($e -and ($e.ReadByte() -band 2)) { $s = @('cut') }; foreach ($f in [Windows.Forms.Clipboard]::GetFileDropList()) { $s += $f }; $b = [Text.Encoding]::UTF8.GetBytes($s -join [char]10); [Console]::OpenStandardOutput().Write($b, 0, $b.Length)";
    RendszerVagolap {
        szoveg: vec![bemenettel(
            "Set-Clipboard -Value ([Text.Encoding]::UTF8.GetString($m.ToArray()))",
        )],
        kep: vec![bemenettel(
            "Add-Type -AssemblyName System.Drawing; $m.Position = 0; [Windows.Forms.Clipboard]::SetImage([Drawing.Image]::FromStream($m))",
        )],
        fajl_iras: vec![bemenettel(
            "$s = [Text.Encoding]::UTF8.GetString($m.ToArray()) -split [char]10; $l = New-Object Collections.Specialized.StringCollection; $s | Select-Object -Skip 1 | ForEach-Object { [void]$l.Add($_) }; $d = New-Object Windows.Forms.DataObject; $d.SetFileDropList($l); $e = 5; if ($s[0] -eq 'cut') { $e = 2 }; $d.SetData('Preferred DropEffect', (New-Object IO.MemoryStream (,[BitConverter]::GetBytes([int]$e)))); [Windows.Forms.Clipboard]::SetDataObject($d, $true)",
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

#[cfg(target_os = "macos")]
const MACOS_FAJL_IRAS: &str = r#"ObjC.import('AppKit');
ObjC.import('Foundation');
function run() {
  var data = $.NSFileHandle.fileHandleWithStandardInput.readDataToEndOfFile;
  var text = ObjC.unwrap($.NSString.alloc.initWithDataEncoding(data, $.NSUTF8StringEncoding)) || '';
  var lines = text.split(/\r?\n/);
  var op = (lines[0] || 'copy').trim();
  var pb = $.NSPasteboard.generalPasteboard;
  pb.clearContents;
  var objs = $.NSMutableArray.alloc.init;
  for (var i = 1; i < lines.length; i++) {
    var p = lines[i].trim();
    if (p.length > 0) objs.addObject($.NSURL.fileURLWithPath($(p)));
  }
  if (objs.count === 0) return;
  pb.writeObjects(objs);
  pb.setStringForType($(op), $('org.picasapy.file-op'));
}"#;

#[cfg(target_os = "macos")]
const MACOS_FAJL_OLVASAS: &str = r#"ObjC.import('AppKit');
ObjC.import('Foundation');
function run() {
  var pb = $.NSPasteboard.generalPasteboard;
  var urls = pb.readObjectsForClassesOptions($([$.NSURL]), $());
  if (!urls || urls.count === 0) return;
  var op = pb.stringForType($('org.picasapy.file-op'));
  var out = [op && ObjC.unwrap(op) === 'cut' ? 'cut' : 'copy'];
  for (var i = 0; i < urls.count; i++) {
    var u = urls.objectAtIndex(i);
    if (u.isFileURL) out.push(ObjC.unwrap(u.path));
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
        url_lista: false,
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
        let fajlok = utak.iter().filter(|ut| ut.is_file()).map(|ut| {
            if self.url_lista {
                file_url_szoveg(ut, UtSzabaly::futo())
            } else {
                ut.to_string_lossy().into_owned()
            }
        });
        let sorok: Vec<String> = std::iter::once(if vagas { "cut" } else { "copy" }.to_owned())
            .chain(fajlok)
            .collect();
        if sorok.len() < 2 || self.fajl_iras.is_empty() {
            return Ok(());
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

/// Soronként egy `file:` URL vagy teljes út; a jelzés, a megjegyzés és minden más kimarad.
fn fajllista(szoveg: &str) -> Fajlok {
    let vagas = szoveg.lines().next().map(str::trim) == Some("cut");
    let utak = szoveg
        .lines()
        .filter_map(|sor| {
            let sor = sor.trim_end_matches(['\r', '\0']);
            let ut = match sor.strip_prefix("file:") {
                Some(maradek) => PathBuf::from(url_helyi_utja(maradek)),
                None => PathBuf::from(sor),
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
    iras: Option<JoinHandle<bool>>,
    /// A menü megnyitásakor induló háttérszálas állapotlekérdezés.
    menu_olvasas: Option<Receiver<MenuVagolapEredmeny>>,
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
        let elozo = self.iras.take();
        self.iras = Some(std::thread::spawn(move || {
            if let Some(elozo) = elozo {
                let _ = elozo.join();
            }
            match muvelet(&program) {
                Ok(()) => true,
                Err(hiba) => {
                    crate::naplo(&format!("{mit} vágólapra másolása nem sikerült: {hiba}"));
                    false
                }
            }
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
        let program = self.program.clone()?;
        if let Some(menu_be) = menu_be {
            let (ki, be) = mpsc::channel();
            std::thread::spawn(move || {
                let _ = ki.send(menu_be.recv().ok().and_then(|e| e.olvasott));
            });
            return Some(be);
        }
        let elozo = self.iras.take();
        let sajat = self.sajat.clone();
        let (ki, be) = mpsc::channel();
        std::thread::spawn(move || {
            let sajat_feliras_sikerult = elozo.map(|elozo| elozo.join().unwrap_or(false));
            let olvasott = program.fajlok_olvas();
            let olvasott = match olvasott {
                Some((utak, vagas)) if !utak.is_empty() => Some((utak, vagas)),
                _ if sajat_feliras_sikerult == Some(false) => sajat,
                egyeb => egyeb,
            };
            let _ = ki.send(olvasott);
        });
        Some(be)
    }

    /// A menünyitás lekérdezését és útvonal-feloldását indítja háttérszálon.
    pub(crate) fn menu_olvasast_indit(&mut self, cel: Option<PathBuf>, sajat_utak: Vec<PathBuf>) {
        if self.menu_olvasas.is_some() {
            return;
        }
        let program = self.program.clone();
        let elozo = self.iras.take();
        let sajat = self.sajat.clone();
        let (ki, be) = mpsc::channel();
        std::thread::spawn(move || {
            let sajat_feliras_sikerult = elozo.map(|elozo| elozo.join().unwrap_or(false));
            let olvasott = program.and_then(|program| {
                let olvasott = program.fajlok_olvas();
                match olvasott {
                    Some((utak, vagas)) if !utak.is_empty() => Some((utak, vagas)),
                    _ if sajat_feliras_sikerult == Some(false) => sajat,
                    egyeb => egyeb,
                }
            });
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
        match be.try_recv() {
            Ok(eredmeny) => Some(eredmeny),
            Err(TryRecvError::Empty) => {
                self.menu_olvasas = Some(be);
                None
            }
            Err(TryRecvError::Disconnected) => None,
        }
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
