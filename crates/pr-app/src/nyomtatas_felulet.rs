//! A Nyomtatás párbeszéd kezelője (#982). A fájlválasztó, a dekódolás és
//! a PDF létrehozása munkásszálon fut; az ablak csak kész előnézeti pixeleket kap.

use crate::felulet::Kezelo;
use crate::nyomtatas::{self, Illesztes, Meret};
use crate::racsmodell::Allapot;
use crate::{AppWindow, NyomtatasAllapot};
use image::RgbImage;
use slint::{ComponentHandle, Image, Rgb8Pixel, SharedPixelBuffer};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::Duration;

/// A PDF-választó; a próbák valódi fájlútvonallal helyettesítik.
pub(crate) type PdfValaszto = Arc<dyn Fn() -> Result<Option<PathBuf>, String> + Send + Sync>;

#[derive(Default)]
struct Keresek {
    elonezet: Option<Receiver<Result<Vec<RgbImage>, String>>>,
    valaszto: Option<Receiver<Result<Option<PathBuf>, String>>>,
    nyomtatas: Option<Receiver<Result<(), String>>>,
}

struct Kozos {
    allapot: Rc<RefCell<Allapot>>,
    fotok: RefCell<Vec<PathBuf>>,
    elonezeti_kepek: RefCell<Vec<RgbImage>>,
    keresek: RefCell<Keresek>,
    valaszto: PdfValaszto,
}

/// A 50 ms-os időzített lekérdezés életben tartja a kéréseket, és a háttéreredményt a Slint szálára hozza.
pub(crate) struct Orzo {
    _idozito: slint::Timer,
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
    idozito.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(50),
        move || {
            if let Some(app) = gyenge_idozito.upgrade() {
                valaszokat_feldolgoz(&app, &kozos);
            }
        },
    );
    Orzo { _idozito: idozito }
}

fn kijelolt_utak(app: &AppWindow, allapot: &Allapot) -> Vec<PathBuf> {
    if app.get_nezo_nyitva() {
        return allapot.nezo_celkep_ut().into_iter().collect();
    }
    allapot.kijelolt_utak_valasztas_szerint()
}

fn nyitas(app: &AppWindow, kozos: &Kozos) {
    let fotok = kijelolt_utak(app, &kozos.allapot.borrow());
    if fotok.is_empty() || app.global::<NyomtatasAllapot>().get_nyitva() {
        return;
    }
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
    kozos.keresek.borrow_mut().elonezet = Some(be);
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
    let (ki, be) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = ki.send(valaszto());
    });
    kozos.keresek.borrow_mut().valaszto = Some(be);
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
    let (ki, be) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = ki.send(nyomtatas::pdf_iras(&cel, &fotok, peldany, meret, illesztes));
    });
    kozos.keresek.borrow_mut().nyomtatas = Some(be);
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
    if let Some(kep) = nyomtatas::lap_elonezet(
        &kozos.elonezeti_kepek.borrow(),
        peldany,
        meret,
        if global.get_lapkitolto() {
            Illesztes::Lapkitolto
        } else {
            Illesztes::TeljesKep
        },
        index,
    ) {
        global.set_elonezet(slint_kep(&kep));
    }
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
    let elonezet = kozos.keresek.borrow_mut().elonezet.take();
    if let Some(be) = elonezet {
        match be.try_recv() {
            Ok(Ok(kepek)) => {
                *kozos.elonezeti_kepek.borrow_mut() = kepek;
                elonezet_frissit(app, kozos);
            }
            Ok(Err(hiba)) => global.set_hiba(hiba.into()),
            Err(TryRecvError::Empty) => kozos.keresek.borrow_mut().elonezet = Some(be),
            Err(TryRecvError::Disconnected) => global.set_hiba("Az előnézet megszakadt.".into()),
        }
    }
    let valaszto = kozos.keresek.borrow_mut().valaszto.take();
    if let Some(be) = valaszto {
        match be.try_recv() {
            Ok(Ok(Some(ut))) => global.set_pdf_ut(ut.to_string_lossy().into_owned().into()),
            Ok(Ok(None)) => {}
            Ok(Err(hiba)) => global.set_hiba(hiba.into()),
            Err(TryRecvError::Empty) => kozos.keresek.borrow_mut().valaszto = Some(be),
            Err(TryRecvError::Disconnected) => global.set_hiba("A fájlválasztó megszakadt.".into()),
        }
        if kozos.keresek.borrow().valaszto.is_none() {
            global.set_fut(false);
        }
    }
    let nyomtatas = kozos.keresek.borrow_mut().nyomtatas.take();
    if let Some(be) = nyomtatas {
        match be.try_recv() {
            Ok(Ok(())) => {
                global.set_fut(false);
                global.set_nyitva(false);
            }
            Ok(Err(hiba)) => {
                global.set_fut(false);
                global.set_hiba(hiba.into());
            }
            Err(TryRecvError::Empty) => kozos.keresek.borrow_mut().nyomtatas = Some(be),
            Err(TryRecvError::Disconnected) => {
                global.set_fut(false);
                global.set_hiba("A PDF készítése megszakadt.".into());
            }
        }
    }
}

fn rendszer_pdf_valaszto() -> Result<Option<PathBuf>, String> {
    #[cfg(windows)]
    let output = {
        let script = "$ErrorActionPreference='Stop'; try { [Console]::OutputEncoding=New-Object System.Text.UTF8Encoding $false; Add-Type -AssemblyName System.Windows.Forms; $d=New-Object System.Windows.Forms.SaveFileDialog; $d.Title='Válassza ki a célfájlt'; $d.Filter='PDF-dokumentumok (*.pdf)|*.pdf'; $d.DefaultExt='pdf'; $d.AddExtension=$true; $d.FileName='nyomtatas.pdf'; if($d.ShowDialog() -eq 'OK'){ [Console]::Out.Write($d.FileName) } } catch { [Console]::Error.WriteLine($_); exit 2 }";
        let mut command = std::process::Command::new("powershell.exe");
        command.args(["-NoProfile", "-STA", "-Command", script]);
        std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000);
        command.output().map_err(|hiba| hiba.to_string())?
    };
    #[cfg(target_os = "macos")]
    let output = std::process::Command::new("osascript")
        .args(["-e", "POSIX path of (choose file name with prompt \"Válassza ki a célfájlt\" default name \"nyomtatas.pdf\")"])
        .output()
        .map_err(|hiba| hiba.to_string())?;
    #[cfg(all(unix, not(target_os = "macos")))]
    let output = match std::process::Command::new("zenity")
        .args([
            "--file-selection",
            "--save",
            "--confirm-overwrite",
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
            let mut ut = PathBuf::from(ut);
            if ut.extension().is_none() {
                ut.set_extension("pdf");
            }
            Ok(Some(ut))
        }
        Some(1) => Ok(None),
        kod => Err(String::from_utf8_lossy(&output.stderr)
            .trim()
            .lines()
            .last()
            .map(str::to_owned)
            .unwrap_or_else(|| format!("a fájlválasztó kilépési kódja: {kod:?}"))),
    }
}
