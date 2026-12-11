use super::szintokenek;

const MINTAK: &str = include_str!("../tests/szintokenek_mintak.tsv");
const PICASAPY_ELVARASOK: &str = include_str!("../tests/szintokenek_picasapy.tsv");

#[test]
fn legalabb_hat_mintakep_tokenje_egyezik_a_futtatott_picasapy_eredmennyel() {
    let elvarasok = PICASAPY_ELVARASOK
        .lines()
        .filter_map(|sor| sor.split_once('|'))
        .collect::<std::collections::HashMap<_, _>>();
    let mut ellenorzott = 0;

    for sor in MINTAK.lines() {
        let Some((nev, pixel_lista)) = sor.split_once('|') else {
            continue;
        };
        let pixelek = pixel_lista
            .split(';')
            .map(|pixel| {
                let csatornak = pixel
                    .split(',')
                    .map(|csatorna| csatorna.parse::<u8>().unwrap_or_default())
                    .collect::<Vec<_>>();
                [csatornak[0], csatornak[1], csatornak[2]]
            })
            .collect::<Vec<_>>();
        let kep = image::RgbImage::from_fn(pixelek.len() as u32, 1, |x, _| {
            image::Rgb(pixelek[x as usize])
        });
        let vart = elvarasok.get(nev).copied().unwrap_or_default();
        let kapott = szintokenek(&kep).join(" ");
        assert_eq!(kapott, vart, "{nev}");
        ellenorzott += 1;
    }

    assert!(
        ellenorzott >= 6,
        "csak {ellenorzott} mintakép ellenőrződött"
    );
}
