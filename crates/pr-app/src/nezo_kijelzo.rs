//! A nézőben kirajzolt kép a képterület fizikai méretében (#627).
//!
//! A Slint szoftveres rajzolója a képet simítás nélkül, a legközelebbi képpont
//! szerint méretezi: az `image-rendering: smooth` beállítást nem követi (Slint
//! 1.14.1, `software_renderer/draw_functions.rs`, slint-ui/slint#12799). Ha a
//! kép mérete eltér a kirajzolt mérettől, az élek recések lesznek. Ezért a
//! kirajzolt kép háromszögszűrővel pontosan akkorára készül, amekkora helyet a
//! képterületen kap, és a rajzoló 1:1-ben másolja.

use std::cell::{Cell, RefCell};
use std::sync::mpsc::{self, Receiver, Sender};

use image::imageops::FilterType;
use image::RgbImage;
use pr_thumbs::belyegkep::Pixelek;
use slint::{ComponentHandle, Image, Rgb8Pixel, SharedPixelBuffer, SharedString};

use crate::munkasok::Eredmeny;
use crate::racsmodell::kep_slintbe;
use crate::AppWindow;

thread_local! {
    /// Az utolsó kérés sorszáma a felület szálán: csak a legutóbbi eredmény kerül ki.
    static SORSZAM: Cell<u64> = const { Cell::new(0) };
    /// A kirajzolt kép forrása: a fotó útja és a kép mérete.
    static FORRAS: RefCell<(SharedString, u32, u32)> = RefCell::default();
}

struct Munka {
    sorszam: u64,
    kep: SharedPixelBuffer<Rgb8Pixel>,
    doboz: (u32, u32),
}

/// A képterület fizikai mérete a logikai méretből, lefelé kerekítve. A tört
/// logikai ablakméretből (például 1001 képpont 1,5-ös aránynál) visszaszorzott
/// érték lebegőpontos hibája miatt 538,99997 is lehet: a tűrés ezt 539-nek veszi.
pub(crate) fn fizikai_doboz(szel: f32, mag: f32, scale_factor: f32) -> (u32, u32) {
    let arany = if scale_factor.is_finite() && scale_factor > 0.0 {
        scale_factor
    } else {
        1.0
    };
    let fizikai = |hossz: f32| (hossz.max(0.0) * arany + 0.01).floor() as u32;
    (fizikai(szel), fizikai(mag))
}

/// A kép mérete arányosan a dobozba illesztve, kicsinyítve vagy nagyítva,
/// ahogy a felület `image-fit: contain` beállítása is illeszti.
pub(crate) fn illesztett(kep: (u32, u32), doboz: (u32, u32)) -> (u32, u32) {
    let (kep_szel, kep_mag) = (f64::from(kep.0.max(1)), f64::from(kep.1.max(1)));
    let skala = (f64::from(doboz.0) / kep_szel).min(f64::from(doboz.1) / kep_mag);
    let oldal = |hossz: f64, hatar: u32| ((hossz * skala).round() as u32).clamp(1, hatar.max(1));
    (oldal(kep_szel, doboz.0), oldal(kep_mag, doboz.1))
}

/// A kirajzolandó kép: a forrás a dobozba illesztve, háromszögszűrővel.
pub(crate) fn elkeszit(forras: &RgbImage, doboz: (u32, u32)) -> RgbImage {
    let (szel, mag) = illesztett(forras.dimensions(), doboz);
    if (szel, mag) == forras.dimensions() {
        return forras.clone();
    }
    image::imageops::resize(forras, szel, mag, FilterType::Triangle)
}

/// Bekötéskor elindítja a háttérszálat, és a felület kérésére küldi neki a munkát.
pub(crate) fn bekot(app: &AppWindow, ki: &Sender<Eredmeny>) {
    let (munka_ki, munka_be) = mpsc::channel::<Munka>();
    let eredmeny_ki = ki.clone();
    std::thread::spawn(move || dolgozik(&munka_be, &eredmeny_ki));
    let gyenge = app.as_weak();
    app.on_nezo_kijelzo_kell(move |uj_kep| {
        if let Some(app) = gyenge.upgrade() {
            kerj(&app, &munka_ki, uj_kep);
        }
    });
}

/// Új kép vagy új képterület-méret: a kép újra elkészül. Másik fotónál vagy más
/// méretű képnél helyben, még a rajzolás előtt, így nyers, recés kép egy képkockára
/// sem látszik. Ugyanannak a fotónak a szerkesztésekor és az ablak átméretezésekor
/// a háttérszálon: addig az előző kész kép marad kint, és a húzás nem akad.
fn kerj(app: &AppWindow, munka_ki: &Sender<Munka>, uj_kep: bool) {
    let sorszam = SORSZAM.with(|s| {
        let uj = s.get().wrapping_add(1);
        s.set(uj);
        uj
    });
    let mut helyben = app.get_nezo_kijelzo().size().width == 0;
    if uj_kep {
        let meret = app.get_nezo_kep().size();
        let forras = (app.get_nezo_cim(), meret.width, meret.height);
        helyben |= FORRAS.with(|elozo| elozo.replace(forras.clone()) != forras);
    }
    let doboz = fizikai_doboz(
        app.get_nezo_kepterulet_szel(),
        app.get_nezo_kepterulet_mag(),
        app.window().scale_factor(),
    );
    let kep = app
        .get_nezo_kep()
        .to_rgb8()
        .filter(|kep| doboz.0 > 0 && doboz.1 > 0 && kep.width() > 0 && kep.height() > 0);
    let Some(kep) = kep else {
        if helyben {
            app.set_nezo_kijelzo(Image::default());
        }
        return;
    };
    let munka = Munka {
        sorszam,
        kep,
        doboz,
    };
    if !helyben {
        let _ = munka_ki.send(munka);
    } else if let Some(kesz) = kesz_kep(&munka) {
        app.set_nezo_kijelzo(kep_slintbe(&kesz));
    }
}

fn kesz_kep(munka: &Munka) -> Option<Pixelek> {
    let (szel, mag) = (munka.kep.width(), munka.kep.height());
    let forras = RgbImage::from_raw(szel, mag, munka.kep.as_bytes().to_vec())?;
    Some(Pixelek::from(elkeszit(&forras, munka.doboz)))
}

fn dolgozik(be: &Receiver<Munka>, ki: &Sender<Eredmeny>) {
    crate::prioritas::sajat_szal(crate::prioritas::ELONEZET);
    while let Ok(mut munka) = be.recv() {
        // a közben érkezett újabb kérés felülírja a régit
        while let Ok(ujabb) = be.try_recv() {
            munka = ujabb;
        }
        let Some(kep) = kesz_kep(&munka) else {
            continue;
        };
        let eredmeny = Eredmeny::NezoKijelzo {
            sorszam: munka.sorszam,
            kep,
        };
        if ki.send(eredmeny).is_err() {
            break;
        }
    }
}

/// A kész kép csak akkor kerül a felületre, ha azóta nem jött újabb kérés.
pub(crate) fn erkezett(app: &AppWindow, sorszam: u64, kep: &Pixelek) {
    if SORSZAM.with(Cell::get) == sorszam {
        app.set_nezo_kijelzo(kep_slintbe(kep));
    }
}

#[cfg(test)]
#[path = "nezo_kijelzo_tesztek.rs"]
mod tesztek;

#[cfg(test)]
#[path = "nezo_kijelzo_felulet_tesztek.rs"]
mod felulet_tesztek;
