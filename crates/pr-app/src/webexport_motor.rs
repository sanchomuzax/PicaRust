//! A `.tpl` sablon végrehajtómotorja: parancsfeldolgozás, targetloop és copy (#991).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use crate::webexport_adat::{
    album_valtozok, cel_oldal_valtozok, kep_hurok_valtozok, parancs_valtozok, AlbumExportAdat,
    WebExportBeallitasok,
};
use crate::webexport_kepek::{megszakitva_ellenorzes, WebExportHiba};
use crate::webexport_sablonok::SablonForras;
use crate::webexport_tpl::{parancsok_ertelmez, renderel_szoveg, Parancs};

/// A teljes `.tpl` futtatás eredménye.
#[derive(Debug, Clone, Default)]
pub(crate) struct WebExportJelentes {
    pub(crate) kimeneti_fajlok: Vec<PathBuf>,
}

struct FutasKornyezet<'a> {
    sablon: &'a SablonForras,
    cel_mappa: &'a Path,
    album: &'a AlbumExportAdat,
    kimenetek: &'a mut Vec<PathBuf>,
    megszakitas: &'a AtomicBool,
}

/// A sablon `index.tpl`-jének végrehajtása a célmappába.
pub(crate) fn webexport_futtatas(
    sablon: &SablonForras,
    cel_mappa: &Path,
    album: &AlbumExportAdat,
    beallitasok: &WebExportBeallitasok,
    megszakitas: &AtomicBool,
) -> Result<WebExportJelentes, WebExportHiba> {
    megszakitva_ellenorzes(megszakitas)?;
    std::fs::create_dir_all(cel_mappa).map_err(|h| WebExportHiba::Hiba(h.to_string()))?;

    let mut valtozok = parancs_valtozok(beallitasok);
    valtozok.extend(album_valtozok(album));
    let mut kimenetek = Vec::new();
    let mut k = FutasKornyezet {
        sablon,
        cel_mappa,
        album,
        kimenetek: &mut kimenetek,
        megszakitas,
    };
    tpl_futtat("index.tpl", &mut k, &mut valtozok)?;
    Ok(WebExportJelentes {
        kimeneti_fajlok: kimenetek,
    })
}

fn tpl_futtat(
    tpl_ut: &str,
    k: &mut FutasKornyezet<'_>,
    valtozok: &mut HashMap<String, String>,
) -> Result<(), WebExportHiba> {
    megszakitva_ellenorzes(k.megszakitas)?;
    let nyers = k.sablon.szoveg_olvas(tpl_ut).map_err(WebExportHiba::Hiba)?;
    let parancsok =
        parancsok_ertelmez(&nyers).map_err(|h| WebExportHiba::Hiba(format!("{tpl_ut}: {h}")))?;

    let mut puffer = String::new();
    for parancs in parancsok {
        megszakitva_ellenorzes(k.megszakitas)?;
        parancs_vegrehajt(&parancs, k, valtozok, &mut puffer)?;
        megszakitva_ellenorzes(k.megszakitas)?;
    }

    let cel_nev = valtozok
        .get("exportFileName")
        .filter(|s| !s.is_empty())
        .map_or("index.html", String::as_str);
    let cel_ut = cel_alatt(k.cel_mappa, cel_nev)?;
    if let Some(szulo) = cel_ut.parent() {
        std::fs::create_dir_all(szulo).map_err(|h| WebExportHiba::Hiba(h.to_string()))?;
    }
    std::fs::write(&cel_ut, puffer).map_err(|h| WebExportHiba::Hiba(h.to_string()))?;
    k.kimenetek.push(cel_ut);
    Ok(())
}

/// A sablon adta név a célmappán belül; a kilépő út hiba, különben megkerülné a felülírásvédelmet.
fn cel_alatt(cel_mappa: &Path, nev: &str) -> Result<PathBuf, WebExportHiba> {
    let mut ut = cel_mappa.to_path_buf();
    for resz in nev.replace('\\', "/").split('/').filter(|s| !s.is_empty()) {
        if resz == ".." || resz.contains(':') {
            return Err(WebExportHiba::Hiba(format!(
                "a sablon a célmappán kívülre írna: {nev}"
            )));
        }
        ut.push(resz);
    }
    Ok(ut)
}

fn parancs_vegrehajt(
    parancs: &Parancs,
    k: &mut FutasKornyezet<'_>,
    valtozok: &mut HashMap<String, String>,
    puffer: &mut String,
) -> Result<(), WebExportHiba> {
    match parancs {
        Parancs::Define { nev, ertek } => {
            valtozok.insert(nev.clone(), ertek.clone());
        }
        Parancs::Include(fajl) => {
            let szoveg = renderel_beillesztve(k.sablon, fajl, valtozok)?;
            puffer.push_str(&szoveg);
        }
        Parancs::Loop { fajl, .. } => {
            for index in 0..k.album.fotok.len() {
                megszakitva_ellenorzes(k.megszakitas)?;
                let mut hurok_valtozok = valtozok.clone();
                hurok_valtozok.extend(kep_hurok_valtozok(&k.album.fotok, index));
                puffer.push_str(&renderel_beillesztve(k.sablon, fajl, &hurok_valtozok)?);
            }
        }
        Parancs::TargetLoop {
            cel_tpl,
            cel_include,
        } => {
            futtat_targetloop(cel_tpl, cel_include, k, valtozok, puffer)?;
        }
        Parancs::Copy { forras, cel } => {
            let tiszta_forras = forras.trim_end_matches(['\\', '/']);
            let tiszta_cel = cel
                .as_deref()
                .unwrap_or(forras.as_str())
                .trim_end_matches(['\\', '/']);
            let cel_ut = cel_alatt(k.cel_mappa, tiszta_cel)?;
            k.sablon
                .masol(tiszta_forras, &cel_ut)
                .map_err(WebExportHiba::Hiba)?;
        }
    }
    Ok(())
}

fn renderel_beillesztve(
    sablon: &SablonForras,
    fajl: &str,
    valtozok: &HashMap<String, String>,
) -> Result<String, WebExportHiba> {
    let tartalom = sablon.szoveg_olvas(fajl).map_err(WebExportHiba::Hiba)?;
    Ok(renderel_szoveg(&tartalom, valtozok))
}

fn futtat_targetloop(
    cel_tpl: &str,
    cel_include: &str,
    k: &mut FutasKornyezet<'_>,
    valtozok: &mut HashMap<String, String>,
    puffer: &mut String,
) -> Result<(), WebExportHiba> {
    let hivatkozo = valtozok
        .get("exportFileName")
        .filter(|s| !s.is_empty())
        .map_or("index.html", String::as_str);
    let (torzs, kiterj) = match hivatkozo.rsplit_once('.') {
        Some((t, kj)) if !t.is_empty() => (t, kj),
        _ => (hivatkozo, "html"),
    };
    let cel_fajlnevek: Vec<String> = (0..k.album.fotok.len())
        .map(|i| format!("{torzs}{i}.{kiterj}"))
        .collect();

    for index in 0..k.album.fotok.len() {
        megszakitva_ellenorzes(k.megszakitas)?;
        let mut cel_valtozok = valtozok.clone();
        cel_valtozok.extend(kep_hurok_valtozok(&k.album.fotok, index));
        cel_valtozok.extend(cel_oldal_valtozok(&cel_fajlnevek, index, hivatkozo));
        cel_valtozok.insert("exportFileName".to_owned(), cel_fajlnevek[index].clone());
        tpl_futtat(cel_tpl, k, &mut cel_valtozok)?;
        megszakitva_ellenorzes(k.megszakitas)?;
        let mut include_valtozok = cel_valtozok;
        include_valtozok.insert("targetPath".to_owned(), cel_fajlnevek[index].clone());
        puffer.push_str(&renderel_beillesztve(
            k.sablon,
            cel_include,
            &include_valtozok,
        )?);
    }
    Ok(())
}
