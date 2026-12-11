//! Az adatablak Importálás gombja a valódi motorral (#408): a `.picasa.ini` és a jelentés a
//! PicasaPy futtatott kimenetével egyezik (`tests/picasa_atvetel_ini_picasapy.py`).

use super::minta_tesztek::{minta_fajlok, nevtelen_arc_oszlop_ir, picasapy_meres_minta_ir};
use super::*;
use crate::picasa_atvetel::{AdatImportAllapot, AdatImportEredmeny};

struct Eset {
    nev: &'static str,
    bemenet: Option<&'static str>,
    ini: &'static str,
    /// futásonként: mappák, sorrend, kulcsszó, hely, arc, kihagyott
    jelentesek: &'static [[usize; 6]],
}

include!("../tests/data/picasa_atvetel_ini_mintak.rs");

fn hexbol(hex: &str) -> Result<Vec<u8>, String> {
    (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).map_err(|hiba| hiba.to_string()))
        .collect()
}

fn szoveg_hexbol(hex: &str) -> Result<String, String> {
    String::from_utf8(hexbol(hex)?).map_err(|hiba| hiba.to_string())
}

/// A felület szövegei a PicasaPy-jelentés számaiból, a saját állapotmodellel.
fn vart_felulet(jelentes: [usize; 6], videodatum: usize) -> (String, String, String) {
    let mut allapot = AdatImportAllapot::default();
    allapot.sikeres_befejezes(AdatImportEredmeny {
        mappak: jelentes[0],
        kulcsszo: jelentes[2],
        hely: jelentes[3],
        arc: jelentes[4],
        kihagyott: jelentes[5],
        videodatum,
        videodatum_hiba: 0,
    });
    let kihagyott = if jelentes[5] > 0 {
        format!(
            "{} fotóhoz nem nyúltunk hozzá, mert azoknál már volt adat.",
            jelentes[5]
        )
    } else {
        String::new()
    };
    let video = if videodatum > 0 {
        format!("{videodatum} videó dátuma átvéve a Picasából.")
    } else {
        String::new()
    };
    (allapot.eredmeny_szoveg(), kihagyott, video)
}

#[test]
fn a_minta_bajtjai_egyeznek_a_picasapy_mero_mintajaval() -> Result<(), String> {
    let fajlok = minta_fajlok(MERO_GYOKER)?;

    assert_eq!(fajlok.len(), MINTA_FAJLOK.len());
    for (nev, hex) in MINTA_FAJLOK {
        let (_, bajtok) = fajlok
            .iter()
            .find(|(fajl, _)| fajl == nev)
            .ok_or_else(|| format!("hiányzik a minta fájlja: {nev}"))?;
        assert_eq!(*bajtok, hexbol(hex)?, "{nev}");
    }
    Ok(())
}

/// A fotómappa: a PicasaPy mintájának három képe (két JPEG és egy videó) és a már indexelt állapot.
fn fotok_es_index(minta: &TesztPicasa, fotogyoker: &Path) -> Result<PathBuf, String> {
    for nev in ["a.jpg", "b.jpg", "c.mp4"] {
        std::fs::write(fotogyoker.join(nev), nev.as_bytes()).map_err(|hiba| hiba.to_string())?;
    }
    let index_fajl = minta.gyorstar.join(crate::munkasok::INDEX_FAJL);
    let mut index = pr_index::Index::megnyit(&index_fajl).map_err(|hiba| hiba.to_string())?;
    index
        .frissit(&pr_scan::fa_beolvas(fotogyoker))
        .map_err(|hiba| hiba.to_string())?;
    Ok(index_fajl)
}

/// Az ini szövege a személyazonosító helyettesítésével (az azonosító véletlen).
fn ini_azonosito_nelkul(ini: &str) -> String {
    let azonosito = ini
        .lines()
        .find_map(|sor| sor.strip_prefix("faces=rect64(1234567890abcdef),"))
        .unwrap_or_default()
        .to_owned();
    if azonosito.is_empty() {
        return ini.to_owned();
    }
    ini.replace(&azonosito, "<ID>")
}

fn varj_jelentesre(
    ablak: &MinimalSoftwareWindow,
    app: &AppWindow,
    vart: &(String, String, String),
) -> bool {
    varj_feltetel(ablak, || {
        app.get_picasa_import_headline().as_str() == "Kész."
            && app.get_picasa_import_result().as_str() == vart.0
            && app.get_picasa_import_skipped().as_str() == vart.1
            && app.get_picasa_import_video_dates().as_str() == vart.2
    })
}

fn eset_ellenorzese(eset: &Eset) -> Result<(), String> {
    {
        let minta = TesztPicasa::uj(true)?;
        let fotogyoker = minta.gyoker.join("fotok");
        std::fs::create_dir_all(&fotogyoker).map_err(|hiba| hiba.to_string())?;
        picasapy_meres_minta_ir(Path::new(&minta.adatmappa), &fotogyoker)?;
        let index_fajl = fotok_es_index(&minta, &fotogyoker)?;
        let ini_ut = fotogyoker.join(".picasa.ini");
        if let Some(bemenet) = eset.bemenet {
            std::fs::write(&ini_ut, hexbol(bemenet)?).map_err(|hiba| hiba.to_string())?;
        }
        let (ablak, app) = probaablak()?;
        let _picasa = teszthez_bekot(
            &app,
            minta.gyorstar.clone(),
            None,
            minta.kornyezet(),
            UtvonalLekepzes::Alapertelmezett,
        );
        adatablak_megnyitasa(&app, &minta.adatmappa);

        for (futas, jelentes) in eset.jelentesek.iter().enumerate() {
            import_kattintas(&app);
            let vart = vart_felulet(*jelentes, usize::from(futas == 0));
            assert!(
                varj_jelentesre(&ablak, &app, &vart),
                "{} {}. futás: a jelentés nem a PicasaPy-é: {:?} / {:?} / {:?}",
                eset.nev,
                futas + 1,
                app.get_picasa_import_result(),
                app.get_picasa_import_skipped(),
                app.get_picasa_import_video_dates()
            );
        }

        let ini = std::fs::read_to_string(&ini_ut).map_err(|hiba| hiba.to_string())?;
        assert_eq!(
            ini_azonosito_nelkul(&ini),
            szoveg_hexbol(eset.ini)?,
            "{}: a .picasa.ini tartalma",
            eset.nev
        );
        let index = pr_index::Index::megnyit(&index_fajl).map_err(|hiba| hiba.to_string())?;
        let datum = index
            .allapot_adatok()
            .map_err(|hiba| hiba.to_string())?
            .into_iter()
            .find(|(ut, _)| ut == &fotogyoker.join("c.mp4"))
            .and_then(|(_, adat)| adat.felveteli_ido);
        // A FILETIME helyi időre váltását a pr-index tesztjei a futtatott PicasaPy mérésével vetik
        // össze (`pmp_408_picasapy_meres.rs`); itt az a kérdés, hogy a mért érték az indexbe kerül-e.
        let vart = pr_index::pmp_atvetel::filetime_helyi_iso(132_537_600_000_000_000);
        assert!(
            vart.is_some(),
            "{}: a videó dátuma nem számolható",
            eset.nev
        );
        assert_eq!(datum, vart, "{}: a videó dátuma", eset.nev);
    }
    Ok(())
}

#[test]
fn a_valodi_import_elso_es_masodik_futasa_a_picasapy_szerint_egyezik() -> Result<(), String> {
    eset_ellenorzese(&ESETEK[0])
}

#[test]
fn a_valodi_import_a_meglevo_kulcsszot_nem_irja_felul() -> Result<(), String> {
    eset_ellenorzese(&ESETEK[1])
}

#[test]
fn a_nem_letezo_nem_ures_adatmappa_a_motorig_eljut() -> Result<(), String> {
    let minta = TesztPicasa::uj(true)?;
    let nem_letezo = minta.gyoker.join("Picasa2-nincs");
    let (ablak, app) = probaablak()?;
    let _picasa = teszthez_bekot(
        &app,
        minta.gyorstar.clone(),
        None,
        minta.kornyezet(),
        UtvonalLekepzes::Alapertelmezett,
    );

    adatablak_megnyitasa(&app, &nem_letezo.to_string_lossy());
    import_kattintas(&app);

    let path_repr = nem_letezo.to_string_lossy().replace('\\', "\\\\");
    let vart =
        format!("Az átvétel nem fejeződött be: [Errno 2] No such file or directory: '{path_repr}'");
    assert!(
        varj_feltetel(&ablak, || app.get_picasa_import_headline().as_str() == vart),
        "a nem létező adatmappa hibaszövege nem a PicasaPy szövege: {:?}",
        app.get_picasa_import_headline()
    );
    Ok(())
}

/// A PicasaPy-mérés mintája egy ismeretlen arccal, a már indexelt fotómappával; az a.jpg valódi
/// JPEG, hogy legyen mérete. A második elem az indexfájl.
fn nevtelen_arcos_minta() -> Result<(TesztPicasa, PathBuf), String> {
    let minta = TesztPicasa::uj(true)?;
    let fotogyoker = minta.gyoker.join("fotok");
    std::fs::create_dir_all(&fotogyoker).map_err(|hiba| hiba.to_string())?;
    picasapy_meres_minta_ir(Path::new(&minta.adatmappa), &fotogyoker)?;
    nevtelen_arc_oszlop_ir(Path::new(&minta.adatmappa))?;
    let index_fajl = fotok_es_index(&minta, &fotogyoker)?;
    image::RgbImage::new(40, 30)
        .save(fotogyoker.join("a.jpg"))
        .map_err(|hiba| hiba.to_string())?;
    pr_index::Index::megnyit(&index_fajl)
        .and_then(|mut index| index.frissit(&pr_scan::fa_beolvas(&fotogyoker)))
        .map_err(|hiba| hiba.to_string())?;
    Ok((minta, index_fajl))
}

#[test]
fn az_import_a_db3_nevtelen_arcat_az_indexbe_veszi() -> Result<(), String> {
    let (minta, index_fajl) = nevtelen_arcos_minta()?;

    let muvelet = Muvelet::KeziAdatAtvetel(minta.adatmappa.clone());
    szalak::picasa_adatimport_futtatasa(&muvelet, &[], &index_fajl, &|_| {})?;

    let db = pr_index::Index::megnyit(&index_fajl)
        .and_then(|index| index.picasa_arcok_szama())
        .map_err(|hiba| hiba.to_string())?;
    assert_eq!(db, 1);
    Ok(())
}

/// A PicasaPy-ban a névtelen arcok lépésének indexhibája az egész átvételt hibával zárja.
#[test]
fn a_nevtelen_arcok_indexhibaja_hibaval_zarja_az_atvetelt() -> Result<(), String> {
    let (minta, _) = nevtelen_arcos_minta()?;
    // könyvtár az indexfájl helyén: az index nem nyitható meg
    let nem_index = minta.gyorstar.join("nem-index");
    std::fs::create_dir_all(&nem_index).map_err(|hiba| hiba.to_string())?;

    let muvelet = Muvelet::KeziAdatAtvetel(minta.adatmappa.clone());
    let eredmeny = szalak::picasa_adatimport_futtatasa(&muvelet, &[], &nem_index, &|_| {});

    assert!(eredmeny.is_err(), "az indexhiba elveszett: {eredmeny:?}");
    Ok(())
}
