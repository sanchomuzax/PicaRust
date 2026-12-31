//! Az Intézőben átnevezett figyelt mappa követésének próbái (#1021, PicasaPy #6751).

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use pr_index::Index;

use crate::albumok_olvasas::AlbumForras;
use crate::munkasok::figyelt_gyokerek::{
    fa_beolvas_figyelt_gyokerekkel, feloldott_utvonal, indit_mappafigyelot_figyelt_gyokerekkel,
};
use crate::munkasok::{Eredmeny, InduloBeallitas, Mappa, INDEX_FAJL};

const LEIRAS: &str = "Nyári képek";

struct Probamappa(PathBuf);

impl Probamappa {
    fn uj(nev: &str) -> Result<Self, String> {
        let munkafa = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or_else(|| "nem található a munkafa gyökere".to_string())?;
        let ut = munkafa
            .join(".tmp")
            .join(format!("pr-1021-kovetes-{nev}-{}", std::process::id()));
        if ut.exists() {
            std::fs::remove_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
        }
        std::fs::create_dir_all(ut.join("adatok")).map_err(|hiba| hiba.to_string())?;
        Ok(Self(feloldott_utvonal(&ut)))
    }

    fn adatok(&self) -> PathBuf {
        self.0.join("adatok")
    }
}

impl Drop for Probamappa {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn hiba(ok: impl std::fmt::Display) -> String {
    ok.to_string()
}

/// Kép, mappaleírás, album és csillag: az index mindegyiket megőrzi.
fn gazdag_mappa(ut: &Path, nev: &str) -> Result<(), String> {
    std::fs::create_dir_all(ut).map_err(hiba)?;
    std::fs::write(ut.join(nev), nev.as_bytes()).map_err(hiba)?;
    let ini = format!(
        "[Picasa]\ndescription={LEIRAS}\n[.album:nyar]\nname=Nyár\ntoken=nyar\n\
         [{nev}]\nstar=yes\nalbums=nyar\n"
    );
    std::fs::write(ut.join(".picasa.ini"), ini).map_err(hiba)
}

fn figyeltet_ir(adatok: &Path, gyokerek: &[&Path]) -> Result<(), String> {
    let lista: Vec<String> = gyokerek
        .iter()
        .map(|ut| ut.to_string_lossy().into_owned())
        .collect();
    std::fs::write(
        adatok.join("watchedfolders.txt"),
        pr_scan::watched::write_watched_folders(&lista),
    )
    .map_err(hiba)
}

fn figyeltek(adatok: &Path) -> Result<Vec<PathBuf>, String> {
    let bajtok = std::fs::read(adatok.join("watchedfolders.txt")).map_err(hiba)?;
    Ok(pr_scan::watched::read_watched_folders(&bajtok)
        .map_err(hiba)?
        .into_iter()
        .map(PathBuf::from)
        .collect())
}

fn jeloltek(gyokerek: &[&Path]) -> Vec<String> {
    gyokerek
        .iter()
        .map(|ut| ut.to_string_lossy().into_owned())
        .collect()
}

/// Az első indulás indexe: a képek, az ini adatai és az olvasottnak jelölés (csak az indexben él).
fn indexel(adatok: &Path, gyoker: &Path, gyokerek: &[&Path]) -> Result<Vec<Mappa>, String> {
    figyeltet_ir(adatok, gyokerek)?;
    let mappak = fa_beolvas_figyelt_gyokerekkel(gyoker, &jeloltek(gyokerek), &[]);
    AlbumForras::uj_gyokerrel(adatok, gyoker).olvas(&mappak);
    let mut index = Index::megnyit(&adatok.join(INDEX_FAJL)).map_err(hiba)?;
    for mappa in &mappak {
        index.olvasottra_allit(&mappa.ut).map_err(hiba)?;
    }
    Ok(mappak)
}

/// Az indexben a mappa az új úton él tovább, a csak ott tárolt olvasott jelöléssel, a leírással,
/// az albumtagsággal és a csillaggal; a régi úton nem maradt sor.
fn index_atkoltozott(adatok: &Path, regi: &Path, uj: &Path) -> Result<(), String> {
    let index = Index::megnyit(&adatok.join(INDEX_FAJL)).map_err(hiba)?;
    let sorok = index.mappak().map_err(hiba)?;
    if sorok.iter().any(|sor| sor.ut.starts_with(regi)) {
        return Err(format!("az index a régi utat is őrzi: {sorok:?}"));
    }
    let sor = sorok
        .iter()
        .find(|sor| sor.ut == uj)
        .ok_or_else(|| format!("az index nem ismeri az új utat: {sorok:?}"))?;
    if sor.olvasatlan {
        return Err("a sor újként került be: olvasatlan lett".to_owned());
    }
    let leirasok = index.mappa_leirasok().map_err(hiba)?;
    if leirasok.get(uj).and_then(|fejlec| fejlec.0.as_deref()) != Some(LEIRAS) {
        return Err(format!("a leírás nem követte a mappát: {leirasok:?}"));
    }
    let mappa = Mappa {
        nev: sor.nev.clone(),
        fotok: index
            .kepek(uj)
            .map_err(hiba)?
            .into_iter()
            .map(|kep| crate::munkasok::Foto {
                ut: kep.ut,
                meret: kep.meret,
                mtime_ns: kep.mtime_ns,
            })
            .collect(),
        ut: uj.to_path_buf(),
    };
    let adat = index.album_mappa_adatok(&[mappa]).map_err(hiba)?;
    let foto = adat
        .iter()
        .flat_map(|mappa| &mappa.fotok)
        .find(|foto| foto.ut.starts_with(uj))
        .ok_or_else(|| "a kép nincs az albumadatban".to_owned())?;
    if !foto.csillagos || foto.album_tokenek != ["nyar"] {
        return Err(format!("a csillag vagy az albumtagság elveszett: {foto:?}"));
    }
    Ok(())
}

/// Egy indulás a valódi háttérszálon: az induló beállítás és az induló mappalista.
fn indulas(gyoker: &Path, adatok: &Path) -> Result<(InduloBeallitas, Vec<PathBuf>), String> {
    let (ki, be) = mpsc::channel();
    crate::munkasok::indit_indulo_beolvasas_nezetre(
        gyoker.to_path_buf(),
        adatok.to_path_buf(),
        adatok.join("arcok.tsv"),
        ki,
    );
    let hatarido = Instant::now() + Duration::from_secs(30);
    let mut beallitas = None;
    loop {
        let maradek = hatarido.saturating_duration_since(Instant::now());
        match be.recv_timeout(maradek) {
            Ok(Eredmeny::InduloBeallitas(indulo)) => beallitas = Some(indulo),
            Ok(Eredmeny::Indulo(Ok(adat))) => {
                let beallitas = beallitas.ok_or("nem jött induló beállítás")?;
                let mappak = adat.mappak.into_iter().map(|mappa| mappa.ut).collect();
                return Ok((beallitas, mappak));
            }
            Ok(Eredmeny::Indulo(Err(ok))) => return Err(ok),
            Ok(_) => {}
            Err(ok) => return Err(format!("az induló lista nem érkezett meg: {ok}")),
        }
    }
}

fn figyelt_utak(beallitas: &InduloBeallitas) -> Vec<PathBuf> {
    beallitas
        .figyelt_gyokerek
        .iter()
        .map(PathBuf::from)
        .collect()
}

/// PicasaPy `test_atnevezes_nem_figyelt_nevre_kovetve` zárt program mellett: a fő gyökér az
/// egyetlen figyelt mappa, átnevezése után a program az új nevét követi.
#[test]
fn indulaskor_az_atnevezett_figyelt_mappat_koveti() -> Result<(), String> {
    let proba = Probamappa::uj("indulaskor")?;
    let szulo = proba.0.join("kepernyokepek");
    let (regi, uj) = (szulo.join("202611-a"), szulo.join("202611-b"));
    gazdag_mappa(&regi, "k1.jpg")?;
    gazdag_mappa(&szulo.join("202611"), "m1.jpg")?;
    indexel(&proba.adatok(), &regi, &[&regi])?;

    std::fs::rename(&regi, &uj).map_err(hiba)?;
    let (beallitas, mappak) = indulas(&regi, &proba.adatok())?;

    assert_eq!(
        figyelt_utak(&beallitas),
        std::slice::from_ref(&uj),
        "a felület listája"
    );
    assert_eq!(
        figyeltek(&proba.adatok())?,
        std::slice::from_ref(&uj),
        "watchedfolders.txt"
    );
    assert_eq!(
        mappak,
        std::slice::from_ref(&uj),
        "a képek az új név alatt látszanak"
    );
    index_atkoltozott(&proba.adatok(), &regi, &uj)
}

/// Csak almappákban vannak képek: az almappák egyezése is elég a követéshez.
#[test]
fn indulaskor_a_csak_almappas_figyelt_mappat_is_koveti() -> Result<(), String> {
    let proba = Probamappa::uj("almappas")?;
    let helyi = proba.0.join("helyi");
    let (regi, uj) = (proba.0.join("kulso"), proba.0.join("kulso-uj"));
    gazdag_mappa(&helyi, "h.jpg")?;
    gazdag_mappa(&regi.join("almappa"), "k1.jpg")?;
    indexel(&proba.adatok(), &helyi, &[&helyi, &regi])?;

    std::fs::rename(&regi, &uj).map_err(hiba)?;
    let (beallitas, mappak) = indulas(&helyi, &proba.adatok())?;

    assert_eq!(figyelt_utak(&beallitas), [helyi.clone(), uj.clone()]);
    assert_eq!(mappak, [helyi.clone(), uj.join("almappa")]);
    index_atkoltozott(&proba.adatok(), &regi, &uj.join("almappa"))
}

/// PicasaPy `test_atnevezes_mar_figyelt_testverre_a_regi_kikerul`: az új nevet már figyeljük, a
/// régi lekerül a listáról. A régi a fő gyökér is lehet.
#[test]
fn a_mar_figyelt_uj_nev_mellol_a_regi_kikerul() -> Result<(), String> {
    let proba = Probamappa::uj("mar-figyelt")?;
    let szulo = proba.0.join("kepernyokepek");
    let (regi, uj) = (szulo.join("202611-a"), szulo.join("202611-b"));
    let masik = szulo.join("202611");
    gazdag_mappa(&regi, "k1.jpg")?;
    gazdag_mappa(&masik, "m1.jpg")?;
    indexel(&proba.adatok(), &regi, &[&regi, &masik])?;

    std::fs::rename(&regi, &uj).map_err(hiba)?;
    figyeltet_ir(&proba.adatok(), &[&regi, &masik, &uj])?;
    let (beallitas, mappak) = indulas(&regi, &proba.adatok())?;

    assert_eq!(figyelt_utak(&beallitas), [masik.clone(), uj.clone()]);
    assert_eq!(figyeltek(&proba.adatok())?, [masik.clone(), uj.clone()]);
    assert_eq!(mappak, [masik, uj]);
    Ok(())
}

/// PicasaPy `test_lecsatolt_meghajto_vedelme_megmarad`: ha a szülő sincs meg, semmi nem változik,
/// akkor sem, ha a képek egy magasabb szinten átnevezett mappában megtalálhatók.
#[test]
fn a_szulo_eltunesekor_a_regi_nev_marad() -> Result<(), String> {
    let proba = Probamappa::uj("szulo")?;
    let szulo = proba.0.join("kepernyokepek");
    let regi = szulo.join("202611-a");
    gazdag_mappa(&regi, "k1.jpg")?;
    indexel(&proba.adatok(), &regi, &[&regi])?;

    std::fs::rename(&szulo, proba.0.join("elvitt")).map_err(hiba)?;
    let (beallitas, mappak) = indulas(&regi, &proba.adatok())?;

    assert_eq!(figyelt_utak(&beallitas), std::slice::from_ref(&regi));
    assert_eq!(figyeltek(&proba.adatok())?, std::slice::from_ref(&regi));
    assert_eq!(mappak, [regi], "a lecsatolt mappa eltűnt a listáról");
    Ok(())
}

/// Ha a figyelt lista nem írható, a követés elmarad, és a mappa a régi nevén a listán marad. A
/// lista ideiglenes fájljának helyén álló mappa minden rendszeren megbuktatja az írást.
#[test]
fn ha_a_lista_nem_irhato_a_regi_nev_marad() -> Result<(), String> {
    let proba = Probamappa::uj("nem-irhato")?;
    let szulo = proba.0.join("kepernyokepek");
    let (regi, uj) = (szulo.join("202611-a"), szulo.join("202611-b"));
    gazdag_mappa(&regi, "k1.jpg")?;
    indexel(&proba.adatok(), &regi, &[&regi])?;
    let akadaly = proba.adatok().join("watchedfolders.athelyezes-tmp");
    std::fs::create_dir(&akadaly).map_err(hiba)?;

    std::fs::rename(&regi, &uj).map_err(hiba)?;
    let (beallitas, mappak) = indulas(&regi, &proba.adatok())?;

    assert_eq!(figyelt_utak(&beallitas), std::slice::from_ref(&regi));
    assert_eq!(figyeltek(&proba.adatok())?, std::slice::from_ref(&regi));
    assert_eq!(
        mappak,
        std::slice::from_ref(&regi),
        "a mappa eltűnt a listáról"
    );
    let index = Index::megnyit(&proba.adatok().join(INDEX_FAJL)).map_err(hiba)?;
    let sorok = index.mappak().map_err(hiba)?;
    assert!(
        sorok.iter().any(|sor| sor.ut == regi) && !sorok.iter().any(|sor| sor.ut == uj),
        "a meghiúsult követés az indexet átírta: {sorok:?}"
    );
    Ok(())
}

/// Futás közben a figyelő követi a nem fő figyelt gyökér átnevezését: a lista és az index az új
/// névre vált. Az olvasott jelölés csak az indexben él, követés nélkül elveszne.
#[test]
fn a_futo_figyelo_koveti_az_atnevezett_figyelt_mappat() -> Result<(), String> {
    let proba = Probamappa::uj("figyelo")?;
    let helyi = proba.0.join("helyi");
    let (regi, uj) = (proba.0.join("kulso"), proba.0.join("kulso-uj"));
    gazdag_mappa(&helyi, "h.jpg")?;
    gazdag_mappa(&regi, "k1.jpg")?;
    let mappak = indexel(&proba.adatok(), &helyi, &[&helyi, &regi])?;

    let (ki, be) = mpsc::channel();
    let _jelzo = indit_mappafigyelot_figyelt_gyokerekkel(
        helyi.clone(),
        proba.adatok(),
        std::collections::HashSet::new(),
        mappak,
        ki,
        None,
    );
    std::fs::rename(&regi, &uj).map_err(hiba)?;

    let hatarido = Instant::now() + Duration::from_secs(30);
    let mut ok = "a figyelő nem követte az átnevezést".to_owned();
    while Instant::now() < hatarido {
        // az eredmény nyugtázatlanul eldobódik: felület nélkül a figyelő maga írja át az indexet
        drop(be.recv_timeout(Duration::from_millis(250)));
        if figyeltek(&proba.adatok())? != [helyi.clone(), uj.clone()] {
            continue;
        }
        match index_atkoltozott(&proba.adatok(), &regi, &uj) {
            Ok(()) => return Ok(()),
            Err(hiba) => ok = hiba,
        }
    }
    Err(ok)
}

/// Kiürített mappa azonos eszközön nem elérhetetlen (PicasaPy `test_kiuritett_mappa_1909.py`):
/// eltűnik a listáról, és sem induláskor, sem a futó figyelőnél nem kap jelölést.
#[test]
fn a_kiuritett_kozonseges_mappa_nem_jelolt() -> Result<(), String> {
    let proba = Probamappa::uj("kiuritett")?;
    let helyi = proba.0.join("helyi");
    let kiuritett = helyi.join("kiuritett");
    gazdag_mappa(&helyi, "h.jpg")?;
    gazdag_mappa(&kiuritett, "k1.jpg")?;
    let elozo = indexel(&proba.adatok(), &helyi, &[&helyi])?;
    for nev in ["k1.jpg", ".picasa.ini"] {
        std::fs::remove_file(kiuritett.join(nev)).map_err(hiba)?;
    }

    let (ki, be) = mpsc::channel();
    let _jelzo = indit_mappafigyelot_figyelt_gyokerekkel(
        helyi.clone(),
        proba.adatok(),
        std::collections::HashSet::new(),
        elozo,
        ki,
        None,
    );
    let hatarido = Instant::now() + Duration::from_secs(30);
    let (mut megszunt, mut merve) = (false, false);
    while !(megszunt && merve) && Instant::now() < hatarido {
        match be.recv_timeout(Duration::from_millis(250)) {
            Ok(Eredmeny::Valtozasok { valtozasok, .. }) => {
                megszunt |= valtozasok.megszunt_mappak.contains(&kiuritett);
            }
            Ok(Eredmeny::ElerhetetlenMappak(lista)) => {
                assert!(!lista.contains(&kiuritett), "a figyelő jelölte");
                merve = true;
            }
            _ => {}
        }
    }
    assert!(megszunt && merve, "törlés {megszunt}, mérés {merve}");

    let (_, mappak) = indulas(&helyi, &proba.adatok())?;
    assert_eq!(mappak, [helyi], "a kiürített mappa a listán maradt");
    Ok(())
}
