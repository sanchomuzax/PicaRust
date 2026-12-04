//! A fájlműveleti modell Windows/POSIX és lemezmentességi tesztjei (#302).

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::*;

use super::tesztek::mintak::{MOVE_CONFIRM_UZENET_ANGOL, MOVE_CONFIRM_UZENET_MAGYAR};

#[test]
fn mappaba_athelyezes_mindig_athelyez_es_file_urlt_mutat() {
    assert_eq!(
        InditasMod::MappabaAthelyezes.muvelet(),
        MuveletFajta::Athelyezes
    );
    assert_eq!(
        InditasMod::VagolapBeillesztes {
            muvelet: MuveletFajta::Masolas,
            kozonseges_mappacel: true,
        }
        .muvelet(),
        MuveletFajta::Masolas
    );
    assert_eq!(
        InditasMod::Kozvetlen(MuveletFajta::Athelyezes).muvelet(),
        MuveletFajta::Athelyezes
    );

    // A QML moveFolderDialog `file:///` URL-t adhat át: a megerősítő szövegben
    // a `file:///` alak jelenik meg, a terv célútja pedig helyi útvonal marad.
    let mut url_folyamat = FajlmuveletFolyamat::indit(
        InditasMod::MappabaAthelyezes,
        FajlmuveletBemenet::uj(
            vec![PathBuf::from("/src/a.jpg")],
            "file:///cel/mappa",
            Vec::new(),
            HashMap::new(),
        )
        .with_ut_szabaly(UtSzabaly::Posix),
    );
    match url_folyamat.allapot() {
        ParbeszedAllapot::Megerosites(p) => {
            assert_eq!(p.muvelet, MuveletFajta::Athelyezes);
            assert_eq!(p.celmappa, PathBuf::from("/cel/mappa"));
            assert_eq!(p.uzenet_angol, MOVE_CONFIRM_UZENET_ANGOL);
            assert_eq!(p.uzenet_magyar, MOVE_CONFIRM_UZENET_MAGYAR);
        }
        mas => assert!(
            matches!(mas, ParbeszedAllapot::Megerosites(_)),
            "várt Megerosites, kapott: {mas:?}"
        ),
    }
    url_folyamat.megerosites_valasz(true);
    match url_folyamat.allapot() {
        ParbeszedAllapot::VegrehajtasraKesz(terv) => {
            assert_eq!(terv.celmappa, PathBuf::from("/cel/mappa"));
            assert_eq!(
                terv.lepesek[0].cel_ut,
                Some(PathBuf::from("/cel/mappa/a.jpg"))
            );
        }
        mas => assert!(
            matches!(mas, ParbeszedAllapot::VegrehajtasraKesz(_)),
            "várt VegrehajtasraKesz, kapott: {mas:?}"
        ),
    }

    // Windows helyi útból is a QML `selectedFolder.toString()` szerinti `file:///C:/...` képződik
    let win_confirm = kell_megerosites(
        InditasMod::MappabaAthelyezes,
        &FajlmuveletBemenet::uj(
            vec![PathBuf::from(r"C:\src\a.jpg")],
            r"C:\cel\mappa",
            Vec::new(),
            HashMap::new(),
        )
        .with_ut_szabaly(UtSzabaly::Windows),
    );
    match win_confirm {
        Some(p) => {
            assert_eq!(
                p.uzenet_angol,
                "Are you sure you want to move the file(s) to\nfile:///C:/cel/mappa ?"
            );
            assert_eq!(
                p.uzenet_magyar,
                "Biztosan áthelyezi a fájl(oka)t ide:\nfile:///C:/cel/mappa?"
            );
        }
        None => assert!(win_confirm.is_some(), "várt MegerositoParbeszed"),
    }
}

#[test]
fn windows_es_posix_kis_nagybetu_utkozes_es_potnev() {
    // 1. Célbeli fájlnév-ütközés és többes pótnév-képzés: Windowson érzéketlen, Linuxon érzékeny
    let cel_nevek = vec!["kep.jpg".to_owned(), "kep-1.jpg".to_owned()];
    let forras_kep = PathBuf::from(r"C:\src\KEP.JPG");
    let win_bemenet = FajlmuveletBemenet::uj(
        vec![forras_kep],
        r"C:\dst",
        cel_nevek.clone(),
        HashMap::new(),
    )
    .with_ut_szabaly(UtSzabaly::Windows);
    assert_eq!(utkozo_nevek(&win_bemenet), vec!["KEP.JPG".to_owned()]);
    let win_terv = tervez_muveletet(
        MuveletFajta::Masolas,
        UtkozesHazirend::Atnevezes,
        &win_bemenet,
        false,
    );
    assert_eq!(win_terv.lepesek[0].celnev.as_deref(), Some("KEP-2.JPG"));

    let posix_bemenet = FajlmuveletBemenet::uj(
        vec![PathBuf::from("/src/KEP.JPG")],
        "/dst",
        cel_nevek,
        HashMap::new(),
    )
    .with_ut_szabaly(UtSzabaly::Posix);
    assert!(utkozo_nevek(&posix_bemenet).is_empty());
    let posix_terv = tervez_muveletet(
        MuveletFajta::Masolas,
        UtkozesHazirend::Atnevezes,
        &posix_bemenet,
        false,
    );
    assert_eq!(posix_terv.lepesek[0].celnev.as_deref(), Some("KEP.JPG"));

    // 2. Áthelyezésnél a forrásmappa pótnév-foglaltsága is érzéketlen Windowson
    let win_move = FajlmuveletBemenet::uj(
        vec![PathBuf::from(r"C:\src\A.JPG")],
        r"C:\dst",
        vec!["a.jpg".to_owned()],
        HashMap::from([(PathBuf::from(r"C:\src"), vec!["a-1.jpg".to_owned()])]),
    )
    .with_ut_szabaly(UtSzabaly::Windows);
    let win_move_terv = tervez_muveletet(
        MuveletFajta::Athelyezes,
        UtkozesHazirend::Atnevezes,
        &win_move,
        false,
    );
    assert_eq!(win_move_terv.lepesek[0].celnev.as_deref(), Some("A-2.JPG"));

    let posix_move = FajlmuveletBemenet::uj(
        vec![PathBuf::from("/src/A.JPG")],
        "/dst",
        vec!["A.JPG".to_owned()],
        HashMap::from([(PathBuf::from("/src"), vec!["a-1.jpg".to_owned()])]),
    )
    .with_ut_szabaly(UtSzabaly::Posix);
    let posix_move_terv = tervez_muveletet(
        MuveletFajta::Athelyezes,
        UtkozesHazirend::Atnevezes,
        &posix_move,
        false,
    );
    assert_eq!(
        posix_move_terv.lepesek[0].celnev.as_deref(),
        Some("A-1.JPG")
    );

    // 3. Eredeti és pillanatkép-sorszám foglaltsága Windowson kis- és nagybetűre érzéketlen
    let mut cel_arva_pill = EredetiMappaAllapot::default();
    cel_arva_pill.hozzaad_relativ(".picasaoriginals/A.2.JPG");
    let win_ered = FajlmuveletBemenet::uj(
        vec![PathBuf::from(r"C:\src\a.jpg")],
        r"C:\dst",
        Vec::new(),
        HashMap::new(),
    )
    .with_cel_eredetik(cel_arva_pill.clone())
    .with_ut_szabaly(UtSzabaly::Windows);
    assert_eq!(utkozo_nevek(&win_ered), vec!["a.jpg".to_owned()]);
    let win_ered_terv = tervez_muveletet(
        MuveletFajta::Masolas,
        UtkozesHazirend::Atnevezes,
        &win_ered,
        false,
    );
    assert_eq!(win_ered_terv.lepesek[0].celnev.as_deref(), Some("a-1.jpg"));

    let posix_ered = FajlmuveletBemenet::uj(
        vec![PathBuf::from("/src/a.jpg")],
        "/dst",
        Vec::new(),
        HashMap::new(),
    )
    .with_cel_eredetik(cel_arva_pill)
    .with_ut_szabaly(UtSzabaly::Posix);
    assert!(utkozo_nevek(&posix_ered).is_empty());

    // 4. Gazdás pillanatkép: Windowson a kis- és nagybetűben eltérő gazda is feloldja a foglaltságot
    let mut gazdas = EredetiMappaAllapot::default();
    gazdas.hozzaad_relativ("Originals/a.2.jpg");
    let win_gazdas = FajlmuveletBemenet::uj(
        vec![PathBuf::from(r"C:\src\a.jpg")],
        r"C:\dst",
        vec!["A.2.JPG".to_owned()],
        HashMap::new(),
    )
    .with_cel_eredetik(gazdas.clone())
    .with_ut_szabaly(UtSzabaly::Windows);
    assert!(utkozo_nevek(&win_gazdas).is_empty());

    let posix_gazdas = FajlmuveletBemenet::uj(
        vec![PathBuf::from("/src/a.jpg")],
        "/dst",
        vec!["A.2.JPG".to_owned()],
        HashMap::new(),
    )
    .with_cel_eredetik(gazdas)
    .with_ut_szabaly(UtSzabaly::Posix);
    assert_eq!(utkozo_nevek(&posix_gazdas), vec!["a.jpg".to_owned()]);

    // 5. Áthelyezésnél a forrás árva pillanatképe Windowson blokkolja az A-1.JPG pótnevet
    let mut forras_arva = EredetiMappaAllapot::default();
    forras_arva.hozzaad_relativ(".picasaoriginals/a-1.1.jpg");
    let win_forras_ered = FajlmuveletBemenet::uj(
        vec![PathBuf::from(r"C:\src\A.JPG")],
        r"C:\dst",
        vec!["a.jpg".to_owned()],
        HashMap::new(),
    )
    .with_forras_eredetik(HashMap::from([(PathBuf::from(r"C:\src"), forras_arva)]))
    .with_ut_szabaly(UtSzabaly::Windows);
    let win_forras_terv = tervez_muveletet(
        MuveletFajta::Athelyezes,
        UtkozesHazirend::Atnevezes,
        &win_forras_ered,
        false,
    );
    assert_eq!(
        win_forras_terv.lepesek[0].celnev.as_deref(),
        Some("A-2.JPG")
    );

    // 6. Kísérőfájlok továbbterjedése a kötegen belül Windowson kis- és nagybetűtől független
    let f1 = PathBuf::from(r"C:\src1\A.JPG");
    let f2 = PathBuf::from(r"C:\src2\a.1.jpg");
    let win_lancolt =
        FajlmuveletBemenet::uj(vec![f1.clone(), f2], r"C:\dst", Vec::new(), HashMap::new())
            .with_forras_kiserok(HashMap::from([(
                f1,
                vec![KiseroFajl::Pillanatkep {
                    mappa: EredetiMappaFajta::PicasaOriginals,
                    uj_helyen: false,
                    sorszam: "1".to_owned(),
                }],
            )]))
            .with_ut_szabaly(UtSzabaly::Windows);
    let win_lancolt_terv = tervez_muveletet(
        MuveletFajta::Masolas,
        UtkozesHazirend::Atnevezes,
        &win_lancolt,
        false,
    );
    assert_eq!(win_lancolt_terv.lepesek[0].celnev.as_deref(), Some("A.JPG"));
    assert_eq!(
        win_lancolt_terv.lepesek[1].celnev.as_deref(),
        Some("a.1-1.jpg")
    );

    // 7. Kiterjesztés nélküli, rejtett és zárópontos nevek tervezése
    let hatar_bemenet = FajlmuveletBemenet::uj(
        vec![
            PathBuf::from(r"C:\src\kep"),
            PathBuf::from(r"C:\src\.hidden"),
            PathBuf::from(r"C:\src\nev."),
            PathBuf::from(r"C:\src\a.jpg"),
        ],
        r"C:\dst",
        vec![
            "KEP".to_owned(),
            ".HIDDEN".to_owned(),
            "NEV.".to_owned(),
            "A.JPG".to_owned(),
            "a-1.jpg".to_owned(),
            "A-2.JPG".to_owned(),
        ],
        HashMap::new(),
    )
    .with_ut_szabaly(UtSzabaly::Windows);
    let hatar_terv = tervez_muveletet(
        MuveletFajta::Masolas,
        UtkozesHazirend::Atnevezes,
        &hatar_bemenet,
        false,
    );
    let nevek: Vec<Option<&str>> = hatar_terv
        .lepesek
        .iter()
        .map(|l| l.celnev.as_deref())
        .collect();
    assert_eq!(
        nevek,
        vec![
            Some("kep-1"),
            Some(".hidden-1"),
            Some("nev.-1"),
            Some("a-3.jpg"),
        ]
    );
}

struct IdeiglenesFa {
    gyoker: PathBuf,
}

impl IdeiglenesFa {
    fn uj() -> Result<Self, String> {
        let alap = std::env::temp_dir().join(format!(
            "pr-fajlmuveletek-teszt-{}",
            SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos())
        ));
        fs::create_dir_all(&alap).map_err(|h| h.to_string())?;
        Ok(Self { gyoker: alap })
    }
}

impl Drop for IdeiglenesFa {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.gyoker);
    }
}

fn fa_lenyomat(ut: &Path) -> Result<Vec<(PathBuf, Vec<u8>)>, String> {
    let mut ki = Vec::new();
    let mut bejegyzesek = fs::read_dir(ut)
        .map_err(|h| h.to_string())?
        .map(|e| e.map(|b| b.path()).map_err(|h| h.to_string()))
        .collect::<Result<Vec<_>, _>>()?;
    bejegyzesek.sort();
    for p in bejegyzesek {
        if p.is_dir() {
            ki.push((p.clone(), Vec::new()));
            ki.extend(fa_lenyomat(&p)?);
        } else {
            ki.push((p.clone(), fs::read(&p).map_err(|h| h.to_string())?));
        }
    }
    Ok(ki)
}

#[test]
fn a_modell_nem_ir_es_nem_olvas_lemezt() -> Result<(), String> {
    let fa = IdeiglenesFa::uj()?;
    let forras_mappa = fa.gyoker.join("src");
    let cel_mappa = fa.gyoker.join("dst");
    fs::create_dir_all(&forras_mappa).map_err(|h| h.to_string())?;
    fs::create_dir_all(&cel_mappa).map_err(|h| h.to_string())?;

    let forras_kep = forras_mappa.join("a.jpg");
    let cel_kep = cel_mappa.join("a.jpg");
    fs::write(&forras_kep, b"forras-adat").map_err(|h| h.to_string())?;
    fs::write(&cel_kep, b"cel-adat").map_err(|h| h.to_string())?;

    let elotte = fa_lenyomat(&fa.gyoker)?;

    // A valós lemezen a célban VAN a.jpg, de a modellnek üres listát adunk át:
    // így igazoljuk, hogy nem olvas a lemezről, hanem csak a bemenetre támaszkodik.
    let ures_cel = FajlmuveletBemenet::uj(
        vec![forras_kep.clone()],
        &cel_mappa,
        Vec::new(),
        HashMap::new(),
    );
    assert!(utkozo_nevek(&ures_cel).is_empty());

    // Most a valós állapotot adjuk át bemenetként, és végigjátsszuk a folyamatot:
    // semmi sem változhat a lemezen.
    let bemenet = FajlmuveletBemenet::uj(
        vec![forras_kep.clone()],
        &cel_mappa,
        vec!["a.jpg".to_owned()],
        HashMap::from([(forras_mappa, vec!["a.jpg".to_owned()])]),
    );
    let mut folyamat = FajlmuveletFolyamat::indit(InditasMod::MappabaAthelyezes, bemenet);
    folyamat.megerosites_valasz(true);
    folyamat.utkozes_valasz(Some(UtkozesHazirend::Atnevezes));
    assert!(matches!(
        folyamat.allapot(),
        ParbeszedAllapot::VegrehajtasraKesz(_)
    ));

    let utana = fa_lenyomat(&fa.gyoker)?;
    assert_eq!(elotte, utana);
    assert!(forras_kep.exists());
    assert!(!cel_mappa.join("a-1.jpg").exists());
    Ok(())
}
