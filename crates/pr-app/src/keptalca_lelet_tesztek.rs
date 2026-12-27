//! A képtálca (#967) átnézésének próbái: a levett kép nem tér vissza, az ürítés kérdése a
//! billentyűzetre is modális, a Ctrl+H megtart, a húzás albumba és mappába csak a tálcán
//! kijelölt, a rácsban is meglévő képet viszi.

use super::*;
use crate::felulet::racs_felulet::FeluletiEsemeny;
use crate::keptalca::felulet::TalcaEsemeny;

fn talca_allapot(proba: &Proba) -> KeptalcaAllapot<'_> {
    proba.app.global::<KeptalcaAllapot>()
}

/// Ctrl+betű a főablaknak.
fn ctrl(proba: &mut Proba, betu: &str) {
    let ablak = proba.app.window();
    for text in [Key::Control.into(), slint::SharedString::from(betu)] {
        ablak.dispatch_event(WindowEvent::KeyPressed { text });
    }
    for text in [slint::SharedString::from(betu), Key::Control.into()] {
        ablak.dispatch_event(WindowEvent::KeyReleased { text });
    }
    lep(proba);
}

fn album_sorszama(proba: &Proba, token: &str) -> Option<usize> {
    let albumok = proba.app.get_albumok();
    let hely = albumok.iter().position(|elem| elem.token == token);
    hely
}

/// Az album sorának közepe a hasábon; az új album sora a háttérolvasás után jelenik meg.
fn albumsor(proba: &mut Proba, token: &str) -> Result<(f32, f32), String> {
    // a közös próbakörnyezet az albumok modelljét nem adja oda az ablaknak, a program igen
    proba.kezelo.oldalsav_kezelo.borrow().kot_app(&proba.app);
    var(proba, "az album sora a hasábon", |proba| {
        album_sorszama(proba, token).is_some()
    })?;
    let sor = album_sorszama(proba, token).ok_or("nincs albumsor")?;
    proba.menut_rajzol();
    let teteje = proba.app.global::<MenuAllapot>().get_magassag() + 35.0 + 22.0;
    Ok((60.0, teteje + 11.0 + 22.0 * sor as f32))
}

fn album_tagjai(proba: &Proba, token: &str) -> usize {
    let oldalsav = proba.kezelo.oldalsav_kezelo.borrow();
    let albumok = oldalsav.albumok.albumlista.albumok();
    albumok
        .iter()
        .find(|sor| sor.token() == token)
        .map_or(0, |sor| sor.tagok().len())
}

#[test]
fn a_kiuritett_es_a_levett_kep_a_konyvtar_valtozasakor_nem_ter_vissza() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    proba.kep_kattintas(0, &[])?;
    proba.kep_kattintas(1, &[Key::Control])?;
    bal(&mut proba, ELSO_BELYEG);
    jobb(&mut proba, URES_SAV);
    tetelre(&mut proba, "trayMenuRemoveSelection")?;
    proba.kezelo.kijeloles_kozzetetele(&proba.app);
    assert_eq!(talca_utak(), utak(&["album/1.jpg"]));
    bal(&mut proba, URITES);
    bal(&mut proba, TORLES_GOMB);
    proba.kezelo.kijeloles_kozzetetele(&proba.app);
    assert!(talca_utak().is_empty(), "a kiürített tálca visszatelt");
    assert_eq!(proba.kijelolt(), [0, 1]);
    // az új kijelölés viszont azonnal átkerül
    proba.kep_kattintas(2, &[])?;
    assert_eq!(talca_utak(), utak(&["album/2.jpg"]));
    Ok(())
}

#[test]
fn az_urites_kerdese_alatt_a_billentyuk_nem_hatnak_a_racsra() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    let kertek = std::rc::Rc::new(std::cell::Cell::new(0));
    let ide = std::rc::Rc::clone(&kertek);
    proba
        .app
        .global::<AthelyezesAllapot>()
        .on_torles_kert(move || ide.set(ide.get() + 1));
    proba.kep_kattintas(0, &[])?;
    bal(&mut proba, URITES);
    proba.billentyu(Key::Delete);
    ctrl(&mut proba, "a");
    assert_eq!(kertek.get(), 0, "a Delete a kérdés mögött hatott");
    assert_eq!(proba.kijelolt(), [0], "a Ctrl+A a kérdés mögött hatott");
    proba.billentyu(Key::Escape);
    lep(&mut proba);
    assert!(!talca_allapot(&proba).get_urites_kerdes(), "Escape");
    assert_eq!(proba.kijelolt(), [0], "az Escape a rácsot is elérte");
    assert_eq!(talca_utak(), utak(&["album/0.jpg"]));
    // a kérdésen kívüli lenyomás is zár, de nem jut tovább
    bal(&mut proba, URITES);
    let masik = proba.cella_kozepe(3)?;
    assert!(
        masik.0 > 693.0,
        "a cella a kérdés lapja alatt van: {masik:?}"
    );
    bal(&mut proba, masik);
    assert!(!talca_allapot(&proba).get_urites_kerdes(), "kívül lenyomás");
    assert_eq!(proba.kijelolt(), [0]);
    // bezárt kérdés után a Delete újra él: a próba nem üresen zöld
    proba.billentyu(Key::Delete);
    assert_eq!(kertek.get(), 1);
    Ok(())
}

#[test]
fn a_ctrl_h_a_racs_kijeloleset_tartja_meg() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    proba.kep_kattintas(0, &[])?;
    ctrl(&mut proba, "h");
    assert!(talca_sorai(&proba)[0].1, "a Ctrl+H nem tartotta meg");
    proba.kep_kattintas(1, &[])?;
    assert_eq!(talca_utak(), utak(&["album/0.jpg", "album/1.jpg"]));
    Ok(())
}

#[test]
fn a_belyegen_lenyomott_mashol_felengedett_gomb_nem_kattintas() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    proba.kep_kattintas(0, &[])?;
    huz(&mut proba, ELSO_BELYEG, (400.0, 300.0), |app| {
        let huzas = app.global::<AthelyezesAllapot>().get_huzas();
        assert!(!huzas, "a ki nem jelölt kép húzható");
    });
    assert!(!talca_sorai(&proba)[0].2, "kattintásnak számított");
    Ok(())
}

#[test]
fn a_talca_menuje_a_gombokon_nyilik_a_kek_infosavon_nem() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    proba.kep_kattintas(0, &[])?;
    jobb(&mut proba, (500.0, 581.0));
    let nyitva = proba.app.global::<MenuAllapot>().get_helyi_nyitva();
    assert!(!nyitva, "az infósávon is nyílt menü");
    jobb(&mut proba, EXPORT_GOMB);
    assert!(
        menutetelek(&proba)
            .iter()
            .any(|tetel| tetel.2 == "trayMenuKeepSelection"),
        "a gombsoron nem nyílt menü"
    );
    Ok(())
}

#[test]
fn az_albumhoz_adas_es_az_albumsorra_huzas_a_talcabol_dolgozik() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    let (_tar, fajlok) = lemezes_mappa(&mut proba)?;
    let token = uj_album_ket_keppel(&mut proba)?;
    let tagsag = format!("albums={token}");
    // a harmadik kép megtartva, a rácsban nincs kijelölés: csak a tálcából jöhet
    proba.kep_kattintas(8, &[])?;
    bal(&mut proba, URITES);
    bal(&mut proba, TORLES_GOMB);
    bal(&mut proba, MEGTARTAS);
    proba.billentyu(Key::Escape);
    lep(&mut proba);
    assert!(proba.kijelolt().is_empty());
    assert_eq!(talca_utak(), [fajlok[2].clone()]);
    bal(&mut proba, HOZZAADAS);
    tetelre(&mut proba, &format!("trayAddToAlbumItem:{token}"))?;
    var(&mut proba, "a harmadik kép az albumban", |_| {
        ini(&fajlok[0]).matches(&tagsag).count() == 3
    })
}

#[test]
fn az_albumsorra_ejtett_talcakep_az_albumba_kerul() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    let (_tar, fajlok) = lemezes_mappa(&mut proba)?;
    let token = uj_album_ket_keppel(&mut proba)?;
    let tagsag = format!("albums={token}");
    // a tálcán a harmadik lemezes kép és a rácsból tükrözött album/0.jpg áll; csak az első megy
    proba.kep_kattintas(8, &[])?;
    bal(&mut proba, URITES);
    bal(&mut proba, TORLES_GOMB);
    bal(&mut proba, MEGTARTAS);
    proba.kep_kattintas(0, &[])?;
    assert_eq!(
        talca_utak(),
        [fajlok[2].clone(), PathBuf::from("album/0.jpg")]
    );
    bal(&mut proba, ELSO_BELYEG);
    let cel = albumsor(&mut proba, &token)?;
    huz(&mut proba, ELSO_BELYEG, cel, |app| {
        assert!(app.global::<AthelyezesAllapot>().get_huzas());
        assert_eq!(app.global::<AthelyezesAllapot>().get_cel_sor(), -1);
    });
    var(&mut proba, "az albumba húzott kép", |proba| {
        ini(&fajlok[0]).matches(&tagsag).count() == 3 && album_tagjai(proba, &token) == 3
    })?;
    let hibasav = proba.app.global::<HibasavAllapot>().get_szoveg();
    assert_eq!(hibasav, "", "a ki nem jelölt kép is ment");
    Ok(())
}

#[test]
fn a_racsbol_albumsorra_huzott_kijeloles_az_albumba_kerul() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    let (_tar, fajlok) = lemezes_mappa(&mut proba)?;
    let token = uj_album_ket_keppel(&mut proba)?;
    proba.kep_kattintas(8, &[])?;
    let honnan = proba.cella_kozepe(8)?;
    let cel = albumsor(&mut proba, &token)?;
    huz(&mut proba, honnan, cel, |_| {});
    let tagsag = format!("albums={token}");
    var(&mut proba, "az albumba húzott kép", |_| {
        ini(&fajlok[0]).matches(&tagsag).count() == 3
    })
}

#[test]
fn a_mappasorra_huzas_a_racsbol_eltunt_kepet_kihagyja_es_a_talca_koveti() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    let (_tar, cel_mappa) = ket_lemezes_mappasor(&mut proba)?;
    let fajlok: Vec<PathBuf> = (6..9)
        .map(|id| proba.kezelo.allapot.borrow().fotok[id].ut.clone())
        .collect();
    proba.kep_kattintas(6, &[])?;
    proba.kep_kattintas(7, &[Key::Control])?;
    bal(&mut proba, MEGTARTAS);
    // csak az első marad a tálcán kijelölve
    bal(&mut proba, ELSO_BELYEG);
    proba.menut_rajzol();
    let (_, cel) = mappasor(&proba, &cel_mappa.to_string_lossy())?;
    huz(&mut proba, ELSO_BELYEG, cel, |_| {});
    var(&mut proba, "megerősítő ablak", |proba| {
        proba.app.global::<AthelyezesAllapot>().get_lap() == AthelyezesLap::Megerosites
    })?;
    proba.billentyu(Key::Return);
    let uj = cel_mappa.join("a.jpg");
    var(&mut proba, "az áthelyezett kép", |_| uj.is_file())?;
    assert!(fajlok[1].is_file(), "a ki nem jelölt kép is elment");
    // a program valódi áthelyezése után a tálca az új helyén tartja a képet
    var(&mut proba, "a tálca követése", |_| {
        talca_utak().contains(&uj)
    })
}

#[test]
fn a_konyvtar_valtozasa_a_torolt_kepet_leveszi_a_talcarol() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    let (_tar, fajlok) = lemezes_mappa(&mut proba)?;
    proba.kep_kattintas(6, &[])?;
    proba.kep_kattintas(7, &[Key::Control])?;
    bal(&mut proba, MEGTARTAS);
    assert_eq!(talca_utak(), fajlok[..2]);
    let mappak: Vec<Mappa> = [(fajlok[0].parent(), &fajlok[1..])]
        .into_iter()
        .filter_map(|(mappa, kepek)| {
            Some(Mappa {
                ut: mappa?.to_path_buf(),
                nev: "kepek".to_owned(),
                fotok: kepek
                    .iter()
                    .map(|ut| Foto {
                        ut: ut.clone(),
                        meret: 1,
                        mtime_ns: 0,
                    })
                    .collect(),
            })
        })
        .collect();
    proba.kezelo.valtozasok_erkeztek(
        &proba.app,
        pr_scan::Valtozasok {
            megszunt_kepek: vec![fajlok[0].clone()],
            ..pr_scan::Valtozasok::default()
        },
        mappak,
    );
    assert_eq!(talca_utak(), fajlok[1..2]);
    Ok(())
}

#[test]
fn a_felig_sikerult_albumba_iras_utan_a_kiirt_mappa_frissul() -> Result<(), String> {
    let mut proba = Proba::uj(680)?;
    let (tar, fajlok) = lemezes_mappa(&mut proba)?;
    // a „zarolt” mappa a „kepek” után íródna, de az ini helyén könyvtár áll
    let zarolt = tar.ut().join("zarolt");
    std::fs::create_dir_all(zarolt.join(".picasa.ini")).map_err(|hiba| hiba.to_string())?;
    let rossz = zarolt.join("z.jpg");
    std::fs::write(&rossz, b"x").map_err(|hiba| hiba.to_string())?;
    let token = uj_album_ket_keppel(&mut proba)?;
    drop(proba.kezelo.figyelo_olvasas.ujraolvasando_elvesz());
    let mut proba_utak = vec![fajlok[2].clone(), rossz];
    proba_utak.sort();
    proba
        .kezelo
        .felulet_ki
        .send(FeluletiEsemeny::Talca(TalcaEsemeny::AlbumhozAd(
            token.clone(),
            proba_utak,
        )))
        .map_err(|hiba| hiba.to_string())?;
    var(&mut proba, "a hibasáv", |proba| {
        !proba.app.global::<HibasavAllapot>().get_szoveg().is_empty()
    })?;
    let tagsag = format!("albums={token}");
    assert_eq!(ini(&fajlok[0]).matches(&tagsag).count(), 3);
    let kertek = proba.kezelo.figyelo_olvasas.ujraolvasando_elvesz();
    let kiirt = fajlok[0].parent().map(Path::to_path_buf);
    assert!(
        kertek.iter().any(|mappa| Some(mappa) == kiirt.as_ref()),
        "a hiba után nem indult újraolvasás: {kertek:?}"
    );
    Ok(())
}

#[test]
fn az_irasok_a_keresek_sorrendjeben_futnak_es_a_kilepes_bevarja_oket() {
    let naplo = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let mut irok = crate::mappa_muveletek::IroSzalak::default();
    for (sorszam, varakozas) in [(1, 60), (2, 20), (3, 0)] {
        let naplo = std::sync::Arc::clone(&naplo);
        irok.sorban(move || {
            std::thread::sleep(Duration::from_millis(varakozas));
            if let Ok(mut naplo) = naplo.lock() {
                naplo.push(sorszam);
            }
        });
    }
    drop(irok);
    assert_eq!(naplo.lock().map(|n| n.clone()).ok(), Some(vec![1, 2, 3]));
}
