//! A fő eszköztár nézetváltója a PicasaPy mért helyén és alakjában (#478).

use std::path::Path;
use std::time::Duration;

use slint::platform::software_renderer::MinimalSoftwareWindow;
use slint::platform::{PointerEventButton, WindowEvent};
use slint::private_unstable_api::re_exports::{
    vtable::VRc, ItemRc, ItemTreeNode, Rectangle, TouchArea, WindowInner,
};
use slint::{ComponentHandle, LogicalPosition, PhysicalSize, Rgb8Pixel};

use super::ures_allapot::tesztek::{probaablak, ProbaOra};
use super::AppWindow;

const APP: &str = include_str!("../ui/app.slint");
const KERESESSAV: &str = include_str!("../ui/keresosav.slint");

fn keresomezo_bal(szelesseg: f64) -> f64 {
    let gomb_bal = (szelesseg * 0.4 - 2.0).max(345.0);
    let mezo_jobb = szelesseg - 47.0;
    if mezo_jobb - gomb_bal < 160.0 {
        345.0
    } else {
        (gomb_bal + 80.0).max((szelesseg * 0.4 + 238.0).min(mezo_jobb - 120.0))
    }
}

fn nezetvalto_forras() -> String {
    let ut = Path::new(env!("CARGO_MANIFEST_DIR")).join("ui/nezetvalto.slint");
    std::fs::read_to_string(ut).unwrap_or_default()
}

#[test]
fn a_nezetvalto_a_picasapy_meretevel_es_alakjaval_jelenik_meg() {
    let komponens = nezetvalto_forras();
    assert!(APP.contains("import { Nezetvalto } from \"nezetvalto.slint\";"));
    assert!(APP.contains("nezetvalto := Nezetvalto {"));
    assert!(APP.contains("x: 160px;"));
    assert!(APP.contains("y: 9px;"));
    assert!(komponens.contains("width: 60px;"));
    assert!(komponens.contains("height: 22px;"));
    assert!(komponens.contains("width: 30px;"));
    assert!(komponens.contains("height: 22px;"));
    assert!(komponens.contains("\"▤\""));
    assert!(komponens.contains("\"⊞\""));
    assert!(komponens.contains("Egydimenziós mappanézet beállítása"));
    assert!(komponens.contains("Fastruktúrájú mappanézet beállítása"));
    assert!(komponens.contains("border-width: root.aktiv ? 1px : 0px;"));
    assert!(komponens.contains("menuViewFlatFolderView"));
    assert!(komponens.contains("menuViewTreeView"));
}

#[test]
fn a_nezetvalto_nem_fedi_a_keresot_1000_es_1280_pxnel() {
    assert!(APP.contains("nezetvalto := Nezetvalto {"));
    assert!(!APP.contains("x: parent.width - 134px;"));
    assert!(!APP.contains("x: parent.width - 70px;"));
    assert!(KERESESSAV.contains("mezo-jobb: root.width - 47px;"));
    assert!(KERESESSAV.contains("root.width * 0.4 + 238px"));

    let nezetvalto_jobb = 160.0 + 60.0;
    for (szelesseg, vart_mezo_bal) in [(1000.0, 638.0), (1280.0, 750.0)] {
        let mezo_bal = keresomezo_bal(szelesseg);
        assert_eq!(mezo_bal, vart_mezo_bal);
        assert!(nezetvalto_jobb <= mezo_bal, "ablakszélesség: {szelesseg}");
    }
}

#[derive(Clone, Copy, Debug)]
struct Teglalap {
    x: f32,
    y: f32,
    szelesseg: f32,
    magassag: f32,
}

impl Teglalap {
    fn jobb(self) -> f32 {
        self.x + self.szelesseg
    }

    fn alja(self) -> f32 {
        self.y + self.magassag
    }

    fn metszi(self, masik: Self) -> bool {
        self.x < masik.jobb()
            && masik.x < self.jobb()
            && self.y < masik.alja()
            && masik.y < self.alja()
    }
}

struct AblakbeliElem {
    teglalap: Teglalap,
    rajzolt_negyzet: bool,
    erintoterulet: bool,
}

fn ablakbeli_elemek(app: &AppWindow) -> Vec<AblakbeliElem> {
    let ablak = app.window();
    let komponens = WindowInner::from_pub(ablak).component();
    let komponens_pin = VRc::borrow_pin(&komponens);
    komponens_pin
        .as_ref()
        .get_item_tree()
        .as_slice()
        .iter()
        .enumerate()
        .filter_map(|(index, csomopont)| {
            if !matches!(csomopont, ItemTreeNode::Item { .. }) {
                return None;
            }
            let index = u32::try_from(index).ok()?;
            let elem = ItemRc::new(komponens.clone(), index);
            let rajzolt_negyzet = elem.downcast::<Rectangle>().is_some();
            let erintoterulet = elem.downcast::<TouchArea>().is_some();
            if !rajzolt_negyzet && !erintoterulet {
                return None;
            }
            let geometria = elem.geometry();
            let eredet = elem.map_to_window(geometria.origin);
            Some(AblakbeliElem {
                teglalap: Teglalap {
                    x: eredet.x,
                    y: eredet.y,
                    szelesseg: geometria.size.width,
                    magassag: geometria.size.height,
                },
                rajzolt_negyzet,
                erintoterulet,
            })
        })
        .collect()
}

fn nezetvalto_gombteruletek(app: &AppWindow) -> Vec<Teglalap> {
    let mut gombok: Vec<_> = ablakbeli_elemek(app)
        .into_iter()
        .filter(|elem| {
            elem.erintoterulet
                && elem.teglalap.y >= 29.0
                && elem.teglalap.alja() <= 64.0
                && (elem.teglalap.szelesseg - 30.0).abs() < 0.1
                && (elem.teglalap.magassag - 22.0).abs() < 0.1
                && elem.teglalap.x >= 160.0
                && elem.teglalap.jobb() <= 220.0
        })
        .map(|elem| elem.teglalap)
        .collect();
    gombok.sort_by(|bal, jobb| bal.x.total_cmp(&jobb.x));
    gombok
}

fn renderelt_kep(ablak: &MinimalSoftwareWindow) -> Vec<Rgb8Pixel> {
    let meret = ablak.size();
    let szelesseg = meret.width as usize;
    let magassag = meret.height as usize;
    let mut pixelek = vec![Rgb8Pixel::default(); szelesseg * magassag];
    ablak.request_redraw();
    ablak.draw_if_needed(|rajzolo| {
        rajzolo.render(&mut pixelek, szelesseg);
    });
    pixelek
}

fn pixel(pixelek: &[Rgb8Pixel], x: usize, y: usize) -> Rgb8Pixel {
    pixelek[y * 1000 + x]
}

fn kereso_teglalap(pixelek: &[Rgb8Pixel]) -> Option<Teglalap> {
    const KERETSZIN: Rgb8Pixel = Rgb8Pixel::new(0xcd, 0xcd, 0xcd);
    let mut leghosszabb: Option<(usize, usize, usize)> = None;
    for y in 29..64 {
        let mut x = 0;
        while x < 1000 {
            if pixel(pixelek, x, y) != KERETSZIN {
                x += 1;
                continue;
            }
            let bal = x;
            while x < 1000 && pixel(pixelek, x, y) == KERETSZIN {
                x += 1;
            }
            let futam = x - bal;
            if leghosszabb.is_none_or(|(hossz, _, _)| futam > hossz) {
                leghosszabb = Some((futam, bal, y));
            }
        }
    }
    let (szelesseg, bal, fent) = leghosszabb.filter(|(hossz, _, _)| *hossz > 100)?;
    let lent = (fent..64)
        .rev()
        .find(|&y| pixel(pixelek, bal, y) == KERETSZIN)?;
    Some(Teglalap {
        x: bal as f32,
        y: fent as f32,
        szelesseg: szelesseg as f32,
        magassag: (lent - fent + 1) as f32,
    })
}

fn sugo_teglalap(pixelek: &[Rgb8Pixel]) -> Option<Teglalap> {
    const KITOLTES: Rgb8Pixel = Rgb8Pixel::new(0xf4, 0xf1, 0xe5);
    let mut leghosszabb: Option<(usize, usize, usize)> = None;
    for y in 0..100 {
        let mut x = 0;
        while x < 1000 {
            if pixel(pixelek, x, y) != KITOLTES {
                x += 1;
                continue;
            }
            let bal = x;
            while x < 1000 && pixel(pixelek, x, y) == KITOLTES {
                x += 1;
            }
            let futam = x - bal;
            if leghosszabb.is_none_or(|(hossz, _, _)| futam > hossz) {
                leghosszabb = Some((futam, bal, y));
            }
        }
    }
    let (belso_szelesseg, belso_bal, _) = leghosszabb.filter(|(hossz, _, _)| *hossz > 60)?;
    let belso_fent = (0..100).find(|&y| pixel(pixelek, belso_bal, y) == KITOLTES)?;
    let belso_lent = (belso_fent..100)
        .rev()
        .find(|&y| pixel(pixelek, belso_bal, y) == KITOLTES)?;
    Some(Teglalap {
        x: belso_bal as f32 - 1.0,
        y: belso_fent as f32 - 1.0,
        szelesseg: (belso_szelesseg + 2) as f32,
        magassag: (belso_lent - belso_fent + 3) as f32,
    })
}

#[test]
fn a_nezetvalto_sugoja_a_picasapy_altal_mert_ablakhelyen_jelenik_meg() -> Result<(), String> {
    let (ablak, app) = probaablak()?;
    for magassag in [675_u32, 680, 685] {
        app.window().set_size(PhysicalSize::new(1000, magassag));
        renderelt_kep(&ablak);
        let gombok = nezetvalto_gombteruletek(&app);
        assert_eq!(
            gombok.len(),
            2,
            "nem a tényleges két gomb területét találtam"
        );

        for (gomb, vart_kozep_x) in gombok.iter().zip([175.0, 205.0]) {
            let ora = ProbaOra::megallit();
            let hely =
                LogicalPosition::new(gomb.x + gomb.szelesseg / 2.0, gomb.y + gomb.magassag / 2.0);
            app.window()
                .dispatch_event(WindowEvent::PointerMoved { position: hely });
            slint::platform::update_timers_and_animations();
            ora.leptet(Duration::from_millis(600));

            let kep = renderelt_kep(&ablak);
            let eszkoztipp = sugo_teglalap(&kep).ok_or_else(|| {
                "a rámutatott elemleírás nem látszik a renderelt képen".to_string()
            })?;
            let kozep_x = eszkoztipp.x + eszkoztipp.szelesseg / 2.0;
            let buborek_teteje = eszkoztipp.y;
            assert!(
                (kozep_x - vart_kozep_x).abs() <= 3.0,
                "a buborék közepe x={kozep_x}, a PicasaPy offscreen mérése {vart_kozep_x} ±3 px"
            );
            assert!(
                (buborek_teteje - 14.0).abs() <= 3.0,
                "a buborék teteje y={buborek_teteje}, a PicasaPy offscreen mérése 14 ±3 px"
            );
            assert_eq!(
                pixel(&kep, eszkoztipp.x as usize + 1, eszkoztipp.y as usize + 1),
                Rgb8Pixel::new(0xf4, 0xf1, 0xe5),
                "az elemleírás kerete nem jelenik meg a renderelt képen"
            );

            app.window().dispatch_event(WindowEvent::PointerMoved {
                position: LogicalPosition::new(1.0, 1.0),
            });
            slint::platform::update_timers_and_animations();
            renderelt_kep(&ablak);
        }
    }
    Ok(())
}

#[test]
fn a_nezetvalto_lenyomasra_valt_felengedes_elott() -> Result<(), String> {
    let (ablak, app) = probaablak()?;
    for magassag in [675_u32, 680, 685] {
        app.window().set_size(PhysicalSize::new(1000, magassag));
        renderelt_kep(&ablak);
        let gombok = nezetvalto_gombteruletek(&app);
        assert_eq!(
            gombok.len(),
            2,
            "nem a tényleges két gomb területét találtam"
        );
        let gyenge_app = app.as_weak();
        app.on_nezet_menu_valasztva(move |azonosito| {
            if let Some(app) = gyenge_app.upgrade() {
                if azonosito == "menuViewTreeView" {
                    app.set_fa_nezet(true);
                } else if azonosito == "menuViewFlatFolderView" {
                    app.set_fa_nezet(false);
                }
            }
        });

        for (index, fa_nezet) in [(1, true), (0, false)] {
            app.set_fa_nezet(!fa_nezet);
            let gomb = gombok[index];
            let hely =
                LogicalPosition::new(gomb.x + gomb.szelesseg / 2.0, gomb.y + gomb.magassag / 2.0);
            let ablak = app.window();
            ablak.dispatch_event(WindowEvent::PointerMoved { position: hely });
            ablak.dispatch_event(WindowEvent::PointerPressed {
                position: hely,
                button: PointerEventButton::Left,
            });
            slint::platform::update_timers_and_animations();
            assert_eq!(
                app.get_fa_nezet(),
                fa_nezet,
                "a gomb lenyomására nem váltott a nézet felengedés előtt"
            );

            ablak.dispatch_event(WindowEvent::PointerReleased {
                position: hely,
                button: PointerEventButton::Left,
            });
        }
    }
    Ok(())
}

#[test]
fn a_nezetvalto_renderelt_eszkoz_savon_nincs_atfedes_es_gomb_a_kereso_utan() -> Result<(), String> {
    let (ablak, app) = probaablak()?;
    for magassag in [675_u32, 680, 685] {
        app.window().set_size(PhysicalSize::new(1000, magassag));
        let kep = renderelt_kep(&ablak);
        let elemek = ablakbeli_elemek(&app);
        let toolbar_teteje = 29.0;
        let toolbar_alja = 64.0;
        let valto = elemek
            .iter()
            .filter(|elem| {
                elem.rajzolt_negyzet
                    && (elem.teglalap.szelesseg - 60.0).abs() < 0.1
                    && (elem.teglalap.magassag - 22.0).abs() < 0.1
                    && elem.teglalap.y >= toolbar_teteje
                    && elem.teglalap.alja() <= toolbar_alja
            })
            .map(|elem| elem.teglalap)
            .next()
            .ok_or_else(|| "a renderelt nézetváltó téglalapja nem található".to_string())?;
        let kereso = kereso_teglalap(&kep)
            .ok_or_else(|| "a keresőmező kerete nem látszik a renderelt képen".to_string())?;

        assert!(
            !valto.metszi(kereso),
            "a renderelt keresőmező és nézetváltó metszi egymást"
        );
        assert_eq!(
            pixel(&kep, valto.x as usize + 5, valto.y as usize),
            Rgb8Pixel::new(0x83, 0xa7, 0xbd),
            "a nézetváltó kerete nem látszik a renderelt eszköztáron"
        );

        let jobb_oldali_gombok: Vec<_> = elemek
            .into_iter()
            .filter(|elem| {
                elem.erintoterulet
                    && elem.teglalap.y >= toolbar_teteje
                    && elem.teglalap.alja() <= toolbar_alja
                    && elem.teglalap.szelesseg <= 100.0
                    && elem.teglalap.magassag <= 35.0
                    && elem.teglalap.jobb() > kereso.jobb()
            })
            .map(|elem| elem.teglalap)
            .collect();
        assert!(
            jobb_oldali_gombok.is_empty(),
            "a keresőmező jobb oldalára nyúló eszköztárgomb: {jobb_oldali_gombok:?}"
        );
    }
    Ok(())
}
