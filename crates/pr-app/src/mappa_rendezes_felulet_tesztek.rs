use super::*;

#[path = "mappa_rendezes_nezet_tesztek.rs"]
mod nezet;

pub(super) fn ideiglenes_mappa(nev: &str) -> Result<PathBuf, String> {
    let mappa = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../.tmp")
        .join(format!("picarust-935-{nev}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&mappa);
    std::fs::create_dir_all(&mappa).map_err(|h| h.to_string())?;
    Ok(mappa)
}

fn sor(mappa: &Path, nev: &str, meret: u64, befagyasztott: i128) -> IndexeltAdat {
    IndexeltAdat {
        ut: mappa.join(nev),
        felveteli_datum: None,
        befagyasztott_ido_ns: befagyasztott,
        atlagos_szin: None,
        meret,
        mtime_ns: befagyasztott,
    }
}

fn ini_sorrend(mappa: &Path) -> Vec<String> {
    let mut parok: Vec<(f64, String)> = ini_helyek(mappa)
        .into_iter()
        .map(|((_, nev), hely)| (hely, nev))
        .collect();
    parok.sort_by(|bal, jobb| bal.0.total_cmp(&jobb.0));
    parok.into_iter().map(|(_, nev)| nev).collect()
}

fn ujraolvasott(mappa: &Path) -> Vec<String> {
    let nev = |f: &pr_scan::Foto| f.ut.file_name().map(|n| n.to_string_lossy().into_owned());
    // A mappaolvasás kihagyja a gyorsítótárat, így közvetlenül az ini-t méri.
    pr_scan::mappa_beolvas(mappa)
        .fotok
        .iter()
        .filter_map(nev)
        .collect()
}

fn e<T>(eredmeny: Result<T, impl std::fmt::Display>) -> Result<T, String> {
    eredmeny.map_err(|h| h.to_string())
}

#[test]
fn a_rendezesi_hiba_uzenete_a_picasapy_szovege_pontosan() {
    let mappa = Path::new("képtár").join("utazás");
    assert_eq!(
        hiba_uzenet(&mappa, "mérési hiba"),
        format!(
            "A mappa sorrendje nem menthető ({}): mérési hiba",
            mappa.display()
        )
    );
}

#[test]
fn a_picasapyval_mert_sorok_minden_modra() -> Result<(), String> {
    let mappa = ideiglenes_mappa("mert")?;
    let mut sorok = vec![
        sor(&mappa, "á2.jpg", 100, 0),
        sor(&mappa, "a10.jpg", 100, 0),
        sor(&mappa, "A2.jpg", 100, 0),
        sor(&mappa, "ő1.jpg", 50, 1_700_000_000_123_456_000),
        sor(&mappa, "b.jpg", 50, 0),
    ];
    for index in [0, 1, 2] {
        sorok[index].felveteli_datum = Some("2024-01-01T10:00:00".to_owned());
    }
    sorok[3].felveteli_datum = Some("2023-01-01T10:00:00".to_owned());
    sorok[4].felveteli_datum = Some("2023-01-01T10:00:00".to_owned());
    for nev in ["á2.jpg", "a10.jpg", "A2.jpg", "ő1.jpg", "b.jpg"] {
        std::fs::write(mappa.join(nev), b"x").map_err(|h| h.to_string())?;
    }
    // a várt érték a helyi eltolásból készül, időzónától függetlenül
    let helyi_mp = 1_700_000_000 + crate::exportalas::metaadat::helyi_eltolas(1_700_000_000);
    let vart =
        crate::oldalsav::iso_datum_ns(i128::from(helyi_mp) * 1_000_000_000).ok_or("nincs dátum")?;
    let mut mtime_kulcs = sorok[3].clone();
    mtime_kulcs.felveteli_datum = None;
    assert_eq!(datum_kulcs(&mtime_kulcs), format!("{vart}.123456"));
    let mut kerekitett = mtime_kulcs;
    kerekitett.befagyasztott_ido_ns = 1_700_000_000_123_456_789;
    assert!(datum_kulcs(&kerekitett).ends_with(".123457"));
    kerekitett.befagyasztott_ido_ns = 1_700_000_000_999_999_500;
    let vart = crate::oldalsav::iso_datum_ns(i128::from(helyi_mp + 1) * 1_000_000_000)
        .ok_or("nincs dátum")?;
    assert_eq!(datum_kulcs(&kerekitett), vart);
    // a várt sorok a futtatott PicasaPy kimenetéből valók (#935)
    let vart: [(&str, [&str; 5]); 3] = [
        ("date", ["ő1.jpg", "b.jpg", "á2.jpg", "A2.jpg", "a10.jpg"]),
        ("name", ["á2.jpg", "ő1.jpg", "A2.jpg", "a10.jpg", "b.jpg"]),
        ("size", ["b.jpg", "ő1.jpg", "A2.jpg", "a10.jpg", "á2.jpg"]),
    ];
    for (mod_ertek, sorrend) in vart {
        assert!(rendezes_es_iras(&mappa, mod_ertek, &sorok)?);
        assert_eq!(ini_sorrend(&mappa), sorrend, "{mod_ertek}");
        assert_eq!(ujraolvasott(&mappa), sorrend, "{mod_ertek} újraolvasva");
    }
    let ini = "[á2.jpg]\npriority=2.0\n[a10.jpg]\npriority=1.0\n";
    std::fs::write(mappa.join(".picasa.ini"), ini).map_err(|h| h.to_string())?;
    assert!(rendezes_es_iras(&mappa, "priority", &sorok)?);
    assert_eq!(
        ini_sorrend(&mappa).join(","),
        "a10.jpg,á2.jpg,A2.jpg,b.jpg,ő1.jpg"
    );
    assert!(rendezes_es_iras(&mappa, "reverse", &sorok)?);
    assert_eq!(
        ini_sorrend(&mappa).join(","),
        "ő1.jpg,b.jpg,A2.jpg,á2.jpg,a10.jpg"
    );
    assert!(
        mappa.join(".picasa.ini.bak").is_file(),
        "hiányzik a .bak fájl"
    );
    let par_mappa = ideiglenes_mappa("par")?;
    for nev in ["a10.jpg", "a2.jpg"] {
        std::fs::write(par_mappa.join(nev), b"x").map_err(|h| h.to_string())?;
    }
    let mut par: Vec<_> = ["a10.jpg", "a2.jpg"]
        .iter()
        .map(|n| sor(&par_mappa, n, 1, 0))
        .collect();
    for sor in &mut par {
        sor.felveteli_datum = Some("2024-01-01T10:00:00".to_owned());
    }
    assert!(rendezes_es_iras(&par_mappa, "date", &par)?);
    assert_eq!(ini_sorrend(&par_mappa), ["a2.jpg", "a10.jpg"]);
    // A PicasaPy az indexelt képeket rendezi; más lemezfájl nem akadály (#935).
    std::fs::write(mappa.join("uj.jpg"), b"x").map_err(|h| h.to_string())?;
    assert!(rendezes_es_iras(&mappa, "name", &sorok)?);
    assert_eq!(
        ini_sorrend(&mappa).join(","),
        "á2.jpg,ő1.jpg,A2.jpg,a10.jpg,b.jpg"
    );
    Ok(())
}

#[cfg(unix)]
#[test]
fn irasvedett_mappaban_a_rendezes_hibat_ad() -> Result<(), String> {
    // a rendszergazdát (a Colab-tesztsort) a jogosultság nem állítja meg, ezért a .bak helyén
    // mappa is áll: arra fájl senkinek nem nevezhető

    use std::os::unix::fs::PermissionsExt;
    let mappa = ideiglenes_mappa("irasvedett")?;
    for nev in ["a.jpg", "b.jpg"] {
        std::fs::write(mappa.join(nev), b"x").map_err(|h| h.to_string())?;
    }
    let ini = "[b.jpg]\npriority=1.0\n";
    std::fs::write(mappa.join(".picasa.ini"), ini).map_err(|h| h.to_string())?;
    let sorok = [sor(&mappa, "a.jpg", 1, 0), sor(&mappa, "b.jpg", 1, 0)];
    std::fs::create_dir(mappa.join(".picasa.ini.bak")).map_err(|h| h.to_string())?;
    let ido = || std::fs::metadata(mappa.join("a.jpg")).and_then(|m| m.modified());
    let elotte = e(ido())?;
    let jog = |ertek| std::fs::set_permissions(&mappa, std::fs::Permissions::from_mode(ertek));
    e(jog(0o555))?;
    let eredmeny = rendezes_es_iras(&mappa, "name", &sorok);
    e(jog(0o755))?;
    assert!(eredmeny.is_err(), "{eredmeny:?}");
    assert_eq!(e(std::fs::read_to_string(mappa.join(".picasa.ini")))?, ini);
    assert_eq!(e(ido())?, elotte, "sikertelen írás után a kép ideje marad");
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_linkelt_kep_a_bejarassal_bekerul_a_rendezesbe() -> Result<(), String> {
    // a PicasaPy a linkelt képet is rendezi; a valódi bejárás és index útja méri (#935)
    let mappa = ideiglenes_mappa("linkelt")?;
    let gyorstar = ideiglenes_mappa("linkelt-gyorstar")?;
    let kinti = ideiglenes_mappa("linkelt-kinti")?;
    std::fs::write(mappa.join("b.jpg"), b"x").map_err(|h| h.to_string())?;
    std::fs::write(kinti.join("eredeti.jpg"), b"x").map_err(|h| h.to_string())?;
    std::os::unix::fs::symlink(
        e(kinti.join("eredeti.jpg").canonicalize())?,
        mappa.join("a.jpg"),
    )
    .map_err(|h| h.to_string())?;
    let index_ut = gyorstar.join(crate::munkasok::INDEX_FAJL);
    e(pr_index::Index::megnyit(&index_ut)
        .and_then(|mut index| index.frissit(&pr_scan::fa_beolvas(&mappa))))?;
    let sorok = index_sorok(&gyorstar, &mappa)?;
    assert!(rendezes_es_iras(&mappa, "reverse", &sorok)?);
    assert_eq!(ini_sorrend(&mappa), ["b.jpg", "a.jpg"]);
    Ok(())
}

#[test]
fn a_mappa_sorrend_ujrainditas_utan_is_visszaolvashato() -> Result<(), String> {
    const KULCS: &str = "PICARUST_935_FRISS_FOLYAMAT_MAPPA";
    const GYORSTAR_KULCS: &str = "PICARUST_935_FRISS_FOLYAMAT_GYORSTAR";
    const JEL: &str = ".lefutott";
    if let Some(mappa) = std::env::var_os(KULCS) {
        let mappa = PathBuf::from(mappa);
        let gyorstar = std::env::var_os(GYORSTAR_KULCS)
            .map(PathBuf::from)
            .ok_or("az új folyamat nem kapta meg a gyorstár útját")?;
        let index = e(pr_index::Index::megnyit(
            &gyorstar.join(crate::munkasok::INDEX_FAJL),
        ))?;
        assert_eq!(e(index.mappa_rendezesi_index(&mappa))?.len(), 2);
        let nev = |foto: &pr_scan::Foto| {
            foto.ut
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
        };
        let mappak = pr_scan::fa_beolvas(&mappa);
        let sor = mappak
            .first()
            .ok_or("új folyamatban nincs beolvasott mappa")?;
        assert_eq!(
            sor.fotok.iter().filter_map(nev).collect::<Vec<_>>(),
            ["b.jpg", "a.jpg"]
        );
        std::fs::write(mappa.join(JEL), b"").map_err(|h| h.to_string())?;
        return Ok(());
    }

    let mappa = ideiglenes_mappa("ujrainditas")?;
    let gyorstar = mappa
        .parent()
        .ok_or("nincs a mappa szülője")?
        .join("ujrainditas-gyorstar");
    for nev in ["a.jpg", "b.jpg"] {
        std::fs::write(mappa.join(nev), b"x").map_err(|h| h.to_string())?;
    }
    std::fs::create_dir_all(&gyorstar).map_err(|h| h.to_string())?;
    let mut index = e(pr_index::Index::megnyit(
        &gyorstar.join(crate::munkasok::INDEX_FAJL),
    ))?;
    e(index.frissit(&[pr_scan::mappa_beolvas(&mappa)]))?;
    drop(index);
    let sorok = vec![sor(&mappa, "a.jpg", 1, 0), sor(&mappa, "b.jpg", 1, 0)];
    assert!(rendezes_es_iras_erintessel(
        &mappa, "reverse", &sorok, false
    )?);
    let program = std::env::current_exe().map_err(|h| h.to_string())?;
    let status = std::process::Command::new(program)
            .env(KULCS, &mappa)
            .env(GYORSTAR_KULCS, &gyorstar)
            .args([
                "--exact",
                "felulet::mappa_rendezes_felulet::tesztek::a_mappa_sorrend_ujrainditas_utan_is_visszaolvashato",
            ])
            .status()
            .map_err(|h| h.to_string())?;
    if !status.success() {
        return Err(format!(
            "az új folyamat nem olvasta vissza a sorrendet: {status}"
        ));
    }
    // a nulla próbát futtató folyamat is sikeres, ezért a jele is kell
    if !mappa.join(JEL).is_file() {
        return Err("az új folyamatban nem futott le a próba".to_owned());
    }
    Ok(())
}

#[test]
fn a_szin_sorrend_az_ini_fajlba_kerul_es_nyersnel_nem_ir() -> Result<(), String> {
    let mappa = ideiglenes_mappa("szin")?;
    let kepek: [(&str, [u8; 3], [u8; 3]); 4] = [
        ("kek.png", [0, 0, 255], [0, 255, 255]),
        ("piros.png", [255, 0, 0], [255, 128, 0]),
        ("narancs2.png", [255, 255, 0], [0, 255, 0]),
        ("narancs1.png", [255, 128, 0], [255, 255, 0]),
    ];
    let mut sorok = Vec::new();
    for (index, (nev, bal, jobb)) in kepek.iter().enumerate() {
        let kep =
            image::RgbImage::from_fn(4, 4, |x, _| image::Rgb(if x < 2 { *bal } else { *jobb }));
        kep.save(mappa.join(nev)).map_err(|h| h.to_string())?;
        let mut sor = sor(&mappa, nev, 10, index as i128 + 1);
        sor.atlagos_szin = crate::munkasok::szinindex::atlagos_szin_a_fajlbol(&sor.ut);
        sorok.push(sor);
    }
    assert_eq!(
        sorok[1].atlagos_szin,
        Some((255 << 24) | (255 << 16) | (64 << 8))
    );
    assert!(rendezes_es_iras(&mappa, "color", &sorok)?);
    assert_eq!(
        ini_sorrend(&mappa).join(","),
        "piros.png,narancs1.png,narancs2.png,kek.png"
    );
    assert_eq!(ujraolvasott(&mappa), ini_sorrend(&mappa));
    // nyers kép a valódi index adatúton: nem kap átlagos színt (#935)
    std::fs::write(mappa.join("nyers.cr2"), b"x").map_err(|h| h.to_string())?;
    let gyorstar = mappa.join("gyorstar");
    std::fs::create_dir_all(&gyorstar).map_err(|h| h.to_string())?;
    let mut index = e(pr_index::Index::megnyit(
        &gyorstar.join(crate::munkasok::INDEX_FAJL),
    ))?;
    e(index.frissit(&[pr_scan::mappa_beolvas(&mappa)]))?;
    let jeloltek = e(index.szinindex_jeloltek())?;
    let tokenek: Vec<_> = jeloltek
        .iter()
        .cloned()
        .map(|k| (k, vec!["red".into()]))
        .collect();
    e(index.szintokeneket_tarol(&tokenek))?;
    let png = |kep: &pr_index::KepSor| kep.ut.extension().is_some_and(|k| k == "png");
    let szinek: Vec<_> = jeloltek
        .into_iter()
        .filter(png)
        .map(|k| (k, 0xff00_0000))
        .collect();
    e(index.atlagos_szineket_tarol(&szinek))?;
    assert!(e(index.atlagos_szin_jeloltek())?.is_empty());
    drop(index);
    let index_sorok = index_sorok(&gyorstar, &mappa)?;
    assert!(!rendezes_es_iras(&mappa, "color", &index_sorok)?);
    assert_eq!(
        ini_sorrend(&mappa).join(","),
        "piros.png,narancs1.png,narancs2.png,kek.png"
    );
    Ok(())
}

#[test]
fn a_cel_es_a_tetelek_modja() {
    let album = Some(("album".into(), "x".into()));
    assert_eq!(
        cel_valasztas(album, "/kepek").as_deref(),
        Some(Path::new("/kepek"))
    );
    assert_eq!(
        cel_valasztas(None, "/kepek").as_deref(),
        Some(Path::new("/kepek"))
    );
    let mappa = Some(("folder".into(), "/masik".into()));
    assert_eq!(
        cel_valasztas(mappa, "/kepek").as_deref(),
        Some(Path::new("/masik"))
    );
    assert_eq!(cel_valasztas(None, ""), None);
    for (azonosito, vart) in [
        ("folderMenuSortByName", ("name", true)),
        ("folderMenuSortByDate", ("date", true)),
        ("folderMenuSortBySize", ("size", true)),
        ("folderMenuSortByColor", ("color", true)),
        ("folderMenuSortByPriority", ("priority", true)),
        ("folderMenuSortReverse", ("reverse", true)),
        ("menuFolderSortByDate", ("date", false)),
        ("menuFolderSortByName", ("name", false)),
        ("menuFolderSortBySize", ("size", false)),
        ("menuFolderSortReverse", ("reverse", false)),
    ] {
        assert_eq!(tetel_modja(azonosito), Some(vart), "{azonosito}");
        // a bekötés közös próbája: minden pont parancsot ad (#935)
        assert_eq!(
            crate::menusor_felulet::tetel_parancsa(azonosito),
            Some(crate::menusor_felulet::Parancs::MappaRendezes(
                vart.0, vart.1
            )),
            "{azonosito}"
        );
    }
    assert_eq!(tetel_modja("menuFolderSortByChanged"), None);
}

#[test]
fn a_forditott_a_racsban_latott_sorrendet_forditja() -> Result<(), String> {
    // tárolt hely nélkül a rács a PicasaPy névsorát mutatja: a, B, c (#935)
    let kepek = ["B.jpg", "a.jpg", "c.jpg"];
    let (mut proba, mappa) = nezet::valodi_racs("forditott", &kepek, None)?;
    assert_eq!(racs_nevek(&proba), ["a.jpg", "B.jpg", "c.jpg"]);
    nezet::rendezz(&mut proba, &mappa, "reverse")?;
    assert_eq!(racs_nevek(&proba), ["c.jpg", "B.jpg", "a.jpg"]);
    assert_eq!(ini_sorrend(&mappa), ["c.jpg", "B.jpg", "a.jpg"]);
    assert_eq!(ujraolvasott(&mappa), ["c.jpg", "B.jpg", "a.jpg"]);
    Ok(())
}

#[test]
fn a_szokozos_priority_a_rendezoben_is_hely() -> Result<(), String> {
    let mappa = ideiglenes_mappa("szokoz")?;
    for nev in ["a.jpg", "b.jpg", "c.jpg"] {
        std::fs::write(mappa.join(nev), b"x").map_err(|h| h.to_string())?;
    }
    let sorok: Vec<_> = ["a.jpg", "b.jpg", "c.jpg"]
        .iter()
        .map(|nev| sor(&mappa, nev, 1, 1))
        .collect();
    // szóköz az érték előtt, a kulcs körül, illetve a sor végén
    let ini = "[a.jpg]\npriority= 2.0\n[b.jpg]\npriority = 1.0\n[c.jpg]\npriority=3.0 \n";
    for (mod_ertek, vart) in [
        ("priority", ["b.jpg", "a.jpg", "c.jpg"]),
        ("reverse", ["c.jpg", "a.jpg", "b.jpg"]),
    ] {
        std::fs::write(mappa.join(".picasa.ini"), ini).map_err(|h| h.to_string())?;
        assert!(rendezes_es_iras(&mappa, mod_ertek, &sorok)?);
        assert_eq!(ini_sorrend(&mappa), vart, "{mod_ertek}");
        assert_eq!(ujraolvasott(&mappa), vart, "{mod_ertek} újraolvasva");
    }
    Ok(())
}

#[test]
fn exif_nelkuli_kep_datum_szerint_a_fajlido_helyen_all() -> Result<(), String> {
    // a várt sor a PicasaPy futtatásából való (tests/mappa_rendezes_picasapy_935.py)
    let mappa = ideiglenes_mappa("vegyes-datum")?;
    for nev in ["a.jpg", "b.jpg", "c.jpg"] {
        std::fs::write(mappa.join(nev), b"x").map_err(|h| h.to_string())?;
    }
    let exif = |nev: &str, datum: &str, masodperc: i128| IndexeltAdat {
        felveteli_datum: Some(datum.to_owned()),
        ..sor(&mappa, nev, 1, masodperc * 1_000_000_000)
    };
    let sorok = [
        exif("a.jpg", "2024-01-01T10:00:00", 1_577_880_000),
        exif("b.jpg", "2023-01-01T10:00:00", 1_735_732_800),
        sor(&mappa, "c.jpg", 1, 1_686_830_400 * 1_000_000_000),
    ];
    assert!(rendezes_es_iras(&mappa, "date", &sorok)?);
    assert_eq!(ini_sorrend(&mappa), ["b.jpg", "c.jpg", "a.jpg"]);
    Ok(())
}

#[test]
fn a_hianyzo_kep_a_rendezett_listaban_is_a_helyen_marad() -> Result<(), String> {
    // a pillanatnyilag nem olvasható vagy linkelt képet a PicasaPy a helyén tartja
    let mappa = ideiglenes_mappa("hianyzo")?;
    for nev in ["a.jpg", "c.jpg"] {
        std::fs::write(mappa.join(nev), b"x").map_err(|h| h.to_string())?;
    }
    let sorok: Vec<_> = ["a.jpg", "b.jpg", "c.jpg"]
        .iter()
        .map(|nev| sor(&mappa, nev, 1, 1))
        .collect();
    assert!(rendezes_es_iras(&mappa, "reverse", &sorok)?);
    let nevek: Vec<String> = ini_sorrendben(&mappa, &sorok)
        .fotok
        .iter()
        .filter_map(|foto| foto.ut.file_name())
        .map(|nev| nev.to_string_lossy().into_owned())
        .collect();
    assert_eq!(nevek, ["c.jpg", "b.jpg", "a.jpg"]);
    Ok(())
}

fn racs_nevek(proba: &crate::felulet::racs_tesztek::Proba) -> Vec<String> {
    let modell = &proba.kezelo.modell;
    let idk: Vec<usize> = (0..modell.row_count())
        .filter_map(|sor| modell.row_data(sor))
        .flat_map(|sor| (0..sor.cellak.row_count()).filter_map(move |c| sor.cellak.row_data(c)))
        .filter_map(|cella| usize::try_from(cella.id).ok())
        .collect();
    let allapot = proba.kezelo.allapot.borrow();
    idk.into_iter()
        .filter_map(|id| allapot.fotok.get(id))
        .filter_map(|f| f.ut.file_name().map(|n| n.to_string_lossy().into_owned()))
        .collect()
}

fn forditott_mappa() -> crate::munkasok::Mappa {
    album_mappa((0..6).rev())
}

fn album_mappa(sorszamok: impl IntoIterator<Item = usize>) -> crate::munkasok::Mappa {
    crate::munkasok::Mappa {
        ut: PathBuf::from("album"),
        nev: "album".to_string(),
        fotok: sorszamok
            .into_iter()
            .map(|index| crate::munkasok::Foto {
                ut: PathBuf::from(format!("album/{index}.jpg")),
                meret: 1,
                mtime_ns: 0,
            })
            .collect(),
    }
}

/// Olvasatlan volt-e a mappa; a lekérdezés a jelölést törli.
fn olvasatlan(proba: &crate::felulet::racs_tesztek::Proba, mappa: &str) -> bool {
    let mut oldalsav = proba.kezelo.oldalsav_kezelo.borrow_mut();
    oldalsav.modell.megnyitva(mappa).is_some()
}

#[test]
fn a_rendezes_kesz_a_kirajzolt_racsot_es_a_szerkesztot_koveti() -> Result<(), String> {
    let mut proba = crate::felulet::racs_tesztek::Proba::uj(680)?;
    proba.kezelo.kijeloles.kattintas(1, false, false, None);
    proba.kezelo.kijeloles.kattintas(3, true, false, None);
    proba
        .kezelo
        .szerkeszto
        .borrow_mut()
        .kep_id_frissitese(Some(2));
    proba.app.set_nezo_nyitva(true);
    proba
        .kezelo
        .allapot
        .borrow_mut()
        .megnyit(2)
        .ok_or("a nézett kép nem nyitható meg")?;
    proba.app.set_nezo_cim("album/2.jpg".into());
    crate::felulet::nezo_felulet::filmszalag_frissites(&proba.app, &proba.kezelo.allapot);
    rendezes_kesz(&mut proba.kezelo, &proba.app, forditott_mappa());
    assert_eq!(
        racs_nevek(&proba).join(","),
        "5.jpg,4.jpg,3.jpg,2.jpg,1.jpg,0.jpg"
    );
    assert_eq!(proba.app.get_nezo_cim(), "album/2.jpg");
    let filmszalag = proba.app.get_nezo_filmszalag();
    let filmszalag_uts: Vec<String> = (0..filmszalag.row_count())
        .filter_map(|sor| filmszalag.row_data(sor))
        .filter(|cella| cella.id >= 0)
        .map(|cella| cella.ut.to_string())
        .collect();
    assert_eq!(
        filmszalag_uts,
        (0..=5)
            .rev()
            .map(|index| format!("album/{index}.jpg"))
            .collect::<Vec<_>>()
    );
    let kozep = (0..filmszalag.row_count())
        .filter_map(|sor| filmszalag.row_data(sor))
        .find(|cella| cella.aktualis)
        .ok_or("nincs kijelölt filmszalagkép")?;
    assert_eq!(kozep.id, 3);
    assert_eq!(
        proba.kezelo.allapot.borrow().fotok[kozep.id as usize].ut,
        PathBuf::from("album/2.jpg")
    );
    let kovetkezo = proba
        .kezelo
        .allapot
        .borrow()
        .nezo_szomszed(1)
        .ok_or("nincs következő kép")?;
    assert_eq!(
        proba.kezelo.allapot.borrow().fotok[kovetkezo].ut,
        PathBuf::from("album/1.jpg")
    );
    // a kijelölés, a kurzor és a szerkesztő követ; a horgony marad (#935)
    let allapot = proba.kezelo.allapot.borrow();
    let kijelolt = proba.kezelo.kijeloles.kijelolt();
    assert_eq!(kijelolt.len(), 2);
    let kijelolt_utak: Vec<_> = kijelolt.iter().map(|id| &allapot.fotok[*id].ut).collect();
    assert!(kijelolt_utak.contains(&&PathBuf::from("album/1.jpg")));
    assert!(kijelolt_utak.contains(&&PathBuf::from("album/3.jpg")));
    let kurzor = proba.kezelo.kijeloles.kurzor().ok_or("nincs kurzor")?;
    assert_eq!(allapot.fotok[kurzor].ut, PathBuf::from("album/3.jpg"));
    assert_eq!(proba.kezelo.kijeloles.horgony(), Some(3));
    drop(allapot);
    // Shift kattintás a megőrzött horgonytól jelöl ki tartományt (#935)
    proba.kezelo.kijeloles.kattintas(0, false, true, None);
    assert_eq!(proba.kezelo.kijeloles.kijelolt(), [0, 1, 2, 3]);
    let allapot = proba.kezelo.allapot.borrow();
    let szerkeszto_id = proba
        .kezelo
        .szerkeszto
        .borrow()
        .kep_id()
        .ok_or("nincs kép")?;
    assert_eq!(
        allapot.fotok[szerkeszto_id].ut,
        PathBuf::from("album/2.jpg")
    );
    Ok(())
}

#[test]
fn betoltes_kozben_a_sorban_allo_mappa_sem_marad_ki() -> Result<(), String> {
    // a sorban álló mappa a sorában marad, onnan kerül a rácsba, és nem lesz olvasatlan
    let mut proba = crate::felulet::racs_tesztek::Proba::uj(680)?;
    let foto = crate::munkasok::Foto {
        ut: PathBuf::from("sorban/9.jpg"),
        meret: 1,
        mtime_ns: 0,
    };
    let sorban = crate::munkasok::Mappa {
        ut: PathBuf::from("sorban"),
        nev: "sorban".to_string(),
        fotok: vec![foto],
    };
    proba
        .kezelo
        .mappa_sor
        .push_back(crate::felulet::felulet_indulo::UtemezettMappa::uj(sorban));
    rendezes_kesz(&mut proba.kezelo, &proba.app, forditott_mappa());
    assert!(!olvasatlan(&proba, "sorban"), "a sorban álló mappa új lett");
    proba.kezelo.kepernyokep_utem(&proba.app);
    let nevek = racs_nevek(&proba).join(",");
    assert!(
        nevek.contains("5.jpg") && nevek.contains("9.jpg"),
        "{nevek}"
    );
    Ok(())
}

#[test]
fn a_felig_betoltott_mappa_rendezese_nem_jelol_es_nem_kettoz() -> Result<(), String> {
    // a mappa két utolsó képe még a betöltés sorában áll
    let mut proba = crate::felulet::racs_tesztek::Proba::uj(680)?;
    proba
        .kezelo
        .mappa_sor
        .push_back(crate::felulet::felulet_indulo::UtemezettMappa {
            mappa: album_mappa([6, 7]),
            teljes_kep_db: 8,
        });
    rendezes_kesz(&mut proba.kezelo, &proba.app, album_mappa((0..8).rev()));
    assert_eq!(
        racs_nevek(&proba).join(","),
        "7.jpg,6.jpg,5.jpg,4.jpg,3.jpg,2.jpg"
    );
    assert!(!olvasatlan(&proba, "album"), "a sorban álló kép új lett");
    proba.kezelo.kepernyokep_utem(&proba.app);
    assert_eq!(
        racs_nevek(&proba).join(","),
        "7.jpg,6.jpg,5.jpg,4.jpg,3.jpg,2.jpg,1.jpg,0.jpg"
    );
    Ok(())
}

#[test]
fn a_rendezesbol_kimaradt_kep_a_racsban_marad() -> Result<(), String> {
    // az indexben még nem szereplő kép nem tűnik el, a mappa végére kerül
    let mut proba = crate::felulet::racs_tesztek::Proba::uj(680)?;
    rendezes_kesz(&mut proba.kezelo, &proba.app, album_mappa([5, 4, 2, 1, 0]));
    assert_eq!(
        racs_nevek(&proba).join(","),
        "5.jpg,4.jpg,2.jpg,1.jpg,0.jpg,3.jpg"
    );
    Ok(())
}

#[test]
fn keresesbol_rendezve_a_talalatok_maradnak() -> Result<(), String> {
    // a PicasaPy a találatokat név szerint adja, a mappa új sorrendje ezt nem érinti
    let mut proba = crate::felulet::racs_tesztek::Proba::uj(680)?;
    let talalatok = [0, 2, 4]
        .iter()
        .map(|index| PathBuf::from(format!("album/{index}.jpg")))
        .collect();
    proba.kezelo.allapot.borrow_mut().szurd(Some(talalatok));
    proba.kezelo.modell.ujraepit();
    assert_eq!(racs_nevek(&proba), ["0.jpg", "2.jpg", "4.jpg"]);
    rendezes_kesz(&mut proba.kezelo, &proba.app, forditott_mappa());
    assert_eq!(racs_nevek(&proba), ["0.jpg", "2.jpg", "4.jpg"]);
    Ok(())
}

#[test]
fn album_nezetben_a_rendezes_kesz_nem_nyul_a_racshoz() -> Result<(), String> {
    let mut proba = crate::felulet::racs_tesztek::Proba::uj(680)?;
    let adatok = crate::albumlista::AlbumMappaAdat {
        albumok: vec![crate::albumlista::AlbumDefinicio::uj(
            "album-935",
            Some("Album"),
        )],
        fotok: (0..6)
            .map(|index| crate::albumlista::AlbumFotoAdat {
                ut: PathBuf::from(format!("album/{index}.jpg")),
                modositva_ns: 0,
                felvetel_mp: None,
                kezi_datum_mp: None,
                csillagos: false,
                album_tokenek: (index % 2 == 0)
                    .then(|| "album-935".into())
                    .into_iter()
                    .collect(),
                albumorder: None,
            })
            .collect(),
    };
    let lista = crate::albumlista::osszeallit(&[adatok], 0);
    let oldalsav = Rc::clone(&proba.kezelo.oldalsav_kezelo);
    let modell = Rc::clone(&proba.kezelo.modell);
    oldalsav.borrow_mut().albumok.alkalmaz(&proba.app, lista);
    {
        let mut allapot = proba.kezelo.allapot.borrow_mut();
        oldalsav.borrow_mut().albumok.album_valasztas(
            &proba.app,
            &mut allapot,
            &mut proba.kezelo.kijeloles,
            &modell,
            "album-935",
        );
    }
    assert_eq!(racs_nevek(&proba), ["0.jpg", "2.jpg", "4.jpg"]);
    rendezes_kesz(&mut proba.kezelo, &proba.app, forditott_mappa());
    assert_eq!(racs_nevek(&proba), ["0.jpg", "2.jpg", "4.jpg"]);
    let felretett = oldalsav
        .borrow()
        .albumok
        .felretett()
        .map(|f| f.mappak_masolata());
    let felretett = felretett.ok_or("nincs félretett képtár")?;
    let nev =
        |f: &crate::munkasok::Foto| f.ut.file_name().map(|n| n.to_string_lossy().into_owned());
    let nevek: Vec<String> = felretett[0].fotok.iter().filter_map(nev).collect();
    assert_eq!(nevek.join(","), "5.jpg,4.jpg,3.jpg,2.jpg,1.jpg,0.jpg");
    // a mérés (`ujranyitva`) az albumot újra megnyitja: a sorrendje ekkor sem változik
    {
        let mut allapot = proba.kezelo.allapot.borrow_mut();
        oldalsav.borrow_mut().albumok.album_valasztas(
            &proba.app,
            &mut allapot,
            &mut proba.kezelo.kijeloles,
            &modell,
            "album-935",
        );
    }
    assert_eq!(racs_nevek(&proba), ["0.jpg", "2.jpg", "4.jpg"]);
    Ok(())
}

#[path = "mappa_rendezes_szinmodosult_935_tesztek.rs"]
mod szinmodosult;

/// Keresés közben a fejléc 24 képpontos és nincs csoportköz: a húzás célja a látott sor (#1115).
#[test]
fn keresesi_nezetben_a_huzas_celja_a_kompakt_fejlechez_igazodik_1115() -> Result<(), String> {
    let mut p = crate::felulet::racs_tesztek::Proba::uj(680)?;
    let mappa = |nev: &str| crate::munkasok::Mappa {
        ut: PathBuf::from(nev),
        nev: nev.to_owned(),
        fotok: vec![crate::munkasok::Foto {
            ut: PathBuf::from(nev).join("a.jpg"),
            meret: 1,
            mtime_ns: 0,
        }],
    };
    p.kezelo
        .teszt_betolt_figyelo_nelkul(&p.app, vec![mappa("egy"), mappa("ketto")])?;
    let masodik = p
        .kezelo
        .allapot
        .borrow()
        .fotok
        .iter()
        .position(|f| f.ut.starts_with("ketto"))
        .ok_or("hiányzik a második mappa képe")?;
    p.kezelo.allapot.borrow_mut().szoveges_kereses_beallit(true);
    let kepsor = p.app.get_racs_sor_magassag();
    let teto = p.app.global::<MenuAllapot>().get_magassag() + 61.0;
    // a lista: "album" (hat kép, két sor), majd a másik mappa; egy képsornyit görgetve a mutató a
    // a másik mappa képsorának közepén áll. A 135 képpontos fejléccel ez még az "album" sora lenne.
    p.app.set_gorgetes(-kepsor);
    let y = teto + 24.0 + kepsor + 24.0 + kepsor / 2.0;
    assert_eq!(
        racs_cel(&p.app, &p.kezelo.allapot.borrow(), 290.0, y),
        Some(Some(masodik))
    );
    Ok(())
}
