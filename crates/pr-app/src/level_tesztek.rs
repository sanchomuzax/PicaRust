//! Az E-mail küldés (#983) próbái: kiválasztás, parancssor, indítás kimenetelei és a mellékletek
//! előkészítése. Valódi levelezőprogram sehol nem indul.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

use super::*;
use crate::megnyitas_ezzel_felulet::probamappa::Probamappa;

/// A próbák alapindítója: semmit nem indít.
pub(crate) struct TiltottIndito;

impl Indito for TiltottIndito {
    fn mellekletet_tud_vinni(&self) -> bool {
        true
    }

    fn xdg_email(&self, _argumentumok: &[OsString]) -> XdgEredmeny {
        XdgEredmeny::Hiba("a próbában nem indulhat levelező".to_owned())
    }

    fn cim_megnyitasa(&self, _cim: &str) -> Result<(), String> {
        Err("a próbában nem indulhat levelező".to_owned())
    }
}

/// Rögzítő indító: feljegyzi a kéréseket, és a megadott eredményt adja vissza.
pub(crate) struct ProbaIndito {
    pub(crate) eredmeny: XdgEredmeny,
    pub(crate) mellekletes: bool,
    pub(crate) cim_hibas: bool,
    pub(crate) gyoker: Probamappa,
    pub(crate) hivasok: Mutex<Vec<Vec<OsString>>>,
    pub(crate) cimek: Mutex<Vec<String>>,
    /// Ha van, az indítás addig vár, amíg a próba nem küld jelet.
    pub(crate) kapu: Mutex<Option<std::sync::mpsc::Receiver<()>>>,
}

impl ProbaIndito {
    pub(crate) fn uj(nev: &str, eredmeny: XdgEredmeny) -> Result<Self, String> {
        Ok(Self {
            eredmeny,
            mellekletes: true,
            cim_hibas: false,
            gyoker: Probamappa::uj(nev)?,
            hivasok: Mutex::default(),
            cimek: Mutex::default(),
            kapu: Mutex::default(),
        })
    }

    /// Hívásonként a csatolt fájlok.
    pub(crate) fn mellekletek(&self) -> Vec<Vec<PathBuf>> {
        let Ok(hivasok) = self.hivasok.lock() else {
            return Vec::new();
        };
        hivasok
            .iter()
            .map(|sor| {
                sor.iter()
                    .zip(sor.iter().skip(1))
                    .filter(|(kapcsolo, _)| kapcsolo.as_os_str() == "--attach")
                    .map(|(_, ut)| PathBuf::from(ut))
                    .collect()
            })
            .collect()
    }
}

impl Indito for ProbaIndito {
    fn mellekletet_tud_vinni(&self) -> bool {
        self.mellekletes
    }

    fn xdg_email(&self, argumentumok: &[OsString]) -> XdgEredmeny {
        if let Ok(mut hivasok) = self.hivasok.lock() {
            hivasok.push(argumentumok.to_vec());
        }
        if let Some(kapu) = self.kapu.lock().ok().and_then(|mut kapu| kapu.take()) {
            // a várakozás korlátos: hibás próba ne akassza meg a futást
            let _ = kapu.recv_timeout(Duration::from_secs(10));
        }
        self.eredmeny.clone()
    }

    fn cim_megnyitasa(&self, cim: &str) -> Result<(), String> {
        if let Ok(mut cimek) = self.cimek.lock() {
            cimek.push(cim.to_owned());
        }
        if self.cim_hibas {
            Err("nincs böngésző".to_owned())
        } else {
            Ok(())
        }
    }

    fn ideiglenes_gyoker(&self) -> PathBuf {
        self.gyoker.ut().to_path_buf()
    }
}

fn utak(nevek: &[&str]) -> Vec<PathBuf> {
    nevek.iter().map(PathBuf::from).collect()
}

fn racs(kijelolt: &[&str]) -> Nezet {
    Nezet::Racs {
        kijelolt: utak(kijelolt),
    }
}

fn nezo(nezett: Option<&str>) -> Nezet {
    Nezet::Nezo {
        nezett: nezett.map(PathBuf::from),
    }
}

#[test]
fn racsban_a_nem_ures_talca_megy_kijeloles_nelkul_semmi() {
    // megtartott kép a tálcán, más a kijelölés: a tálca teljes tartalma (PicasaPy-n mérve)
    assert_eq!(
        kuldendo_utak(utak(&["a", "b"]), utak(&["a"]), racs(&["b"])),
        utak(&["a", "b"])
    );
    assert_eq!(
        kuldendo_utak(Vec::new(), Vec::new(), racs(&["b"])),
        utak(&["b"])
    );
    assert!(kuldendo_utak(utak(&["a"]), utak(&["a"]), racs(&[])).is_empty());
}

#[test]
fn nezoben_a_latott_kep_megy_akkor_is_ha_a_racskijeloles_masik() {
    // a látott kép a tálcán van: a teljes tálca, mint a PicasaPy-ban
    assert_eq!(
        kuldendo_utak(utak(&["a", "b"]), utak(&["a"]), nezo(Some("b"))),
        utak(&["a", "b"])
    );
    // ellapoztak: az elavult kijelölés-tükör (b) kimarad, a megtartott és a látott megy
    assert_eq!(
        kuldendo_utak(utak(&["a", "b"]), utak(&["a"]), nezo(Some("c"))),
        utak(&["a", "c"])
    );
    assert_eq!(
        kuldendo_utak(utak(&["b"]), Vec::new(), nezo(Some("c"))),
        utak(&["c"])
    );
    assert_eq!(
        kuldendo_utak(Vec::new(), Vec::new(), nezo(Some("c"))),
        utak(&["c"])
    );
    assert!(kuldendo_utak(utak(&["a"]), utak(&["a"]), nezo(None)).is_empty());
}

#[test]
fn a_gomb_kijelolessel_vagy_latott_keppel_el() -> Result<(), String> {
    indito_beallit(Arc::new(ProbaIndito::uj("983-eng", XdgEredmeny::Elindult)?));
    assert!(engedelyezett(false, false, true));
    assert!(
        !engedelyezett(false, true, false),
        "rácsban a kijelölés dönt"
    );
    assert!(engedelyezett(true, true, false));
    assert!(
        !engedelyezett(true, false, true),
        "nézőben a látott kép dönt"
    );
    let mut mellekletlen = ProbaIndito::uj("983-eng2", XdgEredmeny::Elindult)?;
    mellekletlen.mellekletes = false;
    indito_beallit(Arc::new(mellekletlen));
    assert!(
        !engedelyezett(false, false, true),
        "melléklet nélkül szürke"
    );
    assert!(!engedelyezett(true, true, false));
    Ok(())
}

#[test]
fn a_level_targya_es_torzse_a_kepszam_szerint_szol() {
    assert_eq!(targy(1), "Küldök egy képet");
    assert_eq!(targy(3), "Küldök 3 képet");
    assert_eq!(torzs(1), "Ön 1 képet kapott.\n\n");
    assert_eq!(torzs(3), "Ön 3 képet kapott.\n\n");
}

#[test]
fn a_parancssor_kepenkent_egy_csatolast_ad() {
    let sor: Vec<String> = parancssor(&utak(&["album/a b.jpg", "album/b.jpg"]))
        .iter()
        .map(|darab| darab.to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        sor,
        [
            "--utf8",
            "--subject",
            "Küldök 2 képet",
            "--body",
            "Ön 2 képet kapott.\n\n",
            "--attach",
            "album/a b.jpg",
            "--attach",
            "album/b.jpg",
        ]
    );
}

#[test]
fn a_mailto_cim_a_python_quote_szerint_kodolt() {
    assert_eq!(
        mailto_cim(1),
        "mailto:?subject=K%C3%BCld%C3%B6k%20egy%20k%C3%A9pet&body=%C3%96n%201%20k%C3%A9pet\
         %20kapott.%0A%0A"
    );
}

#[test]
fn a_sikeres_inditas_nem_nyit_uj_cimet() -> Result<(), String> {
    let indito = ProbaIndito::uj("983-ok", XdgEredmeny::Elindult)?;
    assert_eq!(levelezo_inditas(&indito, &utak(&["a"])), Ok(()));
    assert_eq!(indito.mellekletek(), [utak(&["a"])]);
    assert!(indito.cimek.lock().map_err(|h| h.to_string())?.is_empty());
    Ok(())
}

#[test]
fn a_nem_nulla_kilepesi_kod_hibat_ad_es_nem_nyit_mellekletlen_levelet() -> Result<(), String> {
    let indito = ProbaIndito::uj("983-nemnulla", XdgEredmeny::NemNulla)?;
    assert_eq!(
        levelezo_inditas(&indito, &utak(&["a"])),
        Err("Nem található levelezőprogram.".to_owned())
    );
    assert!(indito.cimek.lock().map_err(|h| h.to_string())?.is_empty());
    Ok(())
}

#[test]
fn hianyzo_xdg_email_eseten_melleklet_nelkuli_level_nyilik_figyelmeztetessel() -> Result<(), String>
{
    let indito = ProbaIndito::uj("983-hianyzik", XdgEredmeny::Hianyzik)?;
    let hiba = levelezo_inditas(&indito, &utak(&["a", "b"]))
        .err()
        .ok_or("a melléklet nélküli visszaesés nem lehet siker")?;
    assert_eq!(
        hiba,
        "Nem található csatolmányt támogató levelezőprogram; üres levél nyílik, a képek \
         csatolása nélkül."
    );
    assert_eq!(
        *indito.cimek.lock().map_err(|h| h.to_string())?,
        [mailto_cim(2)]
    );
    Ok(())
}

#[test]
fn ha_a_cim_sem_nyithato_nincs_levelezoprogram() -> Result<(), String> {
    let mut indito = ProbaIndito::uj("983-nincs", XdgEredmeny::Hianyzik)?;
    indito.cim_hibas = true;
    assert_eq!(
        levelezo_inditas(&indito, &utak(&["a"])),
        Err("Nem található levelezőprogram.".to_owned())
    );
    let egyeb = ProbaIndito::uj("983-egyeb", XdgEredmeny::Hiba("nincs jog".to_owned()))?;
    assert_eq!(
        levelezo_inditas(&egyeb, &utak(&["a"])),
        Err("nincs jog".to_owned())
    );
    Ok(())
}

fn rendszer(program: &str, varakozas: Duration) -> RendszerIndito {
    RendszerIndito {
        program: PathBuf::from(program),
        varakozas,
    }
}

#[test]
fn a_hianyzo_programot_a_rendszerindito_hianynak_latja() {
    let indito = rendszer("nincs-ilyen-levelezo-983", Duration::from_secs(5));
    assert_eq!(indito.xdg_email(&[]), XdgEredmeny::Hianyzik);
    // Windowson a MAPI hiányzik: ott mellékletet nem tudunk átadni
    assert_eq!(indito.mellekletet_tud_vinni(), !cfg!(windows));
}

#[cfg(unix)]
#[test]
fn a_rendszerindito_a_kilepesi_kodot_es_a_nyitva_maradt_programot_is_kezeli() {
    let ot_mp = Duration::from_secs(5);
    assert_eq!(
        rendszer("true", ot_mp).xdg_email(&[]),
        XdgEredmeny::Elindult
    );
    assert_eq!(
        rendszer("false", ot_mp).xdg_email(&[]),
        XdgEredmeny::NemNulla
    );
    let kezdet = std::time::Instant::now();
    let nyitva = rendszer("sleep", Duration::from_millis(100)).xdg_email(&["3".into()]);
    assert_eq!(nyitva, XdgEredmeny::Elindult);
    assert!(kezdet.elapsed() < Duration::from_secs(2), "nem várhat rá");
}

/// Egyszínű próbakép; a formátumot a kiterjesztés adja.
pub(crate) fn probakep(ut: &Path, szel: u32, mag: u32) -> Result<(), String> {
    image::RgbImage::from_pixel(szel, mag, image::Rgb([90, 140, 200]))
        .save(ut)
        .map_err(|hiba| hiba.to_string())
}

fn meret(ut: &Path) -> Result<(u32, u32), String> {
    image::image_dimensions(ut).map_err(|hiba| hiba.to_string())
}

#[test]
fn a_mellekletek_beegetve_kicsinyitve_keszulnek_az_eredeti_erintetlen() -> Result<(), String> {
    let forras = Probamappa::uj("983-forras")?;
    let gyoker = Probamappa::uj("983-gyoker")?;
    let forgatott = forras.ut().join("forgatott.jpg");
    probakep(&forgatott, 800, 600)?;
    let kicsi = forras.ut().join("kicsi.png");
    probakep(&kicsi, 100, 80)?;
    let ini = forras.ut().join(".picasa.ini");
    std::fs::write(&ini, "[forgatott.jpg]\r\nrotate=rotate(1)\r\n").map_err(|h| h.to_string())?;
    let eredeti: Vec<Vec<u8>> = [&forgatott, &kicsi, &ini]
        .iter()
        .map(|ut| std::fs::read(ut).map_err(|h| h.to_string()))
        .collect::<Result<_, _>>()?;

    let kesz = mellekletek_elokeszitese(
        vec![forgatott.clone(), kicsi.clone()],
        None,
        gyoker.ut(),
        ALAPMERET,
    )?;

    assert_eq!(kesz.hibas, 0);
    let [elso, masodik] = kesz.fajlok.as_slice() else {
        return Err(format!("két melléklet kell: {:?}", kesz.fajlok));
    };
    for ut in [elso, masodik] {
        assert!(ut.starts_with(gyoker.ut()), "ideiglenes másolat: {ut:?}");
        assert_eq!(ut.extension().and_then(|k| k.to_str()), Some("jpg"));
    }
    // a 800x600 negyedfordulata 600x800, a hosszabb él 480: 360x480
    assert_eq!(meret(elso)?, (360, 480));
    // a kisebb képet nem nagyítja
    assert_eq!(meret(masodik)?, (100, 80));
    let utana: Vec<Vec<u8>> = [&forgatott, &kicsi, &ini]
        .iter()
        .map(|ut| std::fs::read(ut).map_err(|h| h.to_string()))
        .collect::<Result<_, _>>()?;
    assert_eq!(utana, eredeti, "az eredeti fájlok és az ini változatlanok");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mappa = elso.parent().ok_or("nincs mappa")?;
        let mod_bitek = std::fs::metadata(mappa)
            .map_err(|h| h.to_string())?
            .permissions()
            .mode();
        assert_eq!(mod_bitek & 0o777, 0o700, "a másolatokat más nem olvashatja");
    }
    Ok(())
}

#[test]
fn a_hianyzo_kep_a_hibasak_kozott_van_a_tobbi_elkeszul() -> Result<(), String> {
    let forras = Probamappa::uj("983-hianyos")?;
    let gyoker = Probamappa::uj("983-hianyos-gyoker")?;
    let jo = forras.ut().join("jo.jpg");
    probakep(&jo, 64, 48)?;
    let kesz = mellekletek_elokeszitese(
        vec![jo, forras.ut().join("nincs.jpg")],
        None,
        gyoker.ut(),
        ALAPMERET,
    )?;
    assert_eq!((kesz.fajlok.len(), kesz.hibas), (1, 1));
    Ok(())
}

#[test]
fn a_reszben_elkeszult_kuldes_elmegy_es_jelzi_a_kimaradt_kepet() -> Result<(), String> {
    let forras = Probamappa::uj("983-reszben")?;
    let jo = forras.ut().join("jo.jpg");
    probakep(&jo, 64, 48)?;
    let indito = ProbaIndito::uj("983-reszben-gyoker", XdgEredmeny::Elindult)?;
    let eredmeny = elkuld(&indito, vec![jo, forras.ut().join("nincs.jpg")], None);
    assert_eq!(
        eredmeny,
        Err("1 kép nem csatolható, a többi a levélben van.".to_owned())
    );
    assert_eq!(indito.mellekletek().first().map(Vec::len), Some(1));

    let ures = ProbaIndito::uj("983-ures-gyoker", XdgEredmeny::Elindult)?;
    let eredmeny = elkuld(&ures, vec![forras.ut().join("nincs.jpg")], None);
    assert_eq!(
        eredmeny,
        Err("A mellékleteket nem sikerült előkészíteni.".to_owned())
    );
    assert!(ures.mellekletek().is_empty(), "melléklet nélkül nem indul");
    Ok(())
}

#[test]
fn a_regi_masolatmappak_torlodnek_a_frissek_es_az_idegenek_maradnak() -> Result<(), String> {
    let gyoker = Probamappa::uj("983-takaritas")?;
    let regi = gyoker.ut().join("picarust-mail-1-2-0");
    let idegen = gyoker.ut().join("mas-mappa");
    let fajl = gyoker.ut().join("picarust-mail-fajl");
    std::fs::create_dir_all(&regi).map_err(|h| h.to_string())?;
    std::fs::create_dir_all(&idegen).map_err(|h| h.to_string())?;
    std::fs::write(regi.join("a.jpg"), b"x").map_err(|h| h.to_string())?;
    std::fs::write(&fajl, b"x").map_err(|h| h.to_string())?;

    regi_masolatok_torlese(gyoker.ut(), SystemTime::now());
    assert!(regi.is_dir(), "az egy óránál frissebb marad");

    regi_masolatok_torlese(
        gyoker.ut(),
        SystemTime::now() + Duration::from_secs(2 * 3600),
    );
    assert!(!regi.exists());
    assert!(idegen.is_dir() && fajl.is_file());
    Ok(())
}
