//! A `file:` célutak, a hibasorok névbontása és a tizedesjegyek tesztjei a futtatott
//! PicasaPy mért táblái ellen (#302).

use std::collections::HashMap;
use std::path::PathBuf;

use super::eredetik::tizedes_szamjegy;
use super::tesztek::mintak::{
    HIBA_NEV_MINTAK, MAPPA_VALASZTO_MINTAK, TIZEDES_TARTOMANYOK, URL_HELYI_MINTAK,
};
use super::*;

fn szabaly(windows: bool) -> UtSzabaly {
    if windows {
        UtSzabaly::Windows
    } else {
        UtSzabaly::Posix
    }
}

fn bemenet(cel: &str, windows: bool) -> FajlmuveletBemenet {
    let forras = if windows {
        r"C:\src\a.jpg"
    } else {
        "/src/a.jpg"
    };
    FajlmuveletBemenet::uj(vec![PathBuf::from(forras)], cel, Vec::new(), HashMap::new())
        .with_ut_szabaly(szabaly(windows))
}

/// A kész terv célmappája szó szerint (`None`: a folyamat megszakadt).
fn tervezett_celmappa(cel: &str, windows: bool) -> Option<String> {
    let folyamat = FajlmuveletFolyamat::indit(
        InditasMod::Kozvetlen(MuveletFajta::Masolas),
        bemenet(cel, windows),
    );
    match folyamat.allapot() {
        ParbeszedAllapot::VegrehajtasraKesz(terv) => {
            Some(terv.celmappa.to_string_lossy().into_owned())
        }
        _ => None,
    }
}

#[test]
fn url_celmappa_a_mert_picasapy_szerint_oldodik_fel() {
    let mut elteresek = Vec::new();
    for minta in URL_HELYI_MINTAK {
        let kapott = tervezett_celmappa(minta.bemenet, minta.windows);
        let vart = (!minta.helyi.is_empty()).then(|| minta.helyi.to_owned());
        if kapott != vart {
            elteresek.push(format!("{}: {kapott:?}, várt: {vart:?}", minta.nev));
        }
    }
    assert!(elteresek.is_empty(), "{}", elteresek.join("\n"));
}

#[test]
fn mappavalaszto_megerosito_szovege_es_celja_a_mert_qml_szerint() {
    let mut elteresek = Vec::new();
    for minta in MAPPA_VALASZTO_MINTAK {
        // A modell a QML által átadott URL-t és a helyi utat is elfogadja.
        for (cel, url_bemenet) in [(minta.url, true), (minta.helyi, false)] {
            let kapott =
                kell_megerosites(InditasMod::MappabaAthelyezes, &bemenet(cel, minta.windows));
            let Some(p) = kapott else {
                elteresek.push(format!("{} ({cel:?}): nincs megerősítés", minta.nev));
                continue;
            };
            if p.uzenet_angol != minta.uzenet_angol || p.uzenet_magyar != minta.uzenet_magyar {
                elteresek.push(format!("{} ({cel:?}): {:?}", minta.nev, p.uzenet_angol));
            }
            let celmappa = p.celmappa.to_string_lossy();
            if url_bemenet && celmappa != minta.feloldott {
                elteresek.push(format!(
                    "{} célmappa: {celmappa:?}, várt: {:?}",
                    minta.nev, minta.feloldott
                ));
            }
        }
    }
    assert!(elteresek.is_empty(), "{}", elteresek.join("\n"));
}

#[test]
fn hibasorok_neve_a_bemenet_utszabalya_szerint_bomlik() {
    let mut elteresek = Vec::new();
    for minta in HIBA_NEV_MINTAK {
        let hibak = vec![(PathBuf::from(minta.ut), "oka".to_owned())];
        let ut_szabaly = szabaly(minta.windows);
        let kozvetlen = hibaok_szoveg(&hibak, ut_szabaly);
        if kozvetlen != minta.hibaok {
            elteresek.push(format!("{}: {kozvetlen:?}", minta.nev));
        }
        let eredmeny = KotegEredmeny {
            hibas: hibak,
            ..KotegEredmeny::default()
        };
        let parbeszedben =
            osszegzes(MuveletFajta::Masolas, &eredmeny, ut_szabaly).map(|p| p.hibaok);
        if parbeszedben.as_deref() != Some(minta.hibaok) {
            elteresek.push(format!("{} (összegző): {parbeszedben:?}", minta.nev));
        }
    }
    assert!(elteresek.is_empty(), "{}", elteresek.join("\n"));
}

#[test]
fn tizedesjegy_a_mert_isdecimal_szerint_minden_kodponton() {
    let elteresek: Vec<String> = (0..=u32::from(char::MAX))
        .filter_map(char::from_u32)
        .filter(|jel| {
            let kod = u32::from(*jel);
            let vart = TIZEDES_TARTOMANYOK
                .iter()
                .any(|(eleje, vege)| (*eleje..=*vege).contains(&kod));
            tizedes_szamjegy(*jel) != vart
        })
        .take(5)
        .map(|jel| format!("U+{:04X}", u32::from(jel)))
        .collect();
    assert!(elteresek.is_empty(), "eltérő kódpontok: {elteresek:?}");
}
