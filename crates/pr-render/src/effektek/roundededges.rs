// A PicasaPy 0740144f teljes `RoundedEdges` láncában mért kimenetek.
// A táblázat utolsó oszlopa az RGB-kép összes bájtjának FNV-1a 64 bites
// ellenőrzőösszege. Az ötödik oszlop a PicasaPy `apply_filters` kihagyott-listája.
//
// Előállító parancs a PicasaPy 0740144f checkout gyökeréből:
// ```text
// PYTHONPATH=src python3 - <<'PY'
// import numpy as np
// from picasapy.ini.filters import parse_filters
// from picasapy.render.chain import apply_filters
//
// cases = [
//     ("alap_64x48", 64, 48, "RoundedEdges=1;"),
//     ("alapertelmezett_200x150", 200, 150, "RoundedEdges=1;"),
//     ("nan_tartalek_200x150", 200, 150, "RoundedEdges=1,nan,ff804020;"),
//     ("inf_tartalek_200x150", 200, 150, "RoundedEdges=1,inf,ff804020;"),
//     ("tie_1_5_rovid_szin", 10, 15, "RoundedEdges=1,30,f;"),
//     ("tie_2_5_hosszu_szin", 10, 15, "RoundedEdges=1,50,123456789a;"),
//     ("rovid_szin", 64, 48, "RoundedEdges=1,50,f;"),
//     ("hosszu_szin", 64, 48, "RoundedEdges=1,50,123456789a;"),
//     ("sugar_max", 12, 14, "RoundedEdges=1,100,ff804020;"),
//     ("szelesseg_fele_korlat", 11, 15, "RoundedEdges=1,100,ff804020;"),
//     ("magassag_fele_korlat", 15, 11, "RoundedEdges=1,100,ff804020;"),
//     ("negativ_sugar_lathato_szin", 1001, 1001, "RoundedEdges=1,-40,ff123456;"),
//     ("felso_vagas", 14, 10, "RoundedEdges=1,160,abcdef;"),
//     ("nan_tartalek_40x40", 40, 40, "RoundedEdges=1,nan,ff804020;"),
//     ("inf_tartalek_40x40", 40, 40, "RoundedEdges=1,inf,01234567;"),
//     ("szokozos_sugar", 64, 48, "RoundedEdges=1, 30 ,ff123456;"),
//     ("szokozos_szin", 64, 48, "RoundedEdges=1,30, ff123456 ;"),
//     ("ures_sugar", 13, 9, "RoundedEdges=1,,ff00ff00;"),
//     ("hibas_sugar", 13, 9, "RoundedEdges=1,nem-szam,ff00ff00;"),
//     ("ures_szin", 13, 9, "RoundedEdges=1,50,;"),
//     ("hibas_szin", 13, 9, "RoundedEdges=1,50,not-hex;"),
//     ("nagybetus_szin", 64, 48, "RoundedEdges=1,50,ABCDEF;"),
//     ("1x9", 1, 9, "RoundedEdges=1,100,ff00ff00;"),
//     ("17x1", 17, 1, "RoundedEdges=1,100,ff00ff00;"),
//     ("2x2", 2, 2, "RoundedEdges=1,100,ff00ff00;"),
//     ("nagy_1001x1001", 1001, 1001, "RoundedEdges=1,100,12345678;"),
// ]
//
// def source(w, h):
//     y, x = np.indices((h, w), dtype=np.uint64)
//     return np.stack(((x * 37 + y * 19 + 13) % 256,
//                      (x * 11 + y * 53 + 7) % 256,
//                      (x * 71 + y * 29 + 3) % 256), axis=-1).astype(np.uint8)
//
// def fnv64(data):
//     result = 0xcbf29ce484222325
//     for byte in data:
//         result = ((result ^ byte) * 0x100000001b3) & 0xffffffffffffffff
//     return f"{result:016x}"
//
// for name, w, h, chain in cases:
//     original = source(w, h)
//     result, skipped = apply_filters(original, tuple(parse_filters(chain)))
//     state = ",".join(skipped) or "ok"
//     print("\t".join((name, str(w), str(h), chain, state,
//                       fnv64(result.tobytes(order="C")))))
// PY
// ```
//
// A parancs stdoutja közvetlenül a táblázat, a meglévő táblát nem olvassa.

pub const NEV: &str = "roundededges";
pub const LANC_NEV: &str = "RoundedEdges";

pub fn alkalmaz(
    kep: &image::RgbImage,
    parameterek: &[String],
) -> Result<image::RgbImage, crate::Hiba> {
    let sugar = sugar_szazalek(parameterek)?;
    let szin = parameterek
        .get(1)
        .cloned()
        .unwrap_or_else(|| "ffffffff".to_owned());
    let border_parameterek = [
        "0".to_owned(),
        "0".to_owned(),
        sugar,
        szin.clone(),
        szin,
        "0".to_owned(),
    ];
    crate::effektek::_effekt_border::alkalmaz(kep, &border_parameterek).map_err(|hiba| match hiba {
        crate::Hiba::HibasParameter { ok, .. } => hibas_parameter(&ok),
        masik => masik,
    })
}

fn sugar_szazalek(parameterek: &[String]) -> Result<String, crate::Hiba> {
    let Some(nyers) = parameterek.first() else {
        return Ok("20".to_owned());
    };
    let ertek = nyers
        .trim()
        .parse::<f64>()
        .map_err(|_| hibas_parameter(nyers))?;
    if ertek.is_finite() {
        Ok(nyers.clone())
    } else {
        Ok("20".to_owned())
    }
}

fn hibas_parameter(ok: &str) -> crate::Hiba {
    crate::Hiba::HibasParameter {
        effekt: NEV.to_owned(),
        ok: ok.to_owned(),
    }
}

#[cfg(test)]
mod tesztek {
    use super::alkalmaz;

    const MERESI_TABLA: &str = r#"alap_64x48	64	48	RoundedEdges=1;	ok	a0b5bc8b7d4a909d
alapertelmezett_200x150	200	150	RoundedEdges=1;	ok	a30920a77bef305b
nan_tartalek_200x150	200	150	RoundedEdges=1,nan,ff804020;	ok	2a3e8d3b02c88d07
inf_tartalek_200x150	200	150	RoundedEdges=1,inf,ff804020;	ok	2a3e8d3b02c88d07
tie_1_5_rovid_szin	10	15	RoundedEdges=1,30,f;	ok	bbd144237a3181c1
tie_2_5_hosszu_szin	10	15	RoundedEdges=1,50,123456789a;	ok	efce937311b50ecf
rovid_szin	64	48	RoundedEdges=1,50,f;	ok	b91cf64fca870280
hosszu_szin	64	48	RoundedEdges=1,50,123456789a;	ok	af2cf429873ad5a1
sugar_max	12	14	RoundedEdges=1,100,ff804020;	ok	cd40cefe9f594eda
szelesseg_fele_korlat	11	15	RoundedEdges=1,100,ff804020;	ok	c5c3d0b30882089f
magassag_fele_korlat	15	11	RoundedEdges=1,100,ff804020;	ok	2329e924122d3f00
negativ_sugar_lathato_szin	1001	1001	RoundedEdges=1,-40,ff123456;	ok	67e9ee8cc2e52d5a
felso_vagas	14	10	RoundedEdges=1,160,abcdef;	ok	f261876bad7a2d46
nan_tartalek_40x40	40	40	RoundedEdges=1,nan,ff804020;	ok	b0abb6e810106c54
inf_tartalek_40x40	40	40	RoundedEdges=1,inf,01234567;	ok	f8e460198fbfd582
szokozos_sugar	64	48	RoundedEdges=1, 30 ,ff123456;	ok	8bc9a36b980d7bf4
szokozos_szin	64	48	RoundedEdges=1,30, ff123456 ;	ok	8bc9a36b980d7bf4
ures_sugar	13	9	RoundedEdges=1,,ff00ff00;	RoundedEdges	02ddffac5b068e22
hibas_sugar	13	9	RoundedEdges=1,nem-szam,ff00ff00;	RoundedEdges	02ddffac5b068e22
ures_szin	13	9	RoundedEdges=1,50,;	RoundedEdges	02ddffac5b068e22
hibas_szin	13	9	RoundedEdges=1,50,not-hex;	RoundedEdges	02ddffac5b068e22
nagybetus_szin	64	48	RoundedEdges=1,50,ABCDEF;	ok	20dd54e61ef294ac
1x9	1	9	RoundedEdges=1,100,ff00ff00;	ok	e9bb18c2ce87115a
17x1	17	1	RoundedEdges=1,100,ff00ff00;	ok	86ac6188d966bc0a
2x2	2	2	RoundedEdges=1,100,ff00ff00;	ok	d142504df634c6f5
nagy_1001x1001	1001	1001	RoundedEdges=1,100,12345678;	ok	6653bfb12510a09a
"#;

    fn tesztkep(szelesseg: u32, magassag: u32) -> image::RgbImage {
        image::RgbImage::from_fn(szelesseg, magassag, |x, y| {
            let x = u64::from(x);
            let y = u64::from(y);
            image::Rgb([
                ((x * 37 + y * 19 + 13) % 256) as u8,
                ((x * 11 + y * 53 + 7) % 256) as u8,
                ((x * 71 + y * 29 + 3) % 256) as u8,
            ])
        })
    }

    fn szam<T: std::str::FromStr + Default>(szoveg: &str, mezo: &str) -> T {
        let eredmeny = szoveg.parse();
        assert!(eredmeny.is_ok(), "hibás {mezo}: {szoveg:?}");
        eredmeny.unwrap_or_default()
    }

    fn fnv64(adatok: &[u8]) -> String {
        let mut ertek = 0xcbf29ce484222325_u64;
        for bajt in adatok {
            ertek = (ertek ^ u64::from(*bajt)).wrapping_mul(0x100000001b3);
        }
        format!("{ertek:016x}")
    }

    #[test]
    fn teljes_lanc_meresi_tablaja_allapotot_es_teljes_kepet_ellenoriz() {
        let mut sorok = 0;
        for sor in MERESI_TABLA.lines() {
            let mezok: Vec<_> = sor.split('\t').collect();
            assert_eq!(mezok.len(), 6, "hibás táblasor: {sor}");
            let nev = mezok[0];
            let szelesseg = szam::<u32>(mezok[1], "szélesség");
            let magassag = szam::<u32>(mezok[2], "magasság");
            let lanc = mezok[3];
            let picasapy_allapot = mezok[4];
            let vart = mezok[5];
            let bemenet = tesztkep(szelesseg, magassag);
            let szigoru = crate::alkalmaz_szigoruan(lanc, &bemenet);
            assert!(
                picasapy_allapot == "ok" || picasapy_allapot == super::LANC_NEV,
                "{nev}: ismeretlen PicasaPy-állapot: {picasapy_allapot}"
            );
            let kapott = if picasapy_allapot == "ok" {
                assert!(
                    szigoru.is_ok(),
                    "{nev}: a PicasaPy lefuttatta, a szigorú lánc hibát adott: {szigoru:?}"
                );
                szigoru.unwrap_or_else(|_| bemenet.clone())
            } else {
                assert!(
                    szigoru.is_err(),
                    "{nev}: a PicasaPy kihagyta az effektet, de a szigorú lánc nem jelzett hibát"
                );
                crate::alkalmaz(lanc, &bemenet).unwrap_or_else(|_| bemenet.clone())
            };
            assert_eq!(kapott.dimensions(), bemenet.dimensions(), "{nev}: méret");
            assert_eq!(
                fnv64(kapott.as_raw()),
                vart,
                "{nev}: teljes képkimenet, PicasaPy-lánc állapota: {picasapy_allapot}"
            );
            sorok += 1;
        }
        assert_eq!(sorok, 26, "a mérési táblának minden sort tartalmaznia kell");
    }

    #[test]
    fn hibas_parameterek_es_szin_hibat_adnak_a_feldolgozoban() {
        let kep = tesztkep(13, 9);
        for parameter in ["", "nem-szam"] {
            let parameterek = [parameter.to_owned(), "ff00ff00".to_owned()];
            assert!(matches!(
                alkalmaz(&kep, &parameterek),
                Err(crate::Hiba::HibasParameter { effekt, .. }) if effekt == super::NEV
            ), "sugár: {parameter:?}");
        }
        for szin in ["", "not-hex"] {
            let parameterek = ["50".to_owned(), szin.to_owned()];
            assert!(matches!(
                alkalmaz(&kep, &parameterek),
                Err(crate::Hiba::HibasParameter { effekt, .. }) if effekt == super::NEV
            ), "szín: {szin:?}");
        }
    }

    #[test]
    fn rovid_es_hosszu_ervenyes_szint_elfogadja() {
        let kep = tesztkep(64, 48);
        for (szin, vart) in [
            ("f", "b91cf64fca870280"),
            ("123456789a", "af2cf429873ad5a1"),
        ] {
            let eredmeny = alkalmaz(&kep, &["50".to_owned(), szin.to_owned()]);
            assert!(eredmeny.is_ok(), "a színt el kellett fogadni: {szin}");
            let kapott = eredmeny.unwrap_or_else(|_| kep.clone());
            assert_eq!(fnv64(kapott.as_raw()), vart, "szín: {szin}");
        }
    }

    #[test]
    fn hianyzo_parameterek_a_kerekites_es_a_feher_szin_alaperteket_hasznaljak() {
        let kep = tesztkep(64, 48);
        let alapertelmezett = crate::alkalmaz_szigoruan("RoundedEdges=1;", &kep);
        let megadott = crate::alkalmaz_szigoruan("RoundedEdges=1,20,ffffffff;", &kep);
        assert!(alapertelmezett.is_ok(), "a PicasaPy alapértelmezése érvényes");
        assert!(megadott.is_ok(), "a megadott PicasaPy-paraméterek érvényesek");
        let alapertelmezett = alapertelmezett.unwrap_or_else(|_| kep.clone());
        let megadott = megadott.unwrap_or_else(|_| kep.clone());
        assert_eq!(alapertelmezett, megadott);
        assert_eq!(fnv64(alapertelmezett.as_raw()), "a0b5bc8b7d4a909d");
    }

    #[test]
    fn hianyos_lanclepesnel_elvagja_a_hatra_levo_effekteket() {
        let kep = tesztkep(13, 9);
        let eredmeny = crate::alkalmaz("RoundedEdges=1,30;Invert=1;", &kep);
        assert!(eredmeny.is_ok(), "a csonkolt lánc hibát adott");
        let kapott = eredmeny.unwrap_or_else(|_| kep.clone());
        assert_eq!(kapott, kep);
    }

    #[test]
    fn ures_kepek_es_egypixeles_kep_nem_panikolnak() {
        for (szelesseg, magassag) in [(0, 0), (0, 5), (5, 0), (1, 1)] {
            let kep = image::RgbImage::new(szelesseg, magassag);
            let eredmeny = alkalmaz(&kep, &[]);
            assert!(eredmeny.is_ok(), "az üres bemenet hibát adott");
            let kapott = eredmeny.unwrap_or_else(|_| kep.clone());
            assert_eq!(kapott, kep);
        }
    }
}
