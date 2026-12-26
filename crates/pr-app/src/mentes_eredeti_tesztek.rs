//! A Mentés magjának próbái ideiglenes mappában, valódi fájlokkal és mesterséges hibákkal (#872).

use super::*;
use std::fmt::Debug;
use std::sync::atomic::{AtomicUsize, Ordering};

type Eredmeny = Result<(), String>;

/// A `job-910` mérés `text=` sora.
const FELIRAT: &str = "1;135;12;PicasaPy7327;Times;0.316406,0.144531,0.033333,0.000000;\
    v1,4294967295,4278190080,128.000000,1.000000,0.000000,1.000000,700,256,49152;;";

/// Idegen sorok, amelyeknek bájtra meg kell maradniuk (ismeretlen kulcs, másik szakasz).
const IDEGEN: &str = "[masik.jpg]\r\nfilters=bw=1;\r\nsajatkulcs=árvíz = 1 \r\n";

fn jo<T, E: Debug>(eredmeny: Result<T, E>) -> Result<T, String> {
    eredmeny.map_err(|hiba| format!("{hiba:?}"))
}

fn probamappa(nev: &str) -> Result<PathBuf, String> {
    static SORSZAM: AtomicUsize = AtomicUsize::new(0);
    let mappa = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../.tmp")
        .join(format!(
            "picarust-872-{nev}-{}-{}",
            std::process::id(),
            SORSZAM.fetch_add(1, Ordering::Relaxed)
        ));
    drop(fs::remove_dir_all(&mappa));
    jo(fs::create_dir_all(&mappa))?;
    Ok(mappa)
}

/// Színátmenetes 32x16-os kép a megadott `[kep.jpg]` sorokkal és az idegen szakasszal.
fn forraskep(mappa: &Path, sorok: &str) -> Result<PathBuf, String> {
    let kep = RgbImage::from_fn(32, 16, |x, y| {
        image::Rgb([(x * 8) as u8, (y * 16) as u8, 128])
    });
    let forras = mappa.join("kep.jpg");
    jo(kep.save(&forras))?;
    let ini = format!("[kep.jpg]\r\n{sorok}{IDEGEN}");
    jo(fs::write(mappa.join(".picasa.ini"), ini))?;
    Ok(forras)
}

fn szoveg(ut: &Path) -> Result<String, String> {
    jo(fs::read_to_string(ut))
}

/// A mappa minden fájlja a bájtjaival: a hibaágak ezt hasonlítják a mentés előttivel.
fn pillanat(mappa: &Path) -> Result<Vec<(PathBuf, Vec<u8>)>, String> {
    let mut ki = Vec::new();
    for bejegyzes in jo(fs::read_dir(mappa))? {
        let ut = jo(bejegyzes)?.path();
        if ut.is_dir() {
            ki.extend(pillanat(&ut)?);
            ki.push((ut, Vec::new()));
        } else {
            let bajtok = jo(fs::read(&ut))?;
            ki.push((ut, bajtok));
        }
    }
    ki.sort();
    Ok(ki)
}

#[test]
fn a_mentes_elobb_elteszi_az_eredetit_es_utana_irja_felul_a_kepet() -> Eredmeny {
    let mappa = probamappa("alap")?;
    let forras = forraskep(
        &mappa,
        "star=yes\r\nfilters=sepia=1;\r\nrotate=rotate(1)\r\nredo=x\r\n",
    )?;
    let elotte = jo(fs::read(&forras))?;
    let modositva = jo(fs::metadata(&forras).and_then(|a| a.modified()))?;

    jo(kep_mentese(&forras))?;

    let eredetik = mappa.join(".picasaoriginals");
    assert_eq!(jo(fs::read(eredetik.join("kep.jpg")))?, elotte);
    assert_eq!(
        jo(fs::metadata(eredetik.join("kep.jpg")).and_then(|a| a.modified()))?,
        modositva,
        "a biztonsági másolat ideje megváltozott"
    );
    assert_eq!(
        jo(fs::read(eredetik.join(".picasapy-snapshots/kep.1.jpg")))?,
        elotte
    );
    let kep = jo(image::open(&forras))?.to_rgb8();
    assert_eq!(kep.dimensions(), (16, 32), "a forgatás nem égett be");
    let p = kep.get_pixel(8, 16).0;
    assert!(p[0] > p[2], "a szépia nem égett be: {p:?}");

    let ini = szoveg(&mappa.join(".picasa.ini"))?;
    let dok = jo(IniDocument::parse(ini.as_bytes()))?;
    let szakasz = dok.section("kep.jpg").ok_or("hiányzó szakasz")?;
    assert_eq!(szakasz.get("filters"), None, "{ini}");
    assert_eq!(szakasz.get("rotate"), None, "dupla forgatás lenne: {ini}");
    assert_eq!(szakasz.get("redo"), None, "{ini}");
    assert_eq!(szakasz.get("star"), Some("yes"), "{ini}");
    assert!(szakasz.get("backuphash").is_some(), "{ini}");
    assert!(ini.ends_with(IDEGEN), "az idegen sorok változtak: {ini:?}");

    let regi = szoveg(&eredetik.join(".picasa.ini"))?;
    let dok = jo(IniDocument::parse(regi.as_bytes()))?;
    let szakasz = dok.section("kep.jpg").ok_or("hiányzó eredeti szakasz")?;
    assert_eq!(szakasz.get("filters"), Some("sepia=1;"), "{regi}");
    assert_eq!(szakasz.get("rotate"), Some("rotate(1)"), "{regi}");
    assert_eq!(
        szakasz.get("moddate"),
        Some(moddate(modositva).as_str()),
        "{regi}"
    );
    drop(fs::remove_dir_all(&mappa));
    Ok(())
}

/// Az elforgatott és tükrözött képből is a nézőben látott, a forrás bal negyedéből vágott részlet
/// kerül a fájlba (#886): a forrás piros csatornája ott 60 alatti.
#[test]
fn forgatott_vagott_kepnel_a_latott_reszlet_kerul_az_eredetibe() -> Eredmeny {
    for (nev, sorok, meret) in [
        ("forgatott", "rotate=rotate(1)\r\n", (16, 8)),
        ("tukrozott", "flipped=flipped(1)\r\n", (8, 16)),
        ("tukrozott3", "flipped=flipped(3)\r\n", (8, 16)),
        (
            "mindketto",
            "rotate=rotate(3)\r\nflipped=flipped(1)\r\n",
            (16, 8),
        ),
    ] {
        let mappa = probamappa(nev)?;
        let vagas = "filters=crop64=1,4000ffff;\r\ncrop=rect64(4000ffff)\r\n";
        let forras = forraskep(&mappa, &format!("{sorok}{vagas}"))?;
        jo(kep_mentese(&forras))?;
        let kep = jo(image::open(&forras))?.to_rgb8();
        assert_eq!(kep.dimensions(), meret, "{nev}");
        let legpirosabb = kep.pixels().map(|p| p.0[0]).max();
        assert!(
            legpirosabb < Some(90),
            "{nev}: más részlet: {legpirosabb:?}"
        );
        drop(fs::remove_dir_all(&mappa));
    }
    Ok(())
}

#[test]
fn a_moddate_kis_endian_filetime_kisbetus_hexaban() {
    // 1970-01-01 = 116444736000000000 (0x019DB1DED53E8000)
    assert_eq!(moddate(UNIX_EPOCH), "00803ed5deb19d01");
}

#[test]
fn a_masodik_mentes_a_legelso_eredetit_hagyja_meg() -> Eredmeny {
    let mappa = probamappa("ketszer")?;
    let forras = forraskep(&mappa, "filters=sepia=1;\r\n")?;
    let elso = jo(fs::read(&forras))?;
    jo(kep_mentese(&forras))?;
    let masodik = jo(fs::read(&forras))?;
    jo(pr_ini::iras::dokumentum_frissit(
        &mappa.join(".picasa.ini"),
        false,
        |dok| dok.ertek_beallitva("kep.jpg", "filters", "bw=1;"),
    ))?;

    jo(kep_mentese(&forras))?;

    let eredetik = mappa.join(".picasaoriginals");
    assert_eq!(jo(fs::read(eredetik.join("kep.jpg")))?, elso);
    assert_eq!(
        jo(fs::read(eredetik.join(".picasapy-snapshots/kep.2.jpg")))?,
        masodik
    );
    assert!(szoveg(&eredetik.join(".picasa.ini"))?.contains("filters=bw=1;"));
    drop(fs::remove_dir_all(&mappa));
    Ok(())
}

#[test]
fn a_regi_originals_mappa_masolata_megmarad_es_nem_keszul_uj() -> Eredmeny {
    let mappa = probamappa("regi")?;
    let forras = forraskep(&mappa, "filters=sepia=1;\r\n")?;
    jo(fs::create_dir_all(mappa.join("Originals")))?;
    jo(fs::write(mappa.join("Originals/kep.jpg"), b"a legelso"))?;

    jo(kep_mentese(&forras))?;

    assert_eq!(jo(fs::read(mappa.join("Originals/kep.jpg")))?, b"a legelso");
    assert!(!mappa.join(".picasaoriginals/kep.jpg").exists());
    assert!(szoveg(&mappa.join("Originals/.picasa.ini"))?.contains("filters=sepia=1;"));
    drop(fs::remove_dir_all(&mappa));
    Ok(())
}

#[test]
fn a_raegetett_felirat_az_eredetik_inijebe_kerul_at() -> Eredmeny {
    let mappa = probamappa("felirat")?;
    let kep = RgbImage::from_pixel(256, 256, image::Rgb([90, 90, 90]));
    let forras = mappa.join("kep.jpg");
    jo(kep.save(&forras))?;
    let ini = format!("[kep.jpg]\r\ntext={FELIRAT}\r\ntextactive=1\r\n");
    jo(fs::write(mappa.join(".picasa.ini"), ini))?;

    jo(kep_mentese(&forras))?;

    let kesz = jo(image::open(&forras))?.to_rgb8();
    let eltero = kesz.pixels().filter(|p| p.0[0].abs_diff(90) > 40).count();
    assert!(eltero > 20, "a felirat nincs a képen: {eltero}");
    let fo = szoveg(&mappa.join(".picasa.ini"))?;
    assert!(!fo.contains("text="), "{fo}");
    assert!(!fo.contains("textactive="), "{fo}");
    assert!(fo.contains("backuphash="), "{fo}");
    let regi = szoveg(&mappa.join(".picasaoriginals/.picasa.ini"))?;
    assert!(regi.contains(&format!("text={FELIRAT}")), "{regi}");
    assert!(regi.contains("textactive=1"), "{regi}");
    drop(fs::remove_dir_all(&mappa));
    Ok(())
}

#[test]
fn a_kikapcsolt_felirat_nem_eg_a_kepre_es_a_helyen_marad() -> Eredmeny {
    let mappa = probamappa("kikapcsolt")?;
    let forras = forraskep(
        &mappa,
        &format!("filters=sepia=1;\r\ntext={FELIRAT}\r\ntextactive=0\r\n"),
    )?;
    jo(kep_mentese(&forras))?;
    let fo = szoveg(&mappa.join(".picasa.ini"))?;
    assert!(fo.contains(&format!("text={FELIRAT}")), "{fo}");
    drop(fs::remove_dir_all(&mappa));
    Ok(())
}

/// Mesterséges hiba minden próbapontnál: a mappa bájtra a mentés előtti marad.
#[test]
fn a_felbeszakadt_mentes_utan_minden_erintetlen() -> Eredmeny {
    for hely in ["serult_masolat", "atmeneti", "csere"] {
        let mappa = probamappa(hely)?;
        let forras = forraskep(&mappa, "filters=sepia=1;\r\nrotate=rotate(1)\r\n")?;
        let elotte = pillanat(&mappa)?;

        let eredmeny = kep_mentese_pontokkal(&forras, &|pont| match (hely, pont) {
            // a lemezre rosszul került másolatot a visszaolvasás veszi észre
            ("serult_masolat", Pont::Masolat) => {
                fs::write(mappa.join(".picasaoriginals/kep.jpg"), b"csonka")
            }
            ("atmeneti", Pont::Atmeneti) | ("csere", Pont::Csere) => {
                Err(io::Error::other("mesterséges hiba"))
            }
            _ => Ok(()),
        });

        assert_eq!(eredmeny, Err(Hiba::Lemez(2)), "{hely}");
        let mut utana = pillanat(&mappa)?;
        utana.retain(|(ut, _)| !ut.ends_with(".picasa.ini.bak"));
        assert_eq!(utana, elotte, "{hely}");
        drop(fs::remove_dir_all(&mappa));
    }
    Ok(())
}

#[test]
fn a_mentes_kozben_mashol_modositott_kepet_nem_irja_felul() -> Eredmeny {
    let mappa = probamappa("kulso")?;
    let forras = forraskep(&mappa, "filters=sepia=1;\r\n")?;
    let eredmeny = kep_mentese_pontokkal(&forras, &|pont| match pont {
        Pont::Atmeneti => fs::write(&forras, b"mas program irta"),
        _ => Ok(()),
    });
    assert!(eredmeny.is_err());
    assert_eq!(jo(fs::read(&forras))?, b"mas program irta");
    assert!(szoveg(&mappa.join(".picasa.ini"))?.contains("filters=sepia=1;"));
    drop(fs::remove_dir_all(&mappa));
    Ok(())
}

#[test]
fn az_irasvedett_kepet_nem_irja_felul_es_a_kesz_kepet_melle_teszi() -> Eredmeny {
    let mappa = probamappa("irasvedett")?;
    let forras = forraskep(&mappa, "filters=sepia=1;\r\n")?;
    let elotte = jo(fs::read(&forras))?;
    let regi = jo(fs::metadata(&forras))?.permissions();
    let mut csak_olvashato = regi.clone();
    csak_olvashato.set_readonly(true);
    jo(fs::set_permissions(&forras, csak_olvashato))?;

    let eredmeny = kep_mentese(&forras);

    jo(fs::set_permissions(&forras, regi))?;
    assert_eq!(eredmeny, Err(Hiba::Lemez(11)));
    assert_eq!(jo(fs::read(&forras))?, elotte);
    assert!(!mappa.join(".picasaoriginals").exists());
    let kesz = jo(fs::read(mappa.join("kep.jpg.jpg")))?;
    assert!(kesz.starts_with(&[0xff, 0xd8]), "a kész kép nem JPEG");
    assert!(szoveg(&mappa.join(".picasa.ini"))?.contains("filters=sepia=1;"));
    drop(fs::remove_dir_all(&mappa));
    Ok(())
}

/// A root a jogokat átlépi, ezért a mappa írásvédettségét a mentés maga is nézi.
#[cfg(unix)]
#[test]
fn az_irasvedett_mappaban_semmi_nem_valtozik() -> Eredmeny {
    use std::os::unix::fs::PermissionsExt;
    let mappa = probamappa("irasvedett-mappa")?;
    let forras = forraskep(&mappa, "filters=sepia=1;\r\n")?;
    let elotte = pillanat(&mappa)?;
    jo(fs::set_permissions(
        &mappa,
        fs::Permissions::from_mode(0o555),
    ))?;

    let eredmeny = kep_mentese(&forras);

    jo(fs::set_permissions(
        &mappa,
        fs::Permissions::from_mode(0o755),
    ))?;
    assert_eq!(eredmeny, Err(Hiba::Lemez(11)));
    assert_eq!(pillanat(&mappa)?, elotte);
    drop(fs::remove_dir_all(&mappa));
    Ok(())
}

#[test]
fn ha_a_masolat_mappaja_nem_hozhato_letre_a_kep_erintetlen() -> Eredmeny {
    let mappa = probamappa("foglalt")?;
    let forras = forraskep(&mappa, "filters=sepia=1;\r\n")?;
    jo(fs::write(mappa.join(".picasaoriginals"), b"nem mappa"))?;
    let elotte = pillanat(&mappa)?;
    assert!(kep_mentese(&forras).is_err());
    assert_eq!(pillanat(&mappa)?, elotte);
    drop(fs::remove_dir_all(&mappa));
    Ok(())
}

#[test]
fn a_hibakod_a_picasapy_besorolasa() {
    let kod = |fajta: io::ErrorKind| Hiba::from(io::Error::from(fajta));
    assert_eq!(kod(io::ErrorKind::PermissionDenied), Hiba::Lemez(11));
    assert_eq!(kod(io::ErrorKind::ReadOnlyFilesystem), Hiba::Lemez(11));
    assert_eq!(kod(io::ErrorKind::NotFound), Hiba::Lemez(10));
    assert_eq!(kod(io::ErrorKind::StorageFull), Hiba::Lemez(2));
}

#[test]
fn a_nem_kirajzolhato_lepesek_nevei() {
    // csak az ismeretlen lépések kerülnek a figyelmeztetésbe, az utána álló ismert nem
    assert_eq!(nem_kirajzolhato("sepia=1;valami=1;bw=1;"), ["valami"]);
    assert_eq!(nem_kirajzolhato("valami=1;sepia=1;"), ["valami"]);
    assert_eq!(nem_kirajzolhato("Sepia=1;bw=1;"), ["sepia"]);
    assert!(nem_kirajzolhato("sepia=1;bw=1;autocolor=1;").is_empty());
    assert!(nem_kirajzolhato("retouch=1;crop64=1,3000300080008000;").is_empty());
    assert!(nem_kirajzolhato("").is_empty());
}

#[test]
fn az_ismeretlen_lepes_utan_a_kovetkezo_effektek_lefutnak() -> Eredmeny {
    let mappa_ismeretlen = probamappa("ism-utan")?;
    let mappa_tiszta = probamappa("tiszta-utan")?;
    let forras_ism = forraskep(&mappa_ismeretlen, "filters=valami=1;sepia=1;\r\n")?;
    let forras_tiszta = forraskep(&mappa_tiszta, "filters=sepia=1;\r\n")?;

    jo(kep_mentese(&forras_ism))?;
    jo(kep_mentese(&forras_tiszta))?;

    let kep_ism = jo(image::open(&forras_ism))?.to_rgb8();
    let kep_tiszta = jo(image::open(&forras_tiszta))?.to_rgb8();
    assert_eq!(
        kep_ism, kep_tiszta,
        "az ismeretlen lépés utáni szépia nem futott le"
    );
    drop(fs::remove_dir_all(&mappa_ismeretlen));
    drop(fs::remove_dir_all(&mappa_tiszta));
    Ok(())
}

#[test]
fn a_bmp_gif_tiff_es_webp_kep_mentese_sajat_formatumban() -> Eredmeny {
    let minta = RgbImage::from_fn(32, 16, |x, y| {
        image::Rgb([20, (y * 15) as u8, (220 - x * 6) as u8])
    });
    for (kit, formatum) in [
        ("bmp", image::ImageFormat::Bmp),
        ("gif", image::ImageFormat::Gif),
        ("tif", image::ImageFormat::Tiff),
        ("tiff", image::ImageFormat::Tiff),
        ("webp", image::ImageFormat::WebP),
    ] {
        let mappa = probamappa(&format!("eredeti-{kit}"))?;
        let forras = mappa.join(format!("kep.{kit}"));
        jo(minta.save_with_format(&forras, formatum))?;
        let elotte = jo(fs::read(&forras))?;
        jo(fs::write(
            mappa.join(".picasa.ini"),
            format!("[kep.{kit}]\r\nfilters=sepia=1;\r\nrotate=rotate(1)\r\n"),
        ))?;

        jo(kep_mentese(&forras))?;

        assert_eq!(
            jo(fs::read(
                mappa.join(".picasaoriginals").join(format!("kep.{kit}"))
            ))?,
            elotte
        );
        let utana = jo(fs::read(&forras))?;
        assert_eq!(
            image::guess_format(&utana).ok(),
            Some(formatum),
            "{kit}: megváltozott formátum"
        );
        let kep = jo(image::load_from_memory(&utana))?.to_rgb8();
        assert_eq!(kep.dimensions(), (16, 32), "{kit}: forgatás");
        let p = kep.get_pixel(8, 16).0;
        assert!(p[0] > p[2], "{kit}: szépia: {p:?}");
        drop(fs::remove_dir_all(&mappa));
    }
    Ok(())
}

#[test]
fn a_mentendo_kep_szurese() -> Eredmeny {
    let mappa = probamappa("mentendo")?;
    let ini = format!(
        "[a.jpg]\r\nfilters=sepia=1;\r\n[b.jpg]\r\nfilters=retouch=1;\r\n\
         [c.jpg]\r\ntext={FELIRAT}\r\n[d.jpg]\r\nrotate=rotate(1)\r\n\
         [e.jpg]\r\ntext={FELIRAT}\r\ntextactive=0\r\n[f.mp4]\r\nfilters=sepia=1;\r\n"
    );
    jo(fs::write(mappa.join(".picasa.ini"), ini))?;
    let utak: Vec<PathBuf> = [
        "a.jpg", "b.jpg", "c.jpg", "d.jpg", "e.jpg", "f.mp4", "g.jpg",
    ]
    .iter()
    .map(|nev| mappa.join(nev))
    .collect();
    let mentendok = mentendok(&utak);
    // a csak elforgatott kép is mentendő, a már beégetett retus nem
    assert_eq!(
        mentendok,
        ["a.jpg", "c.jpg", "d.jpg"].map(|nev| mappa.join(nev))
    );
    // a Fájl > Mentés és Ctrl+S csak filters=-re engedélyezett (a retouch=1; nélkül)
    assert!(super::menu_mentendok(&[utak[0].clone()]));
    assert!(!super::menu_mentendok(&utak[1..]));
    drop(fs::remove_dir_all(&mappa));
    Ok(())
}

fn biztonsagi_masolatok(mappa: &Path) -> Result<[Vec<u8>; 2], String> {
    let eredetik = mappa.join(".picasaoriginals");
    Ok([
        jo(fs::read(eredetik.join("kep.jpg")))?,
        jo(fs::read(eredetik.join(".picasapy-snapshots/kep.1.jpg")))?,
    ])
}

#[test]
fn a_biztonsagi_masolat_megmarad_ha_a_kep_mar_nem_az_eredeti() -> Eredmeny {
    for eset in ["felulirt", "csonka", "eltunt"] {
        let mappa = probamappa(eset)?;
        let forras = forraskep(&mappa, "filters=sepia=1;\r\n")?;
        let elotte = jo(fs::read(&forras))?;

        let eredmeny = kep_mentese_pontokkal(&forras, &|pont| match (eset, pont) {
            ("felulirt", Pont::Atmeneti) => fs::write(&forras, b"mas program irta"),
            ("csonka", Pont::Atmeneti) => fs::write(&forras, &elotte[..elotte.len() / 2]),
            ("eltunt", Pont::Atmeneti) => fs::remove_file(&forras),
            _ => Ok(()),
        });

        assert!(eredmeny.is_err(), "{eset}");
        let masolatok = biztonsagi_masolatok(&mappa).map_err(|h| format!("{eset}: {h}"))?;
        assert_eq!(masolatok, [elotte.clone(), elotte], "{eset}");
        let atmeneti = pillanat(&mappa)?
            .iter()
            .any(|(ut, _)| ut.to_string_lossy().contains(".mentes-"));
        assert!(!atmeneti, "{eset}: átmeneti fájl maradt");
        drop(fs::remove_dir_all(&mappa));
    }
    Ok(())
}

#[test]
fn az_ini_irasi_hibaja_utan_a_kep_es_a_szerkesztes_erintetlen() -> Eredmeny {
    // az eredetik ini-je nem írható: a csere előtt áll meg
    let mappa = probamappa("eredeti-ini")?;
    let forras = forraskep(&mappa, "filters=sepia=1;\r\n")?;
    let elotte = jo(fs::read(&forras))?;
    let ini = jo(fs::read(mappa.join(".picasa.ini")))?;
    jo(fs::create_dir_all(
        mappa.join(".picasaoriginals/.picasa.ini"),
    ))?;
    assert!(kep_mentese(&forras).is_err());
    assert_eq!(jo(fs::read(&forras))?, elotte);
    assert_eq!(jo(fs::read(mappa.join(".picasa.ini")))?, ini);
    assert!(!mappa.join(".picasaoriginals/kep.jpg").exists());
    drop(fs::remove_dir_all(&mappa));

    // a mappa ini-je nem írható: a lecserélt kép visszaíródik
    let mappa = probamappa("fo-ini")?;
    let forras = forraskep(&mappa, "filters=sepia=1;\r\n")?;
    let elotte = jo(fs::read(&forras))?;
    let ini = mappa.join(".picasa.ini");
    let eredmeny = kep_mentese_pontokkal(&forras, &|pont| match pont {
        Pont::Csere => {
            fs::remove_file(&ini)?;
            fs::create_dir(&ini)
        }
        _ => Ok(()),
    });
    assert!(eredmeny.is_err());
    assert_eq!(jo(fs::read(&forras))?, elotte);
    assert!(!mappa.join(".picasaoriginals/kep.jpg").exists());
    drop(fs::remove_dir_all(&mappa));
    Ok(())
}

#[test]
fn a_sikertelen_visszairasnal_a_masolatok_megmaradnak() -> Eredmeny {
    let mappa = probamappa("visszairas")?;
    let forras = forraskep(&mappa, "filters=sepia=1;\r\n")?;
    let elotte = jo(fs::read(&forras))?;
    let atnevezes = AtomicUsize::new(0);

    let eredmeny = kep_mentese_pontokkal(&forras, &|pont| match pont {
        Pont::Csere => Err(io::Error::other("mesterséges hiba")),
        // a képcsere sikerül, a visszaírás végleg zárolt
        Pont::Atnevezes if atnevezes.fetch_add(1, Ordering::Relaxed) > 0 => {
            Err(io::Error::from(io::ErrorKind::PermissionDenied))
        }
        _ => Ok(()),
    });

    assert_eq!(eredmeny, Err(Hiba::Lemez(11)));
    assert_ne!(jo(fs::read(&forras))?, elotte, "a kép visszaíródott");
    assert_eq!(biztonsagi_masolatok(&mappa)?, [elotte.clone(), elotte]);
    drop(fs::remove_dir_all(&mappa));
    Ok(())
}

#[test]
fn a_mentes_kozben_valtozott_szerkesztes_a_kepet_erintetlenul_hagyja() -> Eredmeny {
    for (eset, mikor) in [("csere-elott", Pont::Atmeneti), ("csere-utan", Pont::Csere)] {
        let mappa = probamappa(eset)?;
        let forras = forraskep(&mappa, "filters=sepia=1;\r\n")?;
        let elotte = jo(fs::read(&forras))?;
        let ini = mappa.join(".picasa.ini");

        let eredmeny = kep_mentese_pontokkal(&forras, &|pont| {
            if pont != mikor {
                return Ok(());
            }
            pr_ini::iras::dokumentum_frissit(&ini, false, |dok| {
                dok.ertek_beallitva("kep.jpg", "filters", "sepia=1;bw=1;")
            })
            .map(drop)
        });

        assert!(eredmeny.is_err(), "{eset}");
        assert_eq!(jo(fs::read(&forras))?, elotte, "{eset}");
        let utana = szoveg(&ini)?;
        assert!(utana.contains("filters=sepia=1;bw=1;"), "{eset}: {utana}");
        drop(fs::remove_dir_all(&mappa));
    }
    Ok(())
}

/// A tükrözés és forgatás nyolc állását egyértelműen megkülönböztető kép.
fn aszimmetrikus() -> RgbImage {
    RgbImage::from_fn(64, 32, |x, y| {
        let v = if x < 20 && y < 12 {
            250
        } else {
            (x * 3 + y) as u8
        };
        image::Rgb([v, v, v])
    })
}

/// Átlagos eltérés a két kép szürkeértékei közt; eltérő méretnél a lehető legnagyobb.
fn atlag_elteres(a: &RgbImage, b: &RgbImage) -> u32 {
    if a.dimensions() != b.dimensions() {
        return 255;
    }
    let osszeg: u32 = a
        .pixels()
        .zip(b.pixels())
        .map(|(p, q)| u32::from(p.0[1].abs_diff(q.0[1])))
        .sum();
    osszeg / (a.width() * a.height())
}

#[test]
fn az_eredetik_inije_az_egymas_utani_mentesek_osszesitett_allasat_orzi() -> Eredmeny {
    let mappa = probamappa("osszesitett")?;
    let forras = mappa.join("kep.jpg");
    jo(aszimmetrikus().save(&forras))?;
    let eredeti = jo(image::open(&forras))?.to_rgb8();
    // a mappa ini sorai mentésenként, majd az eredetik `.picasa.ini` fájljában várt rotate= és flipped=
    let lepesek: [(&str, Option<&str>, Option<&str>); 8] = [
        ("rotate=rotate(1)", Some("rotate(1)"), None),
        ("filters=sepia=1;", Some("rotate(1)"), None),
        ("rotate=rotate(1)", Some("rotate(2)"), None),
        ("rotate=rotate(2)", None, None),
        ("flipped=flipped(1)", None, Some("flipped(1)")),
        ("rotate=rotate(1)", Some("rotate(1)"), Some("flipped(1)")),
        ("flipped=flipped(2)", Some("rotate(1)"), None),
        ("flipped=flipped(3)", Some("rotate(3)"), None),
    ];
    for (sorszam, (sorok, forgatas, tukrozes)) in lepesek.into_iter().enumerate() {
        let ini = format!("[kep.jpg]\r\n{sorok}\r\n");
        jo(fs::write(mappa.join(".picasa.ini"), ini))?;
        jo(kep_mentese(&forras))?;

        let regi = szoveg(&mappa.join(".picasaoriginals/.picasa.ini"))?;
        let dok = jo(IniDocument::parse(regi.as_bytes()))?;
        let szakasz = dok.section("kep.jpg").ok_or("hiányzó eredeti szakasz")?;
        assert_eq!(szakasz.get("rotate"), forgatas, "{sorszam}: {regi}");
        assert_eq!(szakasz.get("flipped"), tukrozes, "{sorszam}: {regi}");
        // a másolat az ini szerint fordítva a látott képet adja
        let mezok = photo_fields(&dok, "kep.jpg");
        let latott = crate::exportalas::tukroz_es_forgat(
            eredeti.clone(),
            mezok.flip_flags,
            mezok.rotate_steps,
        );
        let most = jo(image::open(&forras))?.to_rgb8();
        let elteres = atlag_elteres(&latott, &most);
        assert!(elteres < 20, "{sorszam}: {elteres}");
    }
    drop(fs::remove_dir_all(&mappa));
    Ok(())
}

#[test]
fn a_csere_a_zarolt_celnal_tobbszor_probalkozik() -> Eredmeny {
    for (zarolt, siker) in [(3, true), (usize::MAX, false)] {
        let mappa = probamappa("zarolt")?;
        let forras = forraskep(&mappa, "filters=sepia=1;\r\n")?;
        let elotte = jo(fs::read(&forras))?;
        let atnevezes = AtomicUsize::new(0);

        let eredmeny = kep_mentese_pontokkal(&forras, &|pont| match pont {
            Pont::Atnevezes if atnevezes.fetch_add(1, Ordering::Relaxed) < zarolt => {
                Err(io::Error::from(io::ErrorKind::PermissionDenied))
            }
            _ => Ok(()),
        });

        if siker {
            assert_eq!(eredmeny, Ok(()));
            assert_ne!(jo(fs::read(&forras))?, elotte);
        } else {
            assert_eq!(eredmeny, Err(Hiba::Lemez(11)));
            assert_eq!(jo(fs::read(&forras))?, elotte);
            // a PicasaPy `_ZAR_UJRA`: egy próba és nyolc ismétlés
            assert_eq!(atnevezes.load(Ordering::Relaxed), 9);
        }
        drop(fs::remove_dir_all(&mappa));
    }
    Ok(())
}

/// A PicasaPy mérve: a hivatkozás helyére sima fájl kerül, a célfájl érintetlen marad.
#[cfg(unix)]
#[test]
fn a_hivatkozott_kep_mentese_a_hivatkozast_csereli_a_celfajlt_nem_irja() -> Eredmeny {
    let mappa = probamappa("hivatkozas")?;
    let masutt = probamappa("hivatkozas-cel")?;
    let forras = forraskep(&mappa, "filters=sepia=1;\r\n")?;
    let cel = masutt.join("valodi.jpg");
    jo(fs::rename(&forras, &cel))?;
    jo(std::os::unix::fs::symlink(&cel, &forras))?;
    let elotte = jo(fs::read(&cel))?;

    jo(kep_mentese(&forras))?;

    assert!(!jo(fs::symlink_metadata(&forras))?.is_symlink());
    assert_ne!(jo(fs::read(&forras))?, elotte);
    assert_eq!(jo(fs::read(&cel))?, elotte, "a célfájl változott");
    let masolat = mappa.join(".picasaoriginals/kep.jpg");
    assert!(!jo(fs::symlink_metadata(&masolat))?.is_symlink());
    assert_eq!(jo(fs::read(&masolat))?, elotte);
    drop(fs::remove_dir_all(&mappa));
    drop(fs::remove_dir_all(&masutt));
    Ok(())
}
