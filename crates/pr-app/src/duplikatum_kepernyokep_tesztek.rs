//! A Duplikátum-kereső felülethűség-mérése a PicasaPy offscreen képernyőképeihez képest (#630).

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use image::{imageops, ImageFormat, RgbImage};
use slint::{ComponentHandle, ModelRc, Rgb8Pixel, VecModel};

use super::{
    elokeszit_ablakot, kepek_osszevetese, picasapy_referencia_fajl, rajzol_pufferbe,
    surgos_belyegkepeket_tolt, KepernyokepCel,
};
use crate::duplikatum::MAR_DUPLIKATUMOK_MAPPABAN_HIBA;
use crate::racsmodell::kep_slintbe;
use crate::felulet_generalt::{DuplikatumAllapot, DuplikatumCsoport, DuplikatumKep};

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

fn kiadaskep_kiirasa(nev: &str, kep: &RgbImage) -> Result<(), String> {
    let mut png = std::io::Cursor::new(Vec::new());
    kep.write_to(&mut png, ImageFormat::Png)
        .map_err(|h| h.to_string())?;
    let bajtok = png.into_inner();
    let mut hexa = String::with_capacity(bajtok.len() * 2);
    for b in bajtok {
        hexa.push_str(&format!("{b:02x}"));
    }
    let mut stdout = std::io::stdout().lock();
    for (sorszam, darab) in hexa.as_bytes().chunks(3800).enumerate() {
        let szoveg = std::str::from_utf8(darab).map_err(|h| h.to_string())?;
        let sor = format!("KIADASKEP {nev} {sorszam} {szoveg}\n");
        stdout.write_all(sor.as_bytes()).map_err(|h| h.to_string())?;
    }
    Ok(())
}

fn betolt_talalatok_csoportokat(minta: &Path, meres_txt: &Path) -> Result<Vec<DuplikatumCsoport>, String> {
    let meres = fs::read_to_string(meres_txt).map_err(|h| h.to_string())?;
    let mut csoportok = Vec::new();
    for sor in meres.lines() {
        let mezok: Vec<&str> = sor.split('\t').collect();
        let (cim, nevek_str) = if mezok.first() == Some(&"exact") && mezok.len() >= 3 {
            let db = mezok[2].split(',').filter(|s| !s.is_empty()).count();
            (format!("Pontos duplikátumok ({db} kép)"), mezok[2])
        } else if mezok.first() == Some(&"similar") && mezok.len() >= 3 {
            let db = mezok[2].split(',').filter(|s| !s.is_empty()).count();
            (format!("Hasonló képek ({db}, távolság: {})", mezok[1]), mezok[2])
        } else {
            continue;
        };
        let mut kepek = Vec::new();
        for fajlnev in nevek_str.split(',').filter(|s| !s.is_empty()) {
            let ut = minta.join(fajlnev);
            let px = pr_thumbs::belyegkep::tajolt_belyegkep(&ut)?;
            kepek.push(DuplikatumKep {
                ut: ut.to_string_lossy().into_owned().into(),
                nev: fajlnev.into(),
                belyegkep: kep_slintbe(&px),
            });
        }
        csoportok.push(DuplikatumCsoport {
            cim: cim.into(),
            kivalasztott: 0,
            kepek: ModelRc::new(VecModel::from(kepek)),
        });
    }
    Ok(csoportok)
}

#[test]
fn a_duplikatum_kereso_minden_allapota_felulethu_a_picasapyhoz() -> Result<(), String> {
    let munka = MunkaMappa::uj()?;
    let gyorstar = munka.0.join("gyorstar");
    let keptar = munka.0.join("Minta");
    fs::create_dir_all(&gyorstar).map_err(|h| h.to_string())?;
    fs::create_dir_all(&keptar).map_err(|h| h.to_string())?;

    let minta_forras = picasapy_referencia_fajl("picasapy-dedup/meres.txt")?
        .parent()
        .ok_or("hiányzó referencia szülőmappa")?
        .join("minta");
    for bejegyzes in fs::read_dir(&minta_forras).map_err(|h| h.to_string())? {
        let ut = bejegyzes.map_err(|h| h.to_string())?.path();
        if ut.is_file() {
            let Some(nev) = ut.file_name() else { continue };
            fs::copy(&ut, keptar.join(nev)).map_err(|h| h.to_string())?;
        }
    }

    let cel = KepernyokepCel {
        gyoker: keptar.clone(),
        gyorstar: gyorstar.clone(),
        kimenet: munka.0.join("ki.png"),
        szelesseg: 1000,
        magassag: 680,
        aktiv_mappa: Some(0),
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

    let meres_txt = picasapy_referencia_fajl("picasapy-dedup/meres.txt")?;
    let minta_csoportok = betolt_talalatok_csoportokat(&minta_forras, &meres_txt)?;

    let d = all.app.global::<DuplikatumAllapot>();
    d.set_kijeloles_felirat("Kijelölt képek (nincs)".into());
    d.set_nyitva(true);

    let allapotok = ["ures", "figyelmeztetes", "kereses", "talalatok", "hiba"];
    for nev in allapotok {
        match nev {
            "ures" => {
                d.set_hatokor_index(1);
                d.set_keres_folyamatban(false);
                d.set_nincs_talalat(true);
                d.set_hiba_szoveg("".into());
                d.set_csoportok(ModelRc::default());
            }
            "figyelmeztetes" => {
                d.set_hatokor_index(2);
                d.set_keres_folyamatban(false);
                d.set_nincs_talalat(true);
                d.set_hiba_szoveg("".into());
                d.set_csoportok(ModelRc::default());
            }
            "kereses" => {
                d.set_hatokor_index(1);
                d.set_keres_folyamatban(true);
                d.set_haladas_szoveg("Képek elemzése… 3 / 6".into());
                d.set_haladas_arany(0.5);
                d.set_nincs_talalat(false);
                d.set_hiba_szoveg("".into());
                d.set_csoportok(ModelRc::default());
            }
            "talalatok" => {
                d.set_hatokor_index(1);
                d.set_keres_folyamatban(false);
                d.set_haladas_szoveg("".into());
                d.set_haladas_arany(0.0);
                d.set_nincs_talalat(false);
                d.set_hiba_szoveg("".into());
                d.set_csoportok(ModelRc::new(VecModel::from(minta_csoportok.clone())));
            }
            "hiba" => {
                d.set_hatokor_index(1);
                d.set_keres_folyamatban(false);
                d.set_nincs_talalat(false);
                d.set_hiba_szoveg(MAR_DUPLIKATUMOK_MAPPABAN_HIBA.into());
                d.set_csoportok(ModelRc::new(VecModel::from(minta_csoportok.clone())));
            }
            _ => {}
        }
        all.kezelo.kepernyokep_utem(&all.app);
        let _ = rajzol_pufferbe(&all.ablak, cel.szelesseg, cel.magassag);
        let puffer = rajzol_pufferbe(&all.ablak, cel.szelesseg, cel.magassag);
        let teljes_kep = puffer_rgb8(cel.szelesseg, cel.magassag, &puffer)?;

        if nev == "talalatok" {
            kiadaskep_kiirasa("duplikatum", &teljes_kep)?;
        }

        let tx = all.app.get_duplikatum_tartalom_x().round() as u32;
        let ty = all.app.get_duplikatum_tartalom_y().round() as u32;
        let sajat_tartalom = imageops::crop_imm(&teljes_kep, tx, ty, 640, 520).to_image();

        let ref_ut = picasapy_referencia_fajl(&format!("picasapy-dedup/picasapy-dedup-{nev}.png"))?;
        let ref_kep = image::open(&ref_ut)
            .map_err(|h| format!("{} nem olvasható: {h}", ref_ut.display()))?
            .into_rgb8();

        let elteres = kepek_osszevetese(&ref_kep, &sajat_tartalom, 64)?;
        let huseg_sor = format!(
            "FELULETHUSEG: duplikatum_{nev} terulet=0,0,{}x{} kuszob=64 eltero={}/{}\n",
            elteres.szelesseg, elteres.magassag, elteres.eltero_pixel, elteres.osszes_pixel
        );
        std::io::stdout()
            .write_all(huseg_sor.as_bytes())
            .map_err(|h| h.to_string())?;
        assert!(
            elteres.egyezik(0.05),
            "túl nagy felületi eltérés ({nev}): {:.2}% ({}/{})",
            elteres.eltero_arany() * 100.0,
            elteres.eltero_pixel,
            elteres.osszes_pixel
        );
    }

    Ok(())
}
