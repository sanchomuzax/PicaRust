use super::*;
use crate::felulet::racs_tesztek::Proba;
use crate::megnyitas_ezzel_felulet::probamappa::Probamappa;
use crate::munkasok::{Foto, Mappa, INDEX_FAJL};
use std::time::Instant;
fn lep(proba: &mut Proba) {
    proba.menut_rajzol();
    proba.kezelo.utem(&proba.app);
    proba.menut_rajzol();
}
fn bal(proba: &mut Proba, pont: (f32, f32)) {
    proba.kattint(pont.0, pont.1, &[]);
    lep(proba);
}
struct Kornyezet {
    proba: Proba,
    _tar: Probamappa,
    gyorstar: PathBuf,
    iro: Rc<BeallitasIro>,
    elso_kulcs: String,
    masodik_kulcs: String,
}
impl Kornyezet {
    fn uj(kezdeti: &str) -> Result<Self, String> {
        Self::uj_figyelt(kezdeti, false)
    }
    fn uj_figyelt(kezdeti: &str, gyoker_maga: bool) -> Result<Self, String> {
        let tar = Probamappa::uj("996-kepernyovedo")?;
        let gyorstar = tar.ut().join("adat");
        std::fs::create_dir_all(&gyorstar).map_err(|hiba| hiba.to_string())?;
        std::fs::write(gyorstar.join(beallitas_tar::BEALLITAS_FAJL), kezdeti)
            .map_err(|hiba| hiba.to_string())?;
        // két elérhető mappa a figyelt gyökér alatt, egy offline az indexben
        let gyoker = tar.ut().join("kepek");
        let mut mappak = Vec::new();
        for nev in ["egy", "ketto"] {
            let ut = gyoker.join(nev);
            std::fs::create_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
            mappak.push(Mappa {
                fotok: vec![Foto {
                    ut: ut.join("a.jpg"),
                    meret: 1,
                    mtime_ns: 0,
                }],
                ut,
                nev: nev.to_owned(),
            });
        }
        let elso_kulcs = format!("folder:{}", mappak[0].ut.to_string_lossy());
        let masodik_kulcs = format!("folder:{}", mappak[1].ut.to_string_lossy());
        mappak.push(Mappa {
            fotok: vec![Foto {
                ut: tar.ut().join("offline/a.jpg"),
                meret: 1,
                mtime_ns: 0,
            }],
            ut: tar.ut().join("offline"),
            nev: "offline".to_owned(),
        });
        let mut index =
            pr_index::Index::megnyit(&gyorstar.join(INDEX_FAJL)).map_err(|h| h.to_string())?;
        index.frissit(&mappak).map_err(|hiba| hiba.to_string())?;
        drop(index);
        let figyelt = if gyoker_maga {
            gyoker.join("egy")
        } else {
            gyoker
        };
        std::fs::write(
            gyorstar.join("watchedfolders.txt"),
            pr_scan::watched::write_watched_folders(&[figyelt.to_string_lossy().into_owned()]),
        )
        .map_err(|hiba| hiba.to_string())?;
        let proba = Proba::uj(680)?;
        let iro = Rc::new(BeallitasIro::indit(gyorstar.clone()));
        bekot(
            &proba.app,
            tar.ut().join("kepek"),
            Some(gyorstar.clone()),
            Some(Rc::clone(&iro)),
        );
        frissites(&proba.app);
        let mut kornyezet = Self {
            proba,
            _tar: tar,
            gyorstar,
            iro,
            elso_kulcs,
            masodik_kulcs,
        };
        let hatarido = Instant::now() + Duration::from_secs(20);
        while tarolt().is_none()
            || kornyezet
                .proba
                .app
                .global::<KepernyovedoAllapot>()
                .get_betoltes()
        {
            if Instant::now() > hatarido {
                return Err("nem töltődtek be a tárolt értékek".to_owned());
            }
            std::thread::sleep(Duration::from_millis(10));
            lep(&mut kornyezet.proba);
        }
        Ok(kornyezet)
    }
    fn ertek(&self, kulcs: &str) -> Option<String> {
        self.iro.varj_hataridovel(Duration::from_secs(5));
        beallitas_tar::ertek(&self.gyorstar, kulcs)
    }
    fn harom_mappa(&self) -> Result<(), String> {
        let gyoker = self._tar.ut().join("kepek");
        let mut mappak = Vec::new();
        for nev in ["egy", "ketto", "harom"] {
            let ut = gyoker.join(nev);
            std::fs::create_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
            let foto = Foto {
                ut: ut.join("a.jpg"),
                meret: 1,
                mtime_ns: 0,
            };
            mappak.push(Mappa {
                fotok: vec![foto],
                ut,
                nev: nev.to_owned(),
            });
        }
        let mut index =
            pr_index::Index::megnyit(&self.gyorstar.join(INDEX_FAJL)).map_err(|h| h.to_string())?;
        index.frissit(&mappak).map_err(|hiba| hiba.to_string())?;
        Ok(())
    }
    fn nyit(&mut self) -> Result<(), String> {
        self.proba
            .menupont_kattintas("menuTools", "menuToolsScreensaver")?;
        lep(&mut self.proba);
        Ok(())
    }
}
#[test]
fn a_lista_kodolasa_oda_vissza_ugyanaz() {
    let elemek = vec![
        "folder:/kepek;nyar% ".to_owned(),
        KIJELOLT_FORRAS.to_owned(),
    ];
    assert_eq!(lista_dekodol(lista_kodol(&elemek).trim_end()), elemek);
    let tarolt = taroltbol(|_| None);
    assert_eq!(tarolt.hatas, "dissolve");
    assert_eq!(tarolt.masodperc, 3);
    assert!(tarolt.felirat);
    assert_eq!(tarolt.tetlen, 10);
    assert!(tarolt.forrasok.is_none());
    let hibas = taroltbol(|k| match k {
        KULCS_HATAS => Some("rossz".into()),
        KULCS_MASODPERC => Some("31".into()),
        _ => None,
    });
    assert_eq!((hibas.hatas.as_str(), hibas.masodperc), ("dissolve", 3));
}
#[test]
fn az_ablak_az_eszkozok_menubol_nyilik_es_minden_valtozas_mentodik() -> Result<(), String> {
    let kezdeti = "screensaver/effect=dissolveblack\nscreensaver/seconds=5\n\
        screensaver/showCaptions=false\nscreensaver/idleMinutes=15\n";
    let mut k = Kornyezet::uj(kezdeti)?;
    k.nyit()?;
    let allapot = k.proba.app.global::<KepernyovedoAllapot>();
    assert!(allapot.get_nyitva(), "az ablak nem nyílt meg");
    assert_eq!(allapot.get_hatas_index(), 2);
    assert_eq!(allapot.get_masodperc(), 5);
    assert!(!allapot.get_felirat());
    assert_eq!(allapot.get_tetlen_perc(), 15);
    let forrasok: Vec<_> = allapot.get_forrasok().iter().collect();
    assert_eq!(forrasok.len(), 2, "az offline mappa kimarad: {forrasok:?}");
    assert!(
        forrasok.iter().all(|sor| sor.kivalasztva),
        "mentett választás nélkül a figyelt gyökér mappái jelöltek"
    );
    assert!(forrasok
        .iter()
        .any(|sor| sor.kulcs.as_str() == k.elso_kulcs));
    // két forrással a lista 64 képpont magas, a többi sor feljebb kerül
    bal(&mut k.proba, (284.0, 241.0));
    bal(&mut k.proba, (480.0, 312.0));
    bal(&mut k.proba, (480.0, 336.0));
    bal(&mut k.proba, (467.0, 346.0));
    bal(&mut k.proba, (270.0, 379.0));
    assert_eq!(k.ertek(KULCS_HATAS).as_deref(), Some("cut"));
    assert_eq!(k.ertek(KULCS_MASODPERC).as_deref(), Some("10"));
    assert_eq!(k.ertek(KULCS_FELIRAT).as_deref(), Some("true"));
    let mentett = k
        .ertek(KULCS_FORRASOK)
        .ok_or("a forráskulcs nem mentődött")?;
    let mentett = lista_dekodol(&mentett);
    assert!(
        !mentett.contains(&k.masodik_kulcs),
        "a levett forrás mentődött: {mentett:?}"
    );
    assert_eq!(
        mentett,
        vec![k.elso_kulcs.clone()],
        "a másik forrás bent marad"
    );
    assert_eq!(
        k.proba
            .app
            .global::<KepernyovedoAllapot>()
            .get_hatas_index(),
        0,
        "a választott hatás azonnal látszik"
    );
    bal(&mut k.proba, (612.0, 488.0));
    assert!(
        !k.proba.app.global::<KepernyovedoAllapot>().get_nyitva(),
        "az OK nem zárta be az ablakot"
    );
    // újranyitáskor a mentett értékek és a levett jelölés látszik
    k.nyit()?;
    let allapot = k.proba.app.global::<KepernyovedoAllapot>();
    assert_eq!(allapot.get_hatas_index(), 0);
    assert_eq!(allapot.get_masodperc(), 10);
    assert!(allapot.get_felirat());
    let forrasok: Vec<_> = allapot.get_forrasok().iter().collect();
    let jelolt = |kulcs: &str| {
        forrasok
            .iter()
            .find(|sor| sor.kulcs.as_str() == kulcs)
            .is_some_and(|sor| sor.kivalasztva)
    };
    assert!(!jelolt(&k.masodik_kulcs), "a levett forrás újra bejelölt");
    assert!(jelolt(&k.elso_kulcs));
    // visszajelölés valódi kattintással, a mentett kulcsba is bekerül
    bal(&mut k.proba, (284.0, 241.0));
    let mentett = lista_dekodol(&k.ertek(KULCS_FORRASOK).unwrap_or_default());
    assert_eq!(
        mentett.len(),
        2,
        "a visszajelölt forrás nem mentődött: {mentett:?}"
    );
    Ok(())
}

#[test]
fn csak_felhasznaloi_album_es_a_tarolt_kijelolt_kepek_kerulnek_a_forrasok_koze(
) -> Result<(), String> {
    let kezdeti = "screensaver/sources=photos:selected\n            screensaver/photoPaths=/kepek/a.jpg;/kepek/b.jpg\n";
    let mut k = Kornyezet::uj(kezdeti)?;
    let album = |token: &str, kulonleges: bool| crate::AlbumElem {
        token: token.into(),
        nev: token.into(),
        db: 3,
        kulonleges,
        mutat_darab: true,
    };
    k.proba.app.set_albumok(ModelRc::new(VecModel::from(vec![
        album("alb1", false),
        album("]star", true),
        album("]updated", true),
    ])));
    k.nyit()?;
    let forrasok: Vec<_> = k
        .proba
        .app
        .global::<KepernyovedoAllapot>()
        .get_forrasok()
        .iter()
        .collect();
    let kulcsok: Vec<_> = forrasok.iter().map(|sor| sor.kulcs.to_string()).collect();
    assert!(
        kulcsok.iter().any(|kulcs| kulcs == "album:alb1"),
        "{kulcsok:?}"
    );
    assert!(
        !kulcsok.iter().any(|kulcs| kulcs.contains("]star")),
        "{kulcsok:?}"
    );
    assert!(
        !kulcsok.iter().any(|kulcs| kulcs.contains("]updated")),
        "{kulcsok:?}"
    );
    let kijelolt = forrasok
        .iter()
        .find(|sor| sor.kulcs.as_str() == KIJELOLT_FORRAS);
    let kijelolt = kijelolt.ok_or("a Kijelölt képek sor hiányzik")?;
    assert!(
        kijelolt.kivalasztva && kijelolt.db == 2,
        "a tárolt érték nem látszik"
    );
    // nyitott hatás lista esetén az Esc és a kívülre kattintás csak a listát zárja
    bal(&mut k.proba, (480.0, 328.0));
    assert!(k
        .proba
        .app
        .global::<KepernyovedoAllapot>()
        .get_hatas_lista());
    k.proba.billentyu(slint::platform::Key::Escape);
    lep(&mut k.proba);
    assert!(
        k.proba.app.global::<KepernyovedoAllapot>().get_nyitva()
            && !k
                .proba
                .app
                .global::<KepernyovedoAllapot>()
                .get_hatas_lista()
    );
    bal(&mut k.proba, (480.0, 328.0));
    bal(&mut k.proba, (60.0, 60.0));
    assert!(
        k.proba.app.global::<KepernyovedoAllapot>().get_nyitva()
            && !k
                .proba
                .app
                .global::<KepernyovedoAllapot>()
                .get_hatas_lista()
    );
    // az Esc bezárja az ablakot, a Mégse ugyanígy
    k.proba.billentyu(slint::platform::Key::Escape);
    lep(&mut k.proba);
    assert!(
        !k.proba.app.global::<KepernyovedoAllapot>().get_nyitva(),
        "az Esc nem zárta be az ablakot"
    );
    k.nyit()?;
    bal(&mut k.proba, (700.0, 504.0));
    assert!(
        !k.proba.app.global::<KepernyovedoAllapot>().get_nyitva(),
        "a Mégse nem zárta be az ablakot"
    );
    // újranyitáskor a forráslista újraolvasódik: az új mappa megjelenik
    k.harom_mappa()?;
    k.nyit()?;
    let hatarido = Instant::now() + Duration::from_secs(20);
    while k
        .proba
        .app
        .global::<KepernyovedoAllapot>()
        .get_forrasok()
        .iter()
        .count()
        < 5
    {
        if Instant::now() > hatarido {
            return Err("az új mappa nem jelent meg újranyitáskor".to_owned());
        }
        std::thread::sleep(Duration::from_millis(10));
        lep(&mut k.proba);
    }
    Ok(())
}
#[test]
fn alapbol_csak_a_figyelt_gyokermappa_jelolt_ha_szerepel_a_listaban() -> Result<(), String> {
    let mut k = Kornyezet::uj_figyelt("", true)?;
    k.nyit()?;
    let allapot = k.proba.app.global::<KepernyovedoAllapot>();
    let forrasok: Vec<_> = allapot.get_forrasok().iter().collect();
    let jelolt = |kulcs: &str| {
        forrasok
            .iter()
            .find(|sor| sor.kulcs.as_str() == kulcs)
            .is_some_and(|sor| sor.kivalasztva)
    };
    assert!(jelolt(&k.elso_kulcs), "a figyelt gyökérmappa jelölt");
    assert!(
        !jelolt(&k.masodik_kulcs),
        "a gyökér alatti másik mappa nem jelölt"
    );
    Ok(())
}
