//! A Mappakezelő PicasaPy-hoz mért képe (#360). A PicasaPy-oldali képet a
//! `tests/mappakezelo_kep_picasapy.py` készíti a `.meres/picasapy-mappakezelo/` mappába.

use std::io::Write;
use std::path::Path;
use std::thread;

use slint::{ModelRc, PhysicalSize, Rgb8Pixel, SharedString, VecModel};

use crate::kepernyokep::png_osszevetese;
use crate::MappakezeloSor;

const ABLAK_SZEL: u32 = 1000;
const ABLAK_MAG: u32 = 680;
/// A PicasaPy ablaktartalmának mérete.
const SZEL: u32 = 550;
const MAG: u32 = 450;
/// A két oldal azonos, lemeztől független mintaútvonala.
const UT: &str = "/meres/keptar";

fn mappakezelo_kepet_ment(cel: &Path) -> Result<(), String> {
    let (ablak, app) = crate::ures_allapot::tesztek::probaablak()?;
    ablak.set_size(PhysicalSize::new(ABLAK_SZEL, ABLAK_MAG));
    app.set_mappakezelo_sorok(ModelRc::new(VecModel::from(vec![MappakezeloSor {
        nev: "keptar".into(),
        ut: UT.into(),
        allapot: "always".into(),
        van_gyerek: true,
        ..MappakezeloSor::default()
    }])));
    app.set_mappakezelo_figyelt(ModelRc::new(VecModel::from(vec![SharedString::from(UT)])));
    app.set_mappakezelo_kijelolt_utvonal(UT.into());
    app.set_mappakezelo_kijelolt_allapot("always".into());
    app.set_mappakezelo_arc_bekapcsolva(true);
    app.set_mappakezelo_arc_aktiv(true);
    app.set_mappakezelo_nyitva(true);

    let szel = ABLAK_SZEL as usize;
    let mut puffer = vec![Rgb8Pixel::default(); szel * ABLAK_MAG as usize];
    // két rajz: a ListView sorai az elsőnél jönnek létre
    for _ in 0..2 {
        slint::platform::update_timers_and_animations();
        ablak.request_redraw();
        ablak.draw_if_needed(|rajzolo| {
            rajzolo.render(&mut puffer, szel);
        });
    }
    let (x, y) = (
        app.get_mappakezelo_tartalom_x() as u32,
        app.get_mappakezelo_tartalom_y() as u32,
    );
    let kep = image::RgbImage::from_fn(SZEL, MAG, |kx, ky| {
        let pont = puffer[(y + ky) as usize * szel + (x + kx) as usize];
        image::Rgb([pont.r, pont.g, pont.b])
    });
    kep.save(cel).map_err(|hiba| hiba.to_string())
}

#[test]
fn a_mappakezelo_kepe_a_picasapy_elrendezeset_koveti() -> Result<(), String> {
    let munkafa = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .ok_or("nem található a munkafa gyökere")?;
    let mappa = munkafa
        .join(".tmp")
        .join(format!("pr-360-kep-{}", std::process::id()));
    std::fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
    let cel = mappa.join("picarust-mappakezelo.png");
    let ut = cel.clone();
    thread::spawn(move || mappakezelo_kepet_ment(&ut))
        .join()
        .map_err(|_| "a Slint-próbaszál pánikolt".to_owned())??;

    let kep = image::open(&cel)
        .map_err(|hiba| hiba.to_string())?
        .into_rgb8();
    // a PicasaPy-képen mért helyek: háttér, kijelölt fasor, kijelölt figyelt mappa, gombkeret
    for (x, y, szin) in [
        (1, 1, [0xea, 0xea, 0xea]),
        (200, 28, [0x25, 0x64, 0x8b]),
        (500, 336, [0x83, 0xa7, 0xbd]),
        (250, 418, [0xbb, 0xbb, 0xbb]),
    ] {
        assert_eq!(kep.get_pixel(x, y).0, szin, "képpont: {x},{y}");
    }

    // a PicasaPy-kép nélkül (a `.meres` a gitből kizárt) az összevetés kimarad
    let minta = munkafa
        .join(".meres")
        .join("picasapy-mappakezelo")
        .join("picasapy-mappakezelo.png");
    if minta.is_file() {
        let mut kimenet = std::io::stdout();
        for kuszob in [0, 16, 64] {
            let elteres = png_osszevetese(&cel, &minta, kuszob)?;
            writeln!(
                kimenet,
                "FELULETHUSEG: mappakezelo kuszob={kuszob} eltero={}/{}",
                elteres.eltero_pixel, elteres.osszes_pixel
            )
            .map_err(|hiba| hiba.to_string())?;
        }
    }
    std::fs::remove_dir_all(&mappa).map_err(|hiba| hiba.to_string())
}
