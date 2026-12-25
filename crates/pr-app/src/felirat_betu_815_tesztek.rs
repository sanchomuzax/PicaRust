//! A mentett felirat a saját betűtípusával (#815): a nézőben, a rács bélyegképén, az exporton és a
//! diavetítésben. A próbabetű a program `ui/fonts` mappájából jön, nem a gépről.

use super::szoveg_751::{nagy_kepet_nyit, panelt_nyit};
use super::*;
use crate::belyeg_szerkesztes::{belyegkep_szerkesztve, Szerkesztesek};
use crate::exportalas::{exportal, Beallitasok, Elem};
use crate::kepernyokep::racs_tesztek::TesztMappa;
use crate::szoveg_betuk::proba_csalad;
use image::imageops::crop_imm;
use pr_render::lanc::szoveg::{sorosit, SzovegBlokk};
use std::path::PathBuf;
use std::sync::OnceLock;

const BETU: &str = "Proba 815 Felirat";
const NINCS: &str = "Nincs Ilyen 815";
const HATTER: [u8; 3] = [40, 80, 120];
const SARGA: u32 = 0xffff_ff00;

/// Téglalap: bal, fent, szélesség, magasság.
type Ter = (u32, u32, u32, u32);

fn betut_vesz_fel() -> Result<(), String> {
    static EGYSZER: OnceLock<Result<(), String>> = OnceLock::new();
    EGYSZER
        .get_or_init(|| {
            let ut = Path::new(env!("CARGO_MANIFEST_DIR")).join("ui/fonts/OpenSans-Bold.ttf");
            proba_csalad(BETU, ut)
        })
        .clone()
}

struct Album {
    mappa: TesztMappa,
    ut: PathBuf,
    foto: Foto,
}

/// Egyképes album, a képen egy sárga felirat a megadott betűcsaláddal.
fn album(nev: &str, betu: &str) -> Result<Album, String> {
    // a méret a lista egyik eleme, hogy a piszkozat és a mentett kép egész pontra essen
    album_ezzel(nev, betu, "Árvíztűrő WAV", 48.0, 0)
}

fn album_ezzel(
    nev: &str,
    betu: &str,
    tartalom: &str,
    meret: f64,
    igazitas: u32,
) -> Result<Album, String> {
    let mappa = TesztMappa::uj(nev)?;
    let ut = mappa.0.join("album");
    let kep = RgbImage::from_pixel(684, 456, Rgb(HATTER));
    let foto = foto_iras(&ut.join("a.png"), &kep, ImageFormat::Png)?;
    let mut blokk = SzovegBlokk::uj(tartalom.to_owned(), 0.1, 0.3);
    blokk.betutipus = betu.to_owned();
    blokk.meret = meret / 360.0;
    blokk.elrendezes = igazitas << 8;
    blokk.kitolto_argb = SARGA;
    let ini = format!("[a.png]\ntext={}\ntextactive=1\n", sorosit(&[blokk]));
    std::fs::write(ut.join(".picasa.ini"), ini).map_err(|h| h.to_string())?;
    Ok(Album { mappa, ut, foto })
}

/// A Slint platform szálanként egyszer állítható be, ezért minden ablak saját szálon fut.
fn kulon_szalon<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    std::thread::spawn(f)
        .join()
        .map_err(|_| "a tesztszál pánikolt".to_owned())?
}

/// A háttérben betöltött betű megérkezéséig futtatja az ütemet.
fn ulepit(p: &mut Proba) {
    for _ in 0..100 {
        slint::platform::update_timers_and_animations();
        p.kezelo.utem(&p.app);
        std::thread::sleep(Duration::from_millis(10));
    }
    let _ = p.rajzol();
}

fn nyit(album: &Album) -> Result<Proba, String> {
    let mut p = Proba::uj(&album.ut, std::slice::from_ref(&album.foto))?;
    nagy_kepet_nyit(&mut p)?;
    ulepit(&mut p);
    Ok(p)
}

/// A néző képterülete a teljes ablakképből.
fn nezo_resz(kep: &RgbImage) -> RgbImage {
    crop_imm(kep, 285, 80, kep.width() - 285, 480).to_image()
}

/// A felirat sárga festékének befoglalója a képterületen. A szövegkurzor is sárga, de a sor
/// teljes magasságában áll: a 60 képpontnál magasabb oszlop ezért nem számít.
fn sarga_doboz(kep: &RgbImage) -> Result<Ter, String> {
    let resz = nezo_resz(kep);
    let sarga = |x: u32, y: u32| {
        let p = resz.get_pixel(x, y).0;
        p[0] > 180 && p[1] > 180 && p[2] < 100
    };
    let betu_oszlop: Vec<bool> = (0..resz.width())
        .map(|x| (0..resz.height()).filter(|&y| sarga(x, y)).count() < 60)
        .collect();
    let mut hatar: Option<(u32, u32, u32, u32)> = None;
    for (x, y, _) in resz.enumerate_pixels() {
        if betu_oszlop[x as usize] && sarga(x, y) {
            let (a, b, c, d) = hatar.unwrap_or((x, y, x, y));
            hatar = Some((a.min(x), b.min(y), c.max(x), d.max(y)));
        }
    }
    let (a, b, c, d) = hatar.ok_or("nincs sárga felirat a képen")?;
    Ok((a, b, c - a + 1, d - b + 1))
}

fn nezo_kepe(nev: &str, betu: &str) -> Result<RgbImage, String> {
    let minta = album(nev, betu)?;
    kulon_szalon(move || Ok(nezo_resz(&nyit(&minta)?.rajzol())))
}

#[test]
fn tdd815_betu_a_nezo_a_felirat_sajat_betutipusaval_rajzol() -> Result<(), String> {
    betut_vesz_fel()?;
    let arial = nezo_kepe("815-betu-nezo-arial", "Arial")?;
    let sajat = nezo_kepe("815-betu-nezo-sajat", BETU)?;
    let nincs = nezo_kepe("815-betu-nezo-nincs", NINCS)?;
    assert!(arial != sajat, "a két betűcsalád képe azonos a nézőben");
    assert!(
        arial == nincs,
        "a hiányzó betűtípus nem a beépítettel rajzolódik"
    );
    Ok(())
}

/// A piszkozat és az Alkalmaz utáni mentett rajz befoglalója: hely és méret.
fn elotte_utana(minta: Album) -> Result<(), String> {
    kulon_szalon(move || {
        let mut p = nyit(&minta)?;
        panelt_nyit(&mut p)?;
        ulepit(&mut p);
        let piszkozat = sarga_doboz(&p.rajzol())?;
        p.kattint(88.0, 486.0);
        p.varj("alkalmazás", |p| {
            p.app.get_szerkeszto_allapot().aktiv_eszkoz.is_empty()
                && !p.app.global::<crate::SzovegAllapot>().get_fuggoben()
        })?;
        ulepit(&mut p);
        let mentett = sarga_doboz(&p.rajzol())?;
        assert!(
            piszkozat.0.abs_diff(mentett.0) <= 4
                && piszkozat.1.abs_diff(mentett.1) <= 4
                && piszkozat.2.abs_diff(mentett.2) <= 4
                && piszkozat.3.abs_diff(mentett.3) <= 4,
            "a piszkozat {piszkozat:?}, a mentett felirat {mentett:?}"
        );
        Ok(())
    })
}

#[test]
fn tdd815_betu_alkalmaz_utan_a_felirat_nem_ugrik() -> Result<(), String> {
    betut_vesz_fel()?;
    elotte_utana(album("815-betu-alkalmaz", BETU)?)?;
    // kétsoros, középre: a sorköz sem ugorhat (#843). A végén lenyúló betűk állnak, mert a
    // piszkozat kurzora a sor aljáig ér. A méret listás: a listán kívülit a szerkesztő a
    // legközelebbi listás mérettel mutatja, a mentett rajz viszont a sajátjával (#751).
    let ketsoros = "WAV\nÁrvíztűrő fúrógép";
    elotte_utana(album_ezzel("815-betu-alkalmaz-2", BETU, ketsoros, 30.0, 1)?)
}

fn belyegen(a: &Album) -> Result<Vec<u8>, String> {
    let szerkesztes = Szerkesztesek::uj().olvas(&a.foto.ut);
    let gyorstar = a.mappa.0.join("gyorstar");
    Ok(belyegkep_szerkesztve(&a.foto, &gyorstar, &szerkesztes, |_| {})?.rgb)
}

fn exporton(a: &Album) -> Result<Vec<u8>, String> {
    let elem = Elem {
        forras: a.foto.ut.clone(),
        taken_at_override: None,
    };
    let jelentes = exportal(&[elem], &a.mappa.0.join("cel"), &Beallitasok::default());
    let ut = jelentes
        .kesz
        .first()
        .ok_or_else(|| format!("az export hibás: {:?}", jelentes.okok))?;
    let kep = image::open(ut).map_err(|h| h.to_string())?;
    Ok(kep.into_rgb8().into_raw())
}

fn vetitesben(a: &Album) -> Result<Vec<u8>, String> {
    let (ki, be) = mpsc::channel();
    munkasok::diavetites_kep(a.foto.ut.clone(), 1, ki);
    match be.recv_timeout(VARAKOZAS) {
        Ok(Eredmeny::DiavetitesKep { kep: Some(kep), .. }) => Ok(kep.rgb),
        _ => Err("nem jött meg a dia képe".to_owned()),
    }
}

type Kirajzolo = fn(&Album) -> Result<Vec<u8>, String>;

#[test]
fn tdd815_betu_a_belyegkepen_az_exporton_es_a_vetitesben_is_a_sajat() -> Result<(), String> {
    betut_vesz_fel()?;
    let arial = album("815-betu-hatter-arial", "Arial")?;
    let sajat = album("815-betu-hatter-sajat", BETU)?;
    let nincs = album("815-betu-hatter-nincs", NINCS)?;
    let helyek: [(&str, Kirajzolo); 3] = [
        ("bélyegkép", belyegen),
        ("export", exporton),
        ("diavetítés", vetitesben),
    ];
    let mut hibak = Vec::new();
    for (hely, kirajzol) in helyek {
        let alap = kirajzol(&arial)?;
        if alap == kirajzol(&sajat)? {
            hibak.push(format!("{hely}: a két betűcsalád képe azonos"));
        }
        if alap != kirajzol(&nincs)? {
            hibak.push(format!("{hely}: a hiányzó betűtípus nem a beépített"));
        }
    }
    assert!(hibak.is_empty(), "{hibak:?}");
    Ok(())
}
