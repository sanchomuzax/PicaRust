//! A mentett felirat a nézőben a közös rajzolóval (#815): a PicasaPy nézőjével összevetve,
//! forgatott és nagy képen is, félig átlátszóan, valamint a forgatott képen a forrás
//! koordinátáiban szerkesztve. A referenciát a
//! `crates/pr-app/tests/nezo_felirat_815_picasapy.py` készíti.

use super::szoveg_751::{gepel, nagy_kepet_nyit, panelt_nyit};
use super::*;
use image::imageops::crop_imm;
use pr_render::lanc::szoveg::{SzovegBlokk, SzovegErtek};
use std::path::PathBuf;

/// A minta háttérszíne: ebből látszik, hol van a kirajzolt kép.
const HATTER: [u8; 3] = [40, 80, 120];
const KUSZOB: u8 = 64;
/// A feliratok sávja a 684x456-os forráskép képpontjaiban: bal, fent, jobb, lent.
const FELIRATOK: [(&str, [u32; 4]); 3] = [
    ("korvonalas", [50, 55, 295, 225]),
    ("vastag", [360, 80, 510, 145]),
    ("dolt", [190, 300, 420, 360]),
];

/// Téglalap: bal, fent, szélesség, magasság.
type Ter = (u32, u32, u32, u32);

fn futtat(f: impl FnOnce() -> Result<(), String> + Send + 'static) -> Result<(), String> {
    std::thread::spawn(f)
        .join()
        .map_err(|_| "a tesztszál pánikolt".to_owned())?
}

fn referencia(nev: &str) -> Result<PathBuf, String> {
    picasapy_referencia_fajl(&format!("picasapy-nezo-815/{nev}"))
}

fn referencia_kep(nev: &str) -> Result<RgbImage, String> {
    let ut = referencia(&format!("{nev}.png"))?;
    Ok(image::open(ut).map_err(|h| h.to_string())?.into_rgb8())
}

/// A feltételnek megfelelő képpontok befoglalója a `sav` területen.
fn befoglalo(kep: &RgbImage, sav: Ter, jo: impl Fn([u8; 3]) -> bool) -> Result<Ter, String> {
    let mut hatar: Option<(u32, u32, u32, u32)> = None;
    for y in sav.1..(sav.1 + sav.3).min(kep.height()) {
        for x in sav.0..(sav.0 + sav.2).min(kep.width()) {
            if jo(kep.get_pixel(x, y).0) {
                let (a, b, c, d) = hatar.unwrap_or((x, y, x, y));
                hatar = Some((a.min(x), b.min(y), c.max(x), d.max(y)));
            }
        }
    }
    let (a, b, c, d) = hatar.ok_or_else(|| format!("nincs keresett képpont itt: {sav:?}"))?;
    Ok((a, b, c - a + 1, d - b + 1))
}

/// A kirajzolt kép téglalapja a teljes ablakképen.
fn kep_terulete(ablak: &RgbImage) -> Result<Ter, String> {
    befoglalo(ablak, (285, 80, ablak.width() - 285, 480), |c| c == HATTER)
}

/// A forráskép sávja a `lepes` negyedfordulattal elforgatott, `szel` x `mag` méretű látott
/// képen.
fn latott_sav([x0, y0, x1, y1]: [u32; 4], lepes: u8, (szel, mag): (u32, u32)) -> Ter {
    let (a, b, c, d) = match lepes {
        1 => (456 - y1, x0, 456 - y0, x1),
        2 => (684 - x1, 456 - y1, 684 - x0, 456 - y0),
        _ => (x0, y0, x1, y1),
    };
    let (teljes_szel, teljes_mag) = if lepes == 1 { (456, 684) } else { (684, 456) };
    let vizszintes = |v: u32| v * szel / teljes_szel;
    let fuggoleges = |v: u32| v * mag / teljes_mag;
    (
        vizszintes(a),
        fuggoleges(b),
        vizszintes(c - a),
        fuggoleges(d - b),
    )
}

/// A PicasaPy offscreen Qt rajzolója a negyedfordulattal forgatott képet mindkét irányban
/// fél képponttal eltolva mintavételezi (a négy szomszéd átlaga); a mi képünkön ugyanez.
fn fel_keppontos(kep: &RgbImage) -> RgbImage {
    RgbImage::from_fn(kep.width(), kep.height(), |x, y| {
        let (x1, y1) = ((x + 1).min(kep.width() - 1), (y + 1).min(kep.height() - 1));
        let mut osszeg = [0u16; 3];
        for (a, b) in [(x, y), (x1, y), (x, y1), (x1, y1)] {
            for (o, &c) in osszeg.iter_mut().zip(&kep.get_pixel(a, b).0) {
                *o += u16::from(c);
            }
        }
        Rgb(osszeg.map(|o| u8::try_from((o + 2) / 4).unwrap_or(u8::MAX)))
    })
}

/// A két kép egy feliratának összevetése; a `terulet` az ablak koordinátáiban áll.
/// A `jel` `FELULETHUSEG`, a csak tájékoztató, nem vizsgált mérésnél `FELULETHUSEG-NYERS`.
fn osszevet(
    jel: &str,
    ablak: &RgbImage,
    vart: &RgbImage,
    (ablak_kep, vart_kep): (Ter, Ter),
    sav: Ter,
    nev: &str,
) -> Result<Option<String>, String> {
    let vart_sav = (vart_kep.0 + sav.0, vart_kep.1 + sav.1, sav.2, sav.3);
    let (x, y, szel, mag) = befoglalo(vart, vart_sav, |c| c != HATTER)?;
    let ax = ablak_kep.0 + x - vart_kep.0;
    let ay = ablak_kep.1 + y - vart_kep.1;
    let elteres = kepek_osszevetese(
        &crop_imm(ablak, ax, ay, szel, mag).to_image(),
        &crop_imm(vart, x, y, szel, mag).to_image(),
        KUSZOB,
    )?;
    let sor = format!(
        "{jel}: nezo-815-{nev} terulet={ax},{ay},{szel}x{mag} kuszob={KUSZOB} eltero={}/{}\n",
        elteres.eltero_pixel, elteres.osszes_pixel
    );
    std::io::stdout()
        .write_all(sor.as_bytes())
        .map_err(|h| h.to_string())?;
    Ok((elteres.eltero_pixel * 20 > elteres.osszes_pixel).then_some(sor))
}

struct Album {
    _mappa: crate::kepernyokep::racs_tesztek::TesztMappa,
    ut: PathBuf,
    ini: PathBuf,
    fotok: Vec<Foto>,
}

/// Egyképes album: a kép a `meret` méretű egyszínű minta, az ini a megadott tartalom.
fn album(nev: &str, meret: (u32, u32), ini_tartalom: &str) -> Result<Album, String> {
    let mappa = crate::kepernyokep::racs_tesztek::TesztMappa::uj(nev)?;
    let ut = mappa.0.join("album");
    let kep = RgbImage::from_pixel(meret.0, meret.1, Rgb(HATTER));
    let fotok = vec![foto_iras(&ut.join("a.png"), &kep, ImageFormat::Png)?];
    let ini = ut.join(".picasa.ini");
    std::fs::write(&ini, ini_tartalom).map_err(|h| h.to_string())?;
    Ok(Album {
        _mappa: mappa,
        ut,
        ini,
        fotok,
    })
}

fn referencia_ini(nev: &str) -> Result<String, String> {
    std::fs::read_to_string(referencia(&format!("{nev}.ini"))?).map_err(|h| h.to_string())
}

fn nyit(album: &Album) -> Result<Proba, String> {
    let mut p = Proba::uj(&album.ut, &album.fotok)?;
    nagy_kepet_nyit(&mut p)?;
    Ok(p)
}

fn alkalmaz(p: &mut Proba) -> Result<(), String> {
    p.kattint(88.0, 486.0);
    p.varj("alkalmazás", |p| {
        p.app.get_szerkeszto_allapot().aktiv_eszkoz.is_empty()
            && !p.app.global::<crate::SzovegAllapot>().get_fuggoben()
    })
}

fn esemeny(p: &mut Proba, muvelet: &str, ertek: f32) {
    p.app.invoke_szerkeszto_esemeny(muvelet.into(), ertek);
    p.kezelo.utem(&p.app);
}

fn elso_blokk(ini: &Path) -> Result<SzovegBlokk, String> {
    let tartalom = std::fs::read_to_string(ini).map_err(|h| h.to_string())?;
    let ertek = tartalom
        .lines()
        .find_map(|sor| sor.strip_prefix("text="))
        .ok_or("nincs text= sor")?;
    match SzovegErtek::ertelmez(ertek) {
        SzovegErtek::Blokkok(blokkok) => blokkok.into_iter().next().ok_or("nincs blokk".into()),
        SzovegErtek::Hibas(_) => Err("hibás text= érték".to_owned()),
    }
}

/// A PicasaPy elforgatva a befoglaló bal felső sarkának veszi a tárolt pontot, mi (#843) az
/// eredeti Picasát követve a doboz bal felső sarkának. A 0,5 radiánnal forgatott felirat ezért
/// a befoglaló túlnyúlásával (`H * méret * sormagasság * sin 0,5`) jobbra kerül, hogy a
/// PicasaPy képének helyére essen.
fn picasapy_helyere(ini: &str, (szel, mag): (u32, u32)) -> String {
    // az Open Sans sormagassága a betűmérethez képest: (2189 + 600) / 2048
    const SORMAGASSAG: f64 = 1.3618;
    let arany = f64::from(mag) / f64::from(szel);
    [
        (0.080_000, "0.120000,0.100000,0.500000", 0.1),
        (0.079_687, "0.120614,0.098684,0.500000", 0.098_684),
    ]
    .iter()
    .fold(ini.to_owned(), |ini, &(x, maradek, meret)| {
        let uj = x + meret * SORMAGASSAG * 0.5_f64.sin() * arany;
        ini.replace(&format!("{x:.6},{maradek}"), &format!("{uj:.6},{maradek}"))
    })
}

/// Egy állapot három feliratának 5% fölötti eltérései.
fn allapot_elteresei(nev: &str, lepes: u8, meret: (u32, u32)) -> Result<Vec<String>, String> {
    let ini = picasapy_helyere(&referencia_ini(nev)?, meret);
    let minta = album(&format!("815-{nev}"), meret, &ini)?;
    let mut p = nyit(&minta)?;
    let ablak = p.rajzol();
    let vart = referencia_kep(nev)?;
    let kepek = (kep_terulete(&ablak)?, kep_terulete(&vart)?);
    assert_eq!(
        (kepek.0 .2, kepek.0 .3),
        (kepek.1 .2, kepek.1 .3),
        "{nev}: a kirajzolt kép mérete"
    );
    let mut hibak = Vec::new();
    for (felirat, sav) in FELIRATOK {
        let sav = latott_sav(sav, lepes, (kepek.1 .2, kepek.1 .3));
        let cim = format!("{nev}-{felirat}");
        if nev == "forgatas1" {
            osszevet("FELULETHUSEG-NYERS", &ablak, &vart, kepek, sav, &cim)?;
            let atlagolt = fel_keppontos(&ablak);
            hibak.extend(osszevet(
                "FELULETHUSEG",
                &atlagolt,
                &vart,
                kepek,
                sav,
                &cim,
            )?);
        } else if nev == "nagy" && felirat == "vastag" {
            // A néző a nagy képet legalább 1024x768-ra dekódolja és onnan kicsinyít, a
            // PicasaPy 2560-ból: az 1 képpontos piros körvonalnál ez nem képpontpontos.
            osszevet("FELULETHUSEG-NYERS", &ablak, &vart, kepek, sav, &cim)?;
        } else {
            hibak.extend(osszevet("FELULETHUSEG", &ablak, &vart, kepek, sav, &cim)?);
        }
    }
    Ok(hibak)
}

#[test]
fn tdd815_a_nezo_feliratai_a_picasapy_nezojevel_egyeznek() -> Result<(), String> {
    let mut hibak = Vec::new();
    for (nev, lepes, meret) in [
        ("korvonal", 0, (684, 456)),
        ("forgatas2", 2, (684, 456)),
        ("forgatas1", 1, (456, 304)),
        ("nagy", 0, (3200, 2280)),
    ] {
        // a Slint platform szálanként egyszer állítható be
        let szal = std::thread::spawn(move || allapot_elteresei(nev, lepes, meret));
        let eredmeny = szal.join().map_err(|_| format!("{nev}: pánik"))?;
        hibak.extend(eredmeny?);
    }
    assert!(hibak.is_empty(), "5% fölötti eltérés: {hibak:?}");
    Ok(())
}

#[test]
fn tdd815_beiras_kozben_a_mentett_feliratok_nem_keszulnek_ujra() -> Result<(), String> {
    futtat(|| {
        let ini = referencia_ini("korvonal")?;
        let minta = album("815-beiras", (684, 456), &ini)?;
        let mut p = nyit(&minta)?;
        panelt_nyit(&mut p)?;
        // a kattintott üres helyen új felirat kezdődik, a három mentett mellé
        p.kattint(400.0, 300.0);
        let verzio = p.app.get_nezo_felirat_verzio();
        let mut elozo = p.rajzol();
        for jel in ["x", "y", "z"] {
            gepel(&mut p, jel);
            let kep = p.rajzol();
            assert!(kep != elozo, "a leütött „{jel}” nem látszik azonnal");
            elozo = kep;
        }
        assert_eq!(p.app.get_nezo_felirat_verzio(), verzio);
        Ok(())
    })
}

#[test]
fn tdd815_a_felig_atlatszo_korvonalas_felirat_a_picasapy_rajza() -> Result<(), String> {
    futtat(|| {
        let ini = referencia_ini("atlatszo")?;
        let minta = album("815-atlatszo", (684, 456), &ini)?;
        let mut p = nyit(&minta)?;
        // az átlátszóság nem íródik ki az inibe, az Alkalmaz tömören ment (#751): a félig
        // átlátszó blokk közvetlenül kerül a néző rajzolójához
        let mut blokk = elso_blokk(&minta.ini)?;
        blokk.atlatszosag = 0.5;
        crate::nezo_felirat::blokkok_beallit(&p.app, vec![blokk]);
        let ablak = p.rajzol();
        let vart = referencia_kep("atlatszo")?;
        let kepek = (kep_terulete(&ablak)?, (0, 0, 684, 456));
        let terulet = (100, 100, 420, 160);
        let hiba = osszevet("FELULETHUSEG", &ablak, &vart, kepek, terulet, "atlatszo")?;
        assert!(hiba.is_none(), "5% fölötti eltérés: {hiba:?}");
        Ok(())
    })
}

#[test]
fn tdd815_forgatott_kepen_a_szerkeszto_a_forras_koordinatait_menti() -> Result<(), String> {
    futtat(|| {
        let minta = album("815-forgatott", (684, 456), "[a.png]\nrotate=rotate(1)\n")?;
        let mut p = nyit(&minta)?;
        panelt_nyit(&mut p)?;
        let (x0, y0, szel, mag) = kep_terulete(&p.rajzol())?;
        assert_eq!((szel, mag), (304, 456), "az elforgatott kép mérete");
        // a PicasaPy-mérés kattintása: (564, 203) a 496,89-nél kezdődő képen
        let (kx, ky) = (x0 as f32 + 68.0, y0 as f32 + 114.0);
        p.kattint(kx, ky);
        gepel(&mut p, "Abc");
        esemeny(&mut p, "text-meret", 48.0);
        let feher = |c: [u8; 3]| c.iter().all(|csatorna| *csatorna > 200);
        let piszkozat = befoglalo(&p.rajzol(), (x0, y0, szel, mag), feher)?;
        // a `rotate=` képre írt új felirat állva látszik, ellentétes szöggel (#843)
        assert!(
            piszkozat.2 > piszkozat.3,
            "beírás közben vízszintes: {piszkozat:?}"
        );
        alkalmaz(&mut p)?;
        let b = elso_blokk(&minta.ini)?;
        let allo = -std::f64::consts::FRAC_PI_2;
        assert!(
            (b.x - 0.251).abs() < 0.01
                && (b.y - 0.773).abs() < 0.01
                && (b.forgatas - allo).abs() < 1e-5,
            "mentett hely: {},{},{}",
            b.x,
            b.y,
            b.forgatas
        );
        let mentett = befoglalo(&p.rajzol(), (x0, y0, szel, mag), feher)?;
        assert!(mentett.2 > mentett.3, "mentés után vízszintes: {mentett:?}");

        // üres helyre, majd a feliratra kattintva az újra a kijelölt
        panelt_nyit(&mut p)?;
        p.kattint(x0 as f32 + 220.0, y0 as f32 + 400.0);
        let globalis = p.app.global::<crate::SzovegAllapot>();
        assert!(!globalis.get_kijelolt(), "üres helyen nincs kijelölés");
        let kozep = (mentett.0 + mentett.2 / 2, mentett.1 + mentett.3 / 2);
        p.kattint(kozep.0 as f32, kozep.1 as f32);
        let _ = p.rajzol();
        let globalis = p.app.global::<crate::SzovegAllapot>();
        assert!(globalis.get_kijelolt(), "a kattintás kijelöli a feliratot");

        // a doboz jobb szélénél fogva lefelé húzva a forrásképen jobbra mozog
        let szel_x = (mentett.0 + mentett.2) as f32 + 4.0;
        let huzas = (szel_x, kozep.1 as f32);
        let ablak = p.app.window();
        let hely = |dy: f32| LogicalPosition::new(huzas.0, huzas.1 + dy);
        ablak.dispatch_event(WindowEvent::PointerMoved {
            position: hely(0.0),
        });
        ablak.dispatch_event(WindowEvent::PointerPressed {
            position: hely(0.0),
            button: PointerEventButton::Left,
        });
        for dy in [20.0, 40.0, 60.0] {
            p.app
                .window()
                .dispatch_event(WindowEvent::PointerMoved { position: hely(dy) });
            p.kezelo.utem(&p.app);
            let _ = p.rajzol();
        }
        p.app.window().dispatch_event(WindowEvent::PointerReleased {
            position: hely(60.0),
            button: PointerEventButton::Left,
        });
        p.kezelo.utem(&p.app);
        alkalmaz(&mut p)?;
        let uj = elso_blokk(&minta.ini)?;
        assert!(
            (uj.x - b.x - 60.0 / 456.0).abs() < 0.01 && (uj.y - b.y).abs() < 0.01,
            "húzás után: {},{}",
            uj.x,
            uj.y
        );
        Ok(())
    })
}

#[test]
fn tdd815_lapozaskor_az_uj_kep_elonezetere_nem_kerul_felirat() -> Result<(), String> {
    futtat(|| {
        let ini = referencia_ini("korvonal")?;
        let mut minta = album("815-lapozas", (684, 456), &ini)?;
        let ures = RgbImage::from_pixel(684, 456, Rgb(HATTER));
        let masik = foto_iras(&minta.ut.join("b.png"), &ures, ImageFormat::Png)?;
        minta.fotok.push(masik);
        let mut p = nyit(&minta)?;
        let kep = |p: &mut Proba| -> Result<RgbImage, String> {
            let ablak = p.rajzol();
            let (x, y, szel, mag) = kep_terulete(&ablak)?;
            Ok(crop_imm(&ablak, x, y, szel, mag).to_image())
        };
        let feliratos = |kep: &RgbImage| kep.pixels().filter(|p| p.0 != HATTER).count();
        assert!(feliratos(&kep(&mut p)?) > 1000, "a mentett felirat látszik");

        // a rács bélyegképe a nagy kép megérkezéséig áll kint, a felirata már benne van
        let elonezet = || crate::racsmodell::kep_slintbe(&ures.clone().into());
        p.app.invoke_nezo_lapozas(1);
        p.app.set_nezo_kep(elonezet());
        assert!(p.app.get_nezo_cim().ends_with("b.png"));
        assert_eq!(feliratos(&kep(&mut p)?), 0, "az előző kép felirata látszik");

        // visszafelé: a saját feliratát is csak a nagy képre rajzoljuk
        p.app.invoke_nezo_lapozas(-1);
        p.app.set_nezo_kep(elonezet());
        assert_eq!(feliratos(&kep(&mut p)?), 0, "a felirat kétszer rajzolódna");
        p.varj("a felirat a nagy képpel", |p| {
            kep(p).is_ok_and(|kep| feliratos(&kep) > 1000)
        })
    })
}

#[test]
fn tdd815_nyitott_vagas_mellett_lapozva_is_megjelenik_a_mentett_felirat() -> Result<(), String> {
    futtat(|| {
        let ini = referencia_ini("korvonal")?;
        let mut minta = album("815-vagas-lapozas", (684, 456), &ini)?;
        let ures = RgbImage::from_pixel(684, 456, Rgb(HATTER));
        let masik = foto_iras(&minta.ut.join("b.png"), &ures, ImageFormat::Png)?;
        minta.fotok.push(masik);
        let mut p = nyit(&minta)?;
        for (lepes, nev) in [(1, "b.png"), (-1, "a.png")] {
            p.app.invoke_nezo_lapozas(lepes);
            p.varj("a lapozott kép", |p| {
                p.app.get_nezo_cim().ends_with(nev) && p.app.get_szerkeszto_allapot().szerkesztheto
            })?;
            if lepes == 1 {
                esemeny(&mut p, "crop-enter", 0.0);
                assert_eq!(p.app.get_szerkeszto_allapot().aktiv_eszkoz, "crop");
            }
        }
        assert_eq!(p.app.get_szerkeszto_allapot().aktiv_eszkoz, "crop");
        // a Vágás sötétítése alatt is a feliratos kép áll: a Mégse után tisztán látszik
        esemeny(&mut p, "crop-cancel", 0.0);
        p.varj("a felirat a Vágás után", |p| {
            let ablak = p.rajzol();
            kep_terulete(&ablak).is_ok_and(|(x, y, szel, mag)| {
                let kep = crop_imm(&ablak, x, y, szel, mag).to_image();
                kep.pixels().filter(|p| p.0 != HATTER).count() > 1000
            })
        })
    })
}
