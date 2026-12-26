//! A fényképezőgép-összefoglalóhoz szükséges EXIF-adatok.

pub use crate::kamera_folyam::olvas_folyambol;

/// Az EXIF IFD olvasott mezői: záridő, rekesz, ISO, fókusztávolság és a 35 mm-es egyenérték.
pub(crate) const EXIF_CIMKEK: [u16; 5] = [0x829a, 0x829d, 0x8827, 0x920a, 0xa405];

#[derive(Debug, Clone, Default, PartialEq)]
pub struct KameraAdatok {
    pub nev: Option<String>,
    pub fokusztav_mm: Option<f64>,
    pub fokusztav_35mm: Option<u32>,
    pub expozicio_masodperc: Option<f64>,
    pub rekesz: Option<f64>,
    pub iso: Option<i64>,
}

pub fn olvas(bajtok: &[u8]) -> KameraAdatok {
    let Some(tiff_bajtok) = exif_tiff(bajtok) else {
        return KameraAdatok::default();
    };
    let Some(tiff) = crate::Tiff::uj_kep(&tiff_bajtok) else {
        return KameraAdatok::default();
    };
    osszesit(&tiff, tiff.ifd_mutato().map(|exif_ifd| (&tiff, exif_ifd)))
}

/// Az adatok az első IFD-ből és, ha van, az EXIF IFD-ből; a kettő külön kivonatban is állhat.
pub(crate) fn osszesit(
    elso: &crate::Tiff<'_>,
    exif: Option<(&crate::Tiff<'_>, usize)>,
) -> KameraAdatok {
    let make = ascii_mezo(elso, elso.elso_ifd, 0x010f);
    let model = ascii_mezo(elso, elso.elso_ifd, 0x0110);
    let nev = kamera_nev(make, model);
    let Some((tiff, exif_ifd)) = exif else {
        return KameraAdatok {
            nev,
            ..KameraAdatok::default()
        };
    };
    // a többértékű mezőt a PicasaPy (Pillow) sorozatként kapja, és kihagyja: a
    // fókusztávolság, a záridő, a rekesz és az ISO csak egy értékkel jelenik meg
    let szam = |tag| {
        tiff.bejegyzes(exif_ifd, tag)
            .filter(|mezo| mezo.darab == 1)
            .and_then(|mezo| szamertek(tiff, &mezo))
    };
    // A nem egész típusú ISO a PicasaPyban sem jelenik meg.
    let iso = tiff
        .bejegyzes(exif_ifd, 0x8827)
        .filter(|mezo| mezo.darab == 1)
        .and_then(|mezo| tiff.egesz(&mezo))
        .filter(|ertek| *ertek != 0);
    // a többértékű tagot a PicasaPy (Pillow) sorozatként kapja, és nem veszi figyelembe
    let fokusztav_35mm = tiff
        .bejegyzes(exif_ifd, 0xa405)
        .filter(|mezo| mezo.darab == 1)
        .and_then(|mezo| tiff.egesz(&mezo))
        .and_then(|ertek| u32::try_from(ertek).ok())
        .filter(|ertek| *ertek > 0);

    KameraAdatok {
        nev,
        fokusztav_mm: szam(0x920a),
        fokusztav_35mm,
        expozicio_masodperc: szam(0x829a),
        rekesz: szam(0x829d),
        iso,
    }
}

pub(crate) fn exif_tiff(bajtok: &[u8]) -> Option<Vec<u8>> {
    if bajtok.starts_with(b"\xff\xd8") {
        return crate::jpeg_exif(bajtok);
    }
    if bajtok.starts_with(b"\x89PNG\r\n\x1a\n") {
        return crate::png_exif(bajtok).ok().flatten();
    }
    if bajtok.get(..4) == Some(b"RIFF") && bajtok.get(8..12) == Some(b"WEBP") {
        return crate::formatumok::webp_exif_szelet(bajtok).map(<[u8]>::to_vec);
    }
    (bajtok.starts_with(b"II") || bajtok.starts_with(b"MM")).then(|| bajtok.to_vec())
}

pub(crate) fn ascii_mezo(tiff: &crate::Tiff<'_>, ifd: usize, tag: u16) -> Option<String> {
    let nev = tiff
        .bejegyzes(ifd, tag)
        .and_then(|mezo| tiff.ascii(&mezo))
        .map(|bajtok| {
            // a mező végén álló minden NUL bájt kitöltés, nem a név része
            String::from_utf8_lossy(&bajtok)
                .trim_end_matches(|jel: char| jel == '\0' || jel.is_whitespace())
                .trim_start()
                .to_owned()
        })?;
    (!nev.is_empty()).then_some(nev)
}

fn kamera_nev(make: Option<String>, model: Option<String>) -> Option<String> {
    let make = make.filter(|make| !make.is_empty()).map(|make| {
        if make.eq_ignore_ascii_case("NIKON CORPORATION") {
            "NIKON".to_owned()
        } else {
            make
        }
    });
    let model = model.filter(|model| !model.is_empty());
    match (make, model) {
        (Some(make), Some(model))
            if model
                .get(..make.len())
                .is_some_and(|prefix| prefix.eq_ignore_ascii_case(&make)) =>
        {
            Some(model)
        }
        (Some(make), Some(model)) => Some(format!("{make} {model}")),
        (Some(make), None) => Some(make),
        (None, model) => model,
    }
}

/// A fókusztávolság, a záridő és a rekesz értéke. A PicasaPy `float(value)`-val olvassa
/// (`reader.py` `_rational`), ezért mérve nemcsak az előjel nélküli racionális, hanem az
/// előjeles racionális, az egész és a lebegőpontos típus is megjelenik; a nulla nevező
/// nem ad értéket. A BYTE típus kimarad: azt a
/// Pillow bájtsorként adja, a PicasaPy pedig szövegként olvasná számmá.
pub(crate) fn szamertek(tiff: &crate::Tiff<'_>, mezo: &crate::Bejegyzes) -> Option<f64> {
    let ertek = match mezo.tipus {
        5 | 10 => {
            let adat = tiff.nyers_adat(mezo)?;
            let szamlalo: [u8; 4] = adat.get(..4)?.try_into().ok()?;
            let nevezo: [u8; 4] = adat.get(4..8)?.try_into().ok()?;
            let (szamlalo, nevezo) = match (mezo.tipus, tiff.sorrend) {
                (5, crate::Bajsorrend::Kis) => (
                    f64::from(u32::from_le_bytes(szamlalo)),
                    f64::from(u32::from_le_bytes(nevezo)),
                ),
                (5, crate::Bajsorrend::Nagy) => (
                    f64::from(u32::from_be_bytes(szamlalo)),
                    f64::from(u32::from_be_bytes(nevezo)),
                ),
                (_, crate::Bajsorrend::Kis) => (
                    f64::from(i32::from_le_bytes(szamlalo)),
                    f64::from(i32::from_le_bytes(nevezo)),
                ),
                (_, crate::Bajsorrend::Nagy) => (
                    f64::from(i32::from_be_bytes(szamlalo)),
                    f64::from(i32::from_be_bytes(nevezo)),
                ),
            };
            if nevezo == 0.0 {
                return None;
            }
            szamlalo / nevezo
        }
        11 => {
            let bajtok: [u8; 4] = tiff.nyers_adat(mezo)?.get(..4)?.try_into().ok()?;
            f64::from(match tiff.sorrend {
                crate::Bajsorrend::Kis => f32::from_le_bytes(bajtok),
                crate::Bajsorrend::Nagy => f32::from_be_bytes(bajtok),
            })
        }
        12 => {
            let bajtok: [u8; 8] = tiff.nyers_adat(mezo)?.get(..8)?.try_into().ok()?;
            match tiff.sorrend {
                crate::Bajsorrend::Kis => f64::from_le_bytes(bajtok),
                crate::Bajsorrend::Nagy => f64::from_be_bytes(bajtok),
            }
        }
        3 | 4 | 6 | 8 | 9 => tiff.egesz(mezo)? as f64,
        _ => return None,
    };
    ertek.is_finite().then_some(ertek)
}

#[cfg(test)]
mod tesztek {
    use super::{kamera_nev, KameraAdatok};

    /// A teljes fájlból és a darabjaiból olvasott adat minden esetben ugyanaz.
    fn olvas(bajtok: &[u8]) -> KameraAdatok {
        let adat = super::olvas(bajtok);
        let folyambol = super::olvas_folyambol(std::io::Cursor::new(bajtok));
        assert_eq!(folyambol, adat);
        adat
    }

    #[test]
    fn a_fenykepezogep_nevet_a_tiff_make_es_model_mezoje_adja() {
        let mut tiff = vec![0; 50];
        tiff[..4].copy_from_slice(b"II*\0");
        tiff[4..8].copy_from_slice(&8_u32.to_le_bytes());
        tiff[8..10].copy_from_slice(&2_u16.to_le_bytes());
        tiff[10..12].copy_from_slice(&0x010f_u16.to_le_bytes());
        tiff[12..14].copy_from_slice(&2_u16.to_le_bytes());
        tiff[14..18].copy_from_slice(&6_u32.to_le_bytes());
        tiff[18..22].copy_from_slice(&38_u32.to_le_bytes());
        tiff[22..24].copy_from_slice(&0x0110_u16.to_le_bytes());
        tiff[24..26].copy_from_slice(&2_u16.to_le_bytes());
        tiff[26..30].copy_from_slice(&6_u32.to_le_bytes());
        tiff[30..34].copy_from_slice(&44_u32.to_le_bytes());
        tiff[38..44].copy_from_slice(b"Canon\0");
        tiff[44..50].copy_from_slice(b"EOS R\0");

        assert_eq!(olvas(&tiff).nev.as_deref(), Some("Canon EOS R"));
    }

    /// Kis endián TIFF a gyártóval, a modellel és az EXIF IFD `0xa405` tagjával (SHORT).
    fn minta_tiff(gyarto: &[u8], modell: &[u8], fokusz_35mm: &[u16]) -> Vec<u8> {
        let gyarto_hely = 50_u32;
        let modell_hely = gyarto_hely + gyarto.len() as u32;
        let exif_hely = (modell_hely + modell.len() as u32).next_multiple_of(2);
        let ertek_hely = exif_hely + 18;
        let mut tiff = Vec::from(*b"II*\0");
        tiff.extend(8_u32.to_le_bytes());
        tiff.extend(3_u16.to_le_bytes());
        for (tag, tipus, darab, ertek) in [
            (0x010f_u16, 2_u16, gyarto.len() as u32, gyarto_hely),
            (0x0110, 2, modell.len() as u32, modell_hely),
            (0x8769, 4, 1, exif_hely),
        ] {
            tiff.extend(tag.to_le_bytes());
            tiff.extend(tipus.to_le_bytes());
            tiff.extend(darab.to_le_bytes());
            tiff.extend(ertek.to_le_bytes());
        }
        tiff.extend(0_u32.to_le_bytes());
        tiff.extend(gyarto);
        tiff.extend(modell);
        tiff.resize(exif_hely as usize, 0);
        tiff.extend(1_u16.to_le_bytes());
        tiff.extend(0xa405_u16.to_le_bytes());
        tiff.extend(3_u16.to_le_bytes());
        tiff.extend((fokusz_35mm.len() as u32).to_le_bytes());
        let ertekek: Vec<u8> = fokusz_35mm
            .iter()
            .flat_map(|ertek| ertek.to_le_bytes())
            .collect();
        if ertekek.len() <= 4 {
            let mut helyben = ertekek;
            helyben.resize(4, 0);
            tiff.extend(helyben);
            tiff.extend(0_u32.to_le_bytes());
        } else {
            tiff.extend(ertek_hely.to_le_bytes());
            tiff.extend(0_u32.to_le_bytes());
            tiff.extend(ertekek);
        }
        tiff
    }

    #[test]
    fn a_tobb_zaro_nul_bajt_nem_marad_a_fenykepezogep_neveben() {
        let adat = olvas(&minta_tiff(b"Canon\0\0\0", b"EOS R \0\0", &[24]));

        assert_eq!(adat.nev.as_deref(), Some("Canon EOS R"));
        assert_eq!(adat.fokusztav_35mm, Some(24));
    }

    #[test]
    fn a_csak_nul_bajtbol_allo_gyarto_es_modell_nem_ad_nevet() {
        assert_eq!(
            olvas(&minta_tiff(b"\0\0\0\0\0\0", b"\0\0\0\0\0", &[24])).nev,
            None
        );
    }

    #[test]
    fn a_tobberteku_35_mm_es_fokusztavolsag_kimarad_mint_a_picasapyban() {
        // PicasaPy-mérés (Pillow 12.3): a (24, 35) és a (24, 35, 50) értékre is None
        assert_eq!(
            olvas(&minta_tiff(b"Canon\0", b"EOS R\0", &[24, 35])).fokusztav_35mm,
            None
        );
        assert_eq!(
            olvas(&minta_tiff(b"Canon\0", b"EOS R\0", &[24, 35, 50])).fokusztav_35mm,
            None
        );
        assert_eq!(
            olvas(&minta_tiff(b"Canon\0", b"EOS R\0", &[24])).fokusztav_35mm,
            Some(24)
        );
    }

    /// Kis endián TIFF, amelynek EXIF IFD-jében a megadott mezők állnak: tag, típus, darab és
    /// az érték bájtjai. A négy bájtnál hosszabb érték az IFD utáni adatterületre kerül.
    fn exif_mezos_tiff(mezok: &[(u16, u16, u32, Vec<u8>)]) -> Vec<u8> {
        const EXIF_HELY: usize = 26;
        let mut tiff = Vec::from(*b"II*\0");
        tiff.extend(8_u32.to_le_bytes());
        tiff.extend(1_u16.to_le_bytes());
        tiff.extend(0x8769_u16.to_le_bytes());
        tiff.extend(4_u16.to_le_bytes());
        tiff.extend(1_u32.to_le_bytes());
        tiff.extend((EXIF_HELY as u32).to_le_bytes());
        tiff.extend(0_u32.to_le_bytes());
        let mut adat_hely = EXIF_HELY + 2 + 12 * mezok.len() + 4;
        let mut adatok: Vec<u8> = Vec::new();
        tiff.extend((mezok.len() as u16).to_le_bytes());
        for (tag, tipus, darab, bajtok) in mezok {
            tiff.extend(tag.to_le_bytes());
            tiff.extend(tipus.to_le_bytes());
            tiff.extend(darab.to_le_bytes());
            if bajtok.len() <= 4 {
                let mut helyben = bajtok.clone();
                helyben.resize(4, 0);
                tiff.extend(helyben);
            } else {
                tiff.extend((adat_hely as u32).to_le_bytes());
                adat_hely += bajtok.len();
                adatok.extend(bajtok);
            }
        }
        tiff.extend(0_u32.to_le_bytes());
        tiff.extend(adatok);
        tiff
    }

    fn racionalis(ertekek: &[(u32, u32)]) -> Vec<u8> {
        ertekek
            .iter()
            .flat_map(|(szamlalo, nevezo)| [szamlalo.to_le_bytes(), nevezo.to_le_bytes()])
            .flatten()
            .collect()
    }

    fn elojeles_racionalis(ertekek: &[(i32, i32)]) -> Vec<u8> {
        ertekek
            .iter()
            .flat_map(|(szamlalo, nevezo)| [szamlalo.to_le_bytes(), nevezo.to_le_bytes()])
            .flatten()
            .collect()
    }

    fn rovidek(ertekek: &[u16]) -> Vec<u8> {
        ertekek
            .iter()
            .flat_map(|ertek| ertek.to_le_bytes())
            .collect()
    }

    const FOKUSZ: u16 = 0x920a;
    const ZARIDO: u16 = 0x829a;
    const REKESZ: u16 = 0x829d;
    const ISO: u16 = 0x8827;

    // A várt értékek a futó PicasaPy mérései (Pillow 12.3, `kamera_exif_picasapy.py`); a
    // teljes táblát a `pr-app` hisztogrampróbája veti össze a `meres.tsv`-vel.
    #[test]
    fn az_elojeles_racionalis_mezo_is_erteket_ad_mint_a_picasapyban() {
        let adat = olvas(&exif_mezos_tiff(&[
            (FOKUSZ, 10, 1, elojeles_racionalis(&[(67, 10)])),
            (ZARIDO, 10, 1, elojeles_racionalis(&[(1, 60)])),
            (REKESZ, 10, 1, elojeles_racionalis(&[(17, 10)])),
        ]));
        assert_eq!(adat.fokusztav_mm, Some(6.7));
        assert_eq!(adat.expozicio_masodperc, Some(1.0 / 60.0));
        assert_eq!(adat.rekesz, Some(1.7));

        // a negatív érték sem vész el: a PicasaPy `-6.7 mm`-t és `f/-1.7`-et ír ki
        let negativ = olvas(&exif_mezos_tiff(&[
            (FOKUSZ, 10, 1, elojeles_racionalis(&[(-67, 10)])),
            (ZARIDO, 10, 1, elojeles_racionalis(&[(5, -2)])),
        ]));
        assert_eq!(negativ.fokusztav_mm, Some(-6.7));
        assert_eq!(negativ.expozicio_masodperc, Some(-2.5));
    }

    #[test]
    fn az_egesz_es_a_lebegopontos_mezo_is_erteket_ad_mint_a_picasapyban() {
        let egesz = olvas(&exif_mezos_tiff(&[
            (FOKUSZ, 3, 1, rovidek(&[50])),
            (ZARIDO, 4, 1, 30_u32.to_le_bytes().to_vec()),
            (REKESZ, 9, 1, (-4_i32).to_le_bytes().to_vec()),
        ]));
        assert_eq!(egesz.fokusztav_mm, Some(50.0));
        assert_eq!(egesz.expozicio_masodperc, Some(30.0));
        assert_eq!(egesz.rekesz, Some(-4.0));

        let lebego = olvas(&exif_mezos_tiff(&[
            (FOKUSZ, 11, 1, 6.5_f32.to_le_bytes().to_vec()),
            (ZARIDO, 12, 1, 0.25_f64.to_le_bytes().to_vec()),
            (REKESZ, 6, 1, vec![4]),
        ]));
        assert_eq!(lebego.fokusztav_mm, Some(6.5));
        assert_eq!(lebego.expozicio_masodperc, Some(0.25));
        assert_eq!(lebego.rekesz, Some(4.0));
    }

    #[test]
    fn a_nulla_nevezoju_es_a_byte_tipusu_mezo_nem_ad_erteket() {
        let adat = olvas(&exif_mezos_tiff(&[
            (FOKUSZ, 5, 1, racionalis(&[(35, 0)])),
            (ZARIDO, 10, 1, elojeles_racionalis(&[(1, 0)])),
            // a BYTE típust a Pillow bájtsorként adja: nem szám
            (REKESZ, 1, 1, vec![8]),
        ]));
        assert_eq!(adat.fokusztav_mm, None);
        assert_eq!(adat.expozicio_masodperc, None);
        assert_eq!(adat.rekesz, None);
    }

    #[test]
    fn a_tobberteku_racionalis_mezo_elso_erteke_szamit() {
        // a PicasaPy a többértékű mezőt kihagyja, egyik érték sem jelenik meg
        let adat = olvas(&exif_mezos_tiff(&[
            (FOKUSZ, 5, 2, racionalis(&[(35, 1), (70, 1)])),
            (ZARIDO, 3, 2, rovidek(&[2, 4])),
            (REKESZ, 5, 2, racionalis(&[(28, 10), (56, 10)])),
        ]));
        assert_eq!(adat.fokusztav_mm, None);
        assert_eq!(adat.expozicio_masodperc, None);
        assert_eq!(adat.rekesz, None);
    }

    #[test]
    fn a_tobberteku_iso_az_elso_ertekkel_jelenik_meg() {
        let iso =
            |tipus, darab, bajtok| olvas(&exif_mezos_tiff(&[(ISO, tipus, darab, bajtok)])).iso;
        assert_eq!(iso(3, 1, rovidek(&[100])), Some(100));
        // a PicasaPy a többértékű ISO-t kihagyja, egyik érték sem jelenik meg
        assert_eq!(iso(3, 2, rovidek(&[100, 200])), None);
        assert_eq!(iso(3, 3, rovidek(&[400, 400, 800])), None);
        assert_eq!(iso(4, 1, 102_400_u32.to_le_bytes().to_vec()), Some(102_400));
        // mérve: a nulla és a racionális ISO a PicasaPyban sem jelenik meg
        assert_eq!(iso(3, 1, rovidek(&[0])), None);
        assert_eq!(iso(5, 1, racionalis(&[(100, 1)])), None);
    }

    #[test]
    fn a_gyarto_normalizalasa_es_a_modellel_valo_osszevetes_nem_erzekeny_a_kisbeture() {
        assert_eq!(
            kamera_nev(
                Some("nikon corporation".to_owned()),
                Some("nikon d850".to_owned())
            )
            .as_deref(),
            Some("nikon d850")
        );
    }
}
