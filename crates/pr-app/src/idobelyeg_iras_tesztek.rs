use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

use super::*;
use crate::idobelyeg::{Idopont, NaptariNap};
use crate::kepernyokep::picasapy_referencia_fajl;

fn idopont(ev: i32, ho: u8, nap: u8, ora: u8, perc: u8, mp: u8) -> Result<Idopont, String> {
    let n = NaptariNap::uj(ev, ho, nap).ok_or("érvénytelen tesztnap")?;
    Idopont::uj(n, ora, perc, mp, 0).ok_or_else(|| "érvénytelen tesztidőpont".to_owned())
}

/// A próbák rögzített, +02:00 eltolása (a PicasaPy-mérés nyári időpontjaihoz).
fn nyari(cel: Idopont) -> Result<HelyiIdo, String> {
    helyi_ido(cel, |_| 7200).ok_or_else(|| "átszámítás".to_owned())
}

/// Egy JPEG XMP-csomagja (a jelölő nélkül).
fn xmp_csomag(jpeg: &[u8]) -> Result<Vec<u8>, String> {
    let (szegmensek, _) = jpeg_szegmensek(jpeg).ok_or("JPEG")?;
    szegmensek
        .iter()
        .find(|(j, s)| *j == 0xe1 && s.get(4..).is_some_and(|t| t.starts_with(XMP_ID)))
        .and_then(|(_, s)| s.get(4 + XMP_ID.len()..))
        .map(<[u8]>::to_vec)
        .ok_or_else(|| "nincs XMP".to_owned())
}

/// Tartalmi alak XML-elemzővel; hibás XML-re hiba.
fn kanonikus(xmp: &[u8]) -> Result<String, String> {
    pr_meta::xmp::csomag_kanonikus(xmp)
        .ok_or_else(|| format!("hibás XML: {}", String::from_utf8_lossy(xmp)))
}

fn minta(nev: &str) -> Result<Vec<u8>, String> {
    fs::read(picasapy_referencia_fajl(&format!(
        "picasapy-idobelyeg/{nev}"
    ))?)
    .map_err(|h| h.to_string())
}

fn ideiglenes_mappa(nev: &str) -> Result<PathBuf, String> {
    let ut = std::env::temp_dir().join(format!("picarust-912-iras-{nev}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&ut);
    fs::create_dir_all(&ut).map_err(|h| h.to_string())?;
    Ok(ut)
}

/// Egy bemenet PicaRust-kimenete a PicasaPy-éval összevetve: szegmens-sorrend, EXIF, XMP, IPTC,
/// a többi adat és a képpontok; `bajtra` esetén a teljes fájl.
fn vesd_ossze_a_picasapyval(
    (be, ki): (&str, &str),
    cel: Idopont,
    (vart_iso, vart_exif): (&str, &str),
    vart_iptc: (&str, &str),
    bajtra: bool,
) -> Result<(), String> {
    let bemenet = fs::read(picasapy_referencia_fajl(be)?).map_err(|h| h.to_string())?;
    let vart = fs::read(picasapy_referencia_fajl(ki)?).map_err(|h| h.to_string())?;
    let kapott = jpeg_idobelyeg_beirva(&bemenet, cel, nyari(cel)?)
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
    // L16: a dátumot nem hordozó szegmensek (JFIF, ICC, megjegyzés, táblák) bájtra maradnak
    let egyeb = |szegmensek: &SzegmensLista| -> Vec<Vec<u8>> {
        szegmensek
            .iter()
            .filter(|(j, s)| matches!(szegmens_prioritas(*j, s), 0 | 4))
            .map(|(_, s)| s.clone())
            .collect()
    };
    let (be_szeg, _) = jpeg_szegmensek(&bemenet).ok_or("bemeneti JPEG")?;
    assert!(!egyeb(&be_szeg).is_empty());
    assert_eq!(
        egyeb(&kapott_szeg),
        egyeb(&be_szeg),
        "{be} többi adata változott"
    );

    // Valódi parserrel (`pr-meta`) ellenőrzött értékek és megmaradt mezők
    let meta_kapott = pr_meta::olvas(&kapott);
    let meta_vart = pr_meta::olvas(&vart);
    assert_eq!(meta_kapott.keszitve.as_deref(), Some(vart_exif));
    assert_eq!(meta_kapott.keszitve, meta_vart.keszitve);
    let iptc_kapott = pr_meta::iptc::olvas(&kapott);
    let iptc_vart = pr_meta::iptc::olvas(&vart);
    assert_eq!(iptc_kapott.felirat, iptc_vart.felirat);
    assert_eq!(iptc_kapott.kulcsszavak, iptc_vart.kulcsszavak);

    // Az XMP XML-elemzővel beolvasható és a PicasaPy-éval azonos tartalmú, az EXIF szegmens
    // (a többi címkével együtt) bájtra egyezik.
    assert_eq!(
        kanonikus(&xmp_csomag(&kapott)?)?,
        kanonikus(&xmp_csomag(&vart)?)?,
        "{be} XMP-tartalma eltér"
    );
    assert!(kanonikus(&xmp_csomag(&kapott)?)?.contains(vart_iso));
    let exif = |szegmensek: &SzegmensLista| {
        szegmensek
            .iter()
            .find(|(j, s)| *j == 0xe1 && s.get(4..).is_some_and(|t| t.starts_with(EXIF_ID)))
            .map(|(_, s)| s.clone())
    };
    assert_eq!(exif(&kapott_szeg), exif(&vart_szeg), "{be} EXIF eltér");
    if bajtra {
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
    Ok(())
}

#[test]
fn ket_valodi_jpeg_kimenete_egyezik_a_picasapyval_es_pixelek_valtozatlanok() -> Result<(), String> {
    vesd_ossze_a_picasapyval(
        (
            "picasapy-idobelyeg/bemenet_1.jpg",
            "picasapy-idobelyeg/kimenet_1.jpg",
        ),
        idopont(2023, 7, 15, 9, 45, 30)?,
        ("2023-07-15T09:45:30+02:00", "2023-07-15T09:45:30"),
        ("20230715", "094530+0200"),
        false,
    )?;
    vesd_ossze_a_picasapyval(
        (
            "picasapy-idobelyeg/bemenet_2.jpg",
            "picasapy-idobelyeg/kimenet_2.jpg",
        ),
        idopont(2023, 8, 6, 3, 30, 30)?,
        ("2023-08-06T03:30:30+02:00", "2023-08-06T03:30:30"),
        ("20230806", "033030+0200"),
        true,
    )
}

/// EXIF nélküli és big-endian (`MM`) JPEG: a PicasaPy írójával bájtra azonos kimenet.
#[test]
fn exif_nelkuli_es_big_endian_jpeg_kimenete_a_picasapy_szerinti() -> Result<(), String> {
    for nev in ["exif_nelkul", "big_endian"] {
        vesd_ossze_a_picasapyval(
            (
                &format!("picasapy-idobelyeg/{nev}_be.jpg"),
                &format!("picasapy-idobelyeg/{nev}_ki.jpg"),
            ),
            idopont(2023, 7, 15, 9, 45, 30)?,
            ("2023-07-15T09:45:30+02:00", "2023-07-15T09:45:30"),
            ("20230715", "094530+0200"),
            true,
        )?;
    }
    Ok(())
}

/// A PicasaPy a gyökéren kívüli, nem UTF-8 bájt mellett is frissíti az XMP-dátumot.
#[test]
fn a_gyokeren_kivuli_nem_utf8_bajt_mellett_is_frissul_az_xmp() -> Result<(), String> {
    let be = minta("xmp_kivuli_bajt_be.xml")?;
    let vart = minta("xmp_kivuli_bajt_ki.xml")?;
    let kapott =
        idobelyeg_xmp(Some(&be), "2023-07-15T09:45:30+02:00").ok_or("a csomag nem frissült")?;
    // [gyökér előtti bájtok, gyökér, gyökér utáni bájtok]
    let reszek = |csomag: &[u8]| -> Result<[Vec<u8>; 3], String> {
        let kezdet = b"<x:xmpmeta";
        let zaro = b"</x:xmpmeta>";
        let kezd = csomag
            .windows(kezdet.len())
            .position(|a| a == kezdet)
            .ok_or("nincs gyökér")?;
        let veg = csomag
            .windows(zaro.len())
            .position(|a| a == zaro)
            .ok_or("nincs záró elem")?
            + zaro.len();
        Ok([
            csomag[..kezd].to_vec(),
            csomag[kezd..veg].to_vec(),
            csomag[veg..].to_vec(),
        ])
    };
    let [elotte, gyoker, utana] = reszek(&kapott)?;
    let [vart_elotte, vart_gyoker, vart_utana] = reszek(&vart)?;
    assert_eq!(elotte, vart_elotte);
    assert_eq!(utana, vart_utana);
    assert_eq!(kanonikus(&gyoker)?, kanonikus(&vart_gyoker)?);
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

    let cel = idopont(2025, 1, 19, 0, 2, 10)?;
    let eredmeny = kep_idobelyeg_iras(&cel_png, cel, nyari(cel)?)?;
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

    let cel = idopont(2023, 7, 15, 9, 45, 30)?;
    let eredmeny = kep_idobelyeg_iras(&kep, cel, nyari(cel)?)?;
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

/// A mérés módja: `tests/idobelyeg_viselkedes_picasapy.py`, eredménye `viselkedes.txt`: a
/// PicasaPy a sérült fájlt érintetlenül hagyja, a dátum indexfelülírás lesz; a 0444-es JPEG-et
/// (írható mappában) átírja; a fejlécben hulladékot tartalmazót is átírja; hibát sosem jelez.
#[test]
fn serult_es_megszakitott_fajl_erintetlen_az_irasvedett_atirodik() -> Result<(), String> {
    let meres = String::from_utf8(minta("viselkedes.txt")?).map_err(|h| h.to_string())?;
    for vart in [
        "fajl b_irasvedett.jpg bajtra_azonos=False",
        "fajl c_serult.jpg bajtra_azonos=True",
        "fajl d_szemet.jpg bajtra_azonos=False",
        "hibajelzes_db=0",
    ] {
        assert!(meres.contains(vart), "a mérés megváltozott: {vart}");
    }
    let gyoker = ideiglenes_mappa("vedett")?;
    let eredeti = minta("bemenet_1.jpg")?;
    let hatar = 4 + usize::from(u16::from_be_bytes([eredeti[4], eredeti[5]]));
    let cel = idopont(2024, 1, 2, 3, 4, 5)?;
    let feluliras = |ut: &std::path::Path| IrasEredmeny::IndexFeluliras {
        ut: ut.to_path_buf(),
        taken_at: "2024-01-02T03:04:05".to_owned(),
    };

    // 1) Félbeszakított írás: az eredeti fájl sértetlen marad, a .tmp takarítódik.
    let megszakitott = gyoker.join("megszakitott.jpg");
    fs::write(&megszakitott, &eredeti).map_err(|h| h.to_string())?;
    teszt_megszakitas_egyszer();
    assert_eq!(
        kep_idobelyeg_iras(&megszakitott, cel, nyari(cel)?)?,
        feluliras(&megszakitott)
    );
    assert_eq!(fs::read(&megszakitott).map_err(|h| h.to_string())?, eredeti);
    assert!(!gyoker.join("megszakitott.jpg.tmp").exists());

    // 2) Csonka szegmens és nem JPEG tartalom .jpg néven: indexfelülírás, a fájl bájtra azonos.
    for (nev, tartalom) in [
        ("serult.jpg", &eredeti[..hatar + 12]),
        ("nem_jpeg.jpg", &b"nem kep"[..]),
    ] {
        let ut = gyoker.join(nev);
        fs::write(&ut, tartalom).map_err(|h| h.to_string())?;
        assert_eq!(kep_idobelyeg_iras(&ut, cel, nyari(cel)?)?, feluliras(&ut));
        assert_eq!(fs::read(&ut).map_err(|h| h.to_string())?, tartalom);
    }

    // 3) Hulladék a fejlécben: a PicasaPy ott megáll, és a maradékot változatlanul viszi tovább.
    let szemet = gyoker.join("szemet.jpg");
    let tartalom = [&eredeti[..hatar], b"\x00\x01szemet", &eredeti[hatar..]].concat();
    fs::write(&szemet, &tartalom).map_err(|h| h.to_string())?;
    assert!(matches!(
        kep_idobelyeg_iras(&szemet, cel, nyari(cel)?)?,
        IrasEredmeny::ExifFrissitve { .. }
    ));
    let uj = fs::read(&szemet).map_err(|h| h.to_string())?;
    assert!(uj.ends_with(&tartalom[hatar..]), "a maradék megváltozott");
    assert_eq!(
        pr_meta::olvas(&uj).keszitve.as_deref(),
        Some("2024-01-02T03:04:05")
    );

    // 4) Írásvédett JPEG a kötegben: Linuxon átíródik és védett marad, Windowson (mint az
    // `os.replace`) érintetlen; hiányzó fájlnál jön hiba.
    let vedett = gyoker.join("vedett.jpg");
    fs::write(&vedett, &eredeti).map_err(|h| h.to_string())?;
    let eredeti_eng = fs::metadata(&vedett)
        .map_err(|h| h.to_string())?
        .permissions();
    let mut engedely = eredeti_eng.clone();
    engedely.set_readonly(true);
    fs::set_permissions(&vedett, engedely).map_err(|h| h.to_string())?;
    let koteg = koteg_iras(
        &[(vedett.clone(), cel), (gyoker.join("nincs.jpg"), cel)],
        None,
        |_, _| true,
    );
    assert_eq!(koteg.hibak.len(), 1, "csak a hiányzó fájl hiba");
    assert_eq!(koteg.frissitesek.len(), 1);
    assert_eq!(koteg.frissitesek[0].exif_frissult, !cfg!(windows));
    assert!(fs::metadata(&vedett)
        .map_err(|h| h.to_string())?
        .permissions()
        .readonly());
    assert_eq!(
        fs::read(&vedett).map_err(|h| h.to_string())? == eredeti,
        cfg!(windows)
    );

    let _ = fs::set_permissions(&vedett, eredeti_eng);
    let _ = fs::remove_dir_all(&gyoker);
    Ok(())
}

/// L1, L7: a PicasaPy kimenetével tartalmilag azonos, XML-elemzővel olvasható csomag.
#[test]
fn az_xmp_alakok_a_picasapyval_egyezo_tartalmat_adnak() -> Result<(), String> {
    let uj = "2023-07-15T09:45:30+02:00";
    for nev in [
        "nevter_nelkul",
        "mas_elotag",
        "leiras_nelkul",
        "rdf_nelkul",
        "onzaro_elem",
    ] {
        let be = minta(&format!("xmp_{nev}_be.xml"))?;
        let ki = idobelyeg_xmp(Some(&be), uj).ok_or_else(|| format!("{nev}: nincs kimenet"))?;
        assert_eq!(
            kanonikus(&ki)?,
            kanonikus(&minta(&format!("xmp_{nev}_ki.xml"))?)?,
            "{nev}"
        );
    }
    // `xmpmeta` nélküli csomagot a PicasaPy érintetlenül hagy (#912, L5): nincs cserecsomag, a
    // fájlban a mért kimenet, vagyis a bemenet marad.
    let be = minta("xmp_gyoker_nelkul_be.xml")?;
    assert_eq!(be, minta("xmp_gyoker_nelkul_ki.xml")?);
    assert_eq!(idobelyeg_xmp(Some(&be), uj), None, "gyoker_nelkul");
    // idegen névtérre kötött `exif` előtag mellé sem kerülhet hibás attribútum
    let idegen = concat!(
        "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\" xmlns:exif=\"urn:mas\">",
        "<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">",
        "<rdf:Description rdf:about=\"\"/></rdf:RDF></x:xmpmeta>"
    );
    let ki = idobelyeg_xmp(Some(idegen.as_bytes()), uj).ok_or("idegen előtag")?;
    assert!(kanonikus(&ki)?.contains("{http://ns.adobe.com/exif/1.0/}DateTimeOriginal="));
    Ok(())
}

/// L6: a Europe/Budapest óraátállásainál a PicasaPy (`astimezone`, `fold=0`) ideje és eltolása.
#[test]
fn az_oraatallas_ket_oraja_a_picasapy_eltolasat_adja() -> Result<(), String> {
    // 2023: nyári idő 03-26 01:00 UTC-től 10-29 01:00 UTC-ig
    let budapest = |utc: i64| {
        if (1_679_792_400..1_698_541_200).contains(&utc) {
            7_200
        } else {
            3_600
        }
    };
    let meres = String::from_utf8(minta("viselkedes.txt")?).map_err(|h| h.to_string())?;
    let mut mert = 0;
    for sor in meres.lines().filter_map(|s| s.strip_prefix("ora ")) {
        let (cel, tobbi) = sor.split_once(" xmp=").ok_or("mérési sor")?;
        let (xmp, iptc) = tobbi.split_once(" iptc=").ok_or("mérési sor")?;
        let cel = Idopont::elemez(cel).ok_or("mért idő")?;
        let helyi = helyi_ido(cel, budapest).ok_or("átszámítás")?;
        let (kapott_xmp, datum, ido) = app_alakok(helyi);
        assert_eq!(kapott_xmp, xmp, "{sor}");
        assert_eq!(format!("{datum} {ido}"), iptc, "{sor}");
        mert += 1;
    }
    assert_eq!(mert, 3);
    Ok(())
}

/// L2: a köteg közben megszakadva is az index adja a már átírt képek új idejét.
#[test]
fn a_felbeszakadt_koteg_mar_atirt_kepei_az_uj_idot_kapjak_az_indexben() -> Result<(), String> {
    let gyoker = ideiglenes_mappa("felbeszakadt")?;
    let kepek = gyoker.join("kepek");
    fs::create_dir_all(&kepek).map_err(|h| h.to_string())?;
    let nevek = ["a.jpg", "b.jpg", "c.jpg"];
    for nev in nevek {
        fs::write(kepek.join(nev), minta("bemenet_1.jpg")?).map_err(|h| h.to_string())?;
    }
    let gyorstar = gyoker.join("gyorstar");
    let index_ut = gyorstar.join(crate::munkasok::INDEX_FAJL);
    pr_index::Index::megnyit(&index_ut)
        .and_then(|mut index| index.frissit(&pr_scan::fa_beolvas(&kepek)))
        .map_err(|h| h.to_string())?;
    let cel = idopont(2024, 1, 2, 3, 4, 5)?;
    let koteg: Vec<_> = nevek.iter().map(|nev| (kepek.join(nev), cel)).collect();

    let megszakitva = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        koteg_iras(&koteg, Some(&gyorstar), |sorszam, _| {
            if sorszam == 3 {
                std::panic::resume_unwind(Box::new("a harmadik kép előtt vége"));
            }
            true
        })
    }));
    assert!(megszakitva.is_err());

    let adatok = pr_index::Index::megnyit(&index_ut)
        .and_then(|index| index.allapot_adatok())
        .map_err(|h| h.to_string())?;
    let ido = |nev: &str| {
        adatok
            .iter()
            .find(|(ut, _)| ut.ends_with(nev))
            .and_then(|(_, adat)| adat.felveteli_ido.clone())
    };
    assert_eq!(ido("a.jpg").as_deref(), Some("2024-01-02T03:04:05"));
    assert_eq!(ido("b.jpg").as_deref(), Some("2024-01-02T03:04:05"));
    assert_eq!(ido("c.jpg").as_deref(), Some("2022-05-10T14:30:00"));
    let _ = fs::remove_dir_all(&gyoker);
    Ok(())
}

/// Próbagyűjtemény a megadott fájlokkal és egy üres indexszel; `(gyökér, képek, gyorstár, index)`.
fn gyujtemeny(
    nev: &str,
    fajlok: &[(&str, &[u8])],
) -> Result<(PathBuf, PathBuf, PathBuf, PathBuf), String> {
    let gyoker = ideiglenes_mappa(nev)?;
    let kepek = gyoker.join("kepek");
    fs::create_dir_all(&kepek).map_err(|h| h.to_string())?;
    for (nev, bajtok) in fajlok {
        fs::write(kepek.join(nev), bajtok).map_err(|h| h.to_string())?;
    }
    let gyorstar = gyoker.join("gyorstar");
    let index_ut = gyorstar.join(crate::munkasok::INDEX_FAJL);
    pr_index::Index::megnyit(&index_ut).map_err(|h| h.to_string())?;
    Ok((gyoker, kepek, gyorstar, index_ut))
}

fn bejarva(index_ut: &Path, kepek: &Path) -> Result<(), String> {
    pr_index::Index::megnyit(index_ut)
        .and_then(|mut index| index.frissit(&pr_scan::fa_beolvas(kepek)))
        .map(|_| ())
        .map_err(|h| h.to_string())
}

fn index_ideje(index_ut: &Path, nev: &str) -> Result<Option<String>, String> {
    let adatok = pr_index::Index::megnyit(index_ut)
        .and_then(|index| index.allapot_adatok())
        .map_err(|h| h.to_string())?;
    Ok(adatok
        .into_iter()
        .find(|(ut, _)| ut.ends_with(nev))
        .and_then(|(_, adat)| adat.felveteli_ido))
}

/// A még nem indexelt, nem JPEG vagy sérült kép dátuma sem vész el jelzés nélkül.
#[test]
fn a_nem_indexelt_png_es_serult_jpeg_datuma_bekerul_az_indexbe() -> Result<(), String> {
    let (gyoker, kepek, gyorstar, index_ut) = gyujtemeny(
        "nem-indexelt",
        &[
            ("uj.png", b"\x89PNG\r\n\x1a\nnem teljes".as_slice()),
            ("serult.jpg", b"\xff\xd8\xff\xe1\x00".as_slice()),
        ],
    )?;
    let cel = idopont(2024, 1, 2, 3, 4, 5)?;
    let koteg = [(kepek.join("uj.png"), cel), (kepek.join("serult.jpg"), cel)];

    let eredmeny = koteg_iras(&koteg, Some(&gyorstar), |_, _| true);

    assert_eq!(eredmeny.hibak, Vec::<String>::new());
    for nev in ["uj.png", "serult.jpg"] {
        assert_eq!(
            index_ideje(&index_ut, nev)?.as_deref(),
            Some("2024-01-02T03:04:05"),
            "{nev}"
        );
    }
    let _ = fs::remove_dir_all(&gyoker);
    Ok(())
}

/// A fájl lecserélődött, az index írása elmaradt: a következő bejárás újraolvassa, akkor is,
/// ha a méret és a fájlidő nem változott.
#[test]
fn az_elmaradt_indexiras_utan_a_bejaras_ujraolvassa_a_kepet() -> Result<(), String> {
    let (gyoker, kepek, gyorstar, index_ut) = gyujtemeny(
        "elmaradt-iras",
        &[("a.jpg", minta("bemenet_1.jpg")?.as_slice())],
    )?;
    bejarva(&index_ut, &kepek)?;
    let kep = kepek.join("a.jpg");
    // az első írás után a fájlban már minden mező megvan: a második azonos méretet ad
    let elso = koteg_iras(
        &[(kep.clone(), idopont(2023, 1, 2, 3, 4, 5)?)],
        Some(&gyorstar),
        |_, _| true,
    );
    assert_eq!(elso.hibak, Vec::<String>::new());
    let meret = fs::metadata(&kep).map_err(|h| h.to_string())?.len();

    teszt_indexiras_elott(|| false);
    koteg_iras(
        &[(kep.clone(), idopont(2024, 6, 7, 8, 9, 10)?)],
        Some(&gyorstar),
        |_, _| true,
    );
    assert_eq!(fs::metadata(&kep).map_err(|h| h.to_string())?.len(), meret);
    bejarva(&index_ut, &kepek)?;

    assert_eq!(
        index_ideje(&index_ut, "a.jpg")?.as_deref(),
        Some("2024-06-07T08:09:10")
    );
    let _ = fs::remove_dir_all(&gyoker);
    Ok(())
}

/// A kereső és a dátumíró közös sora a fájlcsere és az index írása közben is foglalt.
#[test]
fn a_datumiro_a_fajlcsere_es_az_indexiras_kozt_tartja_a_kozos_sort() -> Result<(), String> {
    let (gyoker, kepek, gyorstar, index_ut) = gyujtemeny(
        "kozos-sor",
        &[("a.jpg", minta("bemenet_1.jpg")?.as_slice())],
    )?;
    let (kuld, fogad) = std::sync::mpsc::channel::<()>();
    let (szabad_kuld, szabad_fogad) = std::sync::mpsc::channel::<bool>();
    let masik_index = index_ut.clone();
    teszt_indexiras_elott(move || {
        std::thread::spawn(move || {
            let _sor = crate::index_sor::sorra_var(&masik_index);
            let _ = kuld.send(());
        });
        let kozben = fogad.recv_timeout(Duration::from_millis(300)).is_ok();
        let _ = szabad_kuld.send(kozben);
        true
    });

    koteg_iras(
        &[(kepek.join("a.jpg"), idopont(2024, 1, 2, 3, 4, 5)?)],
        Some(&gyorstar),
        |_, _| true,
    );

    assert_eq!(
        szabad_fogad.try_recv(),
        Ok(false),
        "a másik szál nem juthatott sorra az index írása előtt"
    );
    let _ = fs::remove_dir_all(&gyoker);
    Ok(())
}

/// A `maradek.txt` `index <nev>` sorának naplószövege: a PicasaPy `str(error)`-ja.
fn mert_index_hiba(nev: &str) -> Result<String, String> {
    let meres = String::from_utf8(minta("maradek.txt")?).map_err(|h| h.to_string())?;
    let kezdet = format!("index {nev} ");
    meres
        .lines()
        .find(|sor| sor.starts_with(&kezdet))
        .and_then(|sor| sor.split_once("naplo='"))
        .and_then(|(_, tobbi)| tobbi.split_once('\''))
        .map(|(szoveg, _)| szoveg.to_owned())
        .ok_or_else(|| format!("nincs mérés: {kezdet}"))
}

/// Nem nyitható indexnél, mint a PicasaPy-nál, egy kép sem íródik, és egyetlen üzenet jön:
/// a SQLite saját szövege, előtag és fájlnév nélkül.
#[test]
fn a_jegy_912_nem_nyithato_indexnel_egy_uzenet_jon_es_egy_kep_sem_irodik() -> Result<(), String> {
    let gyoker = ideiglenes_mappa("hibas-index")?;
    let eredeti = minta("bemenet_1.jpg")?;
    let cel = idopont(2024, 1, 2, 3, 4, 5)?;
    let koteg: Vec<_> = ["a.jpg", "b.jpg", "c.jpg"]
        .iter()
        .map(|nev| (gyoker.join(nev), cel))
        .collect();
    for (ut, _) in &koteg {
        fs::write(ut, &eredeti).map_err(|h| h.to_string())?;
    }
    let gyorstar = gyoker.join("gyorstar");
    fs::create_dir_all(gyorstar.join(crate::munkasok::INDEX_FAJL)).map_err(|h| h.to_string())?;

    let eredmeny = koteg_iras(&koteg, Some(&gyorstar), |_, _| true);

    assert_eq!(eredmeny.hibak, [mert_index_hiba("mappa")?]);
    assert!(eredmeny.frissitesek.is_empty());
    for (ut, _) in &koteg {
        assert_eq!(fs::read(ut).map_err(|h| h.to_string())?, eredeti);
    }
    let _ = fs::remove_dir_all(&gyoker);
    Ok(())
}

/// A köteg közben elromló index megállítja a köteget: a hátralévő képek érintetlenek.
#[test]
fn a_jegy_912_a_koteg_kozben_elromlo_index_megallitja_a_koteget() -> Result<(), String> {
    let eredeti = minta("bemenet_1.jpg")?;
    let cel = idopont(2024, 1, 2, 3, 4, 5)?;
    // az első kép írása után romlik el: egyszer az index írása, egyszer a következő megnyitása
    for (mappa_neve, kepenkent) in [("romlik-iraskor", false), ("romlik-megnyitaskor", true)] {
        let (gyoker, kepek, gyorstar, index_ut) = gyujtemeny(
            mappa_neve,
            &[
                ("a.jpg", eredeti.as_slice()),
                ("b.jpg", eredeti.as_slice()),
                ("c.jpg", eredeti.as_slice()),
            ],
        )?;
        bejarva(&index_ut, &kepek)?;
        let romlo = index_ut.clone();
        if !kepenkent {
            teszt_indexiras_elott(move || {
                fs::write(&romlo, b"ez nem adatbazis ".repeat(400)).is_ok()
            });
        }
        let koteg: Vec<_> = ["a.jpg", "b.jpg", "c.jpg"]
            .iter()
            .map(|nev| (kepek.join(nev), cel))
            .collect();

        let eredmeny = koteg_iras(&koteg, Some(&gyorstar), |sorszam, _| {
            if kepenkent && sorszam == 2 {
                let _ = fs::remove_file(&index_ut);
                let _ = fs::create_dir(&index_ut);
            }
            true
        });

        let vart = mert_index_hiba(if kepenkent { "mappa" } else { "szemet" })?;
        assert_eq!(eredmeny.hibak, [vart], "{mappa_neve}");
        assert_eq!(eredmeny.frissitesek.len(), 1, "{mappa_neve}");
        assert_ne!(fs::read(&koteg[0].0).map_err(|h| h.to_string())?, eredeti);
        for (ut, _) in &koteg[1..] {
            assert_eq!(
                fs::read(ut).map_err(|h| h.to_string())?,
                eredeti,
                "{mappa_neve}"
            );
        }
        let _ = fs::remove_dir_all(&gyoker);
    }
    Ok(())
}

/// A köteg elején álló olvashatatlan és sérült kép nem állítja meg a többi írását.
#[test]
fn a_koteg_elejen_allo_hibas_kep_nem_allitja_meg_a_tobbit() -> Result<(), String> {
    let (gyoker, kepek, gyorstar, index_ut) = gyujtemeny(
        "hibas-elso",
        &[
            ("serult.jpg", b"\xff\xd8\xff\xe1\x00".as_slice()),
            ("a.jpg", minta("bemenet_1.jpg")?.as_slice()),
        ],
    )?;
    let cel = idopont(2024, 1, 2, 3, 4, 5)?;
    let koteg: Vec<_> = ["nincs.jpg", "serult.jpg", "a.jpg"]
        .iter()
        .map(|nev| (kepek.join(nev), cel))
        .collect();

    let eredmeny = koteg_iras(&koteg, Some(&gyorstar), |_, _| true);

    assert_eq!(eredmeny.hibak.len(), 1, "{:?}", eredmeny.hibak);
    assert!(eredmeny.hibak[0].contains("nincs.jpg"));
    let irtak: Vec<_> = eredmeny
        .frissitesek
        .iter()
        .map(|f| (f.ut.clone(), f.exif_frissult))
        .collect();
    assert_eq!(
        irtak,
        [
            (kepek.join("serult.jpg"), false),
            (kepek.join("a.jpg"), true)
        ]
    );
    for nev in ["serult.jpg", "a.jpg"] {
        assert_eq!(
            index_ideje(&index_ut, nev)?.as_deref(),
            Some("2024-01-02T03:04:05"),
            "{nev}"
        );
    }
    let _ = fs::remove_dir_all(&gyoker);
    Ok(())
}
