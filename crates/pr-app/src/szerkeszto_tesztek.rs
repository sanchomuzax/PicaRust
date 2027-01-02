//! A képnéző szerkesztőjének viselkedéspróbái (#546).

use super::{filters_mentese, filters_olvasasa, render, Elonezet, Szerkeszto};
use image::{Rgb, RgbImage};
use std::error::Error;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

static TESZT_SORSZAM: AtomicUsize = AtomicUsize::new(0);

struct IdeiglenesMappa(PathBuf);

impl IdeiglenesMappa {
    fn uj() -> io::Result<Self> {
        let sorszam = TESZT_SORSZAM.fetch_add(1, Ordering::Relaxed);
        let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or_else(|| io::Error::other("a munkafa gyökere megtalálható"))?
            .join(".tmp")
            .join(format!("szerkeszto-546-{}-{sorszam}", std::process::id()));
        let _ = std::fs::remove_dir_all(&gyoker);
        std::fs::create_dir_all(&gyoker)?;
        Ok(Self(gyoker))
    }
}

impl Drop for IdeiglenesMappa {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_meglevo_filters_lancbol_lepest_lehet_visszavonni_es_ujra() -> Result<(), Box<dyn Error>> {
    let mut szerkeszto = Szerkeszto::betolt(7, "enhance=1;autocolor=1;".to_owned());

    assert_eq!(szerkeszto.lanc(), "enhance=1;autocolor=1;");
    assert!(szerkeszto.visszavonhato());
    assert!(!szerkeszto.ujranezheto());
    assert_eq!(
        szerkeszto.visszavonas_felirat(),
        "Visszavonás: Automatikus szín"
    );
    assert!(szerkeszto.visszavonas());
    assert_eq!(szerkeszto.lanc(), "enhance=1;");
    assert_eq!(szerkeszto.ujra_felirat(), "Újra: Automatikus szín");
    assert!(szerkeszto.ujra());
    assert_eq!(szerkeszto.lanc(), "enhance=1;autocolor=1;");
    Ok(())
}

#[test]
fn tdd546_minden_ismert_undo_muvelet_a_picasapy_magyar_nevet_mutatja() {
    for (kulcs, nev) in [
        ("crossprocess", "Áttűnés"),
        ("unsharp", "Élesítés (régi)"),
        ("unsharp2", "Élesítés"),
        ("glow", "Ragyogás (régi)"),
        ("grain", "Régi filmszemcse"),
        ("picniktint", "Árnyalás"),
        ("dir_brite", "Irányított fényesség"),
        ("triple3", "Megvilágítási javítások (v3)"),
    ] {
        assert_eq!(super::muvelet_neve(kulcs), nev, "{kulcs}");
    }
    assert_eq!(super::muvelet_neve("ismeretlen"), "ismeretlen");
}

#[test]
fn az_egy_kattintasos_javitas_a_picasa_kulcsot_es_feliratot_hasznalja() -> Result<(), Box<dyn Error>>
{
    let mut szerkeszto = Szerkeszto::betolt(2, String::new());

    assert!(szerkeszto.effekt_alkalmazasa("enhance"));
    assert_eq!(szerkeszto.lanc(), "enhance=1;");
    assert_eq!(
        szerkeszto.visszavonas_felirat(),
        "Visszavonás: Jó napom van"
    );
    assert!(szerkeszto.effekt_alkalmazasa("autolight"));
    assert!(szerkeszto.effekt_alkalmazasa("autocolor"));
    assert_eq!(szerkeszto.lanc(), "enhance=1;autolight=1;autocolor=1;");
    Ok(())
}

#[test]
fn a_gyorsjavitas_megtartja_az_ismeretlen_lancot_es_az_utolso_ismetlest_tiltja(
) -> Result<(), Box<dyn Error>> {
    let mut szerkeszto = Szerkeszto::betolt(2, "plugin=x=y;enhance=1;vendor=opaque;".to_owned());

    assert!(szerkeszto.effekt_alkalmazasa("autolight"));
    assert_eq!(
        szerkeszto.lanc(),
        "plugin=x=y;enhance=1;vendor=opaque;autolight=1;"
    );
    assert!(!szerkeszto.effekt_alkalmazasa("autolight"));
    assert_eq!(
        szerkeszto.lanc(),
        "plugin=x=y;enhance=1;vendor=opaque;autolight=1;"
    );
    Ok(())
}

#[test]
fn tdd546_a_regi_ini_beolvasasa_es_a_hianyzo_lancveg_ervenyes() -> Result<(), Box<dyn Error>> {
    let mappa = IdeiglenesMappa::uj()?;
    let regi_ini = mappa.0.join("Picasa.ini");
    std::fs::write(&regi_ini, b"[kep.jpg]\nfilters=plugin=x;;autocolor=1")?;

    let lanc = filters_olvasasa(&mappa.0.join(".picasa.ini"), "kep.jpg")?;
    assert_eq!(lanc, "plugin=x;;autocolor=1");

    let mut szerkeszto = Szerkeszto::betolt(3, lanc);
    assert_eq!(
        szerkeszto.visszavonas_felirat(),
        "Visszavonás: Automatikus szín"
    );
    assert!(szerkeszto.visszavonas());
    assert_eq!(szerkeszto.lanc(), "plugin=x;;");
    assert_eq!(szerkeszto.visszavonas_felirat(), "Visszavonás: plugin");
    Ok(())
}

#[test]
fn tdd546_deritofeny_latogatasban_ugyanazt_a_reteget_frissiti() -> Result<(), Box<dyn Error>> {
    let mut szerkeszto = Szerkeszto::betolt(4, String::new());

    assert_eq!(szerkeszto.deritofeny_elonezet(0.5), "fill=1,0.500000;");
    assert!(szerkeszto.deritofeny_veglegesitese(0.5));
    assert_eq!(szerkeszto.lanc(), "fill=1,0.500000;");

    assert_eq!(szerkeszto.deritofeny_elonezet(0.2), "fill=1,0.200000;");
    assert_eq!(szerkeszto.lanc(), "fill=1,0.500000;");
    assert!(szerkeszto.deritofeny_veglegesitese(0.2));
    assert_eq!(szerkeszto.lanc(), "fill=1,0.200000;");
    assert_eq!(szerkeszto.visszavonas_felirat(), "Visszavonás: Derítőfény");

    assert!(szerkeszto.visszavonas());
    assert!(szerkeszto.lanc().is_empty());
    assert!(szerkeszto.ujra());
    assert_eq!(szerkeszto.lanc(), "fill=1,0.200000;");
    Ok(())
}

#[test]
fn tdd546_deritofeny_latogatas_megtartja_a_betoltott_fill_reteget() -> Result<(), Box<dyn Error>> {
    let eredeti = "autocolor=1;fill=1,0.250000;";
    let mut szerkeszto = Szerkeszto::betolt(4, eredeti.to_owned());

    assert_eq!(
        szerkeszto.deritofeny_elonezet(0.5),
        "autocolor=1;fill=1,0.250000;fill=1,0.500000;"
    );
    assert!(szerkeszto.deritofeny_veglegesitese(0.5));
    assert_eq!(
        szerkeszto.deritofeny_elonezet(0.2),
        "autocolor=1;fill=1,0.250000;fill=1,0.200000;"
    );
    assert!(szerkeszto.deritofeny_veglegesitese(0.2));
    assert_eq!(
        szerkeszto.lanc(),
        "autocolor=1;fill=1,0.250000;fill=1,0.200000;"
    );
    assert!(szerkeszto.visszavonas());
    assert_eq!(szerkeszto.lanc(), eredeti);
    Ok(())
}

#[test]
fn tdd546_deritofeny_csuszka_alaphelyzetu_megnyitaskor_undo_redo_utan_es_kepvaltaskor(
) -> Result<(), Box<dyn Error>> {
    let mut szerkeszto = Szerkeszto::betolt(5, "fill=1,0.250000;".to_owned());
    assert_eq!(szerkeszto.feluleti_allapot().deritofeny, 0.0);

    assert!(szerkeszto.deritofeny_veglegesitese(0.6));
    assert_eq!(szerkeszto.feluleti_allapot().deritofeny, 0.6);
    assert!(szerkeszto.visszavonas());
    assert_eq!(szerkeszto.feluleti_allapot().deritofeny, 0.0);
    assert!(szerkeszto.ujra());
    assert_eq!(szerkeszto.feluleti_allapot().deritofeny, 0.0);

    szerkeszto.betoltes_kezdese(8);
    assert_eq!(szerkeszto.feluleti_allapot().deritofeny, 0.0);
    assert!(szerkeszto.kep_betoltve(
        8,
        "fill=1,0.400000;".to_owned(),
        std::sync::Arc::new(RgbImage::new(1, 1))
    ));
    assert_eq!(szerkeszto.feluleti_allapot().deritofeny, 0.0);
    Ok(())
}

#[test]
fn tdd550_az_effekt_piszkozata_elonezetet_ad_de_megse_nem_modositja_a_lancot() {
    let mut szerkeszto = Szerkeszto::betolt(5, "autocolor=1;".to_owned());

    assert!(szerkeszto.effekt_piszkozat_kezdese("holga", "Holga=1,70.000000,30.000000,0.000000;"));
    assert_eq!(
        szerkeszto.effekt_piszkozat_lanc().as_deref(),
        Some("autocolor=1;Holga=1,70.000000,30.000000,0.000000;")
    );
    assert_eq!(szerkeszto.lanc(), "autocolor=1;");
    assert_eq!(
        szerkeszto.effekt_piszkozat_csuszka(0, 24.0).as_deref(),
        Some("autocolor=1;Holga=1,24.000000,30.000000,0.000000;")
    );
    assert_eq!(szerkeszto.lanc(), "autocolor=1;");
    assert_eq!(
        szerkeszto.visszavonas_felirat(),
        "Visszavonás: Automatikus szín"
    );
    assert_eq!(
        szerkeszto.effekt_piszkozat_megse().as_deref(),
        Some("autocolor=1;")
    );
    assert!(!szerkeszto.effekt_piszkozat_aktiv());
    assert_eq!(szerkeszto.lanc(), "autocolor=1;");
}

#[test]
fn tdd550_az_alkalmaz_egyetlen_undo_lepesben_rogziti_a_szint_es_jelolot() {
    let mut szerkeszto = Szerkeszto::betolt(5, "autocolor=1;".to_owned());

    assert!(szerkeszto.effekt_piszkozat_kezdese(
        "picnikfocalpixelate",
        "PicnikFocalPixelate=1,0.500000,0.500000,20.000000,50.000000,50.000000,0.000000,0;"
    ));
    assert!(szerkeszto.effekt_piszkozat_csuszka(2, 44.0).is_some());
    assert_eq!(
        szerkeszto.effekt_piszkozat_jelolo(6, true).as_deref(),
        Some("autocolor=1;PicnikFocalPixelate=1,0.500000,0.500000,44.000000,50.000000,50.000000,0.000000,1;")
    );
    assert!(szerkeszto.effekt_piszkozat_alkalmazasa());
    assert_eq!(
        szerkeszto.lanc(),
        "autocolor=1;PicnikFocalPixelate=1,0.500000,0.500000,44.000000,50.000000,50.000000,0.000000,1;"
    );
    assert_eq!(
        szerkeszto.visszavonas_felirat(),
        "Visszavonás: Képpontnövelés"
    );
    assert!(szerkeszto.visszavonas());
    assert_eq!(szerkeszto.lanc(), "autocolor=1;");
}

#[test]
fn tdd550_a_szines_piszkozat_a_picasa_alpha_alakjat_tarolja() {
    let mut szerkeszto = Szerkeszto::betolt(5, String::new());
    assert!(szerkeszto.effekt_piszkozat_kezdese("picniktint", "PicnikTint=1,0.000000,0080cfff;"));

    assert_eq!(
        szerkeszto.effekt_piszkozat_szin(1, "#12ab34").as_deref(),
        Some("PicnikTint=1,0.000000,0012ab34;")
    );
    assert!(szerkeszto.effekt_piszkozat_szin(1, "nem-szin").is_none());
    assert_eq!(
        szerkeszto.effekt_piszkozat_szin(1, "#12ab34").as_deref(),
        Some("PicnikTint=1,0.000000,0012ab34;")
    );
}

#[test]
fn tdd546_filters_mentese_crop_nelkul_torli_a_regi_crop_kulcsot() -> Result<(), Box<dyn Error>> {
    let mappa = IdeiglenesMappa::uj()?;
    let ini = mappa.0.join(".picasa.ini");
    let eredeti = b"[kep.jpg]\r\nfilters=enhance=1;\r\ncrop=rect64(0123456789abcdef)\r\nbackuphash=regi\r\nmasik=valtozatlan\r\n";
    std::fs::write(&ini, eredeti)?;

    filters_mentese(&ini, "kep.jpg", "autocolor=1;", None)?;

    let mentett = std::fs::read(&ini)?;
    assert!(!mentett
        .windows(b"crop=rect64(0123456789abcdef)".len())
        .any(|ablak| { ablak == b"crop=rect64(0123456789abcdef)" }));
    assert!(mentett
        .windows(b"masik=valtozatlan".len())
        .any(|ablak| { ablak == b"masik=valtozatlan" }));
    let szoveg = String::from_utf8(mentett)?;
    let backuphash = szoveg
        .lines()
        .find_map(|sor| sor.strip_prefix("backuphash="))
        .ok_or("hiányzó backuphash")?;
    assert_ne!(backuphash, "regi");
    assert!(backuphash.parse::<u16>().is_ok());
    Ok(())
}

#[test]
fn tdd546_filters_mentese_a_lanc_utolso_crop64_erteket_tarolja_es_undo_nelkul_torol(
) -> Result<(), Box<dyn Error>> {
    let mappa = IdeiglenesMappa::uj()?;
    let ini = mappa.0.join(".picasa.ini");
    std::fs::write(&ini, b"[kep.jpg]\r\ncrop=rect64(0000000000000000)\r\n")?;

    filters_mentese(
        &ini,
        "kep.jpg",
        "crop64=1,1000200030004000;crop64=1,40004000c000ffff;",
        Some("rect64(40004000c000ffff)"),
    )?;
    let utolso_vagas = std::fs::read_to_string(&ini)?;
    assert!(utolso_vagas.contains("crop=rect64(40004000c000ffff)"));

    filters_mentese(
        &ini,
        "kep.jpg",
        "crop64=1,1000200030004000;",
        Some("rect64(1000200030004000)"),
    )?;
    let visszavont_utolso = std::fs::read_to_string(&ini)?;
    assert!(visszavont_utolso.contains("crop=rect64(1000200030004000)"));

    filters_mentese(&ini, "kep.jpg", "autocolor=1;", None)?;
    let crop_nelkul = std::fs::read_to_string(&ini)?;
    assert!(!crop_nelkul.lines().any(|sor| sor.starts_with("crop=")));
    Ok(())
}

#[test]
fn tdd546_fuggetlen_effekt_nem_ir_crop_kulcsot_meglevo_crop64_melle() -> Result<(), Box<dyn Error>>
{
    let mappa = IdeiglenesMappa::uj()?;
    let ini = mappa.0.join(".picasa.ini");
    let lanc = "crop64=1,1000200030004000;";
    std::fs::write(&ini, format!("[kep.jpg]\nfilters={lanc}\n"))?;
    let kep = std::sync::Arc::new(RgbImage::new(1, 1));
    let mut szerkeszto = Szerkeszto::default();
    szerkeszto.betoltes_kezdese(5);
    assert!(szerkeszto.kep_betoltve_vagassal(5, lanc.to_owned(), None, None, kep));
    assert!(szerkeszto.effekt_alkalmazasa("autocolor"));

    filters_mentese(&ini, "kep.jpg", szerkeszto.lanc(), szerkeszto.crop())?;

    let mentett = std::fs::read_to_string(&ini)?;
    assert!(!mentett.lines().any(|sor| sor.starts_with("crop=")));
    Ok(())
}

#[test]
fn tdd546_crop64_modositas_utan_visszavonas_a_megnyitaskori_cropot_allitja_vissza(
) -> Result<(), Box<dyn Error>> {
    let nyitaskori_crop = "rect64(0123456789abcdef)";
    let mut szerkeszto = Szerkeszto::default();
    szerkeszto.betoltes_kezdese(6);
    assert!(szerkeszto.kep_betoltve_vagassal(
        6,
        "crop64=1,1000200030004000;".to_owned(),
        Some(nyitaskori_crop.to_owned()),
        None,
        std::sync::Arc::new(RgbImage::new(1, 1))
    ));

    szerkeszto.rogzit("crop64=1,40004000c000ffff;".to_owned(), "Vágás".to_owned());
    assert_eq!(szerkeszto.crop(), Some("rect64(40004000c000ffff)"));
    assert!(szerkeszto.visszavonas());
    assert_eq!(szerkeszto.crop(), Some(nyitaskori_crop));
    Ok(())
}

#[test]
fn tdd546_picasa_ini_teljes_undo_utan_ures_lancot_es_backupot_ir() -> Result<(), Box<dyn Error>> {
    let mappa = IdeiglenesMappa::uj()?;
    let ini = mappa.0.join(".picasa.ini");
    let regi = mappa.0.join("Picasa.ini");
    let eredeti = b"[kep.jpg]\r\nfilters=enhance=1;\r\ncaption=megmarad\r\nismeretlen=bajtra\r\n";
    std::fs::write(&regi, eredeti)?;

    filters_mentese(&ini, "kep.jpg", "", None)?;

    assert_eq!(filters_olvasasa(&ini, "kep.jpg")?, "");
    assert_eq!(std::fs::read(&regi)?, eredeti);
    let mentett = std::fs::read_to_string(&ini)?;
    assert!(mentett.contains("caption=megmarad"));
    assert!(mentett.contains("ismeretlen=bajtra"));
    assert!(!mentett.contains("filters="));
    Ok(())
}

#[test]
fn a_deritofeny_elonezet_nem_irja_at_a_lancot_az_egeralengedesig() -> Result<(), Box<dyn Error>> {
    let mut szerkeszto = Szerkeszto::betolt(2, String::new());

    assert_eq!(szerkeszto.deritofeny_elonezet(0.35), "fill=1,0.350000;");
    assert!(szerkeszto.lanc().is_empty());
    assert!(szerkeszto.deritofeny_veglegesitese(0.35));
    assert_eq!(szerkeszto.lanc(), "fill=1,0.350000;");
    assert_eq!(szerkeszto.visszavonas_felirat(), "Visszavonás: Derítőfény");
    assert!(szerkeszto.visszavonas());
    assert!(szerkeszto.lanc().is_empty());
    assert!(szerkeszto.ujra());
    assert_eq!(szerkeszto.lanc(), "fill=1,0.350000;");
    Ok(())
}

#[test]
fn a_lanc_az_eredeti_keprol_a_pr_render_teljes_kimenetet_adja() -> Result<(), Box<dyn Error>> {
    let kep = RgbImage::from_fn(24, 16, |x, y| {
        Rgb([
            ((x * 17 + y * 3 + 19) % 250 + 3) as u8,
            ((x * 5 + y * 23 + 31) % 250 + 3) as u8,
            ((x * 11 + y * 7 + 47) % 250 + 3) as u8,
        ])
    });
    let vart = pr_render::alkalmaz("autocolor=1;", &kep).map_err(io::Error::other)?;

    assert_eq!(
        render(&kep, "autocolor=1;").map_err(io::Error::other)?,
        vart
    );
    Ok(())
}

#[test]
fn a_filters_mentes_biztonsagi_masolatot_keszit_es_megorzi_a_mas_sorokat(
) -> Result<(), Box<dyn Error>> {
    let mappa = IdeiglenesMappa::uj()?;
    let ini = mappa.0.join(".picasa.ini");
    let eredeti = b"; megjegyzes\r\n[kep.jpg]\r\ncaption=felirat\r\nismeretlen=marad\r\n[Picasa]\r\nmasik=ertek\r\n";
    std::fs::write(&ini, eredeti)?;

    filters_mentese(&ini, "kep.jpg", "enhance=1;autocolor=1;", None)?;

    let mentett = std::fs::read(&ini)?;
    let biztonsagi = std::fs::read(ini.with_file_name(".picasa.ini.bak"))?;
    assert_eq!(biztonsagi, eredeti);
    let szoveg = String::from_utf8(mentett.clone())?;
    let backuphash = szoveg
        .lines()
        .find_map(|sor| sor.strip_prefix("backuphash="))
        .ok_or("hiányzó backuphash")?;
    assert!(backuphash.parse::<u16>().is_ok());
    let hash_sor = format!("backuphash={backuphash}\r\n");
    let hely = mentett
        .windows(hash_sor.len())
        .position(|ablak| ablak == hash_sor.as_bytes())
        .ok_or("hiányzó backuphash sor")?;
    let mut mentett_hash_nelkul = mentett;
    mentett_hash_nelkul.drain(hely..hely + hash_sor.len());
    assert_eq!(
        mentett_hash_nelkul,
        b"; megjegyzes\r\n[kep.jpg]\r\ncaption=felirat\r\nismeretlen=marad\r\nfilters=enhance=1;autocolor=1;\r\n[Picasa]\r\nmasik=ertek\r\n"
    );
    Ok(())
}

#[test]
fn az_editor_panel_megtartja_a_kotelezo_mereteket_es_a_kattinthato_allapotokat(
) -> Result<(), Box<dyn Error>> {
    use crate::ures_allapot::tesztek::probaablak;
    use slint::{ComponentHandle as _, PhysicalSize, Rgb8Pixel};

    for magassag in [675_u32, 680, 685] {
        let eredmeny: Result<(), String> = std::thread::spawn(move || {
            let (ablak, app) = probaablak()?;
            ablak.set_size(PhysicalSize::new(1000, magassag));
            app.set_nezo_nyitva(true);
            // a letiltott csempe képének próbájához: a Szöveg csempe alapból él (#814)
            app.global::<crate::SzovegCsempe>().set_elerheto(false);
            let mut sz = Szerkeszto::betolt(0, String::new());
            sz.kep_betoltve(0, String::new(), std::sync::Arc::new(RgbImage::new(32, 32)));
            app.set_szerkeszto_allapot(sz.feluleti_allapot());

            let szel = 1000_usize;
            let mut puffer = vec![Rgb8Pixel::default(); szel * (magassag as usize)];
            ablak.request_redraw();
            ablak.draw_if_needed(|rajzolo| {
                rajzolo.render(&mut puffer, szel);
            });
            let kep = RgbImage::from_fn(1000, magassag, |x, y| {
                let p = puffer[(y as usize) * szel + (x as usize)];
                Rgb([p.r, p.g, p.b])
            });

            // 1. Felső sáv (y=29..75) és a "Vissza a könyvtárhoz" gomb (8, 35, 118x34) kék nyila.
            assert_eq!(*kep.get_pixel(5, 50), Rgb([226, 226, 226]));
            assert_eq!(*kep.get_pixel(12, 35), Rgb([187, 187, 187]));
            let van_kek_nyil = (44..59).any(|y| {
                (15..32).any(|x| {
                    let Rgb([r, g, b]) = *kep.get_pixel(x, y);
                    b > r.saturating_add(40) && b > 140 && g > 90
                })
            });
            assert!(
                van_kek_nyil,
                "hiányzik a Vissza gomb kék nyila ({magassag})"
            );

            // 2. A 6 fül 46x25-ös cellákban (x=3..279, y=85..110), az 1. aktív, a többi szürke.
            assert_eq!(*kep.get_pixel(3, 85), Rgb([131, 167, 189]));
            assert_eq!(*kep.get_pixel(6, 88), Rgb([255, 255, 255]));
            for i in 1..6_u32 {
                let x0 = 3 + i * 46;
                assert_eq!(
                    *kep.get_pixel(x0, 85),
                    Rgb([205, 205, 205]),
                    "fül {i} keret"
                );
                assert_eq!(
                    *kep.get_pixel(x0 + 3, 88),
                    Rgb([225, 228, 231]),
                    "fül {i} háttér"
                );
            }

            // 3. A Visszavonás/Újra 132x26-os gombpár (x=7..139 és 144..276, 5 px hézag, y=372..398).
            assert_eq!(*kep.get_pixel(12, 372), Rgb([205, 205, 205]));
            assert_eq!(*kep.get_pixel(10, 375), Rgb([232, 232, 232]));
            assert_eq!(*kep.get_pixel(141, 385), Rgb([226, 226, 226]));
            assert_eq!(*kep.get_pixel(149, 372), Rgb([205, 205, 205]));

            // 4. Engedélyezett ("Vágás", x=37, y=120 és "Jó napom van", y=184) és a próbában letiltott ("Szöveg", x=118, y=248) csempék ikonkontrasztja (#552).
            fn min_fenyero(kep: &image::RgbImage, x0: u32, y0: u32) -> u8 {
                (y0..y0 + 30)
                    .flat_map(|y| (x0..x0 + 44).map(move |x| *kep.get_pixel(x, y)))
                    .map(|Rgb([r, g, b])| r.min(g).min(b))
                    .min()
                    .unwrap_or(255)
            }
            let vagas_min = min_fenyero(&kep, 37, 120);
            let jonap_min = min_fenyero(&kep, 37, 184);
            let szoveg_min = min_fenyero(&kep, 118, 248);
            assert!(
                vagas_min + 30 < szoveg_min && jonap_min + 30 < szoveg_min,
                "a letiltott csempe nem szürkébb: vágás={vagas_min}, jó napom van={jonap_min}, szöveg={szoveg_min}"
            );
            Ok(())
        })
        .join()
        .map_err(|_| io::Error::other("a tesztszál pánikolt"))?;
        eredmeny.map_err(io::Error::other)?;
    }
    Ok(())
}

#[test]
fn tdd546_nagy_kep_exif_tajolassal_forgatva_nyilik_es_szerkesztheto() -> Result<(), Box<dyn Error>>
{
    use crate::munkasok::{nagy_kep, Eredmeny, Foto};
    use image::codecs::jpeg::JpegEncoder;
    use std::sync::mpsc;
    use std::time::Duration;

    let mappa = IdeiglenesMappa::uj()?;
    let ut = mappa.0.join("tajolt.jpg");
    let crop = "rect64(40004000c000ffff)";
    // 120x80-as fekvő kép (bal fele piros, jobb fele kék) + EXIF Orientation=6 (90° CW -> 80x120 álló).
    let forras = RgbImage::from_fn(120, 80, |x, _| {
        if x < 60 {
            Rgb([220, 30, 30])
        } else {
            Rgb([30, 30, 220])
        }
    });
    let mut nyers_jpg = Vec::new();
    JpegEncoder::new_with_quality(&mut nyers_jpg, 95).encode_image(&forras)?;
    let exif_6: [u8; 36] = [
        0xff, 0xe1, 0x00, 0x22, 0x45, 0x78, 0x69, 0x66, 0x00, 0x00, 0x4d, 0x4d, 0x00, 0x2a, 0x00,
        0x00, 0x00, 0x08, 0x00, 0x01, 0x01, 0x12, 0x00, 0x03, 0x00, 0x00, 0x00, 0x01, 0x00, 0x06,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    ];
    let mut tajolt_jpg = Vec::with_capacity(nyers_jpg.len() + exif_6.len());
    tajolt_jpg.extend_from_slice(&nyers_jpg[..2]);
    tajolt_jpg.extend_from_slice(&exif_6);
    tajolt_jpg.extend_from_slice(&nyers_jpg[2..]);
    std::fs::write(&ut, &tajolt_jpg)?;
    std::fs::write(
        mappa.0.join(".picasa.ini"),
        format!("[tajolt.jpg]\nfilters=crop64=1,40004000c000ffff;\ncrop={crop}\n"),
    )?;

    let belyeg = pr_thumbs::belyegkep::betolt_vagy_keszit(
        &ut,
        tajolt_jpg.len() as u64,
        1,
        &mappa.0.join("gyorstar"),
        |_| {},
    )
    .map_err(io::Error::other)?;
    assert!(belyeg.szel < belyeg.mag, "a bélyegkép álló legyen");

    let (ki, be) = mpsc::channel();
    nagy_kep(
        0,
        1,
        Foto {
            ut,
            meret: tajolt_jpg.len() as u64,
            mtime_ns: 1,
        },
        None,
        ki,
    );
    // a felirat betöltése megelőzi a képet
    let szoveg = be.recv_timeout(Duration::from_secs(5))?;
    assert!(matches!(szoveg, Eredmeny::SzovegBetoltes { .. }));
    let eredmeny = be.recv_timeout(Duration::from_secs(5))?;
    let Eredmeny::Nagy { kep, eredeti, .. } = eredmeny else {
        return Err("nem Nagy eredmény érkezett".into());
    };
    let kep = kep.ok_or("hiányzó nagy kép")?;
    let eredeti = eredeti.ok_or("hiányzó eredeti kép")?.kep;
    assert_eq!(eredeti.dimensions(), (80, 120));
    let felso = eredeti.get_pixel(40, 20);
    let also = eredeti.get_pixel(40, 100);
    assert!(
        felso[0] > 180 && felso[2] < 80,
        "felül piros legyen: {felso:?}"
    );
    assert!(also[2] > 180 && also[0] < 80, "alul kék legyen: {also:?}");

    let vart = pr_render::vagas::alkalmaz_vagassal(
        &pr_render::vagas::tenyleges_lepesek("crop64=1,40004000c000ffff;", Some(crop)),
        &eredeti,
        1.0,
    );
    assert_eq!((kep.szel, kep.mag), vart.dimensions());
    assert_eq!(kep.rgb, vart.into_raw());

    let mut szerkeszto = Szerkeszto::default();
    szerkeszto.betoltes_kezdese(0);
    assert!(szerkeszto.kep_betoltve(0, String::new(), eredeti.clone()));
    assert!(szerkeszto.effekt_alkalmazasa("autocolor"));
    let szerkesztett = render(&eredeti, szerkeszto.lanc()).map_err(io::Error::other)?;
    assert_eq!(szerkesztett.dimensions(), (80, 120));
    Ok(())
}

#[test]
fn tdd546_elozetes_verzio_kirajzolasig_es_uj_betoltesig_ervenyes() -> Result<(), Box<dyn Error>> {
    let mut szerkeszto = Szerkeszto::default();
    szerkeszto.betoltes_kezdese(0);
    assert!(szerkeszto.kep_betoltve(0, String::new(), std::sync::Arc::new(RgbImage::new(2, 2))));

    let _ = szerkeszto.deritofeny_elonezet(0.3);
    let elso = szerkeszto.verzio();
    let _ = szerkeszto.deritofeny_elonezet(0.6);
    let masodik = szerkeszto.verzio();

    assert!(
        szerkeszto.eredmeny_ervenyes(0, elso),
        "a második előnézet előtt az első is kirajzolható"
    );
    szerkeszto.kep_kirajzolva(masodik);
    assert!(
        !szerkeszto.eredmeny_ervenyes(0, elso),
        "a második kirajzolása után az első már elavult"
    );

    szerkeszto.betoltes_kezdese(1);
    assert!(!szerkeszto.eredmeny_ervenyes(0, elso));
    assert!(!szerkeszto.eredmeny_ervenyes(0, masodik));
    assert!(!szerkeszto.eredmeny_ervenyes(1, elso));
    assert!(!szerkeszto.eredmeny_ervenyes(1, masodik));

    assert!(szerkeszto.kep_betoltve(1, String::new(), std::sync::Arc::new(RgbImage::new(2, 2))));
    let _ = szerkeszto.deritofeny_elonezet(0.4);
    let harmadik = szerkeszto.verzio();
    assert!(szerkeszto.eredmeny_ervenyes(1, harmadik));
    szerkeszto.uresre();
    assert!(!szerkeszto.eredmeny_ervenyes(1, harmadik));
    Ok(())
}

#[test]
fn tdd550_ansel_kepmeret_tartomany_szines_jelolo_lanc_ujranyitasa() -> Result<(), Box<dyn Error>> {
    let mut szerkeszto = Szerkeszto::default();
    szerkeszto.betoltes_kezdese(5);
    let kep = || Elonezet {
        kep: std::sync::Arc::new(RgbImage::new(150, 100)),
        arany: 0.025,
        forras_meret: (6001, 4003),
        foto: None,
    };
    let mentett_ansel = "Ansel=1,ff010203;ansel=1,ffabcdef;ansel=2,ff000000;ansel=1,invalid;";
    assert!(szerkeszto.kep_betoltve_vagassal(5, mentett_ansel.to_owned(), None, None, kep(),));

    assert!(szerkeszto.effekt_piszkozat_kezdese("focalzoom", "FocalZoom=1;"));
    let focalzoom = szerkeszto.effekt_piszkozat_parameterei();
    assert_eq!(focalzoom[3].maximum, 2001.5);
    assert_eq!(focalzoom[3].szam, 1005.75);
    assert!(szerkeszto.effekt_piszkozat_megse().is_some());

    assert!(szerkeszto.effekt_piszkozat_kezdese("ansel", "Ansel=1,ffffffff;"));
    assert_eq!(
        szerkeszto.effekt_piszkozat_parameterei()[0].szin,
        "#abcdef",
        "a legutóbbi érvényes Ansel-színnel indul újra"
    );
    assert!(szerkeszto.effekt_piszkozat_megse().is_some());

    let lanc = szerkeszto.lanc().to_owned();
    assert!(szerkeszto.kep_betoltve_vagassal(5, lanc, None, None, kep(),));
    assert!(szerkeszto.effekt_piszkozat_kezdese("border", "Border=1;"));
    let border = szerkeszto.effekt_piszkozat_parameterei();
    assert_eq!(border[2].maximum, 2001.5);
    assert!((border[5].maximum - 4003.0 / 6.0).abs() < 0.01);
    assert!(szerkeszto.effekt_piszkozat_megse().is_some());
    assert!(szerkeszto.effekt_piszkozat_kezdese("roundededges", "RoundedEdges=1;"));
    let rounded = szerkeszto.effekt_piszkozat_parameterei();
    assert_eq!(rounded[0].maximum, 2001.5);
    assert_eq!(rounded[0].szam, 400.3);
    assert!(szerkeszto.effekt_piszkozat_megse().is_some());

    assert!(szerkeszto.effekt_piszkozat_kezdese("sixties", "Sixties=1;"));
    assert!(szerkeszto.effekt_piszkozat_szin(1, "#112233").is_some());
    assert!(szerkeszto.effekt_piszkozat_jelolo(2, false).is_some());
    assert!(szerkeszto.effekt_piszkozat_alkalmazasa());
    assert!(szerkeszto.effekt_piszkozat_kezdese("tint", "Tint=1,0.500000,ffffffff;"));
    assert!(szerkeszto.effekt_piszkozat_szin(1, "#abcdef").is_some());
    assert!(szerkeszto.effekt_piszkozat_alkalmazasa());

    let mappa = IdeiglenesMappa::uj()?;
    let ini = mappa.0.join(".picasa.ini");
    std::fs::write(&ini, "[kep.jpg]\n")?;
    filters_mentese(&ini, "kep.jpg", szerkeszto.lanc(), szerkeszto.crop())?;
    let ujranyitott_lanc = filters_olvasasa(&ini, "kep.jpg")?;
    assert_eq!(ujranyitott_lanc, szerkeszto.lanc());
    assert!(ujranyitott_lanc.contains("Sixties=1,20.000000,00112233,0;"));
    assert!(ujranyitott_lanc.contains("Tint=1,0.500000,ffabcdef;"));
    let ujranyitott = Szerkeszto::betolt(5, ujranyitott_lanc);
    assert_eq!(ujranyitott.lanc(), szerkeszto.lanc());
    Ok(())
}

#[test]
fn tdd672_deritofeny_nullara_veglegesitese_elonezet_utan_nem_ad_fantom_verziot() {
    let mut szerkeszto = Szerkeszto::default();
    szerkeszto.betoltes_kezdese(1);
    assert!(szerkeszto.kep_betoltve(1, String::new(), std::sync::Arc::new(RgbImage::new(2, 2))));

    assert_eq!(szerkeszto.deritofeny_elonezet(0.5), "fill=1,0.500000;");
    assert_eq!(szerkeszto.deritofeny_elonezet(0.0), "");
    let elonezet_verzio = szerkeszto.verzio();
    assert!(!szerkeszto.deritofeny_veglegesitese(0.0));
    assert_eq!(szerkeszto.verzio(), elonezet_verzio);
    assert!(szerkeszto.eredmeny_ervenyes(1, elonezet_verzio));
    szerkeszto.kep_kirajzolva(elonezet_verzio);
    assert!(szerkeszto.render_kesz());

    assert_eq!(szerkeszto.deritofeny_elonezet(0.5), "fill=1,0.500000;");
    let korabbi_verzio = szerkeszto.verzio();
    assert!(!szerkeszto.deritofeny_veglegesitese(0.0));
    let uj_verzio = szerkeszto.verzio();
    assert!(uj_verzio > korabbi_verzio);
    assert!(szerkeszto.eredmeny_ervenyes(1, uj_verzio));
    szerkeszto.kep_kirajzolva(uj_verzio);
    assert!(!szerkeszto.eredmeny_ervenyes(1, korabbi_verzio));
    assert!(szerkeszto.render_kesz());
}

/// A PicasaPy `test_reanimated_eye_color_4097.py` sorai a szerkesztőn át: a festett vonásokat a
/// PicaRust nem értelmezi át, ezért a lánc bővítése és ini-mentése után is bájtra megmaradnak.
#[test]
fn a_vampirszem_festett_vonasai_mentes_utan_bajtra_megmaradnak_4097() -> Result<(), Box<dyn Error>>
{
    // a PicasaPy AABBA és ABABA sorai, és a számok írási alakja (1e-005, 1.23457e+006, -0)
    let vonasok = [
        "0.370000:0.11:17:1:0.07:0.31:0.1|0.2|0.3|0.4",
        "0.610000:0.22:91:1:0.5|0.6",
        "0.830000:0.33:45:0:0.13:0.77:0.7|0.8|0.9|0.95|0.15|0.25",
        "0.500000:0.44:0:0:0.35|0.45|0.55|0.65",
        "0.250000:0.55:180:1:0.07:0.31:0.05|0.06",
        "0.370000:0.11:17:1:0.07:0.31:0.1|0.2",
        "0.610000:0.22:91:1:0.07:0.31:0.5|0.6",
        "0.830000:0.33:45:1:0.07:0.31:0.7|0.8",
        "0.500000:0.44:0:1:0.07:0.31:0.35|0.45",
        "0.250000:0.55:180:1:0.07:0.31:0.05|0.06",
        "0.370000:1e-005:1.23457e+006:1:1e-005:1.23457e+006:-0|1e-005",
        "0.37:0.11:17:1",
        "0.37:0.11:17:1:0.07:0.31",
        "0.37:0.11:17:1:0.1|0.2",
        "0.37:0.11:17:1:0.07:0.31:0.1|0.2:extra",
    ];
    let regi = format!(
        "bw=1;ReanimatedEyeColor=1,6,20,{};future=1,x;",
        vonasok.join(",")
    );
    let mappa = IdeiglenesMappa::uj()?;
    let ini = mappa.0.join(".picasa.ini");
    std::fs::write(&ini, format!("[kep.jpg]\r\nfilters={regi}\r\n"))?;

    let mut szerkeszto = Szerkeszto::betolt(0, filters_olvasasa(&ini, "kep.jpg")?);
    szerkeszto.lancot_fuz("Invert=1;", "invert");
    filters_mentese(&ini, "kep.jpg", szerkeszto.lanc(), None)?;

    assert_eq!(
        filters_olvasasa(&ini, "kep.jpg")?,
        format!("{regi}Invert=1;")
    );
    assert!(szerkeszto.visszavonas());
    assert_eq!(szerkeszto.lanc(), regi);
    Ok(())
}
