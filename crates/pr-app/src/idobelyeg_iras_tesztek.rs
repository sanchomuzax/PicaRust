use std::fs;
use std::path::PathBuf;
use std::time::{Duration, UNIX_EPOCH};

use super::*;
use crate::idobelyeg::{Idopont, NaptariNap};
use crate::kepernyokep::picasapy_referencia_fajl;

fn idopont(ev: i32, ho: u8, nap: u8, ora: u8, perc: u8, mp: u8) -> Result<Idopont, String> {
    let n = NaptariNap::uj(ev, ho, nap).ok_or("érvénytelen tesztnap")?;
    Idopont::uj(n, ora, perc, mp, 0).ok_or_else(|| "érvénytelen tesztidőpont".to_owned())
}

fn ideiglenes_mappa(nev: &str) -> Result<PathBuf, String> {
    let ut = std::env::temp_dir().join(format!("picarust-912-iras-{nev}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&ut);
    fs::create_dir_all(&ut).map_err(|h| h.to_string())?;
    Ok(ut)
}

#[test]
fn ket_valodi_jpeg_kimenete_egyezik_a_picasapyval_es_pixelek_valtozatlanok() -> Result<(), String> {
    for (be, ki, cel, vart_iso, vart_exif, vart_iptc) in [
        (
            "picasapy-idobelyeg/bemenet_1.jpg",
            "picasapy-idobelyeg/kimenet_1.jpg",
            idopont(2023, 7, 15, 9, 45, 30)?,
            "2023-07-15T09:45:30+02:00",
            "2023-07-15T09:45:30",
            ("20230715", "094530+0200"),
        ),
        (
            "picasapy-idobelyeg/bemenet_2.jpg",
            "picasapy-idobelyeg/kimenet_2.jpg",
            idopont(2023, 8, 6, 3, 30, 30)?,
            "2023-08-06T03:30:30+02:00",
            "2023-08-06T03:30:30",
            ("20230806", "033030+0200"),
        ),
    ] {
        let bemenet = fs::read(picasapy_referencia_fajl(be)?).map_err(|h| h.to_string())?;
        let vart = fs::read(picasapy_referencia_fajl(ki)?).map_err(|h| h.to_string())?;
        let kapott = jpeg_idobelyeg_beirva(&bemenet, cel, 7200)
            .ok_or_else(|| format!("{be}: nem adott JPEG kimenetet"))?;

        // A kimenet szegmens-sorrendje, EXIF/XMP/IPTC adatai és az SOS utáni képfarok
        // megegyeznek a PicasaPy kimenetével.
        let (kapott_szeg, kapott_sos) = jpeg_szegmensek(&kapott).ok_or("kapott JPEG")?;
        let (vart_szeg, vart_sos) = jpeg_szegmensek(&vart).ok_or("elvárt JPEG")?;
        assert_eq!(
            &kapott[kapott_sos..],
            &vart[vart_sos..],
            "{be} SOS utáni adatok eltérnek"
        );
        let kapott_jelolok: Vec<u8> = kapott_szeg
            .iter()
            .map(|(j, s)| szegmens_prioritas(*j, s))
            .collect();
        let vart_jelolok: Vec<u8> = vart_szeg
            .iter()
            .map(|(j, s)| szegmens_prioritas(*j, s))
            .collect();
        assert_eq!(kapott_jelolok, vart_jelolok, "{be} szegmens-sorrend eltér");

        // Valódi parserrel (`pr-meta`) ellenőrzött értékek és megmaradt mezők
        let meta_kapott = pr_meta::olvas(&kapott);
        let meta_vart = pr_meta::olvas(&vart);
        assert_eq!(meta_kapott.keszitve.as_deref(), Some(vart_exif));
        assert_eq!(meta_kapott.keszitve, meta_vart.keszitve);
        let iptc_kapott = pr_meta::iptc::olvas(&kapott);
        let iptc_vart = pr_meta::iptc::olvas(&vart);
        assert_eq!(iptc_kapott.felirat, iptc_vart.felirat);
        assert_eq!(iptc_kapott.kulcsszavak, iptc_vart.kulcsszavak);

        // XMP és IPTC tartalmi egyezés (a PicasaPy XML-szerializációjától függetlenül is)
        assert!(
            kapott
                .windows(vart_iso.len())
                .any(|w| w == vart_iso.as_bytes()),
            "{be}: hiányzó XMP dátum"
        );
        if be.ends_with("1.jpg") {
            assert!(
                kapott
                    .windows(b"Megmarado leiras".len())
                    .any(|w| w == b"Megmarado leiras"),
                "elveszett a meglévő XMP dc:description"
            );
        } else {
            assert_eq!(kapott, vart, "{be} bájtra egyezzen a PicasaPy kimenetével");
        }
        let app13_k = kapott_szeg
            .iter()
            .find(|(j, _)| *j == 0xed)
            .map(|(_, s)| s.as_slice())
            .ok_or("nincs APP13")?;
        let app13_v = vart_szeg
            .iter()
            .find(|(j, _)| *j == 0xed)
            .map(|(_, s)| s.as_slice())
            .ok_or("nincs elvárt APP13")?;
        assert_eq!(app13_k, app13_v, "{be} APP13/IPTC eltér");
        assert!(app13_k.windows(8).any(|w| w == vart_iptc.0.as_bytes()));
        assert!(app13_k.windows(11).any(|w| w == vart_iptc.1.as_bytes()));

        let be_kep = image::load_from_memory(&bemenet)
            .map_err(|h| h.to_string())?
            .to_rgb8();
        let ki_kep = image::load_from_memory(&kapott)
            .map_err(|h| h.to_string())?
            .to_rgb8();
        assert_eq!(be_kep.as_raw(), ki_kep.as_raw(), "{be} képpontjai eltérnek");
    }
    Ok(())
}

#[test]
fn valodi_png_erintetlen_marad_es_index_feluliras_lesz_belole() -> Result<(), String> {
    let gyoker = ideiglenes_mappa("png")?;
    let cel_png = gyoker.join("kep.png");
    let forras_png = fs::read(picasapy_referencia_fajl(
        "picasapy-idobelyeg/bemenet_3.png",
    )?)
    .map_err(|h| h.to_string())?;
    let vart_png = fs::read(picasapy_referencia_fajl(
        "picasapy-idobelyeg/kimenet_3.png",
    )?)
    .map_err(|h| h.to_string())?;
    fs::write(&cel_png, &forras_png).map_err(|h| h.to_string())?;

    let eredmeny = kep_idobelyeg_iras(&cel_png, idopont(2025, 1, 19, 0, 2, 10)?, 3600)?;
    assert_eq!(
        eredmeny,
        IrasEredmeny::IndexFeluliras {
            ut: cel_png.clone(),
            taken_at: "2025-01-19T00:02:10".to_owned(),
        }
    );
    assert_eq!(fs::read(&cel_png).map_err(|h| h.to_string())?, vart_png);
    let _ = fs::remove_dir_all(&gyoker);
    Ok(())
}

#[test]
fn lemezen_megorzi_az_eredeti_fajlidot_es_nem_nyul_az_inihez() -> Result<(), String> {
    let gyoker = ideiglenes_mappa("mtime-ini")?;
    let ini = gyoker.join(".picasa.ini");
    fs::write(&ini, b"[a.jpg]\r\nstar=yes\r\n").map_err(|h| h.to_string())?;
    let kep = gyoker.join("a.jpg");
    let forras = fs::read(picasapy_referencia_fajl(
        "picasapy-idobelyeg/bemenet_1.jpg",
    )?)
    .map_err(|h| h.to_string())?;
    fs::write(&kep, &forras).map_err(|h| h.to_string())?;
    let eredeti_mtime = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    fs::File::options()
        .write(true)
        .open(&kep)
        .and_then(|f| f.set_times(fs::FileTimes::new().set_modified(eredeti_mtime)))
        .map_err(|h| h.to_string())?;

    let eredmeny = kep_idobelyeg_iras(&kep, idopont(2023, 7, 15, 9, 45, 30)?, 7200)?;
    assert!(matches!(eredmeny, IrasEredmeny::ExifFrissitve { .. }));
    let utolso_mtime = fs::metadata(&kep)
        .map_err(|h| h.to_string())?
        .modified()
        .map_err(|h| h.to_string())?;
    assert_eq!(utolso_mtime, eredeti_mtime, "a módosítási idő megváltozott");
    assert_eq!(
        fs::read(&ini).map_err(|h| h.to_string())?,
        b"[a.jpg]\r\nstar=yes\r\n"
    );
    let _ = fs::remove_dir_all(&gyoker);
    Ok(())
}

#[test]
fn megszakitott_es_irasvedett_fajlnal_az_eredeti_kep_sertetlen_marad() -> Result<(), String> {
    let gyoker = ideiglenes_mappa("vedett")?;
    let eredeti = fs::read(picasapy_referencia_fajl(
        "picasapy-idobelyeg/bemenet_1.jpg",
    )?)
    .map_err(|h| h.to_string())?;

    // 1) Félbeszakított írás: az eredeti fájl sértetlen marad, .tmp takarítódik.
    let megszakitott = gyoker.join("megszakitott.jpg");
    fs::write(&megszakitott, &eredeti).map_err(|h| h.to_string())?;
    teszt_megszakitas_egyszer();
    assert!(kep_idobelyeg_iras(&megszakitott, idopont(2024, 1, 2, 3, 4, 5)?, 3600).is_err());
    assert_eq!(
        fs::read(&megszakitott).map_err(|h| h.to_string())?,
        eredeti,
        "megszakított írásnál módosult az eredeti kép"
    );
    assert!(
        !gyoker.join("megszakitott.jpg.tmp").exists(),
        "az ideiglenes fájl megmaradt"
    );

    // 2) Írásvédett JPEG: hiba, és a fájl bájtra sértetlen marad, miközben a többi kép elkészül.
    let vedett = gyoker.join("vedett.jpg");
    let jo = gyoker.join("jo.jpg");
    fs::write(&vedett, &eredeti).map_err(|h| h.to_string())?;
    fs::write(&jo, &eredeti).map_err(|h| h.to_string())?;
    let eredeti_eng = fs::metadata(&vedett)
        .map_err(|h| h.to_string())?
        .permissions();
    let mut engedely = eredeti_eng.clone();
    engedely.set_readonly(true);
    fs::set_permissions(&vedett, engedely).map_err(|h| h.to_string())?;

    let cel = idopont(2024, 1, 2, 3, 4, 5)?;
    let koteg = koteg_iras(&[(vedett.clone(), cel), (jo.clone(), cel)], None, |_, _| {});
    assert_eq!(koteg.hibak.len(), 1, "hibát várunk a védett képre");
    assert_eq!(
        koteg.frissitesek.len(),
        1,
        "a másik képnek el kell készülnie"
    );
    assert_eq!(
        fs::read(&vedett).map_err(|h| h.to_string())?,
        eredeti,
        "írásvédett fájlnál módosult az eredeti kép"
    );
    let jo_meta = pr_meta::olvas(&fs::read(&jo).map_err(|h| h.to_string())?);
    assert_eq!(jo_meta.keszitve.as_deref(), Some("2024-01-02T03:04:05"));

    // Takarítás
    let _ = fs::set_permissions(&vedett, eredeti_eng);
    let _ = fs::remove_dir_all(&gyoker);
    Ok(())
}
