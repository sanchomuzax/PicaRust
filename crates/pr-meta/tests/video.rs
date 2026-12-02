//! A PicasaPy atomolvasójával futtatva mért MP4 és MOV minták.

use pr_meta::video::{self, VideoMetadata};

struct Meres {
    nev: &'static str,
    kiterjesztes: Option<&'static str>,
    movie_format: Option<&'static str>,
    frame_rate: Option<f64>,
    duration_seconds: Option<f64>,
}

#[rustfmt::skip]
// A video_meres.py futtatott PicasaPy-kimenete.
const MERES: &[Meres] = &[
    Meres { nev: "mp4_single_video", kiterjesztes: Some(".mp4"), movie_format: Some("MP4"), frame_rate: Some(30.0), duration_seconds: Some(6.0) },
    Meres { nev: "mov_isom_brand", kiterjesztes: Some(".mov"), movie_format: Some("MOV"), frame_rate: Some(30.0), duration_seconds: Some(6.0) },
    Meres { nev: "mp4_qt_brand", kiterjesztes: Some(".mp4"), movie_format: Some("MP4"), frame_rate: Some(30.0), duration_seconds: Some(6.0) },
    Meres { nev: "mp4_uppercase_suffix", kiterjesztes: Some(".MP4"), movie_format: Some("MP4"), frame_rate: Some(30.0), duration_seconds: Some(6.0) },
    Meres { nev: "unknown_suffix", kiterjesztes: Some(".xyz"), movie_format: Some("XYZ"), frame_rate: Some(30.0), duration_seconds: Some(6.0) },
    Meres { nev: "no_suffix", kiterjesztes: None, movie_format: None, frame_rate: Some(30.0), duration_seconds: Some(6.0) },
    Meres { nev: "multiple_tracks_first_video", kiterjesztes: Some(".mp4"), movie_format: Some("MP4"), frame_rate: Some(24.0), duration_seconds: Some(6.0) },
    Meres { nev: "audio_only", kiterjesztes: Some(".mp4"), movie_format: Some("MP4"), frame_rate: None, duration_seconds: Some(7.0) },
    Meres { nev: "mvhd_mdhd_version_one", kiterjesztes: Some(".mov"), movie_format: Some("MOV"), frame_rate: Some(24.0), duration_seconds: Some(6.0) },
    Meres { nev: "mvhd_version_one_fallback", kiterjesztes: Some(".mov"), movie_format: Some("MOV"), frame_rate: None, duration_seconds: Some(1.234) },
    Meres { nev: "track_duration_without_mvhd", kiterjesztes: Some(".mp4"), movie_format: Some("MP4"), frame_rate: Some(30.0), duration_seconds: Some(6.0) },
    Meres { nev: "extended_moov_and_mdhd", kiterjesztes: Some(".mp4"), movie_format: Some("MP4"), frame_rate: Some(30.0), duration_seconds: Some(6.0) },
    Meres { nev: "moov_size_zero_to_eof", kiterjesztes: Some(".mov"), movie_format: Some("MOV"), frame_rate: Some(30.0), duration_seconds: Some(6.0) },
    Meres { nev: "missing_moov", kiterjesztes: Some(".mp4"), movie_format: Some("MP4"), frame_rate: None, duration_seconds: None },
    Meres { nev: "zero_media_timescale", kiterjesztes: Some(".mp4"), movie_format: Some("MP4"), frame_rate: None, duration_seconds: Some(7.0) },
    Meres { nev: "trak_size_zero_to_parent_end", kiterjesztes: Some(".mp4"), movie_format: Some("MP4"), frame_rate: Some(30.0), duration_seconds: Some(6.0) },
    Meres { nev: "truncated_top_atom", kiterjesztes: Some(".mp4"), movie_format: Some("MP4"), frame_rate: None, duration_seconds: None },
    Meres { nev: "truncated_mvhd", kiterjesztes: Some(".mp4"), movie_format: Some("MP4"), frame_rate: Some(30.0), duration_seconds: Some(6.0) },
    Meres { nev: "oversized_child_after_mvhd", kiterjesztes: Some(".mp4"), movie_format: Some("MP4"), frame_rate: None, duration_seconds: Some(7.0) },
    Meres { nev: "truncated_extended_header", kiterjesztes: Some(".mp4"), movie_format: Some("MP4"), frame_rate: None, duration_seconds: None },
    Meres { nev: "oversized_extended_atom", kiterjesztes: Some(".mp4"), movie_format: Some("MP4"), frame_rate: None, duration_seconds: None },
    Meres { nev: "self_referential_chunk_offset", kiterjesztes: Some(".mp4"), movie_format: Some("MP4"), frame_rate: Some(30.0), duration_seconds: Some(6.0) },
];

#[test]
fn teljes_meresi_tabla_egyezik_a_picasapy_kimenetevel() {
    let mut elteresek = Vec::new();
    for minta in MERES {
        let tenyleges = video::olvas(&bemenet(minta.nev), minta.kiterjesztes);
        if !egyezik(&tenyleges, minta) {
            elteresek.push(format!(
                "{}: Rust={tenyleges:?}, PicasaPy={:?}",
                minta.nev,
                vart(minta)
            ));
        }
    }
    assert!(elteresek.is_empty(), "{}", elteresek.join("\n"));
}

#[test]
fn az_ftyp_marka_helyett_a_kiterjesztes_adja_a_formatumot() {
    for nev in [
        "mov_isom_brand",
        "mp4_qt_brand",
        "mp4_uppercase_suffix",
        "unknown_suffix",
        "no_suffix",
    ] {
        let minta = MERES.iter().find(|minta| minta.nev == nev);
        assert!(minta.is_some(), "hiányzó minta: {nev}");
        if let Some(minta) = minta {
            let tenyleges = video::olvas(&bemenet(nev), minta.kiterjesztes);
            assert_eq!(
                tenyleges.movie_format.as_deref(),
                minta.movie_format,
                "{nev}"
            );
        }
    }
}

#[test]
fn a_64_bites_atommeret_es_a_nullas_idoskala_mert_kimenetet_ad() {
    for nev in ["extended_moov_and_mdhd", "zero_media_timescale"] {
        let minta = MERES.iter().find(|minta| minta.nev == nev);
        assert!(minta.is_some(), "hiányzó minta: {nev}");
        if let Some(minta) = minta {
            let tenyleges = video::olvas(&bemenet(nev), minta.kiterjesztes);
            assert!(
                egyezik(&tenyleges, minta),
                "{nev}: Rust={tenyleges:?}, PicasaPy={:?}",
                vart(minta)
            );
        }
    }
}

#[test]
fn tobb_savnal_az_elso_video_sav_adja_a_sebesseget_es_a_hosszt() {
    let minta = MERES
        .iter()
        .find(|minta| minta.nev == "multiple_tracks_first_video");
    assert!(minta.is_some(), "hiányzó többsávos minta");
    if let Some(minta) = minta {
        let tenyleges = video::olvas(&bemenet(minta.nev), minta.kiterjesztes);
        assert!(
            egyezik(&tenyleges, minta),
            "Rust={tenyleges:?}, PicasaPy={:?}",
            vart(minta)
        );
    }
}

#[test]
fn minden_meresi_minta_csonkitott_prefixe_panikmentes() {
    let minta = MERES.iter().find(|minta| minta.nev == "mp4_single_video");
    assert!(minta.is_some(), "hiányzó alapminta");
    if let Some(minta) = minta {
        let teljes = bemenet(minta.nev);
        let teljes_kimenet = video::olvas(&teljes, minta.kiterjesztes);
        assert!(
            egyezik(&teljes_kimenet, minta),
            "a teljes minta sem egyezik"
        );
        for veg in 0..=teljes.len() {
            let _ = video::olvas(&teljes[..veg], minta.kiterjesztes);
        }
        for minta in MERES {
            let bajtok = bemenet(minta.nev);
            for veg in 0..=bajtok.len() {
                let _ = video::olvas(&bajtok[..veg], minta.kiterjesztes);
            }
        }
    }
}

fn vart(minta: &Meres) -> VideoMetadata {
    VideoMetadata {
        movie_format: minta.movie_format.map(String::from),
        frame_rate: minta.frame_rate,
        duration_seconds: minta.duration_seconds,
    }
}

fn egyezik(tenyleges: &VideoMetadata, minta: &Meres) -> bool {
    tenyleges.movie_format.as_deref() == minta.movie_format
        && lebego_egyezik(tenyleges.frame_rate, minta.frame_rate)
        && lebego_egyezik(tenyleges.duration_seconds, minta.duration_seconds)
}

fn lebego_egyezik(tenyleges: Option<f64>, vart: Option<f64>) -> bool {
    match (tenyleges, vart) {
        (Some(tenyleges), Some(vart)) => (tenyleges - vart).abs() <= 1e-12,
        (None, None) => true,
        _ => false,
    }
}

#[derive(Clone, Copy)]
enum AtomMeret {
    Normal,
    Kiterjesztett,
    SzuloVegeig,
}

fn atom(tipus: &[u8; 4], adat: &[u8], meret: AtomMeret) -> Vec<u8> {
    let mut eredmeny = Vec::new();
    match meret {
        AtomMeret::Normal => eredmeny.extend_from_slice(&((adat.len() + 8) as u32).to_be_bytes()),
        AtomMeret::Kiterjesztett => eredmeny.extend_from_slice(&1u32.to_be_bytes()),
        AtomMeret::SzuloVegeig => eredmeny.extend_from_slice(&0u32.to_be_bytes()),
    }
    eredmeny.extend_from_slice(tipus);
    if matches!(meret, AtomMeret::Kiterjesztett) {
        eredmeny.extend_from_slice(&((adat.len() + 16) as u64).to_be_bytes());
    }
    eredmeny.extend_from_slice(adat);
    eredmeny
}

fn fejlec(valtozat: u8, idoskala: u32, hossz: u64) -> Vec<u8> {
    let mut adat = vec![valtozat, 0, 0, 0];
    if valtozat == 1 {
        adat.extend_from_slice(&0u64.to_be_bytes());
        adat.extend_from_slice(&0u64.to_be_bytes());
        adat.extend_from_slice(&idoskala.to_be_bytes());
        adat.extend_from_slice(&hossz.to_be_bytes());
    } else {
        adat.extend_from_slice(&0u32.to_be_bytes());
        adat.extend_from_slice(&0u32.to_be_bytes());
        adat.extend_from_slice(&idoskala.to_be_bytes());
        adat.extend_from_slice(&(hossz as u32).to_be_bytes());
    }
    adat
}

fn mvhd(idoskala: u32, hossz: u64, valtozat: u8) -> Vec<u8> {
    atom(
        b"mvhd",
        &fejlec(valtozat, idoskala, hossz),
        AtomMeret::Normal,
    )
}

fn sav(
    handler: &[u8; 4],
    idoskala: u32,
    hossz: u64,
    valtozat: u8,
    futasok: &[(u32, u32)],
    mdhd_meret: AtomMeret,
    trak_meret: AtomMeret,
) -> Vec<u8> {
    let mut hdlr_adat = vec![0; 8];
    hdlr_adat.extend_from_slice(handler);
    let hdlr = atom(b"hdlr", &hdlr_adat, AtomMeret::Normal);
    let mdhd = atom(b"mdhd", &fejlec(valtozat, idoskala, hossz), mdhd_meret);
    let mut stts_adat = vec![0; 4];
    stts_adat.extend_from_slice(&(futasok.len() as u32).to_be_bytes());
    for (mintaszam, lepes) in futasok {
        stts_adat.extend_from_slice(&mintaszam.to_be_bytes());
        stts_adat.extend_from_slice(&lepes.to_be_bytes());
    }
    let stts = atom(b"stts", &stts_adat, AtomMeret::Normal);
    let stbl = atom(b"stbl", &stts, AtomMeret::Normal);
    let minf = atom(b"minf", &stbl, AtomMeret::Normal);
    let mut mdia_adat = hdlr;
    mdia_adat.extend_from_slice(&mdhd);
    mdia_adat.extend_from_slice(&minf);
    let mdia = atom(b"mdia", &mdia_adat, AtomMeret::Normal);
    atom(b"trak", &mdia, trak_meret)
}

fn onhivatkozo_offsetu_sav() -> Vec<u8> {
    let mut hdlr_adat = vec![0; 8];
    hdlr_adat.extend_from_slice(b"vide");
    let hdlr = atom(b"hdlr", &hdlr_adat, AtomMeret::Normal);
    let mdhd = atom(b"mdhd", &fejlec(0, 90_000, 540_000), AtomMeret::Normal);
    let mut stco_adat = vec![0; 4];
    stco_adat.extend_from_slice(&1u32.to_be_bytes());
    stco_adat.extend_from_slice(&136u32.to_be_bytes());
    let stco = atom(b"stco", &stco_adat, AtomMeret::Normal);
    let mut stts_adat = vec![0; 4];
    stts_adat.extend_from_slice(&1u32.to_be_bytes());
    stts_adat.extend_from_slice(&180u32.to_be_bytes());
    stts_adat.extend_from_slice(&3_000u32.to_be_bytes());
    let stts = atom(b"stts", &stts_adat, AtomMeret::Normal);
    let mut stbl_adat = stco;
    stbl_adat.extend_from_slice(&stts);
    let stbl = atom(b"stbl", &stbl_adat, AtomMeret::Normal);
    let minf = atom(b"minf", &stbl, AtomMeret::Normal);
    let mut mdia_adat = hdlr;
    mdia_adat.extend_from_slice(&mdhd);
    mdia_adat.extend_from_slice(&minf);
    let mdia = atom(b"mdia", &mdia_adat, AtomMeret::Normal);
    atom(b"trak", &mdia, AtomMeret::Normal)
}

fn film(marka: &[u8; 4], moov_adat: Option<&[u8]>, moov_meret: AtomMeret) -> Vec<u8> {
    let mut ftyp_adat = marka.to_vec();
    ftyp_adat.extend_from_slice(&0u32.to_be_bytes());
    ftyp_adat.extend_from_slice(marka);
    let mut eredmeny = atom(b"ftyp", &ftyp_adat, AtomMeret::Normal);
    if let Some(adat) = moov_adat {
        eredmeny.extend_from_slice(&atom(b"moov", adat, moov_meret));
    }
    eredmeny
}

fn bemenet(nev: &str) -> Vec<u8> {
    let video30 = || {
        sav(
            b"vide",
            90_000,
            540_000,
            0,
            &[(180, 3_000)],
            AtomMeret::Normal,
            AtomMeret::Normal,
        )
    };
    let video24 = || {
        sav(
            b"vide",
            30_000,
            180_000,
            0,
            &[(24, 1_250)],
            AtomMeret::Normal,
            AtomMeret::Normal,
        )
    };
    let video24_v1 = || {
        sav(
            b"vide",
            30_000,
            180_000,
            1,
            &[(24, 1_250)],
            AtomMeret::Normal,
            AtomMeret::Normal,
        )
    };
    let video60 = || {
        sav(
            b"vide",
            60_000,
            540_000,
            0,
            &[(540, 1_000)],
            AtomMeret::Normal,
            AtomMeret::Normal,
        )
    };
    let audio = || {
        sav(
            b"soun",
            48_000,
            192_000,
            0,
            &[(192, 1_000)],
            AtomMeret::Normal,
            AtomMeret::Normal,
        )
    };
    match nev {
        "mp4_single_video" => film(
            b"isom",
            Some(&[mvhd(1_000, 7_000, 0), video30()].concat()),
            AtomMeret::Normal,
        ),
        "mov_isom_brand" => film(
            b"isom",
            Some(&[mvhd(1_000, 7_000, 0), video30()].concat()),
            AtomMeret::Normal,
        ),
        "mp4_qt_brand" | "mp4_uppercase_suffix" => film(
            b"qt  ",
            Some(&[mvhd(1_000, 7_000, 0), video30()].concat()),
            AtomMeret::Normal,
        ),
        "unknown_suffix" | "no_suffix" => film(
            b"isom",
            Some(&[mvhd(1_000, 7_000, 0), video30()].concat()),
            AtomMeret::Normal,
        ),
        "multiple_tracks_first_video" => film(
            b"isom",
            Some(&[mvhd(1_000, 10_000, 0), audio(), video24(), video60()].concat()),
            AtomMeret::Normal,
        ),
        "audio_only" => film(
            b"isom",
            Some(&[mvhd(1_000, 7_000, 0), audio()].concat()),
            AtomMeret::Normal,
        ),
        "mvhd_mdhd_version_one" => film(
            b"isom",
            Some(&[mvhd(1_000, 1_234, 1), video24_v1()].concat()),
            AtomMeret::Normal,
        ),
        "mvhd_version_one_fallback" => film(
            b"isom",
            Some(&[mvhd(1_000, 1_234, 1), audio()].concat()),
            AtomMeret::Normal,
        ),
        "track_duration_without_mvhd" => film(b"isom", Some(&video30()), AtomMeret::Normal),
        "extended_moov_and_mdhd" => {
            let kiterjesztett_sav = sav(
                b"vide",
                90_000,
                540_000,
                0,
                &[(180, 3_000)],
                AtomMeret::Kiterjesztett,
                AtomMeret::Normal,
            );
            film(
                b"isom",
                Some(&[mvhd(1_000, 7_000, 0), kiterjesztett_sav].concat()),
                AtomMeret::Kiterjesztett,
            )
        }
        "moov_size_zero_to_eof" => film(
            b"isom",
            Some(&[mvhd(1_000, 7_000, 0), video30()].concat()),
            AtomMeret::SzuloVegeig,
        ),
        "missing_moov" => {
            let ftyp = film(b"isom", None, AtomMeret::Normal);
            [ftyp, atom(b"free", b"x", AtomMeret::Normal)].concat()
        }
        "zero_media_timescale" => film(
            b"isom",
            Some(
                &[
                    mvhd(1_000, 7_000, 0),
                    sav(
                        b"vide",
                        0,
                        540_000,
                        0,
                        &[(180, 3_000)],
                        AtomMeret::Normal,
                        AtomMeret::Normal,
                    ),
                ]
                .concat(),
            ),
            AtomMeret::Normal,
        ),
        "trak_size_zero_to_parent_end" => film(
            b"isom",
            Some(
                &[
                    mvhd(1_000, 7_000, 0),
                    sav(
                        b"vide",
                        90_000,
                        540_000,
                        0,
                        &[(180, 3_000)],
                        AtomMeret::Normal,
                        AtomMeret::SzuloVegeig,
                    ),
                ]
                .concat(),
            ),
            AtomMeret::Normal,
        ),
        "truncated_top_atom" => {
            let mut eredmeny = film(b"isom", None, AtomMeret::Normal);
            eredmeny.extend_from_slice(&99u32.to_be_bytes());
            eredmeny.extend_from_slice(b"moov\0");
            eredmeny
        }
        "truncated_mvhd" => {
            let rovid = atom(b"mvhd", &[0; 6], AtomMeret::Normal);
            film(
                b"isom",
                Some(&[rovid, video30()].concat()),
                AtomMeret::Normal,
            )
        }
        "oversized_child_after_mvhd" => {
            let mut adat = mvhd(1_000, 7_000, 0);
            adat.extend_from_slice(&10_000u32.to_be_bytes());
            adat.extend_from_slice(b"trak");
            film(b"isom", Some(&adat), AtomMeret::Normal)
        }
        "self_referential_chunk_offset" => film(
            b"isom",
            Some(&[mvhd(1_000, 7_000, 0), onhivatkozo_offsetu_sav()].concat()),
            AtomMeret::Normal,
        ),
        "truncated_extended_header" => {
            let mut eredmeny = film(b"isom", None, AtomMeret::Normal);
            eredmeny.extend_from_slice(&1u32.to_be_bytes());
            eredmeny.extend_from_slice(b"moov");
            eredmeny
        }
        "oversized_extended_atom" => {
            let mut eredmeny = film(b"isom", None, AtomMeret::Normal);
            eredmeny.extend_from_slice(&1u32.to_be_bytes());
            eredmeny.extend_from_slice(b"moov");
            eredmeny.extend_from_slice(&(1u64 << 60).to_be_bytes());
            eredmeny
        }
        _ => Vec::new(),
    }
}
