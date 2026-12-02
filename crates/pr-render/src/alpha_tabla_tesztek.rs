use crate::{
    alpha_utan_munkas, effektek, lanc, ALPHA_FADE_BLENDERS, ALPHA_NO_WORKER_OPS,
    ALPHA_SOURCE_PRESERVING_WORKERS, ALPHA_WORKER_OUTPUTS,
};
use image::{Rgb, RgbImage};
use std::collections::{HashMap, HashSet};

// Előállító parancs, ahol PICASAPY_ROOT a PicasaPy forrás gyökere.
// A kimenet a teljes keményen kódolt táblát állítja elő.
// ```text
// PYTHONPATH="$PICASAPY_ROOT/src" PYTHONDONTWRITEBYTECODE=1 python3 - > .tmp/alpha_tabla.txt <<'PY'
// import logging
// import sys
// import numpy as np
// from picasapy.ini.filter_registry import CANONICAL_FILTER_NAMES
// from picasapy.ini.filters import parse_filters
// from picasapy.render.chain import (
//     _ALPHA_FADE_BLENDERS,
//     _ALPHA_NO_WORKER_OPS,
//     _ALPHA_SOURCE_PRESERVING_WORKERS,
//     _ALPHA_WORKER_OUTPUTS,
//     apply_filters,
// )
// logging.disable(logging.CRITICAL)
// canon = {n.casefold(): n for n in CANONICAL_FILTER_NAMES}
// canon["desat"] = "desat"
// img = np.empty((7, 9, 3), dtype=np.uint8)
// for y in range(7):
//     for x in range(9):
//         img[y, x] = [(67*x + 29*y + 11) % 256, (17*x + 83*y + 37) % 256, (113*x + 41*y + 73) % 256]
// special = {
//     "dir_tint": "dir_tint=1,0.5,0.5,0.5,0.5,ff0000;",
//     "dropshadow": "DropShadow=1,4,90,10,000000,123456,30;",
//     "fill": "fill=1,10;",
//     "polaroid": "Polaroid=1,5,123456;",
//     "rainbow": "rainbow=1,0;",
//     "sat": "sat=1,50;",
//     "tint": "tint=1,50,ff0000;",
//     "tilt": "tilt=1,0,0;",
//     "border": "Border=1,2,1,0,123456,654321,0;",
//     "roundededges": "RoundedEdges=1,10,123456;",
// }
// def measure(chain):
//     rep = apply_filters(img.copy(), tuple(parse_filters(f"{chain}PicnikGrain=1,10,1;")))
//     return 0 if bool(np.all(rep.image == 255)) else 255
// sorok = []
// for name in sorted(_ALPHA_WORKER_OUTPUTS):
//     op_str = special.get(name, f"{canon[name]}=1;")
//     chain = f"blur=1,0.5;{op_str}"
//     sorok.append(f"worker|{name}|{chain}|{measure(chain)}")
// for name, idx in sorted(_ALPHA_FADE_BLENDERS.items()):
//     cname = canon[name]
//     for fade in (50, 100):
//         if name == "picnikfocalpixelate": params = ["1", "0.5", "0.5", "20", "30", "40", str(fade), "0"]
//         elif name == "focalzoom": params = ["1", "0.5", "0.5", "40", "30", "20", str(fade)]
//         elif name == "matte": params = ["1", "40", "1.2", str(fade), "123456"]
//         elif name == "neon": params = ["1", str(fade), "ff0000"]
//         elif name == "picniktint": params = ["1", str(fade), "80cfff"]
//         elif name == "pixelate": params = ["1", "20", "9", str(fade)]
//         elif name == "soften": params = ["1", "25", str(fade)]
//         elif name in ("hdr", "localcontrast", "pencilsketch"): params = ["1", "5", "3", str(fade)]
//         elif name == "vignette": params = ["1", "35", "1.4", str(fade), "000000"]
//         elif name == "quantizepalette": params = ["1", "8", "80", str(fade)]
//         elif name == "twotone": params = ["1", "10", "10", str(fade), "004488", "ffff00"]
//         else:
//             params = ["1"] + ["10"] * (idx + 1)
//             params[idx + 1] = str(fade)
//         chain = f"blur=1,0.5;{cname}={','.join(params)};"
//         sorok.append(f"fade_{fade}|{name}|{chain}|{measure(chain)}")
// for name in sorted(_ALPHA_SOURCE_PRESERVING_WORKERS):
//     op_str = special.get(name, f"{canon[name]}=1;")
//     chain = f"blur=1,0.5;{op_str}"
//     sorok.append(f"preserve|{name}|{chain}|{measure(chain)}")
// for name in sorted(_ALPHA_NO_WORKER_OPS):
//     chain = f"blur=1,0.5;{canon[name]}=1;"
//     sorok.append(f"noworker|{name}|{chain}|{measure(chain)}")
// alpha_zero_workers = ("dir_brite", "dir_sharp", "dir_sat", "shadow")
// for name in alpha_zero_workers:
//     for category, prefix in (("worker_255", ""),
//                              ("worker_restored", "blur=1,0.5;warm=1;")):
//         chain = f"{prefix}{name}=1;"
//         before = 255 if not prefix else measure(prefix)
//         sorok.append(f"{category}|{name}|{chain}|{before}|{measure(chain)}")
// sys.stdout.write("\n"+"\n".join(sorok)+"\n")
// PY
// ```
const PICASAPY_ALFA_ELVARASOK: &str = r#"
worker|ansel|blur=1,0.5;ansel=1;|255
worker|autobacklight|blur=1,0.5;autobacklight=1;|255
worker|autocolor|blur=1,0.5;autocolor=1;|255
worker|autocontrast|blur=1,0.5;autocontrast=1;|255
worker|autolight|blur=1,0.5;autolight=1;|255
worker|backlight|blur=1,0.5;backlight=1;|255
worker|blur|blur=1,0.5;blur=1;|0
worker|boost|blur=1,0.5;Boost=1;|255
worker|border|blur=1,0.5;Border=1,2,1,0,123456,654321,0;|255
worker|cinemascope|blur=1,0.5;Cinemascope=1;|255
worker|colorfix|blur=1,0.5;colorfix=1;|255
worker|colortemp|blur=1,0.5;colortemp=1;|255
worker|comicize|blur=1,0.5;Comicize=1;|255
worker|contrast|blur=1,0.5;contrast=1;|255
worker|desat|blur=1,0.5;desat=1;|255
worker|dir_brite|blur=1,0.5;dir_brite=1;|0
worker|dir_sat|blur=1,0.5;dir_sat=1;|0
worker|dir_sharp|blur=1,0.5;dir_sharp=1;|0
worker|dir_tint|blur=1,0.5;dir_tint=1,0.5,0.5,0.5,0.5,ff0000;|255
worker|dropshadow|blur=1,0.5;DropShadow=1,4,90,10,000000,123456,30;|255
worker|enhance|blur=1,0.5;enhance=1;|255
worker|fill|blur=1,0.5;fill=1,10;|255
worker|finetune|blur=1,0.5;finetune=1;|255
worker|finetune2|blur=1,0.5;finetune2=1;|255
worker|glow|blur=1,0.5;glow=1;|255
worker|glow2|blur=1,0.5;glow2=1;|255
worker|grain|blur=1,0.5;grain=1;|255
worker|grain2|blur=1,0.5;grain2=1;|255
worker|linblur|blur=1,0.5;linblur=1;|255
worker|localcontrast|blur=1,0.5;LocalContrast=1;|255
worker|museummatte|blur=1,0.5;MuseumMatte=1;|255
worker|picnikgrain|blur=1,0.5;PicnikGrain=1;|255
worker|polaroid|blur=1,0.5;Polaroid=1,5,123456;|255
worker|radblur|blur=1,0.5;radblur=1;|255
worker|radsat|blur=1,0.5;radsat=1;|255
worker|rainbow|blur=1,0.5;rainbow=1,0;|255
worker|roundededges|blur=1,0.5;RoundedEdges=1,10,123456;|255
worker|sat|blur=1,0.5;sat=1,50;|255
worker|shadow|blur=1,0.5;shadow=1;|0
worker|sixties|blur=1,0.5;Sixties=1;|255
worker|tint|blur=1,0.5;tint=1,50,ff0000;|255
worker|triple|blur=1,0.5;triple=1;|255
worker|triple2|blur=1,0.5;triple2=1;|255
worker|triple3|blur=1,0.5;triple3=1;|255
worker|warm|blur=1,0.5;warm=1;|255
worker|whitept|blur=1,0.5;whitept=1;|255
fade_50|crossprocess|blur=1,0.5;CrossProcess=1,50;|255
fade_100|crossprocess|blur=1,0.5;CrossProcess=1,100;|0
fade_50|focalzoom|blur=1,0.5;FocalZoom=1,0.5,0.5,40,30,20,50;|255
fade_100|focalzoom|blur=1,0.5;FocalZoom=1,0.5,0.5,40,30,20,100;|0
fade_50|hdr|blur=1,0.5;HDR=1,5,3,50;|255
fade_100|hdr|blur=1,0.5;HDR=1,5,3,100;|0
fade_50|heatmap|blur=1,0.5;HeatMap=1,10,50;|255
fade_100|heatmap|blur=1,0.5;HeatMap=1,10,100;|0
fade_50|holga|blur=1,0.5;Holga=1,10,10,50;|255
fade_100|holga|blur=1,0.5;Holga=1,10,10,100;|0
fade_50|ir|blur=1,0.5;IR=1,50;|255
fade_100|ir|blur=1,0.5;IR=1,100;|0
fade_50|lomo|blur=1,0.5;Lomo=1,10,50;|255
fade_100|lomo|blur=1,0.5;Lomo=1,10,100;|0
fade_50|matte|blur=1,0.5;Matte=1,40,1.2,50,123456;|255
fade_100|matte|blur=1,0.5;Matte=1,40,1.2,100,123456;|0
fade_50|neon|blur=1,0.5;Neon=1,50,ff0000;|255
fade_100|neon|blur=1,0.5;Neon=1,100,ff0000;|0
fade_50|nightvision|blur=1,0.5;NightVision=1,10,10,50;|255
fade_100|nightvision|blur=1,0.5;NightVision=1,10,10,100;|0
fade_50|orton|blur=1,0.5;Orton=1,10,10,50;|255
fade_100|orton|blur=1,0.5;Orton=1,10,10,100;|0
fade_50|pencilsketch|blur=1,0.5;PencilSketch=1,5,3,50;|255
fade_100|pencilsketch|blur=1,0.5;PencilSketch=1,5,3,100;|0
fade_50|picnikfocalpixelate|blur=1,0.5;PicnikFocalPixelate=1,0.5,0.5,20,30,40,50,0;|255
fade_100|picnikfocalpixelate|blur=1,0.5;PicnikFocalPixelate=1,0.5,0.5,20,30,40,100,0;|0
fade_50|picniktint|blur=1,0.5;PicnikTint=1,50,80cfff;|255
fade_100|picniktint|blur=1,0.5;PicnikTint=1,100,80cfff;|0
fade_50|pixelate|blur=1,0.5;Pixelate=1,20,9,50;|255
fade_100|pixelate|blur=1,0.5;Pixelate=1,20,9,100;|0
fade_50|quantizepalette|blur=1,0.5;QuantizePalette=1,8,80,50;|255
fade_100|quantizepalette|blur=1,0.5;QuantizePalette=1,8,80,100;|0
fade_50|reanimatedeyecolor|blur=1,0.5;ReanimatedEyeColor=1,10,50;|255
fade_100|reanimatedeyecolor|blur=1,0.5;ReanimatedEyeColor=1,10,100;|0
fade_50|soften|blur=1,0.5;Soften=1,25,50;|255
fade_100|soften|blur=1,0.5;Soften=1,25,100;|0
fade_50|twotone|blur=1,0.5;TwoTone=1,10,10,50,004488,ffff00;|255
fade_100|twotone|blur=1,0.5;TwoTone=1,10,10,100,004488,ffff00;|0
fade_50|vignette|blur=1,0.5;Vignette=1,35,1.4,50,000000;|255
fade_100|vignette|blur=1,0.5;Vignette=1,35,1.4,100,000000;|0
preserve|bw|blur=1,0.5;bw=1;|0
preserve|gamma|blur=1,0.5;gamma=1;|0
preserve|invert|blur=1,0.5;Invert=1;|0
preserve|radtint|blur=1,0.5;radtint=1;|0
preserve|redeye|blur=1,0.5;redeye=1;|0
preserve|retouch|blur=1,0.5;retouch=1;|0
preserve|sepia|blur=1,0.5;sepia=1;|0
preserve|tilt|blur=1,0.5;tilt=1,0,0;|0
preserve|unsharp|blur=1,0.5;unsharp=1;|0
preserve|unsharp2|blur=1,0.5;unsharp2=1;|0
noworker|crop|blur=1,0.5;crop=1;|0
noworker|crop64|blur=1,0.5;crop64=1;|0
noworker|debug|blur=1,0.5;debug=1;|0
noworker|focalpixelate|blur=1,0.5;focalpixelate=1;|0
noworker|movieend|blur=1,0.5;movieend=1;|0
noworker|moviestart|blur=1,0.5;moviestart=1;|0
noworker|picnik|blur=1,0.5;picnik=1;|0
noworker|rot|blur=1,0.5;rot=1;|0
noworker|save|blur=1,0.5;save=1;|0
worker_255|dir_brite|dir_brite=1;|255|0
worker_restored|dir_brite|blur=1,0.5;warm=1;dir_brite=1;|255|0
worker_255|dir_sharp|dir_sharp=1;|255|0
worker_restored|dir_sharp|blur=1,0.5;warm=1;dir_sharp=1;|255|0
worker_255|dir_sat|dir_sat=1;|255|0
worker_restored|dir_sat|blur=1,0.5;warm=1;dir_sat=1;|255|0
worker_255|shadow|shadow=1;|255|0
worker_restored|shadow|blur=1,0.5;warm=1;shadow=1;|255|0
"#;

fn bemeneti_kep() -> RgbImage {
    RgbImage::from_fn(9, 7, |x, y| {
        Rgb([
            ((67 * x + 29 * y + 11) % 256) as u8,
            ((17 * x + 83 * y + 37) % 256) as u8,
            ((113 * x + 41 * y + 73) % 256) as u8,
        ])
    })
}

#[test]
fn lanc_alfa_tabla_minden_bejegyzesenek_fuggetlen_picasapy_elvarasa_egyezik() {
    let kep = bemeneti_kep();
    let implementalt: HashSet<&str> = effektek::JEGYZEK.iter().map(|(nev, _, _)| *nev).collect();
    let mut latott: HashMap<(&str, &str), usize> = HashMap::new();

    for sor in PICASAPY_ALFA_ELVARASOK
        .lines()
        .filter(|sor| !sor.is_empty() && !sor.starts_with('#'))
    {
        let mezok: Vec<_> = sor.split('|').collect();
        assert!(
            mezok.len() == 4 || mezok.len() == 5,
            "hibás elvárássor: {sor}"
        );
        let kategoria = mezok[0];
        let nev = mezok[1];
        let lanc_szoveg = mezok[2];
        let vart_alfa: u8 = mezok[mezok.len() - 1].parse().unwrap_or(u8::MAX);
        *latott.entry((kategoria, nev)).or_default() += 1;

        let ertelmezett = lanc::ertelmez(lanc_szoveg);
        assert_eq!(
            ertelmezett.elvagva, None,
            "a lánc el lett vágva: {lanc_szoveg}"
        );
        assert!(
            !ertelmezett.lepesek.is_empty(),
            "legalább egy lépés várható: {lanc_szoveg}"
        );
        assert_eq!(
            ertelmezett.lepesek.last().map(|lepes| lepes.nev.as_str()),
            Some(nev),
            "{lanc_szoveg}"
        );

        if mezok.len() == 5 {
            let vart_elozmeny: u8 = mezok[3].parse().unwrap_or(u8::MAX);
            let mut elozo_alfa = 255;
            for lepes in ertelmezett
                .lepesek
                .iter()
                .take(ertelmezett.lepesek.len() - 1)
            {
                elozo_alfa = alpha_utan_munkas(&lepes.nev, &lepes.parameterek, elozo_alfa);
            }
            assert_eq!(
                elozo_alfa, vart_elozmeny,
                "{kategoria}:{nev} ({lanc_szoveg})"
            );
        }

        let mut alfa = 255;
        for lepes in &ertelmezett.lepesek {
            alfa = alpha_utan_munkas(&lepes.nev, &lepes.parameterek, alfa);
        }
        assert_eq!(alfa, vart_alfa, "{kategoria}:{nev} ({lanc_szoveg})");

        if implementalt.contains(nev) {
            let proba_lanc = format!("{lanc_szoveg}PicnikGrain=1,10,1;");
            let kimenet = crate::alkalmaz(&proba_lanc, &kep);
            assert!(
                kimenet.is_ok(),
                "{kategoria}:{nev} futási hiba: {kimenet:?}"
            );
            let kimenet = kimenet.unwrap_or_default();
            let mind_feher = kimenet.pixels().all(|pixel| pixel.0 == [255, 255, 255]);
            assert_eq!(
                mind_feher,
                vart_alfa == 0,
                "{kategoria}:{nev} PicnikGrain alfa-detektálás ({proba_lanc})"
            );
        }
    }

    for &(nev, _) in ALPHA_WORKER_OUTPUTS {
        assert_eq!(
            latott.get(&("worker", nev)).copied(),
            Some(1),
            "hiányzó worker elvárás: {nev}"
        );
    }
    for &nev in &["dir_brite", "dir_sharp", "dir_sat", "shadow"] {
        for kategoria in ["worker_255", "worker_restored"] {
            assert_eq!(
                latott.get(&(kategoria, nev)).copied(),
                Some(1),
                "hiányzó {kategoria} elvárás: {nev}"
            );
        }
    }
    for &(nev, _) in ALPHA_FADE_BLENDERS {
        assert_eq!(
            latott.get(&("fade_50", nev)).copied(),
            Some(1),
            "hiányzó fade_50 elvárás: {nev}"
        );
        assert_eq!(
            latott.get(&("fade_100", nev)).copied(),
            Some(1),
            "hiányzó fade_100 elvárás: {nev}"
        );
    }
    for &nev in ALPHA_SOURCE_PRESERVING_WORKERS {
        assert_eq!(
            latott.get(&("preserve", nev)).copied(),
            Some(1),
            "hiányzó preserve elvárás: {nev}"
        );
    }
    for &nev in ALPHA_NO_WORKER_OPS {
        assert_eq!(
            latott.get(&("noworker", nev)).copied(),
            Some(1),
            "hiányzó noworker elvárás: {nev}"
        );
    }
}
