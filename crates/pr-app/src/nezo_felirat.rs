//! A mentett feliratok a néző képébe rajzolva (#815): a diavetítéssel közös rajzolóval, a
//! forgatás előtti képre, ahogy a PicasaPy előnézete teszi. A `rotate=` alatt ezért a felirat
//! a képpel együtt fordul. A szerkesztett (kijelölt) felirat nincs benne, azt a
//! `szoveg_reteg.slint` rajzolja, így beírás közben ez a kép nem készül újra.

use image::RgbImage;
use pr_render::lanc::szoveg::SzovegBlokk;
use pr_render::szoveg_egy_reteg::felirat_egy_reteggel_betukkel;
use std::cell::RefCell;

use crate::AppWindow;

/// A PicasaPy előnézetének leghosszabb éle: a körvonal vastagsága ehhez a képmérethez tartozik.
const ELONEZET_EL: u32 = 2560;
/// A körvonal tárolt értékének egysége képpontban (`_outline_px`).
const KORVONAL_EGYSEG: f64 = 8.0;

struct Beegetes {
    blokkok: Vec<SzovegBlokk>,
    /// A dekódolt kép és a PicasaPy előnézetének aránya.
    leptek: f64,
}

thread_local! {
    static BEEGETES: RefCell<Beegetes> =
        const { RefCell::new(Beegetes { blokkok: Vec::new(), leptek: 1.0 }) };
}

/// A kirajzolandó kép újrakészítése: a felület kötése a verzióra figyel.
fn verzio_leptetese(app: &AppWindow) {
    app.set_nezo_felirat_verzio(app.get_nezo_felirat_verzio().wrapping_add(1));
}

/// A beégetendő blokkok cseréje; változatlan listánál a kép nem készül újra.
pub(crate) fn blokkok_beallit(app: &AppWindow, blokkok: Vec<SzovegBlokk>) {
    let valtozott = BEEGETES.with(|allapot| {
        let mut a = allapot.borrow_mut();
        let valtozott = a.blokkok != blokkok;
        a.blokkok = blokkok;
        valtozott
    });
    if valtozott {
        verzio_leptetese(app);
    }
}

/// A dekódolt (`dekodolt`) és az eredeti (`eredeti`) kép méretéből adódó arány.
fn leptek(dekodolt: (u32, u32), eredeti: (u32, u32)) -> f64 {
    let hosszabb = |meret: (u32, u32)| meret.0.max(meret.1).max(1);
    f64::from(hosszabb(dekodolt)) / f64::from(hosszabb(eredeti).min(ELONEZET_EL))
}

/// Új dekódolt forrás: a körvonal aránya ehhez igazodik.
pub(crate) fn forras_beallit(app: &AppWindow, dekodolt: (u32, u32), eredeti: (u32, u32)) {
    let uj = leptek(dekodolt, eredeti);
    let valtozott = BEEGETES.with(|allapot| {
        let mut a = allapot.borrow_mut();
        let valtozott = (a.leptek - uj).abs() > 1e-6 && !a.blokkok.is_empty();
        a.leptek = uj;
        valtozott
    });
    if valtozott {
        verzio_leptetese(app);
    }
}

/// A körvonal a kép méretével arányos; látható körvonal legalább egy képpont marad.
fn aranyos(blokk: &SzovegBlokk, leptek: f64) -> SzovegBlokk {
    let vastagsag = blokk.korvonal_vastagsag;
    let legkisebb = 1.0 / KORVONAL_EGYSEG;
    SzovegBlokk {
        korvonal_vastagsag: if vastagsag >= legkisebb {
            (vastagsag.min(1.0) * leptek).max(legkisebb)
        } else {
            vastagsag
        },
        ..blokk.clone()
    }
}

/// Háttérben beolvasott betű: a látszó feliratok képe újrakészül.
pub(crate) fn betu_erkezett(app: &AppWindow) {
    if BEEGETES.with(|allapot| !allapot.borrow().blokkok.is_empty()) {
        verzio_leptetese(app);
    }
}

/// A forgatás előtti kép a mentett feliratokkal.
pub(crate) fn raeget(kep: RgbImage) -> RgbImage {
    BEEGETES.with(|allapot| {
        let a = allapot.borrow();
        if a.blokkok.is_empty() {
            return kep;
        }
        let blokkok: Vec<SzovegBlokk> = a.blokkok.iter().map(|b| aranyos(b, a.leptek)).collect();
        felirat_egy_reteggel_betukkel(&kep, &blokkok, &crate::szoveg_betuk::mentett_betu)
    })
}

#[cfg(test)]
mod tesztek {
    use super::{aranyos, leptek, SzovegBlokk};

    #[test]
    fn tdd815_a_korvonal_a_picasapy_elonezetehez_aranyos() {
        // nagy kép: a PicasaPy 2560-ra kicsinyít, a néző 684-re dekódol
        assert!((leptek((684, 456), (2736, 1824)) - 684.0 / 2560.0).abs() < 1e-9);
        // 2560 alatti kép teljes méretben: nincs arányítás
        assert!((leptek((684, 456), (684, 456)) - 1.0).abs() < 1e-9);
        let mut blokk = SzovegBlokk::uj("a".to_owned(), 0.0, 0.0);
        blokk.korvonal_vastagsag = 1.0;
        assert!((aranyos(&blokk, 0.25).korvonal_vastagsag - 0.25).abs() < 1e-9);
        // nagyon kis aránynál sem tűnik el a körvonal
        assert!((aranyos(&blokk, 0.01).korvonal_vastagsag - 0.125).abs() < 1e-9);
        blokk.korvonal_vastagsag = 0.0;
        assert!(aranyos(&blokk, 0.25).korvonal_vastagsag.abs() < 1e-9);
    }
}
