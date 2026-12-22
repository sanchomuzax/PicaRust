//! A Duplikátum-kereső felülethűség-mérése a PicasaPy offscreen képernyőképeihez képest (#630).

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use image::{imageops, RgbImage};
use slint::{ComponentHandle, Model, ModelRc, Rgb8Pixel};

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

/// A párbeszéd törzsét a PicasaPy képéhez méri, és kiírja a `FELULETHUSEG:` sort.
fn merj(all: &ElokeszitettAblak, cel: &KepernyokepCel, nev: &str) -> Result<(), String> {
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

    let elteres = kepek_osszevetese(&ref_kep, &sajat, 64)?;
    let sor = format!(
        "FELULETHUSEG: duplikatum_{nev} terulet=0,0,{}x{} kuszob=64 eltero={}/{}\n",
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
        !d.get_keres_folyamatban() && d.get_csoportok().row_count() == 3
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
