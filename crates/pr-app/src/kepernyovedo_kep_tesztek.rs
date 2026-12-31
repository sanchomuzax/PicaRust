//! Mért képösszevetés a futtatott PicasaPy ablakával (#996). A referencia a
//! `tests/kepernyovedo_kep_picasapy.py` futtatásával készül, a `referencia/README.md` szerint.

use super::*;
use std::io::Write;

/// A megengedett eltérő képpontarány 64-es csatornaküszöbön.
const HATAR: f64 = 0.05;

fn rajzol(proba: &mut Proba) -> image::RgbImage {
    lep(proba);
    proba.ablak.request_redraw();
    let mut puffer = vec![slint::Rgb8Pixel::default(); 1000 * 680];
    proba.ablak.draw_if_needed(|rajzolo| {
        rajzolo.render(&mut puffer, 1000);
    });
    image::RgbImage::from_fn(1000, 680, |x, y| {
        let pont = puffer[(y * 1000 + x) as usize];
        image::Rgb([pont.r, pont.g, pont.b])
    })
}

/// A referencia a GNOME asztalon mért, ugyanazt az üzenetet kell mutatni.
fn gnome_uzenet(proba: &Proba) {
    let tetlen = tamogatas::tetlen_allapot(
        true,
        &|nev| (nev == "XDG_CURRENT_DESKTOP").then(|| "GNOME".to_owned()),
        &|| true,
    );
    tetlen_beallit(&proba.app, &tetlen);
}

fn ki(sor: String) -> Result<(), String> {
    std::io::stdout()
        .write_all(sor.as_bytes())
        .map_err(|hiba| hiba.to_string())
}

/// Az ablak kivágása a referencia méretében; a magasságnak egyeznie kell.
fn vagd(k: &mut Kornyezet) -> (image::RgbImage, u32) {
    let teteje = k.elrendezes().teteje as u32;
    let magassag = k.elrendezes().magassag as u32;
    let kep = rajzol(&mut k.proba);
    let vagott = image::imageops::crop_imm(&kep, 250, teteje, 500, magassag).to_image();
    (vagott, teteje)
}

fn minta(nev: &str) -> Result<image::RgbImage, String> {
    let ut =
        crate::kepernyokep::picasapy_referencia_fajl(&format!("picasapy-kepernyovedo/{nev}.png"))?;
    Ok(image::open(ut)
        .map_err(|hiba| hiba.to_string())?
        .into_rgb8())
}

/// `terulet` az ablakon belüli `(x, y, szélesség, magasság)`.
fn elteres(
    sajat: &image::RgbImage,
    minta: &image::RgbImage,
    terulet: (u32, u32, u32, u32),
) -> Result<(usize, usize), String> {
    let (x, y, szeles, magas) = terulet;
    let egyik = image::imageops::crop_imm(minta, x, y, szeles, magas).to_image();
    let masik = image::imageops::crop_imm(sajat, x, y, szeles, magas).to_image();
    let eredmeny = crate::kepernyokep::kepek_osszevetese(&egyik, &masik, 64)?;
    Ok((eredmeny.eltero_pixel, eredmeny.osszes_pixel))
}

/// Összeveti a megadott területet, kiírja a mérés sorát, és a határon túl bukik.
fn merj(
    k: &mut Kornyezet,
    allapot: &str,
    nev: &str,
    terulet: (u32, u32, u32, u32),
    hatar: f64,
) -> Result<(), String> {
    let (sajat, teteje) = vagd(k);
    let minta = minta(nev)?;
    let minta_meret = minta.dimensions();
    // a teljes képnél a lenyíló referenciája az egész gazdaablak
    let minta = if minta_meret.0 == 1000 {
        let fent = (680 - sajat.height()).div_ceil(2);
        image::imageops::crop_imm(&minta, 250, fent, 500, sajat.height()).to_image()
    } else {
        minta
    };
    assert_eq!(
        sajat.dimensions(),
        minta.dimensions(),
        "{nev}: az ablak mérete"
    );
    let (eltero, osszes) = elteres(&sajat, &minta, terulet)?;
    let (x, y, szeles, magas) = terulet;
    ki(format!(
        "FELULETHUSEG: {allapot} terulet={},{},{szeles}x{magas} kuszob=64 eltero={eltero}/{osszes}\n",
        250 + x,
        teteje + y
    ))?;
    assert!(
        eltero as f64 / osszes as f64 <= hatar,
        "{allapot}: {eltero}/{osszes} eltérő képpont"
    );
    Ok(())
}

/// Megnyitott ablak a referencia állapotában; a mappák névsorrendben, mint a mérésben.
fn nyitott(k: &mut Kornyezet) -> Result<(), String> {
    k.nyit()?;
    let b = bekotes().ok_or("nincs bekötés")?;
    b.mappak.borrow_mut().sort_by(|a, c| a.nev.cmp(&c.nev));
    felulet_frissit(&k.proba.app);
    gnome_uzenet(&k.proba);
    lep(&mut k.proba);
    Ok(())
}

fn teljes(k: &Kornyezet) -> (u32, u32, u32, u32) {
    (0, 0, 500, k.elrendezes().magassag as u32)
}

#[test]
fn az_ures_lista_a_picasapy_ablaka() -> Result<(), String> {
    let mut k = Kornyezet::felepit("", false, &|gyoker| {
        for nev in ["egy", "ketto"] {
            std::fs::remove_dir_all(gyoker.join(nev)).map_err(|hiba| hiba.to_string())?;
        }
        Ok(())
    })?;
    nyitott(&mut k)?;
    let terulet = teljes(&k);
    merj(&mut k, "ures", "ures", terulet, HATAR)
}

#[test]
fn a_mappas_lista_a_picasapy_ablaka() -> Result<(), String> {
    let mut k = Kornyezet::uj("")?;
    nyitott(&mut k)?;
    let terulet = teljes(&k);
    merj(&mut k, "mappak", "mappak", terulet, HATAR)
}

fn albumos() -> Result<Kornyezet, String> {
    let mut k = Kornyezet::uj("screensaver/photoPaths=/kepek/a.jpg;/kepek/b.jpg\n")?;
    let album = |token: &str, nev: &str| crate::AlbumElem {
        token: token.into(),
        nev: nev.into(),
        db: 3,
        kulonleges: false,
        mutat_darab: true,
    };
    k.proba.app.set_albumok(ModelRc::new(VecModel::from(vec![
        album("a1", "Nyaralás"),
        album("a2", "Családi képek"),
    ])));
    nyitott(&mut k)?;
    let pont = k.forras_pont("album:a2")?;
    bal(&mut k.proba, pont);
    Ok(k)
}

#[test]
fn az_albumos_lista_a_picasapy_ablaka_es_a_lenyilo_is() -> Result<(), String> {
    let mut k = albumos()?;
    let terulet = teljes(&k);
    merj(&mut k, "albumos", "albumos", terulet, HATAR)?;
    let effekt = k.elrendezes().effekt as u32;
    // billentyűzettel nyitva, mint a referencia: a kiemelés a jelenlegi tételen áll
    let hatas = k.proba.app.global::<KepernyovedoFokusz>().get_hatas();
    k.allapot().set_fokusz_fajta(hatas);
    gepel(&mut k.proba, " ");
    let terulet = teljes(&k);
    merj(&mut k, "lenyilo", "lenyilo", terulet, HATAR)?;
    merj(
        &mut k,
        "lenyilo-lista",
        "lenyilo",
        (104, effekt, 390, 147),
        HATAR,
    )
}

#[test]
fn a_fokuszgyuruk_a_picasapy_szerint_latszanak() -> Result<(), String> {
    let mut k = albumos()?;
    let fokusz = k.proba.app.global::<KepernyovedoFokusz>();
    let effekt = k.elrendezes().effekt as u32;
    let elonezet = k.elrendezes().elonezet as u32;
    // (referencia, fókusz, a vezérlő területe, határ)
    let esetek = [
        (
            "fokusz-jelolo",
            fokusz.get_forras(),
            (12, 69, 14, 14),
            HATAR,
        ),
        (
            "fokusz-hatas",
            fokusz.get_hatas(),
            (104, effekt, 390, 25),
            HATAR,
        ),
        (
            "fokusz-csuszka",
            fokusz.get_csuszka(),
            (113, effekt + 37, 13, 13),
            HATAR,
        ),
        (
            "fokusz-elonezet",
            fokusz.get_elonezet(),
            // csak a keret sávja: a felirat betűsimítása a teljes ablak mérésében van
            (414, elonezet, 80, 4),
            HATAR,
        ),
    ];
    for (nev, fajta, terulet, hatar) in esetek {
        k.allapot().set_fokusz_lathato(false);
        // ellenpróba: gyűrű nélkül a terület eltér, a mérés érzékeny a hiányára
        let (nelkul, _) = vagd(&mut k);
        let (eltero, osszes) = elteres(&nelkul, &minta(nev)?, terulet)?;
        assert!(
            eltero as f64 / osszes as f64 > hatar,
            "{nev}: a határ nem venné észre a hiányzó gyűrűt ({eltero}/{osszes})"
        );
        k.allapot().set_fokusz_fajta(fajta);
        k.allapot().set_fokusz_forras(0);
        k.allapot().set_fokusz_lathato(true);
        merj(&mut k, nev, nev, terulet, hatar)?;
    }
    Ok(())
}
