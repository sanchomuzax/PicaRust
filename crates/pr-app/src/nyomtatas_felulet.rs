//! A Nyomtatás párbeszéd kezelője (#982). A fájlválasztó, a dekódolás és
//! a PDF létrehozása munkásszálon fut; az ablak csak kész előnézeti pixeleket kap.

use crate::felulet::Kezelo;
use crate::nyomtatas::{self, Illesztes, Meret};
use crate::racsmodell::Allapot;
use crate::{AppWindow, NyomtatasAllapot};
use image::RgbImage;
use slint::{ComponentHandle, Image, Rgb8Pixel, SharedPixelBuffer};
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

/// A PDF-választó; a próbák valódi fájlútvonallal helyettesítik.
pub(crate) type PdfValaszto = Arc<dyn Fn() -> Result<Option<PathBuf>, String> + Send + Sync>;

#[derive(Default)]
struct Keresek {
    elonezet: Option<Keresett<Result<Vec<RgbImage>, String>>>,
    lap_elonezet: Option<Keresett<Option<RgbImage>>>,
    valaszto: Option<Keresett<Result<Option<PathBuf>, String>>>,
    nyomtatas: Option<Keresett<Result<(), String>>>,
}

struct Keresett<T> {
    generacio: u64,
    be: Receiver<T>,
}

struct Kozos {
    allapot: Rc<RefCell<Allapot>>,
    fotok: RefCell<Vec<PathBuf>>,
    elonezeti_kepek: RefCell<Vec<RgbImage>>,
    keresek: RefCell<Keresek>,
    generacio: Cell<u64>,
    elonezet_verzio: Cell<u64>,
    pdf_munkasok: RefCell<Vec<JoinHandle<()>>>,
    valaszto: PdfValaszto,
}

/// A 50 ms-os időzített lekérdezés életben tartja a kéréseket, és a háttéreredményt a Slint szálára hozza.
pub(crate) struct Orzo {
    _idozito: slint::Timer,
    kozos: Rc<Kozos>,
}

impl Drop for Orzo {
    fn drop(&mut self) {
        self._idozito.stop();
        let munkasok = std::mem::take(&mut *self.kozos.pdf_munkasok.borrow_mut());
        for munkas in munkasok {
            let _ = munkas.join();
        }
    }
}

pub(crate) fn bekot_kezelo(app: &AppWindow, kezelo: &Kezelo) -> Orzo {
    bekot_valaszto(app, kezelo, Arc::new(rendszer_pdf_valaszto))
}

pub(crate) fn bekot_valaszto(app: &AppWindow, kezelo: &Kezelo, valaszto: PdfValaszto) -> Orzo {
    let kozos = Rc::new(Kozos {
        allapot: Rc::clone(&kezelo.allapot),
        fotok: RefCell::default(),
        elonezeti_kepek: RefCell::default(),
        keresek: RefCell::default(),
        generacio: Cell::new(0),
        elonezet_verzio: Cell::new(0),
        pdf_munkasok: RefCell::default(),
        valaszto,
    });
    let global = app.global::<NyomtatasAllapot>();
    let gyenge = app.as_weak();
    let k = Rc::clone(&kozos);
    global.on_nyitas_kerve(move || {
        if let Some(app) = gyenge.upgrade() {
            nyitas(&app, &k);
        }
    });
    let gyenge = app.as_weak();
    let k = Rc::clone(&kozos);
    global.on_pdf_tallozas_kerve(move || {
        if let Some(app) = gyenge.upgrade() {
            pdf_tallozas(&app, &k);
        }
    });
    let gyenge = app.as_weak();
    let k = Rc::clone(&kozos);
    global.on_nyomtatas_kerve(move || {
        if let Some(app) = gyenge.upgrade() {
            nyomtatas_inditasa(&app, &k);
        }
    });
    let gyenge = app.as_weak();
    let k = Rc::clone(&kozos);
    global.on_allapot_valtozott(move || {
        if let Some(app) = gyenge.upgrade() {
            elonezet_frissit(&app, &k);
        }
    });
    let idozito = slint::Timer::default();
    let gyenge_idozito = app.as_weak();
    let idozito_kozos = Rc::clone(&kozos);
    idozito.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(50),
        move || {
            if let Some(app) = gyenge_idozito.upgrade() {
                valaszokat_feldolgoz(&app, &idozito_kozos);
            }
        },
    );
    Orzo {
        _idozito: idozito,
        kozos,
    }
}

fn kijelolt_utak(app: &AppWindow, allapot: &Allapot) -> Vec<PathBuf> {
    let kijeloles = if app.get_nezo_nyitva() {
        allapot.nezo_celkep_ut().into_iter().collect::<Vec<_>>()
    } else {
        allapot.kijelolt_utak_valasztas_szerint()
    };
    nyomtatando_utak(&crate::keptalca::felulet::talca_utak(), &kijeloles)
}

fn nyomtatando_utak(talca: &[PathBuf], kijeloles: &[PathBuf]) -> Vec<PathBuf> {
    if talca.is_empty() {
        kijeloles.to_vec()
    } else {
        talca.to_vec()
    }
}

fn nyitas(app: &AppWindow, kozos: &Kozos) {
    let fotok = kijelolt_utak(app, &kozos.allapot.borrow());
    if fotok.is_empty() || app.global::<NyomtatasAllapot>().get_nyitva() {
        return;
    }
    let generacio = kozos.generacio.get().wrapping_add(1);
    kozos.generacio.set(generacio);
    kozos
        .elonezet_verzio
        .set(kozos.elonezet_verzio.get().wrapping_add(1));
    *kozos.fotok.borrow_mut() = fotok.clone();
    kozos.elonezeti_kepek.borrow_mut().clear();
    let fotok_db = fotok.len();
    let elonezet_fotok = fotok.clone();
    let (ki, be) = mpsc::channel();
    std::thread::spawn(move || {
        let eredmeny = elonezet_fotok
            .iter()
            .map(|ut| nyomtatas::elonezet(ut))
            .collect::<Result<Vec<_>, _>>();
        let _ = ki.send(eredmeny);
    });
    kozos.keresek.borrow_mut().elonezet = Some(Keresett { generacio, be });
    let global = app.global::<NyomtatasAllapot>();
    global.set_fotok_db(fotok_db as i32);
    global.set_peldany(1);
    global.set_meret_index(4);
    global.set_lapkitolto(true);
    global.set_elonezet_index(0);
    global.set_pdf_ut("".into());
    global.set_hiba("".into());
    global.set_fut(false);
    global.set_elonezet(Image::default());
    global.set_lap_db(nyomtatas::lapszam(fotok.len(), 1, Meret::TeljesOldal) as i32);
    global.set_nyitva(true);
}

fn pdf_tallozas(app: &AppWindow, kozos: &Kozos) {
    if kozos.keresek.borrow().valaszto.is_some() {
        return;
    }
    let valaszto = Arc::clone(&kozos.valaszto);
    let generacio = kozos.generacio.get();
    let (ki, be) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = ki.send(valaszto());
    });
    kozos.keresek.borrow_mut().valaszto = Some(Keresett { generacio, be });
    app.global::<NyomtatasAllapot>().set_fut(true);
}

fn nyomtatas_inditasa(app: &AppWindow, kozos: &Kozos) {
    let allapot = app.global::<NyomtatasAllapot>();
    if allapot.get_fut() || allapot.get_pdf_ut().is_empty() || kozos.fotok.borrow().is_empty() {
        return;
    }
    let cel = PathBuf::from(allapot.get_pdf_ut().as_str());
    let fotok = kozos.fotok.borrow().clone();
    let peldany = usize::try_from(allapot.get_peldany())
        .unwrap_or(1)
        .clamp(1, 99);
    let meret = Meret::index(allapot.get_meret_index());
    let illesztes = if allapot.get_lapkitolto() {
        Illesztes::Lapkitolto
    } else {
        Illesztes::TeljesKep
    };
    let generacio = kozos.generacio.get();
    let (ki, be) = mpsc::channel();
    let munkas = std::thread::spawn(move || {
        let _ = ki.send(nyomtatas::pdf_iras(&cel, &fotok, peldany, meret, illesztes));
    });
    kozos.pdf_munkasok.borrow_mut().push(munkas);
    kozos.keresek.borrow_mut().nyomtatas = Some(Keresett { generacio, be });
    allapot.set_fut(true);
    allapot.set_hiba("".into());
}

fn elonezet_frissit(app: &AppWindow, kozos: &Kozos) {
    let global = app.global::<NyomtatasAllapot>();
    let meret = Meret::index(global.get_meret_index());
    let peldany = usize::try_from(global.get_peldany())
        .unwrap_or(1)
        .clamp(1, 99);
    let lap_db = nyomtatas::lapszam(kozos.fotok.borrow().len(), peldany, meret);
    let index = usize::try_from(global.get_elonezet_index())
        .unwrap_or(0)
        .min(lap_db.saturating_sub(1));
    global.set_lap_db(lap_db as i32);
    global.set_elonezet_index(index as i32);
    let fotok = kozos.elonezeti_kepek.borrow().clone();
    if fotok.is_empty() {
        global.set_elonezet(Image::default());
        return;
    }
    let illesztes = if global.get_lapkitolto() {
        Illesztes::Lapkitolto
    } else {
        Illesztes::TeljesKep
    };
    let verziok = kozos.elonezet_verzio.get().wrapping_add(1);
    kozos.elonezet_verzio.set(verziok);
    let (ki, be) = mpsc::channel();
    std::thread::spawn(move || {
        let kep = nyomtatas::lap_elonezet(
        &fotok,
        peldany,
        meret,
        illesztes,
        index,
        );
        let _ = ki.send(kep);
    });
    kozos.keresek.borrow_mut().lap_elonezet = Some(Keresett {
        generacio: verziok,
        be,
    });
}

fn slint_kep(kep: &RgbImage) -> Image {
    Image::from_rgb8(SharedPixelBuffer::<Rgb8Pixel>::clone_from_slice(
        kep.as_raw(),
        kep.width(),
        kep.height(),
    ))
}

fn valaszokat_feldolgoz(app: &AppWindow, kozos: &Kozos) {
    let global = app.global::<NyomtatasAllapot>();
    let generacio = kozos.generacio.get();
    let elonezet = kozos.keresek.borrow_mut().elonezet.take();
    if let Some(keres) = elonezet {
        if keres.generacio == generacio {
            match keres.be.try_recv() {
                Ok(Ok(kepek)) => {
                    *kozos.elonezeti_kepek.borrow_mut() = kepek;
                    elonezet_frissit(app, kozos);
                }
                Ok(Err(hiba)) => global.set_hiba(hiba.into()),
                Err(TryRecvError::Empty) => {
                    kozos.keresek.borrow_mut().elonezet = Some(keres)
                }
                Err(TryRecvError::Disconnected) => {
                    global.set_hiba("Az előnézet megszakadt.".into())
                }
            }
        }
    }
    let lap_elonezet = kozos.keresek.borrow_mut().lap_elonezet.take();
    if let Some(keres) = lap_elonezet {
        if keres.generacio == kozos.elonezet_verzio.get() {
            match keres.be.try_recv() {
                Ok(Some(kep)) => global.set_elonezet(slint_kep(&kep)),
                Ok(None) => global.set_elonezet(Image::default()),
                Err(TryRecvError::Empty) => {
                    kozos.keresek.borrow_mut().lap_elonezet = Some(keres)
                }
                Err(TryRecvError::Disconnected) => {
                    global.set_hiba("Az előnézet rajzolása megszakadt.".into())
                }
            }
        }
    }
    let valaszto = kozos.keresek.borrow_mut().valaszto.take();
    if let Some(keres) = valaszto {
        if keres.generacio == generacio {
            match keres.be.try_recv() {
                Ok(Ok(Some(ut))) => global.set_pdf_ut(ut.to_string_lossy().into_owned().into()),
                Ok(Ok(None)) => {}
                Ok(Err(hiba)) => global.set_hiba(hiba.into()),
                Err(TryRecvError::Empty) => {
                    kozos.keresek.borrow_mut().valaszto = Some(keres)
                }
                Err(TryRecvError::Disconnected) => {
                    global.set_hiba("A fájlválasztó megszakadt.".into())
                }
            }
            if kozos.keresek.borrow().valaszto.is_none() {
                global.set_fut(false);
            }
        }
    }
    let nyomtatas = kozos.keresek.borrow_mut().nyomtatas.take();
    if let Some(keres) = nyomtatas {
        if keres.generacio == generacio {
            match keres.be.try_recv() {
                Ok(Ok(())) => {
                    global.set_fut(false);
                    global.set_nyitva(false);
                }
                Ok(Err(hiba)) => {
                    global.set_fut(false);
                    global.set_hiba(hiba.into());
                }
                Err(TryRecvError::Empty) => {
                    kozos.keresek.borrow_mut().nyomtatas = Some(keres)
                }
                Err(TryRecvError::Disconnected) => {
                    global.set_fut(false);
                    global.set_hiba("A PDF készítése megszakadt.".into());
                }
            }
        }
    }
    bevart_pdf_munkasok(kozos);
}

fn bevart_pdf_munkasok(kozos: &Kozos) {
    let keszek = {
        let mut munkasok = kozos.pdf_munkasok.borrow_mut();
        let mut keszek = Vec::new();
        let mut futok = Vec::new();
        for munkas in std::mem::take(&mut *munkasok) {
            if munkas.is_finished() {
                keszek.push(munkas);
            } else {
                futok.push(munkas);
            }
        }
        *munkasok = futok;
        keszek
    };
    for munkas in keszek {
        let _ = munkas.join();
    }
}

fn rendszer_pdf_valaszto() -> Result<Option<PathBuf>, String> {
    #[cfg(windows)]
    let output = {
        let script = "$ErrorActionPreference='Stop'; try { [Console]::OutputEncoding=New-Object System.Text.UTF8Encoding $false; Add-Type -AssemblyName System.Windows.Forms; $d=New-Object System.Windows.Forms.SaveFileDialog; $d.Title='Válassza ki a célfájlt'; $d.Filter='PDF-dokumentumok (*.pdf)|*.pdf'; $d.DefaultExt='pdf'; $d.AddExtension=$true; $d.OverwritePrompt=$false; $d.FileName='nyomtatas.pdf'; if($d.ShowDialog() -eq 'OK'){ [Console]::Out.Write($d.FileName) } } catch { [Console]::Error.WriteLine($_); exit 2 }";
        let mut command = std::process::Command::new("powershell.exe");
        command.args(["-NoProfile", "-STA", "-Command", script]);
        std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000);
        command.output().map_err(|hiba| hiba.to_string())?
    };
    #[cfg(target_os = "macos")]
    let output = std::process::Command::new("osascript")
        .args([
            "-e",
            "try",
            "-e",
            "POSIX path of (choose file name with prompt \"Válassza ki a célfájlt\" default name \"nyomtatas.pdf\")",
            "-e",
            "on error number -128",
            "-e",
            "return \"\"",
            "-e",
            "end try",
        ])
        .output()
        .map_err(|hiba| hiba.to_string())?;
    #[cfg(all(unix, not(target_os = "macos")))]
    let output = match std::process::Command::new("zenity")
        .args([
            "--file-selection",
            "--save",
            "--title=Válassza ki a célfájlt",
            "--file-filter=PDF-dokumentumok (*.pdf) | *.pdf",
            "--filename=nyomtatas.pdf",
        ])
        .output()
    {
        Err(hiba) if hiba.kind() == std::io::ErrorKind::NotFound => {
            std::process::Command::new("kdialog")
                .args([
                    "--getsavefilename",
                    "nyomtatas.pdf",
                    "*.pdf|PDF-dokumentumok (*.pdf)",
                    "--title",
                    "Válassza ki a célfájlt",
                ])
                .output()
                .map_err(|hiba| format!("a zenity és a kdialog sem érhető el: {hiba}"))?
        }
        eredmeny => eredmeny.map_err(|hiba| hiba.to_string())?,
    };
    match output.status.code() {
        Some(0) => {
            let ut = String::from_utf8_lossy(&output.stdout)
                .trim_matches(['\u{feff}', '\r', '\n'])
                .to_owned();
            if ut.is_empty() {
                return Ok(None);
            }
            let ut = vegleges_pdf_ut(PathBuf::from(ut));
            if ut.exists() && !feluliras_megerositese(&ut)? {
                return Ok(None);
            }
            Ok(Some(ut))
        }
        Some(1) if output.stderr.is_empty() => Ok(None),
        kod => Err(String::from_utf8_lossy(&output.stderr)
            .trim()
            .lines()
            .last()
            .map(str::to_owned)
            .unwrap_or_else(|| format!("a fájlválasztó kilépési kódja: {kod:?}"))),
    }
}

fn vegleges_pdf_ut(ut: PathBuf) -> PathBuf {
    if ut.extension().is_none() {
        ut.with_extension("pdf")
    } else {
        ut
    }
}

fn feluliras_megerositese(ut: &Path) -> Result<bool, String> {
    #[cfg(windows)]
    let output = {
        let mut command = std::process::Command::new("powershell.exe");
        command
            .args([
                "-NoProfile",
                "-STA",
                "-Command",
                "Add-Type -AssemblyName System.Windows.Forms; $r=[System.Windows.Forms.MessageBox]::Show(\"A fájl már létezik:`n$env:PICARUST_PDF_PATH`nFelülírja?\", 'PicaRust', 'YesNo', 'Question'); if($r -eq 'Yes'){ exit 0 } else { exit 1 }",
            ])
            .env("PICARUST_PDF_PATH", ut);
        std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000);
        command.output().map_err(|hiba| hiba.to_string())?
    };
    #[cfg(target_os = "macos")]
    let output = std::process::Command::new("osascript")
        .args([
            "-e",
            "on run argv",
            "-e",
            "try",
            "-e",
            "set felelet to display dialog \"A fájl már létezik: \" & (item 1 of argv) & \". Felülírja?\" buttons {\"Mégse\", \"Felülírás\"} default button \"Felülírás\"",
            "-e",
            "return button returned of felelet",
            "-e",
            "on error number -128",
            "-e",
            "return \"Mégse\"",
            "-e",
            "end try",
            "-e",
            "end run",
            "--",
        ])
        .arg(ut)
        .output()
        .map_err(|hiba| hiba.to_string())?;
    #[cfg(all(unix, not(target_os = "macos")))]
    let output = {
        let kerdes = format!("A fájl már létezik:\n{}\nFelülírja?", ut.display());
        match std::process::Command::new("zenity")
            .args([
                "--question",
                "--title=PDF felülírása",
                "--ok-label=Felülírás",
                "--cancel-label=Mégse",
                "--text",
                &kerdes,
            ])
            .output()
        {
            Err(hiba) if hiba.kind() == std::io::ErrorKind::NotFound => {
                std::process::Command::new("kdialog")
                    .args(["--yesno", &kerdes, "--title", "PDF felülírása"])
                    .output()
                    .map_err(|hiba| format!("a zenity és a kdialog sem érhető el: {hiba}"))?
            }
            eredmeny => eredmeny.map_err(|hiba| hiba.to_string())?,
        }
    };
    match output.status.code() {
        Some(0) if cfg!(target_os = "macos") => {
            Ok(String::from_utf8_lossy(&output.stdout).trim() == "Felülírás")
        }
        Some(0) => Ok(true),
        Some(1) if output.stderr.is_empty() => Ok(false),
        kod => Err(String::from_utf8_lossy(&output.stderr)
            .trim()
            .lines()
            .last()
            .map(str::to_owned)
            .unwrap_or_else(|| format!("a felülírás-kérdés kilépési kódja: {kod:?}"))),
    }
}

#[cfg(test)]
#[path = "nyomtatas_felulet_tesztek.rs"]
mod tesztek;
