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
