//! A vágásos lánc elvárásai a PicasaPy futtatásából (#549).
//!
//! Minden sor a PicasaPy `normalize_crop_ops` + `apply_filters` (a keretnél `elonezeti_arany`)
//! kimenete a 40x30-as mintaképen: `eset|lánc|crop= vagy -|arány|méret|FNV-1a`.

use image::{Rgb, RgbImage};

use super::{alkalmaz_vagassal, tenyleges_lepesek, tenyleges_lepesek_kihagyva, vorosszem_helyzet};

const PICASAPY_ELVARASOK: &str = r#"
csak_vagas|crop64=1,40004000c000ffff;|rect64(40004000c000ffff)|1.0|20x22|a428ac1fe9f1b665
kulcs_nelkul|crop64=1,40004000c000ffff;|-|1.0|40x30|5c69719ada03356d
kulcs_felulirja|crop64=1,0000000080008000;|rect64(40004000c000ffff)|1.0|20x22|a428ac1fe9f1b665
hibas_kulcs|crop64=1,40004000c000ffff;|rect64(zz)|1.0|20x22|a428ac1fe9f1b665
kulcs_crop64_nelkul|Invert=1;|rect64(40004000c000ffff)|1.0|40x30|028dfcdf4bf37c05
csak_az_utolso|crop64=1,0000000080008000;Invert=1;crop64=1,0000000080008000;|rect64(40004000c000ffff)|1.0|20x22|b6d83c70656281e1
effektek_kozott|bw=1;crop64=1,40004000c000ffff;Invert=1;|rect64(40004000c000ffff)|1.0|20x22|9dc41ce9ea58d738
dontes_vagas|tilt=1,0.500000,0.000000;crop64=1,40004000c000ffff;|rect64(40004000c000ffff)|1.0|20x22|b76326c6eb981241
dontes_bw_vagas|tilt=1,0.500000,0.000000;bw=1;crop64=1,40004000c000ffff;|rect64(40004000c000ffff)|1.0|25x22|2022dfae2c1a0b27
vagas_dontes|crop64=1,40004000c000ffff;tilt=1,0.500000,0.000000;|rect64(40004000c000ffff)|1.0|20x22|b76326c6eb981241
keret_vagas|Border=1,4.000000,2.000000,0.000000,00ff0000,0000ff00,0.000000;crop64=1,40004000c000ffff;|rect64(40004000c000ffff)|1.0|20x22|a428ac1fe9f1b665
paszpartu_vagas|MuseumMatte=1,3.000000,2.000000,001a0e03,00f0eae4;crop64=1,40004000c000ffff;|rect64(40004000c000ffff)|1.0|20x23|2ad9f93acae4ed59
arnyek_vagas|DropShadow=1,4.000000,90.000000,3.000000,00000000,00ffffff,0.500000;crop64=1,40004000c000ffff;|rect64(40004000c000ffff)|1.0|20x23|94b5569b2015312d
cinema_vagas|Cinemascope=1;crop64=1,40004000c000ffff;|rect64(40004000c000ffff)|1.0|20x22|0ed580728ebfb68b
polaroid_vagas|Polaroid=1,10.000000,00ffffff;crop64=1,40004000c000ffff;|rect64(40004000c000ffff)|1.0|16x26|97ead70687e576e8
keret_dontes_vagas|Border=1,4.000000,2.000000,0.000000,00ff0000,0000ff00,0.000000;tilt=1,0.500000,0.000000;crop64=1,40004000c000ffff;|rect64(40004000c000ffff)|1.0|25x23|35a5507351ec16e0
ket_dontes_vagas|tilt=1,0.500000,0.000000;tilt=1,-0.300000,0.000000;crop64=1,40004000c000ffff;|rect64(40004000c000ffff)|1.0|20x22|90b17905c0385f68
keret_felaron|Border=1,11.000000,7.000000,0.000000,00ff0000,0000ff00,0.000000;|-|0.5|56x46|eb866be5814f156b
keret_alap_felaron|Border=1;|-|0.3|54x44|6b86cf91a2a532f5
paszpartu_felaron|MuseumMatte=1;|-|0.2|66x56|5124c0c5de3a0d6a
ures_kivagas|bw=1;crop64=1,8000000080008000;|rect64(8000000080008000)|1.0|40x30|da8584da5b423cbe
"#;

fn mintakep() -> RgbImage {
    RgbImage::from_fn(40, 30, |x, y| {
        Rgb([
            ((67 * x + 29 * y + 11) % 256) as u8,
            ((17 * x + 83 * y + 37) % 256) as u8,
            ((113 * x + 41 * y + 73) % 256) as u8,
        ])
    })
}

fn fnv(kep: &RgbImage) -> String {
    let ertek = kep
        .as_raw()
        .iter()
        .fold(0xcbf2_9ce4_8422_2325_u64, |h, &bajt| {
            (h ^ u64::from(bajt)).wrapping_mul(0x0100_0000_01b3)
        });
    format!("{ertek:016x}")
}

#[test]
fn a_vagasos_lanc_a_picasapyval_keppontra_egyezik() -> Result<(), String> {
    let bemenet = mintakep();
    assert_eq!(fnv(&bemenet), "5c69719ada03356d", "a mintakép eltér");
    let mut hibak = Vec::new();
    for sor in PICASAPY_ELVARASOK.lines().filter(|sor| !sor.is_empty()) {
        let [eset, lanc, crop, arany, meret, vart] =
            <[&str; 6]>::try_from(sor.split('|').collect::<Vec<_>>())
                .map_err(|_| format!("hibás sor: {sor}"))?;
        let crop = (crop != "-").then_some(crop);
        let arany: f64 = arany.parse().map_err(|h| format!("{eset}: {h}"))?;
        let ki = alkalmaz_vagassal(&tenyleges_lepesek(lanc, crop), &bemenet, arany);
        let kapott = (format!("{}x{}", ki.width(), ki.height()), fnv(&ki));
        if kapott != (meret.to_owned(), vart.to_owned()) {
            hibak.push(format!("{eset}: {kapott:?}, várt: {meret} {vart}"));
        }
    }
    assert!(hibak.is_empty(), "{}", hibak.join("\n"));
    Ok(())
}

#[test]
fn a_serult_lanc_az_ep_elotagig_fut_le() {
    let bemenet = mintakep();
    assert!(tenyleges_lepesek("NincsIlyen=1;bw=1;", None).is_empty());
    assert!(tenyleges_lepesek("teljesen hibás", None).is_empty());
    assert_eq!(
        alkalmaz_vagassal(&tenyleges_lepesek("NincsIlyen=1;", None), &bemenet, 1.0),
        bemenet
    );
    assert_eq!(
        tenyleges_lepesek("Invert=1;NincsIlyen=1;bw=1;", None).len(),
        1
    );
    // ismert effekt hibás paraméterrel: a lépés kimarad, a kép megmarad
    assert_eq!(
        alkalmaz_vagassal(&tenyleges_lepesek("tilt=1,x,0;", None), &bemenet, 1.0),
        bemenet
    );
    // értelmezhetetlen vágás a láncban, crop= nélküli ini-olvasás szerint
    assert_eq!(
        alkalmaz_vagassal(
            &tenyleges_lepesek("crop64=1,zz;", Some("zz")),
            &bemenet,
            1.0
        ),
        bemenet
    );
}

#[test]
fn a_vagas_utani_retusfolt_az_eredeti_koordinatakra_javit() {
    // A jobb félre vágott képen a folt célja eredetileg a (30, 10) pont, a
    // vágás után ez a (10, 10) képpont; a forrás a tiszta (36, 10) környéke.
    let mut kep = RgbImage::from_pixel(40, 20, Rgb([190, 190, 190]));
    for y in 8..13 {
        for x in 28..33 {
            kep.put_pixel(x, y, Rgb([0, 0, 0]));
        }
    }
    let mezo = |ertek: f64| (ertek * 65536.0).round() as u32;
    let folt: String = [
        mezo(30.0 / 40.0),
        mezo(10.0 / 20.0),
        mezo(36.0 / 40.0),
        mezo(10.0 / 20.0),
        mezo(8.0 / 20.0),
    ]
    .iter()
    .map(|ertek| format!("{ertek:04x}"))
    .collect();
    let lanc = format!("crop64=1,80000000ffffffff;retouch=2,{folt};");
    let ki = alkalmaz_vagassal(
        &tenyleges_lepesek(&lanc, Some("rect64(80000000ffffffff)")),
        &kep,
        1.0,
    );
    assert_eq!(ki.dimensions(), (20, 20));
    // Ugyanez a folt vágás nélkül a futó PicasaPyban 138-at ad a célponton
    // (render/chain.py, apply_filters); a vágott képen is ennek kell kijönnie.
    assert!(
        ki.get_pixel(10, 10).0[0].abs_diff(138) <= 2,
        "a vágott képen is a folt helye javul: {:?}",
        ki.get_pixel(10, 10)
    );
}

#[test]
fn a_vagas_nelkuli_ures_lanc_a_bemenetet_adja() {
    let bemenet = mintakep();
    assert!(tenyleges_lepesek("", None).is_empty());
    assert!(tenyleges_lepesek("crop64=1,40004000c000ffff;", None).is_empty());
    assert_eq!(alkalmaz_vagassal(&[], &bemenet, 1.0), bemenet);
}

#[test]
fn a_vorosszem_felismeres_a_redeye_elotti_lancon_fut() {
    let bemenet = mintakep();
    let crop = Some("rect64(40004000c000ffff)");
    // vágás a redeye előtt: a felismerési kép már vágott
    let helyzet = vorosszem_helyzet(
        &tenyleges_lepesek("crop64=1,40004000c000ffff;redeye=1;", crop),
        &bemenet,
        1.0,
    );
    assert_eq!(helyzet.felismeresi_meret, (20, 22));
    assert_eq!(helyzet.megjelenesi_meret, (20, 22));
    assert_eq!(helyzet.szem_megjelenes, [1.0, 0.0, 0.0, 0.0, 1.0, 0.0]);
    // vágás a redeye után: felismerés a teljes képen, keret eltolva
    let helyzet = vorosszem_helyzet(
        &tenyleges_lepesek("redeye=1;crop64=1,40004000c000ffff;", crop),
        &bemenet,
        1.0,
    );
    assert_eq!(helyzet.felismeresi_meret, (40, 30));
    assert_eq!(helyzet.megjelenesi_meret, (20, 22));
    assert_eq!(helyzet.szem_megjelenes, [1.0, 0.0, -10.0, 0.0, 1.0, -8.0]);
    // mentett redeye nélkül az új réteg a végére kerül: teljes lánc
    let helyzet = vorosszem_helyzet(
        &tenyleges_lepesek("crop64=1,40004000c000ffff;", crop),
        &bemenet,
        1.0,
    );
    assert_eq!(helyzet.felismeresi_meret, (20, 22));
    assert_eq!(helyzet.megjelenesi_meret, (20, 22));
}

#[test]
fn a_vorosszem_keret_a_dontes_es_keret_utan_vetitodik() {
    let bemenet = mintakep();
    // kiegyenesítés a redeye után: a keret forgatva vetítődik
    let helyzet = vorosszem_helyzet(
        &tenyleges_lepesek("redeye=1;tilt=1,0.500000,0.000000;", None),
        &bemenet,
        1.0,
    );
    assert_eq!(helyzet.felismeresi_meret, (40, 30));
    assert_eq!(helyzet.megjelenesi_meret, (40, 30));
    assert_ne!(helyzet.szem_megjelenes, [1.0, 0.0, 0.0, 0.0, 1.0, 0.0]);
    // keret a redeye után: eltolás és nagyobb megjelenítési méret
    let helyzet = vorosszem_helyzet(
        &tenyleges_lepesek(
            "redeye=1;Border=1,4.000000,2.000000,0.000000,00ff0000,0000ff00,0.000000;",
            None,
        ),
        &bemenet,
        1.0,
    );
    assert_eq!(helyzet.megjelenesi_meret, (52, 42));
    assert_eq!(helyzet.szem_megjelenes, [1.0, 0.0, 6.0, 0.0, 1.0, 6.0]);
}

#[test]
fn a_szemcsefolyam_tovabbviszi_a_szamlalot_a_kepek_kozott() {
    use super::alkalmaz_vagassal_folyamban;
    let bemenet = mintakep();
    let egy_grain = tenyleges_lepesek("grain=1;", None);
    let ket_grain = tenyleges_lepesek("grain=1;grain2=1;", None);

    let mut szemcsek = 0;
    let elso = alkalmaz_vagassal_folyamban(&egy_grain, &bemenet, 1.0, &mut szemcsek);
    assert_eq!(szemcsek, 1);
    let masodik = alkalmaz_vagassal_folyamban(&egy_grain, &bemenet, 1.0, &mut szemcsek);
    assert_eq!(szemcsek, 2);
    assert_ne!(elso, masodik);

    // a második kép közös folyamban ugyanazt a magot kapja, mint egy láncban a második szemcse
    let masodik_egy_lancban = alkalmaz_vagassal(&ket_grain, &bemenet, 1.0);
    let mut sorszam = 1;
    let masodik_folyamban = alkalmaz_vagassal_folyamban(&egy_grain, &elso, 1.0, &mut sorszam);
    assert_eq!(masodik_folyamban, masodik_egy_lancban);
}

#[test]
fn tdd862_a_vagas_jelzese_csak_levagott_kepresznel_igaz() {
    use super::alkalmaz_vagassal_folyamban_jelzessel;
    let teljes = Some("rect64(00000000ffffffff)");
    for (lanc, crop, meret, vart) in [
        ("Polaroid=1,5,00ffffff;", None, (40, 30), true),
        ("Polaroid=1,5,00ffffff;", None, (30, 30), false),
        ("Cinemascope=1;", None, (40, 30), true),
        ("Cinemascope=1,0;", None, (40, 30), false),
        ("Cinemascope=1;", None, (40, 20), false),
        ("crop64=1,00000000ffffffff;", teljes, (40, 30), false),
        ("Border=1,4,2,0,00ff0000,0000ff00,0;", None, (40, 30), false),
    ] {
        let bemenet = image::imageops::crop_imm(&mintakep(), 0, 0, meret.0, meret.1).to_image();
        let lepesek = tenyleges_lepesek(lanc, crop);
        let (_, vagott) = alkalmaz_vagassal_folyamban_jelzessel(&lepesek, &bemenet, 1.0, &mut 0);
        assert_eq!(vagott, vart, "{lanc} {meret:?}");
    }
}

#[test]
fn az_ismeretlen_utani_effekt_mentesnel_lefut() {
    let bemenet = mintakep();
    assert_eq!(
        alkalmaz_vagassal(
            &tenyleges_lepesek_kihagyva("valami=1;bw=1;", None),
            &bemenet,
            1.0
        ),
        alkalmaz_vagassal(&tenyleges_lepesek("bw=1;", None), &bemenet, 1.0)
    );
    assert_eq!(
        alkalmaz_vagassal(
            &tenyleges_lepesek_kihagyva("Sepia=1;bw=1;", None),
            &bemenet,
            1.0
        ),
        alkalmaz_vagassal(&tenyleges_lepesek("bw=1;", None), &bemenet, 1.0)
    );
    assert_eq!(
        alkalmaz_vagassal(
            &tenyleges_lepesek_kihagyva(
                "valami=1;bw=1;crop64=1,40004000c000ffff;",
                Some("rect64(40004000c000ffff)")
            ),
            &bemenet,
            1.0
        ),
        alkalmaz_vagassal(
            &tenyleges_lepesek(
                "bw=1;crop64=1,40004000c000ffff;",
                Some("rect64(40004000c000ffff)")
            ),
            &bemenet,
            1.0
        )
    );
}

#[test]
fn a_keret_elonezeti_vastagsaga_float32_arannyal_csonkitodik() {
    // A várt vastagság a futtatott PicasaPy elonezeti_arany esetében:
    // a vastagság előbb csonkul, majd a float32 aránnyal szorozva és
    // újra csonkul, ezért 10 és 0,7 arány mellett 6, nem 7.
    let kep = RgbImage::from_pixel(5, 4, Rgb([0, 0, 0]));
    for (vastagsag, arany, vart) in [
        (10.0, 0.7, 6),
        (20.0, 0.7, 13),
        (20.0, 0.9, 17),
        (3.9, 0.9, 2),
    ] {
        for (kulso, belso) in [(vastagsag, 0.0), (0.0, vastagsag)] {
            let lanc = format!("Border=1,{kulso},{belso},0,000000,ffffff,0;");
            let kimenet = alkalmaz_vagassal(&tenyleges_lepesek(&lanc, None), &kep, arany);
            assert_eq!(
                kimenet.dimensions(),
                (5 + 2 * vart, 4 + 2 * vart),
                "vastagság: {vastagsag}, arány: {arany}, külső: {kulso}"
            );
        }
    }
}
