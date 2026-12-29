//! A másolat-mentés magjának próbái ideiglenes mappában, valódi fájlokkal.

use super::*;
use image::imageops;
use std::fmt::Debug;
use std::sync::atomic::{AtomicUsize, Ordering};

type Eredmeny = Result<(), String>;

fn jo<T, E: Debug>(eredmeny: Result<T, E>) -> Result<T, String> {
    eredmeny.map_err(|hiba| format!("{hiba:?}"))
}

fn probamappa(nev: &str) -> Result<PathBuf, String> {
    static SORSZAM: AtomicUsize = AtomicUsize::new(0);
    let tmp = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.tmp");
    jo(fs::create_dir_all(&tmp))?;
    let mappa = tmp.join(format!(
        "picarust-601-{nev}-{}-{}",
        std::process::id(),
        SORSZAM.fetch_add(1, Ordering::Relaxed)
    ));
    drop(fs::remove_dir_all(&mappa));
    jo(fs::create_dir_all(&mappa))?;
    Ok(mappa)
}

/// Színátmenetes forráskép szépia szerkesztéssel és negyedfordulattal az ini-ben.
fn forraskep(mappa: &Path) -> Result<PathBuf, String> {
    let kep = RgbImage::from_fn(32, 16, |x, y| {
        image::Rgb([(x * 8) as u8, (y * 16) as u8, 128])
    });
    let forras = mappa.join("kep.jpg");
    jo(kep.save(&forras))?;
    jo(fs::write(
        mappa.join(".picasa.ini"),
        "[kep.jpg]\nfilters=sepia=1;\nrotate=rotate(1)\n",
    ))?;
    Ok(forras)
}

#[test]
fn a_masolat_a_001_nevet_kapja_es_beegeti_a_szerkesztest() -> Eredmeny {
    let mappa = probamappa("masolat")?;
    let forras = forraskep(&mappa)?;
    let forras_elotte = jo(fs::read(&forras))?;
    let ini_elotte = jo(fs::read(mappa.join(".picasa.ini")))?;
    assert_eq!(
        jo(kovetkezo_masolat_ut(&forras))?,
        mappa.join("kep-001.jpg")
    );

    let cel = jo(masolat_mentese(&forras, None))?;

    assert_eq!(cel, mappa.join("kep-001.jpg"));
    assert_eq!(jo(fs::read(&forras))?, forras_elotte, "a forrás változott");
    assert_eq!(
        jo(fs::read(mappa.join(".picasa.ini")))?,
        ini_elotte,
        "az ini változott"
    );
    assert!(
        jo(fs::read(&cel))?.starts_with(&[0xff, 0xd8]),
        "a másolat nem JPEG"
    );
    // a forgatás beégett: 32x16 helyett 16x32; a szépia miatt a vörös csatorna erősebb
    let kep = jo(image::open(&cel))?.to_rgb8();
    assert_eq!(kep.dimensions(), (16, 32));
    let pixel = kep.get_pixel(8, 16).0;
    assert!(pixel[0] > pixel[2], "a szépia nem égett be: {pixel:?}");
    assert_eq!(
        jo(kovetkezo_masolat_ut(&forras))?,
        mappa.join("kep-002.jpg")
    );
    drop(fs::remove_dir_all(&mappa));
    Ok(())
}

#[test]
fn megadott_cel_es_a_hibaagak() -> Eredmeny {
    let mappa = probamappa("hibak")?;
    let forras = forraskep(&mappa)?;
    let cel = mappa.join("sajat.webp");
    assert_eq!(jo(masolat_mentese(&forras, Some(&cel)))?, cel);
    assert!(jo(fs::read(&cel))?.starts_with(b"RIFF"), "a cél nem WebP");

    assert_eq!(
        masolat_mentese(&forras, Some(&forras)),
        Err(MentesHiba::Azonos)
    );
    jo(fs::write(&cel, b"NE-IRD-FELUL"))?;
    assert_eq!(
        masolat_mentese(&forras, Some(&cel)),
        Err(MentesHiba::Utkozes)
    );
    assert_eq!(
        jo(fs::read(&cel))?,
        b"NE-IRD-FELUL",
        "meglévő fájl felülíródott"
    );
    let rossz = mappa.join("uj.xyz");
    assert_eq!(
        masolat_mentese(&forras, Some(&rossz)),
        Err(MentesHiba::Formatum)
    );
    assert!(!rossz.exists(), "formátumhibánál fájl keletkezett");
    let fajl_alatt = forras.join("uj.jpg");
    assert_eq!(
        masolat_mentese(&forras, Some(&fajl_alatt)),
        Err(MentesHiba::Lemez)
    );

    assert_eq!(MentesHiba::Utkozes.cim(), "Hiba");
    assert_eq!(MentesHiba::Azonos.cim(), "Mentés");
    assert!(MentesHiba::Lemez.uzenet().contains("írásvédett"));
    drop(fs::remove_dir_all(&mappa));
    Ok(())
}

#[test]
fn a_renderelesi_hiba_megelozi_a_foglalt_cel_hibat() -> Eredmeny {
    let mappa = probamappa("hiba-sorrend")?;
    let forras = mappa.join("hibas.jpg");
    let cel = mappa.join("foglalt.jpg");
    jo(fs::write(&forras, "nem dekódolható kép"))?;
    jo(fs::write(&cel, "a cél már foglalt"))?;

    assert_eq!(
        masolat_mentese(&forras, Some(&cel)),
        Err(MentesHiba::Formatum),
        "a PicasaPy előbb renderel, és csak utána ellenőrzi a célütközést"
    );
    assert_eq!(jo(fs::read(&cel))?, "a cél már foglalt".as_bytes());
    drop(fs::remove_dir_all(&mappa));
    Ok(())
}

#[test]
fn a_tartalek_ag_versenyben_sem_irja_felul_a_celt() -> Eredmeny {
    let mappa = probamappa("tartalek-verseny")?;
    let cel = mappa.join("foglalt.jpg");
    let eredmeny = atomikusan_ir_hard_linkkel(&cel, "új másolat".as_bytes(), |_, cel| {
        fs::write(cel, "a közben érkező fájl")?;
        Err(io::Error::from(io::ErrorKind::Unsupported))
    });

    assert_eq!(eredmeny, Err(MentesHiba::Utkozes));
    assert_eq!(jo(fs::read(&cel))?, "a közben érkező fájl".as_bytes());
    drop(fs::remove_dir_all(&mappa));
    Ok(())
}

#[test]
fn a_video_kijeloles_nem_szamit_foto_kijelolesnek() {
    use crate::feladat::Sorban;
    use crate::munkasok::{Foto, Mappa};
    use std::sync::Arc;

    let gyoker =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.tmp/picarust-601-video-kijeloles");
    let mut allapot = Allapot::uj(4, Arc::new(Sorban::uj()));
    allapot.hozzaad(
        Mappa {
            ut: gyoker.clone(),
            nev: "proba".into(),
            fotok: vec![
                Foto {
                    ut: gyoker.join("film.mp4"),
                    meret: 1,
                    mtime_ns: 0,
                },
                Foto {
                    ut: gyoker.join("foto.jpg"),
                    meret: 1,
                    mtime_ns: 0,
                },
            ],
        },
        1,
    );

    allapot.kijeloles_frissit(&[0]);
    assert!(!van_foto_kijeloles(&allapot), "csak videó van kijelölve");
    allapot.kijeloles_frissit(&[0, 1]);
    assert!(van_foto_kijeloles(&allapot), "vegyes kijelölésben van fotó");
}

#[test]
fn a_sorszamozas_es_a_kiterjesztes_megmarad() -> Eredmeny {
    let mappa = probamappa("sorszam")?;
    let forras = mappa.join("kep.png");
    jo(RgbImage::from_pixel(4, 4, image::Rgb([10, 20, 30])).save(&forras))?;
    jo(fs::write(mappa.join("kep-001.png"), b"x"))?;
    jo(fs::write(mappa.join("kep-002.png"), b"x"))?;
    assert_eq!(
        jo(kovetkezo_masolat_ut(&forras))?,
        mappa.join("kep-003.png")
    );
    let cel = jo(masolat_mentese(&forras, None))?;
    assert_eq!(cel, mappa.join("kep-003.png"));
    assert!(jo(fs::read(&cel))?.starts_with(&[0x89, b'P', b'N', b'G']));
    drop(fs::remove_dir_all(&mappa));
    Ok(())
}

#[test]
fn a_vagas_es_a_tukrozes_is_beeg() -> Eredmeny {
    let mappa = probamappa("vagas")?;
    let forras = forraskep(&mappa)?;
    // #886: a mentés a néző és az exportálás sorrendjét követi: előbb vágás (bal fél, R=0..120),
    // utána vízszintes tükrözés (így a bal szél az eredeti közép R≈120, a jobb szél R≈0).
    jo(fs::write(
        mappa.join(".picasa.ini"),
        "[kep.jpg]\nfilters=crop64=1,000000008000ffff;\n\
         crop=rect64(000000008000ffff)\nflipped=flipped(1)\n",
    ))?;
    let cel = jo(masolat_mentese(&forras, None))?;
    let kep = jo(image::open(&cel))?.to_rgb8();
    assert_eq!(kep.dimensions(), (16, 16));
    let bal = kep.get_pixel(0, 8).0[0];
    assert!(
        (100..160).contains(&bal),
        "a vágás majd tükrözés bal széle hibás: {bal}"
    );
    let jobb = kep.get_pixel(15, 8).0[0];
    assert!(jobb < 40, "a tükrözés nem égett be a jobb szélre: {jobb}");
    drop(fs::remove_dir_all(&mappa));
    Ok(())
}

/// Egy APP-szegmens a forráshoz: jelölő, hossz, törzs.
fn szegmens(jelolo: u8, torzs: &[u8]) -> Vec<u8> {
    let hossz = torzs.len() + 2;
    let mut ki = vec![0xFF, jelolo, (hossz >> 8) as u8, hossz as u8];
    ki.extend_from_slice(torzs);
    ki
}

#[test]
fn a_masolat_sajat_alairast_kap_es_a_tajolas_beeg() -> Eredmeny {
    let mappa = probamappa("alairas")?;
    let kep = RgbImage::from_fn(32, 16, |x, y| {
        image::Rgb([(x * 8) as u8, (y * 16) as u8, 128])
    });
    let forras = mappa.join("kep.jpg");
    jo(kep.save(&forras))?;
    // EXIF 6-os tájolással és régi felvételi idővel, XMP szóval a forráshoz
    let mut torzs = b"II*\0\x08\0\0\0".to_vec();
    torzs.extend_from_slice(&2u16.to_le_bytes());
    torzs.extend_from_slice(&0x0112u16.to_le_bytes());
    torzs.extend_from_slice(&3u16.to_le_bytes());
    torzs.extend_from_slice(&1u32.to_le_bytes());
    torzs.extend_from_slice(&6u16.to_le_bytes());
    torzs.extend_from_slice(&[0, 0]);
    torzs.extend_from_slice(&0x8769u16.to_le_bytes());
    torzs.extend_from_slice(&4u16.to_le_bytes());
    torzs.extend_from_slice(&1u32.to_le_bytes());
    torzs.extend_from_slice(&38u32.to_le_bytes());
    torzs.extend_from_slice(&0u32.to_le_bytes());
    torzs.extend_from_slice(&1u16.to_le_bytes());
    torzs.extend_from_slice(&0x9003u16.to_le_bytes());
    torzs.extend_from_slice(&2u16.to_le_bytes());
    torzs.extend_from_slice(&20u32.to_le_bytes());
    torzs.extend_from_slice(&56u32.to_le_bytes());
    torzs.extend_from_slice(&0u32.to_le_bytes());
    torzs.extend_from_slice(b"2020:01:02 03:04:05\0");
    let exif = szegmens(0xE1, &[b"Exif\0\0".as_slice(), &torzs].concat());
    let xmp = szegmens(
        0xE1,
        &[
            b"http://ns.adobe.com/xap/1.0/\0".as_slice(),
            b"<rdf:Description><dc:subject>macska</dc:subject></rdf:Description>".as_slice(),
        ]
        .concat(),
    );
    let eredeti = jo(fs::read(&forras))?;
    let mut uj = eredeti[..2].to_vec();
    uj.extend_from_slice(&exif);
    uj.extend_from_slice(&xmp);
    uj.extend_from_slice(&eredeti[2..]);
    jo(fs::write(&forras, &uj))?;

    let cel = jo(masolat_mentese(&forras, None))?;
    let kapott = jo(fs::read(&cel))?;
    let szoveg = String::from_utf8_lossy(&kapott);
    assert!(szoveg.contains("PicaRust"), "nincs aláírás");
    assert!(
        szoveg.contains("2020:01:02 03:04:05"),
        "a felvételi idő elveszett"
    );
    assert!(
        szoveg.contains("exif:DateTimeOriginal=\"2020-01-02T03:04:05"),
        "{szoveg}"
    );
    assert!(szoveg.contains("<dc:creator>"), "nincs dc:creator");
    assert!(szoveg.contains("xmp:ModifyDate=\"20"), "nincs ModifyDate");
    assert!(!szoveg.contains("macska"), "a forrás adata átkerült");
    // a tájolás beégett: 32x16 helyett 16x32, a bal felső sarok a forrás bal alsó sarka
    let kep = jo(image::open(&cel))?.to_rgb8();
    assert_eq!(kep.dimensions(), (16, 32));
    let sarok = kep.get_pixel(0, 0).0;
    assert!(
        sarok[0] < 40 && sarok[1] > 200,
        "a tájolás nem égett be: {sarok:?}"
    );
    assert_eq!(jo(fs::read(&forras))?, uj, "a forrás változott");
    drop(fs::remove_dir_all(&mappa));
    Ok(())
}

#[test]
fn exif_nelkuli_forrasnal_is_van_alairas() -> Eredmeny {
    let mappa = probamappa("alairas-nincs-exif")?;
    let forras = mappa.join("kep.jpg");
    jo(RgbImage::from_pixel(8, 8, image::Rgb([10, 20, 30])).save(&forras))?;
    let cel = jo(masolat_mentese(&forras, None))?;
    let szoveg = String::from_utf8_lossy(&jo(fs::read(&cel))?).into_owned();
    assert!(szoveg.contains("PicaRust"), "nincs aláírás");
    assert!(
        szoveg.contains("exif:DateTimeOriginal=\"20"),
        "a fájl ideje nem került be: {szoveg}"
    );
    assert!(szoveg.contains("xmp:ModifyDate=\"20"), "nincs ModifyDate");
    drop(fs::remove_dir_all(&mappa));
    Ok(())
}

#[test]
fn a_masolat_mentese_a_picasapy_sorrendjet_koveti_forgatassal_vagassal_es_effekttel() -> Eredmeny {
    use crate::kepernyokep::{kepek_osszevetese, picasapy_referencia_fajl};

    // #886: a PicasaPy _render_for_save sorrendje (előbb forgatás/tükrözés, utána vágás, masolat.jpg
    // 24x64) eltért a saját nézőjétől és az exportálástól (szerkesztett.jpg 48x32). Ezt a hibát
    // nem vesszük át: a mentés mostantól a nézőben látott és exportált képet (szerkesztett.jpg)
    // követi.
    let mappa = probamappa("picasapy-sorrend")?;
    let forras_ref = jo(picasapy_referencia_fajl(
        "picasapy-export-lanc/forras_negyedes.png",
    ))?;
    let py_export_ref = jo(picasapy_referencia_fajl(
        "picasapy-export-lanc/szerkesztett.jpg",
    ))?;
    let ini_ref = jo(picasapy_referencia_fajl("picasapy-export-lanc/ini.txt"))?;
    let forras = mappa.join("forras_negyedes.png");
    jo(fs::copy(&forras_ref, &forras))?;
    jo(fs::copy(&ini_ref, mappa.join(".picasa.ini")))?;

    let cel = mappa.join("masolat-rust.jpg");
    jo(masolat_mentese(&forras, Some(&cel)))?;

    let rust_kep = jo(image::open(&cel))?.into_rgb8();
    let py_kep = jo(image::open(&py_export_ref))?.into_rgb8();
    assert_eq!(rust_kep.dimensions(), (48, 32));
    // A referencia 85-ös, a másolat mentése 95-ös JPEG-minőségű: az árnyalatok 8-as küszöbön egyeznek.
    let elteres = kepek_osszevetese(&rust_kep, &py_kep, 8)?;
    assert!(
        elteres.max_csatorna_kulonbseg <= 16 && elteres.eltero_arany() <= 0.01,
        "a másolat mentése eltér a PicasaPy export kimenetétől: {elteres:?}"
    );
    drop(fs::remove_dir_all(&mappa));
    Ok(())
}

/// A #760 6. pontja: ugyanarról a forrásról és ini-ről a PicasaPy `_render_for_save` és
/// `save_copy` útja futott (`tests/mentes_760_picasapy.py`), a két mentett kép képpontjait
/// mérjük. Mindkettő 4:2:0 színmintavétellel ír JPEG-et; a két kódoló kerekítése miatt a
/// színes éleken apró eltérés maradhat, a fényességben nem.
#[test]
fn a_mentett_kep_keppontjai_a_picasapy_mentesehez_merve() -> Eredmeny {
    use std::io::Write;
    let fenyesseg = |kep: &RgbImage| DynamicImage::ImageLuma8(imageops::grayscale(kep)).to_rgb8();
    let mut elteresek = Vec::new();
    for eset in [
        "forgatott-szepia",
        "tukrozott-fekete-feher",
        "vagott-javitott",
    ] {
        let referencia = |fajl: &str| {
            crate::kepernyokep::picasapy_referencia_fajl(&format!(
                "picasapy-ertesito-760/eset-{eset}/{fajl}"
            ))
        };
        let mappa = probamappa(eset)?;
        let forras = mappa.join("forras.jpg");
        jo(fs::copy(referencia("forras.jpg")?, &forras))?;
        jo(fs::copy(
            referencia("picasa.ini")?,
            mappa.join(".picasa.ini"),
        ))?;

        let cel = jo(masolat_mentese(&forras, None))?;

        let sajat = jo(image::open(&cel))?.to_rgb8();
        let minta = jo(image::open(referencia("mentett.jpg")?))?.to_rgb8();
        assert_eq!(sajat.dimensions(), minta.dimensions(), "{eset}");
        let szines = crate::kepernyokep::kepek_osszevetese(&sajat, &minta, 8)?;
        let luma =
            crate::kepernyokep::kepek_osszevetese(&fenyesseg(&sajat), &fenyesseg(&minta), 8)?;
        let sor = format!(
            "MENTES-OSSZEVETES: {eset} kuszob=8 eltero={}/{} legnagyobb={} fenyesseg-eltero={} \
             fenyesseg-legnagyobb={}\n",
            szines.eltero_pixel,
            szines.osszes_pixel,
            szines.max_csatorna_kulonbseg,
            luma.eltero_pixel,
            luma.max_csatorna_kulonbseg
        );
        jo(std::io::stdout().write_all(sor.as_bytes()))?;
        if szines.eltero_arany() > 0.05 || luma.eltero_arany() > 0.01 {
            elteresek.push(sor);
        }
        drop(fs::remove_dir_all(&mappa));
    }
    assert!(
        elteresek.is_empty(),
        "a mentett kép eltér a PicasaPy mentésétől: {elteresek:?}"
    );
    Ok(())
}

/// A kép színösszetevőinek mintavételi bájtjai a JPEG SOF szakaszából.
fn mintavetel(ut: &Path) -> Result<Vec<u8>, String> {
    let adat = jo(fs::read(ut))?;
    let (_, sof) = crate::exportalas::metaadat::szegmensek(&adat)
        .into_iter()
        .find(|(jel, _)| matches!(jel, 0xC0..=0xC2))
        .ok_or("nincs SOF szakasz")?;
    // jel (2), hossz (2), bitmélység (1), méret (4), darab (1), majd összetevőnként 3 bájt
    Ok(sof[10..]
        .as_chunks::<3>()
        .0
        .iter()
        .map(|resz| resz[1])
        .collect())
}

/// A #760 maradéka: a PicasaPy a másolatot 4:2:0 színmintavétellel írja.
#[test]
fn maradek_760_a_mentett_jpeg_420_mintavetelu_mint_a_picasapy() -> Eredmeny {
    let mappa = probamappa("mintavetel")?;
    let forras = forraskep(&mappa)?;

    let cel = jo(masolat_mentese(&forras, None))?;

    let minta = crate::kepernyokep::picasapy_referencia_fajl(
        "picasapy-ertesito-760/eset-vagott-javitott/mentett.jpg",
    )?;
    let minta = mintavetel(&minta)?;
    assert_eq!(minta, [0x22, 0x11, 0x11], "a PicasaPy mintája nem 4:2:0");
    assert_eq!(mintavetel(&cel)?, minta, "a mentett kép mintavétele");
    drop(fs::remove_dir_all(&mappa));
    Ok(())
}

/// A két kép eltérő képpontjainak befoglaló téglalapja 32-es csatornaküszöbön.
pub(super) fn elteres_doboz(a: &RgbImage, b: &RgbImage) -> Option<(u32, u32, u32, u32)> {
    let mut doboz: Option<(u32, u32, u32, u32)> = None;
    for ((x, y, p), q) in a.enumerate_pixels().zip(b.pixels()) {
        if p.0.iter().zip(q.0).any(|(x, y)| x.abs_diff(y) > 32) {
            doboz = Some(match doboz {
                Some((x0, y0, x1, y1)) => (x0.min(x), y0.min(y), x1.max(x), y1.max(y)),
                None => (x, y, x, y),
            });
        }
    }
    doboz
}

fn kivagas(kep: &RgbImage, (x0, y0, x1, y1): (u32, u32, u32, u32)) -> RgbImage {
    imageops::crop_imm(kep, x0, y0, x1 - x0 + 1, y1 - y0 + 1).to_image()
}

fn ref_kep_felirat(nev: &str) -> Result<RgbImage, String> {
    let ut =
        crate::kepernyokep::picasapy_referencia_fajl(&format!("picasapy-export-felirat/{nev}"))?;
    Ok(jo(image::open(ut))?.into_rgb8())
}

#[test]
fn a_masolat_mentese_es_a_mentes_maskent_beegeti_a_feliratot_es_az_ini_nem_kettoz_814_maradek(
) -> Eredmeny {
    use crate::belyeg_szerkesztes::Szerkesztesek;
    use std::io::Write;

    let mappa = probamappa("felirat-814")?;
    let ini = fs::read_to_string(crate::kepernyokep::picasapy_referencia_fajl(
        "picasapy-export-felirat/ini.txt",
    )?)
    .map_err(|e| e.to_string())?
    // a középre igazított felirat pontja a doboz bal felső sarka (#843), mint az export próbájában
    .replace("0.500000,0.300000,0.133333", "0.237106,0.300000,0.133333");
    let forras_ref =
        crate::kepernyokep::picasapy_referencia_fajl("picasapy-export-felirat/forras.jpg")?;
    let csupasz_ini: String = ini
        .lines()
        .filter(|s| !s.starts_with("text=") && !s.starts_with("textactive="))
        .map(|s| format!("{s}\n"))
        .collect();

    let feliratos_mappa = mappa.join("feliratos");
    let csupasz_mappa = mappa.join("csupasz");
    let maskent_mappa = mappa.join("maskent");
    jo(fs::create_dir_all(&feliratos_mappa))?;
    jo(fs::create_dir_all(&csupasz_mappa))?;
    jo(fs::create_dir_all(&maskent_mappa))?;
    jo(fs::write(feliratos_mappa.join(".picasa.ini"), &ini))?;
    jo(fs::write(csupasz_mappa.join(".picasa.ini"), &csupasz_ini))?;

    for nev in ["sima.jpg", "forgatott.jpg", "vagott.jpg", "kikapcsolt.jpg"] {
        let forras = feliratos_mappa.join(nev);
        let iker_forras = csupasz_mappa.join(nev);
        jo(fs::copy(&forras_ref, &forras))?;
        jo(fs::copy(&forras_ref, &iker_forras))?;

        let masolat = jo(masolat_mentese(&forras, None))?;
        let maskent_cel = maskent_mappa.join(format!("uj-{nev}"));
        let maskent = jo(masolat_mentese(&forras, Some(&maskent_cel)))?;
        let nelkule = jo(masolat_mentese(&iker_forras, None))?;

        let (kep_m, kep_a, kep_n) = (
            jo(image::open(&masolat))?.into_rgb8(),
            jo(image::open(&maskent))?.into_rgb8(),
            jo(image::open(&nelkule))?.into_rgb8(),
        );
        if nev == "kikapcsolt.jpg" {
            assert_eq!(kep_m, kep_n, "textactive=0 mellett is rajzolt (Másolat)");
            assert_eq!(kep_a, kep_n, "textactive=0 mellett is rajzolt (Másként)");
            continue;
        }
        let torzs = nev.trim_end_matches(".jpg");
        let merce = ref_kep_felirat(&format!("ref-{torzs}.png"))?;
        assert_eq!(kep_m.dimensions(), merce.dimensions(), "{nev}");
        assert_eq!(kep_a.dimensions(), merce.dimensions(), "{nev}");

        let d_m = elteres_doboz(&kep_m, &kep_n)
            .ok_or_else(|| format!("{nev}: nincs felirat a Másolat mentésén"))?;
        let d_ref = elteres_doboz(&merce, &kep_n).ok_or("nincs referencia-eltérés")?;
        let d = (
            d_m.0.min(d_ref.0),
            d_m.1.min(d_ref.1),
            d_m.2.max(d_ref.2),
            d_m.3.max(d_ref.3),
        );
        for (mod_nev, kep) in [("masolat", &kep_m), ("maskent", &kep_a)] {
            let e =
                crate::kepernyokep::kepek_osszevetese(&kivagas(kep, d), &kivagas(&merce, d), 64)?;
            let sor = format!(
                "FELULETHUSEG: mentes-{mod_nev}-{torzs} terulet={},{},{}x{} kuszob=64 eltero={}/{}\n",
                d.0,
                d.1,
                d.2 - d.0 + 1,
                d.3 - d.1 + 1,
                e.eltero_pixel,
                e.osszes_pixel
            );
            jo(std::io::stdout().write_all(sor.as_bytes()))?;
            assert!(
                e.eltero_arany() <= 0.05,
                "{nev} ({mod_nev}): eltér a PicasaPy-tól: {e:?}"
            );
        }
        // az ini változatlan: a mentett képek szakaszában nem marad szerkeszthető felirat
        let ini_most = jo(fs::read_to_string(feliratos_mappa.join(".picasa.ini")))?;
        assert_eq!(ini_most, ini, "{nev}: a forrás .picasa.ini megváltozott");
        assert!(
            !maskent_mappa.join(".picasa.ini").exists(),
            "a Mentés másként nem írhat .picasa.ini-t"
        );
        let szerk = Szerkesztesek::uj();
        assert!(
            szerk.olvas(&masolat).kulcs().is_empty(),
            "{nev}: a másolatnak nincs üres szerkesztési kulcsa"
        );
        assert!(
            szerk.olvas(&maskent).kulcs().is_empty(),
            "{nev}: a Mentés másként képének nincs üres szerkesztési kulcsa"
        );
    }
    drop(fs::remove_dir_all(&mappa));
    Ok(())
}

#[test]
fn a_masolat_mentese_nagy_tukrozott_es_tobb_feliratos_kepen_is_jo_814_maradek() -> Eredmeny {
    use pr_render::lanc::szoveg::{sorosit, SzovegBlokk};
    use std::io::Write;

    let mappa = probamappa("felirat-nagy-tukor-814")?;
    let ini = fs::read_to_string(crate::kepernyokep::picasapy_referencia_fajl(
        "picasapy-export-felirat/ini.txt",
    )?)
    .map_err(|e| e.to_string())?;
    let forras_nagy = mappa.join("nagy.png");
    jo(RgbImage::from_fn(4200, 3000, |x, _| {
        image::Rgb(if x < 2100 {
            [40, 80, 90]
        } else {
            [90, 60, 110]
        })
    })
    .save(&forras_nagy))?;
    jo(fs::write(mappa.join(".picasa.ini"), &ini))?;
    let mentett_nagy = jo(masolat_mentese(&forras_nagy, None))?;
    let merce_nagy = ref_kep_felirat("ref-nagy.png")?;
    let (szel, mag) = merce_nagy.dimensions();
    let kicsi = imageops::resize(
        &jo(image::open(&mentett_nagy))?.into_rgb8(),
        szel,
        mag,
        imageops::FilterType::Triangle,
    );
    let ures_nagy = RgbImage::from_fn(szel, mag, |x, _| {
        image::Rgb(if x < szel / 2 {
            [40, 80, 90]
        } else {
            [90, 60, 110]
        })
    });
    let d_ref = elteres_doboz(&merce_nagy, &ures_nagy).ok_or("nincs nagy referencia-eltérés")?;
    let d_kap = elteres_doboz(&kicsi, &ures_nagy).ok_or("nincs nagy felirat a másolaton")?;
    let d = (
        d_ref.0.min(d_kap.0),
        d_ref.1.min(d_kap.1),
        d_ref.2.max(d_kap.2),
        d_ref.3.max(d_kap.3),
    );
    let e =
        crate::kepernyokep::kepek_osszevetese(&kivagas(&kicsi, d), &kivagas(&merce_nagy, d), 64)?;
    let sor = format!(
        "FELULETHUSEG: mentes-nagy terulet={},{},{}x{} kuszob=64 eltero={}/{}\n",
        d.0,
        d.1,
        d.2 - d.0 + 1,
        d.3 - d.1 + 1,
        e.eltero_pixel,
        e.osszes_pixel
    );
    jo(std::io::stdout().write_all(sor.as_bytes()))?;
    assert!(e.eltero_arany() <= 0.05, "nagy másolat eltér: {e:?}");

    // tükrözött (flipped(1) + rotate(1)) és több feliratos eset
    let tukor_mappa = mappa.join("tukor");
    jo(fs::create_dir_all(&tukor_mappa))?;
    let forras_ref =
        crate::kepernyokep::picasapy_referencia_fajl("picasapy-export-felirat/forras.jpg")?;
    let forras_t = tukor_mappa.join("sima.jpg");
    let forras_tobb = tukor_mappa.join("tobb.jpg");
    jo(fs::copy(&forras_ref, &forras_t))?;
    jo(fs::copy(&forras_ref, &forras_tobb))?;

    let sima_text = ini
        .lines()
        .find(|s| s.starts_with("text="))
        .ok_or("nincs sima text=")?;
    let mut b1 = SzovegBlokk::uj("Felső".to_owned(), 0.1, 0.15);
    b1.meret = 48.0 / 360.0;
    b1.kitolto_argb = 0xffff_dc28;
    let mut b2 = SzovegBlokk::uj("Alsó".to_owned(), 0.1, 0.70);
    b2.meret = 48.0 / 360.0;
    b2.kitolto_argb = 0xff28_dcff;
    let tobb_ini = format!(
        "[sima.jpg]\nflipped=flipped(1)\nrotate=rotate(1)\n{sima_text}\ntextactive=1\n\
         [tobb.jpg]\ntext={}\ntextactive=1\n",
        sorosit(&[b1, b2])
    );
    jo(fs::write(tukor_mappa.join(".picasa.ini"), tobb_ini))?;

    let mentett_t = jo(masolat_mentese(&forras_t, None))?;
    let kep_t = jo(image::open(&mentett_t))?.into_rgb8();
    assert_eq!(kep_t.dimensions(), (480, 640));
    // rotate(1) visszafordítása (rotate270), majd flipped(1) visszatükrözése
    let vissza = imageops::flip_horizontal(&imageops::rotate270(&kep_t));
    let merce_sima = ref_kep_felirat("ref-sima.png")?;
    let forras_kep = jo(image::open(&forras_ref))?.into_rgb8();
    let d_sima = elteres_doboz(&merce_sima, &forras_kep).ok_or("nincs sima referencia")?;
    let e_t = crate::kepernyokep::kepek_osszevetese(
        &kivagas(&vissza, d_sima),
        &kivagas(&merce_sima, d_sima),
        64,
    )?;
    assert!(
        e_t.eltero_arany() <= 0.05,
        "tükrözött+forgatott másolat eltér: {e_t:?}"
    );

    let mentett_tobb = jo(masolat_mentese(&forras_tobb, None))?;
    let kep_tobb = jo(image::open(&mentett_tobb))?.into_rgb8();
    let felso_eltero = kivagas(&kep_tobb, (40, 50, 260, 150))
        .pixels()
        .zip(kivagas(&forras_kep, (40, 50, 260, 150)).pixels())
        .filter(|(a, b)| a.0.iter().zip(b.0).any(|(x, y)| x.abs_diff(y) > 48))
        .count();
    let also_eltero = kivagas(&kep_tobb, (40, 310, 260, 410))
        .pixels()
        .zip(kivagas(&forras_kep, (40, 310, 260, 410)).pixels())
        .filter(|(a, b)| a.0.iter().zip(b.0).any(|(x, y)| x.abs_diff(y) > 48))
        .count();
    assert!(
        felso_eltero > 100,
        "hiányzik a felső felirat: {felso_eltero}"
    );
    assert!(also_eltero > 100, "hiányzik az alsó felirat: {also_eltero}");

    drop(fs::remove_dir_all(&mappa));
    Ok(())
}

#[test]
fn a_bmp_gif_tiff_es_webp_masolat_mentese_sajat_formatumban_es_ismeretlen_utani_effekttel(
) -> Eredmeny {
    let minta = RgbImage::from_fn(32, 16, |x, y| {
        image::Rgb([20, (y * 15) as u8, (220 - x * 6) as u8])
    });
    for (kit, formatum) in [
        ("bmp", ImageFormat::Bmp),
        ("gif", ImageFormat::Gif),
        ("tif", ImageFormat::Tiff),
        ("tiff", ImageFormat::Tiff),
        ("webp", ImageFormat::WebP),
    ] {
        let mappa = probamappa(&format!("masolat-{kit}"))?;
        let forras = mappa.join(format!("kep.{kit}"));
        jo(minta.save_with_format(&forras, formatum))?;
        jo(fs::write(
            mappa.join(".picasa.ini"),
            format!("[kep.{kit}]\nfilters=valami=1;sepia=1;\nrotate=rotate(1)\n"),
        ))?;

        let cel = jo(masolat_mentese(&forras, None))?;
        assert_eq!(cel, mappa.join(format!("kep-001.{kit}")));
        let bajtok = jo(fs::read(&cel))?;
        assert_eq!(
            image::guess_format(&bajtok).ok(),
            Some(formatum),
            "{kit}: eltévedt formátum"
        );
        let kep = jo(image::load_from_memory(&bajtok))?.to_rgb8();
        assert_eq!(kep.dimensions(), (16, 32), "{kit}: a forgatás nem égett be");
        let p = kep.get_pixel(8, 16).0;
        assert!(
            p[0] > p[2],
            "{kit}: a valami=1 utáni szépia nem futott le: {p:?}"
        );
        drop(fs::remove_dir_all(&mappa));
    }
    Ok(())
}

/// A másolat sorszáma legfeljebb -4095-ig keres: a legkisebb szabad sorszámot adja,
/// ha minden sorszám foglalt, ütközési hibát, -4096-ot soha.
#[test]
fn a_masolat_sorszama_legfeljebb_4095_ig_keres() -> Eredmeny {
    let mappa = probamappa("sorszam-hatar")?;
    let forras = mappa.join("kep.jpg");
    jo(fs::write(&forras, b"forras"))?;
    for sorszam in [1, 2, 4] {
        jo(fs::write(mappa.join(format!("kep-{sorszam:03}.jpg")), b""))?;
    }
    assert_eq!(
        jo(kovetkezo_masolat_ut(&forras))?,
        mappa.join("kep-003.jpg")
    );
    for sorszam in 3..4095 {
        jo(fs::write(mappa.join(format!("kep-{sorszam:03}.jpg")), b""))?;
    }
    assert_eq!(
        jo(kovetkezo_masolat_ut(&forras))?,
        mappa.join("kep-4095.jpg")
    );
    jo(fs::write(mappa.join("kep-4095.jpg"), b""))?;
    assert_eq!(kovetkezo_masolat_ut(&forras), Err(MentesHiba::Utkozes));
    drop(fs::remove_dir_all(&mappa));
    Ok(())
}
