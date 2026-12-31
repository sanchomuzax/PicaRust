//! A beépített és felhasználói webexport-sablonok katalógusa (#991, #534, #4611).

use std::path::{Path, PathBuf};

use crate::webexport_tpl::fejlec_ertelmez;

/// Egy beépített vagy lemezen lévő webexport-sablon forrása.
#[derive(Debug, Clone)]
pub(crate) enum SablonForras {
    Csomagolt(&'static [(&'static str, &'static [u8])]),
    Mappa(PathBuf),
}

impl SablonForras {
    /// Egyetlen szöveges sablonfájl kiolvasása (pl. `index.tpl` vagy `assets/extra.css`).
    pub(crate) fn szoveg_olvas(&self, relativ: &str) -> Result<String, String> {
        let bajtok = self.bajtok_olvas(relativ)?;
        String::from_utf8(bajtok)
            .map_err(|h| format!("a sablonfájl nem érvényes UTF-8 ({relativ}): {h}"))
    }

    /// Bináris vagy szöveges állomány olvasása a sablonból.
    pub(crate) fn bajtok_olvas(&self, relativ: &str) -> Result<Vec<u8>, String> {
        let tiszta = relativ.replace('\\', "/");
        match self {
            Self::Csomagolt(fajlok) => fajlok
                .iter()
                .find(|(ut, _)| *ut == tiszta)
                .map(|(_, adat)| (*adat).to_vec())
                .ok_or_else(|| format!("a sablonfájl nem található: {tiszta}")),
            Self::Mappa(gyoker) => {
                let mut ut = gyoker.clone();
                for resz in tiszta.split('/').filter(|s| !s.is_empty()) {
                    ut = ut.join(resz);
                }
                std::fs::read(&ut)
                    .map_err(|h| format!("a sablonfájl nem olvasható ({}): {h}", ut.display()))
            }
        }
    }

    /// Statikus fájl vagy alkönyvtár rekurzív másolása a célba (`copy` parancs).
    pub(crate) fn masol(&self, forras: &str, cel_alap: &Path) -> Result<(), String> {
        let tiszta = forras.replace('\\', "/");
        let tiszta = tiszta.trim_matches('/');
        if tiszta.is_empty() {
            return Err("ures copy forrasutvonal".to_owned());
        }
        match self {
            Self::Csomagolt(fajlok) => {
                let elotag = format!("{tiszta}/");
                let mut talalt = false;
                for (ut, adat) in *fajlok {
                    if *ut == tiszta {
                        if let Some(szulo) = cel_alap.parent() {
                            std::fs::create_dir_all(szulo).map_err(|h| h.to_string())?;
                        }
                        std::fs::write(cel_alap, adat).map_err(|h| h.to_string())?;
                        talalt = true;
                    } else if let Some(rel) = ut.strip_prefix(&elotag) {
                        let mut cel = cel_alap.to_path_buf();
                        for resz in rel.split('/').filter(|s| !s.is_empty()) {
                            cel = cel.join(resz);
                        }
                        if let Some(szulo) = cel.parent() {
                            std::fs::create_dir_all(szulo).map_err(|h| h.to_string())?;
                        }
                        std::fs::write(&cel, adat).map_err(|h| h.to_string())?;
                        talalt = true;
                    }
                }
                if !talalt {
                    return Err(format!("a copy forrása nem található: {tiszta}"));
                }
                Ok(())
            }
            Self::Mappa(gyoker) => {
                let mut teljes_forras = gyoker.clone();
                for resz in tiszta.split('/').filter(|s| !s.is_empty()) {
                    teljes_forras = teljes_forras.join(resz);
                }
                if !teljes_forras.exists() {
                    return Err(format!(
                        "a copy forrása nem található: {}",
                        teljes_forras.display()
                    ));
                }
                if teljes_forras.is_dir() {
                    mappa_masolasa(&teljes_forras, cel_alap)
                } else {
                    if let Some(szulo) = cel_alap.parent() {
                        std::fs::create_dir_all(szulo).map_err(|h| h.to_string())?;
                    }
                    std::fs::copy(&teljes_forras, cel_alap)
                        .map(|_| ())
                        .map_err(|h| h.to_string())
                }
            }
        }
    }
}

fn mappa_masolasa(forras: &Path, cel: &Path) -> Result<(), String> {
    std::fs::create_dir_all(cel).map_err(|h| h.to_string())?;
    for bejegyzes in std::fs::read_dir(forras).map_err(|h| h.to_string())? {
        let bejegyzes = bejegyzes.map_err(|h| h.to_string())?;
        let forras_ut = bejegyzes.path();
        let cel_ut = cel.join(bejegyzes.file_name());
        if forras_ut.is_dir() {
            mappa_masolasa(&forras_ut, &cel_ut)?;
        } else {
            std::fs::copy(&forras_ut, &cel_ut).map_err(|h| h.to_string())?;
        }
    }
    Ok(())
}

/// Egy sablon leíró adata a választólista számára.
#[derive(Debug, Clone)]
pub(crate) struct SablonInfo {
    pub(crate) id: String,
    pub(crate) nev: String,
    pub(crate) leiras: String,
    pub(crate) forras: SablonForras,
    pub(crate) elonezet_ut: Option<PathBuf>,
}

macro_rules! kep_sablon {
    ($id:literal) => {
        &[
            (
                "index.tpl",
                include_bytes!(concat!("../webexport_sablonok/", $id, "/index.tpl")),
            ),
            (
                "imagetarget.tpl",
                include_bytes!(concat!("../webexport_sablonok/", $id, "/imagetarget.tpl")),
            ),
            (
                "includedtarget.html",
                include_bytes!(concat!(
                    "../webexport_sablonok/",
                    $id,
                    "/includedtarget.html"
                )),
            ),
            (
                "header.html",
                include_bytes!(concat!("../webexport_sablonok/", $id, "/header.html")),
            ),
            (
                "footer.html",
                include_bytes!(concat!("../webexport_sablonok/", $id, "/footer.html")),
            ),
            (
                "itemheader.html",
                include_bytes!(concat!("../webexport_sablonok/", $id, "/itemheader.html")),
            ),
            (
                "imagelistheader.html",
                include_bytes!(concat!(
                    "../webexport_sablonok/",
                    $id,
                    "/imagelistheader.html"
                )),
            ),
            (
                "imagelistelement.html",
                include_bytes!(concat!(
                    "../webexport_sablonok/",
                    $id,
                    "/imagelistelement.html"
                )),
            ),
            (
                "imagelistfooter.html",
                include_bytes!(concat!(
                    "../webexport_sablonok/",
                    $id,
                    "/imagelistfooter.html"
                )),
            ),
            (
                "targetlistheader.html",
                include_bytes!(concat!(
                    "../webexport_sablonok/",
                    $id,
                    "/targetlistheader.html"
                )),
            ),
            (
                "targetlistelement.html",
                include_bytes!(concat!(
                    "../webexport_sablonok/",
                    $id,
                    "/targetlistelement.html"
                )),
            ),
            (
                "targetlistfooter.html",
                include_bytes!(concat!(
                    "../webexport_sablonok/",
                    $id,
                    "/targetlistfooter.html"
                )),
            ),
            (
                "style.css",
                include_bytes!(concat!("../webexport_sablonok/", $id, "/style.css")),
            ),
            (
                "assets/extra.css",
                include_bytes!(concat!("../webexport_sablonok/", $id, "/assets/extra.css")),
            ),
            (
                "preview.svg",
                include_bytes!(concat!("../webexport_sablonok/", $id, "/preview.svg")),
            ),
        ]
    };
}

macro_rules! keretes_sablon {
    ($id:literal) => {
        &[
            (
                "index.tpl",
                include_bytes!(concat!("../webexport_sablonok/", $id, "/index.tpl")),
            ),
            (
                "frameindex.tpl",
                include_bytes!(concat!("../webexport_sablonok/", $id, "/frameindex.tpl")),
            ),
            (
                "imagetarget.tpl",
                include_bytes!(concat!("../webexport_sablonok/", $id, "/imagetarget.tpl")),
            ),
            (
                "includedtarget.html",
                include_bytes!(concat!(
                    "../webexport_sablonok/",
                    $id,
                    "/includedtarget.html"
                )),
            ),
            (
                "empty-index.html",
                include_bytes!(concat!("../webexport_sablonok/", $id, "/empty-index.html")),
            ),
            (
                "empty-target.html",
                include_bytes!(concat!("../webexport_sablonok/", $id, "/empty-target.html")),
            ),
            (
                "header.html",
                include_bytes!(concat!("../webexport_sablonok/", $id, "/header.html")),
            ),
            (
                "footer.html",
                include_bytes!(concat!("../webexport_sablonok/", $id, "/footer.html")),
            ),
            (
                "frameheader.html",
                include_bytes!(concat!("../webexport_sablonok/", $id, "/frameheader.html")),
            ),
            (
                "framefooter.html",
                include_bytes!(concat!("../webexport_sablonok/", $id, "/framefooter.html")),
            ),
            (
                "framethumbnail.html",
                include_bytes!(concat!(
                    "../webexport_sablonok/",
                    $id,
                    "/framethumbnail.html"
                )),
            ),
            (
                "initialimageframe.html",
                include_bytes!(concat!(
                    "../webexport_sablonok/",
                    $id,
                    "/initialimageframe.html"
                )),
            ),
            (
                "itemheader.html",
                include_bytes!(concat!("../webexport_sablonok/", $id, "/itemheader.html")),
            ),
            (
                "imagelistheader.html",
                include_bytes!(concat!(
                    "../webexport_sablonok/",
                    $id,
                    "/imagelistheader.html"
                )),
            ),
            (
                "imagelistelement.html",
                include_bytes!(concat!(
                    "../webexport_sablonok/",
                    $id,
                    "/imagelistelement.html"
                )),
            ),
            (
                "imagelistfooter.html",
                include_bytes!(concat!(
                    "../webexport_sablonok/",
                    $id,
                    "/imagelistfooter.html"
                )),
            ),
            (
                "targetlistheader.html",
                include_bytes!(concat!(
                    "../webexport_sablonok/",
                    $id,
                    "/targetlistheader.html"
                )),
            ),
            (
                "targetlistelement.html",
                include_bytes!(concat!(
                    "../webexport_sablonok/",
                    $id,
                    "/targetlistelement.html"
                )),
            ),
            (
                "targetlistfooter.html",
                include_bytes!(concat!(
                    "../webexport_sablonok/",
                    $id,
                    "/targetlistfooter.html"
                )),
            ),
            (
                "style.css",
                include_bytes!(concat!("../webexport_sablonok/", $id, "/style.css")),
            ),
            (
                "assets/extra.css",
                include_bytes!(concat!("../webexport_sablonok/", $id, "/assets/extra.css")),
            ),
            (
                "preview.svg",
                include_bytes!(concat!("../webexport_sablonok/", $id, "/preview.svg")),
            ),
        ]
    };
}

const XML_SABLON: &[(&str, &[u8])] = &[
    (
        "index.tpl",
        include_bytes!("../webexport_sablonok/xml/index.tpl"),
    ),
    (
        "header.xml",
        include_bytes!("../webexport_sablonok/xml/header.xml"),
    ),
    (
        "imagelistelement.xml",
        include_bytes!("../webexport_sablonok/xml/imagelistelement.xml"),
    ),
    (
        "footer.xml",
        include_bytes!("../webexport_sablonok/xml/footer.xml"),
    ),
    (
        "preview.svg",
        include_bytes!("../webexport_sablonok/xml/preview.svg"),
    ),
];

const FEHER_SABLON: &[(&str, &[u8])] = kep_sablon!("feher");
const FEKETE_SABLON: &[(&str, &[u8])] = kep_sablon!("fekete");
const SZURKE_SABLON: &[(&str, &[u8])] = kep_sablon!("szurke");
const FEHER_KERET_SABLON: &[(&str, &[u8])] = keretes_sablon!("feher-keret");
const FEKETE_KERET_SABLON: &[(&str, &[u8])] = keretes_sablon!("fekete-keret");
const SZURKE_KERET_SABLON: &[(&str, &[u8])] = keretes_sablon!("szurke-keret");

type BeepitettKeszletElem = (&'static str, &'static [(&'static str, &'static [u8])]);

const BEEPITETT_KESZLET: [BeepitettKeszletElem; 7] = [
    ("feher", FEHER_SABLON),
    ("feher-keret", FEHER_KERET_SABLON),
    ("fekete", FEKETE_SABLON),
    ("fekete-keret", FEKETE_KERET_SABLON),
    ("szurke", SZURKE_SABLON),
    ("szurke-keret", SZURKE_KERET_SABLON),
    ("xml", XML_SABLON),
];

/// A felhasználó saját sablonjainak mappája (`XDG_DATA_HOME/picasapy/webexport/templates`).
pub(crate) fn felhasznaloi_sablon_mappa() -> Option<PathBuf> {
    let alap = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| crate::beallitas_tar::sajat_mappa().map(|h| h.join(".local").join("share")))?;
    Some(alap.join("picasapy").join("webexport").join("templates"))
}

/// A csomagolt hét gyári sablon abc sorrendben.
pub(crate) fn csomagolt_sablonok() -> Vec<SablonInfo> {
    BEEPITETT_KESZLET
        .into_iter()
        .map(|(id, fajlok)| {
            let forras = SablonForras::Csomagolt(fajlok);
            let fejlec = forras
                .szoveg_olvas("index.tpl")
                .map(|sz| fejlec_ertelmez(&sz))
                .unwrap_or_default();
            SablonInfo {
                id: id.to_owned(),
                nev: if fejlec.nev.is_empty() {
                    id.to_owned()
                } else {
                    fejlec.nev
                },
                leiras: crate::programnev::felirat(&fejlec.leiras),
                forras,
                elonezet_ut: None,
            }
        })
        .collect()
}

/// A csomagolt sablonok, majd a felhasználó saját sablonjai (ütköző azonosító nélkül).
pub(crate) fn osszes_sablon(egyeni_mappa: Option<&Path>) -> Vec<SablonInfo> {
    let mut eredmeny = csomagolt_sablonok();
    let alap_mappa = match egyeni_mappa {
        Some(m) => Some(m.to_path_buf()),
        None => felhasznaloi_sablon_mappa(),
    };
    let Some(gyoker) = alap_mappa.filter(|m| m.is_dir()) else {
        return eredmeny;
    };
    let Ok(olvaso) = std::fs::read_dir(&gyoker) else {
        return eredmeny;
    };
    let mut konyvtarak: Vec<PathBuf> = olvaso
        .filter_map(|bejegyzes| bejegyzes.ok().map(|b| b.path()))
        .filter(|ut| ut.is_dir())
        .collect();
    konyvtarak.sort_by_key(|ut| ut.file_name().unwrap_or_default().to_os_string());
    for ut in konyvtarak {
        let Some(id) = ut.file_name().and_then(|n| n.to_str()).map(str::to_owned) else {
            continue;
        };
        if eredmeny.iter().any(|s| s.id == id) {
            continue;
        }
        let index_ut = ut.join("index.tpl");
        let Ok(index_szoveg) = std::fs::read_to_string(&index_ut) else {
            continue;
        };
        let fejlec = fejlec_ertelmez(&index_szoveg);
        let elonezet = ["preview.svg", "preview.png", "preview.jpg"]
            .into_iter()
            .map(|n| ut.join(n))
            .find(|p| p.is_file());
        eredmeny.push(SablonInfo {
            id: id.clone(),
            nev: if fejlec.nev.is_empty() {
                id
            } else {
                fejlec.nev
            },
            leiras: crate::programnev::felirat(&fejlec.leiras),
            forras: SablonForras::Mappa(ut),
            elonezet_ut: elonezet,
        });
    }
    eredmeny
}

/// A HTML mód eredeti Picasa-sorrendje: az első 6 sablon + xml, utána az egyéni sablonok.
pub(crate) fn html_sablon_sorrend(sablonok: &[SablonInfo]) -> Vec<usize> {
    const SORREND: [&str; 7] = [
        "szurke",
        "fekete",
        "feher",
        "szurke-keret",
        "fekete-keret",
        "feher-keret",
        "xml",
    ];
    let mut indexek = Vec::with_capacity(sablonok.len());
    for id in SORREND {
        if let Some(pos) = sablonok.iter().position(|s| s.id == id) {
            indexek.push(pos);
        }
    }
    for (pos, sablon) in sablonok.iter().enumerate() {
        if !SORREND.contains(&sablon.id.as_str()) {
            indexek.push(pos);
        }
    }
    indexek
}
