//! Az export bélyegképének átméretezése a PicasaPy próbái szerint (#1116).

use image::{Rgb, RgbImage};

use super::{fuggoleges_menet, TengelyCsapok};

/// A PicasaPy `test_resize_fuggoleges_maradek_4004.py` súlyaival: az `S = 16129` összeg a `+255`
/// kerekítést kapó oszlopokban 1, a `W mod 4` maradék oszlopokban 0.
#[test]
fn a_fuggoleges_menet_a_maradek_oszlopokbol_kihagyja_a_kerekitest_4004() {
    let csapok = TengelyCsapok {
        ablak: 2,
        indexek: vec![0, 1],
        sulyok: vec![16129, 254],
    };
    for maradek in 0..4_u32 {
        let szelesseg = 4 + maradek;
        let kep = RgbImage::from_fn(szelesseg, 2, |_, y| Rgb([u8::from(y == 0); 3]));

        let eredmeny = fuggoleges_menet(&kep, &csapok, 1);

        let sor: Vec<u8> = (0..szelesseg)
            .map(|x| eredmeny.get_pixel(x, 0).0[0])
            .collect();
        let mut vart = vec![1_u8; 4];
        vart.resize(szelesseg as usize, 0);
        assert_eq!(sor, vart, "W = {szelesseg}");
    }
}
