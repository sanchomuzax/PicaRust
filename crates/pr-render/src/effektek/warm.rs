// PicasaPy 0740144f: a Melegítés egyetlen 256 soros, csatornánkénti LUT-et használ.
// A PicasaPy teljes láncának táblája a tesztben található.
pub const NEV: &str = "warm";
pub const LANC_NEV: &str = "warm";

const WARMIFY_LUT: [[u8; 3]; 256] = [
    [0, 0, 0], [1, 1, 1], [3, 2, 1], [4, 3, 2],
    [5, 3, 3], [6, 4, 3], [8, 5, 4], [9, 6, 5],
    [10, 7, 5], [12, 8, 6], [13, 9, 7], [14, 9, 7],
    [15, 10, 8], [17, 11, 9], [18, 12, 9], [19, 13, 10],
    [20, 14, 11], [22, 15, 11], [23, 16, 12], [24, 16, 13],
    [26, 17, 13], [27, 18, 14], [28, 19, 15], [29, 20, 15],
    [31, 21, 16], [32, 22, 17], [33, 23, 17], [34, 24, 18],
    [36, 25, 19], [37, 26, 19], [38, 27, 20], [39, 28, 21],
    [41, 29, 21], [42, 30, 22], [43, 31, 23], [44, 32, 23],
    [46, 33, 24], [47, 33, 25], [48, 34, 26], [49, 35, 26],
    [50, 36, 27], [52, 37, 28], [53, 38, 28], [54, 39, 29],
    [55, 40, 30], [56, 41, 30], [58, 42, 31], [59, 43, 32],
    [60, 44, 32], [61, 45, 33], [62, 46, 34], [64, 47, 35],
    [65, 48, 35], [66, 49, 36], [67, 50, 37], [68, 51, 37],
    [70, 52, 38], [71, 53, 39], [72, 54, 40], [73, 55, 40],
    [74, 56, 41], [75, 57, 42], [76, 58, 43], [78, 59, 43],
    [79, 60, 44], [80, 61, 45], [81, 62, 45], [82, 63, 46],
    [83, 64, 47], [84, 65, 48], [85, 65, 48], [86, 66, 49],
    [87, 67, 50], [89, 68, 51], [90, 69, 51], [91, 70, 52],
    [92, 71, 53], [93, 72, 54], [94, 73, 55], [95, 74, 55],
    [96, 75, 56], [97, 76, 57], [98, 76, 58], [99, 77, 58],
    [100, 78, 59], [101, 79, 60], [102, 80, 61], [103, 81, 62],
    [104, 82, 62], [105, 83, 63], [106, 83, 64], [107, 84, 65],
    [108, 85, 66], [109, 86, 66], [110, 87, 67], [111, 88, 68],
    [112, 88, 69], [113, 89, 70], [113, 90, 71], [114, 91, 71],
    [115, 92, 72], [116, 92, 73], [117, 93, 74], [118, 94, 75],
    [119, 95, 76], [120, 95, 76], [121, 96, 77], [122, 97, 78],
    [122, 98, 79], [123, 99, 80], [124, 99, 81], [125, 100, 82],
    [126, 101, 82], [127, 102, 83], [128, 102, 84], [128, 103, 85],
    [129, 104, 86], [130, 105, 87], [131, 105, 88], [132, 106, 89],
    [133, 107, 90], [133, 108, 90], [134, 108, 91], [135, 109, 92],
    [136, 110, 93], [137, 111, 94], [137, 111, 95], [138, 112, 96],
    [139, 113, 97], [140, 114, 98], [141, 114, 99], [141, 115, 100],
    [142, 116, 101], [143, 117, 101], [144, 117, 102], [144, 118, 103],
    [145, 119, 104], [146, 120, 105], [147, 121, 106], [148, 121, 107],
    [148, 122, 108], [149, 123, 109], [150, 124, 110], [151, 124, 111],
    [151, 125, 112], [152, 126, 113], [153, 127, 114], [154, 128, 115],
    [154, 128, 116], [155, 129, 117], [156, 130, 118], [157, 131, 119],
    [157, 132, 120], [158, 132, 121], [159, 133, 122], [160, 134, 123],
    [160, 135, 124], [161, 136, 125], [162, 137, 126], [163, 137, 127],
    [163, 138, 128], [164, 139, 129], [165, 140, 130], [166, 141, 131],
    [166, 142, 132], [167, 143, 133], [168, 144, 134], [168, 144, 135],
    [169, 145, 136], [170, 146, 137], [171, 147, 138], [171, 148, 139],
    [172, 149, 140], [173, 150, 142], [174, 151, 143], [174, 152, 144],
    [175, 153, 145], [176, 153, 146], [177, 154, 147], [177, 155, 148],
    [178, 156, 149], [179, 157, 150], [180, 158, 151], [180, 159, 152],
    [181, 160, 153], [182, 161, 154], [183, 162, 156], [184, 163, 157],
    [184, 164, 158], [185, 165, 159], [186, 166, 160], [187, 167, 161],
    [187, 168, 162], [188, 169, 163], [189, 170, 164], [190, 171, 165],
    [191, 171, 167], [191, 172, 168], [192, 173, 169], [193, 174, 170],
    [194, 175, 171], [195, 176, 172], [195, 177, 173], [196, 178, 174],
    [197, 179, 175], [198, 180, 177], [199, 181, 178], [199, 182, 179],
    [200, 183, 180], [201, 184, 181], [202, 185, 182], [203, 186, 183],
    [204, 187, 184], [205, 188, 186], [205, 189, 187], [206, 190, 188],
    [207, 191, 189], [208, 192, 190], [209, 193, 191], [210, 195, 192],
    [211, 196, 194], [211, 197, 195], [212, 198, 196], [213, 199, 197],
    [214, 200, 198], [215, 201, 199], [216, 202, 200], [217, 203, 202],
    [218, 204, 203], [218, 205, 204], [219, 206, 205], [220, 207, 206],
    [221, 208, 207], [222, 209, 209], [223, 210, 210], [224, 211, 211],
    [225, 212, 212], [226, 213, 213], [227, 214, 214], [227, 215, 215],
    [228, 216, 217], [229, 217, 218], [230, 218, 219], [231, 219, 220],
    [232, 220, 221], [233, 221, 222], [234, 223, 224], [235, 224, 225],
    [236, 225, 226], [237, 226, 227], [237, 227, 228], [238, 228, 229],
    [239, 229, 231], [240, 230, 232], [241, 231, 233], [242, 232, 234],
];

pub fn alkalmaz(
    kep: &image::RgbImage,
    _parameterek: &[String],
) -> Result<image::RgbImage, crate::Hiba> {
    let mut eredmeny = kep.clone();
    for pixel in eredmeny.pixels_mut() {
        let [voros, zold, kek] = pixel.0;
        *pixel = image::Rgb([
            WARMIFY_LUT[usize::from(voros)][0],
            WARMIFY_LUT[usize::from(zold)][1],
            WARMIFY_LUT[usize::from(kek)][2],
        ]);
    }
    Ok(eredmeny)
}

#[cfg(test)]
mod tesztek {
    use image::{Rgb, RgbImage};

    const ELVARASOK: &str = include_str!("../../tests/warm_elvaras.csv");

    // Előállító parancs, ahol PICASAPY_ROOT a 0740144f munkafára mutat:
    // PYTHONPATH="$PICASAPY_ROOT/src" "$PICASAPY_ROOT/.venv/bin/python" -c '
    // import numpy as np
    // from picasapy.ini.filters import parse_filters
    // from picasapy.render.chain import apply_filters
    // image = np.array([[[0,0,0],[1,2,3],[10,20,30],[64,96,128],[81,139,204],[127,128,129],[192,224,240],[254,255,255],[255,255,255]]], dtype=np.uint8)
    // chains = ("warm=1;", "warm=0;", "warm=1,;", "warm=1,abc;", "warm=1,999;")
    // print([(chain, apply_filters(image.copy(), parse_filters(chain)).image.tolist()) for chain in chains])'
    fn kep(pixelek: &[[u8; 3]]) -> RgbImage {
        RgbImage::from_fn(pixelek.len() as u32, 1, |x, _| Rgb(pixelek[x as usize]))
    }

    #[test]
    fn teljes_lanc_meresi_tabla_ellenorzi_a_pixeleket_es_a_parametereket() {
        let bemenet = kep(&[
            [0, 0, 0],
            [1, 2, 3],
            [10, 20, 30],
            [64, 96, 128],
            [81, 139, 204],
            [127, 128, 129],
            [192, 224, 240],
            [254, 255, 255],
            [255, 255, 255],
        ]);
        let melegitett = kep(&[
            [0, 0, 0],
            [1, 2, 2],
            [13, 17, 20],
            [79, 88, 97],
            [97, 121, 175],
            [138, 113, 98],
            [187, 200, 217],
            [241, 232, 234],
            [242, 232, 234],
        ]);

        // A warm nem olvas effektparamétert. Az üres mező is nulla
        // érdemi paraméternek számít, a flag mező értékét a lánc nem vizsgálja.
        for lanc in ["warm=1;", "warm=0;", "warm=1,;"] {
            assert_eq!(crate::alkalmaz(lanc, &bemenet), Ok(melegitett.clone()), "{lanc}");
        }

        // Hibás paraméterszámnál az értelmező elvágja a láncot, így nem jut el a feldolgozóhoz.
        for lanc in ["warm=1,abc;", "warm=1,999;"] {
            assert_eq!(crate::alkalmaz(lanc, &bemenet), Ok(bemenet.clone()), "{lanc}");
        }
    }

    #[test]
    fn teljes_lanc_256_szintet_hasonlit_a_picasapy_tabla_kimenetehez() {
        let mut bemeneti_pixelek = Vec::with_capacity(256);
        let mut elvart_pixelek = Vec::with_capacity(256);
        for sor in ELVARASOK.lines().filter(|sor| !sor.starts_with('#')) {
            if sor.starts_with("bemenet_") || sor.is_empty() {
                continue;
            }
            let feldolgozott: Result<Vec<u8>, _> = sor
                .split(',')
                .map(str::parse)
                .collect();
            assert!(feldolgozott.is_ok(), "Hibás szám a CSV-sorban: {sor}");
            let ertekek = feldolgozott.unwrap_or_default();
            assert_eq!(ertekek.len(), 6, "Hibás elvárássor: {sor}");
            let index = bemeneti_pixelek.len();
            assert_eq!(ertekek[0], index as u8, "A vörös bemeneti szint eltér");
            assert_eq!(ertekek[1], ((index * 7) % 256) as u8, "A zöld bemeneti szint eltér");
            assert_eq!(ertekek[2], (255 - index) as u8, "A kék bemeneti szint eltér");
            bemeneti_pixelek.push([ertekek[0], ertekek[1], ertekek[2]]);
            elvart_pixelek.push([ertekek[3], ertekek[4], ertekek[5]]);
        }
        assert_eq!(bemeneti_pixelek.len(), 256, "Nem mind a 256 szint szerepel");

        assert_eq!(
            crate::alkalmaz("warm=1;", &kep(&bemeneti_pixelek)),
            Ok(kep(&elvart_pixelek))
        );
    }

    #[test]
    fn hibas_aritynal_a_tobblepeses_lanc_elvagodik() {
        let bemenet = kep(&[[81, 139, 204]]);
        let ertelmezett = crate::lanc::ertelmez("warm=1,abc;Invert=1;");

        assert!(ertelmezett.lepesek.is_empty());
        assert!(ertelmezett.elvagva.is_some());
        assert_eq!(
            crate::alkalmaz("warm=1,abc;Invert=1;", &bemenet),
            Ok(bemenet)
        );
    }
}
