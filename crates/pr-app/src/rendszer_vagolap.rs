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

/// macOS-en a fájllista még nem megy a rendszer vágólapjára, a program saját listája él.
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
        ..RendszerVagolap::default()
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
    menu_olvasas: Option<Receiver<Option<Fajlok>>>,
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
        if self.menu_olvasas.is_some() {
            return self.menu_olvasas.take();
        }
        let program = self.program.clone()?;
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

    /// A menünyitás lekérdezését indítja, ha nincs már folyamatban.
    pub(crate) fn menu_olvasast_indit(&mut self) {
        if self.menu_olvasas.is_none() {
            self.menu_olvasas = self.olvas();
        }
    }

    /// A menünyitás vágólap-eredménye, ha már megérkezett.
    pub(crate) fn menu_olvasast_felvesz(&mut self) -> Option<Option<Fajlok>> {
        let be = self.menu_olvasas.take()?;
        match be.try_recv() {
            Ok(eredmeny) => Some(eredmeny),
            Err(TryRecvError::Empty) => {
                self.menu_olvasas = Some(be);
                None
            }
            Err(TryRecvError::Disconnected) => Some(None),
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
pub(crate) mod tesztek {
    use std::path::Path;

    use super::*;

    fn sh(parancs: String) -> Program {
        Program::uj("sh", &["-c", &parancs])
    }

    /// Fájlba író és fájlból olvasó hamis vágólap: ugyanazt a programsort használja, mint a
    /// valódi, a rendszer vágólapja nélkül.
    pub(crate) fn hamis_vagolap(fajl: &Path) -> RendszerVagolap {
        let fajl = fajl.display();
        RendszerVagolap {
            szoveg: vec![sh(format!("cat > '{fajl}'"))],
            kep: vec![sh(format!("cat > '{fajl}'"))],
            fajl_iras: vec![sh(format!("cat > '{fajl}'"))],
            fajl_olvasas: vec![Olvaso {
                tipusok: Some(sh(format!(
                    "test -s '{fajl}' && echo {FAJL_TIPUS} || {{ printf 'Nothing is copied\\n' >&2; exit 1; }}"
                ))),
                tartalom: sh(format!("cat '{fajl}'")),
            }],
            urites: vec![sh(format!(": > '{fajl}'"))],
            url_lista: true,
        }
    }

    fn probamappa(nev: &str) -> Result<PathBuf, String> {
        let mappa = std::env::temp_dir().join(format!("picarust-{nev}-{}", std::process::id()));
        std::fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
        Ok(mappa)
    }

    #[test]
    fn a_hibakodos_program_utan_a_kovetkezo_jon() -> Result<(), String> {
        let mappa = probamappa("vagolap-hibakod")?;
        let cel = mappa.join("kapott");
        let programok = [
            Program::uj("picarust-nincs-ilyen-program", &[]),
            sh("cat > /dev/null; exit 3".to_owned()),
            sh(format!("cat > '{}'", cel.display())),
        ];
        sorban(&programok, "Őszi kép".as_bytes()).map_err(|hiba| hiba.to_string())?;
        let kapott = std::fs::read_to_string(&cel).map_err(|hiba| hiba.to_string())?;
        std::fs::remove_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
        assert_eq!(kapott, "Őszi kép");
        Ok(())
    }

    #[test]
    fn ha_minden_program_hibazik_a_hivo_megtudja() {
        let programok = [sh("exit 1".to_owned())];
        let hiba = sorban(&programok, b"x").map_err(|hiba| hiba.to_string());
        assert!(
            hiba.as_ref().is_err_and(|hiba| hiba.contains("hibakóddal")),
            "{hiba:?}"
        );
    }

    #[test]
    fn az_ures_vagolap_hibakodos_olvasasa_ures_listat_ad() {
        for hibaszoveg in [
            "Nothing is copied",
            "No selection",
            "Error: target TARGETS not available",
        ] {
            let vagolap = RendszerVagolap {
                fajl_olvasas: vec![Olvaso {
                    tipusok: Some(sh(format!("printf '%s\\n' '{hibaszoveg}' >&2; exit 1"))),
                    tartalom: sh("exit 9".to_owned()),
                }],
                ..RendszerVagolap::default()
            };

            assert_eq!(vagolap.fajlok_olvas(), Some((Vec::new(), false)));
        }
    }

    /// Hibás olvasás után a másolt lista nem veszhet el: a hiba nem üres vágólap.
    #[test]
    fn a_hibas_olvasas_nem_ures_vagolap_es_a_kovetkezo_olvaso_jon() {
        let hibas = || Olvaso {
            tipusok: Some(sh("echo 'nincs kijelző' >&2; exit 1".to_owned())),
            tartalom: sh("exit 9".to_owned()),
        };
        let jo = Olvaso {
            tipusok: None,
            tartalom: sh("printf 'copy\nfile:///a.jpg'".to_owned()),
        };
        let olvasott = |fajl_olvasas| {
            RendszerVagolap {
                fajl_olvasas,
                ..RendszerVagolap::default()
            }
            .fajlok_olvas()
        };
        assert_eq!(olvasott(vec![hibas()]), None);
        assert_eq!(
            olvasott(vec![hibas(), jo]),
            Some((vec![PathBuf::from("/a.jpg")], false))
        );
    }

    #[test]
    fn az_olvaso_segedprogram_c_teruleti_beallitast_kap() -> Result<(), String> {
        let program = sh("printf '%s' \"$LC_ALL\"".to_owned());
        let kapott = kimenet(&program, "").map_err(|hiba| hiba.to_string())?;

        assert_eq!(String::from_utf8_lossy(&kapott), "C");
        Ok(())
    }

    #[test]
    fn a_fajllista_ekezetes_uttal_is_oda_vissza_ugyanaz() -> Result<(), String> {
        let mappa = probamappa("vagolap-lista")?;
        let kep = mappa.join("Nyári kép #1.jpg");
        std::fs::write(&kep, b"kep").map_err(|hiba| hiba.to_string())?;
        let vagolap = hamis_vagolap(&mappa.join("vagolap"));
        vagolap
            .fajlok_ir(&[kep.clone(), mappa.join("nincs.jpg")], true)
            .map_err(|hiba| hiba.to_string())?;
        let nyers =
            std::fs::read_to_string(mappa.join("vagolap")).map_err(|hiba| hiba.to_string())?;
        let olvasott = vagolap.fajlok_olvas();
        vagolap.urit().map_err(|hiba| hiba.to_string())?;
        let urites_utan = vagolap.fajlok_olvas();
        std::fs::remove_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
        assert!(nyers.starts_with("cut\nfile://"), "{nyers}");
        // a PicasaPy `QUrl.toString()` alakja: a `#` kódolt, a szóköz és az ékezet marad
        assert!(nyers.ends_with("/Nyári kép %231.jpg"), "{nyers}");
        assert_eq!(olvasott, Some((vec![kep], true)));
        assert_eq!(urites_utan, Some((Vec::new(), false)));
        Ok(())
    }

    #[test]
    fn az_url_lista_jelzes_nelkul_masolas() {
        let (utak, vagas) = fajllista("# megjegyzés\r\nfile:///k%C3%A9p.jpg\r\nhttp://x/y\r\n");
        assert_eq!(utak, [PathBuf::from("/kép.jpg")]);
        assert!(!vagas);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linuxon_a_fajlvagolap_segedek_egy_tipust_kinalnak() {
        let rendszer = rendszer_programjai();
        assert_eq!(rendszer.fajl_iras.len(), 2);
        assert!(rendszer.fajl_iras.iter().all(|program| {
            program
                .argumentumok
                .iter()
                .any(|argumentum| argumentum == "x-special/gnome-copied-files")
        }));
    }
}
