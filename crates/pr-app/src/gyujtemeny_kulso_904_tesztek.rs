//! A #904 utolsó szelete: a képtáron kívüli (exportált) mappák gyűjtemény-műveletei a
//! valódi `Kezelo`-n, valódi egérkattintással és billentyűvel.

use super::super::*;
use super::{
    exportaltak, hibasav, lecsendesit, ATHELYEZES, REJTETT, REJTETT_NEM_HELYEZHETO, UTAZAS,
};

/// A PicasaPy mondata a megjelenítés írási hibájára (`picasapy_hu.ts`).
const MEGJELENITES_HIBA: &str = "A mappát nem sikerült újra megjeleníteni, mert a \
    .picasa.ini fájlja nem írható. A mappa rejtett marad.";

/// A képtáron kívüli mappa a megadott ini-tartalommal; a tartó és a mappa útja.
fn kulso_mappa(nev: &str, tartalom: &str) -> Result<(TesztGyorstar, PathBuf), String> {
    let tarto = TesztGyorstar::uj(nev)?;
    let ut = tarto.0.join("kulso");
    std::fs::create_dir_all(&ut).map_err(|h| h.to_string())?;
    std::fs::write(ut.join(".picasa.ini"), tartalom).map_err(|h| h.to_string())?;
    Ok((tarto, ut))
}

fn kulso_ini(ut: &Path) -> String {
    std::fs::read_to_string(ut.join(".picasa.ini")).unwrap_or_default()
}

/// A mappák nyilvántartott exportcélok, ahogy az exportálás után állnak.
fn exportalt_regisztral(gyorstar: &Path, utak: &[PathBuf]) -> Eredmeny904 {
    let lista = utak
        .iter()
        .map(|ut| {
            ut.to_string_lossy()
                .replace('%', "%25")
                .replace('|', "%7C")
                .replace(' ', "%20")
        })
        .collect::<Vec<_>>()
        .join("|");
    crate::beallitas_tar::kiir(
        gyorstar,
        &[(
            "export/exportedfolders",
            crate::mappalista_nezet::TaroltErtek::Szoveg(lista),
        )],
    )
}

/// Az exportált sor besorolása a felületen, üresen, ha még nem érkezett meg.
fn exportalt_kategoria(p: &Proba) -> String {
    p.app
        .global::<ProjektAllapot>()
        .get_mappak()
        .iter()
        .next()
        .map(|sor| sor.kategoria.to_string())
        .unwrap_or_default()
}

/// Jobb kattintás az egyetlen exportált soron; a menü a besorolás háttérolvasása után nyílik.
/// Az exportált sorok a Mappák fejléce fölött állnak, soronként 22 egység.
fn exportalt_menut_nyit(p: &mut Proba, vart: &str) -> Eredmeny904 {
    let y = p.app.get_mappafejlec_y() - 11.0;
    p.menusorok.borrow_mut().clear();
    p.kattint((60.0, y), PointerEventButton::Right);
    p.var("a külső mappa menüje", |p| p.menusor(vart).is_ok())
}

/// A menü megnyitása, majd a menüútvonal tételein bal kattintás. Az utolsó után nem várunk:
/// az üzenet 8 másodperc után magától eltűnik.
fn exportalt_menubol(p: &mut Proba, utvonal: &[&str]) -> Eredmeny904 {
    let elso = utvonal.first().copied().ok_or("üres menüútvonal")?;
    exportalt_menut_nyit(p, elso)?;
    for (i, felirat) in utvonal.iter().enumerate() {
        if i > 0 {
            lecsendesit(p);
        }
        let tetel = p.menusor(felirat)?;
        p.kattint(tetel, PointerEventButton::Left);
    }
    Ok(())
}

#[test]
fn gyujtemeny_904k_a_rejtett_kulso_mappa_uj_gyujtemenybe_sem_helyezheto() -> Eredmeny904 {
    let gyoker = keptar("904k-rejtett", [Some(UTAZAS), None])?;
    let gyorstar = TesztGyorstar::uj("904k-rejtett-adat")?;
    let (_tarto, kulso) = kulso_mappa("904k-rejtett-kulso", REJTETT)?;
    exportalt_regisztral(&gyorstar.0, std::slice::from_ref(&kulso))?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0)?;
    proba.var("a rejtett külső mappa sora és besorolása", |p| {
        exportaltak(p) == ["kulso"] && exportalt_kategoria(p) == "Hidden Folders"
    })?;
    lecsendesit(&mut proba);

    // a többi áthelyezés elutasítja, és az Új gyűjtemény is
    exportalt_menubol(&mut proba, &[ATHELYEZES, "Utazás"])?;
    proba.var("az elutasítás üzenete", |p| {
        hibasav(p) == REJTETT_NEM_HELYEZHETO
    })?;
    assert_eq!(kulso_ini(&kulso), REJTETT);

    proba.app.global::<HibasavAllapot>().set_szoveg("".into());
    exportalt_menubol(&mut proba, &[ATHELYEZES, "Új gyűjtemény…"])?;
    lecsendesit(&mut proba);
    assert_eq!(proba.parbeszed(), GyujtemenyParbeszedFajta::Uj);
    proba.gepel("Titkos");
    proba.billentyu(Key::Return.into());
    proba.var("az elutasítás üzenete", |p| {
        hibasav(p) == REJTETT_NEM_HELYEZHETO
    })?;
    lecsendesit(&mut proba);
    assert_eq!(kulso_ini(&kulso), REJTETT);
    // a gyűjtemény létrejön, üresen, ahogy a PicasaPy-ban a listában álló mappánál is
    assert!(proba.sorok().contains(&"#Titkos (0)".to_owned()));
    Ok(())
}

#[test]
fn gyujtemeny_904k_az_atnevezes_es_a_torles_a_kulso_mappat_is_eleri() -> Eredmeny904 {
    let gyoker = keptar("904k-atnevez", [Some(UTAZAS), None])?;
    let gyorstar = TesztGyorstar::uj("904k-atnevez-adat")?;
    let (_tarto, kulso) = kulso_mappa("904k-atnevez-kulso", UTAZAS)?;
    exportalt_regisztral(&gyorstar.0, std::slice::from_ref(&kulso))?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0)?;
    proba.var("a külső mappa sora és besorolása", |p| {
        exportaltak(p) == ["kulso"] && exportalt_kategoria(p) == "Utazás"
    })?;
    lecsendesit(&mut proba);

    proba.menubol("collection", "Utazás", &["Gyűjtemény átnevezése..."])?;
    assert_eq!(proba.parbeszed(), GyujtemenyParbeszedFajta::Atnevezes);
    proba.mindent_kijelol();
    proba.gepel("Nyár");
    proba.billentyu(Key::Return.into());
    let kulso_ut = kulso.clone();
    proba.var("a külső mappa átnevezett besorolása", move |p| {
        kulso_ini(&kulso_ut).contains("P2category=Nyár")
            && exportalt_kategoria(p) == "Nyár"
            && p.sorok().contains(&"#Nyár (1)".to_owned())
    })?;
    assert!(ini(&gyoker.0, "2025-tel").contains("P2category=Nyár"));
    lecsendesit(&mut proba);

    proba.menubol("collection", "Nyár", &["Gyűjtemény eltávolítása"])?;
    proba.kattint(
        proba.torles_pontja(IGEN.0, IGEN.1),
        PointerEventButton::Left,
    );
    let kulso_ut = kulso.clone();
    proba.var("a külső mappa a Mappákba kerül", move |p| {
        kulso_ini(&kulso_ut).contains("P2category=Folders on Disk") && p.gyujtemenyek().is_empty()
    })?;
    assert!(ini(&gyoker.0, "2025-tel").contains("P2category=Folders on Disk"));
    Ok(())
}

#[test]
fn gyujtemeny_904k_a_megjelenites_irasi_hibaja_a_picasapy_mondata() -> Eredmeny904 {
    let gyoker = keptar("904k-megjelenites", [None, None])?;
    let gyorstar = TesztGyorstar::uj("904k-megjelenites-adat")?;
    let (_tarto, kulso) = kulso_mappa("904k-megjelenites-kulso", REJTETT)?;
    exportalt_regisztral(&gyorstar.0, std::slice::from_ref(&kulso))?;
    let mut proba = Proba::indit(&gyoker.0, &gyorstar.0)?;
    proba.var("a rejtett külső mappa sora", |p| {
        exportaltak(p) == ["kulso"] && exportalt_kategoria(p) == "Hidden Folders"
    })?;
    lecsendesit(&mut proba);

    exportalt_menut_nyit(&mut proba, "Mappa megjelenítése")?;
    // a nyitott menü mellett a `.picasa.ini` helyére mappa kerül: nem írható lemezre
    std::fs::remove_file(kulso.join(".picasa.ini")).map_err(|h| h.to_string())?;
    std::fs::create_dir(kulso.join(".picasa.ini")).map_err(|h| h.to_string())?;
    proba.app.global::<HibasavAllapot>().set_szoveg("".into());
    proba.kattint(
        proba.menusor("Mappa megjelenítése")?,
        PointerEventButton::Left,
    );
    proba.var("a PicasaPy mondata a nyers hiba helyett", |p| {
        hibasav(p) == MEGJELENITES_HIBA
    })?;
    lecsendesit(&mut proba);
    // a mappa rejtett marad, a sora is azt mutatja
    assert_eq!(exportalt_kategoria(&proba), "Hidden Folders");
    Ok(())
}
