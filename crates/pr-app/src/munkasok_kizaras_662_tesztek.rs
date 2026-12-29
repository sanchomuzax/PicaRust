//! Az egyszeri keresés és a figyelő együttműködése (#662).

use super::*;
use crate::munkasok::egyszeri::FigyeloEmlek;

#[test]
fn a_figyelo_utan_egyszerire_allitott_mappa_megmarad_masik_valtozasnal_662() -> Result<(), String> {
    let temp = TesztMappa::uj()?;
    let e = elrendezes(&temp)?;
    let egyszer = e
        .gyoker
        .parent()
        .ok_or("nincs képtárszülő")?
        .join("egyszeri-uj");
    let egyszeri_kep = egyszer.join("kep.jpg");
    iras(&egyszeri_kep, b"egyszeri")?;
    let figyelt = figyeltet_ir(&e)?;
    let mut elozo = fa_beolvas_figyelt_gyokerekkel(&e.gyoker, &figyelt, &[]);
    let mut emlek = FigyeloEmlek::default();
    let (ki, be) = mpsc::channel();
    assert_eq!(
        mappafigyelo_lepes(&e.gyoker, &e.gyorstar, &mut elozo, &mut emlek, &ki),
        Some(false),
        "a figyelő induló köre változatlan"
    );

    scanlista_allapot(&e, std::slice::from_ref(&egyszer), &[], &[])?;
    let figyelt_uj = e.kulso.join("kesobbi.jpg");
    iras(&figyelt_uj, b"figyelt")?;
    assert_eq!(
        mappafigyelo_lepes(&e.gyoker, &e.gyorstar, &mut elozo, &mut emlek, &ki),
        Some(true),
        "a figyelt mappa változását észre kell venni"
    );
    let Eredmeny::Valtozasok { valtozasok, mappak } = be
        .try_recv()
        .map_err(|hiba| format!("nem érkezett figyelőváltozás: {hiba}"))?
    else {
        return Err("a figyelő nem mappaváltozást küldött".to_owned());
    };
    assert!(valtozasok.uj_kepek.contains(&figyelt_uj));
    assert!(
        mappak
            .iter()
            .any(|mappa| mappa.fotok.iter().any(|foto| foto.ut == egyszeri_kep)),
        "az OK után egyszerire állított mappa képe eltűnt"
    );
    Ok(())
}

#[test]
fn a_kizarasbol_egyszerire_visszatett_mappa_megmarad_662() -> Result<(), String> {
    let temp = TesztMappa::uj()?;
    let e = elrendezes(&temp)?;
    let egyszer = e
        .gyoker
        .parent()
        .ok_or("nincs képtárszülő")?
        .join("visszaallitott");
    let egyszeri_kep = egyszer.join("kep.jpg");
    iras(&egyszeri_kep, b"egyszeri")?;
    let figyelt = figyeltet_ir(&e)?;
    scanlista_allapot(&e, &[], std::slice::from_ref(&egyszer), &[])?;
    let mut elozo = fa_beolvas_figyelt_gyokerekkel(&e.gyoker, &figyelt, &[szoveg(&egyszer)]);
    let mut emlek = FigyeloEmlek::default();
    let (ki, be) = mpsc::channel();
    assert_eq!(
        mappafigyelo_lepes(&e.gyoker, &e.gyorstar, &mut elozo, &mut emlek, &ki),
        Some(false)
    );

    scanlista_allapot(&e, std::slice::from_ref(&egyszer), &[], &[])?;
    let figyelt_uj = e.kulso.join("visszajott.jpg");
    iras(&figyelt_uj, b"figyelt")?;
    assert_eq!(
        mappafigyelo_lepes(&e.gyoker, &e.gyorstar, &mut elozo, &mut emlek, &ki),
        Some(true)
    );
    let Eredmeny::Valtozasok { mappak, .. } = be
        .try_recv()
        .map_err(|hiba| format!("nem érkezett figyelőváltozás: {hiba}"))?
    else {
        return Err("a figyelő nem mappaváltozást küldött".to_owned());
    };
    assert!(
        mappak
            .iter()
            .any(|mappa| mappa.fotok.iter().any(|foto| foto.ut == egyszeri_kep)),
        "a kizárás után egyszerire visszaállított mappa képe eltűnt"
    );
    Ok(())
}

#[test]
fn a_programbol_torolt_egyszeri_kep_nem_ter_vissza_a_figyelokorben_662() -> Result<(), String> {
    let temp = TesztMappa::uj()?;
    let e = elrendezes(&temp)?;
    let egyszer = e
        .gyoker
        .parent()
        .ok_or("nincs képtárszülő")?
        .join("egyszeri-torles");
    let torolt_kep = egyszer.join("torolt.jpg");
    iras(&torolt_kep, b"torolt")?;
    let figyelt = figyeltet_ir(&e)?;
    scanlista_allapot(&e, std::slice::from_ref(&egyszer), &[], &[])?;
    let gyokerek = [figyelt[0].clone(), szoveg(&egyszer)];
    let mut elozo = fa_beolvas_figyelt_gyokerekkel(&e.gyoker, &gyokerek, &[]);
    let mut emlek = FigyeloEmlek::default();
    let (ki, be) = mpsc::channel();
    assert_eq!(
        mappafigyelo_lepes(&e.gyoker, &e.gyorstar, &mut elozo, &mut emlek, &ki),
        Some(false)
    );

    // A program a törlés végét jelző eseménnyel leveszi a képet a felületről és törli a fájlt,
    // de a figyelő saját `elozo` pillanatképe itt még a régi bejegyzést tartalmazza.
    std::fs::remove_file(&torolt_kep).map_err(|hiba| hiba.to_string())?;
    let figyelt_uj = e.kulso.join("torles-utan.jpg");
    iras(&figyelt_uj, b"figyelt")?;
    assert_eq!(
        mappafigyelo_lepes(&e.gyoker, &e.gyorstar, &mut elozo, &mut emlek, &ki),
        Some(true)
    );
    let Eredmeny::Valtozasok { valtozasok, mappak } = be
        .try_recv()
        .map_err(|hiba| format!("nem érkezett figyelőváltozás: {hiba}"))?
    else {
        return Err("a figyelő nem mappaváltozást küldött".to_owned());
    };
    assert!(valtozasok.uj_kepek.contains(&figyelt_uj));
    assert!(
        mappak
            .iter()
            .all(|mappa| mappa.fotok.iter().all(|foto| foto.ut != torolt_kep)),
        "a lemezről törölt egyszeri kép visszakerült"
    );
    Ok(())
}

#[test]
fn az_egyszeri_mappa_torlese_es_atnevezese_nem_tartja_meg_a_regi_utakat_662() -> Result<(), String>
{
    let temp = TesztMappa::uj()?;
    let e = elrendezes(&temp)?;
    let alap = e.gyoker.parent().ok_or("nincs képtárszülő")?;
    let atnevezett = alap.join("atnevezett");
    let torlendo = alap.join("torlendo");
    let regi_atnevezett_kep = atnevezett.join("kep.jpg");
    let regi_torlendo_kep = torlendo.join("kep.jpg");
    iras(&regi_atnevezett_kep, b"atnevezett")?;
    iras(&regi_torlendo_kep, b"torlendo")?;
    let figyelt = figyeltet_ir(&e)?;
    scanlista_allapot(&e, &[atnevezett.clone(), torlendo.clone()], &[], &[])?;
    let gyokerek = [figyelt[0].clone(), szoveg(&atnevezett), szoveg(&torlendo)];
    let mut elozo = fa_beolvas_figyelt_gyokerekkel(&e.gyoker, &gyokerek, &[]);
    let mut emlek = FigyeloEmlek::default();
    let (ki, be) = mpsc::channel();
    assert_eq!(
        mappafigyelo_lepes(&e.gyoker, &e.gyorstar, &mut elozo, &mut emlek, &ki),
        Some(false)
    );

    std::fs::rename(&atnevezett, alap.join("uj-nev")).map_err(|hiba| hiba.to_string())?;
    std::fs::remove_dir_all(&torlendo).map_err(|hiba| hiba.to_string())?;
    iras(&e.kulso.join("egyeb-valtozas.jpg"), b"figyelt")?;
    assert_eq!(
        mappafigyelo_lepes(&e.gyoker, &e.gyorstar, &mut elozo, &mut emlek, &ki),
        Some(true)
    );
    let Eredmeny::Valtozasok { valtozasok, mappak } = be
        .try_recv()
        .map_err(|hiba| format!("nem érkezett figyelőváltozás: {hiba}"))?
    else {
        return Err("a figyelő nem mappaváltozást küldött".to_owned());
    };
    assert!(
        !mappak.iter().any(|mappa| {
            mappa.ut == atnevezett
                || mappa.ut == torlendo
                || mappa
                    .fotok
                    .iter()
                    .any(|foto| foto.ut == regi_atnevezett_kep || foto.ut == regi_torlendo_kep)
        }),
        "a régi, átnevezett vagy törölt egyszeri út a képtárban maradt"
    );
    assert!(
        valtozasok.megszunt_mappak.contains(&atnevezett)
            && valtozasok.megszunt_mappak.contains(&torlendo),
        "a megszűnt mappák hiányoznak a változásból: {:?}",
        valtozasok.megszunt_mappak
    );
    Ok(())
}

#[test]
fn az_egyszeri_szulo_alatti_figyelt_es_mindig_mappa_koveti_a_torleseket_662() -> Result<(), String>
{
    let temp = TesztMappa::uj()?;
    let e = elrendezes(&temp)?;
    let alap = e.gyoker.parent().ok_or("nincs képtárszülő")?;
    let egyszeri = alap.join("egyszeri-szulo");
    let figyelt_mappa = egyszeri.join("figyelt");
    let mindig_mappa = egyszeri.join("mindig");
    let figyelt_kep = figyelt_mappa.join("figyelt.jpg");
    let mindig_kep = mindig_mappa.join("mindig.jpg");
    iras(&figyelt_kep, b"figyelt")?;
    iras(&mindig_kep, b"mindig")?;
    let figyelt = vec![szoveg(&figyelt_mappa)];
    iras(
        &e.gyorstar.join("watchedfolders.txt"),
        &pr_scan::watched::write_watched_folders(&figyelt),
    )?;
    scanlista_allapot(
        &e,
        std::slice::from_ref(&egyszeri),
        &[],
        std::slice::from_ref(&mindig_mappa),
    )?;
    let gyokerek = [figyelt[0].clone(), szoveg(&mindig_mappa), szoveg(&egyszeri)];
    let mut elozo = fa_beolvas_figyelt_gyokerekkel(&e.gyoker, &gyokerek, &[]);
    let mut emlek = FigyeloEmlek::default();
    let (ki, be) = mpsc::channel();
    assert_eq!(
        mappafigyelo_lepes(&e.gyoker, &e.gyorstar, &mut elozo, &mut emlek, &ki),
        Some(false)
    );

    std::fs::remove_dir_all(&figyelt_mappa).map_err(|hiba| hiba.to_string())?;
    std::fs::remove_dir_all(&mindig_mappa).map_err(|hiba| hiba.to_string())?;
    iras(&e.kulso.join("masik.jpg"), b"figyelt")?;
    assert_eq!(
        mappafigyelo_lepes(&e.gyoker, &e.gyorstar, &mut elozo, &mut emlek, &ki),
        Some(true)
    );
    let Eredmeny::Valtozasok { valtozasok, mappak } = be
        .try_recv()
        .map_err(|hiba| format!("nem érkezett figyelőváltozás: {hiba}"))?
    else {
        return Err("a figyelő nem mappaváltozást küldött".to_owned());
    };
    assert!(
        valtozasok.megszunt_mappak.contains(&figyelt_mappa)
            && valtozasok.megszunt_mappak.contains(&mindig_mappa),
        "a törölt befoglalt mappák nem szűntek meg: {:?}",
        valtozasok.megszunt_mappak
    );
    assert!(
        mappak.iter().all(|mappa| {
            mappa.ut != figyelt_mappa
                && mappa.ut != mindig_mappa
                && mappa
                    .fotok
                    .iter()
                    .all(|foto| foto.ut != figyelt_kep && foto.ut != mindig_kep)
        }),
        "az egyszeri szülő alatti törölt mappa visszatért"
    );
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_relativ_gyoker_figyeloje_megtartja_a_kizarasokat_662() -> Result<(), String> {
    let temp = TesztMappa::uj()?;
    let e = elrendezes(&temp)?;
    let aktualis_ut = std::env::current_dir().map_err(|hiba| hiba.to_string())?;
    let cel_ut = e.gyoker.canonicalize().map_err(|hiba| hiba.to_string())?;
    let aktualis: Vec<_> = aktualis_ut.components().collect();
    let cel: Vec<_> = cel_ut.components().collect();
    let kozos = aktualis
        .iter()
        .zip(&cel)
        .take_while(|(bal, jobb)| bal == jobb)
        .count();
    let mut relativ = PathBuf::new();
    for _ in aktualis.iter().skip(kozos) {
        relativ.push("..");
    }
    for komponens in cel.iter().skip(kozos) {
        relativ.push(komponens.as_os_str());
    }
    let kizart = relativ.join("kizart");
    let mut elozo = pr_scan::fa_beolvas_kizarasokkal(&relativ, &[]);
    assert!(
        elozo.iter().any(|mappa| mappa.ut == kizart),
        "a kizárt mappa benne van a próba induló képében"
    );
    scanlista_allapot(&e, &[], std::slice::from_ref(&e.gyoker.join("kizart")), &[])?;
    let mut emlek = FigyeloEmlek::default();
    let (ki, be) = mpsc::channel();

    assert_eq!(
        mappafigyelo_lepes(&relativ, &e.gyorstar, &mut elozo, &mut emlek, &ki),
        Some(true),
        "a relatív gyökér melletti abszolút kizárás nem váltott ki változást"
    );
    assert!(
        elozo.iter().all(|mappa| !mappa.ut.starts_with(&kizart)),
        "a relatív gyökér miatti előszűrés eldobta az abszolút kizárást"
    );
    assert!(matches!(be.try_recv(), Ok(Eredmeny::Valtozasok { .. })));
    Ok(())
}

/// Egy figyelőkör, amelynek változást kell adnia; a képtár új képeinek útjait adja.
fn valtozo_kor(
    e: &Elrendezes,
    elozo: &mut Vec<Mappa>,
    emlek: &mut FigyeloEmlek,
    ki: &mpsc::Sender<Eredmeny>,
) -> Result<HashSet<PathBuf>, String> {
    if mappafigyelo_lepes(&e.gyoker, &e.gyorstar, elozo, emlek, ki) != Some(true) {
        return Err("a figyelő nem vett észre változást".to_owned());
    }
    Ok(elozo
        .iter()
        .flat_map(|mappa| mappa.fotok.iter().map(|foto| foto.ut.clone()))
        .collect())
}

/// Az egyszeri szülő saját képei akkor is megmaradnak, ha egy almappája már figyelt és betöltött.
#[test]
fn a_figyelt_almappa_mellett_az_egyszeri_szulo_sajat_kepei_is_megmaradnak_662() -> Result<(), String>
{
    let temp = TesztMappa::uj()?;
    let e = elrendezes(&temp)?;
    let szulo = e
        .gyoker
        .parent()
        .ok_or("nincs képtárszülő")?
        .join("egyszeri-szulo");
    let figyelt_al = szulo.join("figyelt");
    let sajat = szulo.join("sajat.jpg");
    iras(&sajat, b"sajat")?;
    iras(&figyelt_al.join("regi.jpg"), b"regi")?;
    let figyelt = vec![szoveg(&figyelt_al)];
    iras(
        &e.gyorstar.join("watchedfolders.txt"),
        &pr_scan::watched::write_watched_folders(&figyelt),
    )?;
    let mut elozo = fa_beolvas_figyelt_gyokerekkel(&e.gyoker, &figyelt, &[]);
    let (ki, _be) = mpsc::channel();
    let mut emlek = FigyeloEmlek::default();

    scanlista_allapot(&e, std::slice::from_ref(&szulo), &[], &[])?;
    let elso = figyelt_al.join("elso.jpg");
    iras(&elso, b"elso")?;
    let kepek = valtozo_kor(&e, &mut elozo, &mut emlek, &ki)?;
    assert!(kepek.contains(&elso) && kepek.contains(&sajat));

    let masodik = figyelt_al.join("masodik.jpg");
    iras(&masodik, b"masodik")?;
    let kepek = valtozo_kor(&e, &mut elozo, &mut emlek, &ki)?;
    assert!(
        kepek.contains(&masodik) && kepek.contains(&sajat),
        "az egyszeri szülő saját képe a következő változásnál eltűnt"
    );
    Ok(())
}

/// A figyelt képtáron belüli egyszeri mappát a rendes bejárás követi, ahogy a PicasaPyban
/// (`library_controller_folders.py`: az egyszeri olvasás csak figyelt gyökéren kívül indul).
#[test]
fn a_keptaron_beluli_egyszeri_mappa_atnevezeset_es_uj_kepet_a_figyelo_koveti_662(
) -> Result<(), String> {
    let temp = TesztMappa::uj()?;
    let e = elrendezes(&temp)?;
    let egyszeri = e.gyoker.join("egyszeri-belul");
    let regi = egyszeri.join("regi.jpg");
    iras(&regi, b"regi")?;
    let figyelt = figyeltet_ir(&e)?;
    scanlista_allapot(&e, std::slice::from_ref(&egyszeri), &[], &[])?;
    let mut elozo = fa_beolvas_figyelt_gyokerekkel(&e.gyoker, &figyelt, &[]);
    let (ki, _be) = mpsc::channel();
    let mut emlek = FigyeloEmlek::default();

    let atnevezett = egyszeri.join("atnevezett.jpg");
    let uj_almappaban = egyszeri.join("al").join("uj.jpg");
    std::fs::rename(&regi, &atnevezett).map_err(|hiba| hiba.to_string())?;
    iras(&uj_almappaban, b"uj")?;
    let kepek = valtozo_kor(&e, &mut elozo, &mut emlek, &ki)?;
    assert!(!kepek.contains(&regi), "a régi név a képtárban maradt");
    assert!(
        kepek.contains(&atnevezett) && kepek.contains(&uj_almappaban),
        "az átnevezett vagy az új kép nem jelent meg"
    );
    Ok(())
}

/// A kiürült egyszeri mappa nem marad üres sorként, és a visszaállított képe újra megjelenik.
#[test]
fn a_kiurult_egyszeri_mappa_eltunik_es_a_visszaallitott_kepe_visszajon_662() -> Result<(), String> {
    let temp = TesztMappa::uj()?;
    let e = elrendezes(&temp)?;
    let egyszeri = e
        .gyoker
        .parent()
        .ok_or("nincs képtárszülő")?
        .join("egyszeri-ures");
    let kep = egyszeri.join("kep.jpg");
    iras(&kep, b"kep")?;
    let figyelt = figyeltet_ir(&e)?;
    scanlista_allapot(&e, std::slice::from_ref(&egyszeri), &[], &[])?;
    let gyokerek = [figyelt[0].clone(), szoveg(&egyszeri)];
    let mut elozo = fa_beolvas_figyelt_gyokerekkel(&e.gyoker, &gyokerek, &[]);
    let (ki, _be) = mpsc::channel();
    let mut emlek = FigyeloEmlek::default();

    std::fs::remove_file(&kep).map_err(|hiba| hiba.to_string())?;
    valtozo_kor(&e, &mut elozo, &mut emlek, &ki)?;
    assert!(
        elozo.iter().all(|mappa| mappa.ut != egyszeri),
        "a kiürült mappa üres sorként maradt"
    );
    iras(&kep, b"kep")?;
    assert!(valtozo_kor(&e, &mut elozo, &mut emlek, &ki)?.contains(&kep));
    Ok(())
}

/// A képtáron kívüli egyszeri mappában átnevezett kép az új nevén a képtárban marad.
#[test]
fn a_kulso_egyszeri_mappaban_atnevezett_kep_az_uj_neven_megmarad_662() -> Result<(), String> {
    let temp = TesztMappa::uj()?;
    let e = elrendezes(&temp)?;
    let egyszeri = e
        .gyoker
        .parent()
        .ok_or("nincs képtárszülő")?
        .join("egyszeri-atnevezes");
    let regi = egyszeri.join("regi.jpg");
    iras(&regi, b"regi")?;
    iras(&egyszeri.join("marad.jpg"), b"marad")?;
    let figyelt = figyeltet_ir(&e)?;
    scanlista_allapot(&e, std::slice::from_ref(&egyszeri), &[], &[])?;
    let gyokerek = [figyelt[0].clone(), szoveg(&egyszeri)];
    let mut elozo = fa_beolvas_figyelt_gyokerekkel(&e.gyoker, &gyokerek, &[]);
    let (ki, _be) = mpsc::channel();
    let mut emlek = FigyeloEmlek::default();

    let uj = egyszeri.join("uj.jpg");
    std::fs::rename(&regi, &uj).map_err(|hiba| hiba.to_string())?;
    let kepek = valtozo_kor(&e, &mut elozo, &mut emlek, &ki)?;
    assert!(!kepek.contains(&regi) && kepek.contains(&uj));
    assert!(kepek.contains(&egyszeri.join("marad.jpg")));
    Ok(())
}

/// A képtár fölötti egyszeri mappa saját képei is megmaradnak a következő változás után.
#[test]
fn a_keptar_folotti_egyszeri_mappa_sajat_kepei_megmaradnak_662() -> Result<(), String> {
    let temp = TesztMappa::uj()?;
    let e = elrendezes(&temp)?;
    let szulo = e.gyoker.parent().ok_or("nincs képtárszülő")?.to_path_buf();
    let sajat = szulo.join("sajat.jpg");
    iras(&sajat, b"sajat")?;
    let mut elozo = fa_beolvas_figyelt_gyokerekkel(&e.gyoker, &[], &[]);
    let (ki, _be) = mpsc::channel();
    let mut emlek = FigyeloEmlek::default();

    scanlista_allapot(&e, std::slice::from_ref(&szulo), &[], &[])?;
    for nev in ["elso.jpg", "masodik.jpg"] {
        let uj = e.gyoker.join("marad").join(nev);
        iras(&uj, b"uj")?;
        let kepek = valtozo_kor(&e, &mut elozo, &mut emlek, &ki)?;
        assert!(kepek.contains(&uj) && kepek.contains(&sajat), "{nev}");
    }
    Ok(())
}

/// A külső egyszeri mappába mentett kép a következő figyelt változás után is a képtárban marad.
#[test]
fn a_kulso_egyszeri_mappaba_mentett_kep_a_kovetkezo_valtozasnal_megmarad_662() -> Result<(), String>
{
    let temp = TesztMappa::uj()?;
    let e = elrendezes(&temp)?;
    let egyszeri = e
        .gyoker
        .parent()
        .ok_or("nincs képtárszülő")?
        .join("egyszeri-mentes");
    let regi = egyszeri.join("regi.jpg");
    iras(&regi, b"regi")?;
    let figyelt = figyeltet_ir(&e)?;
    scanlista_allapot(&e, std::slice::from_ref(&egyszeri), &[], &[])?;
    let gyokerek = [figyelt[0].clone(), szoveg(&egyszeri)];
    let mut elozo = fa_beolvas_figyelt_gyokerekkel(&e.gyoker, &gyokerek, &[]);
    let (ki, _be) = mpsc::channel();
    let mut emlek = FigyeloEmlek::default();

    let masolat = egyszeri.join("masolat.jpg");
    iras(&masolat, b"masolat")?;
    iras(&regi, b"felulirt tartalom")?;
    let kulso = e.kulso.join("valtozas.jpg");
    iras(&kulso, b"kulso")?;
    let kepek = valtozo_kor(&e, &mut elozo, &mut emlek, &ki)?;
    assert!(kepek.contains(&kulso) && kepek.contains(&regi));
    assert!(kepek.contains(&masolat), "a mentett másolat eltűnt");
    let meret = elozo
        .iter()
        .flat_map(|mappa| &mappa.fotok)
        .find(|foto| foto.ut == regi)
        .map(|foto| foto.meret);
    assert_eq!(meret, Some(17), "a felülírt kép adatai elavultak");
    Ok(())
}

/// Az eltávolított mappa sírköve az egész részfát kizárja, akkor is, ha egy almappája
/// külön figyelt bejegyzésként megmaradt (#1083).
#[test]
fn az_eltavolitott_mappa_figyelt_almappaja_nem_ter_vissza_1083() -> Result<(), String> {
    let temp = TesztMappa::uj()?;
    let e = elrendezes(&temp)?;
    let almappa = e.kulso.join("marad");
    let figyelt = vec![szoveg(&almappa)];
    iras(
        &e.gyorstar.join("watchedfolders.txt"),
        &pr_scan::watched::write_watched_folders(&figyelt),
    )?;
    iras(
        &e.gyorstar.join("mappakezelo_sirkovek.txt"),
        &pr_scan::watched::write_watched_folders(&[szoveg(&e.kulso)]),
    )?;
    scanlista_allapot(&e, &[], &[], &[])?;

    let beallitas = crate::munkasok::figyelt_gyokerek::indulo_beallitas(&e.gyorstar, &e.gyoker);
    let indulo = fa_beolvas_figyelt_gyokerekkel(
        &e.gyoker,
        &beallitas.befoglalo_gyokerek,
        &beallitas.kizart_gyokerek,
    );
    assert!(
        indulo.iter().all(|mappa| !mappa.ut.starts_with(&e.kulso)),
        "az induló bejárás visszahozta a sírkő részfáját"
    );

    let mut elozo = fa_beolvas_figyelt_gyokerekkel(&e.gyoker, &figyelt, &[]);
    assert!(
        elozo.iter().any(|mappa| mappa.ut == almappa),
        "a próba előfeltétele hiányzik: az almappa nincs a régi állapotban"
    );
    let (ki, be) = mpsc::channel();
    let mut emlek = FigyeloEmlek::default();
    assert_eq!(
        mappafigyelo_lepes(&e.gyoker, &e.gyorstar, &mut elozo, &mut emlek, &ki),
        Some(true),
        "a figyelőkör nem vette észre a sírkő részfájának eltűnését"
    );
    let Eredmeny::Valtozasok { mappak, .. } = be
        .try_recv()
        .map_err(|hiba| format!("nem érkezett figyelőváltozás: {hiba}"))?
    else {
        return Err("a figyelő nem mappaváltozást küldött".to_owned());
    };
    assert!(
        mappak.iter().all(|mappa| !mappa.ut.starts_with(&e.kulso)),
        "a teljes frissítés visszahozta a sírkő részfáját"
    );
    Ok(())
}
