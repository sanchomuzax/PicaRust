//! A Beállítások Fájltípusok fülének és RAW ablakának felülethűség-mérése a PicasaPy képéhez
//! (#1003). A referenciát a `tests/fajltipusok_kep_picasapy_1003.py` készíti.

use std::fs;

use image::{imageops, RgbImage};
use slint::{ComponentHandle, PhysicalSize};

use super::{
    merj_dobozt, merj_szoveges_terulet, merj_terulet, puffer_rgb8, referencia_kep, MunkaMappa,
    Terulet,
};
use crate::felulet_generalt::BeallitasokAllapot;
use crate::kepernyokep::{
    elokeszit_ablakot, picasapy_referencia_fajl, rajzol_pufferbe, surgos_belyegkepeket_tolt,
    ElokeszitettAblak, KepernyokepCel,
};
use crate::menusor_felulet::{vegrehajt, Parancs};

const SZELES: u32 = 1000;
const MAGAS: u32 = 680;
const MAPPA: &str = "picasapy-fajltipusok-1003";

/// A jelölőnégyzet tartalma a pipával (a PicasaPy 14x14 képpontos négyzete).
fn jelolo(sor: u32) -> Terulet {
    (224, 76 + 22 * sor, 16, 16)
}

/// A jelölők feliratai a referenciakép betűinek szélességével.
const FELIRATOK: [(&str, Terulet); 11] = [
    ("fejlec", (224, 53, 166, 18)),
    ("bmp", (243, 75, 44, 18)),
    ("gif", (243, 97, 34, 18)),
    ("png", (243, 119, 44, 18)),
    ("tga", (243, 141, 42, 18)),
    ("tiff", (243, 163, 66, 18)),
    ("webp", (243, 185, 50, 18)),
    ("psd", (243, 207, 104, 18)),
    ("raw", (243, 229, 106, 18)),
    ("filmek", (243, 251, 212, 18)),
    ("quicktime", (243, 273, 142, 18)),
];

/// A zárójel és a hivatkozás a RAW sorban.
const HIVATKOZAS: Terulet = (352, 229, 152, 20);

/// A RAW ablak keretével, a körülötte sötétített lap egy csíkjával.
const RAW_DOBOZ: Terulet = (4, 35, 436, 125);
const RAW_CIM: Terulet = (16, 49, 118, 18);
const RAW_SZOVEG: Terulet = (16, 78, 412, 36);
const RAW_OK: Terulet = (346, 124, 80, 25);

struct Kornyezet {
    _munka: MunkaMappa,
    all: ElokeszitettAblak,
}

impl Kornyezet {
    fn uj() -> Result<Self, String> {
        let munka = MunkaMappa::uj()?;
        let gyorstar = munka.0.join("gyorstar");
        let keptar = munka.0.join("Minta");
        let album = keptar.join("Kepek");
        fs::create_dir_all(&gyorstar).map_err(|h| h.to_string())?;
        fs::create_dir_all(&album).map_err(|h| h.to_string())?;
        let minta = picasapy_referencia_fajl("picasapy-dedup/meres.txt")?
            .parent()
            .ok_or("hiányzó referencia szülőmappa")?
            .join("minta");
        for fajl in ["a1.jpg", "b1.jpg", "c1.jpg"] {
            if minta.join(fajl).is_file() {
                fs::copy(minta.join(fajl), album.join(fajl)).map_err(|h| h.to_string())?;
            }
        }
        let cel = KepernyokepCel {
            gyoker: keptar,
            gyorstar: gyorstar.clone(),
            kimenet: munka.0.join("ki.png"),
            szelesseg: SZELES,
            magassag: MAGAS,
            aktiv_mappa: None,
            allapot: None,
            nezo_id: None,
            kereses: None,
            kijelolt: None,
            cella_meret: 144,
            felirat_mod: "none".to_owned(),
        };
        let mut all = elokeszit_ablakot(&cel, false)?;
        if all.kezelo.mappak_szama() > 0 {
            all.kezelo.valassz_mappat(&all.app, 0);
        }
        surgos_belyegkepeket_tolt(
            &all.ablak,
            &all.app,
            &mut all.kezelo,
            &all.munkak,
            &gyorstar,
            cel.szelesseg,
            cel.magassag,
        );
        vegrehajt(&all.app, Parancs::Beallitasok, &|| {});
        all.app.global::<BeallitasokAllapot>().set_ful(2);
        all.ablak.set_size(PhysicalSize::new(SZELES, MAGAS));
        Ok(Self { _munka: munka, all })
    }

    /// A teljes ablak képe.
    fn ablak_kepe(&mut self) -> Result<RgbImage, String> {
        self.all.kezelo.utem(&self.all.app);
        slint::platform::update_timers_and_animations();
        rajzol_pufferbe(&self.all.ablak, SZELES, MAGAS);
        slint::platform::update_timers_and_animations();
        let puffer = rajzol_pufferbe(&self.all.ablak, SZELES, MAGAS);
        puffer_rgb8(SZELES, MAGAS, &puffer)
    }

    /// A párbeszéd 680x460 képpontos tartalma a címsor alatt.
    fn tartalom(&mut self) -> Result<RgbImage, String> {
        let teljes = self.ablak_kepe()?;
        Ok(imageops::crop_imm(
            &teljes,
            (SZELES - 680) / 2,
            (MAGAS - 488) / 2 + 28,
            680,
            460,
        )
        .to_image())
    }
}

fn referencia(nev: &str) -> Result<RgbImage, String> {
    referencia_kep(&format!("{MAPPA}/{nev}.png"))
}

/// A területnek az ellenpróba képén meg kell buknia, különben a mérés nem látja a hibát.
fn ellenproba_bukjon(
    hibak: &mut Vec<String>,
    referencia: &RgbImage,
    rossz: &RgbImage,
    nev: &str,
    terulet: Terulet,
) -> Result<(), String> {
    if merj_szoveges_terulet(referencia, rossz, &format!("ellenproba_{nev}"), terulet)?.is_none() {
        hibak.push(format!("az ellenpróba átment a(z) {nev} területen"));
    }
    Ok(())
}

#[test]
fn a_beallitasok_fajltipusok_fule_felulethu_a_picasapyhoz_1003() -> Result<(), String> {
    let mut k = Kornyezet::uj()?;
    let referencia_ful = referencia("fajltipusok")?;
    let sajat = k.tartalom()?;

    let mut hibak = Vec::new();
    for (nev, terulet) in [
        ("teljes", (0, 0, 680, 460)),
        ("gombok", (565, 419, 103, 29)),
    ] {
        if let Some(h) = merj_terulet(
            &referencia_ful,
            &sajat,
            &format!("fajltipusok_{nev}"),
            terulet,
        )? {
            hibak.push(h);
        }
    }
    if let Some(h) = merj_szoveges_terulet(
        &referencia_ful,
        &sajat,
        "fajltipusok_hivatkozas",
        HIVATKOZAS,
    )? {
        hibak.push(h);
    }
    for sor in 0..10 {
        let nev = format!("fajltipusok_jelolo_{sor}");
        if let Some(h) = merj_szoveges_terulet(&referencia_ful, &sajat, &nev, jelolo(sor))? {
            hibak.push(h);
        }
    }
    for (nev, terulet) in FELIRATOK {
        let nev = format!("fajltipusok_felirat_{nev}");
        if let Some(h) = merj_szoveges_terulet(&referencia_ful, &sajat, &nev, terulet)? {
            hibak.push(h);
        }
    }

    // ellenpróba a feliratokra: a felirat nélküli üres lapnak meg kell buknia
    let ures = RgbImage::from_pixel(680, 460, image::Rgb([0xea, 0xea, 0xea]));
    for (nev, terulet) in FELIRATOK {
        ellenproba_bukjon(&mut hibak, &referencia_ful, &ures, nev, terulet)?;
    }
    ellenproba_bukjon(&mut hibak, &referencia_ful, &ures, "hivatkozas", HIVATKOZAS)?;

    // ellenpróba a jelölőkre: a pipa nélküli, bejelöletlen jelölőknek meg kell bukniuk
    {
        let b = k.all.app.global::<BeallitasokAllapot>();
        b.set_p_ft_bmp(false);
        b.set_p_ft_gif(false);
        b.set_p_ft_png(false);
        b.set_p_ft_tga(false);
        b.set_p_ft_tiff(false);
        b.set_p_ft_webp(false);
        b.set_p_ft_psd(false);
        b.set_p_ft_raw(false);
        b.set_p_ft_filmek(false);
        b.set_p_ft_quicktime(false);
    }
    let kikapcsolt = k.tartalom()?;
    for sor in 0..10 {
        ellenproba_bukjon(
            &mut hibak,
            &referencia_ful,
            &kikapcsolt,
            &format!("jelolo_{sor}"),
            jelolo(sor),
        )?;
    }

    if !hibak.is_empty() {
        return Err(hibak.join("; "));
    }
    Ok(())
}

#[test]
fn a_raw_ablak_felulethu_a_picasapyhoz_1003() -> Result<(), String> {
    let mut k = Kornyezet::uj()?;
    let referencia_raw = referencia("raw-ablak")?;
    let referencia_ful = referencia("fajltipusok")?;
    k.all
        .app
        .global::<BeallitasokAllapot>()
        .set_raw_nyitva(true);
    let sajat = k.tartalom()?;

    let mut hibak = Vec::new();
    // a doboz és a sötétítés alacsony küszöbbel látszik: a #d9d9d9 és a #efefef közel van
    if let Some(h) = merj_dobozt(
        &referencia_raw,
        &sajat,
        "fajltipusok_raw_doboz",
        RAW_DOBOZ,
        12,
    )? {
        hibak.push(h);
    }
    for (nev, terulet) in [("cim", RAW_CIM), ("szoveg", RAW_SZOVEG), ("ok", RAW_OK)] {
        let nev = format!("fajltipusok_raw_{nev}");
        if let Some(h) = merj_szoveges_terulet(&referencia_raw, &sajat, &nev, terulet)? {
            hibak.push(h);
        }
    }

    // ellenpróba: ablak nélkül a doboz és a feliratok megbuknak
    if merj_dobozt(
        &referencia_raw,
        &referencia_ful,
        "ellenproba_raw_doboz",
        RAW_DOBOZ,
        12,
    )?
    .is_none()
    {
        hibak.push("az ellenpróba átment RAW ablak nélkül".to_owned());
    }
    let ures = RgbImage::from_pixel(680, 460, image::Rgb([0xef, 0xef, 0xef]));
    for (nev, terulet) in [
        ("raw_cim", RAW_CIM),
        ("raw_szoveg", RAW_SZOVEG),
        ("raw_ok", RAW_OK),
    ] {
        ellenproba_bukjon(&mut hibak, &referencia_raw, &ures, nev, terulet)?;
    }

    if !hibak.is_empty() {
        return Err(hibak.join("; "));
    }
    Ok(())
}
