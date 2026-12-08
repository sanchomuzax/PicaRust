//! Az Időrend mozgása a felületen (#380): valódi billentyű- és egéresemények után a kijelölés
//! csak a körhinta megállásakor vált, ahogy a futó PicasaPy-ban mértük. Az órát a teszt
//! lépteti, az ütemet a felület saját időzítője adja.

use slint::Rgb8Pixel;

use super::{kovetkezo_gomb, mappa_utja, ora, savon, Pad, SZELES};

/// A zöld (kert) kártya képpontjainak vízszintes közepe.
fn kert_kozepe(rajz: &[Rgb8Pixel]) -> Result<usize, String> {
    let (osszeg, db) = rajz
        .iter()
        .enumerate()
        .filter(|(_, p)| **p == Rgb8Pixel::new(30, 200, 30))
        .fold((0, 0), |(osszeg, db), (i, _)| (osszeg + i % SZELES, db + 1));
    osszeg
        .checked_div(db)
        .ok_or_else(|| "a kert kártyája nem látszik".to_string())
}

/// A fejléc helyén lévő fehér képpontok száma (a betűk).
fn feher_betuk(rajz: &[Rgb8Pixel]) -> usize {
    (155..235)
        .flat_map(|y| (650..875).map(move |x| y * SZELES + x))
        .filter(|&i| rajz[i].r > 235 && rajz[i].g > 235 && rajz[i].b > 235)
        .count()
}

#[test]
fn a_nyil_es_a_kartyakattintas_nem_ugrik_a_celra() -> Result<(), String> {
    let pad = Pad::uj()?;
    pad.nyitva_varva()?;
    pad.proba.billentyuzik("Right")?;
    assert_eq!(pad.kijelolt(), 0, "a nyíl azonnal átváltott");
    pad.kattint(kovetkezo_gomb());
    assert_eq!(pad.kijelolt(), 0, "a gomb azonnal átváltott");
    pad.huz(savon(0.0), savon(1.2));
    assert_eq!(pad.kijelolt(), 0, "a sáv elengedése azonnal átváltott");
    // a PicasaPy fejléce az elengedés után a célkártyát mutatja
    assert_eq!(pad.felulet().get_nev(), "ejszaka");
    Ok(())
}

#[test]
fn nyilra_a_kartyak_siklanak_a_fejlec_pedig_atuszik() -> Result<(), String> {
    let pad = Pad::uj()?;
    pad.nyitva_varva()?;
    pad.kepek_megjonnek()?;
    let allo = pad.var();
    let kezdet = kert_kozepe(&allo)?;
    assert!(feher_betuk(&allo) > 20, "nincs fejléc");

    pad.proba.billentyuzik("Right")?;
    assert_eq!(pad.felulet().get_felirat_alfa(), 0.0);
    assert!(pad.felulet().get_mozog());
    assert_eq!(feher_betuk(&pad.var()), 0, "a fejléc nem halványult el");

    // fél másodpercnél a kártya úton van, a fejléc még a régi és halvány
    ora::leptet(0.5);
    let kozben = kert_kozepe(&pad.var())?;
    assert!(kozben + 50 < kezdet, "{kezdet} -> {kozben}");
    assert_eq!(pad.kijelolt(), 0);
    assert_eq!(pad.felulet().get_nev(), "kert");
    let alfa = pad.felulet().get_felirat_alfa();
    assert!(alfa > 0.0 && alfa < 1.0, "{alfa}");

    // a megállásnál vált a kijelölés, onnan úszik be az új fejléc
    ora::leptet(1.5);
    let vege = kert_kozepe(&pad.var())?;
    assert!(vege < kozben, "{kozben} -> {vege}");
    assert_eq!(pad.kijelolt(), 1);
    assert_eq!(pad.felulet().get_nev(), "tel");
    assert_eq!(pad.felulet().get_felirat_alfa(), 0.0);
    assert!(pad.felulet().get_mozog());

    ora::leptet(1.4);
    pad.var();
    assert_eq!(pad.felulet().get_felirat_alfa(), 1.0);
    assert!(!pad.felulet().get_mozog());
    Ok(())
}

#[test]
fn a_kartyakattintas_negy_masodperc_alatt_er_oda() -> Result<(), String> {
    let pad = Pad::uj()?;
    pad.nyitva_varva()?;
    // a fókusz utáni kártya a görbén x=0,823 és y=0,736
    pad.kattint((825.0, 500.0));
    ora::leptet(3.9);
    pad.var();
    assert_eq!(pad.kijelolt(), 0, "a kattintás a lépés idejével mozgott");
    ora::leptet(0.1);
    pad.var();
    assert_eq!(pad.kijelolt(), 1);
    Ok(())
}

/// A PicasaPy `closeTimeline` a `currentIndex` kártyájára lép, ami mozgás közben még a régi.
#[test]
fn mozgas_kozben_az_esc_a_regi_kartyara_visz() -> Result<(), String> {
    let pad = Pad::uj()?;
    pad.nyitva_varva()?;
    pad.proba.billentyuzik("Right")?;
    ora::leptet(0.5);
    pad.var();
    pad.proba.billentyuzik("Esc")?;
    assert!(!pad.nyitva());
    assert!(!pad.felulet().get_mozog());
    assert_eq!(
        pad.forras.borrow().mutatott,
        [mappa_utja("kert").to_string_lossy().into_owned()]
    );
    // az újranyitás álló körhintával indul
    pad.nyitva_varva()?;
    assert_eq!(pad.felulet().get_felirat_alfa(), 1.0);
    assert!(!pad.felulet().get_mozog());
    Ok(())
}
