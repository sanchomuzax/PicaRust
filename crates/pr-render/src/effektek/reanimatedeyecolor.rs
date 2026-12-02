// A Ghoul Eye PicasaPy-láncának mért elvárásai és Rust-ellenőrzései.

/*
PicasaPy 0740144f teljes láncának önálló mérőtábla-parancsa. A táblát nem
olvassa vissza; a `picasapy_src` és a `picasapy_python` helyi elérési út.
A `skipped` mezőt a Rust szigorú lánc `HibasParameter` eredménye védi.

picasapy_src=/path/to/PicasaPy
picasapy_python=/path/to/python
mkdir -p .tmp/picasapy-0740144f
git -C "$picasapy_src" archive --format=tar 0740144f src/picasapy | tar -xf - -C .tmp/picasapy-0740144f
PYTHONPATH=.tmp/picasapy-0740144f/src "$picasapy_python" - <<'PY'
import csv
import logging
import warnings
import numpy as np
from picasapy.ini.filters import parse_filters
from picasapy.render.chain import apply_filters

logging.disable(logging.CRITICAL)
warnings.filterwarnings("ignore")
esetek = """
flag-only|levels|9|7|ReanimatedEyeColor=1;
defaults-large|periodic|512|384|ReanimatedEyeColor=1,6,20;
blur-only-default-fade|boundary|17|13|ReanimatedEyeColor=1,7.5;
half-float-sliders|boundary|17|13|ReanimatedEyeColor=1,7.5,20.5;
blur-min|periodic|128|96|ReanimatedEyeColor=1,0,20;
blur-min-below-1e-5|periodic|128|96|ReanimatedEyeColor=1,-0.00001,20;
blur-min-below-1e-4|periodic|128|96|ReanimatedEyeColor=1,-0.0001,20;
blur-min-above-1e-5|periodic|128|96|ReanimatedEyeColor=1,0.00001,20;
blur-min-above-1e-4|periodic|128|96|ReanimatedEyeColor=1,0.0001,20;
blur-max|periodic|128|96|ReanimatedEyeColor=1,30,20;
blur-max-below-1e-5|periodic|128|96|ReanimatedEyeColor=1,29.99999,20;
blur-max-below-1e-4|periodic|128|96|ReanimatedEyeColor=1,29.9999,20;
blur-max-above-1e-5|periodic|128|96|ReanimatedEyeColor=1,30.00001,20;
blur-max-above-1e-4|periodic|128|96|ReanimatedEyeColor=1,30.0001,20;
fade-min|periodic|128|96|ReanimatedEyeColor=1,6,0;
fade-min-below-1e-5|periodic|128|96|ReanimatedEyeColor=1,6,-0.00001;
fade-min-below-1e-4|periodic|128|96|ReanimatedEyeColor=1,6,-0.0001;
fade-min-above-1e-5|periodic|128|96|ReanimatedEyeColor=1,6,0.00001;
fade-min-above-1e-4|periodic|128|96|ReanimatedEyeColor=1,6,0.0001;
fade-max|periodic|128|96|ReanimatedEyeColor=1,6,100;
fade-max-below-1e-5|periodic|128|96|ReanimatedEyeColor=1,6,99.99999;
fade-max-below-1e-4|periodic|128|96|ReanimatedEyeColor=1,6,99.9999;
fade-max-above-1e-5|periodic|128|96|ReanimatedEyeColor=1,6,100.00001;
fade-max-above-1e-4|periodic|128|96|ReanimatedEyeColor=1,6,100.0001;
blur-nan|periodic|17|13|ReanimatedEyeColor=1,nan,20;
blur-inf|periodic|17|13|ReanimatedEyeColor=1,inf,20;
blur-neg-inf|periodic|17|13|ReanimatedEyeColor=1,-inf,20;
fade-nan|periodic|17|13|ReanimatedEyeColor=1,6,nan;
fade-inf|periodic|17|13|ReanimatedEyeColor=1,6,inf;
fade-overflow|periodic|17|13|ReanimatedEyeColor=1,6,1e999;
blur-empty|periodic|17|13|ReanimatedEyeColor=1,,20;
blur-text|periodic|17|13|ReanimatedEyeColor=1,nope,20;
fade-empty|periodic|17|13|ReanimatedEyeColor=1,6,;
fade-text|periodic|17|13|ReanimatedEyeColor=1,6,nope;
ignored-extra-text|periodic|17|13|ReanimatedEyeColor=1,6,20,nope;
ignored-extra-empty|periodic|17|13|ReanimatedEyeColor=1,6,20,;
empty-0x0|periodic|0|0|ReanimatedEyeColor=1;
empty-0x5|periodic|0|5|ReanimatedEyeColor=1,6,20;
empty-5x0|periodic|5|0|ReanimatedEyeColor=1,6,20;
one-pixel|periodic|1|1|ReanimatedEyeColor=1,6,20;
one-by-n|boundary|1|9|ReanimatedEyeColor=1,6,20;
n-by-one|boundary|9|1|ReanimatedEyeColor=1,6,20;
alpha-fade-100|periodic|9|7|blur=1,0.5;ReanimatedEyeColor=1,6,100;PicnikGrain=1,10,0;
alpha-fade-99.99999|periodic|9|7|blur=1,0.5;ReanimatedEyeColor=1,6,99.99999;PicnikGrain=1,10,0;
alpha-fade-100.00001|periodic|9|7|blur=1,0.5;ReanimatedEyeColor=1,6,100.00001;PicnikGrain=1,10,0;
alpha-missing-fade|periodic|9|7|blur=1,0.5;ReanimatedEyeColor=1;PicnikGrain=1,10,0;
alpha-missing-second-slider|periodic|9|7|blur=1,0.5;ReanimatedEyeColor=1,6;PicnikGrain=1,10,0;
alpha-fade-20|periodic|9|7|blur=1,0.5;ReanimatedEyeColor=1,6,20;PicnikGrain=1,10,0;
""".strip().splitlines()

def kep(pattern, width, height):
    y, x = np.indices((height, width), dtype=np.uint64)
    if pattern == "periodic":
        pixelek = ((43*x+17*y+19)%256, (11*x+71*y+83)%256, (29*x+37*y+151)%256)
    else:
        szintek = np.array([0,1,2,127,128,129,254,255], dtype=np.uint8)
        pixelek = (szintek[(17*x+23*y+3)%8], szintek[(7*x+47*y+1)%8], szintek[(31*x+13*y+5)%8])
    return np.stack(pixelek, axis=-1).astype(np.uint8)

def fnv1a64(data):
    value = 0xcbf29ce484222325
    for byte in data:
        value = ((value ^ int(byte)) * 0x100000001b3) & 0xffffffffffffffff
    return f"{value:016x}"

tabla = csv.writer(__import__("sys").stdout, delimiter="|", lineterminator="\n")
tabla.writerow(("case", "pattern", "width", "height", "filters", "fnv1a64", "changed_pixels", "output_hex", "skipped"))
for sor in esetek:
    nev, pattern, width, height, lanc = sor.split("|", 4)
    bemenet = kep(pattern, int(width), int(height))
    riport = apply_filters(bemenet, tuple(parse_filters(lanc)))
    kimenet = riport.image
    valtozott = int(np.any(bemenet != kimenet, axis=-1).sum())
    teljes_hex = kimenet.tobytes().hex() if nev.startswith("alpha-") else "identity"
    kihagyott = ",".join(riport.skipped) or "none"
    tabla.writerow((nev, pattern, width, height, lanc, fnv1a64(kimenet.tobytes()), valtozott, teljes_hex, kihagyott))
PY
*/

pub const NEV: &str = "reanimatedeyecolor";
pub const LANC_NEV: &str = "ReanimatedEyeColor";

const ALAP_BLUR: f64 = 6.0;
const ALAP_FADE: f64 = 20.0;

/// A PicasaPy effektet alkalmazza. Ecsetmaszk nélkül a mért kimenet azonosság.
pub fn alkalmaz(
    kep: &image::RgbImage,
    parameterek: &[String],
) -> Result<image::RgbImage, crate::Hiba> {
    let _blur = super::_effekt_hdr::szam_parameter(parameterek, 0, ALAP_BLUR, NEV)?;
    let _fade = super::_effekt_hdr::szam_parameter(parameterek, 1, ALAP_FADE, NEV)?;
    Ok(kep.clone())
}

#[cfg(test)]
mod tesztek {
    use image::{Rgb, RgbImage};

    const MERES: &str = r#"case|pattern|width|height|filters|fnv1a64|changed_pixels|output_hex|skipped
flag-only|levels|9|7|ReanimatedEyeColor=1;|818627716c379805|0|identity|none
defaults-large|periodic|512|384|ReanimatedEyeColor=1,6,20;|b4ef377b5f904325|0|identity|none
blur-only-default-fade|boundary|17|13|ReanimatedEyeColor=1,7.5;|43d83872cd51e214|0|identity|none
half-float-sliders|boundary|17|13|ReanimatedEyeColor=1,7.5,20.5;|43d83872cd51e214|0|identity|none
blur-min|periodic|128|96|ReanimatedEyeColor=1,0,20;|62d9e3451d401925|0|identity|none
blur-min-below-1e-5|periodic|128|96|ReanimatedEyeColor=1,-0.00001,20;|62d9e3451d401925|0|identity|none
blur-min-below-1e-4|periodic|128|96|ReanimatedEyeColor=1,-0.0001,20;|62d9e3451d401925|0|identity|none
blur-min-above-1e-5|periodic|128|96|ReanimatedEyeColor=1,0.00001,20;|62d9e3451d401925|0|identity|none
blur-min-above-1e-4|periodic|128|96|ReanimatedEyeColor=1,0.0001,20;|62d9e3451d401925|0|identity|none
blur-max|periodic|128|96|ReanimatedEyeColor=1,30,20;|62d9e3451d401925|0|identity|none
blur-max-below-1e-5|periodic|128|96|ReanimatedEyeColor=1,29.99999,20;|62d9e3451d401925|0|identity|none
blur-max-below-1e-4|periodic|128|96|ReanimatedEyeColor=1,29.9999,20;|62d9e3451d401925|0|identity|none
blur-max-above-1e-5|periodic|128|96|ReanimatedEyeColor=1,30.00001,20;|62d9e3451d401925|0|identity|none
blur-max-above-1e-4|periodic|128|96|ReanimatedEyeColor=1,30.0001,20;|62d9e3451d401925|0|identity|none
fade-min|periodic|128|96|ReanimatedEyeColor=1,6,0;|62d9e3451d401925|0|identity|none
fade-min-below-1e-5|periodic|128|96|ReanimatedEyeColor=1,6,-0.00001;|62d9e3451d401925|0|identity|none
fade-min-below-1e-4|periodic|128|96|ReanimatedEyeColor=1,6,-0.0001;|62d9e3451d401925|0|identity|none
fade-min-above-1e-5|periodic|128|96|ReanimatedEyeColor=1,6,0.00001;|62d9e3451d401925|0|identity|none
fade-min-above-1e-4|periodic|128|96|ReanimatedEyeColor=1,6,0.0001;|62d9e3451d401925|0|identity|none
fade-max|periodic|128|96|ReanimatedEyeColor=1,6,100;|62d9e3451d401925|0|identity|none
fade-max-below-1e-5|periodic|128|96|ReanimatedEyeColor=1,6,99.99999;|62d9e3451d401925|0|identity|none
fade-max-below-1e-4|periodic|128|96|ReanimatedEyeColor=1,6,99.9999;|62d9e3451d401925|0|identity|none
fade-max-above-1e-5|periodic|128|96|ReanimatedEyeColor=1,6,100.00001;|62d9e3451d401925|0|identity|none
fade-max-above-1e-4|periodic|128|96|ReanimatedEyeColor=1,6,100.0001;|62d9e3451d401925|0|identity|none
blur-nan|periodic|17|13|ReanimatedEyeColor=1,nan,20;|79145b29a7cc270c|0|identity|none
blur-inf|periodic|17|13|ReanimatedEyeColor=1,inf,20;|79145b29a7cc270c|0|identity|none
blur-neg-inf|periodic|17|13|ReanimatedEyeColor=1,-inf,20;|79145b29a7cc270c|0|identity|none
fade-nan|periodic|17|13|ReanimatedEyeColor=1,6,nan;|79145b29a7cc270c|0|identity|none
fade-inf|periodic|17|13|ReanimatedEyeColor=1,6,inf;|79145b29a7cc270c|0|identity|none
fade-overflow|periodic|17|13|ReanimatedEyeColor=1,6,1e999;|79145b29a7cc270c|0|identity|none
blur-empty|periodic|17|13|ReanimatedEyeColor=1,,20;|79145b29a7cc270c|0|identity|ReanimatedEyeColor
blur-text|periodic|17|13|ReanimatedEyeColor=1,nope,20;|79145b29a7cc270c|0|identity|ReanimatedEyeColor
fade-empty|periodic|17|13|ReanimatedEyeColor=1,6,;|79145b29a7cc270c|0|identity|ReanimatedEyeColor
fade-text|periodic|17|13|ReanimatedEyeColor=1,6,nope;|79145b29a7cc270c|0|identity|ReanimatedEyeColor
ignored-extra-text|periodic|17|13|ReanimatedEyeColor=1,6,20,nope;|79145b29a7cc270c|0|identity|none
ignored-extra-empty|periodic|17|13|ReanimatedEyeColor=1,6,20,;|79145b29a7cc270c|0|identity|none
empty-0x0|periodic|0|0|ReanimatedEyeColor=1;|cbf29ce484222325|0|identity|none
empty-0x5|periodic|0|5|ReanimatedEyeColor=1,6,20;|cbf29ce484222325|0|identity|none
empty-5x0|periodic|5|0|ReanimatedEyeColor=1,6,20;|cbf29ce484222325|0|identity|none
one-pixel|periodic|1|1|ReanimatedEyeColor=1,6,20;|6be84818beea949c|0|identity|none
one-by-n|boundary|1|9|ReanimatedEyeColor=1,6,20;|0b0a33a0acdad2a0|0|identity|none
n-by-one|boundary|9|1|ReanimatedEyeColor=1,6,20;|ffd150a3c85fa798|0|identity|none
alpha-fade-100|periodic|9|7|blur=1,0.5;ReanimatedEyeColor=1,6,100;PicnikGrain=1,10,0;|1a404845525d946b|59|3e73bc4576c26b7bd97074dad0971ee29c2b29ae5a45b56d62bd81339ec64da2d7689ae3b3bc1bcdb327e7b83830ca694cd27c68d98f3cccde4fd1ea8bf71bc71d4cd91f58383a983e3b9d6646b86c46bb72492c904b3ea1534bae4b50ca445e4269b04a6db66f72ce756bce7e7a46847a49ac8564b285682cb0be31a7be55abd55ca5d6afc7138bb4638fac63b7b47cbdb6811ed0c339d5d557dde9a61b2eb8203b75e669b30c9ccf13afeb1ac32529e976381d7c3d23a23736a73c3b|none
alpha-fade-99.99999|periodic|9|7|blur=1,0.5;ReanimatedEyeColor=1,6,99.99999;PicnikGrain=1,10,0;|39a447136c481cb1|63|396baf3f6bb1616fc56c70d3bc881bd49228249c5044b36c5fb77d329dc54592c16291d6aeb61abfa724d3a8332ec3654bcf7a60c98438c0d14cc9e17fe218c11c49d81e573739973a37936344b26b45ba6f472a8445399c50489c4348c8435d4066ac486bb36d70ca6960b87b77447a7143a98362a2795f28a3b030a5bc4d9ac05294c1adc51288b161819b59b7b47caaa4741dcbbf37cfcf54d6e19c192bb31f3972e166aa0b94bd119fd417b02125d472361c7238209231309b3736|none
alpha-fade-100.00001|periodic|9|7|blur=1,0.5;ReanimatedEyeColor=1,6,100.00001;PicnikGrain=1,10,0;|1a404845525d946b|59|3e73bc4576c26b7bd97074dad0971ee29c2b29ae5a45b56d62bd81339ec64da2d7689ae3b3bc1bcdb327e7b83830ca694cd27c68d98f3cccde4fd1ea8bf71bc71d4cd91f58383a983e3b9d6646b86c46bb72492c904b3ea1534bae4b50ca445e4269b04a6db66f72ce756bce7e7a46847a49ac8564b285682cb0be31a7be55abd55ca5d6afc7138bb4638fac63b7b47cbdb6811ed0c339d5d557dde9a61b2eb8203b75e669b30c9ccf13afeb1ac32529e976381d7c3d23a23736a73c3b|none
alpha-missing-fade|periodic|9|7|blur=1,0.5;ReanimatedEyeColor=1;PicnikGrain=1,10,0;|39a447136c481cb1|63|396baf3f6bb1616fc56c70d3bc881bd49228249c5044b36c5fb77d329dc54592c16291d6aeb61abfa724d3a8332ec3654bcf7a60c98438c0d14cc9e17fe218c11c49d81e573739973a37936344b26b45ba6f472a8445399c50489c4348c8435d4066ac486bb36d70ca6960b87b77447a7143a98362a2795f28a3b030a5bc4d9ac05294c1adc51288b161819b59b7b47caaa4741dcbbf37cfcf54d6e19c192bb31f3972e166aa0b94bd119fd417b02125d472361c7238209231309b3736|none
alpha-missing-second-slider|periodic|9|7|blur=1,0.5;ReanimatedEyeColor=1,6;PicnikGrain=1,10,0;|39a447136c481cb1|63|396baf3f6bb1616fc56c70d3bc881bd49228249c5044b36c5fb77d329dc54592c16291d6aeb61abfa724d3a8332ec3654bcf7a60c98438c0d14cc9e17fe218c11c49d81e573739973a37936344b26b45ba6f472a8445399c50489c4348c8435d4066ac486bb36d70ca6960b87b77447a7143a98362a2795f28a3b030a5bc4d9ac05294c1adc51288b161819b59b7b47caaa4741dcbbf37cfcf54d6e19c192bb31f3972e166aa0b94bd119fd417b02125d472361c7238209231309b3736|none
alpha-fade-20|periodic|9|7|blur=1,0.5;ReanimatedEyeColor=1,6,20;PicnikGrain=1,10,0;|39a447136c481cb1|63|396baf3f6bb1616fc56c70d3bc881bd49228249c5044b36c5fb77d329dc54592c16291d6aeb61abfa724d3a8332ec3654bcf7a60c98438c0d14cc9e17fe218c11c49d81e573739973a37936344b26b45ba6f472a8445399c50489c4348c8435d4066ac486bb36d70ca6960b87b77447a7143a98362a2795f28a3b030a5bc4d9ac05294c1adc51288b161819b59b7b47caaa4741dcbbf37cfcf54d6e19c192bb31f3972e166aa0b94bd119fd417b02125d472361c7238209231309b3736|none
"#;

    fn parameterek(ertekek: &[&str]) -> Vec<String> {
        ertekek.iter().map(|ertek| (*ertek).to_owned()).collect()
    }

    fn parameter(parameterek: &[String], index: usize, alap: f64) -> Result<f64, crate::Hiba> {
        crate::effektek::_effekt_hdr::szam_parameter(parameterek, index, alap, super::NEV)
    }

    fn kep_mintaval(minta: &str, szelesseg: u32, magassag: u32) -> RgbImage {
        const SZINLEPCSOK: [u8; 8] = [0, 1, 2, 127, 128, 129, 254, 255];
        RgbImage::from_fn(szelesseg, magassag, |x, y| {
            let (x, y) = (u64::from(x), u64::from(y));
            if minta == "periodic" {
                Rgb([
                    ((43 * x + 17 * y + 19) % 256) as u8,
                    ((11 * x + 71 * y + 83) % 256) as u8,
                    ((29 * x + 37 * y + 151) % 256) as u8,
                ])
            } else {
                Rgb([
                    SZINLEPCSOK[((17 * x + 23 * y + 3) % 8) as usize],
                    SZINLEPCSOK[((7 * x + 47 * y + 1) % 8) as usize],
                    SZINLEPCSOK[((31 * x + 13 * y + 5) % 8) as usize],
                ])
            }
        })
    }

    fn fnv1a64(bajtok: &[u8]) -> u64 {
        bajtok.iter().fold(0xcbf29ce484222325, |hash, bajt| {
            (hash ^ u64::from(*bajt)).wrapping_mul(0x100000001b3)
        })
    }

    fn hexa(bajtok: &[u8]) -> String {
        bajtok.iter().map(|bajt| format!("{bajt:02x}")).collect()
    }

    #[test]
    fn neve_es_kanonikus_lancneve() {
        assert_eq!(super::NEV, "reanimatedeyecolor");
        assert_eq!(super::LANC_NEV, "ReanimatedEyeColor");
    }

    #[test]
    fn hianyzo_mezok_az_alaperteket_hasznaljak() {
        assert_eq!(super::ALAP_BLUR, 6.0);
        assert_eq!(super::ALAP_FADE, 20.0);
        assert_eq!(parameter(&[], 0, super::ALAP_BLUR), Ok(6.0));
        assert_eq!(parameter(&[], 1, super::ALAP_FADE), Ok(20.0));
        assert_eq!(
            parameter(&parameterek(&["6"]), 1, super::ALAP_FADE),
            Ok(20.0)
        );
    }

    #[test]
    fn ures_es_nem_szamszeru_mezo_hibat_ad() {
        for nyers in ["", "hibas"] {
            assert_eq!(
                parameter(&parameterek(&[nyers]), 0, 6.0),
                Err(crate::Hiba::HibasParameter {
                    effekt: "reanimatedeyecolor".to_owned(),
                    ok: nyers.to_owned(),
                })
            );
        }
        let kep = kep_mintaval("periodic", 3, 2);
        assert!(super::alkalmaz(&kep, &parameterek(&["", "20"])).is_err());
        assert!(super::alkalmaz(&kep, &parameterek(&["6", ""])).is_err());
    }

    #[test]
    fn nem_veges_mezo_alapertekre_all_vissza() {
        for nyers in ["nan", "inf", "-inf", "1e999"] {
            assert_eq!(parameter(&parameterek(&[nyers]), 0, 6.0), Ok(6.0));
            assert_eq!(parameter(&parameterek(&[nyers]), 1, 20.0), Ok(20.0));
        }
    }

    #[test]
    fn a_kezelo_a_megadott_erteket_valtoztatas_nelkul_olvassa() {
        assert_eq!(parameter(&parameterek(&["-0.0001"]), 0, 6.0), Ok(-0.0001));
        assert_eq!(parameter(&parameterek(&["30.0001"]), 0, 6.0), Ok(30.0001));
        assert_eq!(
            parameter(&parameterek(&["0", "-0.0001"]), 1, 20.0),
            Ok(-0.0001)
        );
        assert_eq!(
            parameter(&parameterek(&["0", "100.0001"]), 1, 20.0),
            Ok(100.0001)
        );
    }

    #[test]
    fn nem_olvasott_tovabbi_mezo_nem_dob_hibat() {
        let kep = kep_mintaval("periodic", 9, 7);
        assert_eq!(
            super::alkalmaz(&kep, &parameterek(&["6", "20", "nem-szam"])),
            Ok(kep)
        );
    }

    #[test]
    fn ures_kepeken_is_azonos_es_nem_panikol() {
        for (szelesseg, magassag) in [(0, 0), (0, 5), (5, 0), (1, 1)] {
            let kep = RgbImage::new(szelesseg, magassag);
            assert_eq!(crate::alkalmaz("ReanimatedEyeColor=1;", &kep), Ok(kep));
        }
    }

    #[test]
    fn rogzitett_picasapy_esetek_minden_pixelje_egyezik() -> Result<(), Box<dyn std::error::Error>> {
        fn ellenoriz(bemenet: &[u8], elvart: &[u8]) -> Result<(), Box<dyn std::error::Error>> {
            let bemenet = image::load_from_memory(bemenet)?.to_rgb8();
            let elvart = image::load_from_memory(elvart)?.to_rgb8();
            assert_eq!(
                crate::alkalmaz("ReanimatedEyeColor=1;", &bemenet),
                Ok(elvart)
            );
            Ok(())
        }
        ellenoriz(
            include_bytes!("../../../../elvarasok/effekt/bemenet/borton.png"),
            include_bytes!("../../../../elvarasok/effekt/reanimatedeyecolor/alap__borton.png"),
        )?;
        ellenoriz(
            include_bytes!("../../../../elvarasok/effekt/bemenet/szinatmenet.png"),
            include_bytes!("../../../../elvarasok/effekt/reanimatedeyecolor/alap__szinatmenet.png"),
        )?;
        Ok(())
    }

    #[test]
    fn picasapy_teljes_lanc_merotablaja_bajtra_egyezik() -> Result<(), Box<dyn std::error::Error>> {
        for sor in MERES.lines().filter(|sor| !sor.is_empty()).skip(1) {
            let mezok: Vec<_> = sor.split('|').collect();
            assert_eq!(mezok.len(), 9, "Hibás mérősor: {sor}");
            let bemenet = kep_mintaval(
                mezok[1],
                mezok[2].parse::<u32>()?,
                mezok[3].parse::<u32>()?,
            );
            let kimenet = crate::alkalmaz(mezok[4], &bemenet)?;
            let szigoru = crate::alkalmaz_szigoruan(mezok[4], &bemenet);
            assert!(
                matches!(mezok[8], "none" | "ReanimatedEyeColor"),
                "Ismeretlen PicasaPy kihagyás `{}`: {}",
                mezok[8],
                mezok[0]
            );
            if mezok[8] == "none" {
                assert!(szigoru.is_ok(), "Váratlan kihagyás: {}", mezok[0]);
            } else {
                assert!(
                    matches!(
                        szigoru,
                        Err(crate::Hiba::HibasParameter { ref effekt, .. })
                            if effekt == "reanimatedeyecolor"
                    ),
                    "A kihagyás oka eltér: {}",
                    mezok[0]
                );
            }
            assert_eq!(
                fnv1a64(kimenet.as_raw()),
                u64::from_str_radix(mezok[5], 16)?,
                "Eltérő PicasaPy ellenőrzőösszeg: {}",
                mezok[0]
            );
            let valtozott: usize = bemenet
                .pixels()
                .zip(kimenet.pixels())
                .filter(|(forras, cel)| forras != cel)
                .count();
            assert_eq!(
                valtozott,
                mezok[6].parse::<usize>()?,
                "Eltérő pixelszám: {}",
                mezok[0]
            );
            if mezok[7] == "identity" {
                assert_eq!(kimenet, bemenet, "Nem azonosság: {}", mezok[0]);
            } else {
                assert_eq!(hexa(kimenet.as_raw()), mezok[7], "Eltérő teljes kimenet: {}", mezok[0]);
            }
        }
        Ok(())
    }
}
