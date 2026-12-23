//! A néző nagy képének háttérben történő dekódolása.

use super::{belyegkep, kepterulet, Eredmeny, Foto};
use crate::belyeg_szerkesztes::Szerkesztesek;
use crate::naplo;
use crate::szerkeszto::Elonezet;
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
pub(crate) fn dekodolt_forras(
    ut: &Path,
    cel: (u32, u32),
    crop: Option<&str>,
) -> Result<Elonezet, String> {
    // a forrás mérete a fejlécből olvasható, dekódolás nélkül; ebből a
    // vágott doboz és a dekódolási kérés pontosan számolható
    let forras = image::image_dimensions(ut).unwrap_or(cel);
    let legalabb = kepterulet::dekodolasi_legalabb(cel, forras, crop);
    let mut kep = belyegkep::dekodol_tajolva(ut, legalabb)?;
    let doboz = kepterulet::vagott_cel(cel, kep.dimensions(), crop);
    // a fejléc mérete tájolás előtti: negyedfordulatos képnél a kérés
    // kicsi lehet, ilyenkor a tájolt méretből számolt dobozzal újra kell
    let uj = doboz.0.max(doboz.1).min(u32::from(u16::MAX)) as u16;
    if uj > legalabb
        && (kep.width() < doboz.0 || kep.height() < doboz.1)
        && forras.0.max(forras.1) > kep.width().max(kep.height())
    {
        kep = belyegkep::dekodol_tajolva(ut, uj)?;
    }
    Ok(Elonezet::uj(
        belyegkep::kicsinyit(kep, doboz.0, doboz.1),
        ut,
    ))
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
        let forras = dekodolt_forras(&foto.ut, forras_doboz(cel, forgatas), crop.as_deref())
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
        // ha a program közben bezárult, nincs kinek küldeni
        let _ = ki.send(Eredmeny::Nagy {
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
        });
    });
}

#[cfg(test)]
mod tesztek {
    use super::dekodolt_forras;

    #[test]
    fn a_vagott_kep_forrasa_a_vagott_reszhez_keszul() -> Result<(), String> {
        // a megnyitás valódi útja: fájlból dekódolva a vágott rész tölti ki
        // a területet, ezért a teljes forrás nagyobb a terület méreténél
        let mappa = std::env::temp_dir().join("picarust-627-vagott");
        std::fs::create_dir_all(&mappa).map_err(|e| e.to_string())?;
        let ut = mappa.join("vagott.jpg");
        image::RgbImage::from_fn(4000, 3000, |x, y| {
            image::Rgb([(x % 251) as u8, (y % 241) as u8, ((x + y) % 239) as u8])
        })
        .save(&ut)
        .map_err(|e| e.to_string())?;
        let crop = Some("rect64(20002000e000e000)");
        let kesz = dekodolt_forras(&ut, (1640, 1034), crop)?;
        assert_eq!(kesz.kep.dimensions(), (1838, 1379));
        // vágás nélkül ugyanaz a fájl a terület dobozába illeszkedik
        let kesz = dekodolt_forras(&ut, (1640, 1034), None)?;
        assert_eq!(kesz.kep.dimensions(), (1379, 1034));
        Ok(())
    }
}
