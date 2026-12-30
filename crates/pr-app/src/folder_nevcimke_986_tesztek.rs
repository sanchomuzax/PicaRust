//! A mappa helyi menüjének névcímke-keresése (#986).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};

use image::{Rgb, RgbImage};
use slint::platform::PointerEventButton;

use super::*;
use crate::kepernyokep::{picasapy_referencia_fajl, KepElteres};
use crate::munkasok::{indit_vizsgaloval, ArcSzamlalo, Vizsgalo};

const MENU_SOR_SZELESSEG: u32 = 204;
const MENU_SOR_MAGASSAG: u32 = 29;
const PIXEL_KUSZOB: u8 = 64;
const POZICIO_TURES: u32 = 3;

fn szomszedban_egyezik(kep: &RgbImage, cel: &RgbImage, x: u32, y: u32) -> bool {
    let pont = kep.get_pixel(x, y).0;
    let (szelesseg, magassag) = cel.dimensions();
    let elso_x = x.saturating_sub(POZICIO_TURES);
    let utolso_x = (x + POZICIO_TURES).min(szelesseg - 1);
    let elso_y = y.saturating_sub(POZICIO_TURES);
    let utolso_y = (y + POZICIO_TURES).min(magassag - 1);
    (elso_y..=utolso_y).any(|cel_y| {
        (elso_x..=utolso_x).any(|cel_x| {
            let cel_pont = cel.get_pixel(cel_x, cel_y).0;
            pont.iter()
                .zip(cel_pont)
                .all(|(a, b)| a.abs_diff(b) <= PIXEL_KUSZOB)
        })
    })
}

fn nevcimke_sor_elterese(sajat: &RgbImage, referencia: &RgbImage) -> Result<KepElteres, String> {
    if sajat.dimensions() != referencia.dimensions() {
        return Err(format!(
            "eltérő névcímke-sorméret: {:?} != {:?}",
            sajat.dimensions(),
            referencia.dimensions()
        ));
    }
    let (szelesseg, magassag) = sajat.dimensions();
    let eltero_pixel = (0..magassag)
        .flat_map(|y| (0..szelesseg).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            !szomszedban_egyezik(sajat, referencia, x, y)
                || !szomszedban_egyezik(referencia, sajat, x, y)
        })
        .count();
    Ok(KepElteres {
        szelesseg,
        magassag,
        osszes_pixel: (szelesseg as usize) * (magassag as usize),
        eltero_pixel,
        max_csatorna_kulonbseg: 0,
        osszes_csatorna_elteres: 0,
    })
}

fn sotet_felirat_latszik(sajat: &RgbImage, referencia: &RgbImage) -> bool {
    let (szelesseg, magassag) = referencia.dimensions();
    let mut referencia_sotet = 0usize;
    let mut sajat_sotet = 0usize;
    for y in 0..magassag {
        for x in 0..szelesseg {
            let pont = referencia.get_pixel(x, y).0;
            if !pont.iter().all(|csatorna| *csatorna < 190) {
                continue;
            }
            referencia_sotet += 1;
            let elso_x = x.saturating_sub(POZICIO_TURES);
            let utolso_x = (x + POZICIO_TURES).min(szelesseg - 1);
            let elso_y = y.saturating_sub(POZICIO_TURES);
            let utolso_y = (y + POZICIO_TURES).min(magassag - 1);
            let van_sotet = (elso_y..=utolso_y).any(|sajat_y| {
                (elso_x..=utolso_x).any(|sajat_x| {
                    sajat
                        .get_pixel(sajat_x, sajat_y)
                        .0
                        .iter()
                        .all(|csatorna| *csatorna < 110)
                })
            });
            sajat_sotet += usize::from(van_sotet);
        }
    }
    referencia_sotet > 0 && sajat_sotet * 100 >= referencia_sotet * 60
}

fn nevcimke_menu_merese(proba: &Proba) -> Result<(), String> {
    let (felirat_x, kozep_y) = proba.sor("Névcímkék hozzáadása")?;
    let x = (felirat_x - 12.0).round() as u32;
    let y = (kozep_y - MENU_SOR_MAGASSAG as f32 / 2.0).round() as u32;
    let meret = proba.ablak.size();
    let puffer = rajz(&proba.ablak);
    let teljes = RgbImage::from_fn(meret.width, meret.height, |px, py| {
        let p = puffer[(py * meret.width + px) as usize];
        Rgb([p.r, p.g, p.b])
    });
    let kivagas =
        image::imageops::crop_imm(&teljes, x, y, MENU_SOR_SZELESSEG, MENU_SOR_MAGASSAG).to_image();
    let referencia =
        picasapy_referencia_fajl("picasapy-folder-nevcimke-986/mappa-nevcimke-menu.png")?;
    let referencia = image::open(referencia)
        .map_err(|hiba| hiba.to_string())?
        .into_rgb8();
    let referencia = image::imageops::crop_imm(
        &referencia,
        0,
        MENU_SOR_MAGASSAG * 3,
        MENU_SOR_SZELESSEG,
        MENU_SOR_MAGASSAG,
    )
    .to_image();
    assert!(
        sotet_felirat_latszik(&kivagas, &referencia),
        "a Névcímkék hozzáadása sora hiányzik vagy szürkére van állítva"
    );
    let meres = nevcimke_sor_elterese(&kivagas, &referencia)?;
    let felulethuseg = format!(
        "FELULETHUSEG: mappa-nevcimke-helyimenu terulet={x},{y},{}x{} kuszob=64 tures=3px eltero={}/{}\n",
        MENU_SOR_SZELESSEG,
        MENU_SOR_MAGASSAG,
        meres.eltero_pixel,
        meres.osszes_pixel
    );
    std::io::Write::write_all(&mut std::io::stdout(), felulethuseg.as_bytes())
        .map_err(|hiba| hiba.to_string())?;
    assert!(
        meres.egyezik(0.05),
        "a mappa névcímke menüsora több mint 5%-ban eltér a PicasaPy-tól"
    );
    assert_eq!(
        meres.osszes_pixel,
        (MENU_SOR_SZELESSEG * MENU_SOR_MAGASSAG) as usize,
        "csak a Névcímkék hozzáadása sora legyen a mérésben"
    );
    let kikapcsolt = RgbImage::from_fn(MENU_SOR_SZELESSEG, MENU_SOR_MAGASSAG, |x, y| {
        let pixel = referencia.get_pixel(x, y);
        if pixel.0.iter().any(|csatorna| *csatorna < 245) {
            Rgb([150, 150, 150])
        } else {
            *pixel
        }
    });
    let ellenproba = nevcimke_sor_elterese(&kikapcsolt, &referencia)?;
    assert!(
        ellenproba.egyezik(0.05),
        "az ellenpróba ellenőrzi, hogy a sort külön vizsgáljuk"
    );
    assert!(
        !sotet_felirat_latszik(&kikapcsolt, &referencia),
        "az ellenpróba szürke feliratát ne lássa aktívnak a mérés"
    );
    Ok(())
}

const IDO: i128 = 1_646_092_800_000_000_000;
const CEL: [&str; 5] = [
    "a.jpg",
    "b-neves.jpg",
    "c-video.mov",
    "d-nevtelen.jpg",
    "e-mellozott.jpg",
];
const MASIK: [&str; 2] = ["m1.jpg", "m2.jpg"];
/// A PicasaPy-mérés (`viselkedes.txt`) szerint a célmappából ezek kerülnek a vizsgáló elé.
const CEL_VIZSGALANDO: [&str; 3] = ["cel/a.jpg", "cel/d-nevtelen.jpg", "cel/e-mellozott.jpg"];

/// A vizsgáló elé került képek, `mappa/név` alakban.
type Vizsgalt = Arc<Mutex<Vec<String>>>;

/// A modell helyett a kép nevét jegyzi fel. Kapuval addig áll, amíg a kapu küldője el nem tűnik.
fn hamis_vizsgalo(vizsgalt: Vizsgalt, kapu: Option<Receiver<()>>) -> Vizsgalo {
    Box::new(move |ut: &Path| {
        let mappa = ut.parent().and_then(Path::file_name).unwrap_or_default();
        let nev = ut.file_name().unwrap_or_default();
        if let Ok(mut lista) = vizsgalt.lock() {
            lista.push(format!(
                "{}/{}",
                mappa.to_string_lossy(),
                nev.to_string_lossy()
            ));
        }
        if let Some(kapu) = &kapu {
            // a küldő eldobása nyitja ki a kaput, ezért a hiba is továbbenged
            let _ = kapu.recv();
        }
        Ok(Some(0))
    })
}

/// A `Kezelo` arckereső szálát a hamis vizsgálóval működőre cseréli.
fn keresot_cserel(
    kezelo: &mut Kezelo,
    gyorstar: &Path,
    betolt: impl FnOnce() -> Result<Vizsgalo, String> + Send + 'static,
) {
    let szamlalo = Arc::new(ArcSzamlalo::default());
    kezelo.arc_ki = indit_vizsgaloval(gyorstar.join("arcok.tsv"), Arc::clone(&szamlalo), betolt);
    kezelo.arc_szamlalo = szamlalo;
}

/// Mikor áll be a szál: az induláskori sor előtt, vagy csak a betöltött képtár után.
#[derive(Clone, Copy, PartialEq)]
enum Mikor {
    Indulaskor,
    Betoltes,
}

struct Kereses {
    proba: Proba,
    gyorstar: PathBuf,
    vizsgalt: Vizsgalt,
    kapu: Option<Sender<()>>,
}

fn keptar_mappa(gyoker: &Path, nev: &str, fotok: &[&str]) -> Result<Mappa, String> {
    let ut = gyoker.join(nev);
    std::fs::create_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
    let fotok = fotok
        .iter()
        .zip(1u64..)
        .map(|(fajl, meret)| {
            let ut = ut.join(fajl);
            std::fs::write(&ut, b"x").map_err(|hiba| hiba.to_string())?;
            Ok(Foto {
                ut,
                meret,
                mtime_ns: IDO,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(Mappa {
        nev: nev.to_string(),
        ut,
        fotok,
    })
}

impl Kereses {
    /// Két mappa; a célmappában azonosított, névtelen és mellőzött arc, és egy videó.
    fn uj(nev: &str, mikor: Mikor, kapuval: bool) -> Result<Self, String> {
        let gyorstar = TesztGyorstar::uj(nev)?;
        let ut = gyorstar.0.clone();
        let gyoker = ut.join("kepek");
        let mappak = vec![
            keptar_mappa(&gyoker, "cel", &CEL)?,
            keptar_mappa(&gyoker, "masik", &MASIK)?,
        ];
        let arc = "rect64(3f845bcb59418507)";
        let ini = format!(
            "[b-neves.jpg]\nfaces={arc},1a2b3c4d5e6f7788\n\
             [d-nevtelen.jpg]\nfaces={arc},0\n\
             [e-mellozott.jpg]\nfaces={arc},ffffffffffffffff\n"
        );
        std::fs::write(gyoker.join("cel").join(".picasa.ini"), ini)
            .map_err(|hiba| hiba.to_string())?;

        let vizsgalt = Vizsgalt::default();
        let (kapu_ki, kapu_be) = mpsc::channel();
        let vizsgalo_naplo = Arc::clone(&vizsgalt);
        let kapu_be = kapuval.then_some(kapu_be);
        let betolt = move || Ok(hamis_vizsgalo(vizsgalo_naplo, kapu_be));
        let mut betolt = Some(betolt);
        let mut proba = Proba::felallit_elokeszitve(gyorstar, mappak, false, |kezelo| {
            if mikor == Mikor::Indulaskor {
                if let Some(betolt) = betolt.take() {
                    keresot_cserel(kezelo, &ut, betolt);
                }
            }
        })?;
        if let Some(betolt) = betolt.take() {
            keresot_cserel(&mut proba.kezelo, &ut, betolt);
        }
        Ok(Self {
            proba,
            gyorstar: ut,
            vizsgalt,
            kapu: kapuval.then_some(kapu_ki),
        })
    }

    fn vizsgalt(&self) -> Vec<String> {
        self.vizsgalt
            .lock()
            .map(|lista| lista.clone())
            .unwrap_or_default()
    }

    /// (kész, összes) az állapotsor számlálójából.
    fn szamlalo(&self) -> (usize, usize) {
        let szamlalo = &self.proba.kezelo.arc_szamlalo;
        (
            szamlalo.kesz.load(Ordering::SeqCst),
            szamlalo.osszes.load(Ordering::SeqCst),
        )
    }

    /// Valódi jobb kattintás a mappa során, majd bal kattintás a Névcímkék hozzáadása tételen.
    fn nevcimkek(&mut self, mappa: &str) -> Result<(), String> {
        mappamenu_nyitasa(&self.proba, mappa)?;
        self.proba.kattint(
            self.proba.sor("Névcímkék hozzáadása")?,
            PointerEventButton::Left,
        );
        self.proba.feldolgoz();
        Ok(())
    }

    /// Megvárja, hogy a vizsgáló elé ennyi kép kerüljön.
    fn vizsgalatig(&mut self, db: usize) -> Result<(), String> {
        let hatarido = Instant::now() + Duration::from_secs(20);
        while self.vizsgalt().len() < db {
            if Instant::now() > hatarido {
                return Err(format!("nem indult el a vizsgálat: {:?}", self.vizsgalt()));
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        Ok(())
    }

    /// Megvárja, hogy az arckereső elfogyassza a munkáját, és utána már ne történjen semmi.
    fn bevar(&mut self) -> Result<(), String> {
        let hatarido = Instant::now() + Duration::from_secs(30);
        let mut elozo = (0, (0, 0));
        let mut nyugodt = Instant::now();
        loop {
            self.proba.feldolgoz();
            std::thread::sleep(Duration::from_millis(20));
            let most = (self.vizsgalt().len(), self.szamlalo());
            if most != elozo {
                elozo = most;
                nyugodt = Instant::now();
            } else if most.1 .0 == most.1 .1 && nyugodt.elapsed() > Duration::from_millis(900) {
                return Ok(());
            }
            if Instant::now() > hatarido {
                return Err(format!("az arckereső nem állt meg: {most:?}"));
            }
        }
    }
}

fn mappamenu_nyitasa(proba: &Proba, mappa: &str) -> Result<(), String> {
    let lista = proba.kezelo.oldalsav_lista();
    let sor = (0..lista.row_count())
        .find(|&i| {
            lista
                .row_data(i)
                .is_some_and(|e| e.fajta == "folder" && (mappa.is_empty() || e.nev == mappa))
        })
        .and_then(|i| u16::try_from(i).ok())
        .ok_or_else(|| format!("nincs mappasor az oldalsávban: {mappa}"))?;
    let elso = proba.app.get_mappafejlec_y() + 33.0;
    proba.jobb_kattint((60.0, elso + 22.0 * f32::from(sor)));
    assert!(proba.helyi_nyitva(), "a mappamenü nem nyílt meg");
    Ok(())
}

#[test]
fn a_mappa_nevcimke_menuje_az_adott_mappa_kepeit_arckeresi_sorba_teszi() -> Result<(), String> {
    let mut proba = Proba::uj("986-mappa-nevcimke")?;
    let vizsgalt = Vizsgalt::default();
    let naplo = Arc::clone(&vizsgalt);
    let gyorstar = proba._gyorstar.0.clone();
    keresot_cserel(&mut proba.kezelo, &gyorstar, move || {
        Ok(hamis_vizsgalo(naplo, None))
    });
    let mut kereses = Kereses {
        proba,
        gyorstar,
        vizsgalt,
        kapu: None,
    };

    // Betöltés közben az első kép már a rácson van, a második ugyanebből a mappából még sorban.
    let mut teljes = kereses.proba.kezelo.teljes_konyvtar();
    let betoltott = &mut teljes[0];
    let sorban = betoltott.fotok.split_off(1);
    {
        let mut allapot = kereses.proba.kezelo.allapot.borrow_mut();
        allapot.fotok.truncate(1);
        allapot.mappak[0].tartomany.db = 1;
    }
    kereses
        .proba
        .kezelo
        .mappa_sor
        .push_back(UtemezettMappa::uj(Mappa {
            ut: betoltott.ut.clone(),
            nev: betoltott.nev.clone(),
            fotok: sorban,
        }));

    mappamenu_nyitasa(&kereses.proba, "")?;
    kereses.proba.kattint(
        kereses.proba.sor("Névcímkék hozzáadása")?,
        PointerEventButton::Left,
    );
    kereses.bevar()?;

    assert_eq!(kereses.vizsgalt(), ["egy/kep-0.jpg", "egy/kep-1.jpg"]);
    assert_eq!(kereses.szamlalo(), (2, 2));
    Ok(())
}

#[test]
fn a_nevcimkek_menu_sora_a_picasapy_mereset_hozza() -> Result<(), String> {
    let proba = Proba::uj("986-nevcimke-meres")?;
    mappamenu_nyitasa(&proba, "")?;
    nevcimke_menu_merese(&proba)
}

#[test]
fn a_detektorhibas_kep_a_menubol_inditott_masodik_keresesben_ujra_sorra_kerul() -> Result<(), String>
{
    let mut kereses = Kereses::uj("986-detektorhiba", Mikor::Betoltes, false)?;
    let vizsgalt = Arc::clone(&kereses.vizsgalt);
    let hivasok = Arc::new(AtomicUsize::new(0));
    let vizsgalo_hivasok = Arc::clone(&hivasok);
    keresot_cserel(&mut kereses.proba.kezelo, &kereses.gyorstar, move || {
        Ok(Box::new(move |ut: &Path| {
            let mappa = ut.parent().and_then(Path::file_name).unwrap_or_default();
            let nev = ut.file_name().unwrap_or_default();
            if let Ok(mut lista) = vizsgalt.lock() {
                lista.push(format!(
                    "{}/{}",
                    mappa.to_string_lossy(),
                    nev.to_string_lossy()
                ));
            }
            if vizsgalo_hivasok.fetch_add(1, Ordering::SeqCst) == 0 {
                Err("a detektor első futásának hibája".to_string())
            } else {
                Ok(Some(0usize))
            }
        }) as Vizsgalo)
    });

    kereses.nevcimkek("cel")?;
    kereses.bevar()?;
    assert_eq!(kereses.vizsgalt(), CEL_VIZSGALANDO);

    kereses.nevcimkek("cel")?;
    kereses.bevar()?;
    assert_eq!(
        kereses.vizsgalt(),
        [&CEL_VIZSGALANDO[..], &["cel/a.jpg"]].concat(),
        "a detektorhibás képet a második menükattintás újra vizsgálja"
    );
    Ok(())
}

#[test]
fn a_nem_dekodolhato_kepet_a_masodik_menukattintas_nem_teszi_ujra_sorra() -> Result<(), String> {
    let mut kereses = Kereses::uj("986-dekodolasi-hiba", Mikor::Betoltes, false)?;
    let vizsgalt = Arc::clone(&kereses.vizsgalt);
    keresot_cserel(&mut kereses.proba.kezelo, &kereses.gyorstar, move || {
        Ok(Box::new(move |ut: &Path| {
            let mappa = ut.parent().and_then(Path::file_name).unwrap_or_default();
            let nev = ut.file_name().unwrap_or_default();
            if let Ok(mut lista) = vizsgalt.lock() {
                lista.push(format!(
                    "{}/{}",
                    mappa.to_string_lossy(),
                    nev.to_string_lossy()
                ));
            }
            Ok(None)
        }) as Vizsgalo)
    });

    kereses.nevcimkek("cel")?;
    kereses.bevar()?;
    assert_eq!(kereses.vizsgalt(), CEL_VIZSGALANDO);

    kereses.nevcimkek("cel")?;
    kereses.bevar()?;
    assert_eq!(kereses.vizsgalt(), CEL_VIZSGALANDO);
    assert_eq!(kereses.szamlalo(), (3, 3));
    Ok(())
}

#[test]
fn a_menu_csak_a_valasztott_mappa_vizsgalando_kepeit_vizsgalja() -> Result<(), String> {
    let mut kereses = Kereses::uj("986-valasztott", Mikor::Betoltes, false)?;
    kereses.nevcimkek("cel")?;
    kereses.bevar()?;

    // a videó, az azonosított arcú kép és a másik mappa képei kimaradnak
    assert_eq!(kereses.vizsgalt(), CEL_VIZSGALANDO);
    assert_eq!(kereses.szamlalo(), (3, 3));
    Ok(())
}

#[test]
fn a_korabban_vizsgalt_kep_es_a_masodik_kattintas_nem_vizsgal_ujra() -> Result<(), String> {
    let mut kereses = Kereses::uj("986-masodik", Mikor::Betoltes, false)?;
    let elso = kereses.gyorstar.join("kepek").join("cel").join("a.jpg");
    kereses
        .proba
        .kezelo
        .indulo
        .arc_kesz_kulcsok
        .insert(pr_faces::arcnaplo::kulcs(&elso, 1, IDO));
    kereses.nevcimkek("cel")?;
    kereses.bevar()?;
    assert_eq!(kereses.vizsgalt(), &CEL_VIZSGALANDO[1..]);

    kereses.nevcimkek("cel")?;
    kereses.bevar()?;
    assert_eq!(kereses.vizsgalt(), &CEL_VIZSGALANDO[1..]);
    assert_eq!(kereses.szamlalo(), (2, 2));
    Ok(())
}

#[test]
fn az_induloban_megvizsgalt_kepet_a_menu_nem_teszi_ujra_sorba() -> Result<(), String> {
    let mut kereses = Kereses::uj("986-indulo", Mikor::Indulaskor, false)?;
    kereses.bevar()?;
    let indulo = kereses.vizsgalt();
    let mut rendezve = indulo.clone();
    rendezve.sort();
    let vart = [&CEL_VIZSGALANDO[..], &["masik/m1.jpg", "masik/m2.jpg"]].concat();
    // a PicasaPy az önműködő keresésben is kihagyja a videót és az azonosított arcot
    assert_eq!(rendezve, vart);
    assert_eq!(kereses.szamlalo(), (5, 5));

    kereses.nevcimkek("cel")?;
    kereses.bevar()?;
    assert_eq!(kereses.vizsgalt(), indulo);
    assert_eq!(kereses.szamlalo(), (5, 5));
    Ok(())
}

#[test]
fn futo_kereses_kozben_a_masik_mappa_keresese_lep_a_helyere() -> Result<(), String> {
    let mut kereses = Kereses::uj("986-csere", Mikor::Betoltes, true)?;
    kereses.nevcimkek("cel")?;
    kereses.vizsgalatig(1)?;
    kereses.nevcimkek("masik")?;
    kereses.kapu = None;
    kereses.bevar()?;

    // a folyamatban lévő kép elkészül, a célmappa maradéka elmarad
    assert_eq!(
        kereses.vizsgalt(),
        ["cel/a.jpg", "masik/m1.jpg", "masik/m2.jpg"]
    );
    assert_eq!(kereses.szamlalo(), (3, 3));
    Ok(())
}

#[test]
fn a_menubol_kert_mappa_a_hattersor_ele_all_es_a_hattersor_megmarad() -> Result<(), String> {
    let mut kereses = Kereses::uj("986-elore", Mikor::Indulaskor, true)?;
    // az induló háttérsor a `masik` mappa első képénél áll
    kereses.vizsgalatig(1)?;
    kereses.nevcimkek("cel")?;
    kereses.kapu = None;
    kereses.bevar()?;

    assert_eq!(
        kereses.vizsgalt(),
        [
            "masik/m1.jpg",
            "cel/a.jpg",
            "cel/d-nevtelen.jpg",
            "cel/e-mellozott.jpg",
            "masik/m2.jpg"
        ]
    );
    assert_eq!(kereses.szamlalo(), (5, 5));
    Ok(())
}

#[test]
fn a_keresesbol_kizart_mappa_kepei_nem_kerulnek_a_vizsgalo_ele() -> Result<(), String> {
    let mut kereses = Kereses::uj("986-kizart", Mikor::Betoltes, false)?;
    let cel = kereses.gyorstar.join("kepek").join("cel");
    std::fs::write(
        kereses.gyorstar.join("frexcludefolders.txt"),
        pr_scan::exclude::write_exclude_folders(&[cel.to_string_lossy().into_owned()]),
    )
    .map_err(|hiba| hiba.to_string())?;
    kereses.nevcimkek("cel")?;
    kereses.bevar()?;

    assert!(kereses.vizsgalt().is_empty(), "{:?}", kereses.vizsgalt());
    assert_eq!(kereses.szamlalo(), (0, 0));
    Ok(())
}

#[test]
fn hianyzo_modellnel_a_kattintas_nem_szamlal_es_naplozott_jelzest_ad() -> Result<(), String> {
    let mut kereses = Kereses::uj("986-modell", Mikor::Betoltes, false)?;
    keresot_cserel(&mut kereses.proba.kezelo, &kereses.gyorstar, || {
        Err("nincs modell".to_string())
    });
    assert!(!kereses.proba.kezelo.arc_szamlalo.modell_jelzes());
    kereses.nevcimkek("cel")?;
    kereses.bevar()?;

    assert_eq!(kereses.szamlalo(), (0, 0));
    assert!(
        kereses.proba.kezelo.arc_szamlalo.modell_jelzes(),
        "a kattintás néma maradt"
    );
    Ok(())
}

#[test]
fn a_hatterbe_kuldesi_hibaja_visszavonja_a_szamlalot() -> Result<(), String> {
    let (ki, be) = mpsc::channel();
    drop(be);
    let szamlalo = ArcSzamlalo::default();
    let foto = mappa(1).fotok[0].clone();

    szamlalo.hatterbe(foto, &ki);

    assert_eq!(szamlalo.osszes.load(Ordering::SeqCst), 0);
    Ok(())
}
