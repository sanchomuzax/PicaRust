//! A képtáron kívüli "egyszer" mappák a háttérfigyelőben és a parancssori figyelőben (#695).

use super::*;
use crate::munkasok::egyszeri::FigyeloEmlek;

/// Egy képtáron kívüli egyszeri mappa a megadott képekkel a scanlistben, és az induló beolvasás.
fn egyszeri_elrendezes(
    temp: &TesztMappa,
    kepek: &[&str],
) -> Result<(Elrendezes, PathBuf, Vec<Mappa>), String> {
    let e = elrendezes(temp)?;
    let egyszeri = e.gyoker.with_file_name("egyszeri");
    for kep in kepek {
        iras(&egyszeri.join(kep), b"kep")?;
    }
    scanlista_allapot(&e, std::slice::from_ref(&egyszeri), &[], &[])?;
    let elozo = fa_beolvas_figyelt_gyokerekkel(&e.gyoker, &[szoveg(&egyszeri)], &[]);
    Ok((e, egyszeri, elozo))
}

/// A képek útjai listában, hogy a kétszer beolvasott mappa is kibukjon (#747).
fn kepek_utjai(mappak: &[Mappa]) -> Vec<PathBuf> {
    mappak
        .iter()
        .flat_map(|mappa| mappa.fotok.iter().map(|foto| foto.ut.clone()))
        .collect()
}

/// A háttérfigyelő egy köre.
fn kor(
    e: &Elrendezes,
    elozo: &mut Vec<Mappa>,
    emlek: &mut FigyeloEmlek,
    ki: &mpsc::Sender<Eredmeny>,
) -> Option<bool> {
    crate::munkasok::figyelt_gyokerek::mappafigyelo_lepes(&e.gyoker, &e.gyorstar, elozo, emlek, ki)
}

fn torol_fajlt(ut: &Path) -> Result<(), String> {
    std::fs::remove_file(ut).map_err(|hiba| hiba.to_string())
}

fn torol_mappat(ut: &Path) -> Result<(), String> {
    std::fs::remove_dir_all(ut).map_err(|hiba| hiba.to_string())
}

/// 1.1: a parancssori figyelő csak a meglévő képeket viheti tovább a lemezről.
#[test]
fn a_parancssori_figyelo_elejti_a_torolt_kepet_es_mappat_695() -> Result<(), String> {
    let temp = TesztMappa::uj()?;
    let (e, egyszeri, mut elozo) =
        egyszeri_elrendezes(&temp, &["marad.jpg", "torolt.jpg", "al/alatta.jpg"])?;
    torol_fajlt(&egyszeri.join("torolt.jpg"))?;
    torol_mappat(&egyszeri.join("al"))?;
    torol_mappat(&e.gyoker.join("mindig"))?;

    let (ki, _be) = mpsc::channel();
    assert_eq!(
        mappafigyelo_lepes_gyorstarral(
            &e.gyoker,
            &e.gyorstar,
            &mut elozo,
            &mut FigyeloEmlek::default(),
            &ki
        ),
        Some(true),
        "a törlés nem váltott ki változást"
    );
    let kepek = kepek_utjai(&elozo);
    assert!(kepek.contains(&egyszeri.join("marad.jpg")));
    assert!(kepek.contains(&e.gyoker.join("marad/a.jpg")));
    for torolt in [
        egyszeri.join("torolt.jpg"),
        egyszeri.join("al/alatta.jpg"),
        e.gyoker.join("mindig/d.jpg"),
    ] {
        assert!(!kepek.contains(&torolt), "megmaradt: {}", torolt.display());
    }
    assert!(elozo.iter().all(|mappa| mappa.ut != egyszeri.join("al")));
    Ok(())
}

/// 1.2: a figyelt mappa kiürült, de létező almappájának képei a háttérfigyelőben is eltűnnek. A
/// teljesen kiürült figyelt gyökér a PicasaPy #132-es védelme szerint megmarad.
#[test]
fn a_kiurult_figyelt_mappa_kepei_eltunnek_a_hatterfigyelobol_695() -> Result<(), String> {
    let temp = TesztMappa::uj()?;
    let e = elrendezes(&temp)?;
    let figyelt = figyeltet_ir(&e)?;
    let mut elozo = fa_beolvas_figyelt_gyokerekkel(&e.gyoker, &figyelt, &[]);
    let (kiurul, marad) = (e.kulso.join("marad/f.jpg"), e.kulso.join("kizart/g.jpg"));
    assert!(kepek_utjai(&elozo).contains(&kiurul));
    torol_fajlt(&kiurul)?;

    let (ki, _be) = mpsc::channel();
    assert_eq!(
        kor(&e, &mut elozo, &mut FigyeloEmlek::default(), &ki),
        Some(true),
        "a kiürülés nem váltott ki változást"
    );
    let kepek = kepek_utjai(&elozo);
    assert!(!kepek.contains(&kiurul), "szellemkép");
    assert!(kepek.contains(&marad));
    assert!(elozo.iter().all(|mappa| mappa.ut != e.kulso.join("marad")));
    Ok(())
}

/// 1.3: a saját képes egyszeri mappát változatlan körben a figyelő nem járja be.
#[test]
fn a_sajat_kepes_egyszeri_mappa_uj_kepe_nem_jelenik_meg_magatol_695() -> Result<(), String> {
    let temp = TesztMappa::uj()?;
    let (e, egyszeri, mut elozo) = egyszeri_elrendezes(&temp, &["regi.jpg"])?;
    let (ki, be) = mpsc::channel();
    let mut emlek = FigyeloEmlek::default();
    assert_eq!(kor(&e, &mut elozo, &mut emlek, &ki), Some(false));

    let uj = egyszeri.join("uj.jpg");
    iras(&uj, b"uj")?;
    assert_eq!(
        kor(&e, &mut elozo, &mut emlek, &ki),
        Some(false),
        "a változatlan kör bejárta az egyszeri mappát"
    );
    assert!(!kepek_utjai(&elozo).contains(&uj));
    assert!(matches!(be.try_recv(), Err(mpsc::TryRecvError::Empty)));
    Ok(())
}

/// 1.4: a csak almappákban képet tartó egyszeri mappa törlései látszanak.
#[test]
fn az_almappas_egyszeri_mappa_torolt_kepe_es_almappaja_eltunik_695() -> Result<(), String> {
    let temp = TesztMappa::uj()?;
    let (e, egyszeri, mut elozo) =
        egyszeri_elrendezes(&temp, &["al/marad.jpg", "al/torolt.jpg", "mas/m.jpg"])?;
    let (ki, _be) = mpsc::channel();
    let mut emlek = FigyeloEmlek::default();
    assert_eq!(kor(&e, &mut elozo, &mut emlek, &ki), Some(false));

    torol_fajlt(&egyszeri.join("al/torolt.jpg"))?;
    torol_mappat(&egyszeri.join("mas"))?;
    assert_eq!(kor(&e, &mut elozo, &mut emlek, &ki), Some(true));
    let kepek = kepek_utjai(&elozo);
    assert!(kepek.contains(&egyszeri.join("al/marad.jpg")));
    assert!(!kepek.contains(&egyszeri.join("al/torolt.jpg")));
    assert!(!kepek.contains(&egyszeri.join("mas/m.jpg")));
    assert!(elozo.iter().all(|mappa| mappa.ut != egyszeri.join("mas")));
    Ok(())
}

/// 1.4: a programból mentett másolat és az átnevezett kép a változás körében megjelenik.
#[test]
fn az_egyszeri_mappaban_mentett_es_atnevezett_kep_megjelenik_695() -> Result<(), String> {
    let temp = TesztMappa::uj()?;
    let (e, egyszeri, mut elozo) = egyszeri_elrendezes(&temp, &["al/regi.jpg"])?;
    let (ki, _be) = mpsc::channel();
    let mut emlek = FigyeloEmlek::default();
    assert_eq!(kor(&e, &mut elozo, &mut emlek, &ki), Some(false));

    let (regi, uj) = (egyszeri.join("al/regi.jpg"), egyszeri.join("al/uj.jpg"));
    let masolat = egyszeri.join("al/regi-001.jpg");
    iras(&masolat, b"masolat")?;
    std::fs::rename(&regi, &uj).map_err(|hiba| hiba.to_string())?;
    assert_eq!(kor(&e, &mut elozo, &mut emlek, &ki), Some(true));
    let kepek = kepek_utjai(&elozo);
    assert!(!kepek.contains(&regi), "a régi név megmaradt");
    assert!(kepek.contains(&uj), "az átnevezett kép hiányzik");
    assert!(kepek.contains(&masolat), "a mentett másolat hiányzik");
    Ok(())
}

/// 1.4: eltávolítás és újbóli "egyszer" után a mappa képei visszakerülnek és megmaradnak.
#[test]
fn az_eltavolitott_majd_ujra_egyszeri_mappa_kepei_megmaradnak_695() -> Result<(), String> {
    let temp = TesztMappa::uj()?;
    let (e, egyszeri, mut elozo) = egyszeri_elrendezes(&temp, &["kep.jpg"])?;
    let kep = egyszeri.join("kep.jpg");
    let (ki, _be) = mpsc::channel();
    let mut emlek = FigyeloEmlek::default();
    assert_eq!(kor(&e, &mut elozo, &mut emlek, &ki), Some(false));

    scanlista_allapot(&e, &[], std::slice::from_ref(&egyszeri), &[])?;
    iras(&e.gyoker.join("marad/elso.jpg"), b"uj")?;
    assert_eq!(kor(&e, &mut elozo, &mut emlek, &ki), Some(true));
    assert!(!kepek_utjai(&elozo).contains(&kep));

    scanlista_allapot(&e, std::slice::from_ref(&egyszeri), &[], &[])?;
    assert_eq!(kor(&e, &mut elozo, &mut emlek, &ki), Some(true));
    assert!(kepek_utjai(&elozo).contains(&kep), "nem olvasódott újra");

    iras(&e.gyoker.join("marad/masodik.jpg"), b"uj")?;
    assert_eq!(kor(&e, &mut elozo, &mut emlek, &ki), Some(true));
    assert!(
        kepek_utjai(&elozo).contains(&kep),
        "a következő csere elvette"
    );
    Ok(())
}

/// 3.3 ellenpróbája: a törölt (nem leválasztott) egyszeri mappa képei eltűnnek.
#[test]
fn a_torolt_egyszeri_mappa_kepei_eltunnek_695() -> Result<(), String> {
    let temp = TesztMappa::uj()?;
    let (e, egyszeri, mut elozo) = egyszeri_elrendezes(&temp, &["kep.jpg"])?;
    let (ki, _be) = mpsc::channel();
    let mut emlek = FigyeloEmlek::default();
    assert_eq!(kor(&e, &mut elozo, &mut emlek, &ki), Some(false));

    torol_mappat(&egyszeri)?;
    assert_eq!(kor(&e, &mut elozo, &mut emlek, &ki), Some(true));
    assert!(elozo.iter().all(|mappa| !mappa.ut.starts_with(&egyszeri)));
    Ok(())
}

/// A parancssori figyelő főgyökér-változása nem dobhatja el a korábbi egyszeri külső beolvasást.
#[test]
fn a_parancssori_figyelo_megtartja_a_kulso_egyszeri_kepeket_uj_valtozaskor_695(
) -> Result<(), String> {
    let temp = TesztMappa::uj()?;
    let e = elrendezes(&temp)?;
    let egyszer = e.gyoker.with_file_name("egyszer");
    let foto = egyszer.join("kep.jpg");
    iras(&foto, b"kep")?;
    scanlista_allapot(&e, std::slice::from_ref(&egyszer), &[], &[])?;
    let egyszer_ut = szoveg(&egyszer);
    let mut elozo = fa_beolvas_figyelt_gyokerekkel(&e.gyoker, &[egyszer_ut], &[]);
    assert!(elozo
        .iter()
        .any(|mappa| mappa.fotok.iter().any(|kep| kep.ut == foto)));

    let uj = e.gyoker.join("marad/uj.jpg");
    iras(&uj, b"uj")?;
    let (ki, be) = mpsc::channel();
    assert_eq!(
        mappafigyelo_lepes_gyorstarral(
            &e.gyoker,
            &e.gyorstar,
            &mut elozo,
            &mut FigyeloEmlek::default(),
            &ki
        ),
        Some(true)
    );
    assert!(
        elozo
            .iter()
            .any(|mappa| mappa.fotok.iter().any(|kep| kep.ut == foto)),
        "a gyökér változása után elveszett az egyszer beolvasott külső kép"
    );
    let Eredmeny::Valtozasok { valtozasok, .. } = be.try_recv().map_err(|hiba| hiba.to_string())?
    else {
        return Err("a gyökér változása nem mappaváltozást küldött".to_owned());
    };
    assert!(valtozasok.uj_kepek.contains(&uj));
    Ok(())
}

/// Az egyszer már beolvasott, leválasztott külső mappa képei a csatolási pont visszatéréséig maradnak.
#[test]
fn a_levallt_kulso_egyszeri_mappa_kepei_visszateresig_megmaradnak_695() -> Result<(), String> {
    let temp = TesztMappa::uj()?;
    let e = elrendezes(&temp)?;
    let egyszer = e.gyoker.with_file_name("egyszer");
    let foto = egyszer.join("kep.jpg");
    iras(&foto, b"kep")?;
    scanlista_allapot(&e, std::slice::from_ref(&egyszer), &[], &[])?;
    let egyszer_ut = szoveg(&egyszer);
    let mut elozo = fa_beolvas_figyelt_gyokerekkel(&e.gyoker, &[egyszer_ut], &[]);
    let (ki, _be) = mpsc::channel();
    let mut emlek = FigyeloEmlek::default();
    assert_eq!(
        crate::munkasok::figyelt_gyokerek::mappafigyelo_lepes(
            &e.gyoker,
            &e.gyorstar,
            &mut elozo,
            &mut emlek,
            &ki,
        ),
        Some(false)
    );
    let rogzitett = emlek
        .egyszeri
        .get_mut(&egyszer)
        .ok_or("nincs egyszeri emlék")?;
    assert!(rogzitett.kotet.is_some(), "a kötet nincs feljegyezve");
    rogzitett.kotet = Some(u64::MAX);
    let offline = egyszer.with_file_name("levallt-meghajto");
    std::fs::rename(&egyszer, &offline).map_err(|hiba| hiba.to_string())?;
    let uj = e.gyoker.join("marad/uj.jpg");
    iras(&uj, b"uj")?;

    assert_eq!(
        crate::munkasok::figyelt_gyokerek::mappafigyelo_lepes(
            &e.gyoker,
            &e.gyorstar,
            &mut elozo,
            &mut emlek,
            &ki,
        ),
        Some(true)
    );
    assert!(elozo
        .iter()
        .any(|mappa| mappa.fotok.iter().any(|kep| kep.ut == foto)));

    std::fs::rename(&offline, &egyszer).map_err(|hiba| hiba.to_string())?;
    assert_eq!(
        crate::munkasok::figyelt_gyokerek::mappafigyelo_lepes(
            &e.gyoker,
            &e.gyorstar,
            &mut elozo,
            &mut emlek,
            &ki,
        ),
        Some(false)
    );
    assert!(elozo
        .iter()
        .any(|mappa| mappa.fotok.iter().any(|kep| kep.ut == foto)));
    Ok(())
}

/// A parancssori figyelő is megtartja a leválasztott kötet egyszeri képeit.
#[test]
fn a_parancssori_figyelo_megtartja_a_levallt_kulso_egyszeri_kepeket_695() -> Result<(), String> {
    let temp = TesztMappa::uj()?;
    let (e, egyszeri, mut elozo) = egyszeri_elrendezes(&temp, &["kep.jpg"])?;
    let kep = egyszeri.join("kep.jpg");
    let (ki, _be) = mpsc::channel();
    let mut emlek = FigyeloEmlek::default();
    let kor = |elozo: &mut Vec<Mappa>, emlek: &mut FigyeloEmlek| {
        mappafigyelo_lepes_gyorstarral(&e.gyoker, &e.gyorstar, elozo, emlek, &ki)
    };
    assert_eq!(kor(&mut elozo, &mut emlek), Some(false));
    emlek
        .egyszeri
        .get_mut(&egyszeri)
        .ok_or("nincs egyszeri emlék")?
        .kotet = Some(u64::MAX);
    std::fs::rename(&egyszeri, egyszeri.with_file_name("levallt-meghajto"))
        .map_err(|hiba| hiba.to_string())?;
    iras(&e.gyoker.join("marad/uj.jpg"), b"uj")?;

    assert_eq!(kor(&mut elozo, &mut emlek), Some(true));
    assert!(
        kepek_utjai(&elozo).contains(&kep),
        "a leválasztott kép eltűnt"
    );
    Ok(())
}

/// Az üres, egyszer beolvasott gyökér egyetlen próba után nem kerül újra bejárásra.
#[test]
fn az_ures_egyszeri_mappat_a_figyelo_csak_egyszer_jarja_be_695() -> Result<(), String> {
    let temp = TesztMappa::uj()?;
    let e = elrendezes(&temp)?;
    let egyszer = e.gyoker.with_file_name("ures-egyszer");
    std::fs::create_dir_all(&egyszer).map_err(|hiba| hiba.to_string())?;
    scanlista_allapot(&e, std::slice::from_ref(&egyszer), &[], &[])?;
    let egyszer_ut = szoveg(&egyszer);
    let mut elozo = fa_beolvas_figyelt_gyokerekkel(&e.gyoker, &[egyszer_ut], &[]);
    let (ki, be) = mpsc::channel();
    let mut emlek = FigyeloEmlek::default();
    assert_eq!(
        crate::munkasok::figyelt_gyokerek::mappafigyelo_lepes(
            &e.gyoker,
            &e.gyorstar,
            &mut elozo,
            &mut emlek,
            &ki,
        ),
        Some(false)
    );

    let kesobbi = egyszer.join("kesobbi.jpg");
    iras(&kesobbi, b"kesobbi")?;
    assert_eq!(
        crate::munkasok::figyelt_gyokerek::mappafigyelo_lepes(
            &e.gyoker,
            &e.gyorstar,
            &mut elozo,
            &mut emlek,
            &ki,
        ),
        Some(false),
        "az üres egyszeri gyökér a következő körben ismét bejáródott"
    );
    assert!(!elozo
        .iter()
        .any(|mappa| mappa.fotok.iter().any(|foto| foto.ut == kesobbi)));
    assert!(matches!(be.try_recv(), Err(mpsc::TryRecvError::Empty)));
    Ok(())
}

/// 747 L2: a parancssori gyökér fölött futás közben egyszerre állított mappa saját képei is
/// beolvasódnak, nem csak a gyökér már ismert képei számítanak.
#[test]
fn a_gyoker_folott_egyszerre_allitott_mappa_kepei_beolvasodnak_747() -> Result<(), String> {
    let temp = TesztMappa::uj()?;
    let e = elrendezes(&temp)?;
    let alap = e.gyoker.parent().ok_or("nincs szülő")?.to_path_buf();
    let masik = alap.join("masik/kep.jpg");
    iras(&masik, b"kep")?;
    let mut elozo = fa_beolvas_figyelt_gyokerekkel(&e.gyoker, &[], &[]);
    let (ki, _be) = mpsc::channel();
    let mut emlek = FigyeloEmlek::default();
    let kor = |elozo: &mut Vec<Mappa>, emlek: &mut FigyeloEmlek| {
        mappafigyelo_lepes_gyorstarral(&e.gyoker, &e.gyorstar, elozo, emlek, &ki)
    };
    assert_eq!(kor(&mut elozo, &mut emlek), Some(false));
    scanlista_allapot(&e, std::slice::from_ref(&alap), &[], &[])?;
    assert_eq!(kor(&mut elozo, &mut emlek), Some(true));
    let kepek = kepek_utjai(&elozo);
    assert_eq!(
        kepek.iter().filter(|kep| *kep == &masik).count(),
        1,
        "a szülő saját képe hiányzik vagy kétszer szerepel"
    );
    assert!(kepek.contains(&e.gyoker.join("marad/a.jpg")));
    // a következő, változatlan kör nem olvassa újra
    let kesobbi = alap.join("masik/kesobbi.jpg");
    iras(&kesobbi, b"uj")?;
    assert_eq!(kor(&mut elozo, &mut emlek), Some(false));
    assert!(!kepek_utjai(&elozo).contains(&kesobbi));
    Ok(())
}

/// 747 L2: a már beolvasott egyszeri mappa fölött később egyszerre állított mappa saját képei is
/// beolvasódnak.
#[test]
fn az_egymasba_agyazott_egyszeri_mappa_sajat_kepei_beolvasodnak_747() -> Result<(), String> {
    let temp = TesztMappa::uj()?;
    let e = elrendezes(&temp)?;
    let belso = e.kulso.join("marad");
    scanlista_allapot(&e, std::slice::from_ref(&belso), &[], &[])?;
    let mut elozo = fa_beolvas_figyelt_gyokerekkel(&e.gyoker, &[szoveg(&belso)], &[]);
    let (ki, _be) = mpsc::channel();
    let mut emlek = FigyeloEmlek::default();
    let kor = |elozo: &mut Vec<Mappa>, emlek: &mut FigyeloEmlek| {
        mappafigyelo_lepes_gyorstarral(&e.gyoker, &e.gyorstar, elozo, emlek, &ki)
    };
    assert_eq!(kor(&mut elozo, &mut emlek), Some(false));

    scanlista_allapot(&e, &[e.kulso.clone(), belso], &[], &[])?;
    assert_eq!(kor(&mut elozo, &mut emlek), Some(true));
    let kepek = kepek_utjai(&elozo);
    assert!(kepek.contains(&e.kulso.join("marad/f.jpg")));
    assert!(
        kepek.contains(&e.kulso.join("kizart/g.jpg")),
        "a külső mappa saját képe hiányzik"
    );
    Ok(())
}

/// 747 L3 és L11: a csak mentett másolat önmagában nem indít újraolvasást, de a következő
/// változás körében megjelenik, átnevezés nélkül is.
#[test]
fn a_csak_mentett_masolat_a_valtozas_koreben_megjelenik_747() -> Result<(), String> {
    let temp = TesztMappa::uj()?;
    let e = elrendezes(&temp)?;
    let egyszeri = e.gyoker.with_file_name("egyszeri");
    iras(&egyszeri.join("regi.jpg"), b"regi")?;
    let mut elozo = fa_beolvas_figyelt_gyokerekkel(&e.gyoker, &[], &[]);
    let (ki, _be) = mpsc::channel();
    let mut emlek = FigyeloEmlek::default();
    let kor = |elozo: &mut Vec<Mappa>, emlek: &mut FigyeloEmlek| {
        mappafigyelo_lepes_gyorstarral(&e.gyoker, &e.gyorstar, elozo, emlek, &ki)
    };
    assert_eq!(kor(&mut elozo, &mut emlek), Some(false));
    scanlista_allapot(&e, std::slice::from_ref(&egyszeri), &[], &[])?;
    assert_eq!(kor(&mut elozo, &mut emlek), Some(true));

    let masolat = egyszeri.join("regi-001.jpg");
    iras(&masolat, b"masolat")?;
    assert_eq!(kor(&mut elozo, &mut emlek), Some(false));
    assert!(!kepek_utjai(&elozo).contains(&masolat));

    iras(&e.gyoker.join("marad/uj.jpg"), b"uj")?;
    assert_eq!(kor(&mut elozo, &mut emlek), Some(true));
    assert!(
        kepek_utjai(&elozo).contains(&masolat),
        "a mentett másolat hiányzik"
    );
    assert!(kepek_utjai(&elozo).contains(&egyszeri.join("regi.jpg")));
    Ok(())
}

/// 747: a parancssori induláskor már tárolt "egyszer" bejegyzést a figyelő nem olvassa be,
/// csak a futás közben hozzáadott mappát.
#[test]
fn a_regen_tarolt_egyszeri_mappa_nem_olvasodik_be_747() -> Result<(), String> {
    let temp = TesztMappa::uj()?;
    let e = elrendezes(&temp)?;
    let regi = e.gyoker.with_file_name("regi-egyszeri");
    iras(&regi.join("regi.jpg"), b"regi")?;
    scanlista_allapot(&e, std::slice::from_ref(&regi), &[], &[])?;
    let mut elozo = fa_beolvas_figyelt_gyokerekkel(&e.gyoker, &[], &[]);
    let (ki, _be) = mpsc::channel();
    let mut emlek = FigyeloEmlek::default();
    let kor = |elozo: &mut Vec<Mappa>, emlek: &mut FigyeloEmlek| {
        mappafigyelo_lepes_gyorstarral(&e.gyoker, &e.gyorstar, elozo, emlek, &ki)
    };
    assert_eq!(kor(&mut elozo, &mut emlek), Some(false));
    assert!(
        !kepek_utjai(&elozo).contains(&regi.join("regi.jpg")),
        "a régen tárolt mappa beolvasódott"
    );
    // változás körében sem olvasódik be
    iras(&e.gyoker.join("marad/uj.jpg"), b"uj")?;
    assert_eq!(kor(&mut elozo, &mut emlek), Some(true));
    assert!(!kepek_utjai(&elozo).contains(&regi.join("regi.jpg")));
    // a listáról lekerül, majd futás közben újra felvéve már beolvasódik
    scanlista_allapot(&e, &[], &[], &[])?;
    assert_eq!(kor(&mut elozo, &mut emlek), Some(false));
    scanlista_allapot(&e, std::slice::from_ref(&regi), &[], &[])?;
    assert_eq!(kor(&mut elozo, &mut emlek), Some(true));
    assert_eq!(
        kepek_utjai(&elozo)
            .iter()
            .filter(|kep| *kep == &regi.join("regi.jpg"))
            .count(),
        1
    );
    Ok(())
}

/// 747: az átmenetileg olvashatatlan almappa képei nem tűnnek el az egyszeri mappa
/// beolvasásakor.
#[cfg(unix)]
#[test]
fn az_olvashatatlan_almappa_kepei_megmaradnak_747() -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;

    let temp = TesztMappa::uj()?;
    let e = elrendezes(&temp)?;
    let egyszeri = e.gyoker.with_file_name("egyszeri");
    iras(&egyszeri.join("al/kep.jpg"), b"al")?;
    iras(&egyszeri.join("kinti.jpg"), b"felso")?;
    let mut elozo = fa_beolvas_figyelt_gyokerekkel(&e.gyoker, &[], &[]);
    let (ki, _be) = mpsc::channel();
    let mut emlek = FigyeloEmlek::default();
    let kor = |elozo: &mut Vec<Mappa>, emlek: &mut FigyeloEmlek| {
        mappafigyelo_lepes_gyorstarral(&e.gyoker, &e.gyorstar, elozo, emlek, &ki)
    };
    assert_eq!(kor(&mut elozo, &mut emlek), Some(false));
    // futás közben hozzáadva beolvasódik, az almappa képével együtt
    scanlista_allapot(&e, std::slice::from_ref(&egyszeri), &[], &[])?;
    assert_eq!(kor(&mut elozo, &mut emlek), Some(true));
    let al = egyszeri.join("al");
    std::fs::set_permissions(&al, std::fs::Permissions::from_mode(0o000))
        .map_err(|hiba| hiba.to_string())?;
    // a változás köre újraolvassa az egyszeri mappát, az olvashatatlan almappa mellett is
    iras(&e.gyoker.join("marad/uj.jpg"), b"uj")?;
    let eredmeny = kor(&mut elozo, &mut emlek);
    std::fs::set_permissions(&al, std::fs::Permissions::from_mode(0o755))
        .map_err(|hiba| hiba.to_string())?;
    assert_eq!(eredmeny, Some(true));
    let kepek = kepek_utjai(&elozo);
    assert_eq!(
        kepek
            .iter()
            .filter(|kep| *kep == &al.join("kep.jpg"))
            .count(),
        1,
        "az olvashatatlan almappa képe eltűnt vagy kétszer szerepel"
    );
    assert!(kepek.contains(&egyszeri.join("kinti.jpg")));
    Ok(())
}

/// #929: a programból egy egyszeri mappába írt lapot a figyelő csak a kért mappára vonatkozó
/// újraolvasás után veszi fel; a kérés a mappa alatti almappára is áll.
#[test]
fn a_poszter_altal_kert_egyszeri_mappa_ujraolvasodik() -> Result<(), String> {
    let temp = TesztMappa::uj()?;
    let (e, egyszeri, mut elozo) = egyszeri_elrendezes(&temp, &["al/regi.jpg"])?;
    let (ki, _be) = mpsc::channel();
    let mut emlek = FigyeloEmlek::default();
    assert_eq!(kor(&e, &mut elozo, &mut emlek, &ki), Some(false));

    let uj = egyszeri.join("al/0-0-regi.jpg");
    iras(&uj, b"lap")?;
    emlek.kert = vec![e.gyoker.join("masik")];
    assert_eq!(
        kor(&e, &mut elozo, &mut emlek, &ki),
        Some(false),
        "egy idegen kérés olvasta újra az egyszeri mappát"
    );
    emlek.kert = vec![egyszeri.join("al")];
    assert_eq!(kor(&e, &mut elozo, &mut emlek, &ki), Some(true));
    assert!(kepek_utjai(&elozo).contains(&uj));
    Ok(())
}

/// #929: a kérés a figyelő szálán át is eljut a köréig (a jelzőn keresztül).
#[test]
fn a_poszter_kerese_a_figyelo_szalan_is_ujraolvastat() -> Result<(), String> {
    let temp = TesztMappa::uj()?;
    let (e, egyszeri, elozo) = egyszeri_elrendezes(&temp, &["regi.jpg"])?;
    let (ki, be) = mpsc::channel();
    let jelzo = crate::munkasok::figyelt_gyokerek::indit_mappafigyelot_figyelt_gyokerekkel(
        e.gyoker.clone(),
        e.gyorstar.clone(),
        HashSet::new(),
        elozo,
        ki,
        None,
    );
    let uj = egyszeri.join("0-0-regi.jpg");
    iras(&uj, b"lap")?;
    jelzo.ujraolvasast_ker(egyszeri.clone());
    let hatarido = std::time::Instant::now() + std::time::Duration::from_secs(60);
    let megjott = loop {
        let maradek = hatarido.saturating_duration_since(std::time::Instant::now());
        match be.recv_timeout(maradek) {
            Ok(Eredmeny::Valtozasok { mappak, .. }) if kepek_utjai(&mappak).contains(&uj) => {
                break true
            }
            Ok(_) => continue,
            Err(_) => break false,
        }
    };
    assert!(megjott, "a kért mappa lapja nem jelent meg");
    Ok(())
}
