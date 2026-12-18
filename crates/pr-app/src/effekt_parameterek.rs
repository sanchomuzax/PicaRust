//! A szerkesztő paraméteres effektjeinek leírói a PicasaPy katalógusa alapján.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Fajta {
    Csuszka,
    Jelolo,
    Szin,
    Puck,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TartomanyKeplet {
    Nincs,
    KisebbikFele,
    MagassagHatoda,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AlapertekKeplet {
    Nincs,
    TartomanyKozepen,
    KisebbikTizede,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ParamLeiras {
    pub(crate) kulcs: &'static str,
    pub(crate) felirat: &'static str,
    pub(crate) fajta: Fajta,
    pub(crate) minimum: f64,
    pub(crate) maximum: f64,
    pub(crate) alap: f64,
    pub(crate) lepes: f64,
    pub(crate) szin: &'static str,
    pub(crate) tartomany_keplet: TartomanyKeplet,
    pub(crate) alap_keplet: AlapertekKeplet,
}

const fn csuszka(
    kulcs: &'static str,
    felirat: &'static str,
    min: f64,
    max: f64,
    alap: f64,
    lepes: f64,
) -> ParamLeiras {
    ParamLeiras {
        kulcs,
        felirat,
        fajta: Fajta::Csuszka,
        minimum: min,
        maximum: max,
        alap,
        lepes,
        szin: "#000000",
        tartomany_keplet: TartomanyKeplet::Nincs,
        alap_keplet: AlapertekKeplet::Nincs,
    }
}

const fn dinamikus(
    mut leiras: ParamLeiras,
    tartomany: TartomanyKeplet,
    alap_keplet: AlapertekKeplet,
) -> ParamLeiras {
    leiras.tartomany_keplet = tartomany;
    leiras.alap_keplet = alap_keplet;
    leiras
}

const fn jelolo(kulcs: &'static str, felirat: &'static str, alap: bool) -> ParamLeiras {
    ParamLeiras {
        kulcs,
        felirat,
        fajta: Fajta::Jelolo,
        minimum: 0.0,
        maximum: 1.0,
        alap: if alap { 1.0 } else { 0.0 },
        lepes: 1.0,
        szin: "#000000",
        tartomany_keplet: TartomanyKeplet::Nincs,
        alap_keplet: AlapertekKeplet::Nincs,
    }
}

const fn szin(kulcs: &'static str, felirat: &'static str, alap: &'static str) -> ParamLeiras {
    ParamLeiras {
        kulcs,
        felirat,
        fajta: Fajta::Szin,
        minimum: 0.0,
        maximum: 1.0,
        alap: 0.0,
        lepes: 1.0,
        szin: alap,
        tartomany_keplet: TartomanyKeplet::Nincs,
        alap_keplet: AlapertekKeplet::Nincs,
    }
}

const fn puck(kulcs: &'static str, felirat: &'static str) -> ParamLeiras {
    ParamLeiras {
        kulcs,
        felirat,
        fajta: Fajta::Puck,
        minimum: 0.0,
        maximum: 1.0,
        alap: 0.5,
        lepes: 0.01,
        szin: "#000000",
        tartomany_keplet: TartomanyKeplet::Nincs,
        alap_keplet: AlapertekKeplet::Nincs,
    }
}

const UN: &[ParamLeiras] = &[csuszka("amount", "Mennyiség", 0.0, 3.0, 0.6, 0.05)];
const UN_REGI: &[ParamLeiras] = &[csuszka("amount", "Mennyiség", 0.0, 1.0, 0.6, 0.05)];
const GRAIN: &[ParamLeiras] = &[
    csuszka("grain", "Szemcsésség", 0.0, 50.0, 10.0, 1.0),
    jelolo("lighten", "Világosítás", false),
];
const TINT: &[ParamLeiras] = &[
    csuszka("fade", "Fokozat", 0.0, 100.0, 0.0, 1.0),
    szin("color", "Tinta színe", "#80cfff"),
];
const TINT_REGI: &[ParamLeiras] = &[
    csuszka("preserve", "Színek megőrzése", -1.0, 255.0, 0.5, 0.01),
    szin("color", "Színválasztás", "#ffffff"),
];
const SAT: &[ParamLeiras] = &[csuszka(
    "saturation",
    "Telítettség",
    -1.0,
    1.0,
    0.1618,
    0.01,
)];
const GLOW: &[ParamLeiras] = &[
    csuszka("intensity", "Intenzitás", 0.0, 1.0, 0.65, 0.01),
    csuszka("radius", "Sugár", 0.0, 100.0, 3.0, 1.0),
];
const RADBLUR: &[ParamLeiras] = &[
    csuszka("x", "Középpont X", 0.0, 1.0, 0.5, 0.01),
    csuszka("y", "Középpont Y", 0.0, 1.0, 0.5, 0.01),
    csuszka("size", "Méret", -1.0, 1.0, 0.0, 0.01),
    csuszka("amount", "Mennyiség", -1.0, 1.0, 0.0, 0.01),
];
const RASAT: &[ParamLeiras] = &[
    csuszka("x", "Középpont X", 0.0, 1.0, 0.5, 0.01),
    csuszka("y", "Középpont Y", 0.0, 1.0, 0.5, 0.01),
    csuszka("radius", "Méret", -1.0, 1.0, 0.0, 0.01),
    csuszka("sharpness", "Élesség", 0.0, 1.0, 0.5, 0.01),
];
const DIR_TINT: &[ParamLeiras] = &[
    csuszka("x", "Középpont X", 0.0, 1.0, 0.5, 0.01),
    csuszka("y", "Középpont Y", 0.0, 1.0, 0.5, 0.01),
    csuszka("gradient", "Lágy perem", 0.0, 1.0, 0.25, 0.01),
    csuszka("shade", "Árnyék", 0.0, 1.0, 0.25, 0.01),
    szin("color", "Színválasztás", "#ffffff"),
];
const RADTINT: &[ParamLeiras] = &[
    csuszka("x", "Középpont X", 0.0, 1.0, 0.5, 0.01),
    csuszka("y", "Középpont Y", 0.0, 1.0, 0.5, 0.01),
    csuszka("gradient", "Lágy perem", 0.0, 1.0, 0.25, 0.01),
    szin("color", "Színválasztás", "#ffffff"),
];
const FADE: &[ParamLeiras] = &[csuszka("fade", "Fokozat", 0.0, 100.0, 0.0, 1.0)];
const LOMO: &[ParamLeiras] = &[
    csuszka("blur", "Élhomályosítás", 0.0, 100.0, 50.0, 1.0),
    csuszka("fade", "Fokozat", 0.0, 100.0, 0.0, 1.0),
];
const HOLGA: &[ParamLeiras] = &[
    csuszka("blur", "Élhomályosítás", 0.0, 100.0, 70.0, 1.0),
    csuszka("grain", "Szemcsésség", 0.0, 100.0, 30.0, 1.0),
    csuszka("fade", "Fokozat", 0.0, 100.0, 0.0, 1.0),
];
const HDR: &[ParamLeiras] = &[
    csuszka("radius", "Sugár", 1.3, 80.0, 20.0, 0.1),
    csuszka("contrast", "Erősség", 1.0, 7.0, 3.0, 0.1),
    csuszka("fade", "Fokozat", 0.0, 100.0, 0.0, 1.0),
];
const ORTON: &[ParamLeiras] = &[
    csuszka("bloom", "Hamvasság", 0.0, 50.0, 25.0, 1.0),
    csuszka("brightness", "Fényerő", 0.0, 100.0, 50.0, 1.0),
    csuszka("fade", "Fokozat", 0.0, 100.0, 0.0, 1.0),
];
const SIXTIES: &[ParamLeiras] = &[
    csuszka("fade", "Fokozat", 0.0, 100.0, 20.0, 1.0),
    szin("outer_color", "Háttérszín", "#ffffff"),
    jelolo("rounded", "Sarkok lekerekítése", true),
];
const HEATMAP: &[ParamLeiras] = &[
    csuszka("hue", "Színezet", -180.0, 180.0, 0.0, 1.0),
    csuszka("fade", "Fokozat", 0.0, 100.0, 0.0, 1.0),
];
const NIGHTVISION: &[ParamLeiras] = &[
    csuszka("brightness", "Fényerő", -50.0, 50.0, 0.0, 1.0),
    csuszka("contrast", "Kontraszt", -50.0, 50.0, 0.0, 1.0),
    csuszka("fade", "Fokozat", 0.0, 100.0, 0.0, 1.0),
];
const QUANTIZE: &[ParamLeiras] = &[
    csuszka("steps", "Színek száma", 2.0, 30.0, 8.0, 1.0),
    csuszka("smoothing", "Részletek", 0.0, 100.0, 80.0, 1.0),
    csuszka("fade", "Fokozat", 0.0, 100.0, 0.0, 1.0),
];
const TWOTONE: &[ParamLeiras] = &[
    csuszka("brightness", "Fényerő", -95.0, 95.0, 0.0, 1.0),
    csuszka("contrast", "Kontraszt", 0.0, 100.0, 20.0, 1.0),
    csuszka("fade", "Fokozat", 0.0, 100.0, 0.0, 1.0),
    szin("black_color", "Első szín", "#004488"),
    szin("white_color", "Második szín", "#ffff00"),
];
const BOOST: &[ParamLeiras] = &[csuszka("strength", "Erősség", 0.0, 100.0, 50.0, 1.0)];
const SOFTEN: &[ParamLeiras] = &[
    csuszka("impact", "Lágyítás", 0.0, 100.0, 50.0, 1.0),
    csuszka("fade", "Fokozat", 0.0, 100.0, 50.0, 1.0),
];
const FOCALZOOM: &[ParamLeiras] = &[
    csuszka("x", "Középpont X", 0.0, 1.0, 0.5, 0.01),
    csuszka("y", "Középpont Y", 0.0, 1.0, 0.5, 0.01),
    csuszka("impact", "Suhanás", 1.0, 100.0, 50.0, 1.0),
    dinamikus(
        csuszka("radius", "Fókuszméret", 10.0, 100.0, 50.0, 1.0),
        TartomanyKeplet::KisebbikFele,
        AlapertekKeplet::TartomanyKozepen,
    ),
    csuszka("hardness", "Élkeménység", 0.0, 100.0, 50.0, 1.0),
    csuszka("fade", "Fokozat", 0.0, 100.0, 0.0, 1.0),
];
const FOCALPIXEL: &[ParamLeiras] = &[
    csuszka("x", "Középpont X", 0.0, 1.0, 0.5, 0.01),
    csuszka("y", "Középpont Y", 0.0, 1.0, 0.5, 0.01),
    csuszka("impact", "Hatás", 2.0, 100.0, 20.0, 1.0),
    dinamikus(
        csuszka("radius", "Sugár", 10.0, 100.0, 50.0, 1.0),
        TartomanyKeplet::KisebbikFele,
        AlapertekKeplet::TartomanyKozepen,
    ),
    csuszka("hardness", "Élkeménység", 0.0, 100.0, 50.0, 1.0),
    csuszka("fade", "Fokozat", 0.0, 100.0, 0.0, 1.0),
    jelolo("reverse", "Megfordítás", false),
];
const PENCIL: &[ParamLeiras] = &[
    csuszka("radius", "Sugár", 1.3, 5.0, 2.0, 0.5),
    csuszka("strength", "Erősség", 0.0, 200.0, 100.0, 1.0),
    csuszka("fade", "Fokozat", 0.0, 100.0, 0.0, 1.0),
];
const NEON: &[ParamLeiras] = &[
    csuszka("fade", "Fokozat", 0.0, 100.0, 0.0, 1.0),
    szin("color", "Neonszín", "#ff0000"),
];
const COMIC: &[ParamLeiras] = &[
    csuszka("blur_xy", "Színes ecset", 0.0, 100.0, 20.0, 1.0),
    csuszka("dot_contrast", "Pontsűrűség", 0.0, 100.0, 50.0, 1.0),
    csuszka("dot_fade", "Ponthalványítás", 0.0, 100.0, 50.0, 1.0),
];
const BORDER: &[ParamLeiras] = &[
    csuszka("outer_thickness", "Külső keret", 0.0, 100.0, 20.0, 1.0),
    csuszka("inner_thickness", "Belső keret", 0.0, 100.0, 5.0, 1.0),
    dinamikus(
        csuszka("corner_radius", "Sarok sugara", 0.0, 0.0, 0.0, 1.0),
        TartomanyKeplet::KisebbikFele,
        AlapertekKeplet::Nincs,
    ),
    szin("outer_color", "Külső szín", "#000000"),
    szin("inner_color", "Belső szín", "#ffffff"),
    dinamikus(
        csuszka("caption_height", "Képfelirat magassága", 0.0, 0.0, 0.0, 1.0),
        TartomanyKeplet::MagassagHatoda,
        AlapertekKeplet::Nincs,
    ),
];
const DROPSHADOW: &[ParamLeiras] = &[
    csuszka("distance", "Távolság", 0.0, 30.0, 4.0, 1.0),
    csuszka("angle", "Szög", 0.0, 360.0, 90.0, 1.0),
    csuszka("blur", "Méret", 0.0, 100.0, 10.0, 1.0),
    szin("shadow_color", "Árnyékszín", "#000000"),
    szin("background_color", "Háttérszín", "#ffffff"),
    csuszka("fade", "Fokozat", 0.0, 100.0, 30.0, 1.0),
];
const MUSEUM: &[ParamLeiras] = &[
    csuszka("outer_thickness", "Külső keret", 0.0, 100.0, 25.0, 1.0),
    csuszka("inner_thickness", "Belső keret", 0.0, 100.0, 40.0, 1.0),
    szin("outer_color", "Külső szín", "#1a0e03"),
    szin("inner_color", "Belső szín", "#f0eae4"),
];
const POLAROID: &[ParamLeiras] = &[
    csuszka("rotate", "Forgatás", -10.0, 10.0, 5.0, 0.5),
    szin("outer_color", "Háttérszín", "#e2e2e2"),
];
const PIXELATE: &[ParamLeiras] = &[
    csuszka("impact", "Képpontméret", 2.0, 150.0, 20.0, 1.0),
    csuszka("blend_mode", "Keverési mód", 0.0, 9.0, 9.0, 1.0),
    csuszka("fade", "Fokozat", 0.0, 100.0, 0.0, 1.0),
];
const VIGNETTE: &[ParamLeiras] = &[
    csuszka("blur", "Méret", 0.0, 50.0, 35.0, 1.0),
    csuszka("strength", "Erősség", 1.0, 2.0, 1.4, 0.05),
    csuszka("fade", "Fokozat", 0.0, 100.0, 0.0, 1.0),
    szin("color", "Vignetta színe", "#000000"),
];
const MATTE: &[ParamLeiras] = &[
    csuszka("blur", "Méret", 0.0, 50.0, 40.0, 1.0),
    csuszka("strength", "Erősség", 1.0, 2.0, 1.2, 0.05),
    csuszka("fade", "Fokozat", 0.0, 100.0, 0.0, 1.0),
    szin("color", "Matt szín", "#ffffff"),
];
const LOCAL: &[ParamLeiras] = &[
    csuszka("radius", "Sugár", 1.3, 40.0, 15.0, 0.1),
    csuszka("contrast", "Kontraszt", 1.0, 3.0, 1.5, 0.1),
];
const ROUND: &[ParamLeiras] = &[
    dinamikus(
        csuszka("corner_radius", "Sarok sugara", 0.0, 0.0, 0.0, 1.0),
        TartomanyKeplet::KisebbikFele,
        AlapertekKeplet::KisebbikTizede,
    ),
    szin("outer_color", "Háttérszín", "#ffffff"),
];
const LINBLUR: &[ParamLeiras] = &[
    puck("x", ""),
    puck("y", ""),
    csuszka("slider_0", "Mennyiség", 0.0, 10.0, 2.0, 0.01),
];
const IRANYITOTT: &[ParamLeiras] = &[
    csuszka("slider_0", "Balról jobbra", -1.0, 1.0, 0.0, 0.01),
    csuszka("slider_1", "Felülről lefelé", -1.0, 1.0, 0.0, 0.01),
];
const TRIPLE: &[ParamLeiras] = &[
    csuszka("slider_0", "Fényesség", -1.0, 1.0, 0.0, 0.01),
    csuszka("slider_1", "Kontraszt", -0.5, 0.5, 0.0, 0.01),
    csuszka("slider_2", "Derítőfény", 0.0, 1.0, 0.0, 0.01),
];
const TRIPLE2: &[ParamLeiras] = &[
    csuszka("slider_0", "Derítőfény", 0.0, 1.0, 0.0, 0.01),
    csuszka("slider_1", "Feketepont", 0.0, 1.0, 0.0, 0.01),
    csuszka("slider_2", "Fehérpont", 0.0, 1.0, 1.0, 0.01),
];
const TRIPLE3: &[ParamLeiras] = &[
    csuszka("slider_0", "Derítőfény", 0.0, 1.0, 0.0, 0.01),
    csuszka("slider_1", "Kiemelések", 0.0, 0.48, 0.0, 0.01),
    csuszka("slider_2", "Árnyékok", 0.0, 0.48, 0.0, 0.01),
];
const COLORFIX: &[ParamLeiras] = &[
    csuszka("temperature", "Színhőmérséklet", -0.5, 0.5, 0.125, 0.01),
    szin("whitepoint", "Színválasztás", "#ffffff"),
];
const WHITEPT: &[ParamLeiras] = &[szin("whitepoint", "Színválasztás", "#ffffff")];
const ANSEL: &[ParamLeiras] = &[szin("color", "Színválasztás", "#ffffff")];
const SHADOW: &[ParamLeiras] = &[
    csuszka("slider_0", "Sugár", 0.0, 1.0, 0.0, 0.01),
    csuszka("slider_1", "Árnyék %", 0.0, 1.0, 0.0, 0.01),
    csuszka("slider_2", "Kiemelés %", 0.0, 1.0, 0.0, 0.01),
];
const GAMMA: &[ParamLeiras] = &[csuszka("slider_0", "Szint", -1.0, 1.0, 0.1618, 0.01)];
const CONTRAST: &[ParamLeiras] = &[csuszka("slider_0", "Kontraszt", -0.5, 0.5, 0.1, 0.01)];
const COLORTEMP: &[ParamLeiras] = &[
    csuszka("slider_0", "Hidegtől a melegig", -0.5, 0.5, 0.125, 0.01),
    csuszka("slider_1", "Fehérváltás", 0.0, 1.0, 0.0, 0.01),
];
const BLUR: &[ParamLeiras] = &[csuszka("slider_0", "Küszöbérték", -0.5, 0.5, 0.1, 0.01)];
const BACKLIGHT: &[ParamLeiras] = &[csuszka("slider_0", "Mennyiség", 0.0, 1.0, 0.25, 0.01)];
const RAINBOW: &[ParamLeiras] = &[csuszka("slider_0", "Position", 0.0, 256.0, 0.0, 0.01)];

pub(crate) fn parameterek(kulcs: &str) -> &'static [ParamLeiras] {
    match kulcs.to_ascii_lowercase().as_str() {
        "unsharp2" => UN,
        "unsharp" => UN_REGI,
        "picnikgrain" => GRAIN,
        "picniktint" => TINT,
        "tint" => TINT_REGI,
        "sat" => SAT,
        "glow2" | "glow" => GLOW,
        "radblur" => RADBLUR,
        "radsat" => RASAT,
        "dir_tint" => DIR_TINT,
        "radtint" => RADTINT,
        "ir" => FADE,
        "lomo" => LOMO,
        "holga" => HOLGA,
        "hdr" => HDR,
        "orton" => ORTON,
        "sixties" => SIXTIES,
        "heatmap" => HEATMAP,
        "nightvision" => NIGHTVISION,
        "crossprocess" => FADE,
        "quantizepalette" => QUANTIZE,
        "twotone" => TWOTONE,
        "boost" => BOOST,
        "soften" => SOFTEN,
        "focalzoom" => FOCALZOOM,
        "picnikfocalpixelate" => FOCALPIXEL,
        "pencilsketch" => PENCIL,
        "neon" => NEON,
        "comicize" => COMIC,
        "border" => BORDER,
        "dropshadow" => DROPSHADOW,
        "museummatte" => MUSEUM,
        "polaroid" => POLAROID,
        "pixelate" => PIXELATE,
        "vignette" => VIGNETTE,
        "matte" => MATTE,
        "localcontrast" => LOCAL,
        "roundededges" => ROUND,
        "linblur" => LINBLUR,
        "dir_sat" | "dir_brite" | "dir_sharp" => IRANYITOTT,
        "triple" => TRIPLE,
        "triple2" => TRIPLE2,
        "triple3" => TRIPLE3,
        "colorfix" => COLORFIX,
        "whitept" => WHITEPT,
        "ansel" => ANSEL,
        "shadow" => SHADOW,
        "gamma" => GAMMA,
        "contrast" => CONTRAST,
        "colortemp" => COLORTEMP,
        "blur" => BLUR,
        "backlight" => BACKLIGHT,
        "rainbow" => RAINBOW,
        _ => &[],
    }
}

pub(crate) fn parameterezheto(kulcs: &str) -> bool {
    !parameterek(kulcs).is_empty()
}

pub(crate) fn dinamikus_szin_alpha(kulcs: &str) -> &'static str {
    if matches!(
        kulcs.to_ascii_lowercase().as_str(),
        "tint" | "ansel" | "dir_tint" | "radtint" | "colorfix" | "whitept"
    ) {
        "ff"
    } else {
        "00"
    }
}

#[cfg(test)]
mod tesztek {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};
    use std::sync::Arc;

    fn picasapy_katalogus() -> Result<BTreeMap<String, Vec<&'static str>>, String> {
        include_str!("../referencia/picasapy-effekt-param/katalogus.tsv")
            .lines()
            .filter(|sor| !sor.starts_with('#') && !sor.is_empty())
            .map(|sor| {
                let oszlopok: Vec<_> = sor.splitn(5, '\t').collect();
                if oszlopok.len() != 5 {
                    return Err(format!("hibás PicasaPy-katalógussor: {sor}"));
                }
                Ok((oszlopok[0].to_owned(), oszlopok))
            })
            .collect()
    }

    fn f64_mezo(mezo: &str, nev: &str) -> Result<f64, String> {
        mezo.parse::<f64>()
            .map_err(|hiba| format!("{nev}: érvénytelen PicasaPy-szám `{mezo}`: {hiba}"))
    }

    fn kozel(nev: &str, tenyleges: f64, vart: f64) {
        assert!(
            (tenyleges - vart).abs() < 1e-9,
            "{nev}: Rust {tenyleges}, PicasaPy {vart}"
        );
    }

    #[test]
    fn a_picasapy_alapertelmezesei_es_hatarai_egyeznek() {
        let holga = parameterek("holga");
        assert_eq!(
            (
                holga.len(),
                holga[0].minimum,
                holga[0].maximum,
                holga[0].alap
            ),
            (3, 0.0, 100.0, 70.0)
        );
        assert_eq!(holga[0].felirat, "Élhomályosítás");
        let focal = parameterek("focalzoom");
        assert_eq!(focal.len(), 6);
        assert_eq!(focal[3].tartomany_keplet, TartomanyKeplet::KisebbikFele);
        assert_eq!(parameterek("sepia").len(), 0);
        assert!(parameterezheto("picnikfocalpixelate"));
        assert_eq!(parameterek("tint")[0].felirat, "Színek megőrzése");
        assert_eq!(parameterek("border")[0].felirat, "Külső keret");
        assert_eq!(parameterek("linblur")[2].felirat, "Mennyiség");
        assert_eq!(parameterek("dir_sat")[0].felirat, "Balról jobbra");
        assert_eq!(parameterek("triple")[1].felirat, "Kontraszt");
        assert_eq!(parameterek("shadow")[0].felirat, "Sugár");
        assert_eq!(parameterek("blur")[0].felirat, "Küszöbérték");
        assert_eq!(parameterek("backlight")[0].alap, 0.25);
        assert_eq!(parameterek("rainbow")[0].maximum, 256.0);
        assert_eq!(parameterek("ansel")[0].szin, "#ffffff");
    }

    #[test]
    fn minden_effekt_katalogusa_es_csempekapuja_a_picasapy_futasaval_egyezik() -> Result<(), String>
    {
        let referencia = picasapy_katalogus()?;
        let meret = (1200.0_f64, 900.0_f64);
        let mut szerkeszto = crate::szerkeszto::Szerkeszto::betolt(1, String::new());
        assert!(szerkeszto.kep_betoltve(
            1,
            String::new(),
            Arc::new(image::RgbImage::new(meret.0 as u32, meret.1 as u32))
        ));
        let rust_csempek: BTreeSet<_> = (2..=5)
            .flat_map(crate::effekt_katalogus::ful_csempei)
            .flat_map(|csempe| {
                std::iter::once(csempe.alap.kulcs)
                    .chain(csempe.shift.as_ref().map(|valtozat| valtozat.kulcs))
            })
            .collect();
        let picasapy_csempek: BTreeSet<_> = referencia
            .values()
            .filter(|oszlopok| oszlopok[1] == "1")
            .map(|oszlopok| oszlopok[0])
            .collect();
        assert_eq!(
            rust_csempek, picasapy_csempek,
            "a látható effektcsempék készlete"
        );
        let picasapy_szinkerek = BTreeSet::from([
            "ansel", "colorfix", "dir_tint", "radtint", "tint", "whitept",
        ]);
        let rust_szinkerek: BTreeSet<_> = referencia
            .keys()
            .filter(|nev| dinamikus_szin_alpha(nev) == "ff")
            .map(String::as_str)
            .collect();
        assert_eq!(
            rust_szinkerek, picasapy_szinkerek,
            "PicasaPy LEGACY_COLORWHEEL_EFFECTS"
        );

        for (nev, oszlopok) in &referencia {
            let vart_parameterek: Vec<_> = oszlopok[4]
                .split(';')
                .filter(|sor| !sor.is_empty())
                .collect();
            assert_eq!(
                parameterezheto(nev),
                oszlopok[2] == "1",
                "{nev}: a panelnyitási kapu"
            );
            let tenyleges = parameterek(nev);
            assert_eq!(
                tenyleges.len(),
                vart_parameterek.len(),
                "{nev}: vezérlők száma"
            );
            for (index, (tenyleges, vart)) in
                tenyleges.iter().zip(vart_parameterek.iter()).enumerate()
            {
                let mezo: Vec<_> = vart.split('|').collect();
                assert_eq!(mezo.len(), 10, "{nev}[{index}]: hibás referencia");
                assert_eq!(tenyleges.kulcs, mezo[0], "{nev}[{index}]: kulcs");
                assert_eq!(tenyleges.felirat, mezo[1], "{nev}[{index}]: felirat");
                let fajta = match tenyleges.fajta {
                    Fajta::Csuszka => "slider",
                    Fajta::Jelolo => "checkbox",
                    Fajta::Szin => "color",
                    Fajta::Puck => "puck",
                };
                assert_eq!(fajta, mezo[2], "{nev}[{index}]: vezérlőfajta");
                kozel(nev, tenyleges.minimum, f64_mezo(mezo[3], nev)?);
                let vart_max = f64_mezo(mezo[4], nev)?;
                let vart_alap = f64_mezo(mezo[5], nev)?;
                assert!(
                    vart_max.is_finite() && vart_alap.is_finite(),
                    "{nev}[{index}]: véges katalógusérték"
                );
                kozel(
                    &format!("{nev}[{index}] lépés"),
                    tenyleges.lepes,
                    f64_mezo(mezo[6], nev)?,
                );
                assert_eq!(tenyleges.szin, mezo[7], "{nev}[{index}]: szín");
                let max_keplet = match tenyleges.tartomany_keplet {
                    TartomanyKeplet::Nincs => "",
                    TartomanyKeplet::KisebbikFele => "half_min_wh",
                    TartomanyKeplet::MagassagHatoda => "sixth_h",
                };
                let alap_keplet = match tenyleges.alap_keplet {
                    AlapertekKeplet::Nincs => "",
                    AlapertekKeplet::TartomanyKozepen => "tartomany_kozepe",
                    AlapertekKeplet::KisebbikTizede => "tenth_min_wh",
                };
                assert_eq!(max_keplet, mezo[8], "{nev}[{index}]: max képlet");
                assert_eq!(alap_keplet, mezo[9], "{nev}[{index}]: alap képlet");
            }
            if !tenyleges.is_empty() {
                assert!(
                    szerkeszto.effekt_piszkozat_kezdese(nev, &format!("{nev}=1")),
                    "{nev}: a valódi képméretű paraméterpiszkozat indul"
                );
                let feloldott = szerkeszto.effekt_piszkozat_parameterei();
                for (index, (adat, vart)) in
                    feloldott.iter().zip(vart_parameterek.iter()).enumerate()
                {
                    let mezo: Vec<_> = vart.split('|').collect();
                    let minimum = f64_mezo(mezo[3], nev)?;
                    let maximum = match mezo[8] {
                        "half_min_wh" => meret.0.min(meret.1) / 2.0,
                        "sixth_h" => meret.1 / 6.0,
                        "" => f64_mezo(mezo[4], nev)?,
                        keplet => {
                            return Err(format!("{nev}[{index}]: ismeretlen max képlet {keplet}"))
                        }
                    };
                    let alap = match mezo[9] {
                        "tartomany_kozepe" => (maximum - minimum) / 2.0 + minimum,
                        "tenth_min_wh" => meret.0.min(meret.1) / 10.0,
                        "" => f64_mezo(mezo[5], nev)?,
                        keplet => {
                            return Err(format!("{nev}[{index}]: ismeretlen alap képlet {keplet}"))
                        }
                    };
                    kozel(
                        &format!("{nev}[{index}] piszkozat minimum"),
                        adat.minimum,
                        minimum,
                    );
                    kozel(
                        &format!("{nev}[{index}] piszkozat maximum"),
                        adat.maximum,
                        maximum,
                    );
                    kozel(&format!("{nev}[{index}] piszkozat alap"), adat.szam, alap);
                    kozel(
                        &format!("{nev}[{index}] piszkozat lépés"),
                        adat.lepes,
                        f64_mezo(mezo[6], nev)?,
                    );
                    assert_eq!(
                        adat.kulcs, tenyleges[index].kulcs,
                        "{nev}[{index}]: piszkozat kulcs"
                    );
                    assert_eq!(
                        adat.felirat, tenyleges[index].felirat,
                        "{nev}[{index}]: piszkozat felirat"
                    );
                    if tenyleges[index].fajta == Fajta::Szin {
                        assert_eq!(
                            adat.szin, tenyleges[index].szin,
                            "{nev}[{index}]: piszkozat szín"
                        );
                    }
                }
                let _ = szerkeszto.effekt_piszkozat_megse();
            }
        }
        for nev in rust_csempek {
            assert!(
                referencia.contains_key(nev),
                "{nev}: hiányzik a PicasaPy-katalógusból"
            );
        }
        Ok(())
    }
}
