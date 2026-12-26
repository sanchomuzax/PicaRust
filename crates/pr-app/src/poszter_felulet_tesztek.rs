//! A poszter párbeszéd felületi próbái (#929) valódi egér- és
//! billentyűeseményekkel. A próbák Result-ot adnak vissza.
use super::papir_keszlet;
use crate::menusor_felulet::{tetel_parancsa, Parancs};
use crate::ures_allapot::tesztek::probaablak;
use crate::PoszterAllapot;
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, PhysicalSize};
fn kattint(ablak: &slint::platform::software_renderer::MinimalSoftwareWindow, x: f32, y: f32) {
    let position = LogicalPosition::new(x, y);
    ablak.dispatch_event(WindowEvent::PointerMoved { position });
    ablak.dispatch_event(WindowEvent::PointerPressed {
        position,
        button: PointerEventButton::Left,
    });
    ablak.dispatch_event(WindowEvent::PointerReleased {
        position,
        button: PointerEventButton::Left,
    });
}
#[test]
fn a_papirkeszlet_a_terulethez_igazodik() {
    assert_eq!(papir_keszlet("hu_HU.UTF-8"), ["10x15", "20x25"]);
    assert_eq!(papir_keszlet("en_US.UTF-8"), ["4x6", "8.5x11"]);
    assert_eq!(papir_keszlet(""), ["10x15", "20x25"]);
    assert_eq!(papir_keszlet("en_GB.UTF-8"), ["10x15", "20x25"]);
    assert_eq!(papir_keszlet("en_LR.UTF-8"), ["4x6", "8.5x11"]);
}
#[test]
fn a_menupontnak_van_parancsa() {
    assert_eq!(tetel_parancsa("menuCreatePoster"), Some(Parancs::Poszter));
}
#[test]
fn a_parbeszed_valodi_kattintasokkal_mukodik() -> Result<(), String> {
    let (ablak, app) = probaablak()?;
    ablak.set_size(PhysicalSize::new(1000, 680));
    let f = app.global::<PoszterAllapot>();
    f.set_nyitva(true);
    f.set_lap(0);
    // a párbeszéd bal felső sarka az 1000x680 ablakban
    let (dx, dy) = (280.0f32, 217.0f32);
    kattint(&ablak, dx + 19.0, dy + 145.0);
    assert!(f.get_atfedes(), "a jelölő nem kapcsolt be");
    kattint(&ablak, dx + 60.0, dy + 145.0);
    assert!(!f.get_atfedes(), "a felirat kattintása nem kapcsolta ki");
    // nagyítás legördülő: nyitás, majd a 400% sor választása
    kattint(&ablak, dx + 200.0, dy + 74.0);
    kattint(&ablak, dx + 200.0, dy + 74.0 + 21.0 * 2.0 + 10.0);
    assert_eq!(f.get_nagyitas_index(), 2);
    // papír legördülő: a második méret választása
    kattint(&ablak, dx + 200.0, dy + 107.0);
    kattint(&ablak, dx + 200.0, dy + 107.0 + 21.0 + 10.0);
    assert_eq!(f.get_papir_index(), 1);
    // az OK gomb és az Enter jóváhagyást kér, kezelő nélkül is eseményként
    kattint(&ablak, dx + 306.0, dy + 186.0);
    let enter: slint::SharedString = Key::Return.into();
    ablak.dispatch_event(WindowEvent::KeyPressed {
        text: enter.clone(),
    });
    ablak.dispatch_event(WindowEvent::KeyReleased { text: enter });
    let esc: slint::SharedString = Key::Escape.into();
    ablak.dispatch_event(WindowEvent::KeyPressed { text: esc.clone() });
    ablak.dispatch_event(WindowEvent::KeyReleased { text: esc });
    Ok(())
}
#[test]
fn a_parbeszed_felulethuseg_merese() -> Result<(), String> {
    use slint::Rgb8Pixel;
    let (ablak, app) = probaablak()?;
    ablak.set_size(PhysicalSize::new(1280, 800));
    let f = app.global::<PoszterAllapot>();
    f.set_nyitva(true);
    f.set_lap(0);
    let mut puffer = vec![Rgb8Pixel::default(); 1280 * 800];
    ablak.request_redraw();
    ablak.draw_if_needed(|rajzolo| {
        rajzolo.render(&mut puffer, 1280);
    });
    // a párbeszéd területe az ablakban, a PicasaPy referenciával azonos helyen
    let (x0, y0, szel, mag) = (420usize, 277usize, 440usize, 206usize);
    let referencia = image::open(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("referencia/picasapy-poszter/parbeszed.png"),
    )
    .map_err(|h| h.to_string())?
    .into_rgb8();
    assert_eq!(referencia.dimensions(), (440, 206));
    let mut eltero = 0usize;
    for y in 0..mag {
        for x in 0..szel {
            let sajat = puffer[(y0 + y) * 1280 + x0 + x];
            let ref_kep = referencia.get_pixel(x as u32, y as u32);
            let kulonbseg = [
                sajat.r.abs_diff(ref_kep.0[0]),
                sajat.g.abs_diff(ref_kep.0[1]),
                sajat.b.abs_diff(ref_kep.0[2]),
            ];
            if kulonbseg.iter().any(|d| *d > 64) {
                eltero += 1;
            }
        }
    }
    let osszes = szel * mag;
    println!(
        "FELULETHUSEG: poszter-parbeszed terulet={x0},{y0},{szel}x{mag} kuszob=64 eltero={eltero}/{osszes}"
    );
    assert!(
        eltero as f64 / osszes as f64 <= 0.05,
        "túl nagy eltérés: {eltero}/{osszes}"
    );
    Ok(())
}
