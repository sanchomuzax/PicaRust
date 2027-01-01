//! A Ctrl+Alt felugró előnézet (#1015): a PicasaPy `test_ctrl_alt_hover_preview_4928.py` és
//! `test_enable_hover_4949.py` viselkedése valódi billentyű- és egéreseményekkel.
use super::mappalista_felulet_tesztek::TesztGyorstar;
use super::racs_tesztek::Proba;
use crate::beallitas_tar::{self, BeallitasIro};
use crate::felulet_generalt::{EszkoztippAllapot, RacsElonezetAllapot};
use slint::platform::{Key, WindowEvent};
use slint::winit_030::winit;
use slint::{ComponentHandle, LogicalPosition, PhysicalSize, Rgb8Pixel};
use std::path::Path;
use std::time::{Duration, Instant};

#[path = "racs_elonezet_kep_tesztek.rs"]
mod kep;

const KEK: [u8; 3] = [0, 0, 200];
const PIROS: [u8; 3] = [200, 0, 0];
const KERET: [u8; 3] = [0xd9, 0xd9, 0xd9];
const FEHER: [u8; 3] = [255, 255, 255];
/// A felugró ablak helye és mérete 1400x900-as főablakban (bal, felső, széles, magas), ahogy
/// a futó PicasaPy-ban mértük: 320x160-as kép 1:1-ben, 1600x900-as 1200x675-re kicsinyítve.
const KIS_HELY: (usize, usize, usize, usize) = (528, 358, 344, 184);
const NAGY_HELY: (usize, usize, usize, usize) = (88, 101, 1224, 699);

/// Az EXIF-szegmens: Orientation (0x0112) = 6, vagyis 90 fokkal jobbra forgatva kell mutatni.
const EXIF_JOBBRA: [u8; 36] = [
    0xff, 0xe1, 0x00, 0x22, b'E', b'x', b'i', b'f', 0, 0, b'I', b'I', 0x2a, 0, 8, 0, 0, 0, 1, 0,
    0x12, 0x01, 3, 0, 1, 0, 0, 0, 6, 0, 0, 0, 0, 0, 0, 0,
];

fn egyszinu(ut: &Path, szel: u32, mag: u32, szin: [u8; 3]) -> Result<(), String> {
    image::RgbImage::from_pixel(szel, mag, image::Rgb(szin))
        .save(ut)
        .map_err(|hiba| hiba.to_string())
}

/// 900x600-as JPEG, bal fele sárga, jobb fele kék, EXIF-tájolással: állva felül a sárga.
fn forgatott(ut: &Path) -> Result<(), String> {
    let kep = image::RgbImage::from_fn(900, 600, |x, _| {
        image::Rgb(if x < 450 { [250, 250, 0] } else { KEK })
    });
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 95)
        .encode_image(&kep)
        .map_err(|hiba| hiba.to_string())?;
    let mut teljes = jpeg[..2].to_vec();
    teljes.extend_from_slice(&EXIF_JOBBRA);
    teljes.extend_from_slice(&jpeg[2..]);
    std::fs::write(ut, teljes).map_err(|hiba| hiba.to_string())
}

/// A rács hat képe: 0 kék, 1 piros, 2 forgatott, 3 videó, 4 hiányzó fájl.
fn kornyezet(nev: &str) -> Result<(Proba, TesztGyorstar), String> {
    let mappa = TesztGyorstar::uj(nev)?;
    let proba = Proba::uj_beallitassal(680, Some(BeallitasIro::indit(mappa.0.clone())))?;
    let utak = [
        mappa.0.join("kek.png"),
        mappa.0.join("piros.png"),
        mappa.0.join("forgatott.jpg"),
        mappa.0.join("video.mp4"),
        mappa.0.join("nincs.jpg"),
    ];
    egyszinu(&utak[0], 320, 160, KEK)?;
    egyszinu(&utak[1], 1600, 900, PIROS)?;
    forgatott(&utak[2])?;
    // a videónak látszó fájl valójában kép: csak a kiterjesztés tiltja
    egyszinu(&mappa.0.join("video.png"), 320, 160, KEK)?;
    std::fs::rename(mappa.0.join("video.png"), &utak[3]).map_err(|hiba| hiba.to_string())?;
    {
        let mut allapot = proba.kezelo.allapot.borrow_mut();
        for (foto, ut) in allapot.fotok.iter_mut().zip(utak) {
            foto.meret = std::fs::metadata(&ut).map_or(0, |m| m.len());
            foto.mtime_ns = 1;
            foto.ut = ut;
        }
    }
    Ok((proba, mappa))
}

fn utemez(proba: &mut Proba) {
    slint::platform::update_timers_and_animations();
    proba.kezelo.utem(&proba.app);
    std::thread::sleep(Duration::from_millis(10));
}

fn porget(proba: &mut Proba, ido: Duration) {
    let kezdet = Instant::now();
    while kezdet.elapsed() < ido {
        utemez(proba);
    }
}

fn atmeretez(proba: &mut Proba, szel: u32, mag: u32) {
    proba.ablak.set_size(PhysicalSize::new(szel, mag));
    for _ in 0..5 {
        utemez(proba);
    }
}

/// Valódi kattintás az 1000x680-as ablakban, utána 1400x900-as ablak (rács: 1122 képpont).
fn kijelol(proba: &mut Proba, id: usize) -> Result<(), String> {
    atmeretez(proba, 1000, 680);
    let hely = proba.cella_kozepe(id)?;
    proba.kattint(hely.0, hely.1, &[]);
    atmeretez(proba, 1400, 900);
    Ok(())
}

fn mozgat(proba: &Proba, (x, y): (f32, f32)) {
    let position = LogicalPosition::new(x, y);
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::PointerMoved { position });
}

fn le(proba: &Proba, gomb: Key) {
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::KeyPressed { text: gomb.into() });
}

fn fel(proba: &Proba, gomb: Key) {
    proba
        .app
        .window()
        .dispatch_event(WindowEvent::KeyReleased { text: gomb.into() });
}

fn ctrl_alt(proba: &Proba) {
    le(proba, Key::Control);
    le(proba, Key::Alt);
}

fn elenged(proba: &mut Proba) {
    fel(proba, Key::Alt);
    fel(proba, Key::Control);
    utemez(proba);
}

fn kep_kesz(proba: &Proba) -> bool {
    proba.app.global::<RacsElonezetAllapot>().get_kep_kesz()
}

fn megjelenik(proba: &mut Proba) -> Result<(), String> {
    let kezdet = Instant::now();
    while kezdet.elapsed() < Duration::from_secs(10) {
        utemez(proba);
        if kep_kesz(proba) {
            return Ok(());
        }
    }
    Err("az előnézet nem jelent meg".to_string())
}

fn rajzolt(proba: &Proba) -> (Vec<Rgb8Pixel>, usize) {
    let (szel, mag) = (
        proba.ablak.size().width as usize,
        proba.ablak.size().height as usize,
    );
    let mut puffer = vec![Rgb8Pixel::default(); szel * mag];
    proba.ablak.request_redraw();
    proba.ablak.draw_if_needed(|rajzolo| {
        rajzolo.render(&mut puffer, szel);
    });
    (puffer, szel)
}

fn pont((kep, szel): &(Vec<Rgb8Pixel>, usize), x: usize, y: usize) -> [u8; 3] {
    let p = kep[y * szel + x];
    [p.r, p.g, p.b]
}

/// A kirajzolt ablakban a felugró előnézet a várt helyen áll: 1 képpontos keret, 12 képpontos
/// fehér margó, benne a kép színe.
fn latszik(
    proba: &Proba,
    (x, y, szel, mag): (usize, usize, usize, usize),
    szin: [u8; 3],
) -> Result<(), String> {
    let kep = rajzolt(proba);
    let vart = [
        (x, y, KERET),
        (x + szel - 1, y + mag - 1, KERET),
        (x + 1, y + 1, FEHER),
        (x + 11, y + 11, FEHER),
        (x + 12, y + 12, szin),
        (x + szel - 13, y + mag - 13, szin),
        (x + szel - 12, y + mag - 12, FEHER),
    ];
    for (px, py, szin) in vart {
        let kapott = pont(&kep, px, py);
        if kapott != szin {
            return Err(format!(
                "az előnézet a ({px},{py}) helyen {kapott:?}, várt {szin:?}"
            ));
        }
    }
    Ok(())
}

/// Nincs előnézet: a jelző hamis, és az ablak közepén nincs a próbaképek színe.
fn nem_latszik(proba: &Proba) -> Result<(), String> {
    let kep = rajzolt(proba);
    let kozep = (kep.1 / 2, proba.ablak.size().height as usize / 2);
    let szin = pont(&kep, kozep.0, kozep.1);
    if kep_kesz(proba) && (szin == KEK || szin == PIROS) {
        return Err(format!("az előnézet látszik, közepe {szin:?}"));
    }
    if szin == KEK || szin == PIROS {
        return Err(format!("az eltűnt előnézet a képen maradt: {szin:?}"));
    }
    Ok(())
}

fn nem_jelenik_meg(proba: &mut Proba, miert: &str) -> Result<(), String> {
    porget(proba, Duration::from_millis(600));
    if kep_kesz(proba) {
        return Err(format!("megjelent az előnézet: {miert}"));
    }
    nem_latszik(proba).map_err(|hiba| format!("{miert}: {hiba}"))
}

#[test]
fn ctrl_alt_a_kijelolt_kepet_mutatja_es_elengedesre_elrejti() -> Result<(), String> {
    let (mut proba, _mappa) = kornyezet("1015-elonezet")?;
    kijelol(&mut proba, 0)?;
    // a kurzor a piros képen áll, mégis a kijelölt kék látszik
    mozgat(&proba, (560.0, 300.0));
    ctrl_alt(&proba);
    megjelenik(&mut proba)?;
    latszik(&proba, KIS_HELY, KEK)?;
    fel(&proba, Key::Alt);
    utemez(&mut proba);
    nem_latszik(&proba)?;
    fel(&proba, Key::Control);

    kijelol(&mut proba, 1)?;
    mozgat(&proba, (350.0, 300.0));
    // fordított sorrendben is nyílik
    le(&proba, Key::Alt);
    le(&proba, Key::Control);
    megjelenik(&mut proba)?;
    latszik(&proba, NAGY_HELY, PIROS)?;
    fel(&proba, Key::Control);
    utemez(&mut proba);
    nem_latszik(&proba)?;
    fel(&proba, Key::Alt);
    Ok(())
}

#[test]
fn csak_a_ctrl_es_az_alt_egyutt_nyitja_meg() -> Result<(), String> {
    let (mut proba, _mappa) = kornyezet("1015-elonezet-gombok")?;
    kijelol(&mut proba, 0)?;
    for (gombok, miert) in [
        (vec![Key::Control], "csak Ctrl"),
        (vec![Key::Alt], "csak Alt"),
        (vec![Key::Control, Key::AltGr], "Ctrl és AltGr"),
        (vec![Key::Shift, Key::Alt], "Shift és Alt"),
    ] {
        for &gomb in &gombok {
            le(&proba, gomb);
        }
        nem_jelenik_meg(&mut proba, miert)?;
        for &gomb in &gombok {
            fel(&proba, gomb);
        }
    }
    le(&proba, Key::ControlR);
    le(&proba, Key::Alt);
    megjelenik(&mut proba)?;
    latszik(&proba, KIS_HELY, KEK)?;
    fel(&proba, Key::ControlR);
    utemez(&mut proba);
    nem_latszik(&proba)
}

#[test]
fn ezerhuszonnegy_kepponton_nem_ezerhuszonoton_mar_igen() -> Result<(), String> {
    let (mut proba, _mappa) = kornyezet("1015-elonezet-hatar")?;
    kijelol(&mut proba, 0)?;
    atmeretez(&mut proba, 1302, 900);
    let racs = proba.app.get_racs_szelesseg();
    if racs != 1024.0 {
        return Err(format!("a rács szélessége {racs}, várt 1024"));
    }
    ctrl_alt(&proba);
    nem_jelenik_meg(&mut proba, "1024 képpontos rács")?;
    atmeretez(&mut proba, 1303, 900);
    let racs = proba.app.get_racs_szelesseg();
    if racs != 1025.0 {
        return Err(format!("a rács szélessége {racs}, várt 1025"));
    }
    megjelenik(&mut proba)?;
    // (1303 - 344) / 2 = 479,5, a PicasaPy felfelé kerekít
    latszik(&proba, (480, 358, 344, 184), KEK)?;
    elenged(&mut proba);
    nem_latszik(&proba)
}

#[test]
fn videonal_hianyzo_fajlnal_es_kijeloles_nelkul_nincs_elonezet() -> Result<(), String> {
    let (mut proba, _mappa) = kornyezet("1015-elonezet-nincs")?;
    for (id, miert) in [(3, "videó"), (4, "hiányzó fájl")] {
        kijelol(&mut proba, id)?;
        ctrl_alt(&proba);
        nem_jelenik_meg(&mut proba, miert)?;
        elenged(&mut proba);
    }
    kijelol(&mut proba, 0)?;
    // kattintás az utolsó sor üres helyére: a kijelölés törlődik
    atmeretez(&mut proba, 1000, 680);
    proba.kattint(900.0, 470.0, &[]);
    if !proba.kijelolt().is_empty() {
        return Err("az üres helyre kattintás nem törölte a kijelölést".to_string());
    }
    atmeretez(&mut proba, 1400, 900);
    ctrl_alt(&proba);
    nem_jelenik_meg(&mut proba, "nincs kijelölt kép")?;
    elenged(&mut proba);
    // ellenpróba: a billentyűk eljutnak a felülethez
    kijelol(&mut proba, 0)?;
    ctrl_alt(&proba);
    megjelenik(&mut proba)?;
    elenged(&mut proba);
    nem_latszik(&proba)
}

/// A PicasaPy az elforgatott doboz méretében, de elfordítatlanul rajzolja a képet; itt a kép
/// a rácshoz és a nagyítóhoz hasonlóan áll.
#[test]
fn az_exif_szerint_forgatott_kep_allva_toltodik_a_dobozba() -> Result<(), String> {
    let (mut proba, _mappa) = kornyezet("1015-elonezet-exif")?;
    kijelol(&mut proba, 2)?;
    ctrl_alt(&proba);
    megjelenik(&mut proba)?;
    // 600x900 álló kép: 760 magas, 507 széles, a doboz 531x784
    let kep = rajzolt(&proba);
    for (x, y) in [(435, 58), (965, 841)] {
        if pont(&kep, x, y) != KERET {
            return Err(format!("a keret nem a ({x},{y}) helyen van"));
        }
    }
    let (fent, lent) = (pont(&kep, 448, 150), pont(&kep, 952, 750));
    if !(fent[0] > 200 && fent[1] > 200 && fent[2] < 60) || !(lent[2] > 150 && lent[0] < 60) {
        return Err(format!(
            "a kép nem áll: fent {fent:?} (várt sárga), lent {lent:?} (várt kék)"
        ));
    }
    elenged(&mut proba);
    Ok(())
}

#[test]
fn a_nezoben_a_nezett_kepet_mutatja_es_lapozas_utan_a_kovetkezot() -> Result<(), String> {
    let (mut proba, _mappa) = kornyezet("1015-elonezet-nezo")?;
    kijelol(&mut proba, 0)?;
    proba.app.invoke_kep_megnyitva(0);
    for _ in 0..5 {
        utemez(&mut proba);
    }
    if !proba.app.get_nezo_nyitva() {
        return Err("a néző nem nyílt meg".to_string());
    }
    ctrl_alt(&proba);
    megjelenik(&mut proba)?;
    latszik(&proba, KIS_HELY, KEK)?;
    elenged(&mut proba);
    le(&proba, Key::RightArrow);
    fel(&proba, Key::RightArrow);
    for _ in 0..5 {
        utemez(&mut proba);
    }
    ctrl_alt(&proba);
    megjelenik(&mut proba)?;
    latszik(&proba, NAGY_HELY, PIROS)?;
    elenged(&mut proba);
    Ok(())
}

#[test]
fn a_fokuszvesztes_elengedi_a_billentyuket() -> Result<(), String> {
    let (mut proba, _mappa) = kornyezet("1015-elonezet-fokusz")?;
    kijelol(&mut proba, 0)?;
    ctrl_alt(&proba);
    megjelenik(&mut proba)?;
    // a másik ablakban elengedett billentyűkről nem jön esemény
    crate::racs_elonezet_felulet::ablakesemeny(
        &proba.app,
        &winit::event::WindowEvent::Focused(false),
    );
    utemez(&mut proba);
    nem_latszik(&proba)?;
    le(&proba, Key::Control);
    nem_jelenik_meg(&mut proba, "az Alt a fókuszvesztés előtt volt lenyomva")?;
    le(&proba, Key::Alt);
    megjelenik(&mut proba)?;
    elenged(&mut proba);
    Ok(())
}

#[test]
fn az_elnyelt_felengedest_az_ablak_gombjelzese_potolja() -> Result<(), String> {
    use winit::keyboard::ModifiersState;
    let (mut proba, _mappa) = kornyezet("1015-elonezet-elnyelt")?;
    kijelol(&mut proba, 0)?;
    let gombok = |proba: &Proba, allapot: ModifiersState| {
        crate::racs_elonezet_felulet::ablakesemeny(
            &proba.app,
            &winit::event::WindowEvent::ModifiersChanged(allapot.into()),
        );
    };
    // az ablak jelzése önmagában nem nyit: az AltGr Windowson Ctrl és Alt együtt
    gombok(&proba, ModifiersState::CONTROL | ModifiersState::ALT);
    nem_jelenik_meg(&mut proba, "csak az ablak jelezte a két gombot")?;
    ctrl_alt(&proba);
    gombok(&proba, ModifiersState::CONTROL | ModifiersState::ALT);
    megjelenik(&mut proba)?;
    // a felengedés eseménye nem ér ide, az ablak jelzése igen
    gombok(&proba, ModifiersState::CONTROL);
    utemez(&mut proba);
    nem_latszik(&proba)
}

#[test]
fn a_ctrl_kattintassal_levett_kep_fokuszkep_marad() -> Result<(), String> {
    let (mut proba, _mappa) = kornyezet("1015-elonezet-levett")?;
    kijelol(&mut proba, 0)?;
    atmeretez(&mut proba, 1000, 680);
    let hely = proba.cella_kozepe(0)?;
    proba.kattint(hely.0, hely.1, &[Key::Control]);
    if !proba.kijelolt().is_empty() {
        return Err("a Ctrl+kattintás nem vette le a kijelölést".to_string());
    }
    atmeretez(&mut proba, 1400, 900);
    ctrl_alt(&proba);
    megjelenik(&mut proba)?;
    latszik(&proba, KIS_HELY, KEK)?;
    elenged(&mut proba);
    Ok(())
}

#[test]
fn nyomva_tartas_kozben_a_fokuszkep_es_a_nezo_valtasat_koveti() -> Result<(), String> {
    let (mut proba, _mappa) = kornyezet("1015-elonezet-valtas")?;
    kijelol(&mut proba, 0)?;
    ctrl_alt(&proba);
    megjelenik(&mut proba)?;
    latszik(&proba, KIS_HELY, KEK)?;
    proba.app.set_fokuszalt_kep(1);
    porget(&mut proba, Duration::from_millis(50));
    megjelenik(&mut proba)?;
    latszik(&proba, NAGY_HELY, PIROS)?;
    // a néző a másik képpel nyílik meg, a rács fókuszképe közben nem változik
    proba.app.invoke_kep_megnyitva(0);
    porget(&mut proba, Duration::from_millis(50));
    megjelenik(&mut proba)?;
    latszik(&proba, KIS_HELY, KEK)?;
    elenged(&mut proba);
    Ok(())
}

fn alkalmaz(proba: &mut Proba, gyorstar: &Path) {
    let indulo = crate::munkasok::InduloBeallitas {
        tarolt: beallitas_tar::beolvas(gyorstar),
        ..crate::munkasok::InduloBeallitas::default()
    };
    crate::felulet::racs_felulet::alkalmaz_indulo_beallitas(&mut proba.kezelo, &proba.app, indulo);
}

fn engedelyezve(proba: &Proba) -> bool {
    proba.app.global::<RacsElonezetAllapot>().get_engedelyezve()
}

/// Újraindítás: friss program új szálon (a Slint platformja szálanként egyszer indítható), az
/// induló beállítás pedig programonként egyszer érvényesül. A kapcsoló állását adja vissza.
fn ujraindulva(gyorstar: &Path) -> Result<bool, String> {
    let gyorstar = gyorstar.to_path_buf();
    std::thread::spawn(move || {
        let mut proba = Proba::uj(680)?;
        alkalmaz(&mut proba, &gyorstar);
        Ok(engedelyezve(&proba))
    })
    .join()
    .map_err(|_| "az újraindított program szála leállt".to_string())?
}

#[test]
fn a_sajat_kapcsolo_kikapcsolja_es_ujrainditas_utan_is_ervenyes() -> Result<(), String> {
    let (mut proba, mappa) = kornyezet("1015-elonezet-kapcsolo")?;
    if !engedelyezve(&proba) {
        return Err("az előnézet alapból nincs bekapcsolva".to_string());
    }
    proba
        .app
        .global::<RacsElonezetAllapot>()
        .invoke_kapcsolo_kerve(false);
    porget(&mut proba, Duration::from_millis(50));
    if engedelyezve(&proba) {
        return Err("a kapcsoló nem kapcsolt ki".to_string());
    }
    kijelol(&mut proba, 0)?;
    ctrl_alt(&proba);
    nem_jelenik_meg(&mut proba, "kikapcsolt előnézet")?;
    elenged(&mut proba);
    let kezdet = Instant::now();
    while beallitas_tar::ertek(&mappa.0, "view/enableHover").as_deref() != Some("false") {
        if kezdet.elapsed() > Duration::from_secs(5) {
            return Err("a kikapcsolás nem került a beállításfájlba".to_string());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    if ujraindulva(&mappa.0)? {
        return Err("újraindítás után a kikapcsolás elveszett".to_string());
    }
    Ok(())
}

#[test]
fn a_buboreksugo_kapcsoloja_es_a_hibas_ertek_nem_tiltja_le() -> Result<(), String> {
    let (mut proba, mappa) = kornyezet("1015-elonezet-ertek")?;
    let ir = |tartalom: &str| {
        std::fs::write(mappa.0.join(beallitas_tar::BEALLITAS_FAJL), tartalom)
            .map_err(|hiba| hiba.to_string())
    };
    for (tartalom, vart) in [
        ("view/enableHover=false\n", false),
        ("view/enableHover=hupak\n", true),
        ("view/enableHover=false\nview/showTooltips=true\n", false),
    ] {
        ir(tartalom)?;
        if ujraindulva(&mappa.0)? != vart {
            return Err(format!("{tartalom:?}: az előnézet kapcsolója nem {vart}"));
        }
    }
    ir("view/showTooltips=false\n")?;
    alkalmaz(&mut proba, &mappa.0);
    if !engedelyezve(&proba) {
        return Err("a buboréksúgó kapcsolója letiltotta az előnézetet".to_string());
    }
    // a buboréksúgó ki van kapcsolva, az előnézet mégis megjelenik
    if proba.app.global::<EszkoztippAllapot>().get_engedelyezve() {
        return Err("a buboréksúgó nem kapcsolt ki".to_string());
    }
    kijelol(&mut proba, 0)?;
    ctrl_alt(&proba);
    megjelenik(&mut proba)?;
    elenged(&mut proba);
    Ok(())
}
