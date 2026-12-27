//! A néző nagy képének háttérben történő dekódolása.

use super::{belyegkep, kepterulet, Eredmeny, Foto, SzovegBetoltes};
use crate::belyeg_szerkesztes::Szerkesztesek;
use crate::hisztogram::nagy_hisztogram_kuldese;
use crate::naplo;
use crate::szerkeszto::Elonezet;
use pr_render::lanc::szoveg::{aktiv_ertelmezese, SzovegErtek};
use std::path::Path;
use std::sync::mpsc::Sender;

/// A forgatás előtti kép doboza: negyedfordulatnál a képterület oldalai cserélve (#683).
pub(crate) fn forras_doboz(kepterulet: (u32, u32), forgatas: u8) -> (u32, u32) {
    if forgatas % 2 == 1 {
        (kepterulet.1, kepterulet.0)
    } else {
        kepterulet
    }
}

/// A kép a megadott fizikai képterülethez igazítva dekódolva. A megnyitás és az átméretezés
/// utáni újradekódolás (#676) közös útja, ezért ugyanakkora ablakban ugyanazt a képet adja.
pub(crate) fn dekodolt_forras(ut: &Path, cel: (u32, u32)) -> Result<Elonezet, String> {
    let (legalabb, cel_szel, cel_mag) = kepterulet::dekodolasi_cel(cel);
    let kep = belyegkep::dekodol_tajolva(ut, legalabb)?;
    Ok(Elonezet::uj(
        belyegkep::kicsinyit(kep, cel_szel, cel_mag),
        ut,
    ))
}

/// A hisztogram forrásának leghosszabb éle, ahogy a PicasaPy élő előnézete
/// (`edit_preview_source.py`): a görbe így nem függ az ablak méretétől (#716).
const HISZTOGRAM_EL: u32 = 2560;

/// A görbe forrásának doboza: `fullres` láncnál nincs korlát, ahogy a PicasaPy-ban.
pub(crate) fn gorbe_doboz(lanc: &str, crop: Option<&str>) -> (u32, u32) {
    let el = if crate::szerkeszto_tar::teljes_felbontast_ker(lanc, crop) {
        u32::MAX
    } else {
        HISZTOGRAM_EL
    };
    (el, el)
}

/// A nyitási hisztogram forrása: a kép legfeljebb 2560 képpont a hosszabb oldala (`fullres`
/// láncnál teljes), így dekódolva, a mentett szerkesztéssel együtt, az ablaktól függetlenül.
fn hisztogram_forras(
    ut: &Path,
    lanc: &str,
    crop: Option<&str>,
    forgatas: u8,
) -> Result<image::RgbImage, String> {
    let elonezet = dekodolt_forras(ut, forras_doboz(gorbe_doboz(lanc, crop), forgatas))?;
    let (kep, _) = crate::szerkeszto_tar::megnyitott_kep(&elonezet, lanc, crop);
    Ok(kep)
}

/// Az üres görbe képe: olvashatatlan forrásnál a PicasaPy is ezt adja (#716).
fn ures_gorbe() -> belyegkep::Pixelek {
    crate::hisztogram::Hisztogram::szamol(&belyegkep::Pixelek {
        szel: 0,
        mag: 0,
        rgb: Vec::new(),
    })
    .kep()
}

/// A nyitási görbe a legfeljebb 2560 képpontos (`fullres` láncnál teljes) forrásból.
/// Ini hiba, a második olvasás hibája vagy összeomlás esetén üres görbe jár, nem az
/// ablak méretéhez igazított kép görbéje, ahogy a PicasaPy sem esik vissza (#716).
fn nyitasi_gorbe(
    ut: &Path,
    lanc: &str,
    crop: Option<&str>,
    forgatas: u8,
    ep_lanc: bool,
) -> belyegkep::Pixelek {
    if !ep_lanc {
        return ures_gorbe();
    }
    let szamolas = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        hisztogram_forras(ut, lanc, crop, forgatas)
    }));
    match szamolas {
        Ok(Ok(forras)) => {
            crate::hisztogram::Hisztogram::szamol(&belyegkep::Pixelek::from(forras)).kep()
        }
        Ok(Err(hiba)) => {
            naplo(&format!("a nyitási görbe forrása nem olvasható: {hiba}"));
            ures_gorbe()
        }
        Err(_) => {
            naplo("a nyitási görbe számolása váratlanul leállt");
            ures_gorbe()
        }
    }
}

/// A kép mentett szövegblokkjai és képaláírása. Olvashatatlan ini-nél üres és hibás: az Alkalmaz
/// ilyenkor tiltott.
pub(crate) fn szoveg_betoltes(ut: &Path) -> SzovegBetoltes {
    let ures = |hibas| SzovegBetoltes {
        blokkok: Vec::new(),
        aktiv: false,
        hibas,
        felirat: String::new(),
    };
    let Some((mappa, nev)) = ut.parent().zip(ut.file_name()) else {
        return ures(false);
    };
    let Ok(dokumentum) = pr_ini::iras::betolt_vagy_ures(&mappa.join(".picasa.ini")) else {
        return ures(true);
    };
    let Some(szakasz) = dokumentum.section(&nev.to_string_lossy()) else {
        return ures(false);
    };
    let (blokkok, hibas) = match szakasz.get("text").map(SzovegErtek::ertelmez) {
        Some(SzovegErtek::Blokkok(blokkok)) => (blokkok, false),
        Some(SzovegErtek::Hibas(_)) => (Vec::new(), true),
        None => (Vec::new(), false),
    };
    SzovegBetoltes {
        blokkok,
        aktiv: aktiv_ertelmezese(szakasz.get("textactive")),
        hibas,
        felirat: szakasz.get("caption").unwrap_or_default().to_owned(),
    }
}

/// A megnyitott kép külön szálon dekódolódik, hogy ne várjon a háttérmunka mögött.
pub fn nagy_kep(
    id: usize,
    megnyitas_sorszam: u64,
    foto: Foto,
    fuggoben_levo_szerkesztes: Option<(String, Option<String>)>,
    ki: Sender<Eredmeny>,
) {
    // a dekódolás a képterület fizikai méretéhez igazodik (#627), hogy a felület ne nyújtson
    // fel kisebb képet; a méretet még a hívó szálán olvassuk ki
    let cel = kepterulet::utolso();
    std::thread::spawn(move || {
        let betoltes = if let Some(szerkesztes) = fuggoben_levo_szerkesztes {
            Ok(Some(szerkesztes))
        } else {
            foto.ut
                .parent()
                .zip(foto.ut.file_name())
                .map(|(mappa, nev)| {
                    let ini = mappa.join(".picasa.ini");
                    let nev = nev.to_string_lossy();
                    let lanc = crate::szerkeszto::filters_olvasasa(&ini, &nev)?;
                    let crop = crate::szerkeszto::crop_olvasasa(&ini, &nev)?;
                    Ok::<_, std::io::Error>((lanc, crop))
                })
                .transpose()
        };
        let (lanc, crop, filters_hiba) = match betoltes {
            Ok(Some((lanc, crop))) => (lanc, crop, None),
            Ok(None) => (String::new(), None, None),
            Err(hiba) => {
                naplo(&format!("szerkesztési lánc olvasási hiba: {hiba}"));
                (String::new(), None, Some(hiba.to_string()))
            }
        };
        let forgatas = Szerkesztesek::uj().olvas(&foto.ut).forgatas();
        let doboz = kepterulet::vagott_doboz(forras_doboz(cel, forgatas), &lanc, crop.as_deref());
        let forras = dekodolt_forras(&foto.ut, doboz)
            .map_err(|hiba| naplo(&format!("képnyitási hiba: {hiba}")));
        let (kep, eredeti, figyelmeztetes) = match forras {
            Ok(elonezet) => {
                let (megjelenitett, figyelmeztetes) = if filters_hiba.is_none() {
                    crate::szerkeszto_tar::megnyitott_kep(&elonezet, &lanc, crop.as_deref())
                } else {
                    ((*elonezet.kep).clone(), None)
                };
                let eredeti = filters_hiba.is_none().then_some(elonezet);
                (Some(megjelenitett.into()), eredeti, figyelmeztetes)
            }
            Err(()) => (None, None, None),
        };
        let gorbehez = kep
            .is_some()
            .then(|| (foto.clone(), lanc.clone(), crop.clone()));
        let ep_lanc = filters_hiba.is_none();
        // a függő szerkesztés-mentés a feliratot nem érinti: az előző képé soha nem maradhat kint
        let _ = ki.send(Eredmeny::SzovegBetoltes {
            foto: foto.ut.clone(),
            betoltes: szoveg_betoltes(&foto.ut),
        });
        // ha a program közben bezárult, nincs kinek küldeni
        let elment = ki
            .send(Eredmeny::Nagy {
                id,
                megnyitas_sorszam,
                foto,
                kep,
                lanc,
                crop,
                filters_hiba,
                forgatas,
                figyelmeztetes,
                eredeti,
            })
            .is_ok();
        // A görbe a legfeljebb 2560 képpontos előnézetből készül (#716), nem a képterülethez
        // igazított képből, és csak a kép után: a látvány nem vár rá. Hibánál üres görbe megy.
        if let Some((foto, lanc, crop)) = gorbehez.filter(|_| elment) {
            let kep = nyitasi_gorbe(&foto.ut, &lanc, crop.as_deref(), forgatas, ep_lanc);
            nagy_hisztogram_kuldese(&ki, megnyitas_sorszam, foto, kep);
        }
    });
}

#[cfg(test)]
mod tesztek {
    use super::{hisztogram_forras, nagy_kep, nyitasi_gorbe, ures_gorbe};

    /// `fullres` láncnál a nyitási görbe forrása sincs 2560 képpontra kicsinyítve.
    #[test]
    fn fullres_lancnal_a_nyitasi_gorbe_forrasa_teljes_716() -> Result<(), String> {
        let ut = crate::kepernyokep::picasapy_referencia_fajl(
            "picasapy-hisztogram-nagy/fullres-minta.png",
        )?;
        let forras = hisztogram_forras(&ut, "unsharp2=1,0.000000;", None, 0)?;
        assert_eq!(forras.dimensions(), (4000, 100));
        assert_eq!(
            hisztogram_forras(&ut, "", None, 0)?.dimensions(),
            (2560, 64)
        );
        Ok(())
    }

    /// Nagy fotón a görbe forrása legfeljebb 2560 képpontos hosszabb oldalú (#716),
    /// az ablak méretétől függetlenül: a forrás nem a képterülethez igazodik.
    #[test]
    fn a_hisztogram_forrasa_legfeljebb_2560_keppontos() -> Result<(), String> {
        let mappa =
            std::env::temp_dir().join(format!("picarust-716-hisztogram-{}", std::process::id()));
        std::fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
        let ut = mappa.join("nagy.png");
        let kep = image::RgbImage::from_fn(4000, 3000, |x, _y| {
            if x < 80 {
                image::Rgb([255, 255, 255])
            } else {
                image::Rgb([40, 80, 120])
            }
        });
        kep.save(&ut).map_err(|hiba| hiba.to_string())?;
        let forras = hisztogram_forras(&ut, "", None, 0)?;
        assert_eq!(forras.dimensions(), (2560, 1920));
        let gorbe = crate::hisztogram::Hisztogram::szamol(&forras.into());
        // A fehér foltok aránya a 2560-as forráson is megmarad: a 255-ös bin
        // magassága a PicasaPy mért értékéhez közeli, nem az ablakhoz igazított képé.
        assert!(
            gorbe.voros[255] > 0.0,
            "a fehér bin üres: {:?}",
            gorbe.voros[255]
        );
        let _ = std::fs::remove_dir_all(&mappa);
        Ok(())
    }

    /// Ini hiba esetén a nyitási görbe üres, nem az ablak méretéhez igazított képé, és a
    /// második olvasás hibájánál is üres görbe jár (#716).
    #[test]
    fn ini_hibanal_a_nyitasi_gorbe_ures_716() -> Result<(), String> {
        let mappa =
            std::env::temp_dir().join(format!("picarust-716-ini-hiba-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&mappa);
        std::fs::create_dir_all(mappa.join(".picasa.ini")).map_err(|h| h.to_string())?;
        let ut = mappa.join("kep.png");
        image::RgbImage::from_pixel(64, 48, image::Rgb([200, 100, 50]))
            .save(&ut)
            .map_err(|h| h.to_string())?;
        let meret = std::fs::metadata(&ut).map_err(|h| h.to_string())?.len();
        let foto = crate::munkasok::Foto {
            ut: ut.clone(),
            meret,
            mtime_ns: 1,
        };
        let (ki, be) = std::sync::mpsc::channel();
        nagy_kep(0, 1, foto, None, ki);
        let mut gorbe = None;
        for _ in 0..3 {
            match be.recv_timeout(std::time::Duration::from_secs(30)) {
                Ok(super::Eredmeny::NagyHisztogram { kep, .. }) => gorbe = Some(kep),
                Ok(_) => {}
                Err(h) => return Err(format!("nem érkezett eredmény: {h}")),
            }
        }
        assert_eq!(
            gorbe.ok_or("nem érkezett nyitási görbe")?.rgb,
            ures_gorbe().rgb,
            "ini hiba esetén a görbe nem üres"
        );
        // a második olvasás hibája és a hibás lánc is üres görbét ad
        let hianyzo = mappa.join("hianyzo.png");
        assert_eq!(
            nyitasi_gorbe(&hianyzo, "", None, 0, true).rgb,
            ures_gorbe().rgb
        );
        assert_eq!(nyitasi_gorbe(&ut, "", None, 0, false).rgb, ures_gorbe().rgb);
        let _ = std::fs::remove_dir_all(&mappa);
        Ok(())
    }
}
