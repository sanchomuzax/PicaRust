use super::meresi_mintak::{
    PICASAPY_WINDOWS_EXPANDUSER_MERESI_MINTAK, PICASAPY_WINDOWS_JOIN_MERESI_MINTAK,
    PICASAPY_WINDOWS_SPLITDRIVE_MERESI_MINTAK,
};

#[test]
fn windows_splitdrive_minden_mert_sora_egyezik() {
    for (utvonal, vart_meghajto, vart_maradek) in PICASAPY_WINDOWS_SPLITDRIVE_MERESI_MINTAK {
        assert_eq!(
            super::windows_splitdrive(utvonal),
            (*vart_meghajto, *vart_maradek),
            "{utvonal:?}"
        );
    }
}

#[test]
fn windows_ntpath_join_minden_mert_sora_egyezik() {
    for (konyvtar, nev, vart) in PICASAPY_WINDOWS_JOIN_MERESI_MINTAK {
        assert_eq!(
            super::windows_ntpath_join(konyvtar, nev),
            *vart,
            "{konyvtar:?} + {nev:?}"
        );
    }
}

#[test]
fn windows_tilde_feloldas_minden_mert_sora_egyezik() {
    let mut lemondasok = 0;
    for (home, username, bemenet, vart) in PICASAPY_WINDOWS_EXPANDUSER_MERESI_MINTAK {
        let eredmeny = super::tilde_felold(
            bemenet,
            home,
            &super::normalizal(home, true),
            Some(username),
            true,
            &|_| None,
        );
        // Lemondáskor az `ntpath.expanduser` a bemenetet adja vissza, a Rust pedig hibát.
        let nev = bemenet
            .strip_prefix('~')
            .unwrap_or_default()
            .split(['/', '\\'])
            .next()
            .unwrap_or_default();
        if vart == bemenet && nev != *username {
            lemondasok += 1;
            assert!(
                eredmeny.is_err(),
                "{home:?}, {username:?}, {bemenet:?}: {eredmeny:?}"
            );
        } else {
            assert_eq!(
                eredmeny.as_deref(),
                Ok(*vart),
                "{home:?}, {username:?}, {bemenet:?}"
            );
        }
    }
    assert!(lemondasok > 0, "a mért táblában nincs lemondó sor");
}
