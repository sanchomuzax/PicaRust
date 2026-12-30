//! A mappa helyi menüjének névcímke-keresése (#986).

use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};

use image::{Rgb, RgbImage};
use slint::platform::PointerEventButton;

use super::*;
use crate::kepernyokep::{kepek_osszevetese, picasapy_referencia_fajl};
use crate::munkasok::{indit_vizsgaloval, ArcSzamlalo, Vizsgalo};

const MENU_SOR_SZELESSEG: u32 = 204;
const MENU_SOR_MAGASSAG: u32 = 29;

fn nevcimke_menu_merese(proba: &Proba) -> Result<(), String> {
    let (felirat_x, kozep_y) = proba.sor("Névcímkék hozzáadása")?;
    let x = (felirat_x - 12.0).round() as u32;
    let y = (kozep_y - 3.5 * MENU_SOR_MAGASSAG as f32).round() as u32;
    let meret = proba.ablak.size();
    let puffer = rajz(&proba.ablak);
    let teljes = RgbImage::from_fn(meret.width, meret.height, |px, py| {
        let p = puffer[(py * meret.width + px) as usize];
        Rgb([p.r, p.g, p.b])
    });
    let kivagas =
        image::imageops::crop_imm(&teljes, x, y, MENU_SOR_SZELESSEG, MENU_SOR_MAGASSAG * 4)
            .to_image();
    let referencia =
        picasapy_referencia_fajl("picasapy-folder-nevcimke-986/mappa-nevcimke-menu.png")?;
    let referencia = image::open(referencia)
        .map_err(|hiba| hiba.to_string())?
        .into_rgb8();
    let mut sajat_nyers = Vec::new();
    let mut referencia_nyers = Vec::new();
    let mut maszkolt = 0usize;
    for py in 0..MENU_SOR_MAGASSAG * 4 {
        for px in 0..MENU_SOR_SZELESSEG {
            // A két szomszédos művelet a jelenlegi PicaRustban szürke, a PicasaPy-ban aktív.
            // Csak e két, jegyen kívüli felirat raszterét hagyjuk ki; a menüsorok és elválasztók
            // háttere, valamint a névcímke tétel teljes tartalma összevetésben marad.
            let masik_muvelet_szovege =
                (3..169).contains(&px) && ((32..51).contains(&py) || (64..83).contains(&py));
            if masik_muvelet_szovege {
                maszkolt += 1;
                continue;
            }
            sajat_nyers.extend_from_slice(&kivagas.get_pixel(px, py).0);
            referencia_nyers.extend_from_slice(&referencia.get_pixel(px, py).0);
        }
    }
    let vizsgalt = (MENU_SOR_SZELESSEG * MENU_SOR_MAGASSAG * 4) as usize - maszkolt;
    let sajat = RgbImage::from_raw(vizsgalt as u32, 1, sajat_nyers)
        .ok_or("a vizsgált felületi pixelek mérete hibás")?;
    let referencia = RgbImage::from_raw(vizsgalt as u32, 1, referencia_nyers)
        .ok_or("a referencia felületi pixelek mérete hibás")?;
    let meres = kepek_osszevetese(&sajat, &referencia, 64)?;
    let felulethuseg = format!(
        "FELULETHUSEG: mappa-nevcimke-helyimenu terulet={x},{y},{}x{} kuszob=64 eltero={}/{} maszkolt_pixel={maszkolt}\n",
        MENU_SOR_SZELESSEG,
        MENU_SOR_MAGASSAG * 4,
        meres.eltero_pixel,
        meres.osszes_pixel
    );
    std::io::Write::write_all(&mut std::io::stdout(), felulethuseg.as_bytes())
        .map_err(|hiba| hiba.to_string())?;
    assert!(
        meres.egyezik(0.05),
        "a mappa névcímke menüsora több mint 5%-ban eltér a PicasaPy-tól"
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
        Ok(0)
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

    mappamenu_nyitasa(&kereses.proba, "")?;
    nevcimke_menu_merese(&kereses.proba)?;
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
fn kuldesi_hibanal_a_szamlalo_nem_marad_magasabb() -> Result<(), String> {
    let gyorstar = TesztGyorstar::uj("986-kuldes")?;
    // a próbakezelő arccsatornájának nincs fogadója: minden küldés hibát ad
    let mut proba = Proba::mappakkal_figyelo_nelkul(gyorstar, vec![mappa(2)])?;
    let szamlalt = |proba: &Proba| proba.kezelo.arc_szamlalo.osszes.load(Ordering::SeqCst);
    assert_eq!(szamlalt(&proba), 0, "az induló sorba tétel után");

    mappamenu_nyitasa(&proba, "")?;
    proba.kattint(proba.sor("Névcímkék hozzáadása")?, PointerEventButton::Left);
    proba.feldolgoz();
    assert_eq!(szamlalt(&proba), 0, "a menüpont után");
    Ok(())
}
