//! A diavetítés a tartósan nem dekódolható képnél a PicasaPy szerint viselkedik (#441).
//!
//! A `SlideshowView.qml`-nek nincs hibakezelése: a Qt `Image` `Error` állapotba kerül, a dia
//! fekete marad, a léptető időzítő a diaidő után a szokott módon továbblép, és a képet csak
//! akkor próbálja újra, ha a vetítő a forrást újra beállítja (mérve: 8 mp szünetben egy próba).

use std::time::Instant;

use super::*;

/// A hibás kép tartalma: a kiterjesztés képet ígér, a bájtok nem.
const SZEMET: &[u8] = b"ez nem kep, csak szoveg";
const SZINEK: [[u8; 3]; 3] = [[70, 110, 160], [170, 60, 50], [60, 140, 90]];

/// Ideiglenes képtár a `.tmp/` alatt; a teszt végén (bukáskor is) törlődik.
struct Keptar {
    alap: PathBuf,
    mappa: PathBuf,
    utak: Vec<PathBuf>,
}

impl Keptar {
    fn uj(nev: &str, hibas: usize) -> Result<Self, String> {
        let alap = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../.tmp")
            .join(format!("picarust-dia-hibas-{nev}-{}", std::process::id()));
        let mappa = alap.join("keptar").join("nyar");
        std::fs::create_dir_all(&mappa).map_err(|h| h.to_string())?;
        let keptar = Self {
            utak: (0..SZINEK.len())
                .map(|i| mappa.join(format!("kep-{i}.png")))
                .collect(),
            mappa,
            alap,
        };
        for (i, ut) in keptar.utak.iter().enumerate() {
            if i == hibas {
                std::fs::write(ut, SZEMET).map_err(|h| h.to_string())?;
            } else {
                image::RgbImage::from_pixel(600, 400, image::Rgb(SZINEK[i]))
                    .save(ut)
                    .map_err(|h| h.to_string())?;
            }
        }
        Ok(keptar)
    }

    /// Vetítőpad a valódi fájlokra; a rács bélyegképei megvannak, a hibás képé nem készíthető el.
    fn pad(&self, hibas: usize) -> Result<DiaPad, String> {
        let pad = DiaPad::uj(0)?;
        let fotok: Vec<Foto> = self
            .utak
            .iter()
            .enumerate()
            .map(|(i, ut)| Foto {
                ut: ut.clone(),
                meret: 100 + i as u64,
                mtime_ns: (i as i128) * 1_000_000,
            })
            .collect();
        let mut allapot = pad.allapot.borrow_mut();
        allapot.hozzaad(
            Mappa {
                ut: self.mappa.clone(),
                nev: "nyar".to_string(),
                fotok: fotok.clone(),
            },
            fotok.len(),
        );
        for (id, foto) in fotok.iter().enumerate() {
            let belyegkep = (id != hibas).then(|| Pixelek {
                szel: 8,
                mag: 4,
                rgb: SZINEK[id].repeat(8 * 4),
            });
            allapot.kep_erkezett(id, foto, belyegkep);
        }
        drop(allapot);
        Ok(pad)
    }
}

impl Drop for Keptar {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.alap);
    }
}

/// Feldolgozza az összes folyamatban lévő dekódolás és forgatásírás válaszát, és megadja,
/// hányszor jött a `hibas` képé. Ismétlődő dekódolásnál (a válasz újabb kérést szül) hibával áll meg.
fn dekodolasok(pad: &DiaPad, hibas: &std::path::Path) -> Result<usize, String> {
    let veg = Instant::now() + Duration::from_secs(20);
    let mut db = 0;
    let folyamatban = || {
        let kezelo = pad.kezelo.borrow();
        kezelo.dekodolas_folyamatban() || kezelo.forgatas_irasa_folyamatban()
    };
    while folyamatban() {
        let eredmeny = pad
            .be
            .recv_timeout(veg.saturating_duration_since(Instant::now()))
            .map_err(|h| format!("a dekódolás válasza nem érkezett meg: {h}"))?;
        match eredmeny {
            Eredmeny::DiavetitesKep { ut, generacio, kep } => {
                db += usize::from(ut == hibas);
                if db > 3 {
                    return Err(format!("ismétlődő dekódolás: {db} válasz a hibás képre"));
                }
                pad.kezelo
                    .borrow_mut()
                    .kep_erkezett(&pad.proba.app, &ut, generacio, kep);
            }
            Eredmeny::DiavetitesIras(valasz) => {
                pad.kezelo
                    .borrow_mut()
                    .iras_megjott(&pad.proba.app, &valasz);
            }
            _ => {}
        }
    }
    Ok(db)
}

fn kep_meret(pad: &DiaPad) -> (u32, u32) {
    let meret = pad.dia().get_kep().size();
    (meret.width, meret.height)
}

fn billentyu(pad: &DiaPad, szoveg: &str) {
    pad.dia()
        .invoke_billentyu(szoveg.into(), false, false, false);
}

#[test]
fn a_hibas_kep_nem_dekodolodik_ujra_es_ujra_es_a_dia_fekete_marad() -> Result<(), String> {
    let keptar = Keptar::uj("kozepso", 1)?;
    let hibas = keptar.utak[1].as_path();
    let pad = keptar.pad(1)?;

    pad.dia().invoke_indits();
    billentyu(&pad, "9");
    // Az első kép alatt a hibás kép előbetöltése az egyetlen próba.
    assert_eq!(dekodolasok(&pad, hibas)?, 1);

    pad.dia().invoke_kovetkezo();
    assert_eq!(pad.dia().get_aktualis_index(), 1);
    assert_eq!(kep_meret(&pad), (0, 0), "a hibás dia nem fekete");
    assert_eq!(dekodolasok(&pad, hibas)?, 0);

    // A felület frissítései sem indítanak újabb dekódolást.
    pad.dia().invoke_felirat_mod_leptet();
    billentyu(&pad, "8");
    pad.dia().invoke_csillag_kapcsol();
    pad.dia().invoke_forgatas(1);
    assert_eq!(dekodolasok(&pad, hibas)?, 0);
    assert_eq!(kep_meret(&pad), (0, 0));
    assert_eq!(pad.dia().get_aktualis_index(), 1, "nem ugorhat át a dián");

    // A diaidő leteltekor a szokott módon lép tovább.
    pad.dia().invoke_lepes_idozito();
    assert_eq!(pad.dia().get_aktualis_index(), 2);
    assert_eq!(dekodolasok(&pad, hibas)?, 0);
    assert_ne!(kep_meret(&pad), (0, 0));

    // Visszalépéskor egyetlen új próba, mint a PicasaPy-ban.
    pad.dia().invoke_elozo();
    assert_eq!(pad.dia().get_aktualis_index(), 1);
    assert_eq!(kep_meret(&pad), (0, 0));
    assert_eq!(dekodolasok(&pad, hibas)?, 1);
    assert_eq!(kep_meret(&pad), (0, 0));
    Ok(())
}

#[test]
fn a_hibas_kepen_indulva_a_racs_helyorzoje_sem_latszik() -> Result<(), String> {
    let keptar = Keptar::uj("elso", 0)?;
    let hibas = keptar.utak[0].as_path();
    let pad = keptar.pad(0)?;

    pad.dia().invoke_indits();
    billentyu(&pad, "9");
    assert_eq!(kep_meret(&pad), (0, 0), "a rács szürke helyőrzője látszik");
    assert_eq!(dekodolasok(&pad, hibas)?, 1);
    assert_eq!(kep_meret(&pad), (0, 0));
    Ok(())
}

#[test]
fn a_hibas_foto_cimkartyaja_nem_jelenik_meg() -> Result<(), String> {
    let keptar = Keptar::uj("kartya", 0)?;
    let hibas = keptar.utak[0].as_path();
    let pad = keptar.pad(0)?;

    let azonosito = format!("folder:{}", keptar.mappa.display());
    pad.dia()
        .invoke_idorend_indits(azonosito.into(), "nyar".into(), false);
    assert!(pad.dia().get_nyitva());
    assert_eq!(dekodolasok(&pad, hibas)?, 1);

    // A PicasaPy `slideshowlabelcard` szolgáltatója sérült fotónál üres képet ad.
    billentyu(&pad, " ");
    assert!(pad.dia().get_lejatszik());
    assert!(!pad.dia().get_cimkartya_feluszas());
    assert_eq!(kep_meret(&pad), (0, 0));
    assert_eq!(dekodolasok(&pad, hibas)?, 0);
    Ok(())
}

#[test]
fn a_hibas_kep_kepernyokepe_a_picasapy_feluletevel_egyezik() -> Result<(), String> {
    use std::io::Write;

    let keptar = Keptar::uj("kepernyo", 1)?;
    let kimenet = keptar.alap.join("pr-hibas.png");
    let cel = crate::kepernyokep::KepernyokepCel {
        gyoker: keptar.alap.join("keptar"),
        gyorstar: keptar.alap.join("gyorstar"),
        kimenet: kimenet.clone(),
        szelesseg: SZELES as u32,
        magassag: MAGAS as u32,
        aktiv_mappa: None,
        allapot: None,
        nezo_id: None,
        kereses: None,
        kijelolt: None,
        cella_meret: 144,
        felirat_mod: crate::belyegfelirat::ALAPMOD.to_string(),
    };
    // Szüneteltetve, egy lépéssel a hibás dián.
    std::thread::spawn(move || crate::kepernyokep::keszit_diavetitessel(&cel, 0, 1))
        .join()
        .map_err(|_| "a képernyőkép-készítő tesztszál pánikolt".to_string())??;

    let pr = image::open(&kimenet)
        .map_err(|h| h.to_string())?
        .into_rgb8();
    assert_eq!(
        *pr.get_pixel(500, 300),
        image::Rgb([0, 0, 0]),
        "a dia nem fekete"
    );

    // A referenciát a `tests/diavetites_kep_picasapy.py --hibas` készíti.
    let py_mappa = crate::kepernyokep::picasapy_referencia_mappa(
        "picasapy-diavetites-hibas",
        "diavetites_kep_picasapy.py",
        None,
    )?;
    let py_ut = crate::kepernyokep::referencia_mappabol(
        &py_mappa,
        "picasapy-diavetites-hibas",
        "picasapy-diavetites-hibas.png",
        "diavetites_kep_picasapy.py",
    )?;
    let e = crate::kepernyokep::png_osszevetese(&kimenet, &py_ut, 64)?;
    writeln!(
        std::io::stdout(),
        "FELULETHUSEG: diavetites-hibas kuszob=64 eltero={}/{}",
        e.eltero_pixel,
        e.osszes_pixel
    )
    .map_err(|h| h.to_string())?;
    if !e.egyezik(0.05) {
        return Err(format!(
            "diavetites-hibas eltérés > 5% (64-es küszöb): {}/{}",
            e.eltero_pixel, e.osszes_pixel
        ));
    }
    Ok(())
}
