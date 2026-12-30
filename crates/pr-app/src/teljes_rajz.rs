//! A teljes felület újrarajzolása, amikor a rendszer eldobhatta az ablak képét (#1215).
//!
//! A rajzoló csak a változott részeket teszi ki a képernyőre. Windowson a lekicsinyített ablak
//! képe elvész, a visszaállított ablak mérete viszont nem változik, ezért a rajzoló a régi képet
//! hinné érvényesnek, és a változatlan részek helyén a mögöttes ablak látszana.

use slint::winit_030::winit::event::WindowEvent;
use slint::ComponentHandle;

use crate::felulet_generalt::TeljesRajzAllapot;
use crate::AppWindow;

/// Visszaállításkor, előtérbe kerüléskor és újra láthatóvá váláskor mindent újrarajzoltat.
pub(crate) fn ablakesemeny(app: &AppWindow, esemeny: &WindowEvent) {
    let elveszhetett = match esemeny {
        // a lekicsinyítés nulla méretet jelent, a visszaállítás a régit
        WindowEvent::Resized(meret) => meret.width > 0 && meret.height > 0,
        WindowEvent::Focused(elol) => *elol,
        WindowEvent::Occluded(takart) => !takart,
        _ => false,
    };
    if elveszhetett {
        let allapot = app.global::<TeljesRajzAllapot>();
        allapot.set_valto(!allapot.get_valto());
    }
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

    /// Visszaállítás után az egész ablak újra kirajzolódik, és a látvány nem változik; a többi
    /// eseménynél és nyugalomban a rajzoló nem dolgozik.
    #[test]
    fn a_visszaallitott_ablak_teljesen_ujrarajzolodik_1215() -> Result<(), String> {
        let (ablak, app) = crate::ures_allapot::tesztek::probaablak()?;
        let meret = ablak.size();
        let teljes = (meret.width, meret.height);
        let (elso, eredeti) = kocka(&ablak);
        assert_eq!(elso, teljes, "az első kocka a teljes ablak");
        kocka(&ablak);
        assert_eq!(kocka(&ablak).0, (0, 0), "nyugalomban nincs mit rajzolni");

        for esemeny in [
            WindowEvent::Resized(PhysicalSize::new(meret.width, meret.height)),
            WindowEvent::Focused(true),
            WindowEvent::Occluded(false),
        ] {
            ablakesemeny(&app, &esemeny);
            let (rajzolt, kep) = kocka(&ablak);
            assert_eq!(rajzolt, teljes, "{esemeny:?}");
            assert!(kep == eredeti, "{esemeny:?}: a látvány megváltozott");
            assert_eq!(kocka(&ablak).0, (0, 0), "{esemeny:?} után újra nyugalom");
        }
        for esemeny in [
            WindowEvent::Resized(PhysicalSize::new(0, 0)),
            WindowEvent::Focused(false),
            WindowEvent::Occluded(true),
        ] {
            ablakesemeny(&app, &esemeny);
            assert_eq!(kocka(&ablak).0, (0, 0), "{esemeny:?}");
        }
        Ok(())
    }
}
