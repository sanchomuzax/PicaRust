//! A néző nagy képének háttérben történő dekódolása.

use super::{belyegkep, kepterulet, Eredmeny, Foto, SzovegBetoltes};
use crate::belyeg_szerkesztes::Szerkesztesek;
use crate::hisztogram::nagy_hisztogram_kuldese;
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
pub(crate) fn dekodolt_forras(ut: &Path, cel: (u32, u32)) -> Result<Elonezet, String> {
    let (legalabb, cel_szel, cel_mag) = kepterulet::dekodolasi_cel(cel);
    let kep = belyegkep::dekodol_tajolva(ut, legalabb)?;
    Ok(Elonezet::uj(
        belyegkep::kicsinyit(kep, cel_szel, cel_mag),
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
        let fuggoben_volt = fuggoben_levo_szerkesztes.is_some();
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
        let forras = dekodolt_forras(&foto.ut, forras_doboz(cel, forgatas))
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
        let hisztogram = kep
            .as_ref()
            .map(crate::hisztogram::Hisztogram::szamol)
            .map(|hisztogram| hisztogram.kep());
        let hisztogram_foto = foto.clone();
        if !fuggoben_volt {
            if let Some((mappa, nev)) = foto.ut.parent().zip(foto.ut.file_name()) {
                let ini = mappa.join(".picasa.ini");
                let nev = nev.to_string_lossy();
                if let Ok(dokumentum) = pr_ini::iras::betolt_vagy_ures(&ini) {
                    let szakasz = dokumentum.section(&nev);
                    let ertek = szakasz
                        .and_then(|s| s.get("text"))
                        .map(pr_render::lanc::szoveg::SzovegErtek::ertelmez);
                    let (blokkok, hibas) = match ertek {
                        Some(pr_render::lanc::szoveg::SzovegErtek::Blokkok(b)) => (b, false),
                        Some(pr_render::lanc::szoveg::SzovegErtek::Hibas(_)) => (Vec::new(), true),
                        None => (Vec::new(), false),
                    };
                    let _ = ki.send(Eredmeny::SzovegBetoltes {
                        foto: foto.ut.clone(),
                        betoltes: SzovegBetoltes {
                            blokkok,
                            aktiv: pr_render::lanc::szoveg::aktiv_ertelmezese(
                                szakasz.and_then(|s| s.get("textactive")),
                            ),
                            hibas,
                            felirat: szakasz
                                .and_then(|s| s.get("caption"))
                                .unwrap_or_default()
                                .to_owned(),
                        },
                    });
                } else {
                    // Olvashatatlan ini: az előző kép felirata és blokkjai
                    // nem maradhatnak az új képen, az Alkalmaz tiltott.
                    let _ = ki.send(Eredmeny::SzovegBetoltes {
                        foto: foto.ut.clone(),
                        betoltes: SzovegBetoltes {
                            blokkok: Vec::new(),
                            aktiv: false,
                            hibas: true,
                            felirat: String::new(),
                        },
                    });
                }
            }
        }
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
        if let Some(kep) = hisztogram.filter(|_| elment) {
            nagy_hisztogram_kuldese(&ki, megnyitas_sorszam, hisztogram_foto, kep);
        }
    });
}
