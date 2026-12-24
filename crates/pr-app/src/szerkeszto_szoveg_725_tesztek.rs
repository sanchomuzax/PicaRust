//! A #725 hátramaradt egérműveletei, valódi Slint pointereseményekkel.

use super::*;
use pr_render::lanc::szoveg::{sorosit, SzovegBlokk, SzovegErtek};

fn kijelolt_keret(kep: &RgbImage) -> Result<(f32, f32, f32, f32), String> {
    let pontok: Vec<(u32, u32)> = kep
        .enumerate_pixels()
        .filter(|(_, _, szin)| szin.0 == [74, 144, 226])
        .map(|(x, y, _)| (x, y))
        .collect();
    let bal = pontok.iter().map(|p| p.0).min().ok_or("nincs kijelölt keret")?;
    let jobb = pontok.iter().map(|p| p.0).max().ok_or("nincs kijelölt keret")?;
    let felso = pontok.iter().map(|p| p.1).min().ok_or("nincs kijelölt keret")?;
    let also = pontok.iter().map(|p| p.1).max().ok_or("nincs kijelölt keret")?;
    Ok((
        bal as f32,
        felso as f32,
        (jobb - bal + 1) as f32,
        (also - felso + 1) as f32,
    ))
}

fn forgato_fogantyu(kep: &RgbImage, keret: (f32, f32, f32, f32)) -> Result<(f32, f32), String> {
    let kozepe = (keret.0 + keret.2 / 2.0, keret.1 + keret.3 / 2.0);
    let pontok: Vec<(f32, f32)> = kep
        .enumerate_pixels()
        .filter(|(x, y, szin)| {
            szin.0 == [240, 90, 30]
                && (*x as f32 - kozepe.0) > 70.0
                && (*x as f32 - kozepe.0) < 90.0
                && (*y as f32 - kozepe.1).abs() < 10.0
        })
        .map(|(x, y, _)| (x as f32, y as f32))
        .collect();
    if pontok.is_empty() {
        return Err("a forgatófogantyú narancsszínű közepe nem látszik".to_owned());
    }
    Ok((
        pontok.iter().map(|p| p.0).sum::<f32>() / pontok.len() as f32,
        pontok.iter().map(|p| p.1).sum::<f32>() / pontok.len() as f32,
    ))
}

fn kiadaskep_kivagas(kep: &RgbImage) -> Result<(), String> {
    let kivagas = image::imageops::crop_imm(kep, 580, 120, 360, 360).to_image();
    let mut png = Vec::new();
    image::DynamicImage::ImageRgb8(kivagas)
        .write_to(&mut std::io::Cursor::new(&mut png), ImageFormat::Png)
        .map_err(|hiba| hiba.to_string())?;
    for (sorszam, darab) in png.chunks(2000).enumerate() {
        let hexa: String = darab.iter().map(|b| format!("{b:02x}")).collect();
        let sor = format!("KIADASKEP szoveg-forgatas {sorszam} {hexa}\n");
        std::io::Write::write_all(&mut std::io::stdout(), sor.as_bytes())
            .map_err(|hiba| hiba.to_string())?;
    }
    Ok(())
}

fn felirat_ablak(magassag: u32, nev: &str) -> Result<(crate::kepernyokep::racs_tesztek::TesztMappa, std::path::PathBuf, Foto), String> {
    let alap = crate::kepernyokep::racs_tesztek::TesztMappa::uj(nev)?;
    let album = alap.0.join("album");
    let ini = album.join(".picasa.ini");
    let kep = RgbImage::from_pixel(320, 240, Rgb([70, 110, 160]));
    let foto = foto_iras(&album.join("kep-0.png"), &kep, ImageFormat::Png)?;
    let mut blokk = SzovegBlokk::uj("Forgatás".to_owned(), 0.5, 0.35);
    blokk.betutipus = "Open Sans".to_owned();
    blokk.meret = 48.0 / 360.0;
    std::fs::write(
        &ini,
        format!("[kep-0.png]\ntext={}\ntextactive=1\n", sorosit(&[blokk])),
    )
    .map_err(|h| h.to_string())?;
    let _ = magassag;
    Ok((alap, ini, foto))
}

fn nyitott_felirat(album: &std::path::Path, foto: Foto, magassag: u32) -> Result<Proba, String> {
    let mut p = Proba::uj(album, &[foto])?;
    p.ablak.set_size(PhysicalSize::new(1000, magassag));
    let _ = p.rajzol();
    let cella = crate::elrendezes::cella_kiosztott_szelesseg(722.0, 144.0);
    p.dupla_kattint(272.0 + cella / 2.0, 306.0);
    p.varj("nagy kép", |p| p.app.get_szerkeszto_allapot().szerkesztheto)?;
    panelt_nyit(&mut p)?;
    Ok(p)
}

#[test]
fn szoveg_kijelolt_felirat_forgatogombbal_forgathato_es_ujranyithato() -> Result<(), String> {
    for magassag in [675, 680, 685] {
        let (alap, ini, foto) = felirat_ablak(magassag, &format!("725-forgatas-{magassag}"))?;
        let album = alap.0.join("album");
        let album_klon = album.clone();
        let ini_klon = ini.clone();
        std::thread::spawn(move || -> Result<(), String> {
            let mut p = nyitott_felirat(&album_klon, foto, magassag)?;
            let kep = p.rajzol();
            let keret = kijelolt_keret(&kep)?;
            let kozepe = (keret.0 + keret.2 / 2.0, keret.1 + keret.3 / 2.0);
            let fogantyu = forgato_fogantyu(&kep, keret)?;
            let sugar = ((fogantyu.0 - kozepe.0).powi(2) + (fogantyu.1 - kozepe.1).powi(2)).sqrt();
            assert!((sugar - 81.0).abs() < 3.0, "a látható fogantyú helye: {fogantyu:?}, közép: {kozepe:?}");
            let kezdo = LogicalPosition::new(fogantyu.0, fogantyu.1);
            p.app.window().dispatch_event(WindowEvent::PointerMoved { position: kezdo });
            p.app.window().dispatch_event(WindowEvent::PointerPressed {
                position: kezdo,
                button: PointerEventButton::Left,
            });
            for lepes in 1..=18 {
                let szog = std::f32::consts::FRAC_PI_2 * lepes as f32 / 18.0;
                p.app.window().dispatch_event(WindowEvent::PointerMoved {
                    position: LogicalPosition::new(
                        kozepe.0 + sugar * szog.cos(),
                        kozepe.1 + sugar * szog.sin(),
                    ),
                });
                p.kezelo.utem(&p.app);
                let _ = p.rajzol();
            }
            let veg = LogicalPosition::new(kozepe.0, kozepe.1 + sugar);
            p.app.window().dispatch_event(WindowEvent::PointerReleased {
                position: veg,
                button: PointerEventButton::Left,
            });
            p.kezelo.utem(&p.app);

            let vegi_kep = p.rajzol();
            kiadaskep_kivagas(&vegi_kep)?;
            let forgatott_keret = kijelolt_keret(&vegi_kep)?;
            let forgatas = p.app.global::<crate::SzovegAllapot>().get_forgatas();
            assert!(
                forgatott_keret.3 > forgatott_keret.2 * 1.5,
                "{magassag}px-en a 90 fokos egérhúzás elforgatja a kijelölt keretet: {forgatott_keret:?}, forgatás: {forgatas}, fogantyú: {fogantyu:?}"
            );
            p.kattint(88.0, 486.0);
            p.varj("a forgatás mentése", |_p| {
                std::fs::read_to_string(&ini_klon)
                    .ok()
                    .and_then(|s| {
                        s.lines()
                            .find_map(|sor| sor.strip_prefix("text="))
                            .map(SzovegErtek::ertelmez)
                    })
                    .is_some_and(|ertek| match ertek {
                        SzovegErtek::Blokkok(blokkok) => {
                            blokkok.len() == 1
                                && (blokkok[0].forgatas - std::f64::consts::FRAC_PI_2).abs() < 0.02
                        }
                        SzovegErtek::Hibas(_) => false,
                    })
            })?;
            panelt_nyit(&mut p)?;
            let ujranyitott = kijelolt_keret(&p.rajzol())?;
            assert!(
                ujranyitott.3 > ujranyitott.2 * 1.5,
                "{magassag}px-en újranyitás után a forgatott felirat marad: {ujranyitott:?}"
            );
            Ok(())
        })
        .join()
        .map_err(|_| "a tesztszál pánikolt".to_owned())??;
    }
    Ok(())
}

#[test]
fn szoveg_kijelolt_keret_mozgatasa_csak_bal_gombbal_indul() -> Result<(), String> {
    for magassag in [675, 680, 685] {
        let (alap, _ini, foto) = felirat_ablak(magassag, &format!("725-bal-gomb-{magassag}"))?;
        let album = alap.0.join("album");
        let album_klon = album.clone();
        std::thread::spawn(move || -> Result<(), String> {
            let mut p = nyitott_felirat(&album_klon, foto, magassag)?;
            let kezdeti = p.app.global::<crate::SzovegAllapot>();
            let kezdeti_hely = (kezdeti.get_x(), kezdeti.get_y());
            let keret = kijelolt_keret(&p.rajzol())?;
            let pont = LogicalPosition::new(keret.0 + keret.2 / 2.0, keret.1 + 2.0);
            let veg = LogicalPosition::new(pont.x + 40.0, pont.y + 30.0);
            let ablak = p.app.window();
            ablak.dispatch_event(WindowEvent::PointerMoved { position: pont });
            ablak.dispatch_event(WindowEvent::PointerPressed {
                position: pont,
                button: PointerEventButton::Right,
            });
            ablak.dispatch_event(WindowEvent::PointerMoved { position: veg });
            p.kezelo.utem(&p.app);
            ablak.dispatch_event(WindowEvent::PointerReleased {
                position: veg,
                button: PointerEventButton::Right,
            });
            p.kezelo.utem(&p.app);
            let allapot = p.app.global::<crate::SzovegAllapot>();
            assert_eq!(
                (allapot.get_x(), allapot.get_y()),
                kezdeti_hely,
                "{magassag}px-en a jobb gomb nem indítja el a keret húzását"
            );
            Ok(())
        })
        .join()
        .map_err(|_| "a tesztszál pánikolt".to_owned())??;
    }
    Ok(())
}
