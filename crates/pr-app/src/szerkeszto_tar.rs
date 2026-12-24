//! A szerkesztő részeredmény-tárai és a tárból számolt előnézet (#658).
//!
//! A nagy előnézet, a képernyőméretű (mozgó csúszka alatti) előnézet és a csempék külön tárat
//! kapnak, hogy egyik se szorítsa ki a másikat. A megnyitáskori render, a szerkesztő render
//! szálai és a pipetta mintavétele ugyanabból a teljes tárból dolgozik: a megnyitott kép mentett
//! lánca után az első új effekt már csak egy lépést számol.

use std::sync::{Arc, OnceLock};

use image::RgbImage;
use pr_render::reszeredmeny::Reszeredmenyek;
use pr_render::vagas::Kimaradt;

const MIB: usize = 1024 * 1024;
/// A teljes előnézet tárolt állapotai: egy 1640x1090-es képből nagyjából ötven fér bele.
const TELJES_KORLAT: usize = 256 * MIB;
const KEPERNYO_KORLAT: usize = 128 * MIB;
/// A csempék 200 képpontos forrásból készülnek, egy állapot száz kilobájt körüli.
const CSEMPE_KORLAT: usize = 16 * MIB;

/// Próbához: az ilyen tagot tartalmazó lánc számolása összeomlik.
#[cfg(test)]
pub(crate) const TESZT_OSSZEOMLAS: &str = "teszt-osszeomlas=1;";

/// Az összeomló háttérszámolás felhasználónak szóló üzenete.
pub(crate) const OSSZEOMLOTT: &str =
    "a számolás váratlanul leállt, a szerkesztő tovább használható";

fn tar(hely: &'static OnceLock<Arc<Reszeredmenyek>>, korlat: usize) -> Arc<Reszeredmenyek> {
    Arc::clone(hely.get_or_init(|| Arc::new(Reszeredmenyek::uj(korlat))))
}

/// A megnyitott kép teljes előnézetének tára.
pub(crate) fn teljes() -> Arc<Reszeredmenyek> {
    static TAR: OnceLock<Arc<Reszeredmenyek>> = OnceLock::new();
    tar(&TAR, TELJES_KORLAT)
}

/// A képterületre kicsinyített előnézet tára.
pub(crate) fn kepernyo() -> Arc<Reszeredmenyek> {
    static TAR: OnceLock<Arc<Reszeredmenyek>> = OnceLock::new();
    tar(&TAR, KEPERNYO_KORLAT)
}

/// Az effektcsempék közös alapképének tára.
pub(crate) fn csempe() -> Arc<Reszeredmenyek> {
    static TAR: OnceLock<Arc<Reszeredmenyek>> = OnceLock::new();
    tar(&TAR, CSEMPE_KORLAT)
}

/// A PicasaPy regiszterének `fullres` jelzésű szűrői (`registry_data.py`): csak teljes
/// felbontású forráson adnak helyes eredményt.
const TELJES_FELBONTASU: [&str; 19] = [
    "cinemascope",
    "comicize",
    "crossprocess",
    "dropshadow",
    "focalzoom",
    "glow2",
    "grain2",
    "hdr",
    "heatmap",
    "holga",
    "lomo",
    "neon",
    "orton",
    "pencilsketch",
    "picnikfocalpixelate",
    "picnikgrain",
    "pixelate",
    "quantizepalette",
    "unsharp2",
];

/// Igaz, ha a láncban `fullres` jelzésű lépés van: a görbe forrása ekkor teljes felbontású (#716).
pub(crate) fn teljes_felbontast_ker(lanc: &str, crop: Option<&str>) -> bool {
    pr_render::vagas::tenyleges_lepesek(lanc, crop)
        .iter()
        .any(|lepes| TELJES_FELBONTASU.contains(&lepes.nev.as_str()))
}

/// Egy lánc kiszámolt előnézete.
pub(crate) struct Szamolt {
    pub(crate) kep: Arc<RgbImage>,
    /// Ennyi lépés futott most le; a többi a tárból jött.
    #[cfg(test)]
    pub(crate) szamolt_lepesek: usize,
    /// Ha valami nem került a képre: melyik effekt és miért, a felhasználónak.
    pub(crate) figyelmeztetes: Option<String>,
}

/// A filters lánc a külön `crop=` kulccsal, a `tar` részeredményeiből folytatva. A kimenet
/// képpontra azonos a teljes újraszámoláséval. `None`, ha a `megszakit` közben igazat adott.
pub(crate) fn szamol(
    tar: &Reszeredmenyek,
    forras: &Arc<RgbImage>,
    lanc: &str,
    crop: Option<&str>,
    arany: f64,
    megszakit: &dyn Fn() -> bool,
) -> Option<Szamolt> {
    #[cfg(test)]
    assert!(!lanc.contains(TESZT_OSSZEOMLAS), "próbához kért összeomlás");
    let lepesek = pr_render::vagas::tenyleges_lepesek(lanc, crop);
    let kimenet = tar.alkalmaz(forras, &lepesek, arany, megszakit)?;
    let elvagva = pr_render::lanc::ertelmez(lanc).elvagva;
    Some(Szamolt {
        kep: kimenet.kep,
        #[cfg(test)]
        szamolt_lepesek: kimenet.szamolt_lepesek,
        figyelmeztetes: figyelmeztetes(&kimenet.kimaradt, elvagva.as_deref()),
    })
}

/// Megszakítás nélküli számolás: a megnyitáskori kép és a pipetta mintája.
pub(crate) fn szamol_vegig(
    tar: &Reszeredmenyek,
    forras: &Arc<RgbImage>,
    lanc: &str,
    crop: Option<&str>,
    arany: f64,
) -> Option<Szamolt> {
    szamol(tar, forras, lanc, crop, arany, &|| false)
}

/// A megnyitott kép a mentett láncával, és ha valami nem került rá, az üzenet. A közös
/// részeredmény-tárból számol, így a megnyitás utáni első új effekt már csak egy lépés (#658).
pub(crate) fn megnyitott_kep(
    elonezet: &crate::szerkeszto::Elonezet,
    lanc: &str,
    crop: Option<&str>,
) -> (RgbImage, Option<String>) {
    let szamolt = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        szamol_vegig(&teljes(), &elonezet.kep, lanc, crop, elonezet.arany)
    }));
    match szamolt {
        Ok(Some(szamolt)) => ((*szamolt.kep).clone(), szamolt.figyelmeztetes),
        Ok(None) => ((*elonezet.kep).clone(), None),
        Err(_) => {
            crate::naplo("szerkesztési előnézet: a számolás váratlanul leállt");
            ((*elonezet.kep).clone(), Some(OSSZEOMLOTT.to_owned()))
        }
    }
}

/// A képre nem került lépések és a láncolvasó vágása egy mondatban; `None`, ha minden rákerült.
pub(crate) fn figyelmeztetes(kimaradt: &[Kimaradt], elvagva: Option<&str>) -> Option<String> {
    let mut reszek = Vec::new();
    if !kimaradt.is_empty() {
        let tetelek: Vec<String> = kimaradt
            .iter()
            .map(|lepes| {
                format!(
                    "{} ({})",
                    crate::szerkeszto::muvelet_neve(&lepes.nev),
                    lepes.ok
                )
            })
            .collect();
        reszek.push(format!("nem került a képre: {}", tetelek.join("; ")));
    }
    if let Some(ok) = elvagva {
        reszek.push(format!("a lánc vége nem került a képre, {ok}"));
    }
    (!reszek.is_empty()).then(|| reszek.join("; "))
}

#[cfg(test)]
mod tesztek {
    use super::teljes_felbontast_ker;

    /// Mind a tizenkilenc `fullres` szűrő, a `.picasa.ini`-ben írt alakjában.
    #[test]
    fn a_teljes_felbontasu_szurok_lancat_ismeri_fel_716() {
        for nev in [
            "Cinemascope",
            "Comicize",
            "CrossProcess",
            "DropShadow",
            "FocalZoom",
            "glow2",
            "grain2",
            "HDR",
            "HeatMap",
            "Holga",
            "Lomo",
            "Neon",
            "Orton",
            "PencilSketch",
            "PicnikFocalPixelate",
            "PicnikGrain",
            "Pixelate",
            "QuantizePalette",
            "unsharp2",
        ] {
            assert!(
                teljes_felbontast_ker(&format!("Invert=1;{nev}=1;"), None),
                "{nev}"
            );
        }
        assert!(!teljes_felbontast_ker(
            "Invert=1;bw=1;fill=1,0.500000;",
            None
        ));
    }
}
