//! A Súgó menü névjegye (#997), a PicasaPy `AboutDialog.qml` szerint: a program neve és
//! verziója, a futó példány mappája, az engedély a tároló címével, és a Honlap hivatkozás.
//! Az adatvédelmi tájékoztató és a felhasználási feltételek oldala a PicaRustnál nem létezik,
//! ezért nincs ilyen hivatkozás.

use std::path::Path;
use std::sync::Arc;

use pr_render::szoveg_tordeles::sor_szelessege;
use slint::{ComponentHandle, SharedString};

use crate::figyelmezteto_felulet::feltolt;
use crate::lemezen_megkeres::{Argumentumok, Indito, Parancssor, Platform};
use crate::{naplo, AppWindow, FigyelmeztetoAllapot};

/// A névjegy a `FigyelmeztetoAllapot.ablak` értékei közt.
const NEVJEGY: i32 = 6;
/// A kiadott verzió: a `build.rs` a `CHANGELOG.md` legfelső kiadási fejezetéből veszi.
pub(crate) const VERZIO: &str = env!("PICARUST_VERZIO");
const TAROLO: &str = "github.com/sanchomuzax/PicaRust";
/// A PicaRustnak nincs külön honlapja, a tárolója az.
const HONLAP: &str = "https://github.com/sanchomuzax/PicaRust";
/// A szövegoszlop szélessége és a betű mérete (PicasaPy `AboutDialog.qml`).
const SZOVEG_SZELES: f32 = 480.0;
const BETUMERET: f32 = 12.0;

/// A névjegy szövegsorai; a felület soronként 17 képpontra rajzolja őket.
pub(crate) fn sorok(verzio: &str, hely: &str) -> Vec<SharedString> {
    [
        format!("PicaRust v{verzio} - Modern, nyílt Picasa-utód."),
        format!("Hely: {hely}"),
        format!("GPL-3.0 · {TAROLO}"),
    ]
    .iter()
    .flat_map(|bekezdes| tordel(bekezdes))
    .map(Into::into)
    .collect()
}

/// A törhető darabok a PicasaPy (Qt) tördelése szerint: szóköz, szavon belüli kötőjel és perjel
/// után, visszaperjel előtt.
fn darabok(bekezdes: &str) -> Vec<&str> {
    let mut darabok = Vec::new();
    let mut kezdet = 0;
    let mut elozo = ' ';
    let mut jelek = bekezdes.char_indices().peekable();
    while let Some((hely, c)) = jelek.next() {
        let kovetkezo = jelek.peek().map(|&(_, k)| k);
        let torheto = match c {
            ' ' => kovetkezo != Some(' '),
            '-' => elozo != ' ' && kovetkezo.is_some_and(char::is_alphabetic),
            '/' => true,
            _ => false,
        };
        if torheto || kovetkezo == Some('\\') {
            let vege = hely + c.len_utf8();
            darabok.push(&bekezdes[kezdet..vege]);
            kezdet = vege;
        }
        elozo = c;
    }
    if kezdet < bekezdes.len() {
        darabok.push(&bekezdes[kezdet..]);
    }
    darabok
}

fn elfer(sor: &str) -> bool {
    sor_szelessege(sor.trim_end(), BETUMERET) <= SZOVEG_SZELES
}

/// Egy bekezdés sorai; az egymagában is túl hosszú darab ott törik, ahol a hely elfogy.
fn tordel(bekezdes: &str) -> Vec<String> {
    let mut sorok = Vec::new();
    let mut sor = String::new();
    for darab in darabok(bekezdes) {
        if !sor.is_empty() && !elfer(&format!("{sor}{darab}")) {
            sorok.push(std::mem::take(&mut sor));
        }
        sor.push_str(darab);
        while !elfer(&sor) {
            let befer = sor
                .char_indices()
                .map(|(hely, _)| hely)
                .skip(1)
                .take_while(|&hely| elfer(&sor[..hely]))
                .last();
            let Some(befer) = befer else {
                break;
            };
            let hatra = sor.split_off(befer);
            sorok.push(std::mem::replace(&mut sor, hatra));
        }
    }
    sorok.push(sor);
    sorok
        .into_iter()
        .map(|sor| sor.trim_end().to_owned())
        .collect()
}

/// A futó program mappája; ha a rendszer nem adja meg, üres.
fn programhely() -> String {
    match std::env::current_exe() {
        Ok(program) => program
            .parent()
            .unwrap_or_else(|| Path::new(""))
            .display()
            .to_string(),
        Err(hiba) => {
            naplo(&format!("a program helye nem olvasható: {hiba}"));
            String::new()
        }
    }
}

/// A névjegy megnyitása a futó példány adataival.
pub(crate) fn megnyit(app: &AppWindow) {
    mutat(app, VERZIO, &programhely());
}

/// A névjegy megnyitása a megadott verzióval és hellyel.
pub(crate) fn mutat(app: &AppWindow, verzio: &str, hely: &str) {
    let ablak = app.global::<FigyelmeztetoAllapot>();
    if let Some(modell) = feltolt(ablak.get_sorok(), sorok(verzio, hely)) {
        ablak.set_sorok(modell);
    }
    ablak.set_fokusz(0);
    ablak.set_ablak(NEVJEGY);
}

/// A rendszer böngészőjét indító parancs.
fn bongeszo(platform: Platform) -> Parancssor {
    let program = match platform {
        Platform::Windows => "explorer",
        Platform::MacOs => "open",
        Platform::Linux => "xdg-open",
    };
    Parancssor {
        program,
        argumentumok: Argumentumok::Lista(vec![HONLAP.into()]),
    }
}

/// A Honlap hivatkozás bekötése. Az indítás és a kivárás saját szálon fut.
pub(crate) fn bekot(app: &AppWindow, platform: Platform, indito: Arc<dyn Indito>) {
    app.global::<FigyelmeztetoAllapot>()
        .on_honlap_kerve(move || {
            let indito = Arc::clone(&indito);
            let inditas = std::thread::Builder::new().spawn(move || {
                let eredmeny = indito
                    .indit(&bongeszo(platform))
                    .and_then(|varakozas| varakozas());
                if let Err(hiba) = eredmeny {
                    naplo(&format!("a honlap nem nyílt meg: {hiba}"));
                }
            });
            if let Err(hiba) = inditas {
                naplo(&format!("a honlapot nyitó szál nem indult: {hiba}"));
            }
        });
}

#[cfg(test)]
mod tesztek {
    use super::*;

    fn szoveg(sorok: &[SharedString]) -> Vec<String> {
        sorok.iter().map(ToString::to_string).collect()
    }

    #[test]
    fn a_sorok_a_verziot_a_helyet_es_a_tarolot_adjak() {
        assert_eq!(
            szoveg(&sorok("1.2.3", "/opt/picarust")),
            [
                "PicaRust v1.2.3 - Modern, nyílt Picasa-utód.",
                "Hely: /opt/picarust",
                "GPL-3.0 · github.com/sanchomuzax/PicaRust",
            ]
        );
    }

    #[test]
    fn a_hosszu_ut_a_futo_picasapy_szerint_torik() {
        // a `picasapy-nevjegy-hosszu.png` képről leolvasott sorok
        let hely = format!("/opt/{}picarust", "nagyon-hosszu-mappanev/".repeat(4));
        assert_eq!(
            szoveg(&sorok("0.144.0", &hely)),
            [
                "PicaRust v0.144.0 - Modern, nyílt Picasa-utód.",
                "Hely: /opt/nagyon-hosszu-mappanev/nagyon-hosszu-mappanev/nagyon-hosszu-",
                "mappanev/nagyon-hosszu-mappanev/picarust",
                "GPL-3.0 · github.com/sanchomuzax/PicaRust",
            ]
        );
    }

    #[test]
    fn a_visszaperjeles_ut_a_hatar_elott_torik() {
        let hely = format!("C:{}\\PicaRust", "\\HosszuMappanev".repeat(6));
        let sorok = szoveg(&sorok("1.2.3", &hely));
        assert!(sorok.len() > 3, "{sorok:?}");
        assert!(sorok.iter().all(|sor| elfer(sor)), "{sorok:?}");
        assert!(sorok[2].starts_with('\\'), "{sorok:?}");
    }

    #[test]
    fn a_mappahatar_nelkuli_ut_is_elfer() {
        let sorok = szoveg(&sorok("1.2.3", &"q".repeat(300)));
        assert!(sorok.iter().all(|sor| elfer(sor)), "{sorok:?}");
        assert_eq!(
            sorok
                .iter()
                .map(|sor| sor.matches('q').count())
                .sum::<usize>(),
            300
        );
    }

    #[test]
    fn a_verzio_a_valtozasnaplo_legfelso_kiadasa() {
        let naplo = include_str!("../../../CHANGELOG.md");
        let elso = naplo.lines().find(|sor| {
            sor.strip_prefix("## [")
                .is_some_and(|tobbi| tobbi.starts_with(|c: char| c.is_ascii_digit()))
        });
        assert!(
            elso.is_some_and(|sor| sor.starts_with(&format!("## [{VERZIO}]"))),
            "a verzió {VERZIO}, a változásnapló: {elso:?}"
        );
    }

    #[test]
    fn a_bongeszo_parancsa_rendszerenkent_a_honlapot_kapja() {
        for (platform, program) in [
            (Platform::Windows, "explorer"),
            (Platform::MacOs, "open"),
            (Platform::Linux, "xdg-open"),
        ] {
            assert_eq!(
                bongeszo(platform),
                Parancssor {
                    program,
                    argumentumok: Argumentumok::Lista(vec![HONLAP.into()]),
                }
            );
        }
    }
}
