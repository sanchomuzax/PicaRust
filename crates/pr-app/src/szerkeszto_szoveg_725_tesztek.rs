//! A felirat forgatása és kijelölése egérrel (#725): forgatófogantyú,
//! szögtapadás, forgatott doboz szerinti kattintás, váltás feliratok között,
//! Mégse, Alkalmaz és a PicasaPy képéhez mérés. Minden egérművelet valódi
//! Slint pointeresemény.

use super::szoveg_751::{nagy_kepet_nyit, panelt_nyit};
use super::*;
use pr_render::lanc::szoveg::{sorosit, SzovegBlokk, SzovegErtek};
use slint::Model as _;
use std::path::{Path, PathBuf};

#[path = "szerkeszto_szoveg_725_reszlet_tesztek.rs"]
mod reszlet;

/// A minta háttérszíne: ebből látszik, hol van a kirajzolt kép.
const HATTER: [u8; 3] = [40, 80, 120];
const KEK: [u8; 3] = [74, 144, 226];

#[derive(Clone, Copy, Debug)]
struct Teglalap {
    bal: f32,
    felso: f32,
    szel: f32,
    mag: f32,
}

impl Teglalap {
    fn kozep(self) -> (f32, f32) {
        (self.bal + self.szel / 2.0, self.felso + self.mag / 2.0)
    }
}

/// A feltételnek megfelelő képpontok befoglalója.
fn befoglalo(kep: &RgbImage, jo: impl Fn(u32, u32, [u8; 3]) -> bool) -> Result<Teglalap, String> {
    let mut hatar: Option<(u32, u32, u32, u32)> = None;
    for (x, y, p) in kep.enumerate_pixels() {
        if jo(x, y, p.0) {
            let (a, b, c, d) = hatar.unwrap_or((x, y, x, y));
            hatar = Some((a.min(x), b.min(y), c.max(x), d.max(y)));
        }
    }
    let (a, b, c, d) = hatar.ok_or("nincs a keresett képpont a képen")?;
    Ok(Teglalap {
        bal: a as f32,
        felso: b as f32,
        szel: (c - a + 1) as f32,
        mag: (d - b + 1) as f32,
    })
}

/// A kék kijelölőkeret: a doboz körül 6 képponttal.
fn kek_keret(kep: &RgbImage) -> Result<Teglalap, String> {
    befoglalo(kep, |_, _, c| c == KEK)
}

/// A fehér betűk a kép területén belül.
fn feher(kep: &RgbImage, ter: Teglalap) -> Result<Teglalap, String> {
    befoglalo(kep, |x, y, c| {
        let (x, y) = (x as f32, y as f32);
        c == [255, 255, 255]
            && x >= ter.bal
            && x < ter.bal + ter.szel
            && y >= ter.felso
            && y < ter.felso + ter.mag
    })
}

/// A képre írt felirat mintablokkja.
fn blokk(tartalom: &str, x: f64, y: f64, meret: f64) -> SzovegBlokk {
    let mut b = SzovegBlokk::uj(tartalom.to_owned(), x, y);
    b.betutipus = "Open Sans".to_owned();
    b.meret = meret / 360.0;
    b
}

struct Minta {
    _mappa: crate::kepernyokep::racs_tesztek::TesztMappa,
    album: PathBuf,
    ini: PathBuf,
    fotok: Vec<Foto>,
}

fn minta(nev: &str, blokkok: &[SzovegBlokk]) -> Result<Minta, String> {
    let mappa = crate::kepernyokep::racs_tesztek::TesztMappa::uj(nev)?;
    let album = mappa.0.join("album");
    let ini = album.join(".picasa.ini");
    let kep = RgbImage::from_pixel(720, 500, Rgb(HATTER));
    let fotok = vec![
        foto_iras(&album.join("kep-0.png"), &kep, ImageFormat::Png)?,
        foto_iras(&album.join("kep-1.png"), &kep, ImageFormat::Png)?,
    ];
    std::fs::write(
        &ini,
        format!("[kep-0.png]\ntext={}\ntextactive=1\n", sorosit(blokkok)),
    )
    .map_err(|h| h.to_string())?;
    Ok(Minta {
        _mappa: mappa,
        album,
        ini,
        fotok,
    })
}

/// Külön szálon: a Slint platform szálanként egyszer állítható be.
fn futtat(f: impl FnOnce() -> Result<(), String> + Send + 'static) -> Result<(), String> {
    std::thread::spawn(f)
        .join()
        .map_err(|_| "a tesztszál pánikolt".to_owned())?
}

/// A nagy kép, majd a Szöveg panel; a visszaadott téglalap a kirajzolt kép.
fn nyit(album: &Path, fotok: &[Foto]) -> Result<(Proba, Teglalap), String> {
    let mut p = Proba::uj(album, fotok)?;
    nagy_kepet_nyit(&mut p)?;
    panelt_nyit(&mut p)?;
    let kep = p.rajzol();
    let ter = befoglalo(&kep, |x, _, c| x > 280 && c == HATTER)?;
    Ok((p, ter))
}

fn allapot(p: &Proba) -> (String, bool, f32, f32, f32) {
    let a = p.app.global::<crate::SzovegAllapot>();
    (
        a.get_tartalom().to_string(),
        a.get_kijelolt(),
        a.get_x(),
        a.get_y(),
        a.get_forgatas(),
    )
}

fn pont(x: f32, y: f32) -> LogicalPosition {
    LogicalPosition::new(x, y)
}

fn huzas_gombbal(p: &mut Proba, utvonal: &[(f32, f32)], gomb: PointerEventButton) {
    let (x0, y0) = utvonal[0];
    p.app.window().dispatch_event(WindowEvent::PointerMoved {
        position: pont(x0, y0),
    });
    p.app.window().dispatch_event(WindowEvent::PointerPressed {
        position: pont(x0, y0),
        button: gomb,
    });
    for &(x, y) in &utvonal[1..] {
        p.app.window().dispatch_event(WindowEvent::PointerMoved {
            position: pont(x, y),
        });
        p.kezelo.utem(&p.app);
        let _ = p.rajzol();
    }
    let (x, y) = utvonal[utvonal.len() - 1];
    p.app.window().dispatch_event(WindowEvent::PointerReleased {
        position: pont(x, y),
        button: gomb,
    });
    p.kezelo.utem(&p.app);
}

/// A fogantyú 81 képpontra van a felirat közepétől, `fok` irányban.
fn fogantyu(kozep: (f32, f32), fok: f32) -> (f32, f32) {
    let (s, c) = fok.to_radians().sin_cos();
    (kozep.0 + 81.0 * c, kozep.1 + 81.0 * s)
}

/// A fogantyú megfogása `honnan` fokon, és húzás `hova` fokra, több lépésben.
fn forgat(p: &mut Proba, kozep: (f32, f32), honnan: f32, hova: f32) {
    let utvonal: Vec<(f32, f32)> = (0..=8)
        .map(|i| fogantyu(kozep, honnan + (hova - honnan) * i as f32 / 8.0))
        .collect();
    huzas_gombbal(p, &utvonal, PointerEventButton::Left);
}

fn alkalmaz(p: &mut Proba) -> Result<(), String> {
    p.kattint(88.0, 486.0);
    p.varj("alkalmazás", |p| {
        p.app.get_szerkeszto_allapot().aktiv_eszkoz.is_empty()
            && !p.app.global::<crate::SzovegAllapot>().get_fuggoben()
    })
}

fn megse(p: &mut Proba) {
    p.kattint(192.0, 486.0);
}

fn ini_blokkok(ini: &Path) -> Result<Vec<SzovegBlokk>, String> {
    let tartalom = std::fs::read_to_string(ini).map_err(|h| h.to_string())?;
    let ertek = tartalom
        .lines()
        .find_map(|sor| sor.strip_prefix("text="))
        .ok_or("nincs text= sor")?;
    match SzovegErtek::ertelmez(ertek) {
        SzovegErtek::Blokkok(blokkok) => Ok(blokkok),
        SzovegErtek::Hibas(_) => Err("hibás text= érték".to_owned()),
    }
}

/// Lapozás oda-vissza: a felirat az iniből töltődik újra.
fn ujratolt(p: &mut Proba) -> Result<(), String> {
    for (irany, index) in [(1, 1), (-1, 0)] {
        p.app.invoke_nezo_lapozas(irany);
        p.kezelo.utem(&p.app);
        p.varj("lapozás", |p| {
            p.kezelo.allapot.borrow().nezett == Some(index)
                && p.app.get_szerkeszto_allapot().szerkesztheto
        })?;
    }
    Ok(())
}

fn kozel(a: f32, b: f32, tures: f32, mi: &str) {
    assert!((a - b).abs() <= tures, "{mi}: {a} helyett {b} várt");
}

#[test]
fn tdd725_fogantyuval_forgatas_tapadassal_az_inibe_es_ujratoltve_ugyanott() -> Result<(), String> {
    let m = minta("725-forgatas", &[blokk("Forgatas", 0.4, 0.3, 48.0)])?;
    let (album, ini, fotok) = (m.album.clone(), m.ini.clone(), m.fotok.clone());
    futtat(move || {
        let (mut p, ter) = nyit(&album, &fotok)?;
        let keret = kek_keret(&p.rajzol())?;
        let kozep = keret.kozep();
        let (w, h) = (keret.szel - 12.0, keret.mag - 12.0);
        let (_, _, x0, y0, _) = allapot(&p);

        // 50 fokra húzva a tapadás 45 fokot ad.
        forgat(&mut p, kozep, 0.0, 50.0);
        let (_, kijelolt, x, y, szog) = allapot(&p);
        assert!(kijelolt, "a forgatás után is a felirat a kijelölt");
        kozel(szog, std::f32::consts::FRAC_PI_4, 1e-4, "tapadó szög");
        // a doboz a mentett bal felső sarka körül fordul (#843)
        let atlo = (w + h) * std::f32::consts::FRAC_1_SQRT_2;
        kozel(
            x * ter.szel + (w - h) * std::f32::consts::FRAC_1_SQRT_2 / 2.0,
            x0 * ter.szel + w / 2.0,
            2.0,
            "közép x",
        );
        kozel(
            y * ter.mag + atlo / 2.0,
            y0 * ter.mag + h / 2.0,
            2.0,
            "közép y",
        );

        // 90 fokig: a kék keret elfordul, a közepe helyben marad.
        forgat(&mut p, kozep, 45.0, 90.0);
        let (_, _, x, y, szog) = allapot(&p);
        kozel(szog, std::f32::consts::FRAC_PI_2, 1e-4, "90 fok");
        let allo = kek_keret(&p.rajzol())?;
        assert!(allo.mag > allo.szel * 1.5, "a keret elfordult: {allo:?}");
        kozel(allo.kozep().0, kozep.0, 1.5, "keret közepe x");
        kozel(allo.kozep().1, kozep.1, 1.5, "keret közepe y");

        alkalmaz(&mut p)?;
        let mentett = ini_blokkok(&ini)?;
        assert_eq!(mentett.len(), 1);
        kozel(
            mentett[0].forgatas as f32,
            std::f32::consts::FRAC_PI_2,
            1e-5,
            "ini szög",
        );
        kozel(mentett[0].x as f32, x, 1e-5, "ini x");
        kozel(mentett[0].y as f32, y, 1e-5, "ini y");
        // 90 foknál a doboz bal felső sarka a befoglaló jobb felső sarka (#843)
        kozel(
            ter.bal + x * ter.szel,
            allo.bal + allo.szel - 6.0,
            2.5,
            "a doboz sarka",
        );
        kozel(
            ter.felso + y * ter.mag,
            allo.felso + 6.0,
            2.5,
            "befoglaló teteje",
        );

        let elotte = feher(&p.rajzol(), ter)?;
        assert!(
            elotte.mag > elotte.szel,
            "a mentett felirat áll: {elotte:?}"
        );
        ujratolt(&mut p)?;
        let utana = feher(&p.rajzol(), ter)?;
        kozel(utana.bal, elotte.bal, 1.0, "újratöltve bal");
        kozel(utana.felso, elotte.felso, 1.0, "újratöltve teteje");
        kozel(utana.szel, elotte.szel, 1.0, "újratöltve szélesség");
        kozel(utana.mag, elotte.mag, 1.0, "újratöltve magasság");
        Ok(())
    })
}

#[test]
fn tdd725_forgatott_felirat_gepelheto_huzhato_es_visszaforgatva_ujra_allo() -> Result<(), String> {
    let m = minta("725-vissza", &[blokk("Forgatas", 0.4, 0.3, 48.0)])?;
    let (album, ini, fotok) = (m.album.clone(), m.ini.clone(), m.fotok.clone());
    futtat(move || {
        let (mut p, _) = nyit(&album, &fotok)?;
        let kozep = kek_keret(&p.rajzol())?.kozep();
        forgat(&mut p, kozep, 0.0, 90.0);

        // Forgatva a széle húzható: a felirat vele megy, a szöge marad.
        let keret = kek_keret(&p.rajzol())?;
        let (_, _, x, y, _) = allapot(&p);
        let szele = (keret.bal + 3.0, keret.kozep().1 + 60.0);
        let utvonal = [
            szele,
            (szele.0 + 20.0, szele.1 + 10.0),
            (szele.0 + 40.0, szele.1 + 20.0),
        ];
        huzas_gombbal(&mut p, &utvonal, PointerEventButton::Left);
        let (_, kijelolt, x2, y2, szog) = allapot(&p);
        assert!(
            kijelolt && x2 > x && y2 > y,
            "a húzás elvitte: {x},{y} -> {x2},{y2}"
        );
        kozel(szog, std::f32::consts::FRAC_PI_2, 1e-4, "a szög marad");
        let uj = kek_keret(&p.rajzol())?;
        kozel(
            uj.kozep().0,
            keret.kozep().0 + 40.0,
            1.5,
            "elhúzott keret x",
        );
        kozel(
            uj.kozep().1,
            keret.kozep().1 + 20.0,
            1.5,
            "elhúzott keret y",
        );

        // Forgatva is ide ír a billentyűzet.
        super::szoveg_751::gepel(&mut p, "ZZ");
        let (tartalom, ..) = allapot(&p);
        assert!(
            tartalom.contains("ZZ") && tartalom.len() == 10,
            "{tartalom}"
        );

        // Kicsit túlhúzva az egyenesnél: a szög nulla, nem teljes fordulat.
        let kozep = kek_keret(&p.rajzol())?.kozep();
        forgat(&mut p, kozep, 90.0, -1.0);
        assert_eq!(allapot(&p).4, 0.0, "a visszaforgatott felirat álló");
        alkalmaz(&mut p)?;
        assert_eq!(ini_blokkok(&ini)?[0].forgatas, 0.0);
        Ok(())
    })
}

#[test]
fn tdd725_jobb_gombbal_nem_forog_ugyanott_bal_gombbal_igen() -> Result<(), String> {
    let m = minta("725-gombok", &[blokk("Forgatas", 0.4, 0.3, 48.0)])?;
    let (album, fotok) = (m.album.clone(), m.fotok.clone());
    futtat(move || {
        let (mut p, _) = nyit(&album, &fotok)?;
        let kozep = kek_keret(&p.rajzol())?.kozep();
        let elotte = allapot(&p);
        let utvonal = [fogantyu(kozep, 0.0), fogantyu(kozep, 90.0)];
        huzas_gombbal(&mut p, &utvonal, PointerEventButton::Right);
        assert_eq!(allapot(&p), elotte, "a jobb gomb nem forgat és nem mozgat");
        huzas_gombbal(&mut p, &utvonal, PointerEventButton::Left);
        kozel(allapot(&p).4, std::f32::consts::FRAC_PI_2, 1e-4, "bal gomb");
        Ok(())
    })
}

#[test]
fn tdd725_elforgatott_es_tobbsoros_feliratra_kattintva_az_marad_kijelolt() -> Result<(), String> {
    let mut forgatott = blokk("Hosszu felirat", 0.2, 0.1, 36.0);
    forgatott.forgatas = std::f64::consts::FRAC_PI_2;
    let szomszed = blokk("Szomszed", 0.55, 0.15, 36.0);
    let tobbsoros = blokk("Elso hosszabb sor\nKet", 0.4, 0.55, 36.0);
    let m = minta("725-kattintas", &[forgatott, szomszed, tobbsoros])?;
    let (album, fotok) = (m.album.clone(), m.fotok.clone());
    futtat(move || {
        let (mut p, _) = nyit(&album, &fotok)?;
        // A 90 fokos felirat keretének vége messze kívül esik az álló dobozon.
        let allo = kek_keret(&p.rajzol())?;
        let kozep = allo.kozep();
        for (dx, dy) in [
            (0.0, 0.0),
            (0.0, allo.mag / 2.0 - 10.0),
            (0.0, 10.0 - allo.mag / 2.0),
        ] {
            let elotte = allapot(&p);
            p.kattint(kozep.0 + dx, kozep.1 + dy);
            let utana = allapot(&p);
            assert_eq!(utana, elotte, "kattintás ({dx}, {dy}): marad a kijelölt");
        }
        // A szomszéd a saját területén kijelölhető.
        let kep = p.rajzol();
        let ter = befoglalo(&kep, |x, _, c| x > 280 && c == HATTER)?;
        let a = p.app.global::<crate::SzovegAllapot>();
        let masik = a.get_blokkok().row_data(0).ok_or("nincs szomszéd")?;
        assert_eq!(masik.tartalom.as_str(), "Szomszed");
        p.kattint(
            ter.bal + masik.x * ter.szel + 40.0,
            ter.felso + masik.y * ter.mag + 12.0,
        );
        assert_eq!(allapot(&p).0, "Szomszed");
        assert!(allapot(&p).1);

        // Többsoros: a második sor jobb oldali, üres részére kattintva is ő.
        let a = p.app.global::<crate::SzovegAllapot>();
        let sorok = a
            .get_blokkok()
            .iter()
            .find(|b| b.tartalom.contains('\n'))
            .ok_or("nincs többsoros blokk")?;
        let (bx, by) = (ter.bal + sorok.x * ter.szel, ter.felso + sorok.y * ter.mag);
        p.kattint(bx + 20.0, by + 20.0);
        assert_eq!(allapot(&p).0, "Elso hosszabb sor\nKet");
        let keret = kek_keret(&p.rajzol())?;
        let elotte = allapot(&p);
        p.kattint(
            keret.bal + keret.szel - 12.0,
            keret.felso + keret.mag - 14.0,
        );
        assert_eq!(allapot(&p), elotte, "a második sor sem tesz új feliratot");
        Ok(())
    })
}

#[test]
fn tdd725_a_talalati_terulet_az_elforgatott_doboz() -> Result<(), String> {
    let m = minta("725-talalat", &[blokk("Hosszu felirat", 0.3, 0.3, 36.0)])?;
    let (album, fotok) = (m.album.clone(), m.fotok.clone());
    futtat(move || {
        let (mut p, _) = nyit(&album, &fotok)?;
        let keret = kek_keret(&p.rajzol())?;
        let kozep = keret.kozep();
        let (w, h) = (keret.szel - 12.0, keret.mag - 12.0);
        forgat(&mut p, kozep, 0.0, 45.0);
        let atlo = (w + h) * std::f32::consts::FRAC_1_SQRT_2;
        // a 45 fokos doboz hossztengelyén, a vége közelében: ő marad
        let elotte = allapot(&p);
        let t = (w / 2.0 - 12.0) * std::f32::consts::FRAC_1_SQRT_2;
        p.kattint(kozep.0 + t, kozep.1 + t);
        assert_eq!(
            allapot(&p),
            elotte,
            "a hossztengely vége a felirathoz tartozik"
        );
        // a tengelyirányú befoglaló sarka már a dobozon kívül van
        p.kattint(kozep.0 + atlo / 2.0 - 6.0, kozep.1 - atlo / 2.0 + 6.0);
        let (tartalom, kijelolt, x, y, _) = allapot(&p);
        // #751: a beírt szöveg piszkozatként az új helyre kerül
        assert!(
            !kijelolt && tartalom == elotte.0 && (x, y) != (elotte.2, elotte.3),
            "a befoglaló sarkán új felirat helye lesz: {tartalom}"
        );
        Ok(())
    })
}

#[test]
fn tdd725_feliratok_kozott_valtva_a_mozgatas_es_forgatas_megmarad() -> Result<(), String> {
    let elso = blokk("Elso felirat", 0.15, 0.2, 36.0);
    let masik = blokk("Masik felirat", 0.55, 0.65, 36.0);
    let m = minta("725-valtas", &[elso, masik])?;
    let (album, ini, fotok) = (m.album.clone(), m.ini.clone(), m.fotok.clone());
    futtat(move || {
        let (mut p, ter) = nyit(&album, &fotok)?;
        let keret = kek_keret(&p.rajzol())?;
        forgat(&mut p, keret.kozep(), 0.0, 90.0);
        let (_, _, x1, y1, szog1) = allapot(&p);
        kozel(szog1, std::f32::consts::FRAC_PI_2, 1e-4, "első szöge");

        // a másik felirat kijelölése, majd húzás a keret felső sávján
        p.kattint(
            ter.bal + 0.55 * ter.szel + 30.0,
            ter.felso + 0.65 * ter.mag + 15.0,
        );
        assert_eq!(allapot(&p).0, "Masik felirat");
        // az első a forgatott helyén marad a képen
        let a = p.app.global::<crate::SzovegAllapot>();
        let kint = a.get_blokkok().row_data(0).ok_or("nincs első blokk")?;
        kozel(kint.x, x1, 1e-5, "az első x");
        kozel(kint.y, y1, 1e-5, "az első y");
        kozel(kint.forgatas, szog1, 1e-5, "az első szöge váltás után");
        let keret = kek_keret(&p.rajzol())?;
        let (fx, fy) = (keret.bal + 20.0, keret.felso + 2.0);
        p.huz(fx, fy, fx + 50.0, fy - 40.0);
        let (_, _, x2, y2, _) = allapot(&p);
        kozel(x2, 0.55 + 50.0 / ter.szel, 0.004, "a másik x");
        kozel(y2, 0.65 - 40.0 / ter.mag, 0.004, "a másik y");

        // vissza az elsőre (az elforgatott dobozára kattintva): a változása él
        p.kattint(
            ter.bal + x1 * ter.szel - 20.0,
            ter.felso + y1 * ter.mag + 40.0,
        );
        let (tartalom, _, x, y, szog) = allapot(&p);
        assert_eq!(tartalom, "Elso felirat");
        kozel(x, x1, 1e-5, "visszaváltva x");
        kozel(y, y1, 1e-5, "visszaváltva y");
        kozel(szog, szog1, 1e-5, "visszaváltva szög");

        alkalmaz(&mut p)?;
        let mentett = ini_blokkok(&ini)?;
        assert_eq!(mentett.len(), 2, "nem készült harmadik blokk");
        kozel(mentett[0].x as f32, x1, 1e-5, "ini első x");
        kozel(mentett[0].y as f32, y1, 1e-5, "ini első y");
        kozel(mentett[0].forgatas as f32, szog1, 1e-5, "ini első szög");
        kozel(mentett[1].x as f32, x2, 1e-5, "ini másik x");
        kozel(mentett[1].y as f32, y2, 1e-5, "ini másik y");
        Ok(())
    })
}

#[test]
fn tdd725_a_megse_a_mozgatast_es_a_forgatast_is_visszavonja() -> Result<(), String> {
    let elso = blokk("Elso felirat", 0.15, 0.2, 36.0);
    let masik = blokk("Masik felirat", 0.55, 0.65, 36.0);
    let m = minta("725-megse", &[elso, masik])?;
    let (album, ini, fotok) = (m.album.clone(), m.ini.clone(), m.fotok.clone());
    let eredeti = std::fs::read(&m.ini).map_err(|h| h.to_string())?;
    futtat(move || {
        // a panel megnyitása előtt mérve: nyitva a szövegkurzor is fehér
        let mut p = Proba::uj(&album, &fotok)?;
        nagy_kepet_nyit(&mut p)?;
        let nezo = p.rajzol();
        let ter = befoglalo(&nezo, |x, _, c| x > 280 && c == HATTER)?;
        let elotte = feher(&nezo, ter)?;
        panelt_nyit(&mut p)?;
        let keret = kek_keret(&p.rajzol())?;
        forgat(&mut p, keret.kozep(), 0.0, 90.0);
        p.kattint(
            ter.bal + 0.55 * ter.szel + 30.0,
            ter.felso + 0.65 * ter.mag + 15.0,
        );
        let keret = kek_keret(&p.rajzol())?;
        let (fx, fy) = (keret.bal + 20.0, keret.felso + 2.0);
        p.huz(fx, fy, fx + 50.0, fy - 40.0);
        megse(&mut p);
        assert_eq!(std::fs::read(&ini).map_err(|h| h.to_string())?, eredeti);
        let utana = feher(&p.rajzol(), ter)?;
        kozel(utana.bal, elotte.bal, 1.0, "Mégse után bal");
        kozel(utana.felso, elotte.felso, 1.0, "Mégse után teteje");
        kozel(utana.szel, elotte.szel, 2.0, "Mégse után szélesség");
        kozel(utana.mag, elotte.mag, 2.0, "Mégse után magasság");
        panelt_nyit(&mut p)?;
        let (_, _, x, y, szog) = allapot(&p);
        assert_eq!((x, y, szog), (0.15, 0.2, 0.0));
        Ok(())
    })
}

#[test]
fn tdd725_a_kep_szelen_forgatva_a_kozep_helyben_marad() -> Result<(), String> {
    let m = minta(
        "725-szel",
        &[blokk("Hosszu szeli felirat", 0.05, 0.02, 36.0)],
    )?;
    let (album, ini, fotok) = (m.album.clone(), m.ini.clone(), m.fotok.clone());
    futtat(move || {
        let (mut p, ter) = nyit(&album, &fotok)?;
        let keret = kek_keret(&p.rajzol())?;
        let kozep = keret.kozep();
        let (w, h) = (keret.szel - 12.0, keret.mag - 12.0);
        let (_, _, x0, y0, _) = allapot(&p);
        forgat(&mut p, kozep, 0.0, 90.0);
        let (_, _, x, y, szog) = allapot(&p);
        kozel(szog, std::f32::consts::FRAC_PI_2, 1e-4, "90 fok");
        assert!(
            y < 0.0,
            "a befoglaló teteje a kép fölé lóg, nincs levágva: {y}"
        );
        kozel(
            x * ter.szel - h / 2.0,
            x0 * ter.szel + w / 2.0,
            2.0,
            "közép x",
        );
        kozel(
            y * ter.mag + w / 2.0,
            y0 * ter.mag + h / 2.0,
            2.0,
            "közép y",
        );
        alkalmaz(&mut p)?;
        let mentett = ini_blokkok(&ini)?;
        kozel(mentett[0].y as f32, y, 1e-5, "ini y negatív marad");
        kozel(mentett[0].x as f32, x, 1e-5, "ini x");
        Ok(())
    })
}

/// A kivágás összevetése a PicasaPy azonos állapotú képének azonos részével.
fn merj(
    kep: &RgbImage,
    kozep: (u32, u32),
    referencia: (&str, u32, u32),
    resz: (i32, i32, u32, u32),
    mappa: &Path,
    nev: &str,
) -> Result<bool, String> {
    let (ref_nev, ref_szel, ref_mag) = referencia;
    let (dx, dy, szel, mag) = resz;
    let x = u32::try_from(kozep.0 as i32 + dx).map_err(|h| h.to_string())?;
    let y = u32::try_from(kozep.1 as i32 + dy).map_err(|h| h.to_string())?;
    let sajat = mappa.join(format!("{nev}.png"));
    image::imageops::crop_imm(kep, x, y, szel, mag)
        .to_image()
        .save(&sajat)
        .map_err(|h| h.to_string())?;
    let teljes = image::open(crate::kepernyokep::picasapy_referencia_fajl(ref_nev)?)
        .map_err(|h| h.to_string())?
        .to_rgb8();
    let rx = u32::try_from(ref_szel as i32 / 2 + dx).map_err(|h| h.to_string())?;
    let ry = u32::try_from(ref_mag as i32 / 2 + dy).map_err(|h| h.to_string())?;
    let vart = mappa.join(format!("{nev}-picasapy.png"));
    image::imageops::crop_imm(&teljes, rx, ry, szel, mag)
        .to_image()
        .save(&vart)
        .map_err(|h| h.to_string())?;
    let e = crate::kepernyokep::png_osszevetese(&sajat, &vart, 64)?;
    // Közvetlenül a kimenetre, hogy átmenő próbánál is látsszon.
    let sor = format!(
        "FELULETHUSEG: {nev} terulet={x},{y},{szel}x{mag} kuszob=64 eltero={}/{}\n",
        e.eltero_pixel, e.osszes_pixel
    );
    std::io::Write::write_all(&mut std::io::stdout(), sor.as_bytes()).map_err(|h| h.to_string())?;
    // legfeljebb 5% eltérés
    Ok(e.eltero_pixel * 20 <= e.osszes_pixel)
}

#[test]
fn tdd725_forgatott_felirat_a_picasapy_kepehez_merve() -> Result<(), String> {
    let mappa = crate::kepernyokep::racs_tesztek::TesztMappa::uj("725-meres")?;
    let album = mappa.0.join("album");
    let ki = mappa.0.clone();
    let kep = RgbImage::from_pixel(320, 240, Rgb([70, 110, 160]));
    let foto = foto_iras(&album.join("kep-0.png"), &kep, ImageFormat::Png)?;
    let felirat = blokk("Forgatás", 0.5, 0.35, 48.0);
    std::fs::write(
        album.join(".picasa.ini"),
        format!("[kep-0.png]\ntext={}\ntextactive=1\n", sorosit(&[felirat])),
    )
    .map_err(|h| h.to_string())?;
    futtat(move || {
        let mut p = Proba::uj(&album, &[foto])?;
        nagy_kepet_nyit(&mut p)?;
        panelt_nyit(&mut p)?;
        let kep = p.rajzol();
        let keret = kek_keret(&kep)?;
        let kozep = (
            (2 * keret.bal as u32 + keret.szel as u32 - 1) / 2,
            (2 * keret.felso as u32 + keret.mag as u32 - 1) / 2,
        );
        let all = ("picasapy-szoveg-forgatas/kijelolt-0.png", 340, 180);
        let egesz = (-170, -90, 340, 180);
        let jo_0 = merj(&kep, kozep, all, egesz, &ki, "szoveg-kijelolt-0fok")?;
        // csak a fogantyú magja: nélküle ez a mérés elbukik
        let gomb = (58, -4, 29, 9);
        let gomb_0 = merj(&kep, kozep, all, gomb, &ki, "szoveg-fogantyu-0fok")?;
        forgat(&mut p, keret.kozep(), 0.0, 90.0);
        let kep = p.rajzol();
        let allo = ("picasapy-szoveg-forgatas/kijelolt-90.png", 180, 340);
        let egesz = (-90, -170, 180, 340);
        let jo_90 = merj(&kep, kozep, allo, egesz, &ki, "szoveg-forgatott-90fok")?;
        // a fogantyú alatti betűél (jobbra) kimarad a kivágásból
        let gomb = (-4, 58, 7, 29);
        let gomb_90 = merj(&kep, kozep, allo, gomb, &ki, "szoveg-fogantyu-90fok")?;
        assert_eq!(
            [jo_0, gomb_0, jo_90, gomb_90],
            [true; 4],
            "5% fölötti eltérés (0 fok, fogantyú, 90 fok, fogantyú)"
        );
        Ok(())
    })
}
