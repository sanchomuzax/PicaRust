//! A mentett feliratok a néző képébe rajzolva (#815): a diavetítéssel közös rajzolóval, a
//! forgatás előtti képre, ahogy a PicasaPy előnézete teszi. A `rotate=` alatt ezért a felirat
//! a képpel együtt fordul. A szerkesztett (kijelölt) felirat nincs benne, azt a
//! `szoveg_reteg.slint` rajzolja, így beírás közben ez a kép nem készül újra.

use image::RgbImage;
use pr_render::lanc::szoveg::SzovegBlokk;
use pr_render::szoveg_egy_reteg::felirat_egy_reteggel_betukkel;
use slint::ComponentHandle;
use std::cell::RefCell;

use crate::szerkeszto::Elonezet;
use crate::AppWindow;

/// A PicasaPy előnézetének leghosszabb éle: a körvonal vastagsága ehhez a képmérethez tartozik.
const ELONEZET_EL: u32 = 2560;
/// A körvonal tárolt értékének egysége képpontban (`_outline_px`).
const KORVONAL_EGYSEG: f64 = 8.0;

struct Beegetes {
    blokkok: Vec<SzovegBlokk>,
    /// A dekódolt kép és a PicasaPy előnézetének aránya.
    leptek: f64,
    /// Még a rács bélyegképe látszik: abban már benne van a kép saját felirata.
    elonezet: bool,
    /// A Másolás a nagy kép megérkezésekor indulhat.
    masolas_fuggoben: bool,
    /// A nagy kép nem készült el: nincs mire várni, a Másolás a fájlt teszi fel.
    kep_elmaradt: bool,
}

#[derive(Clone)]
pub(crate) struct MasolasiFelirat {
    blokkok: Vec<SzovegBlokk>,
    leptek: f64,
    elonezet: bool,
}

thread_local! {
    static BEEGETES: RefCell<Beegetes> =
        const { RefCell::new(Beegetes { blokkok: Vec::new(), leptek: 1.0, elonezet: false, masolas_fuggoben: false, kep_elmaradt: false }) };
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

/// Képváltáskor a nagy kép megérkezéséig a rács bélyegképe áll kint: arra nem kerül felirat,
/// sem az előző képé, sem a sajátja másodszor.
pub(crate) fn elonezet_latszik(app: &AppWindow, elonezet: bool) {
    let (valtozott, masolas) = BEEGETES.with(|allapot| {
        let mut a = allapot.borrow_mut();
        let valtozott = std::mem::replace(&mut a.elonezet, elonezet) != elonezet;
        a.kep_elmaradt = false;
        if elonezet {
            a.masolas_fuggoben = false;
        }
        let masolas = !elonezet && valtozott && std::mem::take(&mut a.masolas_fuggoben);
        (valtozott && !a.blokkok.is_empty(), masolas)
    });
    if valtozott {
        verzio_leptetese(app);
    }
    if masolas {
        app.global::<crate::AthelyezesAllapot>()
            .invoke_fajlmuvelet_kert(4);
    }
}

/// A nagy kép nem készült el: a várakozó Másolás a fájlt teszi fel (PicasaPy).
pub(crate) fn nagy_kep_elmaradt(app: &AppWindow) {
    let masolas = BEEGETES.with(|allapot| {
        let mut a = allapot.borrow_mut();
        a.kep_elmaradt = true;
        std::mem::take(&mut a.masolas_fuggoben)
    });
    if masolas {
        app.global::<crate::AthelyezesAllapot>()
            .invoke_fajlmuvelet_kert(4);
    }
}

/// Bezárt nézőnél a képre váró Másolás elmarad: a könyvtár kijelölését nem érintheti.
pub(crate) fn nezo_bezarva() {
    BEEGETES.with(|allapot| allapot.borrow_mut().masolas_fuggoben = false);
}

pub(crate) fn nagy_kep_elmaradt_e() -> bool {
    BEEGETES.with(|allapot| allapot.borrow().kep_elmaradt)
}

/// A néző még bélyegképet mutat-e.
pub(crate) fn elonezet_e() -> bool {
    BEEGETES.with(|allapot| allapot.borrow().elonezet)
}

/// A Másolás kérése a nagy kép megérkezéséig vár.
pub(crate) fn masolast_var() {
    BEEGETES.with(|allapot| allapot.borrow_mut().masolas_fuggoben = true);
}

/// A felirat adatait a felület száláról másolja, hogy a képrajzolás háttérszálon futhasson.
pub(crate) fn masolasi_felirat() -> MasolasiFelirat {
    BEEGETES.with(|allapot| {
        let a = allapot.borrow();
        MasolasiFelirat {
            blokkok: a.blokkok.clone(),
            leptek: a.leptek,
            elonezet: a.elonezet,
        }
    })
}

/// A megjelenített kép mentett feliratát a vágólap háttérszálán égeti rá.
pub(crate) fn raeget_masolashoz(kep: RgbImage, adat: &MasolasiFelirat) -> RgbImage {
    if adat.elonezet || adat.blokkok.is_empty() {
        return kep;
    }
    felirattal_betukkel(
        &kep,
        &adat.blokkok,
        adat.leptek,
        &crate::szoveg_betuk::mentett_betu_betoltve,
    )
}

/// A dekódolt (`dekodolt`) és az eredeti (`eredeti`) kép méretéből adódó arány.
fn leptek(dekodolt: (u32, u32), eredeti: (u32, u32)) -> f64 {
    let hosszabb = |meret: (u32, u32)| meret.0.max(meret.1).max(1);
    f64::from(hosszabb(dekodolt)) / f64::from(hosszabb(eredeti).min(ELONEZET_EL))
}

/// Új dekódolt forrás: a körvonal aránya ehhez igazodik.
pub(crate) fn forras_beallit(app: &AppWindow, forras: Option<&Elonezet>) {
    let Some(forras) = forras else { return };
    let uj = leptek(forras.kep.dimensions(), forras.forras_meret);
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

/// A néző képébe most beégetett blokkok, a nagyított, teljes felbontású képhez (#965).
pub(crate) fn beegetett_blokkok() -> Vec<SzovegBlokk> {
    BEEGETES.with(|allapot| {
        let a = allapot.borrow();
        if a.elonezet {
            Vec::new()
        } else {
            a.blokkok.clone()
        }
    })
}

/// A forgatás előtti kép a mentett feliratokkal.
pub(crate) fn raeget(kep: RgbImage) -> RgbImage {
    BEEGETES.with(|allapot| {
        let a = allapot.borrow();
        if a.elonezet || a.blokkok.is_empty() {
            return kep;
        }
        felirattal(&kep, &a.blokkok, a.leptek)
    })
}

/// A teljes méretű kép a megadott feliratokkal, háttérmunkára (a betűfájlt megvárja, #932).
pub(crate) fn felirattal_teljes_meretben(kep: RgbImage, blokkok: &[SzovegBlokk]) -> RgbImage {
    if blokkok.is_empty() {
        return kep;
    }
    // a PicasaPy előnézeténél nagyobb képen a rajzoló nagyítja a körvonalat
    let meret = kep.dimensions();
    let nagyitas = leptek(meret, meret).max(1.0) as f32;
    let feloldo = crate::szoveg_betuk::mentett_betu_betoltve;
    felirat_egy_reteggel_betukkel(&kep, blokkok, nagyitas, &feloldo)
}

/// A blokkok a képre rajzolva, a kép és a PicasaPy előnézete arányában álló körvonallal.
fn felirattal(kep: &RgbImage, blokkok: &[SzovegBlokk], leptek: f64) -> RgbImage {
    felirattal_betukkel(kep, blokkok, leptek, &crate::szoveg_betuk::mentett_betu)
}

/// Ugyanaz háttérszálon, a kép saját blokkjaival (a kétképes nézet másik fele, #955): a
/// betűfájlt megvárja, a `dekodolt` és az `eredeti` méret adja a körvonal arányát.
pub(crate) fn felirattal_dekodolt_kepre(
    kep: RgbImage,
    blokkok: &[SzovegBlokk],
    dekodolt: (u32, u32),
    eredeti: (u32, u32),
) -> RgbImage {
    let feloldo = crate::szoveg_betuk::mentett_betu_betoltve;
    felirattal_betukkel(&kep, blokkok, leptek(dekodolt, eredeti), &feloldo)
}

fn felirattal_betukkel(
    kep: &RgbImage,
    blokkok: &[SzovegBlokk],
    leptek: f64,
    feloldo: pr_render::szoveg_rajz::BetuFeloldo,
) -> RgbImage {
    // a tárolt vastagság legfeljebb 1: az előnézetnél nagyobb képen a rajzoló nagyítja
    let kicsi = leptek.min(1.0);
    let nagyitas = leptek.max(1.0) as f32;
    let blokkok: Vec<SzovegBlokk> = blokkok.iter().map(|b| aranyos(b, kicsi)).collect();
    felirat_egy_reteggel_betukkel(kep, &blokkok, nagyitas, feloldo)
}

#[cfg(test)]
mod tesztek {
    use super::{aranyos, felirattal, leptek, RgbImage, SzovegBlokk};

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

    #[test]
    fn tdd815_nagyobb_dekodolt_kepen_a_teli_korvonal_is_vastagszik() {
        let fekete = RgbImage::new(600, 300);
        let mut blokk = SzovegBlokk::uj("III".to_owned(), 0.2, 0.2);
        (blokk.meret, blokk.korvonal_argb) = (0.4, 0xffff_0000);
        blokk.korvonal_vastagsag = 1.0;
        let piros = |leptek| {
            felirattal(&fekete, std::slice::from_ref(&blokk), leptek)
                .pixels()
                .filter(|p| p.0[0] > 200 && p.0[1] < 50)
                .count()
        };
        let (egyszeres, dupla) = (piros(1.0), piros(2.0));
        assert!(egyszeres > 0, "nincs körvonal");
        assert!(dupla * 10 > egyszeres * 17, "{egyszeres} -> {dupla}");
    }
}
