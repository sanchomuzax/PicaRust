//! A Ctrl+Alt felugró előnézet (#1015): a kijelölt, a nézőben a nézett kép, legfeljebb
//! 1200x760 képpontban, háttérszálon dekódolva (PicasaPy `LightboxFeedHoverPreview.qml`).
//! A PicasaPy itt az EXIF-tájolást nem alkalmazza; mi a rácshoz és a nagyítóhoz hasonlóan igen.
use crate::beallitas_tar::{logikai_ertek, BeallitasIro};
use crate::felulet::racs_felulet::nagyito::video_fajl;
use crate::felulet_generalt::RacsElonezetAllapot;
use crate::mappalista_nezet::TaroltErtek;
use crate::racsmodell::Allapot;
use crate::AppWindow;
use image::imageops::FilterType;
use image::RgbImage;
use pr_thumbs::belyegkep::dekodol_tajolva;
use slint::winit_030::winit;
use slint::{ComponentHandle, Image, Rgb8Pixel, SharedPixelBuffer, Timer, TimerMode};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Duration;

/// A saját kapcsoló kulcsa (PicasaPy `view/enableHover`).
pub(crate) const KULCS_ELONEZET: &str = "view/enableHover";
/// A kép legnagyobb mérete a felugró ablakban, és körülötte a margó (PicasaPy).
const LEGNAGYOBB: (u32, u32) = (1200, 760);
const MARGO: u32 = 12;

#[derive(Clone, PartialEq)]
struct Cel {
    ut: PathBuf,
    meret: u64,
    mtime_ns: i128,
    /// Ekkora helyre kell férnie: a PicasaPy kerete, kisebb ablakban az ablak.
    hely: (u32, u32),
}

struct Keres {
    sorszam: u64,
    cel: Cel,
}

struct Valasz {
    sorszam: u64,
    kep: Option<RgbImage>,
}

/// Az előnézet képpontmérete: arányosan a helyre kicsinyít, nagyítani sosem nagyít.
fn elonezet_meret((szel, mag): (u32, u32), (hely_szel, hely_mag): (u32, u32)) -> (u32, u32) {
    let (szel, mag) = (f64::from(szel.max(1)), f64::from(mag.max(1)));
    let lepteke = (f64::from(hely_szel) / szel)
        .min(f64::from(hely_mag) / mag)
        .min(1.0);
    let kerek = |oldal: f64| (oldal * lepteke).round().max(1.0) as u32;
    (kerek(szel), kerek(mag))
}

fn betolt(cel: &Cel) -> Option<RgbImage> {
    let kep = dekodol_tajolva(&cel.ut, u16::MAX).ok()?;
    let (szel, mag) = elonezet_meret(kep.dimensions(), cel.hely);
    if (szel, mag) == kep.dimensions() {
        return Some(kep);
    }
    Some(image::imageops::resize(
        &kep,
        szel,
        mag,
        FilterType::Triangle,
    ))
}

/// A legutóbbi kérést szolgálja ki; az utolsó képet megtartja az újabb lenyomáshoz.
fn szal(keresek: Receiver<Keres>, valaszok: Sender<Valasz>) {
    let mut tarolt: Option<(Cel, RgbImage)> = None;
    while let Ok(mut keres) = keresek.recv() {
        while let Ok(ujabb) = keresek.try_recv() {
            keres = ujabb;
        }
        if tarolt.as_ref().is_none_or(|(cel, _)| *cel != keres.cel) {
            tarolt = betolt(&keres.cel).map(|kep| (keres.cel.clone(), kep));
        }
        let valasz = Valasz {
            sorszam: keres.sorszam,
            kep: tarolt.as_ref().map(|(_, kep)| kep.clone()),
        };
        if valaszok.send(valasz).is_err() {
            return;
        }
    }
}

/// A megmutatandó kép: a nézőben a nézett, a rácsban a fókuszkép. Videónak nincs. A Ctrl+kattintással
/// levett kép is fókuszkép marad (PicasaPy `MainLibrarySelectionState.qml`, `handleThumbClick`).
fn cel(app: &AppWindow, allapot: &Allapot, fokuszalt: i32) -> Option<Cel> {
    let id = if app.get_nezo_nyitva() {
        allapot.nezett?
    } else {
        usize::try_from(fokuszalt).ok()?
    };
    let foto = allapot.fotok.get(id)?;
    if video_fajl(&foto.ut) {
        return None;
    }
    let ablak = app.window();
    let meret = ablak.size().to_logical(ablak.scale_factor());
    let hely = |legnagyobb: u32, oldal: f32| {
        legnagyobb
            .min((oldal as u32).saturating_sub(2 * MARGO))
            .max(1)
    };
    Some(Cel {
        ut: foto.ut.clone(),
        meret: foto.meret,
        mtime_ns: foto.mtime_ns,
        hely: (
            hely(LEGNAGYOBB.0, meret.width),
            hely(LEGNAGYOBB.1, meret.height),
        ),
    })
}

fn mutat(app: &AppWindow, kep: &RgbImage) {
    let puffer =
        SharedPixelBuffer::<Rgb8Pixel>::clone_from_slice(kep.as_raw(), kep.width(), kep.height());
    let allapot = app.global::<RacsElonezetAllapot>();
    allapot.set_kep(Image::from_rgb8(puffer));
    allapot.set_kep_kesz(true);
}

/// A kép kérése és a saját kapcsoló bekötése.
pub(crate) fn bekot(
    app: &AppWindow,
    allapot: &Rc<RefCell<Allapot>>,
    iro: Option<Rc<BeallitasIro>>,
) {
    let (ki, be) = channel::<Keres>();
    let (valasz_ki, valasz_be) = channel::<Valasz>();
    std::thread::spawn(move || szal(be, valasz_ki));
    let valasz_be = Rc::new(valasz_be);
    let sorszam = Rc::new(Cell::new(0_u64));
    // amíg ugyanaz a kép kell, nincs új kérés, az előnézet nem villan
    let kert: RefCell<Option<Cel>> = RefCell::default();
    let idozito = Rc::new(Timer::default());
    let gyenge = app.as_weak();
    let allapot = Rc::clone(allapot);
    app.global::<RacsElonezetAllapot>()
        .on_kerve(move |kell, fokuszalt| {
            let Some(app) = gyenge.upgrade() else { return };
            let uj = kell
                .then(|| cel(&app, &*allapot.try_borrow().ok()?, fokuszalt))
                .flatten();
            if *kert.borrow() == uj {
                return;
            }
            kert.replace(uj.clone());
            sorszam.set(sorszam.get() + 1);
            let felulet = app.global::<RacsElonezetAllapot>();
            felulet.set_kep_kesz(false);
            felulet.set_kep(Image::default());
            let Some(cel) = uj else {
                idozito.stop();
                return;
            };
            let _ = ki.send(Keres {
                sorszam: sorszam.get(),
                cel,
            });
            let (gyenge, valasz_be, sorszam) =
                (gyenge.clone(), Rc::clone(&valasz_be), Rc::clone(&sorszam));
            let leallo = Rc::downgrade(&idozito);
            idozito.start(TimerMode::Repeated, Duration::from_millis(20), move || {
                for valasz in valasz_be.try_iter() {
                    if valasz.sorszam != sorszam.get() {
                        continue;
                    }
                    if let (Some(app), Some(kep)) = (gyenge.upgrade(), &valasz.kep) {
                        mutat(&app, kep);
                    }
                    if let Some(idozito) = leallo.upgrade() {
                        idozito.stop();
                    }
                }
            });
        });
    let gyenge = app.as_weak();
    app.global::<RacsElonezetAllapot>()
        .on_kapcsolo_kerve(move |be| {
            if let Some(app) = gyenge.upgrade() {
                app.global::<RacsElonezetAllapot>().set_engedelyezve(be);
            }
            if let Some(iro) = &iro {
                iro.ment(vec![(KULCS_ELONEZET, TaroltErtek::Logikai(be))]);
            }
        });
}

/// A saját kapcsoló az induló beállításból; hiányzó vagy hibás értéknél bekapcsolt.
pub(crate) fn indulo_beallitas(app: &AppWindow, ertek: Option<&str>) {
    app.global::<RacsElonezetAllapot>()
        .set_engedelyezve(logikai_ertek(ertek, true));
}

/// Az ablak szintjén is követi az elengedést: fókuszvesztéskor a felengedés másik ablakba érkezik,
/// egy közben megnyílt párbeszéd pedig elnyelheti, és az előnézet fölötte ragadna.
pub(crate) fn ablakesemeny(app: &AppWindow, esemeny: &winit::event::WindowEvent) {
    let (ctrl, alt) = match esemeny {
        winit::event::WindowEvent::Focused(false) => (false, false),
        winit::event::WindowEvent::ModifiersChanged(gombok) => {
            (gombok.state().control_key(), gombok.state().alt_key())
        }
        _ => return,
    };
    let allapot = app.global::<RacsElonezetAllapot>();
    // csak az elengedést veszi át: lenyomni a billentyű eseménye tud, mert az AltGr nem Alt
    allapot.set_ctrl(allapot.get_ctrl() && ctrl);
    allapot.set_alt(allapot.get_alt() && alt);
}

#[cfg(test)]
mod tesztek {
    use super::elonezet_meret;

    #[test]
    fn a_meret_aranyosan_kicsinyit_de_sosem_nagyit() -> Result<(), String> {
        let keret = (1200, 760);
        // a futó PicasaPy mért méretei; a 900x600-as EXIF 6-os kép állva 600x900
        for (kep, vart) in [
            ((320, 160), (320, 160)),
            ((800, 500), (800, 500)),
            ((1600, 900), (1200, 675)),
            ((600, 900), (507, 760)),
            ((1, 4000), (1, 760)),
        ] {
            let kapott = elonezet_meret(kep, keret);
            if kapott != vart {
                return Err(format!("{kep:?}: {kapott:?}, várt {vart:?}"));
            }
        }
        // a PicasaPy keretnél kisebb ablakban az ablakba fér
        let kapott = elonezet_meret((1600, 900), (976, 656));
        if kapott != (976, 549) {
            return Err(format!("kis ablakban {kapott:?}"));
        }
        Ok(())
    }
}
