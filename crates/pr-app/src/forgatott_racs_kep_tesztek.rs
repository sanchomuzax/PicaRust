//! A forgatott, tükrözött és sarokjeles bélyegképek rácsa a PicasaPy képe mellett (#559).
//! A képtárat, az ini-t, a referenciaképet és a bélyegképek helyét a
//! `forgatott_racs_kep_picasapy.py` írja.

use std::io::Write;
use std::path::Path;
use std::time::{Duration, SystemTime};

use image::RgbImage;

use super::{kepernyokep_moddal_magassaggal, TesztMappa, MAGASSAG};
use crate::kepernyokep::{kepek_osszevetese, picasapy_referencia_fajl};

const KESZLET: &str = "picasapy-forgatott-racs";
/// A próbaképek módosítási ideje, mint a PicasaPy-szkriptben.
const IDO: u64 = 1_700_000_000;
const KUSZOB: u8 = 64;
const HATAR: f64 = 0.05;
const SAROKJEL_SZIN: [u8; 3] = [0x56, 0x8f, 0xb7];
const KARTYA_KERET: [u8; 3] = [0xd9, 0xd9, 0xd9];
/// A csak `rotate(0)` értéket kapó kép, amely ini nélkül is megegyezik a referenciával.
const VALTOZATLAN: &str = "a-forg0.jpg";
/// A `filters=` lánc miatt kék sarokjelet kapó képek.
const SAROKJELESEK: [&str; 2] = ["g-forg90-vagott.jpg", "h-forg180-tukor-szerk.jpg"];

struct Belyegkep {
    nev: String,
    teglalap: [u32; 4],
}

fn belyegkepek() -> Result<Vec<Belyegkep>, String> {
    let ut = picasapy_referencia_fajl(&format!("{KESZLET}/geometria.txt"))?;
    std::fs::read_to_string(ut)
        .map_err(|h| h.to_string())?
        .lines()
        .map(|sor| {
            let (nev, szamok) = sor.split_once('=').ok_or("hibás geometria-sor")?;
            let szamok = szamok
                .split(',')
                .map(|szam| szam.trim().parse::<u32>().map_err(|h| h.to_string()))
                .collect::<Result<Vec<_>, _>>()?;
            let teglalap = szamok.try_into().map_err(|_| "nem négy szám")?;
            Ok(Belyegkep {
                nev: nev.to_string(),
                teglalap,
            })
        })
        .collect()
}

fn kepet_nyit(ut: &Path) -> Result<RgbImage, String> {
    Ok(image::open(ut)
        .map_err(|h| format!("{} nem olvasható: {h}", ut.display()))?
        .into_rgb8())
}

fn keptarat_ir(keptar: &Path, kepek: &[Belyegkep]) -> Result<(), String> {
    std::fs::create_dir_all(keptar).map_err(|h| h.to_string())?;
    for kep in kepek {
        let forras = picasapy_referencia_fajl(&format!("{KESZLET}/keptar/{}", kep.nev))?;
        let cel = keptar.join(&kep.nev);
        std::fs::copy(forras, &cel).map_err(|h| h.to_string())?;
        std::fs::File::options()
            .write(true)
            .open(&cel)
            .and_then(|fajl| fajl.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(IDO)))
            .map_err(|h| h.to_string())?;
    }
    Ok(())
}

/// A PicaRust rácsa lapos, név szerint rendezett oldalsávval, mint a referencián.
fn racskep(mappa: &Path, keptar: &Path, nev: &str, magassag: u32) -> Result<RgbImage, String> {
    let gyorstar = mappa.join(format!("gyorstar-{nev}"));
    crate::beallitas_tar::kiir(
        &gyorstar,
        &[
            (
                crate::mappalista_nezet::KULCS_FA_NEZET,
                crate::mappalista_nezet::TaroltErtek::Logikai(false),
            ),
            (
                crate::mappalista_nezet::KULCS_RENDEZES,
                crate::mappalista_nezet::TaroltErtek::Szoveg("name".to_owned()),
            ),
        ],
    )?;
    let kimenet = mappa.join(format!("{nev}.png"));
    kepernyokep_moddal_magassaggal(keptar, &gyorstar, &kimenet, "none", magassag)?;
    kepet_nyit(&kimenet)
}

fn kivagas(kep: &RgbImage, [x, y, szel, mag]: [u32; 4]) -> RgbImage {
    image::imageops::crop_imm(kep, x, y, szel, mag).to_image()
}

fn szin_kozel(egyik: [u8; 3], masik: [u8; 3], kuszob: u8) -> bool {
    (0..3).all(|i| egyik[i].abs_diff(masik[i]) <= kuszob)
}

fn sarokjel_terulet([x, y, szel, _mag]: [u32; 4]) -> [u32; 4] {
    [x + szel - 8, y - 4, 12, 12]
}

fn sarokjel_margo_terulet([x, y, szel, _mag]: [u32; 4]) -> [u32; 4] {
    [x + szel - 8, y - 4, 12, 4]
}

fn sarokjel_kek_db(kep: &RgbImage, terulet: [u32; 4]) -> usize {
    kivagas(kep, terulet)
        .pixels()
        .filter(|p| szin_kozel(p.0, SAROKJEL_SZIN, 16))
        .count()
}

/// A kártya szegélye szorosan körülveszi az elforgatott vagy vágott bélyegképet.
fn kartya_merete_illeszkedik(kep: &RgbImage, [x, y, szel, mag]: [u32; 4], nev: &str) {
    let felso = kep.get_pixel(x + szel / 2, y - 5).0;
    let also = kep.get_pixel(x + szel / 2, y + mag + 4).0;
    let bal = kep.get_pixel(x - 5, y + mag / 2).0;
    let jobb = kep.get_pixel(x + szel + 4, y + mag / 2).0;
    for (oldal, szin) in [
        ("felso", felso),
        ("also", also),
        ("bal", bal),
        ("jobb", jobb),
    ] {
        assert!(
            szin_kozel(szin, KARTYA_KERET, 12),
            "{nev}: a kártya {oldal} kerete nincs a várt {szel}x{mag} helyen: {szin:?}"
        );
    }
}

#[test]
fn a_forgatott_es_tukrozott_kepek_belyegkepe_a_picasapyval_egyezik() -> Result<(), String> {
    let kepek = belyegkepek()?;
    assert_eq!(kepek.len(), 8);
    let referencia = kepet_nyit(&picasapy_referencia_fajl(&format!(
        "{KESZLET}/picasapy-racs.png"
    ))?)?;
    let mappa = TesztMappa::uj("forgatott")?;
    let keptar = mappa.0.join("keptar");
    keptarat_ir(&keptar, &kepek)?;

    // ellenpróba: ini nélkül a forgatott/tükrözött/vágott képek nem egyezhetnek
    let nyers = racskep(&mappa.0, &keptar, "nyers", MAGASSAG)?;
    let ini = picasapy_referencia_fajl(&format!("{KESZLET}/ini.txt"))?;
    std::fs::copy(ini, keptar.join(".picasa.ini")).map_err(|h| h.to_string())?;
    let forgatott = racskep(&mappa.0, &keptar, "forgatott", MAGASSAG)?;

    let mut kimenet = std::io::stdout();
    for Belyegkep { nev, teglalap } in &kepek {
        kartya_merete_illeszkedik(&forgatott, *teglalap, nev);
        let minta = kivagas(&referencia, *teglalap);
        let e = kepek_osszevetese(&kivagas(&forgatott, *teglalap), &minta, KUSZOB)?;
        let [x, y, szel, mag] = *teglalap;
        let rovid = nev.trim_end_matches(".jpg");
        writeln!(
            kimenet,
            "FELULETHUSEG: racs-forgatott-{rovid} terulet={x},{y},{szel}x{mag} kuszob={KUSZOB} eltero={}/{}",
            e.eltero_pixel, e.osszes_pixel
        )
        .map_err(|h| h.to_string())?;
        assert!(
            e.eltero_arany() <= HATAR,
            "{nev}: eltérés 5% felett: {}/{}",
            e.eltero_pixel,
            e.osszes_pixel
        );
        let nelkul = kepek_osszevetese(&kivagas(&nyers, *teglalap), &minta, KUSZOB)?;
        assert_eq!(
            nelkul.eltero_arany() <= HATAR,
            nev == VALTOZATLAN,
            "{nev}: ini nélkül {}/{}",
            nelkul.eltero_pixel,
            nelkul.osszes_pixel
        );

        let sarok = sarokjel_terulet(*teglalap);
        let sarok_minta = kivagas(&referencia, sarok);
        let sarok_e = kepek_osszevetese(&kivagas(&forgatott, sarok), &sarok_minta, KUSZOB)?;
        let [sx, sy, sszel, smag] = sarok;
        writeln!(
            kimenet,
            "FELULETHUSEG: racs-sarokjel-{rovid} terulet={sx},{sy},{sszel}x{smag} kuszob={KUSZOB} eltero={}/{}",
            sarok_e.eltero_pixel, sarok_e.osszes_pixel
        )
        .map_err(|h| h.to_string())?;
        assert!(
            sarok_e.eltero_arany() <= HATAR,
            "{nev}: sarokjel eltérés 5% felett: {}/{}",
            sarok_e.eltero_pixel,
            sarok_e.osszes_pixel
        );
        let margo = sarokjel_margo_terulet(*teglalap);
        let kekek = sarokjel_kek_db(&forgatott, margo);
        if SAROKJELESEK.contains(&nev.as_str()) {
            assert!(
                kekek >= 35,
                "{nev}: a szerkesztett képen kevés a sarokjel kék képpontja: {kekek}"
            );
            assert_eq!(
                sarokjel_kek_db(&nyers, margo),
                0,
                "{nev}: ini nélkül nem lehet sarokjel"
            );
        } else {
            assert_eq!(
                kekek, 0,
                "{nev}: szerkesztetlen vagy csak forgatott képen nincs sarokjel"
            );
        }
    }

    // platformfüggetlenség: az ablakmagasság eltolásánál is pontos marad a rács elrendezése
    // (680 px alatt a második sor alja már kicsúszik a 459 px magas görgetőablakból)
    for magassag in [MAGASSAG + 5, MAGASSAG + 10] {
        let eltolt = racskep(&mappa.0, &keptar, &format!("eltolt-{magassag}"), magassag)?;
        for Belyegkep { nev, teglalap } in &kepek {
            kartya_merete_illeszkedik(&eltolt, *teglalap, nev);
            let e = kepek_osszevetese(
                &kivagas(&eltolt, *teglalap),
                &kivagas(&referencia, *teglalap),
                KUSZOB,
            )?;
            assert!(
                e.eltero_arany() <= HATAR,
                "{nev} ({magassag}px): eltérés 5% felett: {}/{}",
                e.eltero_pixel,
                e.osszes_pixel
            );
            let sarok = sarokjel_terulet(*teglalap);
            let sarok_e = kepek_osszevetese(
                &kivagas(&eltolt, sarok),
                &kivagas(&referencia, sarok),
                KUSZOB,
            )?;
            assert!(
                sarok_e.eltero_arany() <= HATAR,
                "{nev} ({magassag}px) sarokjel: eltérés 5% felett: {}/{}",
                sarok_e.eltero_pixel,
                sarok_e.osszes_pixel
            );
        }
    }
    Ok(())
}

/// A sarokjel három képarányon (négyzet, fekvő, forgatott álló), `±5 px` ablakmagasság-eltolással
/// és rejtett állapottal is a kártya jobb felső belső sarkába kerül, pontosan 12x12 px méretben.
#[test]
fn a_sarokjel_merete_es_helyzete_fuggetlen_az_ablakmagassagtol_es_a_tajolastol(
) -> Result<(), String> {
    use crate::feladat::Sorban;
    use crate::racsmodell::{Allapot, RacsModell};
    use crate::ures_allapot::tesztek::probaablak;
    use crate::{Cella, MenuAllapot, Sor};
    use slint::{
        ComponentHandle, Image, Model, ModelRc, PhysicalSize, Rgb8Pixel, SharedPixelBuffer,
        VecModel,
    };
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::sync::Arc;

    const ABLAK_SZEL: usize = 1000;
    const KEPSZIN: [u8; 3] = [40, 90, 150];

    let munkak = Arc::new(Sorban::uj());
    let allapot = Rc::new(RefCell::new(Allapot::uj(2, munkak)));
    let modell = RacsModell::uj(Rc::clone(&allapot));
    let _ = modell.row_count();

    let (ablak, app) = probaablak()?;
    let cella_meret = app.get_cella_meret().round() as usize;
    assert_eq!(cella_meret, 144);
    let cella_szel =
        crate::elrendezes::cella_kiosztott_szelesseg(app.get_racs_szelesseg(), cella_meret as f32)
            as usize;
    let racs_y = (app.global::<MenuAllapot>().get_magassag() + 35.0 + 26.0).round() as usize;
    let fejlec_mag = crate::elrendezes::FEJLEC_MAGASSAG.round() as usize;

    for (szel, mag) in [(144u32, 144u32), (144, 108), (108, 144)] {
        let mut puffer = SharedPixelBuffer::<Rgb8Pixel>::new(szel, mag);
        puffer.make_mut_slice().fill(Rgb8Pixel {
            r: KEPSZIN[0],
            g: KEPSZIN[1],
            b: KEPSZIN[2],
        });
        let kep = Image::from_rgb8(puffer);
        let festett_szel = if szel >= mag {
            cella_meret
        } else {
            cella_meret * szel as usize / mag as usize
        };
        let festett_mag = if mag >= szel {
            cella_meret
        } else {
            cella_meret * mag as usize / szel as usize
        };

        for (magas, rejtett) in [(675usize, false), (680, false), (685, false), (680, true)] {
            ablak.set_size(PhysicalSize::new(ABLAK_SZEL as u32, magas as u32));
            let cella = |id: i32, szerkesztett: bool| Cella {
                kep: kep.clone(),
                van: true,
                kep_szel: szel as i32,
                kep_mag: mag as i32,
                id,
                rejtett,
                szerkesztett,
                ..Cella::default()
            };
            let sorok = vec![
                Sor {
                    fejlec: true,
                    cim: "mappa (2)".into(),
                    ..Sor::default()
                },
                Sor {
                    teteje: crate::elrendezes::FEJLEC_MAGASSAG,
                    cellak: ModelRc::new(VecModel::from(vec![cella(0, true), cella(1, false)])),
                    ..Sor::default()
                },
            ];
            app.set_sorok(ModelRc::new(VecModel::from(sorok)));

            let mut nyers = vec![Rgb8Pixel::default(); ABLAK_SZEL * magas];
            slint::platform::update_timers_and_animations();
            ablak.request_redraw();
            ablak.draw_if_needed(|rajzolo| {
                rajzolo.render(&mut nyers, ABLAK_SZEL);
            });

            // A kártya jobb felső belső sarka (1 px-rel a keret alatt és balra).
            let jobb = 272 + (cella_szel + festett_szel + 10) / 2 - 1;
            let fent = racs_y + fejlec_mag + 4 + (cella_meret - festett_mag) / 2 + 1;
            let vart_kek = if rejtett {
                // 0.45 átlátszatlanság fehér háttéren
                [
                    (255.0 - (255.0 - f32::from(SAROKJEL_SZIN[0])) * 0.45).round() as u8,
                    (255.0 - (255.0 - f32::from(SAROKJEL_SZIN[1])) * 0.45).round() as u8,
                    (255.0 - (255.0 - f32::from(SAROKJEL_SZIN[2])) * 0.45).round() as u8,
                ]
            } else {
                SAROKJEL_SZIN
            };

            let mut kekek = 0usize;
            for dy in 0..12 {
                for dx in 0..12 {
                    let p = nyers[(fent + dy) * ABLAK_SZEL + (jobb - 12 + dx)];
                    if szin_kozel([p.r, p.g, p.b], vart_kek, 12) {
                        kekek += 1;
                    }
                }
            }
            assert!(
                kekek >= 60,
                "{szel}x{mag}, {magas}px, rejtett={rejtett}: csak {kekek} sarokjel-képpont"
            );

            // A második cellán (`szerkesztett: false`) nem lehet kék sarokjel.
            let masodik_jobb = jobb + cella_szel;
            let masodik_kek = (0..12)
                .flat_map(|dy| (0..12).map(move |dx| (dx, dy)))
                .filter(|&(dx, dy)| {
                    let p = nyers[(fent + dy) * ABLAK_SZEL + (masodik_jobb - 12 + dx)];
                    szin_kozel([p.r, p.g, p.b], vart_kek, 12)
                })
                .count();
            assert_eq!(
                masodik_kek, 0,
                "{szel}x{mag}, {magas}px: szerkesztetlen cellán is van sarokjel"
            );
        }
    }
    Ok(())
}
