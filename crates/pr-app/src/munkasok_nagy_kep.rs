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

/// A kép mentett szövegblokkjai és képaláírása. Olvashatatlan ini-nél üres és hibás: az Alkalmaz
/// ilyenkor tiltott.
fn szoveg_betoltes(ut: &Path) -> SzovegBetoltes {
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

/// A hisztogram forrásának leghosszabb éle, ahogy a PicasaPy élő előnézete
/// (`edit_preview_source.py`): a görbe így nem függ az ablak méretétől (#716).
const HISZTOGRAM_EL: u32 = 2560;

/// A nyitási hisztogram forrása: a kép legfeljebb 2560 képpont a hosszabb oldala,
/// így dekódolva, a mentett szerkesztéssel együtt, az ablak méretétől függetlenül.
#[cfg(test)]
fn hisztogram_forras(
    ut: &Path,
    lanc: &str,
    crop: Option<&str>,
    forgatas: u8,
) -> Result<image::RgbImage, String> {
    let elonezet = dekodolt_forras(ut, forras_doboz((HISZTOGRAM_EL, HISZTOGRAM_EL), forgatas))?;
    let (kep, _) = crate::szerkeszto_tar::megnyitott_kep(&elonezet, lanc, crop);
    Ok(kep)
}

/// A nyitási forrás doboza: legalább 2560 képpontos, nagyobb képterület esetén akkora.
fn nyitasi_doboz(cel: (u32, u32), forgatas: u8, lanc: &str, crop: Option<&str>) -> (u32, u32) {
    let nagy_doboz = (cel.0.max(HISZTOGRAM_EL), cel.1.max(HISZTOGRAM_EL));
    kepterulet::vagott_doboz(forras_doboz(nagy_doboz, forgatas), lanc, crop)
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
        // A forrás doboza legalább 2560 képpontos (#716), ahogy a PicasaPy élő
        // előnézete: a szerkesztő forrása és a görbe így nem függ az ablak
        // méretétől, a látható kép ebből kicsinyítve készül.
        let doboz = nyitasi_doboz(cel, forgatas, &lanc, crop.as_deref());
        let forras = dekodolt_forras(&foto.ut, doboz)
            .map_err(|hiba| naplo(&format!("képnyitási hiba: {hiba}")));
        let (kep, eredeti, figyelmeztetes, teljes) = match forras {
            Ok(elonezet) => {
                let (megjelenitett, figyelmeztetes) = if filters_hiba.is_none() {
                    crate::szerkeszto_tar::megnyitott_kep(&elonezet, &lanc, crop.as_deref())
                } else {
                    ((*elonezet.kep).clone(), None)
                };
                let eredeti = filters_hiba.is_none().then_some(elonezet);
                let lathato =
                    belyegkep::kicsinyit(megjelenitett.clone(), cel.0.max(1024), cel.1.max(768));
                (
                    Some(lathato.into()),
                    eredeti,
                    figyelmeztetes,
                    Some(megjelenitett),
                )
            }
            Err(()) => (None, None, None, None),
        };
        let hisztogram_foto = foto.clone();
        // a függő szerkesztés-mentés a feliratot nem érinti: az előző képé soha nem maradhat kint
        let _ = ki.send(Eredmeny::SzovegBetoltes {
            foto: foto.ut.clone(),
            betoltes: szoveg_betoltes(&foto.ut),
        });
        // A kép megjelenése nem vár a görbére (#716): előbb a Nagy eredmény megy
        // ki, a görbe számolása utána fut, a 2560-as forrás képéből.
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
        if elment {
            if let Some(teljes) = teljes {
                let forras = belyegkep::kicsinyit(teljes, HISZTOGRAM_EL, HISZTOGRAM_EL);
                let gorbe =
                    crate::hisztogram::Hisztogram::szamol(&belyegkep::Pixelek::from(forras)).kep();
                nagy_hisztogram_kuldese(&ki, megnyitas_sorszam, hisztogram_foto, gorbe);
            }
        }
    });
}

#[cfg(test)]
mod tesztek {
    use super::{hisztogram_forras, nyitasi_doboz};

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
        // Két ablakméreten is ugyanaz a nyitási doboz, ezért ugyanaz a görbe.
        assert_eq!(nyitasi_doboz((800, 600), 0, "", None), (2560, 2560));
        assert_eq!(nyitasi_doboz((1640, 1034), 0, "", None), (2560, 2560));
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
}
