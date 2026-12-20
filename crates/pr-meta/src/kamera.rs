//! A fényképezőgép-összefoglalóhoz szükséges EXIF-adatok.

#[derive(Debug, Clone, Default, PartialEq)]
pub struct KameraAdatok {
    pub nev: Option<String>,
    pub fokusztav_mm: Option<f64>,
    pub fokusztav_35mm: Option<u32>,
    pub expozicio_masodperc: Option<f64>,
    pub rekesz: Option<f64>,
    pub iso: Option<u32>,
}

pub fn olvas(bajtok: &[u8]) -> KameraAdatok {
    let Some(tiff_bajtok) = exif_tiff(bajtok) else {
        return KameraAdatok::default();
    };
    let Some(tiff) = crate::Tiff::uj_kep(&tiff_bajtok) else {
        return KameraAdatok::default();
    };
    let make = ascii_mezo(&tiff, tiff.elso_ifd, 0x010f);
    let model = ascii_mezo(&tiff, tiff.elso_ifd, 0x0110);
    let nev = kamera_nev(make, model);
    let Some(exif_ifd) = tiff.ifd_mutato() else {
        return KameraAdatok {
            nev,
            ..KameraAdatok::default()
        };
    };
    let racional = |tag| {
        tiff.bejegyzes(exif_ifd, tag)
            .and_then(|mezo| racionalis(&tiff, &mezo))
    };
    let iso = tiff
        .bejegyzes(exif_ifd, 0x8827)
        .filter(|mezo| mezo.darab == 1)
        .and_then(|mezo| tiff.egesz(&mezo))
        .and_then(|ertek| u32::try_from(ertek).ok())
        .filter(|ertek| *ertek > 0);
    let fokusztav_35mm = tiff
        .bejegyzes(exif_ifd, 0xa405)
        .and_then(|mezo| tiff.egesz(&mezo))
        .and_then(|ertek| u32::try_from(ertek).ok())
        .filter(|ertek| *ertek > 0);

    KameraAdatok {
        nev,
        fokusztav_mm: racional(0x920a),
        fokusztav_35mm,
        expozicio_masodperc: racional(0x829a),
        rekesz: racional(0x829d),
        iso,
    }
}

fn exif_tiff(bajtok: &[u8]) -> Option<Vec<u8>> {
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

fn ascii_mezo(tiff: &crate::Tiff<'_>, ifd: usize, tag: u16) -> Option<String> {
    let nev = tiff
        .bejegyzes(ifd, tag)
        .and_then(|mezo| tiff.ascii(&mezo))
        .map(|bajtok| String::from_utf8_lossy(&bajtok).trim().to_owned())?;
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

fn racionalis(tiff: &crate::Tiff<'_>, mezo: &crate::Bejegyzes) -> Option<f64> {
    if mezo.tipus != 5 || mezo.darab == 0 {
        return None;
    }
    let adat = tiff.nyers_adat(mezo)?;
    let szamlalo: [u8; 4] = adat.get(..4)?.try_into().ok()?;
    let nevezo: [u8; 4] = adat.get(4..8)?.try_into().ok()?;
    let u32_bajtok = |bajtok: [u8; 4]| match tiff.sorrend {
        crate::Bajsorrend::Kis => u32::from_le_bytes(bajtok),
        crate::Bajsorrend::Nagy => u32::from_be_bytes(bajtok),
    };
    let nevezo = u32_bajtok(nevezo);
    if nevezo == 0 {
        return None;
    }
    let ertek = f64::from(u32_bajtok(szamlalo)) / f64::from(nevezo);
    ertek.is_finite().then_some(ertek)
}

#[cfg(test)]
mod tesztek {
    use super::{kamera_nev, olvas};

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
