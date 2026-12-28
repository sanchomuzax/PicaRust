//! Album kézi sorrendje húzással (#970), a PicasaPy mintájára.
use super::super::racs_felulet::FeluletiEsemeny;
use crate::felulet::Kezelo;
use crate::{naplo, AppWindow};
use slint::ComponentHandle;
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
/// Minden tag új `albumorder=` helyet kap, mappánként egy ini-írással. Egy hibás
/// mappa nem szakítja meg a többit, a kimaradtak üzenetben szerepelnek (#970).
pub fn album_kezi_indit(
    token: String,
    sorrend: Vec<PathBuf>,
    blokk: Vec<PathBuf>,
    cel: Option<PathBuf>,
) {
    super::hatterben("album-rendezes", move |ki, _| {
        let sorrend = friss_sorrend(&token, sorrend);
        let kesz = album_atrendezes_es_iras(&token, &sorrend, &blokk, cel.as_deref());
        if let Some((uj, kimaradt)) = kesz {
            let hiba = (!kimaradt.is_empty()).then(|| {
                let uzenet = format!(
                    "Az album sorrendje nem íródott ki ezekben a mappákban: {}",
                    kimaradt.join("; ")
                );
                naplo(&uzenet);
                uzenet
            });
            drop(ki.send(FeluletiEsemeny::AlbumRendezesKesz(token, uj, hiba)));
        }
    });
}
/// A lemezen most álló sorrend: egy előző húzás írása közben befejeződhetett. Ha nem minden
/// tagnak van helye, a húzáskori sorrend marad.
pub fn friss_sorrend(token: &str, sorrend: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut inik = BTreeMap::new();
    let helyek: Option<Vec<f64>> = sorrend
        .iter()
        .map(|ut| {
            let mappa = ut.parent()?;
            let ini = inik
                .entry(mappa)
                .or_insert_with(|| pr_ini::iras::betolt_vagy_ures(&mappa.join(".picasa.ini")));
            let nev = ut.file_name()?.to_string_lossy();
            let ertek = ini.as_ref().ok()?.section(&nev)?.get("albumorder")?;
            ertek.split(',').find_map(|par| ervenyes_par(par, token))
        })
        .collect();
    drop(inik);
    let Some(helyek) = helyek else {
        return sorrend;
    };
    let mut parok: Vec<_> = sorrend.into_iter().zip(helyek).collect();
    parok.sort_by(|a, b| a.1.total_cmp(&b.1));
    parok.into_iter().map(|(ut, _)| ut).collect()
}

/// A `token:hely` pár helye, ha ennek az albumnak az érvényes párja.
fn ervenyes_par(par: &str, token: &str) -> Option<f64> {
    let (nev, ertek) = par.split_once(':')?;
    let hely = ertek.trim().parse::<f64>().ok()?;
    (nev.trim() == token && hely.is_finite()).then_some(hely)
}

/// Az új sorrend és a kimaradtak; `None`, ha nincs teendő.
pub fn album_atrendezes_es_iras(
    token: &str,
    sorrend: &[PathBuf],
    mozgatott: &[PathBuf],
    cel: Option<&Path>,
) -> Option<(Vec<PathBuf>, Vec<String>)> {
    let mozgatott: HashSet<&Path> = mozgatott.iter().map(PathBuf::as_path).collect();
    if token.is_empty() || mozgatott.is_empty() || cel.is_some_and(|ut| mozgatott.contains(ut)) {
        return None;
    }
    let (blokk, maradek): (Vec<_>, Vec<_>) = sorrend
        .iter()
        .cloned()
        .partition(|ut| mozgatott.contains(ut.as_path()));
    if blokk.is_empty() {
        return None;
    }
    let beszuras = cel
        .and_then(|ut| maradek.iter().position(|n| n == ut))
        .unwrap_or(maradek.len());
    let uj: Vec<_> = maradek[..beszuras]
        .iter()
        .chain(&blokk)
        .chain(&maradek[beszuras..])
        .cloned()
        .collect();
    let mut mappak: BTreeMap<PathBuf, Vec<(String, usize)>> = BTreeMap::new();
    for (hely, ut) in uj.iter().enumerate() {
        let (Some(mappa), Some(nev)) = (ut.parent(), ut.file_name()) else {
            continue;
        };
        mappak
            .entry(mappa.to_path_buf())
            .or_default()
            .push((nev.to_string_lossy().into_owned(), hely + 1));
    }
    let kapcsolo = std::env::var("PICASAPY_TOUCH_PHOTO_MTIME").ok();
    let mut kimaradt = Vec::new();
    for (mappa, helyek) in &mappak {
        let ini = mappa.join(".picasa.ini");
        let iras = pr_ini::iras::dokumentum_frissit(&ini, true, |dok| {
            let mut uj = dok.clone();
            for (nev, hely) in helyek {
                let szakasz = dok.section(nev);
                let tag = szakasz
                    .and_then(|s| s.get("albums"))
                    .is_some_and(|e| e.split(',').any(|elem| elem == token));
                if !tag {
                    // a közben kivett tag csendben kimarad (PicasaPy `with_album_places`)
                    continue;
                }
                let regi = szakasz.and_then(|s| s.get("albumorder")).unwrap_or("");
                uj =
                    uj.ertek_beallitva(nev, "albumorder", &albumorder_parral(regi, token, *hely))?;
            }
            Ok(uj)
        });
        match iras {
            Ok(_) => {
                let nevek: Vec<String> = helyek.iter().map(|(nev, _)| nev.clone()).collect();
                super::erintes::erint(
                    mappa,
                    &nevek,
                    super::erintes::bekapcsolva(kapcsolo.as_deref()),
                );
            }
            Err(hiba) => kimaradt.push(format!("{}: {hiba}", mappa.display())),
        }
    }
    Some((uj, kimaradt))
}
/// Csak a token érvényes párja cserélődik a helyén, a többi nyers pár marad.
fn albumorder_parral(regi: &str, token: &str, hely: usize) -> String {
    let uj_par = format!("{token}:{hely}.0");
    if regi.is_empty() {
        return uj_par;
    }
    let mut parok: Vec<&str> = regi.split(',').collect();
    let ervenyes = parok
        .iter()
        .position(|par| ervenyes_par(par, token).is_some());
    match ervenyes {
        Some(index) => parok[index] = &uj_par,
        None => parok.push(&uj_par),
    }
    parok.join(",")
}
/// Az albumlista és a rács is az új sorrendet mutatja, a hiba a hibasávba kerül.
pub fn album_rendezes_kesz(
    kezelo: &mut Kezelo,
    app: &AppWindow,
    token: &str,
    sorrend: &[PathBuf],
    hiba: Option<String>,
) {
    kezelo
        .oldalsav_kezelo
        .borrow_mut()
        .albumok
        .albumlista
        .tag_sorrend_frissit(token, sorrend);
    if let Some(uzenet) = hiba {
        super::hiba(app, uzenet);
    }
    if app.get_aktiv_album().as_str() != token {
        return;
    }
    let nezet = {
        let oldalsav = kezelo.oldalsav_kezelo.borrow();
        let mutat = oldalsav.albumok.rejtettek_latszanak_e();
        let tagok: HashSet<_> = oldalsav
            .albumok
            .albumlista
            .tagok(token, mutat)
            .into_iter()
            .collect();
        let lathato: Vec<_> = sorrend
            .iter()
            .filter(|ut| tagok.contains(*ut))
            .cloned()
            .collect();
        oldalsav.albumok.felretett().map(|f| f.nezet(&lathato))
    };
    if let Some(nezet) = nezet.filter(|nezet| !nezet.is_empty()) {
        kezelo.album_nezetet_frissit(app, &nezet);
        kezelo.kijeloles_frissites(app);
    }
}
