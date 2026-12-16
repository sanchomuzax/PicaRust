//! A képnéző szerkesztőjének viselkedéspróbái (#546).

use super::{filters_mentese, render, Szerkeszto};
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
fn a_deritofeny_elonezet_nem_irja_at_a_lancot_az_egeralengedesig() -> Result<(), Box<dyn Error>> {
    let mut szerkeszto = Szerkeszto::betolt(2, String::new());

    assert_eq!(szerkeszto.deritofeny_elonezet(0.35), "fill=1,0.35;");
    assert!(szerkeszto.lanc().is_empty());
    assert!(szerkeszto.deritofeny_veglegesitese(0.35));
    assert_eq!(szerkeszto.lanc(), "fill=1,0.35;");
    assert_eq!(szerkeszto.visszavonas_felirat(), "Visszavonás: Derítőfény");
    assert!(szerkeszto.visszavonas());
    assert!(szerkeszto.lanc().is_empty());
    assert!(szerkeszto.ujra());
    assert_eq!(szerkeszto.lanc(), "fill=1,0.35;");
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
    assert_eq!(
        mentett,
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
