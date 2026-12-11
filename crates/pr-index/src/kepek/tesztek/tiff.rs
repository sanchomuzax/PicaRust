//! A TIFF-olvasás összevetése a futtatott PicasaPy mérésével (#430).
//!
//! A mintákat és az elvárt értékeket a `tests/tiff_picasapy_olvasas_meres.py` állítja elő.

use super::super::{fajl_metaadat, olvas_metaadat_elotagot, FajlMetaadat};
use super::{hex_bajtok, uj_fajlnev, Szamlalo};
use std::fs::{self, File};
use std::io::Cursor;

const MERES: &str = include_str!("../../../tests/data/tiff_picasapy_olvasas_meres.tsv");
const MINTAK_SZAMA: usize = 28;

/// A mérési táblázat egy sora.
struct Minta<'a> {
    nev: &'a str,
    bajtok: Vec<u8>,
    fajl_meret: u64,
    olvasott: u64,
    /// szélesség, magasság, tájolás, dátum, felirat, szélességi és hosszúsági fok
    vart: Vec<&'a str>,
}

fn minta(sor: &str) -> Result<Minta<'_>, String> {
    let mezok: Vec<&str> = sor.split('\t').collect();
    let [nev, hex, fajl_meret, olvasott, vart @ ..] = mezok.as_slice() else {
        return Err(format!("rövid mérési sor: {sor}"));
    };
    Ok(Minta {
        nev,
        bajtok: hex_bajtok(hex)?,
        fajl_meret: fajl_meret
            .parse()
            .map_err(|hiba| format!("{nev}: {hiba}"))?,
        olvasott: olvasott.parse().map_err(|hiba| format!("{nev}: {hiba}"))?,
        vart: vart.to_vec(),
    })
}

/// A PicaRust eredménye a mérési táblázat oszlopainak alakjában.
fn kapott_mezok(metaadat: &FajlMetaadat) -> Vec<String> {
    let egesz = |ertek: Option<i64>| ertek.map(|e| e.to_string()).unwrap_or_default();
    // A mért fokok egy tizedesre pontosak, a Python is így írja ki őket.
    let fok = |ertek: Option<f64>| ertek.map(|e| format!("{e:.1}")).unwrap_or_default();
    vec![
        egesz(metaadat.width),
        egesz(metaadat.height),
        metaadat.orientation.to_string(),
        metaadat.taken_at.clone().unwrap_or_default(),
        metaadat.caption_iptc.clone().unwrap_or_default(),
        fok(metaadat.exif_lat),
        fok(metaadat.exif_lon),
    ]
}

fn elteresek(minta: &Minta<'_>) -> Result<Vec<String>, String> {
    let fajl = uj_fajlnev("tif")?;
    fs::write(&fajl.0, &minta.bajtok).map_err(|hiba| hiba.to_string())?;
    File::options()
        .write(true)
        .open(&fajl.0)
        .and_then(|nyitott| nyitott.set_len(minta.fajl_meret))
        .map_err(|hiba| hiba.to_string())?;
    let mut olvaso = Szamlalo {
        belso: File::open(&fajl.0).map_err(|hiba| hiba.to_string())?,
        olvasott: 0,
    };
    olvas_metaadat_elotagot(&mut olvaso).map_err(|hiba| hiba.to_string())?;

    let mut hibak = Vec::new();
    if olvaso.olvasott > minta.olvasott {
        hibak.push(format!(
            "{}: {} bájtot olvasott, a PicasaPy {} bájtot",
            minta.nev, olvaso.olvasott, minta.olvasott
        ));
    }
    let kapott = kapott_mezok(&fajl_metaadat(&fajl.0, "photo"));
    if kapott != minta.vart {
        hibak.push(format!(
            "{}: kapott {kapott:?}, a PicasaPy {:?}",
            minta.nev, minta.vart
        ));
    }
    Ok(hibak)
}

#[test]
fn tiff_mintakon_a_mezok_es_az_olvasott_mennyiseg_a_picasapy_meres_szerinti() -> Result<(), String>
{
    let mintak = MERES
        .lines()
        .skip(1)
        .map(minta)
        .collect::<Result<Vec<_>, _>>()?;
    assert_eq!(mintak.len(), MINTAK_SZAMA, "hiányos a mérési táblázat");

    let mut hibak = Vec::new();
    for egy in &mintak {
        hibak.extend(elteresek(egy)?);
    }

    assert!(
        hibak.is_empty(),
        "eltérés a PicasaPy-tól:\n{}",
        hibak.join("\n")
    );
    Ok(())
}

#[test]
fn az_index_a_picasapy_altal_olvasott_tiff_iptc_adatot_is_megorizi() -> Result<(), String> {
    // A PicasaPy Pillow-olvasója ezen a TIFF-en "TIFF" feliratot és "tag" kulcsszót adott.
    let fajl = uj_fajlnev("tif")?;
    let bajtok = hex_bajtok(
        "49492a00080000000b000001040001000000030000000101040001000000020000000201030003000000920000000301030001000000010000000601030001000000020000001101040001000000aa0000001501030001000000030000001601040001000000020000001701040001000000120000001c0103000100000001000000bb8307001100000098000000000000000800080008001c02780004544946461c0219000374616700000000000000000000000000000000000000",
    )?;
    fs::write(&fajl.0, bajtok).map_err(|hiba| hiba.to_string())?;

    let metaadat = fajl_metaadat(&fajl.0, "photo");

    assert_eq!(metaadat.caption_iptc.as_deref(), Some("TIFF"));
    assert_eq!(metaadat.keywords_iptc.as_deref(), Some("[\"tag\"]"));
    assert_eq!((metaadat.width, metaadat.height), (Some(3), Some(2)));
    Ok(())
}

#[test]
fn tiff_olvaso_nem_jar_be_subifd_t_vagy_kovetkezo_oldalt() -> Result<(), String> {
    let mut bajtok = vec![0; 512];
    bajtok[0..8].copy_from_slice(b"II*\0\x08\0\0\0");
    bajtok[8..10].copy_from_slice(&2_u16.to_le_bytes());
    // SubIFD-mutató a 200. bájtra, majd egy szélesség mező.
    bajtok[10..22].copy_from_slice(&[0x4a, 0x01, 4, 0, 1, 0, 0, 0, 0xc8, 0, 0, 0]);
    bajtok[22..34].copy_from_slice(&[0x00, 0x01, 3, 0, 1, 0, 0, 0, 3, 0, 0, 0]);
    // Második oldal a 300. bájton.
    bajtok[34..38].copy_from_slice(&300_u32.to_le_bytes());
    bajtok[200..202].copy_from_slice(&1_u16.to_le_bytes());
    bajtok[300..302].copy_from_slice(&1_u16.to_le_bytes());
    let mut olvaso = Szamlalo {
        belso: Cursor::new(bajtok),
        olvasott: 0,
    };

    olvas_metaadat_elotagot(&mut olvaso).map_err(|hiba| hiba.to_string())?;

    assert_eq!(
        olvaso.olvasott, 34,
        "csak fejléc, IFD0-szám és IFD0-tábla olvasható"
    );
    Ok(())
}
