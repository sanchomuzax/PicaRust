//! A képnéző szerkesztőjének viselkedéspróbái (#546).

use super::{filters_mentese, filters_olvasasa, render, Szerkeszto};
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
fn tdd546_deritofeny_uj_reteget_fuz_nullanal_torol_es_undo_redo_visszaallit(
) -> Result<(), Box<dyn Error>> {
    let eredeti = "autocolor=1;fill=1,0.250000;";
    let mut szerkeszto = Szerkeszto::betolt(4, eredeti.to_owned());
    assert!((szerkeszto.feluleti_allapot().deritofeny - 0.25).abs() < 0.001);

    assert_eq!(
        szerkeszto.deritofeny_elonezet(0.5),
        "autocolor=1;fill=1,0.250000;fill=1,0.500000;"
    );
    assert_eq!(szerkeszto.lanc(), eredeti);
    assert!(szerkeszto.deritofeny_veglegesitese(0.5));
    assert_eq!(
        szerkeszto.lanc(),
        "autocolor=1;fill=1,0.250000;fill=1,0.500000;"
    );
    assert!((szerkeszto.feluleti_allapot().deritofeny - 0.5).abs() < 0.001);
    assert!(szerkeszto.visszavonas());
    assert_eq!(szerkeszto.lanc(), eredeti);
    assert!((szerkeszto.feluleti_allapot().deritofeny - 0.25).abs() < 0.001);
    assert!(szerkeszto.ujra());
    assert_eq!(
        szerkeszto.lanc(),
        "autocolor=1;fill=1,0.250000;fill=1,0.500000;"
    );
    assert!((szerkeszto.feluleti_allapot().deritofeny - 0.5).abs() < 0.001);

    assert!(szerkeszto.deritofeny_veglegesitese(0.0));
    assert_eq!(szerkeszto.lanc(), "autocolor=1;");
    Ok(())
}

#[test]
fn tdd546_filters_mentese_frissiti_backuphash_es_megtartja_cropot() -> Result<(), Box<dyn Error>> {
    let mappa = IdeiglenesMappa::uj()?;
    let ini = mappa.0.join(".picasa.ini");
    let eredeti = b"[kep.jpg]\r\nfilters=enhance=1;\r\ncrop=rect64(0123456789abcdef)\r\nbackuphash=regi\r\nmasik=valtozatlan\r\n";
    std::fs::write(&ini, eredeti)?;

    filters_mentese(&ini, "kep.jpg", "autocolor=1;")?;

    let mentett = std::fs::read(&ini)?;
    assert!(mentett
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

    filters_mentese(&ini, "kep.jpg", "enhance=1;autocolor=1;")?;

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
    let ui = include_str!("../ui/szerkeszto.slint");
    for kovetelmeny in [
        "width: 280px",
        "height: 25px",
        "39px, 39px, 40px, 39px, 40px, 39px, 40px",
        "Common Fixes",
        "Fine Tuning",
        "Jó napom van",
        "Automatikus kontraszt",
        "Automatikus szín",
        "Derítőfény",
    ] {
        assert!(
            ui.contains(kovetelmeny),
            "hiányzó felületi követelmény: {kovetelmeny}"
        );
    }
    Ok(())
}
