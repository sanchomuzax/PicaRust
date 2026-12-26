//! A második független átnézés felületi leletei (#873): billentyűzet, helyi menük, frissülés,
//! haladásjelző és gyorstár.

use super::*;
use crate::belyeg_szerkesztes::{gyorstar_ut, Szerkesztesek};
use crate::mentes_masolat::eredeti::{kapu, kep_mentese, Pont};

/// A gombok felső keretsorának egy-egy pontja: Visszaállítás, Mentés visszavonása, Mégse.
const KERDES_KERETEK: [(u32, u32); 3] = [(433, 368), (542, 368), (650, 368)];
/// Ugyanez a külső változás kérdésén: visszaállítás ennek ellenére, Mégse.
const KULSO_KERETEK: [(u32, u32); 2] = [(524, 357), (650, 357)];
/// A fókusz nélküli gomb kerete.
const KERET: [u8; 3] = [0xa7, 0xa7, 0xa7];

/// A terület eltérése a PicasaPy képétől; kiírja a `FELULETHUSEG:` sort, és 5% fölött elbukik.
fn felulethuseg(
    kep: &RgbImage,
    referencia: &str,
    nev: &str,
    terulet: (u32, u32, u32, u32),
) -> Eredmeny {
    let (x, y, sz, ma) = terulet;
    let (eltero, osszes) = terulet_elteres(kep, referencia, terulet)?;
    let sor = format!(
        "FELULETHUSEG: {nev} terulet={x},{y},{sz}x{ma} kuszob=64 eltero={eltero}/{osszes}\n"
    );
    jo(std::io::stdout().write_all(sor.as_bytes()))?;
    assert!(eltero * 20 <= osszes, "{nev} eltér: {eltero}/{osszes}");
    Ok(())
}

fn mentve(pad: &Pad, nev: &str) -> Eredmeny {
    kep_mentese(&pad.mappa.join(nev)).map_err(|hiba| format!("{hiba:?}"))
}

/// A keretpontok színe a PicasaPy képén mért, ahol ugyanaz a gomb van fókuszban.
fn fokusz_keret(pad: &mut Pad, referencia: &str, pontok: &[(u32, u32)]) -> Eredmeny {
    let kep = pad.kepernyo();
    let referencia_ut = picasapy_referencia_fajl(referencia)?;
    let minta = jo(image::open(referencia_ut))?.to_rgb8();
    for &(x, y) in pontok {
        assert_eq!(
            kep.get_pixel(x, y),
            minta.get_pixel(x, y),
            "{referencia}: a {x},{y} pont kerete"
        );
    }
    Ok(())
}

fn nincs_fokuszkeret(pad: &mut Pad, pontok: &[(u32, u32)]) {
    let kep = pad.kepernyo();
    for &(x, y) in pontok {
        assert_eq!(kep.get_pixel(x, y).0, KERET, "{x},{y}");
    }
}

/// Néhány ütem, hogy egy tévesen elindult művelet is látszódjon.
fn kivar(pad: &mut Pad) {
    for _ in 0..20 {
        pad.utem();
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn a_kerdes_gombsora_billentyuvel_a_picasapy_szerint_mukodik() -> Eredmeny {
    let mut pad = Pad::mentett_kijelolve("vissza-fokusz")?;
    let mentett = pad.bajtok("kep.jpg")?;
    let eredeti = jo(fs::read(picasapy_referencia_fajl(
        "picasapy-mentes-872/bemenet.jpg",
    )?))?;
    visszaallitas_kerdes_megnyitasa(&mut pad)?;
    nincs_fokuszkeret(&mut pad, &KERDES_KERETEK);

    // a Mégse gombtól indul: Visszaállítás, Mentés visszavonása, Mégse, és körbe
    for (billentyu, sorszam) in [
        (Key::Tab, 1),
        (Key::Tab, 2),
        (Key::Tab, 3),
        (Key::Tab, 1),
        (Key::Backtab, 3),
        (Key::Backtab, 2),
    ] {
        pad.billentyu(billentyu);
        let referencia = format!("picasapy-vissza-873/kerdes-fokusz-{sorszam}.png");
        fokusz_keret(&mut pad, &referencia, &KERDES_KERETEK)?;
    }
    pad.billentyu(Key::Tab);
    pad.billentyu(Key::Tab);
    let kep = pad.kepernyo();
    felulethuseg(
        &kep,
        "picasapy-vissza-873/kerdes-fokusz-1.png",
        "vissza-kerdes-fokusz",
        (304, 368, 392, 25),
    )?;
    pad.billentyu(Key::Backtab);
    pad.billentyu(Key::Backtab);
    // az Enter csak a Mégse gombot nyomja meg
    pad.billentyu(Key::Return);
    kivar(&mut pad);
    assert_eq!(pad.lap(), 4);
    assert_eq!(pad.bajtok("kep.jpg")?, mentett);

    pad.billentyu(Key::Space);
    pad.var("a szóköz a Mentés visszavonását nyomta meg", |p| {
        p.keszen()
            && p.bajtok("kep.jpg").is_ok_and(|b| b == eredeti)
            && p.ini().is_ok_and(|ini| ini.contains("filters=sepia=1;"))
    })?;

    pad.belyegkep(0, true)?;
    pad.var("a Mentés menüpont újra engedélyezett", Pad::mentheto)?;
    mentes_a_fajlmenubol(&mut pad)?;
    pad.var("újra visszaállítható", Pad::visszaallithato)?;
    visszaallitas_kerdes_megnyitasa(&mut pad)?;
    // új kérdésnél a fókusz megint a Mégse gombon van, keret nélkül
    nincs_fokuszkeret(&mut pad, &KERDES_KERETEK);
    for billentyu in [Key::Backtab, Key::Tab, Key::Return] {
        pad.billentyu(billentyu);
    }
    pad.var("az Enter a Mégsén bezárta a kérdést", |p| p.lap() == 0)?;

    visszaallitas_kerdes_megnyitasa(&mut pad)?;
    pad.billentyu(Key::Tab);
    pad.billentyu(Key::Space);
    pad.var("a szóköz a Visszaállítást nyomta meg", |p| {
        p.keszen()
            && p.bajtok("kep.jpg").is_ok_and(|b| b == eredeti)
            && p.ini().is_ok_and(|ini| !ini.contains("filters="))
    })
}

#[test]
fn a_kulso_valtozas_kerdese_billentyuvel_a_picasapy_szerint_mukodik() -> Eredmeny {
    let mut pad = Pad::mentett_kijelolve("vissza-kulso-fokusz")?;
    let eredeti = jo(fs::read(picasapy_referencia_fajl(
        "picasapy-mentes-872/bemenet.jpg",
    )?))?;
    visszaallitas_kerdes_megnyitasa(&mut pad)?;
    jo(fs::write(pad.mappa.join("kep.jpg"), IDEGEN))?;
    pad.egerrel(pad.vissza_gomb_helye("vissza"));
    pad.var("megnyílt a külső változás kérdése", |p| p.lap() == 5)?;
    nincs_fokuszkeret(&mut pad, &KULSO_KERETEK);

    pad.billentyu(Key::Tab);
    fokusz_keret(
        &mut pad,
        "picasapy-vissza-873/kulso-fokusz-1.png",
        &KULSO_KERETEK,
    )?;
    let kep = pad.kepernyo();
    felulethuseg(
        &kep,
        "picasapy-vissza-873/kulso-fokusz-1.png",
        "vissza-kulso-kerdes-fokusz",
        (304, 357, 392, 25),
    )?;
    pad.billentyu(Key::Return);
    kivar(&mut pad);
    assert_eq!(pad.lap(), 5);
    assert_eq!(pad.bajtok("kep.jpg")?, IDEGEN);

    pad.billentyu(Key::Space);
    pad.var("a szóköz az ellenére visszaállított", |p| {
        p.keszen() && p.bajtok("kep.jpg").is_ok_and(|b| b == eredeti)
    })
}

#[test]
fn tobb_kepnel_a_ket_gomb_kozott_lep_a_fokusz() -> Eredmeny {
    let mut pad = Pad::uj("vissza-fokusz-tobb", &["kep.jpg", "b.jpg"], SZEPIA_FORGATVA)?;
    let eredeti = pad.bajtok("kep.jpg")?;
    for nev in ["kep.jpg", "b.jpg"] {
        mentve(&pad, nev)?;
    }
    for id in 0..2 {
        pad.belyegkep(id, false)?;
    }
    pad.proba.kep_kattintas(0, &[])?;
    pad.proba.kep_kattintas(1, &[Key::Shift])?;
    pad.var("a két kép visszaállítható", Pad::visszaallithato)?;
    visszaallitas_kerdes_megnyitasa(&mut pad)?;

    // Visszaállítás, Mégse, Visszaállítás
    for billentyu in [Key::Tab, Key::Tab, Key::Tab, Key::Space] {
        pad.billentyu(billentyu);
    }

    pad.var("mindkét kép visszaállt", |p| {
        p.keszen()
            && p.bajtok("kep.jpg").is_ok_and(|b| b == eredeti)
            && p.bajtok("b.jpg").is_ok_and(|b| b == eredeti)
    })
}

fn jobb_kattintas(pad: &mut Pad, (x, y): (f32, f32)) {
    pad.utem();
    pad.proba.menupontok.borrow_mut().clear();
    let position = LogicalPosition::new(x, y);
    let ablak = pad.proba.app.window();
    ablak.dispatch_event(WindowEvent::PointerMoved { position });
    ablak.dispatch_event(WindowEvent::PointerPressed {
        position,
        button: PointerEventButton::Right,
    });
    ablak.dispatch_event(WindowEvent::PointerReleased {
        position,
        button: PointerEventButton::Right,
    });
    pad.utem();
}

/// A nyitott menü tétele: panel, sor, szürke-e.
fn menutetel(pad: &Pad, azonosito: &str) -> Option<(i32, i32, bool)> {
    let panelek = pad.proba.app.global::<MenuAllapot>().get_panelek();
    let talalt = panelek.iter().enumerate().find_map(|(panel, adat)| {
        adat.tetelek
            .iter()
            .enumerate()
            .find(|(_, tetel)| tetel.azonosito == azonosito)
            .map(|(sor, tetel)| (panel as i32, sor as i32, tetel.tiltott))
    });
    talalt
}

/// A nyitott menü kirajzolt sora: bal felső sarok, szélesség, magasság.
fn menusor_helye(pad: &Pad, azonosito: &str) -> Result<(f32, f32, f32, f32), String> {
    let (panel, sor, _) = menutetel(pad, azonosito).ok_or("eltűnt a tétel")?;
    pad.proba
        .menupontok
        .borrow()
        .iter()
        .rev()
        .find(|(p, s, ..)| *p == panel && *s == sor)
        .map(|&(_, _, x, y, szel, mag)| (x, y, szel, mag))
        .ok_or_else(|| format!("a(z) {azonosito} sor nem rajzolódott ki"))
}

fn menutetelre_kattint(pad: &mut Pad, azonosito: &str) -> Eredmeny {
    pad.var(&format!("engedélyezett: {azonosito}"), |p| {
        menutetel(p, azonosito).is_some_and(|(.., tiltott)| !tiltott)
    })?;
    let (x, y, szel, mag) = menusor_helye(pad, azonosito)?;
    pad.egerrel((x + szel / 2.0, y + mag / 2.0));
    Ok(())
}

#[test]
fn a_racs_helyi_menujenek_visszaallitasa_megnyitja_a_kerdest() -> Eredmeny {
    racs_menu_visszaallitasa(680)
}

#[test]
fn a_racs_helyi_menujenek_visszaallitasa_675_px_magassaggal() -> Eredmeny {
    racs_menu_visszaallitasa(675)
}

#[test]
fn a_racs_helyi_menujenek_visszaallitasa_685_px_magassaggal() -> Eredmeny {
    racs_menu_visszaallitasa(685)
}

fn racs_menu_visszaallitasa(magassag: u32) -> Eredmeny {
    let mut pad = Pad::felepit_magassag(
        "vissza-racs-helyi",
        &["kep.jpg"],
        SZEPIA_FORGATVA,
        false,
        magassag,
    )?;
    mentve(&pad, "kep.jpg")?;
    pad.belyegkep(0, false)?;
    // nem kijelölt képen: a jobb kattintás jelöl ki, az engedély a háttérből érkezik; a pont a
    // PicasaPy mérésével azonos
    jobb_kattintas(&mut pad, (320.0, 300.0));
    pad.var("engedélyezett a rács menüjének tétele", |p| {
        menutetel(p, "contextMenuRevert").is_some_and(|(.., tiltott)| !tiltott)
    })?;
    let kep = pad.kepernyo();
    // a PicasaPy menüje mérőképen az ablak alján túllóg, a PicaRusté feljebb csúszik: a sort a
    // saját helyéről a mérce sorának helyére toljuk
    let (x, y, ..) = menusor_helye(&pad, "contextMenuRevert")?;
    let sor = image::imageops::crop_imm(&kep, x.round() as u32, y.round() as u32, 278, 29);
    let mut eltolt = kep.clone();
    image::imageops::replace(&mut eltolt, &sor.to_image(), 321, 553);
    felulethuseg(
        &eltolt,
        "picasapy-vissza-873/racs-menu.png",
        "racs-helyi-menu-visszaallitas",
        (321, 553, 278, 29),
    )?;
    // ellenpróba: a felirat tintája és helye a PicasaPy képéhez mérve, üres soron 0 tinta
    menu_ellenproba(
        &eltolt,
        "picasapy-vissza-873/racs-menu.png",
        "racs-helyi-menu",
        (321, 553, 278, 29),
    )?;
    menutetelre_kattint(&mut pad, "contextMenuRevert")?;

    pad.var("megnyílt a Visszaállítás kérdése", |p| p.lap() == 4)
}

fn menu_ellenproba(
    kep: &RgbImage,
    referencia: &str,
    nev: &str,
    (x, y, sz, ma): (u32, u32, u32, u32),
) -> Eredmeny {
    let ref_ut = picasapy_referencia_fajl(referencia)?;
    let ref_teljes = jo(image::open(ref_ut))?.into_rgb8();
    let sajat_sor = image::imageops::crop_imm(kep, x, y, sz, ma).to_image();
    let ref_sor = image::imageops::crop_imm(&ref_teljes, x, y, sz, ma).to_image();
    let ((sajat_db, sajat_hely), (vart_db, vart_hely)) =
        (sotet_tinta(&sajat_sor), sotet_tinta(&ref_sor));
    let egyezik = |(db, hely): (usize, [u32; 4])| {
        db * 4 >= vart_db * 3
            && db * 3 <= vart_db * 4
            && hely
                .iter()
                .zip(vart_hely)
                .all(|(sajat, vart)| sajat.abs_diff(vart) <= 2)
    };
    // a valódi képkivágás felirat nélküli ellenpróbája a teljes képmérőt használja
    let hatter = *kep.get_pixel(x + sz - 2, y + ma / 2);
    let mut felirat_nelkul = kep.clone();
    for py in y..y + ma {
        for px in x..x + sz {
            let keppont = felirat_nelkul.get_pixel_mut(px, py);
            if keppont.0.iter().all(|c| *c < 90) {
                *keppont = hatter;
            }
        }
    }
    let (ures_eltero, ures_osszes) = terulet_elteres(&felirat_nelkul, referencia, (x, y, sz, ma))?;
    let feliratos_eltero = terulet_elteres(kep, referencia, (x, y, sz, ma))?;
    let sor = format!(
        "ellenproba {nev} felirat nelkul eltero={ures_eltero}/{ures_osszes} (feliratos={}/{})\n",
        feliratos_eltero.0, feliratos_eltero.1
    );
    jo(std::io::stdout().write_all(sor.as_bytes()))?;
    assert!(vart_db > 0, "{nev}: a mérés képén nincs felirat");
    assert!(
        egyezik((sajat_db, sajat_hely)),
        "{nev} felirata eltér: {sajat_db} {sajat_hely:?}, várt {vart_db} {vart_hely:?}"
    );
    assert!(
        ures_eltero > feliratos_eltero.0,
        "{nev}: a teljes képmérés nem mutatja a felirat eltávolítását ({ures_eltero}/{ures_osszes}, feliratos {}/{})",
        feliratos_eltero.0,
        feliratos_eltero.1
    );
    Ok(())
}

fn sotet_tinta(kep: &RgbImage) -> (usize, [u32; 4]) {
    let sotet: Vec<(u32, u32)> = kep
        .enumerate_pixels()
        .filter(|(_, _, p)| p.0.iter().all(|c| *c < 90))
        .map(|(x, y, _)| (x, y))
        .collect();
    let szele = |f: fn(&(u32, u32)) -> u32| {
        let ertekek = sotet.iter().map(f);
        (
            ertekek.clone().min().unwrap_or(0),
            ertekek.max().unwrap_or(0),
        )
    };
    let ((bal, jobb), (fent, lent)) = (szele(|p| p.0), szele(|p| p.1));
    (sotet.len(), [bal, fent, jobb, lent])
}

#[test]
fn a_nezo_helyi_menujenek_visszaallitasa_megnyitja_a_kerdest() -> Eredmeny {
    nezo_menu_visszaallitasa(680)
}

#[test]
fn a_nezo_helyi_menujenek_visszaallitasa_675_px_magassaggal() -> Eredmeny {
    nezo_menu_visszaallitasa(675)
}

#[test]
fn a_nezo_helyi_menujenek_visszaallitasa_685_px_magassaggal() -> Eredmeny {
    nezo_menu_visszaallitasa(685)
}

fn nezo_menu_visszaallitasa(magassag: u32) -> Eredmeny {
    let ini = "[kep.jpg]\nfilters=sepia=1;\n";
    let mut pad = Pad::felepit_magassag(
        "vissza-nezo-helyi",
        &["kep.jpg"],
        ini,
        true,
        magassag,
    )?;
    mentve(&pad, "kep.jpg")?;
    pad.belyegkep(0, false)?;
    pad.proba.kep_kattintas(0, &[])?;
    pad.proba.app.invoke_kep_megnyitva(0);
    pad.var("betöltött a néző", |p| {
        p.proba.kezelo.szerkeszto.borrow().elonezet().is_some()
    })?;

    jobb_kattintas(&mut pad, (640.0, 330.0));
    pad.var("engedélyezett a néző menüjének tétele", |p| {
        menutetel(p, "viewerMenuRevert").is_some_and(|(.., tiltott)| !tiltott)
    })?;
    let kep = pad.kepernyo();
    felulethuseg(
        &kep,
        "picasapy-vissza-873/nezo-menu.png",
        "nezo-helyi-menu-visszaallitas",
        (641, 435, 211, 29),
    )?;
    menu_ellenproba(
        &kep,
        "picasapy-vissza-873/nezo-menu.png",
        "nezo-helyi-menu",
        (641, 435, 211, 29),
    )?;
    menutetelre_kattint(&mut pad, "viewerMenuRevert")?;

    pad.var("megnyílt a Visszaállítás kérdése", |p| p.lap() == 4)
}

/// A cella közepének átlagos vörös-kék különbsége: a szépiánál pozitív, az eredetinél negatív.
fn melegseg(pad: &mut Pad, (x, y): (f32, f32)) -> i64 {
    let kep = pad.kepernyo();
    let (x, y) = (x as u32, y as u32);
    let mut osszeg = 0_i64;
    for px in x - 10..x + 10 {
        for py in y - 10..y + 10 {
            let szin = kep.get_pixel(px, py).0;
            osszeg += i64::from(szin[0]) - i64::from(szin[2]);
        }
    }
    osszeg / 400
}

fn var_melegseg(pad: &mut Pad, cella: (f32, f32), mire: &str, meleg: bool) -> Eredmeny {
    let veg = Instant::now() + Duration::from_secs(30);
    let mut utolso = 0;
    while Instant::now() < veg {
        utolso = melegseg(pad, cella);
        if (meleg && utolso > 10) || (!meleg && utolso < -10) {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    Err(format!("nem teljesült: {mire} (vörös-kék: {utolso})"))
}

#[test]
fn a_racsot_es_a_mappa_gombjat_a_program_maga_frissiti() -> Eredmeny {
    let mut pad = Pad::uj("vissza-frissul", &["kep.jpg"], SZEPIA_FORGATVA)?;
    // valódi bélyegkép-munkás: a próba nem tölt be bélyegképet
    crate::munkasok::indit_belyegkep_szalak(
        1,
        &pad.proba.kezelo.munkak,
        &pad.proba.kezelo.eredmeny_ki,
        &pad.mappa.join("gyorstar"),
    );
    let cella = pad.proba.cella_kozepe(0)?;
    var_melegseg(&mut pad, cella, "szépia bélyegkép", true)?;
    pad.proba.kep_kattintas(0, &[])?;
    pad.var("engedélyezett a mappa Mentés gombja", Pad::fejlec_mentheto)?;

    mentes_a_fajlmenubol(&mut pad)?;
    pad.var("a mappa Mentés gombja elszürkült", |p| {
        !p.fejlec_mentheto() && p.visszaallithato()
    })?;
    visszaallitas_kerdes_megnyitasa(&mut pad)?;
    pad.egerrel(pad.vissza_gomb_helye("undo"));
    pad.var("a visszavonás után a gombok újra aktívak", |p| {
        p.keszen() && p.fejlec_mentheto() && p.mentheto()
    })?;
    var_melegseg(&mut pad, cella, "a visszavont kép bélyegképe szépia", true)?;

    mentes_a_fajlmenubol(&mut pad)?;
    pad.var("a mappa Mentés gombja újra elszürkült", |p| {
        !p.fejlec_mentheto() && p.visszaallithato()
    })?;
    visszaallitas_kerdes_megnyitasa(&mut pad)?;
    pad.egerrel(pad.vissza_gomb_helye("vissza"));
    var_melegseg(&mut pad, cella, "a rács az eredeti képet mutatja", false)?;
    pad.var("a mappa Mentés gombja inaktív", |p| {
        p.keszen() && !p.fejlec_mentheto()
    })
}

#[test]
fn a_nezo_kepet_a_visszaallitas_utan_a_program_maga_frissiti() -> Eredmeny {
    let mut pad = Pad::uj("vissza-frissul-nezo", &["kep.jpg"], SZEPIA_FORGATVA)?;
    mentve(&pad, "kep.jpg")?;
    pad.belyegkep(0, false)?;
    pad.proba.kep_kattintas(0, &[])?;
    pad.proba.app.invoke_kep_megnyitva(0);
    let kozep = (640.0, 320.0);
    var_melegseg(
        &mut pad,
        kozep,
        "a néző a mentett, szépia képet mutatja",
        true,
    )?;

    jobb_kattintas(&mut pad, kozep);
    menutetelre_kattint(&mut pad, "viewerMenuRevert")?;
    pad.var("megnyílt a Visszaállítás kérdése", |p| p.lap() == 4)?;
    pad.egerrel(pad.vissza_gomb_helye("vissza"));
    var_melegseg(&mut pad, kozep, "a néző az eredeti képet mutatja", false)
}

fn haladas_felirat_tintaja(panel: &RgbImage) -> (usize, [u32; 4]) {
    let sotet: Vec<(u32, u32)> = panel
        .enumerate_pixels()
        .filter(|(_, y, p)| (4..31).contains(y) && p.0.iter().all(|c| *c < 128))
        .map(|(x, y, _)| (x, y))
        .collect();
    let szele = |f: fn(&(u32, u32)) -> u32| {
        let ertekek = sotet.iter().map(f);
        (
            ertekek.clone().min().unwrap_or(0),
            ertekek.max().unwrap_or(0),
        )
    };
    let ((bal, jobb), (fent, lent)) = (szele(|p| p.0), szele(|p| p.1));
    (sotet.len(), [bal, fent, jobb, lent])
}

#[test]
fn a_visszaallitas_haladasjelzoje_latszik_a_muvelet_alatt() -> Eredmeny {
    visszaallitas_haladasjelzo(680)
}

#[test]
fn a_visszaallitas_haladasjelzoje_675_px_magassaggal() -> Eredmeny {
    visszaallitas_haladasjelzo(675)
}

#[test]
fn a_visszaallitas_haladasjelzoje_685_px_magassaggal() -> Eredmeny {
    visszaallitas_haladasjelzo(685)
}

fn visszaallitas_haladasjelzo(magassag: u32) -> Eredmeny {
    let forras = include_str!("../ui/hibasav.slint");
    assert!(
        forras.contains("? \"Fájlok visszaállítása\""),
        "a visszaállítási haladásjelző pontos felirata eltér"
    );
    let ref_ut = picasapy_referencia_fajl("picasapy-vissza-873/haladas-vissza.png")?;
    let ref_teljes = jo(image::open(ref_ut))?.into_rgb8();
    let ref_panel = image::imageops::crop_imm(&ref_teljes, 726, 349, 250, 51).to_image();
    let mut pad = Pad::mentett_kijelolve_magassag("vissza-haladas", magassag)?;
    let (odaert, elenged) = kapu::beallit(&pad.mappa.join("kep.jpg"));
    visszaallitas_kerdes_megnyitasa(&mut pad)?;
    pad.egerrel(pad.vissza_gomb_helye("vissza"));
    pad.var("a visszaállítás a kapunál áll", |_| {
        odaert.try_recv().is_ok()
    })?;

        // a panel a `mentes-db > 0` mellett látszik, felirata a visszaállításé
    let hibasav = pad.proba.app.global::<HibasavAllapot>();
    assert_eq!(hibasav.get_mentes_db(), 1);
    assert!(hibasav.get_mentes_visszaallitas());
    let kozben = pad.kepernyo();
    let panel_y = pad.magassag - 331;
    let sajat_panel = image::imageops::crop_imm(&kozben, 726, panel_y, 250, 51).to_image();
    let elteres = crate::kepernyokep::kepek_osszevetese(&sajat_panel, &ref_panel, 64)?;
    let sor = format!(
        "FELULETHUSEG: vissza-haladas terulet=726,{panel_y},250x51 kuszob=64 eltero={}/{}\n",
        elteres.eltero_pixel, elteres.osszes_pixel
    );
    jo(std::io::stdout().write_all(sor.as_bytes()))?;
    assert!(
        elteres.eltero_arany() <= 0.05,
        "a haladásjelző képe eltér {magassag}px-nél: {}/{}",
        elteres.eltero_pixel,
        elteres.osszes_pixel
    );
    let ((sajat_db, sajat_hely), (vart_db, vart_hely)) = (
        haladas_felirat_tintaja(&sajat_panel),
        haladas_felirat_tintaja(&ref_panel),
    );
    assert!(
        sajat_db * 4 >= vart_db * 3 && sajat_db * 3 <= vart_db * 4,
        "a felirat tintája {magassag}px-nél: {sajat_db}, a PicasaPy-ban {vart_db}"
    );
    assert!(
        sajat_hely
            .iter()
            .zip(vart_hely)
            .all(|(sajat, vart)| sajat.abs_diff(vart) <= 2),
        "a felirat helye {magassag}px-nél: {sajat_hely:?}, a PicasaPy-ban {vart_hely:?}"
    );

    jo(elenged.send(()))?;
    pad.var("befejeződött", Pad::keszen)?;
    let utana = pad.kepernyo();
    let eltero = kozben
        .pixels()
        .zip(utana.pixels())
        .filter(|(a, b)| a != b)
        .count();
    assert!(eltero > 1000, "a haladásjelző panel nem látszott: {eltero}");
    Ok(())
}

#[test]
fn a_magyarazat_hianyat_a_kepmeres_eszreveszi() -> Eredmeny {
    let mut pad = Pad::mentett_kijelolve("vissza-magyarazat")?;
    visszaallitas_kerdes_megnyitasa(&mut pad)?;
    let terulet = (304, 241, 392, 158);
    let kep = pad.kepernyo();
    let meglevo = terulet_elteres(&kep, "picasapy-vissza-873/kerdes.png", terulet)?;
    // ugyanez a két sorra tört magyarázat nélkül (a lap színével kifestve)
    let nelkule = RgbImage::from_fn(kep.width(), kep.height(), |x, y| {
        if (310..690).contains(&x) && (323..357).contains(&y) {
            image::Rgb([0xea, 0xea, 0xea])
        } else {
            *kep.get_pixel(x, y)
        }
    });
    let hianyzo = terulet_elteres(&nelkule, "picasapy-vissza-873/kerdes.png", terulet)?;
    let sor = format!(
        "ellenproba vissza-kerdes magyarazat nelkul: {}/{} (magyarazattal {}/{})\n",
        hianyzo.0, hianyzo.1, meglevo.0, meglevo.1
    );
    jo(std::io::stdout().write_all(sor.as_bytes()))?;
    assert!(meglevo.0 * 20 <= meglevo.1, "eltér: {meglevo:?}");
    assert!(
        hianyzo.0 * 20 > hianyzo.1,
        "az 5%-os küszöb a hiányzó magyarázatot is átengedi: {hianyzo:?}"
    );
    Ok(())
}

#[test]
fn a_visszavonas_utan_a_gyorstar_nem_ad_regi_belyegkepet() -> Eredmeny {
    let mut pad = Pad::uj("vissza-gyorstar", &["kep.jpg"], SZEPIA_FORGATVA)?;
    let kep = pad.mappa.join("kep.jpg");
    let meret_es_ido = |ut: &Path| -> Result<(u64, i128), String> {
        let adat = jo(fs::metadata(ut))?;
        Ok((adat.len(), pr_scan::modositasi_ido_ns(&adat)))
    };
    let elotte = meret_es_ido(&kep)?;
    let foto = Foto {
        ut: kep.clone(),
        meret: elotte.0,
        mtime_ns: elotte.1,
    };
    let szerkesztes = Szerkesztesek::uj().olvas(&kep);
    let regi = gyorstar_ut(&foto, &pad.mappa.join("gyorstar"), &szerkesztes);
    mentve(&pad, "kep.jpg")?;
    pad.belyegkep(0, false)?;
    pad.proba.kep_kattintas(0, &[])?;
    pad.var("engedélyezett a Visszaállítás", Pad::visszaallithato)?;
    // azonos méretű és idejű, de más tartalomhoz készült bejegyzés
    jo(fs::create_dir_all(
        regi.parent().ok_or("nincs gyorstármappa")?,
    ))?;
    jo(fs::write(&regi, b"regi"))?;

    visszaallitas_kerdes_megnyitasa(&mut pad)?;
    pad.egerrel(pad.vissza_gomb_helye("undo"));
    pad.var("a visszavonás befejeződött", |p| {
        p.keszen() && p.ini().is_ok_and(|ini| ini.contains("filters=sepia=1;"))
    })?;

    assert_eq!(meret_es_ido(&kep)?, elotte, "azonos méret és idő");
    assert_ne!(
        fs::read(&regi).ok().as_deref(),
        Some(b"regi".as_slice()),
        "a régi bélyegkép a gyorstárban maradt"
    );
    Ok(())
}

#[path = "mentes_eredeti_felulet_928_tesztek.rs"]
mod javitas_928;
