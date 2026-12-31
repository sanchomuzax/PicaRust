//! A teljes felület újrarajzolása, amikor a rendszer eldobhatta az ablak képét (#1215).
//!
//! A rajzoló csak a változott részeket teszi ki a képernyőre. Windowson a lekicsinyített ablak
//! képe elvész, a visszaállított ablak mérete viszont nem változik, ezért a rajzoló a régi képet
//! hinné érvényesnek, és a változatlan részek helyén a mögöttes ablak látszana.

use slint::winit_030::winit::event::WindowEvent;
use slint::ComponentHandle;

use std::time::Duration;

use crate::felulet_generalt::TeljesRajzAllapot;
use crate::AppWindow;

/// A visszaállítás mozgóképe alatt kitett kép is elveszhet: ennyi idő múlva még egyszer rajzol.
const RAHAGYAS: Duration = Duration::from_millis(400);

/// Igaz, ha az esemény után az ablak korábbi képe már nem biztos, hogy megvan: visszaállításkor,
/// előtérbe kerüléskor és újra láthatóvá váláskor.
fn kep_elveszhetett(esemeny: &WindowEvent) -> bool {
    match esemeny {
        // a lekicsinyítés nulla méretet jelent, a visszaállítás a régit
        WindowEvent::Resized(meret) => meret.width > 0 && meret.height > 0,
        WindowEvent::Focused(elol) => *elol,
        WindowEvent::Occluded(takart) => !takart,
        _ => false,
    }
}

fn mindent_ujrarajzol(app: &AppWindow) {
    let allapot = app.global::<TeljesRajzAllapot>();
    allapot.set_valto(!allapot.get_valto());
}

/// Az ablak eseménye után szükség esetén mindent újrarajzoltat, azonnal és a ráhagyás után is.
pub(crate) fn ablakesemeny(app: &AppWindow, esemeny: &WindowEvent) {
    if !kep_elveszhetett(esemeny) {
        return;
    }
    mindent_ujrarajzol(app);
    let gyenge = app.as_weak();
    slint::Timer::single_shot(RAHAGYAS, move || {
        if let Some(app) = gyenge.upgrade() {
            mindent_ujrarajzol(&app);
        }
    });
}

#[cfg(test)]
mod tesztek {
    use super::*;
    use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
    use slint::winit_030::winit::dpi::PhysicalSize;
    use slint::Rgb8Pixel;

    const SZEMET: Rgb8Pixel = Rgb8Pixel {
        r: 255,
        g: 0,
        b: 255,
    };

    /// Egy képkocka a megtartott képpel dolgozó rajzolóval, ahogy a Windowson: a kirajzolt
    /// terület mérete, és a szeméttel induló kép, amelyen a ki nem rajzolt rész szemét marad.
    fn kocka(ablak: &MinimalSoftwareWindow) -> ((u32, u32), Vec<Rgb8Pixel>) {
        slint::platform::update_timers_and_animations();
        let meret = ablak.size();
        let mut kep = vec![SZEMET; (meret.width * meret.height) as usize];
        let mut rajzolt = (0, 0);
        ablak.request_redraw();
        ablak.draw_if_needed(|rajzolo| {
            rajzolo.set_repaint_buffer_type(RepaintBufferType::ReusedBuffer);
            let terulet = rajzolo
                .render(&mut kep, meret.width as usize)
                .bounding_box_size();
            rajzolt = (terulet.width, terulet.height);
        });
        (rajzolt, kep)
    }

    /// Kikényszerítve az egész ablak újra kirajzolódik, és a látvány nem változik; utána a
    /// rajzoló nyugalomban marad.
    #[test]
    fn a_kikenyszeritett_rajzolas_az_egesz_ablakot_kiteszi_1215() -> Result<(), String> {
        let (ablak, app) = crate::ures_allapot::tesztek::probaablak()?;
        let meret = ablak.size();
        let teljes = (meret.width, meret.height);
        let (elso, eredeti) = kocka(&ablak);
        assert_eq!(elso, teljes, "az első kocka a teljes ablak");
        kocka(&ablak);
        assert_eq!(kocka(&ablak).0, (0, 0), "nyugalomban nincs mit rajzolni");
        for kor in 0..2 {
            mindent_ujrarajzol(&app);
            let (rajzolt, kep) = kocka(&ablak);
            assert_eq!(rajzolt, teljes, "{kor}. kör");
            assert!(kep == eredeti, "{kor}. kör: a látvány megváltozott");
            assert_eq!(kocka(&ablak).0, (0, 0), "{kor}. kör után nyugalom");
        }
        Ok(())
    }

    /// A visszaállítás azonnal és a ráhagyás után még egyszer rajzoltat.
    #[test]
    fn a_visszaallitas_ketszer_rajzoltat_1215() -> Result<(), String> {
        let (ablak, app) = crate::ures_allapot::tesztek::probaablak()?;
        let meret = ablak.size();
        let valto = || app.global::<TeljesRajzAllapot>().get_valto();
        let elotte = valto();
        ablakesemeny(
            &app,
            &WindowEvent::Resized(PhysicalSize::new(meret.width, meret.height)),
        );
        assert_ne!(valto(), elotte, "azonnal nem rajzoltat");
        std::thread::sleep(RAHAGYAS + Duration::from_millis(50));
        slint::platform::update_timers_and_animations();
        assert_eq!(valto(), elotte, "a ráhagyás után nem rajzoltat");
        Ok(())
    }

    #[test]
    fn csak_a_visszateres_esemenye_szamit_1215() {
        for esemeny in [
            WindowEvent::Resized(PhysicalSize::new(800, 600)),
            WindowEvent::Focused(true),
            WindowEvent::Occluded(false),
        ] {
            assert!(kep_elveszhetett(&esemeny), "{esemeny:?}");
        }
        for esemeny in [
            WindowEvent::Resized(PhysicalSize::new(0, 0)),
            WindowEvent::Focused(false),
            WindowEvent::Occluded(true),
            WindowEvent::RedrawRequested,
        ] {
            assert!(!kep_elveszhetett(&esemeny), "{esemeny:?}");
        }
    }
}
