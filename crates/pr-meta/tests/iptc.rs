use pr_meta::iptc::IptcAdatok;

struct IptcMeres {
    nev: &'static str,
    hex: &'static str,
    caption: Option<&'static str>,
    keywords: &'static [&'static str],
    artist: Option<&'static str>,
    copyright: Option<&'static str>,
    picasapy_hiba: Option<&'static str>,
}

#[path = "fixtures/iptc_fixtures.rs"]
mod iptc_fixtures;

const IPTC_245_KOTELEZO_MINTAK: &[&str] = &[
    "245_jfif_dpi_hibas_exif",
    "245_jfif_unit0_hibas_exif",
    "245_jfif_dpi_nem_tiff_8_bajtos_exif",
    "245_jfif_ures_exif_6_bajt",
    "245_jfif_ismetelt_exif_prefix_12_bajt",
    "245_jfif_rovid_hibas_exif",
    "245_exif_tiff_forditott_magia_ii",
    "245_exif_tiff_forditott_magia_mm",
    "245_exif_tiff_mm_hibas_magia_2b",
    "245_exif_tiff_ii_hibas_magia_00_2b",
    "245_jpeg_tobb_sof_elso_nagy_masodik_ervenyes",
    "245_jpeg_sof_egybajtos_hossz",
    "245_jpeg_sos_egybajtos_hossz",
    "245_jpeg_dqt_csonka_tabla",
    "245_iptc_810_tulhosszu_hossz",
    "245_iptc_csonka_kiterjesztett_hossz",
    "245_photoshop_hibas_verzio_8bim",
    "245_exif_hatos_bajtos_elotag",
    "245_jpeg_nem_sof_c4_jelolo",
    "245_jpeg_nem_sof_cc_jelolo",
    "245_photoshop_03ed_13_bajtos",
    "245_photoshop_03ed_14_bajtos",
    "245_iptc_810_a_blokk_elejen",
    "245_iptc_9es_csoport_utana_felirat",
    "245_jpeg_sof_negy_reteg",
    "245_jpeg_sof_keppont_hatar_27305",
    "245_jpeg_sof_keppont_hatar_27306",
    "245_iptc_kiterjesztett_hossz_nemnulla_otodik_bajt",
    "245_jpeg_utolso_app13_0404",
    "245_jpeg_ff00_sof_elott",
    "245_jpeg_ff00_utan_szemet",
    "jpeg_szemet_soi_utan",
    "245_jpeg_fajlvegi_ff",
    "245_exif_ifd_bejegyzes_a_puffer_vegen",
    "245_photoshop_30_8bim_iptc",
    "245_iptc_ures_kulcsszo",
    "245_iptc_kulcsszo_csonka_ures",
    "245_exif_bigtiff_ii_klasszikus_ifd",
    "245_jfif_unit2_hibas_exif",
    "245_jfif_unit3_hibas_exif",
    "245_exif_ervenyes_magia_4_bajt",
    "245_exif_ervenyes_magia_7_bajt",
    "245_jfif_dpi_ii_magia_8_bajt",
    "245_iptc_csonka_hossz_82_egy_szamjegy",
    "245_iptc_csonka_hossz_84_harom_szamjegy",
    "245_iptc_csonka_hossz_84_also_bajt_nemnulla",
    "245_iptc_csonka_hossz_82_nulla_ertek",
    "245_iptc_csonka_hossz_84_nulla_ertek",
    "245_iptc_csonka_hossz_82_szamjegy_nelkul",
    "245_iptc_csonka_hossz_korabbi_felirat_utan",
    "245_jfif_app0_4_bajt",
    "245_jfif_app0_5_bajt",
    "245_jfif_app0_6_bajt",
    "245_jfif_app0_7_bajt",
    "245_jfif_app0_8_bajt",
    "245_adobe_app14_5_bajt",
    "245_adobe_app14_6_bajt",
    "245_adobe_app14_7_bajt",
    "245_adobe_app14_8_bajt",
    "245_jfif_app0_5_bajt_sof_utan",
    "245_jfif_elotag_app1_ben",
    "245_adobe_elotag_app13_ban",
    "245_icc_nul_nelkul_11_bajt",
    "245_icc_12_bajt_sof_elott",
    "245_icc_13_bajt_sof_elott",
    "245_icc_14_bajt_sof_elott",
    "245_icc_13_bajt_sof_utan",
    "245_icc_hosszu_rendezve_elol",
    "245_icc_rovid_13_rendezve_elol",
    "245_icc_rovid_12_rendezve_elol",
    "245_icc_masodik_sof_elott_rovid",
    "245_icc_elotag_app3_ban",
];

/// Érvényes mágiájú, de 8 bájtnál rövidebb TIFF-fej JFIF dpi mellett: a PicasaPy
/// olvasója itt kivétellel áll meg, vagyis nem ad egyetlen mezőt sem.
const IPTC_245_ROVID_TIFF_FEJ_KIVETELEK: &[&str] = &[
    "kivetel_245_jfif_dpi_ii_magia_4_bajt",
    "kivetel_245_jfif_dpi_ii_magia_7_bajt",
    "kivetel_245_jfif_dpi_mm_magia_4_bajt",
];

fn hex_bajtok(hex: &str) -> Result<Vec<u8>, &'static str> {
    if !hex.len().is_multiple_of(2) {
        return Err("páros számú hex számjegy szükséges");
    }
    let (parok, _) = hex.as_bytes().as_chunks::<2>();
    parok
        .iter()
        .map(|par| {
            let szamjegy = |bajt: u8| match bajt {
                b'0'..=b'9' => Some(bajt - b'0'),
                b'a'..=b'f' => Some(bajt - b'a' + 10),
                b'A'..=b'F' => Some(bajt - b'A' + 10),
                _ => None,
            };
            szamjegy(par[0])
                .zip(szamjegy(par[1]))
                .map(|(magas, alacsony)| (magas << 4) | alacsony)
        })
        .collect::<Option<Vec<_>>>()
        .ok_or("hibás hex")
}

fn meres_felolvas(minta: &IptcMeres) -> Result<IptcAdatok, String> {
    let bajtok = hex_bajtok(minta.hex).map_err(str::to_owned)?;
    Ok(pr_meta::iptc::olvas(&bajtok))
}

fn vart(minta: &IptcMeres) -> IptcAdatok {
    IptcAdatok {
        felirat: minta.caption.map(String::from),
        kulcsszavak: minta
            .keywords
            .iter()
            .map(|ertek| String::from(*ertek))
            .collect(),
        szerzo: minta.artist.map(String::from),
        szerzoi_jog: minta.copyright.map(String::from),
    }
}

#[test]
fn teljes_iptc_meresi_tabla_egyezik_a_picasapy_kimenetevel() -> Result<(), String> {
    let mut elteresek = Vec::new();
    for minta in iptc_fixtures::IPTC_MERESEK {
        if minta.nev.starts_with("245_") {
            continue;
        }
        if minta.picasapy_hiba.is_some() {
            continue;
        }
        let kapott = meres_felolvas(minta)?;
        let elvart = vart(minta);
        if kapott != elvart {
            elteresek.push((minta.nev, kapott, elvart));
        }
    }
    assert!(elteresek.is_empty(), "{elteresek:#?}");
    Ok(())
}

#[test]
fn picasapy_245_regressziok_egyeznek() -> Result<(), String> {
    let hianyzo_mintak: Vec<_> = IPTC_245_KOTELEZO_MINTAK
        .iter()
        .filter(|nev| {
            !iptc_fixtures::IPTC_MERESEK
                .iter()
                .any(|minta| minta.nev == **nev)
        })
        .copied()
        .collect();
    assert!(
        hianyzo_mintak.is_empty(),
        "hiányzó mérési minták: {hianyzo_mintak:?}"
    );
    let mut elteresek = Vec::new();
    let mut meresek_szama = 0;
    for minta in iptc_fixtures::IPTC_MERESEK {
        if !minta.nev.starts_with("245_") && !IPTC_245_KOTELEZO_MINTAK.contains(&minta.nev) {
            continue;
        }
        if let Some(hiba) = minta.picasapy_hiba {
            return Err(format!(
                "{}: a PicasaPy-minta kivételt mért: {hiba}",
                minta.nev
            ));
        }
        meresek_szama += 1;
        let kapott = meres_felolvas(minta)?;
        let elvart = vart(minta);
        if kapott != elvart {
            elteresek.push((minta.nev, kapott, elvart));
        }
    }
    assert!(meresek_szama > 0, "nincsenek #245 mérési minták");
    assert!(elteresek.is_empty(), "{elteresek:#?}");
    Ok(())
}

fn struct_hibas_minta(nev: &str) -> Result<&'static IptcMeres, String> {
    let minta = iptc_fixtures::IPTC_MERESEK
        .iter()
        .find(|minta| minta.nev == nev)
        .ok_or_else(|| format!("hiányzó mérési minta: {nev}"))?;
    (minta.picasapy_hiba == Some("struct.error"))
        .then_some(minta)
        .ok_or_else(|| format!("{nev}: a PicasaPy-minta nem struct.error kivételt mért"))
}

#[test]
fn rovid_tiff_fejnel_jfif_dpi_mellett_ures_adatot_ad() -> Result<(), String> {
    for nev in IPTC_245_ROVID_TIFF_FEJ_KIVETELEK {
        let kapott = meres_felolvas(struct_hibas_minta(nev)?)?;
        assert_eq!(kapott, IptcAdatok::default(), "{nev}");
    }
    Ok(())
}

/// A PicasaPy itt is kivétellel áll meg. A teszt csak azt rögzíti, ami ebből
/// következik: BigTIFF-fejből szerző és szerzői jog semmiképp nem jöhet.
#[test]
fn bigtiff_fejnel_jfif_dpi_mellett_sincs_szerzo_es_szerzoi_jog() -> Result<(), String> {
    let minta = struct_hibas_minta("kivetel_245_jfif_dpi_bigtiff_ii")?;
    let kapott = meres_felolvas(minta)?;
    assert_eq!((kapott.szerzo, kapott.szerzoi_jog), (None, None));
    Ok(())
}

#[test]
fn hibas_hexa_bemenetnel_hangosan_hibazik() {
    assert!(hex_bajtok("0g").is_err());
    assert!(hex_bajtok("abc").is_err());
}

#[test]
fn nem_jpeg_bemenetnel_ures_adatot_ad() {
    assert_eq!(
        pr_meta::iptc::olvas(b"nem JPEG"),
        pr_meta::iptc::IptcAdatok::default()
    );
}

#[test]
fn picasapy_kiveteles_mintaknal_az_olvaso_nem_panikol() -> Result<(), String> {
    for minta in iptc_fixtures::IPTC_MERESEK {
        if minta.picasapy_hiba.is_none() {
            continue;
        }
        let bajtok = hex_bajtok(minta.hex).map_err(str::to_owned)?;
        let eredmeny = std::panic::catch_unwind(|| pr_meta::iptc::olvas(&bajtok));
        assert!(eredmeny.is_ok(), "{}: {:?}", minta.nev, minta.picasapy_hiba);
    }
    Ok(())
}
