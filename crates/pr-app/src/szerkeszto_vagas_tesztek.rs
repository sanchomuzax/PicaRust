//! A Vágás és Kiegyenesítés eszköz egységpróbái (#552).

use super::{crop64_lancbol, crop_lancbol, filters_mentese, Szerkeszto};
use crate::szerkeszto_vagas::{
    crop_tilt_utani_visszavetitese, ini_arcok_olvasasa, lanc_utolso_vagas_nelkul, lanc_vagassal,
    rect64_dekodol, rect64_kodol, vagatlan_lanc, VagasKeret,
};
use image::{Rgb, RgbImage};
use std::error::Error;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

static SORSZAM: AtomicUsize = AtomicUsize::new(1);

#[test]
fn tdd552_vagas_es_visszavonas_bajtra_megtartja_a_lanc_tobbi_lepeset() {
    let eredeti = "tilt=1,0.400000,0.000000;fill=1,0.500000;Invert=1;Unknown=aa;";
    let (vagott, helyben) = lanc_vagassal(eredeti, "1000200030004000");

    assert!(!helyben);
    assert_eq!(
        vagott,
        "tilt=1,0.400000,0.000000;fill=1,0.500000;Invert=1;Unknown=aa;crop64=1,1000200030004000;"
    );
    assert_eq!(vagatlan_lanc(&vagott), eredeti);
    assert_eq!(lanc_utolso_vagas_nelkul(&vagott).as_deref(), Some(eredeti));
}

struct TesztMappa(PathBuf);

impl TesztMappa {
    fn uj() -> io::Result<Self> {
        let sorszam = SORSZAM.fetch_add(1, Ordering::Relaxed);
        let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or_else(|| io::Error::other("a munkafa gyökere nem található"))?
            .join(".tmp")
            .join(format!("szerkeszto-552-{}-{sorszam}", std::process::id()));
        let _ = std::fs::remove_dir_all(&gyoker);
        std::fs::create_dir_all(&gyoker)?;
        Ok(Self(gyoker))
    }
}

impl Drop for TesztMappa {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn tdd552_arva_crop_kulcs_torlodik_autocolor_mentesekor_es_teljes_visszavonaskor(
) -> Result<(), Box<dyn Error>> {
    let mappa = TesztMappa::uj()?;
    let ini = mappa.0.join(".picasa.ini");
    std::fs::write(
        &ini,
        b"[kep.jpg]\r\ncrop=rect64(1000200030004000)\r\ncaption=megmarad\r\n",
    )?;
    let kep = Arc::new(RgbImage::from_pixel(40, 30, Rgb([80, 120, 160])));

    let mut szerkeszto = Szerkeszto::default();
    szerkeszto.betoltes_kezdese(1);
    assert!(szerkeszto.kep_betoltve_vagassal(
        1,
        String::new(),
        Some("rect64(1000200030004000)".to_owned()),
        None,
        Arc::clone(&kep),
    ));

    // Az Automatikus szín után a láncban nincs crop64, ezért a crop= kulcsnak el kell tűnnie.
    assert!(szerkeszto.effekt_alkalmazasa("autocolor"));
    assert_eq!(szerkeszto.crop(), None);
    filters_mentese(&ini, "kep.jpg", szerkeszto.lanc(), szerkeszto.crop())?;
    let mentett = std::fs::read_to_string(&ini)?;
    assert!(
        !mentett.lines().any(|sor| sor.starts_with("crop=")),
        "árva crop= kulcs maradt mentés után: {mentett}"
    );
    assert!(mentett.contains("caption=megmarad"));

    // Teljes visszavonás után is törlődve maradjon.
    assert!(szerkeszto.visszavonas());
    assert_eq!(szerkeszto.crop(), None);
    filters_mentese(&ini, "kep.jpg", szerkeszto.lanc(), szerkeszto.crop())?;
    let visszavont = std::fs::read_to_string(&ini)?;
    assert!(
        !visszavont.lines().any(|sor| sor.starts_with("crop=")),
        "teljes visszavonás után is visszaíródott a crop=: {visszavont}"
    );
    Ok(())
}

#[test]
fn tdd552_ismeretlen_lepes_utan_a_crop_kulcs_es_a_lanc_visszavonas_utan_is_megmarad(
) -> Result<(), Box<dyn Error>> {
    let mappa = TesztMappa::uj()?;
    let ini = mappa.0.join(".picasa.ini");
    let lanc = "Unknown=1;crop64=1,3f845bcb59418507;";
    let crop = "rect64(3f845bcb59418507)";
    std::fs::write(
        &ini,
        format!("[kep.jpg]\r\nfilters={lanc}\r\ncrop={crop}\r\n"),
    )?;
    let kep = Arc::new(RgbImage::from_pixel(40, 30, Rgb([80, 120, 160])));

    assert_eq!(crop64_lancbol(lanc), vec!["3f845bcb59418507"]);
    assert_eq!(crop_lancbol(lanc).as_deref(), Some(crop));

    let mut szerkeszto = Szerkeszto::default();
    szerkeszto.betoltes_kezdese(11);
    assert!(szerkeszto.kep_betoltve_vagassal(
        11,
        lanc.to_owned(),
        Some(crop.to_owned()),
        None,
        Arc::clone(&kep),
    ));
    assert_eq!(szerkeszto.hatalyos_crop(), Some(crop));

    assert!(szerkeszto.effekt_alkalmazasa("autocolor"));
    assert_eq!(szerkeszto.crop(), Some(crop));
    filters_mentese(&ini, "kep.jpg", szerkeszto.lanc(), szerkeszto.crop())?;
    let mentett = std::fs::read_to_string(&ini)?;
    assert!(mentett.contains("filters=Unknown=1;crop64=1,3f845bcb59418507;autocolor=1;"));
    assert!(mentett.contains(&format!("crop={crop}")));

    assert!(szerkeszto.visszavonas());
    assert_eq!(szerkeszto.lanc(), lanc);
    assert_eq!(szerkeszto.crop(), Some(crop));
    filters_mentese(&ini, "kep.jpg", szerkeszto.lanc(), szerkeszto.crop())?;
    let visszavont = std::fs::read_to_string(&ini)?;
    assert!(visszavont.contains(&format!("filters={lanc}")));
    assert!(visszavont.contains(&format!("crop={crop}")));

    let nagybetus = "CROP64=1,3f845bcb59418507;";
    assert!(crop64_lancbol(nagybetus).is_empty());
    assert_eq!(crop_lancbol(nagybetus), None);
    assert_eq!(vagatlan_lanc(nagybetus), nagybetus);
    Ok(())
}

#[test]
fn tdd552_vagas_alkalmazasa_filters_es_crop_kulcsot_is_ir_es_ujrairas_helyben_frissit(
) -> Result<(), Box<dyn Error>> {
    let mappa = TesztMappa::uj()?;
    let ini = mappa.0.join(".picasa.ini");
    std::fs::write(&ini, b"[kep.jpg]\r\ncaption=megmarad\r\n")?;
    let kep = Arc::new(RgbImage::from_pixel(400, 300, Rgb([50, 90, 140])));

    let mut szerkeszto = Szerkeszto::default();
    szerkeszto.betoltes_kezdese(2);
    assert!(szerkeszto.kep_betoltve_vagassal(2, String::new(), None, None, kep));

    let elso = VagasKeret {
        bal: 0.25,
        felso: 0.25,
        jobb: 0.75,
        also: 0.75,
    };
    let vart_hex = rect64_kodol(elso).ok_or("a rect64 kódolás nem adott értéket")?;
    assert_eq!(vart_hex, "40004000c000c000");

    assert!(szerkeszto.vagas_alkalmazasa(elso, (400, 300)));
    assert_eq!(szerkeszto.lanc(), format!("crop64=1,{vart_hex};"));
    assert_eq!(
        szerkeszto.crop(),
        Some(format!("rect64({vart_hex})").as_str())
    );
    assert_eq!(szerkeszto.visszavonas_felirat(), "Visszavonás: Vágás");

    // Azonos keret újbóli alkalmazása nem végez változtatást.
    let valtozatlan_verzio = szerkeszto.verzio();
    let valtozatlan_lanc = szerkeszto.lanc().to_owned();
    let valtozatlan_visszavonas = szerkeszto.visszavonas_felirat().to_owned();
    assert!(!szerkeszto.vagas_alkalmazasa(elso, (400, 300)));
    assert_eq!(szerkeszto.verzio(), valtozatlan_verzio);
    assert_eq!(szerkeszto.lanc(), valtozatlan_lanc);
    assert_eq!(szerkeszto.visszavonas_felirat(), valtozatlan_visszavonas);

    // Másik vágás a lánc végén álló crop64-et helyben frissíti, új Undo lépés nélkül.
    let masodik = VagasKeret {
        bal: 0.1,
        felso: 0.1,
        jobb: 0.9,
        also: 0.9,
    };
    let masodik_hex = rect64_kodol(masodik).ok_or("a második rect64 kódolás üres")?;
    assert!(szerkeszto.vagas_alkalmazasa(masodik, (400, 300)));
    assert_eq!(szerkeszto.lanc(), format!("crop64=1,{masodik_hex};"));
    assert_eq!(
        szerkeszto.crop(),
        Some(format!("rect64({masodik_hex})").as_str())
    );

    filters_mentese(&ini, "kep.jpg", szerkeszto.lanc(), szerkeszto.crop())?;
    let mentett = std::fs::read_to_string(&ini)?;
    assert!(mentett.contains(&format!("filters=crop64=1,{masodik_hex};")));
    assert!(mentett.contains(&format!("crop=rect64({masodik_hex})")));

    // Egyetlen visszavonás visszaállítja a legelső vágás előtti állapotot.
    assert!(szerkeszto.visszavonas());
    assert_eq!(szerkeszto.lanc(), "");
    assert_eq!(szerkeszto.crop(), None);

    // Újra után az Alaphelyzet törli a vágást.
    assert!(szerkeszto.ujra());
    assert!(szerkeszto.vagas_alaphelyzet());
    assert_eq!(szerkeszto.lanc(), "");
    assert_eq!(szerkeszto.crop(), None);
    filters_mentese(&ini, "kep.jpg", szerkeszto.lanc(), szerkeszto.crop())?;
    let alap_ini = std::fs::read_to_string(&ini)?;
    assert!(!alap_ini.lines().any(|sor| sor.starts_with("crop=")));
    assert!(!alap_ini.contains("crop64="));

    // Oda-vissza rect64 dekódolás.
    let dekodolt = rect64_dekodol(&format!("rect64({vart_hex})")).ok_or("dekódolás sikertelen")?;
    assert!((dekodolt.bal - 0.25).abs() < 0.001);
    assert!((dekodolt.jobb - 0.75).abs() < 0.001);
    Ok(())
}

#[test]
fn tdd552_vagas_tilt_utan_visszavetit_a_forraskep_terebe() -> Result<(), Box<dyn Error>> {
    let keret = VagasKeret {
        bal: 0.1,
        felso: 0.2,
        jobb: 0.6,
        also: 0.5,
    };
    let vetitett = crop_tilt_utani_visszavetitese(keret, 400, 300, &[0.5])
        .ok_or("visszavetés nem adott eredményt")?;
    assert_ne!(
        vetitett, keret,
        "tilt után a visszavetített keret térjen el"
    );
    assert!(
        (vetitett.szelesseg() * 400.0 / (vetitett.magassag() * 300.0)
            - (0.5 * 400.0) / (0.3 * 300.0))
            .abs()
            < 0.03
    );
    assert!(vetitett.bal >= 0.0 && vetitett.jobb <= 1.0);
    assert!(vetitett.felso >= 0.0 && vetitett.also <= 1.0);
    Ok(())
}

#[test]
fn tdd552_az_ini_faces_kulcsabol_normalt_arc_teglalapot_olvas() -> Result<(), Box<dyn Error>> {
    let mappa = TesztMappa::uj()?;
    let ini = mappa.0.join(".picasa.ini");
    std::fs::write(
        &ini,
        b"[kep.jpg]\r\nfaces=rect64(3f845bcb59418507),0123456789abcdef\r\n",
    )?;
    let arcok = ini_arcok_olvasasa(&ini, "kep.jpg");
    assert_eq!(arcok.len(), 1);
    let [bal, felso, jobb, also] = arcok[0];
    assert!(0.0 <= bal && bal < jobb && jobb <= 1.0);
    assert!(0.0 <= felso && felso < also && also <= 1.0);
    // másik fájl szakaszában nincs arc
    assert!(ini_arcok_olvasasa(&ini, "masik.jpg").is_empty());
    Ok(())
}

#[test]
fn tdd552_kiegyenesites_elonezet_veglegesites_es_megszakitas() -> Result<(), Box<dyn Error>> {
    let mut szerkeszto = Szerkeszto::betolt(9, "enhance=1;".to_owned());
    assert_eq!(
        szerkeszto.tilt_elonezet(0.4),
        "enhance=1;tilt=1,0.400000,0.000000;"
    );
    assert_eq!(szerkeszto.lanc(), "enhance=1;");

    assert!(!szerkeszto.tilt_veglegesitese(0.0));
    assert!(szerkeszto.tilt_veglegesitese(0.4));
    assert_eq!(szerkeszto.lanc(), "enhance=1;tilt=1,0.400000,0.000000;");
    assert_eq!(
        szerkeszto.visszavonas_felirat(),
        "Visszavonás: Kiegyenesítés"
    );

    assert!(szerkeszto.visszavonas());
    assert_eq!(szerkeszto.lanc(), "enhance=1;");
    Ok(())
}
