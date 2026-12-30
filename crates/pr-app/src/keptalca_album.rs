//! A képtálca albumba írásai (#967) a PicasaPy `photo_ops_album_membership_mixin.py` és
//! `ini/albums.py` szerint: a képek szakaszának `albums=` mezője és a mappa `[.album:token]`
//! szakasza. Háttérszálon fut; a `.picasa.ini`-t a `pr-ini` írja, a hibát a hívó mutatja.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use pr_ini::iras::dokumentum_frissit;
use pr_ini::mezok::albums;
use pr_ini::{IniDocument, IniError};

/// Egy album definíciójának mezői; az üres szöveg hiányzó mezőt jelent.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct AlbumDef {
    pub(crate) nev: String,
    pub(crate) datum: String,
    pub(crate) hely: String,
    pub(crate) leiras: String,
    /// A zene jelölője és fájlja; `None`: az album zenéje nem változik.
    pub(crate) zene: Option<(bool, String)>,
}

/// Hogyan kerül a definíció a mappába.
#[derive(Clone, Debug)]
pub(crate) enum Definicio {
    /// Új album az „Album tulajdonságai” ablakból (PicasaPy `createAlbumWithProperties`).
    Uj(AlbumDef),
    /// Eddig üres, csak az indexben élő album: most kapja az ini-definícióját.
    Fuggo(AlbumDef),
    /// Meglévő album: csak a hiányzó vagy névtelen definíciót pótoljuk a más mappákban ismert
    /// mezőkből.
    Ismert(Option<AlbumDef>),
}

type Ini = Result<IniDocument, IniError>;

fn szakasz_nev(token: &str) -> String {
    format!(".album:{token}")
}

/// Az ini-be írható, egysoros érték. A PicasaPy a belső sortörést nyersen írja ki, ettől a második
/// sor szakaszfejléccé válhat, és az album utána álló kulcsai (a zene is) elvesznek. Itt az adat
/// épsége fontosabb, ezért a sortörésből szóköz lesz, ahogy a mappa leírásánál (#1038).
fn egy_sorba(ertek: &str) -> String {
    ertek
        .replace("\r\n", " ")
        .replace(['\r', '\n'], " ")
        .trim()
        .to_owned()
}

/// `ensure_album`: hiányzó definíciónál `name`, `token`, majd a nem üres opcionális mezők.
fn albumot_biztosit(dok: &IniDocument, token: &str, def: &AlbumDef, teljes: bool) -> Ini {
    let szakasz = szakasz_nev(token);
    if dok.section(&szakasz).is_some() {
        return Ok(dok.clone());
    }
    let mut uj = dok.clone();
    if !def.nev.trim().is_empty() {
        uj = uj.ertek_beallitva(&szakasz, "name", def.nev.trim())?;
    }
    uj = uj.ertek_beallitva(&szakasz, "token", token)?;
    if teljes {
        for (kulcs, ertek) in [
            ("description", &def.leiras),
            ("location", &def.hely),
            ("date", &def.datum),
        ] {
            let ertek = egy_sorba(ertek);
            if !ertek.is_empty() {
                uj = uj.ertek_beallitva(&szakasz, kulcs, &ertek)?;
            }
        }
    }
    Ok(uj)
}

/// `with_album_fields`: az üres mező törli a kulcsot, a nevet nem; a
/// PicasaPy módjára a szakasz megléte dönt, nem az album láthatósága,
/// különben a névtelen függő album mezői elvesznének (#1038).
fn album_mezok(dok: &IniDocument, token: &str, def: &AlbumDef) -> Ini {
    let szakasz = szakasz_nev(token);
    if dok.section(&szakasz).is_none() {
        return Ok(dok.clone());
    }
    let mut uj = dok.clone();
    for (kulcs, ertek) in [
        ("name", &def.nev),
        ("date", &def.datum),
        ("location", &def.hely),
        ("description", &def.leiras),
    ] {
        let ertek = egy_sorba(ertek);
        if !ertek.is_empty() {
            uj = uj.ertek_beallitva(&szakasz, kulcs, &ertek)?;
        } else if kulcs != "name" {
            uj = uj.kulcs_torolve(&szakasz, kulcs)?;
        }
    }
    if let Some((be, fajl)) = &def.zene {
        uj = if *be {
            uj.ertek_beallitva(&szakasz, "usemusic", "1")?
        } else {
            uj.kulcs_torolve(&szakasz, "usemusic")?
        };
        let fajl = egy_sorba(fajl);
        uj = if fajl.is_empty() {
            uj.kulcs_torolve(&szakasz, "music")?
        } else {
            uj.ertek_beallitva(&szakasz, "music", &fajl)?
        };
    }
    Ok(uj)
}

/// `with_album`: a kép felvétele az albumba; ismételhető, az árva `albumorder=` pár eltűnik.
fn tagga_tesz(dok: &IniDocument, foto: &str, token: &str) -> Ini {
    let szakasz = dok.section(foto);
    let meglevo: Vec<String> = szakasz
        .and_then(|szakasz| szakasz.get("albums"))
        .unwrap_or("")
        .split(',')
        .filter(|elem| !elem.is_empty())
        .map(str::to_owned)
        .collect();
    if meglevo.iter().any(|elem| elem == token) {
        return Ok(dok.clone());
    }
    let mut uj = dok.clone();
    if let Some(sorrend) = szakasz.and_then(|szakasz| szakasz.get("albumorder")) {
        let parok = sorrend.split(',');
        let maradt: Vec<&str> = parok
            .clone()
            .filter(|par| par.split(':').next().map(str::trim) != Some(token))
            .collect();
        if maradt.len() != parok.count() {
            uj = if maradt.iter().all(|par| par.is_empty()) {
                uj.kulcs_torolve(foto, "albumorder")?
            } else {
                uj.ertek_beallitva(foto, "albumorder", &maradt.join(","))?
            };
        }
    }
    let mut tagsagok = meglevo;
    tagsagok.push(token.to_owned());
    uj.ertek_beallitva(foto, "albums", &tagsagok.join(","))
}

fn definiciot_ir(dok: &IniDocument, token: &str, definicio: &Definicio) -> Ini {
    match definicio {
        Definicio::Uj(def) => album_mezok(&albumot_biztosit(dok, token, def, true)?, token, def),
        Definicio::Fuggo(def) => {
            album_mezok(&albumot_biztosit(dok, token, def, false)?, token, def)
        }
        Definicio::Ismert(Some(def)) => {
            let nevtelen = dok
                .section(&szakasz_nev(token))
                .is_none_or(|szakasz| szakasz.get("name").unwrap_or("").trim().is_empty());
            if !nevtelen {
                return Ok(dok.clone());
            }
            let biztos = albumot_biztosit(dok, token, def, false)?;
            album_mezok(&biztos, token, def)
        }
        Definicio::Ismert(None) => Ok(dok.clone()),
    }
}

/// A képek neve mappánként.
fn mappankent(utak: &[PathBuf]) -> BTreeMap<&Path, Vec<String>> {
    let mut mappak: BTreeMap<&Path, Vec<String>> = BTreeMap::new();
    for ut in utak {
        if let (Some(mappa), Some(nev)) = (ut.parent(), ut.file_name()) {
            mappak
                .entry(mappa)
                .or_default()
                .push(nev.to_string_lossy().into_owned());
        }
    }
    mappak
}

/// Egy mappa `.picasa.ini` fájljának egyetlen írása, a saját írás jelzésével.
fn mappaba_ir(mappa: &Path, modosit: impl Fn(&IniDocument) -> Ini) -> Result<(), String> {
    let ini = mappa.join(".picasa.ini");
    let _sajat = crate::sajat_iras::SajatIras::kezd(&ini);
    dokumentum_frissit(&ini, true, modosit)
        .map(|_| ())
        .map_err(|hiba| format!("{}: {hiba}", ini.display()))
}

/// A definíció és a tagság mappánként egy írásban.
pub(crate) fn tagokat_ir(
    utak: &[PathBuf],
    token: &str,
    definicio: &Definicio,
) -> Result<(), String> {
    for (mappa, nevek) in mappankent(utak) {
        mappaba_ir(mappa, |regi| {
            let mut dok = definiciot_ir(regi, token, definicio)?;
            for nev in &nevek {
                dok = tagga_tesz(&dok, nev, token)?;
            }
            Ok(dok)
        })?;
    }
    Ok(())
}

/// Az album mezői a szakaszt hordozó mappákba, a tagság érintése nélkül (#1038).
pub(crate) fn mezoket_ir(mappak: &[PathBuf], token: &str, def: &AlbumDef) -> Result<(), String> {
    for mappa in mappak {
        mappaba_ir(mappa, |regi| album_mezok(regi, token, def))
            .map_err(|hiba| format!("Az album mentése nem sikerült: {hiba}"))?;
    }
    Ok(())
}

/// A más mappákban ismert definíció (PicasaPy `_known_album_fields`): mezőnként az első nem
/// üres érték.
fn ismert_mezok(mappak: &[PathBuf], token: &str) -> Option<AlbumDef> {
    let mut def = AlbumDef::default();
    for mappa in mappak {
        let Ok(dok) = pr_ini::iras::betolt_vagy_ures(&mappa.join(".picasa.ini")) else {
            continue;
        };
        for album in albums(&dok).filter(|album| album.token == token) {
            for (cel, ertek) in [
                (&mut def.nev, album.name),
                (&mut def.datum, album.date),
                (&mut def.hely, album.location),
                (&mut def.leiras, album.description),
            ] {
                if let (true, Some(ertek)) = (cel.is_empty(), ertek) {
                    if !ertek.trim().is_empty() {
                        *cel = ertek.to_owned();
                    }
                }
            }
        }
    }
    (def != AlbumDef::default()).then_some(def)
}

/// „Albumhoz adás” (PicasaPy `_add_photos_to_album`): az eddig üres album definíciója az
/// indexből kerül az inibe, utána az index rekordja törlődik; meglévő albumnál a más mappákban
/// ismert mezők pótolják a hiányzót.
pub(crate) fn albumhoz_ad(
    utak: &[PathBuf],
    token: &str,
    index_ut: Option<&Path>,
    tag_mappak: &[PathBuf],
) -> Result<(), String> {
    let hiba = |hiba: pr_index::Hiba| format!("az index nem olvasható: {hiba}");
    let _sor = index_ut.map(crate::index_sor::sorra_var);
    let mut index = match index_ut.filter(|ut| ut.is_file()) {
        Some(ut) => Some(pr_index::Index::megnyit(ut).map_err(hiba)?),
        None => None,
    };
    let fuggo = match &index {
        Some(index) => index
            .ures_albumok()
            .map_err(hiba)?
            .into_iter()
            .find(|album| album.token == token),
        None => None,
    };
    let volt_fuggo = fuggo.is_some();
    let definicio = match fuggo {
        Some(album) => Definicio::Fuggo(AlbumDef {
            nev: album.nev.unwrap_or_default(),
            datum: album.datum,
            hely: album.hely,
            leiras: album.leiras,
            zene: Some((album.zene_be, album.zene)),
        }),
        None => Definicio::Ismert(ismert_mezok(tag_mappak, token)),
    };
    tagokat_ir(utak, token, &definicio)?;
    if let (true, Some(index)) = (volt_fuggo, index.as_mut()) {
        index.ures_albumot_torol(token).map_err(hiba)?;
    }
    Ok(())
}

/// „Eltávolítás az albumból” (#990): mappánként egy írás, a `]star` album a csillagot veszi le.
pub(crate) fn albumbol_kivesz(utak: &[PathBuf], token: &str) -> Result<(), String> {
    for (mappa, nevek) in mappankent(utak) {
        mappaba_ir(mappa, |regi| {
            let mut dok = regi.clone();
            for nev in &nevek {
                dok = dok.albumbol_kiveve(nev, token)?;
            }
            Ok(dok)
        })?;
    }
    Ok(())
}

/// „Album törlése” (PicasaPy `deleteAlbum`): minden mappa, amelynek `.picasa.ini` fájljában
/// van `[.album:token]` szakasz, egy írásban veszíti el a tagságokat, a szakaszban csak a
/// `token=` sor marad; a még csak indexben élő üres album rekordja is törlődik. A mappák az
/// indexéi és az album tagjaié. Az átírt mappákat adja vissza.
pub(crate) fn albumot_torol(
    token: &str,
    tag_mappak: &[PathBuf],
    index_ut: Option<&Path>,
) -> Result<Vec<PathBuf>, String> {
    let hiba = |hiba: pr_index::Hiba| format!("az index nem olvasható: {hiba}");
    let _sor = index_ut.map(crate::index_sor::sorra_var);
    let mut index = match index_ut.filter(|ut| ut.is_file()) {
        Some(ut) => Some(pr_index::Index::megnyit(ut).map_err(hiba)?),
        None => None,
    };
    let mut mappak: std::collections::BTreeSet<PathBuf> = tag_mappak.iter().cloned().collect();
    if let Some(index) = &index {
        mappak.extend(index.mappak().map_err(hiba)?.into_iter().map(|sor| sor.ut));
    }
    let szakasz = szakasz_nev(token);
    let mut atirt = Vec::new();
    for mappa in mappak {
        // a hiányzó vagy olvashatatlan ini-ben nincs mit törölni
        let van = pr_ini::iras::betolt_vagy_ures(&mappa.join(".picasa.ini"))
            .is_ok_and(|dok| dok.section(&szakasz).is_some());
        if !van {
            continue;
        }
        mappaba_ir(&mappa, |regi| regi.album_mindenhol_torolve(token))?;
        atirt.push(mappa);
    }
    if let Some(index) = index.as_mut() {
        index.ures_albumot_torol(token).map_err(hiba)?;
    }
    Ok(atirt)
}

/// A csillagok írása mappánként egy írásban (PicasaPy `toggleStarMany`): a `true` érték
/// `star=yes`, a `false` a kulcs törlése.
#[cfg(test)]
pub(crate) fn csillagot_ir(valtozasok: &[(PathBuf, bool)]) -> Result<(), String> {
    let celok: Vec<(PathBuf, Option<bool>)> = valtozasok
        .iter()
        .map(|(ut, csillag)| (ut.clone(), Some(*csillag)))
        .collect();
    csillagot_valt_vagy_ir(&celok).1
}

type CsillagCsoport = (String, Option<bool>, PathBuf);

/// Nézeten kívüli, memóriában csillag nélküli képeknél (`None`) a lemezen lévő `.picasa.ini`-ből
/// olvassa ki az előző állást, így a levétel sosem ad hozzá csillagot (#1104).
pub(crate) fn csillagot_valt_vagy_ir(
    celok: &[(PathBuf, Option<bool>)],
) -> (Vec<(PathBuf, bool)>, Result<(), String>) {
    let mut mappak: BTreeMap<&Path, Vec<CsillagCsoport>> = BTreeMap::new();
    for (ut, cel) in celok {
        if let (Some(mappa), Some(nev)) = (ut.parent(), ut.file_name()) {
            mappak.entry(mappa).or_default().push((
                nev.to_string_lossy().into_owned(),
                *cel,
                ut.clone(),
            ));
        }
    }
    let mut kiirt = Vec::new();
    for (mappa, kepek) in mappak {
        let mappa_kiirt = std::cell::RefCell::new(Vec::new());
        let eredmeny = mappaba_ir(mappa, |regi| {
            let mut aktualis = Vec::new();
            let mut dok = regi.clone();
            for (nev, cel, ut) in &kepek {
                let csillag = cel.unwrap_or_else(|| !pr_ini::mezok::photo_fields(regi, nev).star);
                dok = if csillag {
                    dok.ertek_beallitva(nev, "star", "yes")?
                } else {
                    dok.kulcs_torolve(nev, "star")?
                };
                aktualis.push((ut.clone(), csillag));
            }
            *mappa_kiirt.borrow_mut() = aktualis;
            Ok(dok)
        });
        match eredmeny {
            Ok(()) => kiirt.extend(mappa_kiirt.into_inner()),
            Err(hiba) => return (kiirt, Err(hiba)),
        }
    }
    (kiirt, Ok(()))
}

#[cfg(test)]
#[path = "keptalca_album_tesztek.rs"]
mod tesztek;
