#[path = "orak/picasapy_kor_szuro_minta.rs"]
mod minta;

use pr_index::kor_szuro::{felirat, napok, sav_felirat, vagopont, Hiba, Idopont, Nyelv};

#[test]
fn a_csuszka_minden_kimenete_egyezik_a_picasapy_meressel() {
    for minta in minta::CSUSZKA_MINTAK {
        let meresi_napok = napok(minta.s);
        assert!(meresi_napok.is_ok(), "{} csúszkaértéke", minta.nev);
        let meresi_napok = meresi_napok.unwrap_or(None);
        assert_eq!(
            meresi_napok.map(f64::to_bits),
            minta.napok.map(f64::to_bits),
            "{} napértéke",
            minta.nev
        );

        let meresi_vagopont = meresi_napok.map(|nap| {
            let eredmeny = vagopont(nap, minta.most);
            assert!(eredmeny.is_ok(), "{} vágópontja", minta.nev);
            eredmeny.unwrap_or(minta.most)
        });
        assert_eq!(meresi_vagopont, minta.vagopont, "{} vágópontja", minta.nev);

        let meresi_feliratok = meresi_napok.map(|nap| {
            let angol = felirat(nap, Nyelv::Angol);
            let magyar = felirat(nap, Nyelv::Magyar);
            let sav_angol = sav_felirat(nap, Nyelv::Angol);
            let sav_magyar = sav_felirat(nap, Nyelv::Magyar);
            assert!(angol.is_ok(), "{} angol felirata", minta.nev);
            assert!(magyar.is_ok(), "{} magyar felirata", minta.nev);
            assert!(sav_angol.is_ok(), "{} angol sávfelirata", minta.nev);
            assert!(sav_magyar.is_ok(), "{} magyar sávfelirata", minta.nev);
            (
                angol.unwrap_or_default(),
                magyar.unwrap_or_default(),
                sav_angol.unwrap_or_default(),
                sav_magyar.unwrap_or_default(),
            )
        });
        assert_eq!(
            meresi_feliratok,
            minta
                .felirat_angol
                .zip(minta.felirat_magyar)
                .zip(minta.sav_angol.zip(minta.sav_magyar))
                .map(|((angol, magyar), (sav_angol, sav_magyar))| {
                    (
                        angol.to_string(),
                        magyar.to_string(),
                        sav_angol.to_string(),
                        sav_magyar.to_string(),
                    )
                }),
            "{} feliratai",
            minta.nev
        );
    }
}

#[test]
fn a_csuszka_tartomanyon_kivuli_ertekei_picasapy_hibat_adnak() {
    for minta in minta::HIBAS_CSUSZKA_MINTAK {
        assert_eq!(minta.tipus, "ValueError", "a mért Python-kivétel típusa");
        assert_eq!(
            napok(minta.s).err(),
            Some(Hiba::CsuszkaTartomanyonKivul),
            "a csúszkaérték hibája: {}",
            minta.s
        );
    }
}

#[test]
fn a_mertekegyseg_feliratai_egyeznek_a_picasapy_meressel() {
    for minta in minta::FELIRAT_MINTAK {
        let angol = felirat(minta.nap, Nyelv::Angol);
        let magyar = felirat(minta.nap, Nyelv::Magyar);
        let sav_angol = sav_felirat(minta.nap, Nyelv::Angol);
        let sav_magyar = sav_felirat(minta.nap, Nyelv::Magyar);
        assert!(angol.is_ok(), "{} angol felirata", minta.nev);
        assert!(magyar.is_ok(), "{} magyar felirata", minta.nev);
        assert!(sav_angol.is_ok(), "{} angol sávfelirata", minta.nev);
        assert!(sav_magyar.is_ok(), "{} magyar sávfelirata", minta.nev);
        assert_eq!(
            angol.unwrap_or_default(),
            minta.angol,
            "{} angol",
            minta.nev
        );
        assert_eq!(
            magyar.unwrap_or_default(),
            minta.magyar,
            "{} magyar",
            minta.nev
        );
        assert_eq!(
            sav_angol.unwrap_or_default(),
            minta.sav_angol,
            "{} angol sávfelirat",
            minta.nev
        );
        assert_eq!(
            sav_magyar.unwrap_or_default(),
            minta.sav_magyar,
            "{} magyar sávfelirat",
            minta.nev
        );
    }
}

#[test]
fn a_vagopont_datetime_pontossaga_es_idozonaja_egyezik() {
    for minta in minta::VAGOPONT_MINTAK {
        let eredmeny = vagopont(minta.nap, minta.most);
        assert!(eredmeny.is_ok(), "{} vágópontja", minta.nev);
        assert_eq!(
            eredmeny.unwrap_or(minta.most),
            minta.vagopont,
            "{} vágópontja",
            minta.nev
        );
    }
}

#[test]
fn a_timedelta_kerekitesi_ellenpeldai_a_picasapy_kimenetet_hasznaljak() {
    let mintak = minta::VAGOPONT_MINTAK
        .iter()
        .filter(|minta| minta.nev.starts_with("kerekitesi_"))
        .collect::<Vec<_>>();
    assert_eq!(mintak.len(), 21, "egy kézi és húsz további ellenpélda");
    for minta in &mintak {
        assert!(
            (1.0..=8193.0).contains(&minta.nap),
            "{} napértéke",
            minta.nev
        );
        assert_eq!(
            vagopont(minta.nap, minta.most),
            Ok(minta.vagopont),
            "{} PicasaPy-vágópontja",
            minta.nev
        );
        let regi_szorzas = minta.nap * 86_400_000_000.0;
        let regi_egesz = regi_szorzas.trunc() as i128;
        let regi_tort = regi_szorzas - regi_egesz as f64;
        let regi_kuszob =
            if regi_tort.abs() < 0.5 || (regi_tort.abs() == 0.5 && regi_egesz % 2 == 0) {
                regi_egesz
            } else if regi_tort.is_sign_negative() {
                regi_egesz - 1
            } else {
                regi_egesz + 1
            };
        let regi_idopont = (i128::from(minta.most.datum_ordinal) - 1) * 86_400_000_000
            + i128::from(minta.most.mikroszekundum)
            - regi_kuszob;
        let mert_idopont = (i128::from(minta.vagopont.datum_ordinal) - 1) * 86_400_000_000
            + i128::from(minta.vagopont.mikroszekundum);
        assert_ne!(regi_idopont, mert_idopont, "{} régi szorzása", minta.nev);
    }

    let ellenpelda = mintak
        .iter()
        .find(|minta| minta.nev == "kerekitesi_ellenpelda");
    assert!(
        ellenpelda.is_some(),
        "a rögzített ellenpélda (CPython timedelta) hiányzik"
    );
    let ellenpelda = ellenpelda.copied().unwrap_or(&minta::VAGOPONT_MINTAK[0]);
    assert_eq!(ellenpelda.vagopont.datum_ordinal, 731642);
    assert_eq!(ellenpelda.vagopont.mikroszekundum, 22_660_733_583);
}

#[test]
fn a_nem_veges_csuszka_nap_es_felirat_picasapy_hibat_ad() {
    for s in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(
            napok(s).err(),
            Some(Hiba::CsuszkaTartomanyonKivul),
            "nem véges csúszkaérték: {s}"
        );
    }

    let most = minta::VAGOPONT_MINTAK[0].most;
    for nap in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(
            vagopont(nap, most).err(),
            Some(Hiba::NemVegesNap),
            "nem véges napérték: {nap}"
        );
        assert_eq!(
            felirat(nap, Nyelv::Angol).err(),
            Some(Hiba::NemVegesFeliratNap),
            "nem véges feliratnap: {nap}"
        );
    }

    let ervenytelen_eltolas = Idopont {
        zonaeltolas_mikroszekundum: Some(-86_400_000_000),
        ..most
    };
    assert_eq!(
        vagopont(0.0, ervenytelen_eltolas).err(),
        Some(Hiba::ErvenytelenIdopont),
        "a Python timezone offset szigorúan 24 órán belüli"
    );
}

#[test]
fn a_datumhatarok_es_idozonaeltolasok_picasapy_szerint_ervenyesek() {
    const NAP_MIKROSZEKUNDUM: u64 = 86_400_000_000;
    const UTOLSO_ORDINAL: i32 = 3_652_059;
    let elso_nap = Idopont {
        datum_ordinal: 1,
        mikroszekundum: 0,
        zonaeltolas_mikroszekundum: None,
    };
    let utolso_nap = Idopont {
        datum_ordinal: UTOLSO_ORDINAL,
        mikroszekundum: NAP_MIKROSZEKUNDUM - 1,
        zonaeltolas_mikroszekundum: None,
    };
    let egy_nappal_kesobbi = Idopont {
        datum_ordinal: 2,
        mikroszekundum: 0,
        zonaeltolas_mikroszekundum: None,
    };
    let egy_nappal_korabbi = Idopont {
        datum_ordinal: UTOLSO_ORDINAL - 1,
        mikroszekundum: NAP_MIKROSZEKUNDUM - 1,
        zonaeltolas_mikroszekundum: None,
    };

    assert_eq!(vagopont(0.0, elso_nap), Ok(elso_nap));
    assert_eq!(vagopont(0.0, utolso_nap), Ok(utolso_nap));
    assert_eq!(vagopont(1.0, egy_nappal_kesobbi), Ok(elso_nap));
    assert_eq!(vagopont(-1.0, egy_nappal_korabbi), Ok(utolso_nap));
    assert_eq!(vagopont(1.0, elso_nap).err(), Some(Hiba::DatumTulcsordulas));
    assert_eq!(
        vagopont(-1.0, utolso_nap).err(),
        Some(Hiba::DatumTulcsordulas)
    );
    assert_eq!(
        vagopont(1.0e308, elso_nap).err(),
        Some(Hiba::DatumTulcsordulas)
    );

    for eltolasi_hatar in [-86_399_999_999_i64, 86_399_999_999_i64] {
        let datum = Idopont {
            zonaeltolas_mikroszekundum: Some(eltolasi_hatar),
            ..elso_nap
        };
        assert_eq!(vagopont(0.0, datum), Ok(datum), "eltolás: {eltolasi_hatar}");
    }
    for eltolasi_hatar in [-86_400_000_000_i64, 86_400_000_000_i64] {
        let datum = Idopont {
            zonaeltolas_mikroszekundum: Some(eltolasi_hatar),
            ..elso_nap
        };
        assert_eq!(
            vagopont(0.0, datum).err(),
            Some(Hiba::ErvenytelenIdopont),
            "az eltolásnak szigorúan 24 órán belül kell maradnia: {eltolasi_hatar}"
        );
    }

    for hibas in [
        Idopont {
            datum_ordinal: 0,
            ..elso_nap
        },
        Idopont {
            datum_ordinal: UTOLSO_ORDINAL + 1,
            ..utolso_nap
        },
        Idopont {
            mikroszekundum: NAP_MIKROSZEKUNDUM,
            ..elso_nap
        },
    ] {
        assert_eq!(
            vagopont(0.0, hibas).err(),
            Some(Hiba::ErvenytelenIdopont),
            "hibás dátum-időpont: {hibas:?}"
        );
    }
}
