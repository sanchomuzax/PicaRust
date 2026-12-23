//! A Duplikátum-kereső felülethűség-mérése a PicasaPy offscreen képernyőképeihez képest (#630).

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use image::{imageops, RgbImage};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Model, ModelRc, Rgb8Pixel};

use super::{
    elokeszit_ablakot, kepek_osszevetese, picasapy_referencia_fajl, rajzol_pufferbe,
    surgos_belyegkepeket_tolt, ElokeszitettAblak, KepernyokepCel,
};
use crate::duplikatum::{DUPLIKATUMOK_ALMAPPA, MAR_DUPLIKATUMOK_MAPPABAN_HIBA};
use crate::duplikatum_felulet::elhelyezes::Elhelyezes;
use crate::felulet_generalt::DuplikatumAllapot;

struct MunkaMappa(PathBuf);

impl MunkaMappa {
    fn uj() -> Result<Self, String> {
        static SORSZAM: AtomicUsize = AtomicUsize::new(0);
        let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or("nem található a munkafa gyökere")?;
        let s = SORSZAM.fetch_add(1, Ordering::Relaxed);
        let ut = gyoker
            .join(".tmp")
            .join(format!("pr-dedup-kep-{}-{s}", std::process::id()));
        if ut.exists() {
            fs::remove_dir_all(&ut).map_err(|h| h.to_string())?;
        }
        fs::create_dir_all(&ut).map_err(|h| h.to_string())?;
        Ok(Self(ut))
    }
}

impl Drop for MunkaMappa {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn puffer_rgb8(szel: u32, mag: u32, puffer: &[Rgb8Pixel]) -> Result<RgbImage, String> {
    let bajtok: Vec<u8> = puffer.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
    RgbImage::from_raw(szel, mag, bajtok)
        .ok_or_else(|| "a kirajzolt puffer mérete eltér".to_owned())
}

/// A program ütemét futtatja, amíg a `kesz` feltétel nem teljesül.
fn varj(
    all: &mut ElokeszitettAblak,
    mit: &str,
    kesz: impl Fn(&DuplikatumAllapot<'_>) -> bool,
) -> Result<(), String> {
    let hatarido = Instant::now() + Duration::from_secs(30);
    loop {
        all.kezelo.utem(&all.app);
        if kesz(&all.app.global::<DuplikatumAllapot>()) {
            return Ok(());
        }
        if Instant::now() > hatarido {
            return Err(format!("időtúllépés: {mit}"));
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// A párbeszéd törzse (640x520) a mostani rajzból és a PicasaPy `nev` állapotú képéből.
fn torzsek(
    all: &ElokeszitettAblak,
    cel: &KepernyokepCel,
    nev: &str,
) -> Result<(RgbImage, RgbImage), String> {
    slint::platform::update_timers_and_animations();
    let _ = rajzol_pufferbe(&all.ablak, cel.szelesseg, cel.magassag);
    let puffer = rajzol_pufferbe(&all.ablak, cel.szelesseg, cel.magassag);
    let teljes_kep = puffer_rgb8(cel.szelesseg, cel.magassag, &puffer)?;

    let (tx, ty) = Elhelyezes::az_ablakban(cel.szelesseg, cel.magassag).tartalom();
    let sajat = imageops::crop_imm(&teljes_kep, tx as u32, ty as u32, 640, 520).to_image();

    let ref_ut = picasapy_referencia_fajl(&format!("picasapy-dedup/picasapy-dedup-{nev}.png"))?;
    let ref_kep = image::open(&ref_ut)
        .map_err(|h| format!("{} nem olvasható: {h}", ref_ut.display()))?
        .into_rgb8();
    Ok((ref_kep, sajat))
}

/// A törzs egy területét méri a PicasaPy képéhez, és kiírja a `FELULETHUSEG:` sort.
fn merj_teruleten(
    kepek: &(RgbImage, RgbImage),
    nev: &str,
    (x, y, szel, mag): (u32, u32, u32, u32),
) -> Result<(), String> {
    let (ref_kep, sajat) = kepek;
    let elteres = kepek_osszevetese(
        &imageops::crop_imm(ref_kep, x, y, szel, mag).to_image(),
        &imageops::crop_imm(sajat, x, y, szel, mag).to_image(),
        64,
    )?;
    let sor = format!(
        "FELULETHUSEG: duplikatum_{nev} terulet={x},{y},{}x{} kuszob=64 eltero={}/{}\n",
        elteres.szelesseg, elteres.magassag, elteres.eltero_pixel, elteres.osszes_pixel
    );
    std::io::stdout()
        .write_all(sor.as_bytes())
        .map_err(|h| h.to_string())?;
    assert!(
        elteres.egyezik(0.05),
        "túl nagy felületi eltérés ({nev}): {:.2}% ({}/{})",
        elteres.eltero_arany() * 100.0,
        elteres.eltero_pixel,
        elteres.osszes_pixel
    );
    Ok(())
}

/// A párbeszéd teljes törzsét a PicasaPy képéhez méri.
fn merj(all: &ElokeszitettAblak, cel: &KepernyokepCel, nev: &str) -> Result<(), String> {
    merj_teruleten(&torzsek(all, cel, nev)?, nev, (0, 0, 640, 520))
}

/// A mutatót a megadott helyre viszi, majd a program ütemét futtatja.
fn mutasd(all: &mut ElokeszitettAblak, (x, y): (f32, f32)) {
    let position = LogicalPosition::new(x, y);
    all.app
        .window()
        .dispatch_event(WindowEvent::PointerMoved { position });
    all.kezelo.utem(&all.app);
}

fn kattint(all: &mut ElokeszitettAblak, (x, y): (f32, f32)) {
    mutasd(all, (x, y));
    let position = LogicalPosition::new(x, y);
    let button = PointerEventButton::Left;
    let ablak = all.app.window();
    ablak.dispatch_event(WindowEvent::PointerPressed { position, button });
    ablak.dispatch_event(WindowEvent::PointerReleased { position, button });
    all.kezelo.utem(&all.app);
}

/// A lenyitott hatókörlista az üres állapot fölött (a #660 L4 lelete): a teljes törzs, a lista
/// maga, és a PicasaPy kiemelése, amely nyitáskor az aktuális soron áll, majd a mutatót követi.
fn merj_lenyitott_listat(all: &mut ElokeszitettAblak, cel: &KepernyokepCel) -> Result<(), String> {
    let elhelyezes = Elhelyezes::az_ablakban(cel.szelesseg, cel.magassag);
    kattint(all, elhelyezes.hatokor());
    let lenyitva =
        |all: &ElokeszitettAblak| all.app.global::<DuplikatumAllapot>().get_hatokor_lenyitva();
    assert!(lenyitva(all), "a hatókörlista nem nyílt ki");
    let kepek = torzsek(all, cel, "lenyitva")?;
    merj_teruleten(&kepek, "lenyitva", (0, 0, 640, 520))?;
    merj_teruleten(&kepek, "lenyitva_lista", (98, 77, 260, 64))?;

    mutasd(all, elhelyezes.opcio(0));
    let (_, sajat) = torzsek(all, cel, "lenyitva")?;
    assert_eq!(
        sajat.get_pixel(300, 89).0,
        [0x83, 0xa7, 0xbd],
        "a kiemelés nem követi a mutatót"
    );

    let ablak = all.app.window();
    ablak.dispatch_event(WindowEvent::KeyPressed {
        text: Key::Escape.into(),
    });
    ablak.dispatch_event(WindowEvent::KeyReleased {
        text: Key::Escape.into(),
    });
    all.kezelo.utem(&all.app);
    assert!(!lenyitva(all), "az Esc nem zárta be a hatókörlistát");
    Ok(())
}

fn mappa_sorszama(all: &ElokeszitettAblak, nev: &str) -> Result<usize, String> {
    let allapot = all.kezelo.allapot.borrow();
    (0..allapot.mappak.len())
        .find(|&i| allapot.mappa_utja(i).is_some_and(|ut| ut.ends_with(nev)))
        .ok_or_else(|| format!("nincs {nev} mappa a rácsban"))
}

/// A `kereses` kivételével minden állapotot a program valódi útja állít elő (valódi keresés,
/// csoportcím, bélyegkép és művelethiba). A futó keresés képe nem fagyasztható be, ezért annak
/// a haladása a PicasaPy referenciájával azonos értékeket kap.
#[test]
fn a_duplikatum_kereso_minden_allapota_felulethu_a_picasapyhoz() -> Result<(), String> {
    let munka = MunkaMappa::uj()?;
    let gyorstar = munka.0.join("gyorstar");
    let keptar = munka.0.join("Minta");
    // a minta a "Duplikátumok" mappában van: az áthelyezés valódi hibaüzenetet ad
    let duplikatumok = keptar.join(DUPLIKATUMOK_ALMAPPA);
    let egyedi = keptar.join("Egyedi");
    for mappa in [&gyorstar, &duplikatumok, &egyedi] {
        fs::create_dir_all(mappa).map_err(|h| h.to_string())?;
    }
    let minta = picasapy_referencia_fajl("picasapy-dedup/meres.txt")?
        .parent()
        .ok_or("hiányzó referencia szülőmappa")?
        .join("minta");
    for bejegyzes in fs::read_dir(&minta).map_err(|h| h.to_string())? {
        let ut = bejegyzes.map_err(|h| h.to_string())?.path();
        if let Some(nev) = ut.file_name().filter(|_| ut.is_file()) {
            fs::copy(&ut, duplikatumok.join(nev)).map_err(|h| h.to_string())?;
        }
    }
    fs::copy(minta.join("b1.jpg"), egyedi.join("egyedi.jpg")).map_err(|h| h.to_string())?;

    let cel = KepernyokepCel {
        gyoker: keptar.clone(),
        gyorstar: gyorstar.clone(),
        kimenet: munka.0.join("ki.png"),
        szelesseg: 1000,
        magassag: 680,
        aktiv_mappa: None,
        allapot: None,
        nezo_id: None,
        kereses: None,
        kijelolt: None,
        cella_meret: 144,
        felirat_mod: "none".to_owned(),
    };
    let mut all = elokeszit_ablakot(&cel, false)?;
    let _ = rajzol_pufferbe(&all.ablak, cel.szelesseg, cel.magassag);
    surgos_belyegkepeket_tolt(
        &all.ablak,
        &all.app,
        &mut all.kezelo,
        &all.munkak,
        &gyorstar,
        cel.szelesseg,
        cel.magassag,
    );

    let egyedi_mappa = mappa_sorszama(&all, "Egyedi")?;
    all.kezelo.valassz_mappat(&all.app, egyedi_mappa);
    all.app.global::<DuplikatumAllapot>().invoke_nyitas_kerve();
    varj(&mut all, "megnyitás", |d| {
        d.get_nyitva() && !d.get_keres_folyamatban() && d.get_nincs_talalat()
    })?;
    merj(&all, &cel, "ures")?;
    merj_lenyitott_listat(&mut all, &cel)?;

    let d = all.app.global::<DuplikatumAllapot>();
    d.set_hatokor_index(2);
    d.invoke_hatokor_valtozott(2);
    all.kezelo.utem(&all.app);
    merj(&all, &cel, "figyelmeztetes")?;

    let duplikatum_mappa = mappa_sorszama(&all, DUPLIKATUMOK_ALMAPPA)?;
    all.kezelo.valassz_mappat(&all.app, duplikatum_mappa);
    let d = all.app.global::<DuplikatumAllapot>();
    d.set_hatokor_index(1);
    d.invoke_hatokor_valtozott(1);
    d.invoke_kereses_kerve();
    varj(&mut all, "keresés", |d| {
        !d.get_keres_folyamatban()
            && d.get_csoportok().row_count() == 3
            && d.get_csoportok()
                .iter()
                .all(|cs| cs.kepek.iter().all(|k| k.belyegkep.size().width > 0))
    })?;
    merj(&all, &cel, "talalatok")?;

    all.app
        .global::<DuplikatumAllapot>()
        .invoke_duplikatumok_mappaba_kerve(0);
    varj(&mut all, "áthelyezés hibája", |d| {
        d.get_hiba_szoveg() == MAR_DUPLIKATUMOK_MAPPABAN_HIBA
    })?;
    merj(&all, &cel, "hiba")?;

    let d = all.app.global::<DuplikatumAllapot>();
    d.set_keres_folyamatban(true);
    d.set_haladas_szoveg("Képek elemzése… 3 / 6".into());
    d.set_haladas_arany(0.5);
    d.set_hiba_szoveg("".into());
    d.set_csoportok(ModelRc::default());
    merj(&all, &cel, "kereses")
}

/// A `hosszunev` állapot fájlnevei (`tests/dedup_meres_picasapy.py`, `HOSSZU_NEVEK`).
const HOSSZU_NEVEK: [&str; 3] = [
    "IMG_20240102_123456 (1).jpg",
    "IMG_20240102_123456 (2).jpg",
    "nyaralas_balaton_2024_vegleges_masolat.jpeg",
];

/// A 72 képpontos névmező a PicasaPy `ElideMiddle` szabálya szerint rövidít: valódi keresés
/// három bájtra azonos, hosszú nevű képen, a nevek sora és a képcellák a PicasaPy képéhez mérve.
#[test]
fn a_hosszu_fajlnev_kozepen_rovidul_mint_a_picasapyban() -> Result<(), String> {
    let munka = MunkaMappa::uj()?;
    let gyorstar = munka.0.join("gyorstar");
    let keptar = munka.0.join("Minta");
    let hosszu = keptar.join("Hosszu");
    for mappa in [&gyorstar, &hosszu] {
        fs::create_dir_all(mappa).map_err(|h| h.to_string())?;
    }
    let minta = picasapy_referencia_fajl("picasapy-dedup/minta/a1.jpg")?;
    for nev in HOSSZU_NEVEK {
        fs::copy(&minta, hosszu.join(nev)).map_err(|h| h.to_string())?;
    }

    let cel = KepernyokepCel {
        gyoker: keptar.clone(),
        gyorstar: gyorstar.clone(),
        kimenet: munka.0.join("ki.png"),
        szelesseg: 1000,
        magassag: 680,
        aktiv_mappa: None,
        allapot: None,
        nezo_id: None,
        kereses: None,
        kijelolt: None,
        cella_meret: 144,
        felirat_mod: "none".to_owned(),
    };
    let mut all = elokeszit_ablakot(&cel, false)?;
    let _ = rajzol_pufferbe(&all.ablak, cel.szelesseg, cel.magassag);
    surgos_belyegkepeket_tolt(
        &all.ablak,
        &all.app,
        &mut all.kezelo,
        &all.munkak,
        &gyorstar,
        cel.szelesseg,
        cel.magassag,
    );

    let hosszu_mappa = mappa_sorszama(&all, "Hosszu")?;
    all.kezelo.valassz_mappat(&all.app, hosszu_mappa);
    all.app.global::<DuplikatumAllapot>().invoke_nyitas_kerve();
    varj(&mut all, "keresés a hosszú nevű képeken", |d| {
        d.get_nyitva()
            && !d.get_keres_folyamatban()
            && d.get_csoportok().row_count() == 1
            && d.get_csoportok()
                .iter()
                .all(|cs| cs.kepek.iter().all(|k| k.belyegkep.size().width > 0))
    })?;

    let csoport = all
        .app
        .global::<DuplikatumAllapot>()
        .get_csoportok()
        .row_data(0)
        .ok_or("nincs csoport")?;
    let nevek: Vec<String> = csoport
        .kepek
        .iter()
        .map(|kep| kep.nev.to_string())
        .collect();
    assert_eq!(nevek, ["IMG_20…1).jpg", "IMG_20…2).jpg", "nyaral…t.jpeg"]);

    let kepek = torzsek(&all, &cel, "hosszunev")?;
    // a három képcella a nevével, majd külön a nevek sora
    merj_teruleten(&kepek, "hosszunev", (18, 120, 228, 88))?;
    merj_teruleten(&kepek, "hosszunev_nevsor", (18, 194, 228, 14))
}
