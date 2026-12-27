//! A képek jelei billentyűből és helyi menüből (#987): forgatás, tükrözés és csillag. Az írás a
//! csoportos szerkesztés kötegén megy (mappánként egy írás háttérszálon, kilépéskor bevárva); itt a
//! tükrözés és a csillag ini-módosítása és a parancsok hozzárendelése van. A viselkedés a
//! PicasaPy-ból mért (`referencia/picasapy-forgatas-csillag`).
use super::{csoportok, koteg, nev, tajekoztatas, CsoportosParancs, Haladas, Kesz};
use crate::elrendezes::SorTipus;
use crate::gyorsbill::ParancsAzonosito;
use crate::racsmodell::Allapot;
use crate::AppWindow;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

/// Kijelölés nélkül a forgatás és a tükrözés billentyűje ezt írja ki.
const NINCS_KEP_SZOVEG: &str = "Ki kell jelölnie képeket a forgatáshoz.";
const VIZSZINTES: u8 = 1;
const FUGGOLEGES: u8 = 2;

/// A csillag billentyűje vált, a helyi menü Csillagozott képek tétele csak hozzáad.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Csillagozas {
    Valt,
    Hozzaad,
}

/// A rács és a néző helyi menüjének tételei.
pub(crate) fn tetel_parancsa(azonosito: &str) -> Option<CsoportosParancs> {
    use CsoportosParancs::{Csillag, Forgatas};
    match azonosito {
        "contextMenuRotateRight" | "viewerMenuRotateRight" => Some(Forgatas(1)),
        "contextMenuRotateLeft" | "viewerMenuRotateLeft" => Some(Forgatas(-1)),
        "contextMenuAddToStarredPhotos" | "viewerMenuAddToStarredPhotos" => {
            Some(Csillag(Csillagozas::Hozzaad))
        }
        _ => None,
    }
}

/// A gyorsbillentyű parancsa.
pub(crate) fn billentyu_parancsa(parancs: ParancsAzonosito) -> Option<CsoportosParancs> {
    use CsoportosParancs::{Csillag, Forgatas, Tukrozes};
    match parancs {
        ParancsAzonosito::ForgatasJobbra => Some(Forgatas(1)),
        ParancsAzonosito::ForgatasBalra => Some(Forgatas(-1)),
        ParancsAzonosito::VizszintesTukrozes => Some(Tukrozes(VIZSZINTES)),
        ParancsAzonosito::FuggolegesTukrozes => Some(Tukrozes(FUGGOLEGES)),
        ParancsAzonosito::CsillagAllapotValtas => Some(Csillag(Csillagozas::Valt)),
        _ => None,
    }
}

/// Célkép nélkül a forgatás és a tükrözés billentyűje üzen, a csillagé nem csinál semmit.
pub(crate) fn cel_nelkul(app: &AppWindow, billentyu: &str) {
    if matches!(
        billentyu,
        "Ctrl+R" | "Ctrl+Shift+R" | "Ctrl+Shift+H" | "Ctrl+Shift+V"
    ) {
        tajekoztatas(app, NINCS_KEP_SZOVEG);
    }
}

/// A `flipped=` jelzőbitjeinek váltása. A nullára váltott, meglévő sor üresen marad, időbélyeg
/// nem íródik, a videó kimarad.
pub(super) fn tukroz(utak: &[PathBuf], bit: u8, jel: &AtomicBool, haladas: &Haladas<'_>) -> Kesz {
    koteg(utak, true, None, false, (jel, haladas), &|regi, uj, ut| {
        let nev = nev(ut);
        let jelzok = pr_ini::mezok::photo_fields(regi, &nev).flip_flags ^ bit;
        let volt_sor = regi
            .section(&nev)
            .is_some_and(|s| s.get("flipped").is_some());
        let uj = if jelzok != 0 {
            uj.ertek_beallitva(&nev, "flipped", &format!("flipped({jelzok})"))?
        } else if volt_sor {
            uj.ertek_beallitva(&nev, "flipped", "")?
        } else {
            uj
        };
        Ok((uj, true, None))
    })
}

/// Azok a képek, amelyeken még nincs csillag; az olvashatatlan ini-jű mappa képei maradnak, hogy
/// az írás a hibát jelezze.
fn csillag_nelkuliek(utak: &[PathBuf]) -> Vec<PathBuf> {
    let Ok(mappak) = csoportok(utak) else {
        return utak.to_vec();
    };
    mappak
        .into_iter()
        .flat_map(|(mappa, kepek)| {
            let ini = pr_ini::iras::betolt_vagy_ures(&mappa.join(".picasa.ini")).ok();
            kepek.into_iter().filter(move |ut| {
                !ini.as_ref()
                    .is_some_and(|ini| pr_ini::mezok::photo_fields(ini, &nev(ut)).star)
            })
        })
        .collect()
}

/// A `star=yes` sor váltása vagy hozzáadása, videón is. Egyetlen kép levételekor a szakasz
/// fejléce megmarad, többnél a kiürült szakasz is eltűnik.
pub(super) fn csillagoz(
    utak: &[PathBuf],
    mod_ertek: Csillagozas,
    jel: &AtomicBool,
    haladas: &Haladas<'_>,
) -> Kesz {
    let celok = match mod_ertek {
        Csillagozas::Valt => utak.to_vec(),
        // a már csillagos kép mappája nem is íródik
        Csillagozas::Hozzaad => csillag_nelkuliek(utak),
    };
    let egyetlen = utak.len() == 1;
    let allapotok: RefCell<HashMap<PathBuf, bool>> = RefCell::default();
    let kesz = koteg(
        &celok,
        false,
        None,
        false,
        (jel, haladas),
        &|regi, uj, ut| {
            let nev = nev(ut);
            let csillagos = pr_ini::mezok::photo_fields(regi, &nev).star;
            let uj = if !csillagos {
                uj.ertek_beallitva(&nev, "star", "yes")?
            } else if egyetlen {
                uj.kulcs_torolve_fejlec_marad(&nev, "star")?
            } else {
                uj.kulcs_torolve(&nev, "star")?
            };
            allapotok.borrow_mut().insert(ut.to_path_buf(), !csillagos);
            Ok((uj, true, None))
        },
    );
    // csak a ténylegesen kiírt képek új állapota megy tovább
    let mut csillagok = allapotok.into_inner();
    csillagok.retain(|ut, _| kesz.utak.contains(ut));
    Kesz { csillagok, ..kesz }
}

/// A rács csillaghalmazának átvezetése; a változott sorokat adja, a mappafejlécet is (a
/// csillaggombja a mappa csillagos képeinek számától függ).
pub(super) fn csillagok_atvezetese(
    allapot: &mut Allapot,
    csillagok: &HashMap<PathBuf, bool>,
) -> Vec<usize> {
    let valtozok: Vec<&PathBuf> = csillagok
        .iter()
        .filter(|(ut, uj)| allapot.csillag_e(ut) != **uj)
        .map(|(ut, _)| ut)
        .collect();
    let kepsorok: Vec<usize> = valtozok
        .into_iter()
        .flat_map(|ut| allapot.csillag_kapcsol(ut))
        .collect();
    let fejlecek = kepsorok.iter().filter_map(|&sor| {
        allapot.sorok[..sor]
            .iter()
            .rposition(|s| matches!(s, SorTipus::Fejlec { .. }))
    });
    fejlecek.chain(kepsorok.iter().copied()).collect()
}
