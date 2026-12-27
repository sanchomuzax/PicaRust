//! A #955 A/A memóriás felének három hibája: a saját kép újratöltése, az eltűnt fájl és a
//! sikertelen kiírás.

use super::*;
use crate::felulet_generalt::{FigyelmeztetoAllapot, MenuAllapot};
use crate::tipusok::Mappa;

const AA_BAL: Pont = (532.0, 398.0);
const ELVET: Pont = (553.0, 389.0);

fn nezett_nev(proba: &Proba) -> String {
    let allapot = proba.kezelo.allapot.borrow();
    allapot
        .nezett
        .and_then(|id| allapot.fotok.get(id))
        .and_then(|foto| foto.ut.file_name())
        .map(|nev| nev.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn hibasav(proba: &Proba) -> String {
    let sav = proba.app.global::<crate::HibasavAllapot>();
    sav.get_szoveg().to_string()
}

fn nehany_utem(pad: &mut Pad) -> Result<(), String> {
    for _ in 0..10 {
        pad.proba.varj("egy ütem", |_| true)?;
    }
    Ok(())
}

fn van_vagas(sorok: &[String]) -> bool {
    sorok.iter().any(|sor| sor.starts_with("crop="))
}

fn nincs_vagas(sorok: &[String]) -> bool {
    !van_vagas(sorok)
}

#[test]
fn ugyanannak_a_kepnek_a_visszavonasa_nem_irodik_felul_a_memorias_fellel_955() -> Result<(), String>
{
    Keptar::uj("955f-visszavonas")?.futtat(|mut pad| {
        let gyorstar = pad.album.parent().and_then(Path::parent);
        let gyorstar = gyorstar.ok_or("nincs gyorstár mappa")?.join("gyorstar");
        let _orzo = crate::felulet::csoportos_szerkesztes_felulet::bekot_kezelo(
            &pad.proba.app,
            &pad.proba.kezelo,
            &gyorstar,
        );
        // a rácsból futtatott köteg ad visszavonható lépést
        pad.billentyu(Key::Escape);
        pad.proba
            .app
            .global::<MenuAllapot>()
            .invoke_csoportos_kerve("menuBatchSepia".into());
        let szepia = pad.varj_mentesre("kep-0.jpg", |sorok| !sorok.is_empty())?;
        nehany_utem(&mut pad)?;
        let cella = crate::elrendezes::cella_kiosztott_szelesseg(722.0, 144.0);
        let _ = pad.proba.rajzol();
        pad.proba.dupla_kattint(272.0 + cella / 2.0, 306.0);
        pad.varj_allasra(0, false, 0)?;

        // a bal felet szerkeszti, majd a jobbra vált
        pad.kattint(AA);
        pad.varj_allasra(2, false, 0)?;
        pad.vag(0.1, 0.6)?;
        pad.varj_mentesre("kep-0.jpg", van_vagas)?;
        pad.kattint(JOBB_KEP);
        pad.varj_allasra(2, true, 0)?;
        pad.varj_mentesre("kep-0.jpg", |sorok| sorok == szepia.as_slice())?;

        pad.proba
            .app
            .global::<MenuAllapot>()
            .invoke_csoportos_kerve("menuEditUndoBatchEdit".into());
        pad.proba.varj("a visszavont kép újratöltése", |proba| {
            proba.kezelo.szerkeszto.borrow().lanc().is_empty()
                && proba.app.get_szerkeszto_allapot().szerkesztheto
        })?;
        nehany_utem(&mut pad)?;
        assert_eq!(pad.ketkep().get_kerdes(), 0, "az újratöltés nem kérdez");
        assert_eq!(pad.ketkep().get_nezet(), 2);
        assert_eq!(
            pad.mentett("kep-0.jpg"),
            Vec::<String>::new(),
            "a lemezen a visszavonás eredménye áll"
        );
        Ok(())
    })
}

#[test]
fn eltunt_fajlnal_egyetlen_hibauzenet_es_uj_munkamenet_955() -> Result<(), String> {
    Keptar::uj("955f-eltunt")?.futtat(|mut pad| {
        let masodik = pad.mentett("kep-1.jpg");
        pad.kattint(AA);
        pad.varj_allasra(2, false, 0)?;
        pad.vag(0.1, 0.6)?;
        pad.varj_mentesre("kep-0.jpg", van_vagas)?;
        pad.kattint(JOBB_KEP);
        pad.varj_allasra(2, true, 0)?;
        pad.varj_mentesre("kep-0.jpg", nincs_vagas)?;

        // a nézett kép fájlja közben eltűnik
        let eltunt = pad.album.join("kep-0.jpg");
        std::fs::remove_file(&eltunt).map_err(|hiba| hiba.to_string())?;
        let fotok = (1..5)
            .map(|sorszam| {
                let ut = pad.album.join(format!("kep-{sorszam}.jpg"));
                let adat = std::fs::metadata(&ut).map_err(|hiba| hiba.to_string())?;
                Ok(Foto {
                    ut,
                    meret: adat.len(),
                    mtime_ns: 0,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        let mappa = Mappa {
            ut: pad.album.clone(),
            nev: "album".to_owned(),
            fotok,
        };
        let valtozasok = pr_scan::Valtozasok {
            megszunt_kepek: vec![eltunt],
            ..Default::default()
        };
        pad.proba
            .kezelo
            .valtozasok_erkeztek(&pad.proba.app, valtozasok, vec![mappa]);
        pad.proba.varj("a következő kép", |proba| {
            nezett_nev(proba) == "kep-1.jpg" && proba.app.get_szerkeszto_allapot().szerkesztheto
        })?;
        pad.proba.varj("a kiírás hibaüzenete", |proba| {
            !hibasav(proba).is_empty()
        })?;
        pad.proba
            .app
            .global::<crate::HibasavAllapot>()
            .set_szoveg(Default::default());
        nehany_utem(&mut pad)?;
        assert_eq!(hibasav(&pad.proba), "", "az üzenet nem ismétlődik");

        // az új kép saját munkamenetet kapott: a váltás nem hozza a régi memóriás felét
        assert_eq!(pad.ketkep().get_nezet(), 2);
        pad.kattint(BAL_KEP);
        pad.varj_allasra(2, false, 0)?;
        nehany_utem(&mut pad)?;
        assert_eq!(pad.mentett("kep-1.jpg"), masodik);
        pad.vag(0.2, 0.7)?;
        let bal = pad.varj_mentesre("kep-1.jpg", van_vagas)?;
        pad.kattint(JOBB_KEP);
        pad.varj_allasra(2, true, 0)?;
        pad.varj_mentesre("kep-1.jpg", |sorok| sorok == masodik.as_slice())?;
        pad.kattint(EGY);
        pad.varj_allasra(0, true, 0)?;
        pad.varj_mentesre("kep-1.jpg", |sorok| sorok == bal.as_slice())?;
        Ok(())
    })
}

/// Valódi írási hiba: a `.picasa.ini.bak` helyén mappa áll, a biztonsági mentés nem megy. (Az
/// írásvédett ini-t az átnevezéses írás Linuxon felülírná, a gyökér jogait pedig nem kötné.)
fn iras_tiltasa(album: &Path) -> Result<std::path::PathBuf, String> {
    let mentes = album.join(".picasa.ini.bak");
    if mentes.is_file() {
        std::fs::remove_file(&mentes).map_err(|hiba| hiba.to_string())?;
    }
    std::fs::create_dir(&mentes).map_err(|hiba| hiba.to_string())?;
    Ok(mentes)
}

/// Megvárja a mentési hiba ablakát, majd bezárja.
fn varj_hibaablakot(pad: &mut Pad) -> Result<(), String> {
    pad.proba.varj("a mentési hiba ablaka", |proba| {
        proba.app.global::<FigyelmeztetoAllapot>().get_ablak() != 0
    })?;
    nehany_utem(pad)?;
    pad.proba.app.global::<FigyelmeztetoAllapot>().set_ablak(0);
    Ok(())
}

#[test]
fn irasi_hibanal_a_valasztott_memorias_fel_megmarad_955() -> Result<(), String> {
    Keptar::uj("955f-irasi-hiba")?.futtat(|mut pad| {
        let (bal, jobb) = pad.aa_utkozes()?;
        let mentes = iras_tiltasa(&pad.album)?;
        pad.kattint(EGY);
        assert_eq!(pad.ketkep().get_kerdes(), 3);
        pad.kattint(AA_BAL);
        varj_hibaablakot(&mut pad)?;
        assert_eq!(pad.ketkep().get_nezet(), 2, "hibánál A/A-ban marad");
        assert_eq!(pad.mentett("kep-0.jpg"), jobb);

        std::fs::remove_dir(&mentes).map_err(|hiba| hiba.to_string())?;
        pad.kattint(EGY);
        assert_eq!(pad.ketkep().get_kerdes(), 3, "a memóriás fél megmaradt");
        pad.kattint(AA_BAL);
        pad.varj_allasra(0, true, 0)?;
        pad.varj_mentesre("kep-0.jpg", |sorok| sorok == bal.as_slice())?;
        Ok(())
    })
}

#[test]
fn irasi_hibanal_a_kerdes_nelkul_megtartott_memorias_fel_is_megmarad_955() -> Result<(), String> {
    Keptar::uj("955f-irasi-hiba-csendes")?.futtat(|mut pad| {
        pad.kattint(AA);
        pad.varj_allasra(2, false, 0)?;
        pad.vag(0.1, 0.6)?;
        let bal = pad.varj_mentesre("kep-0.jpg", van_vagas)?;
        pad.kattint(JOBB_KEP);
        pad.varj_allasra(2, true, 0)?;
        pad.varj_mentesre("kep-0.jpg", nincs_vagas)?;

        // csak a memóriás (bal) fél módosult: kérdés nélkül ő marad meg
        let mentes = iras_tiltasa(&pad.album)?;
        pad.kattint(EGY);
        assert_eq!(pad.ketkep().get_kerdes(), 0);
        varj_hibaablakot(&mut pad)?;
        assert_eq!(pad.ketkep().get_nezet(), 2, "hibánál A/A-ban marad");

        std::fs::remove_dir(&mentes).map_err(|hiba| hiba.to_string())?;
        pad.kattint(EGY);
        pad.varj_allasra(0, true, 0)?;
        pad.varj_mentesre("kep-0.jpg", |sorok| sorok == bal.as_slice())?;
        Ok(())
    })
}

#[test]
fn a_nyitott_eszkoz_kerdese_megelozi_a_memorias_fel_kiirasat_955() -> Result<(), String> {
    Keptar::uj("955f-eszkoz-elobb")?.futtat(|mut pad| {
        pad.kattint(AA);
        pad.varj_allasra(2, false, 0)?;
        pad.vag(0.1, 0.6)?;
        let bal = pad.varj_mentesre("kep-0.jpg", van_vagas)?;
        pad.kattint(JOBB_KEP);
        pad.varj_allasra(2, true, 0)?;
        pad.varj_mentesre("kep-0.jpg", nincs_vagas)?;

        // csak a memóriás bal fél módosult, a jobbon egy nem alkalmazott retusálás áll
        pad.proba
            .app
            .invoke_szerkeszto_esemeny("retouch".into(), 0.0);
        let _ = pad.proba.rajzol();
        pad.kattint(JOBB_KEP);
        assert!(pad.proba.app.get_szerkeszto_allapot().retouch_cel_van);
        pad.kattint(EGY);
        assert_eq!(pad.ketkep().get_kerdes(), 1, "előbb az eszközről kérdez");
        nehany_utem(&mut pad)?;
        assert_eq!(pad.ketkep().get_nezet(), 2);
        assert!(pad.proba.app.get_szerkeszto_allapot().retouch_cel_van);
        assert!(nincs_vagas(&pad.mentett("kep-0.jpg")), "még nem írt");

        // az Elvetés zárja az eszközt, utána a memóriás fél kiíródik, és a nézet vált
        pad.kattint(ELVET);
        pad.varj_allasra(0, true, 0)?;
        pad.varj_mentesre("kep-0.jpg", |sorok| sorok == bal.as_slice())?;
        assert_eq!(pad.eszkoz(), "");
        Ok(())
    })
}
