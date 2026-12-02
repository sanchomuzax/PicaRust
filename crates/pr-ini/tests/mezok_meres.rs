use pr_ini::{mezok, IniDocument};

struct Mezo {
    szakasz: Option<&'static str>,
    csillag: bool,
    rejtett: bool,
    felirat: Option<&'static str>,
    forgatas: u32,
    tukrozes: u8,
    effektek: Option<&'static str>,
    albumok: &'static [&'static str],
}

struct Kep {
    keresett: &'static str,
    mezo: Mezo,
}

struct Album {
    token: &'static str,
    nev: Option<&'static str>,
    datum: Option<&'static str>,
    leiras: Option<&'static str>,
    hely: Option<&'static str>,
    zene: bool,
    zene_fajl: &'static str,
}

struct Minta {
    nev: &'static str,
    hex: &'static str,
    kep_szakaszok: &'static [Kep],
    kepek: &'static [Kep],
    albumok: &'static [Album],
}

include!("data/mezok_expected.rs");

fn assert_mezo(actual: mezok::PhotoFields<'_>, expected: &Mezo, sample: &str) {
    assert_eq!(actual.section_name, expected.szakasz, "{sample}");
    assert_eq!(actual.star, expected.csillag, "{sample}");
    assert_eq!(actual.hidden, expected.rejtett, "{sample}");
    assert_eq!(actual.caption, expected.felirat, "{sample}");
    assert_eq!(actual.rotate_steps, expected.forgatas, "{sample}");
    assert_eq!(actual.flip_flags, expected.tukrozes, "{sample}");
    assert_eq!(actual.filters, expected.effektek, "{sample}");
    assert_eq!(actual.album_refs, expected.albumok, "{sample}");
}

fn hex_bajtok(hex: &str) -> Result<Vec<u8>, String> {
    let bytes = hex.as_bytes();
    let (pairs, remainder) = bytes.as_chunks::<2>();
    if !remainder.is_empty() {
        return Err("a mért hexadecimális bemenet páratlan hosszú".to_owned());
    }
    let mut result = Vec::with_capacity(pairs.len());
    for pair in pairs {
        let digits = std::str::from_utf8(pair).map_err(|error| error.to_string())?;
        result.push(u8::from_str_radix(digits, 16).map_err(|error| error.to_string())?);
    }
    Ok(result)
}

#[test]
fn mezok_es_szakaszok_egyeznek_a_futtatott_picasapy_meressel() -> Result<(), String> {
    for sample in MINTAK {
        let bytes = hex_bajtok(sample.hex)?;
        let document = IniDocument::parse(&bytes).map_err(|error| error.to_string())?;

        let actual_sections: Vec<_> = mezok::photo_sections(&document).collect();
        assert_eq!(
            actual_sections.len(),
            sample.kep_szakaszok.len(),
            "{}",
            sample.nev
        );
        for ((actual_name, actual_fields), expected) in
            actual_sections.into_iter().zip(sample.kep_szakaszok)
        {
            assert_eq!(actual_name, expected.keresett, "{}", sample.nev);
            assert_mezo(actual_fields, &expected.mezo, sample.nev);
        }

        for expected in sample.kepek {
            let actual = mezok::photo_fields(&document, expected.keresett);
            assert_mezo(actual, &expected.mezo, sample.nev);
        }

        let actual_albums: Vec<_> = mezok::albums(&document).collect();
        assert_eq!(actual_albums.len(), sample.albumok.len(), "{}", sample.nev);
        for (actual, expected) in actual_albums.iter().zip(sample.albumok) {
            assert_eq!(actual.token, expected.token, "{}", sample.nev);
            assert_eq!(actual.name, expected.nev, "{}", sample.nev);
            assert_eq!(actual.date, expected.datum, "{}", sample.nev);
            assert_eq!(actual.description, expected.leiras, "{}", sample.nev);
            assert_eq!(actual.location, expected.hely, "{}", sample.nev);
            assert_eq!(actual.use_music, expected.zene, "{}", sample.nev);
            assert_eq!(actual.music_file, expected.zene_fajl, "{}", sample.nev);
        }
    }
    Ok(())
}
