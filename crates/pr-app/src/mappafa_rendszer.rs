//! A teljes és a figyelt (`watched`) mappafa rendszermappa-rétege.

use std::collections::{HashMap, HashSet};

use super::{
    figyelt_agak, klonoz_iterativ, node_kulcs, osszeg, simplify_megtartva, utvonal_reszei,
    HierNode, MappaBemenet, ROOT_PATH,
};

/// Teljes hierarchia: elöl a rendszermappák a rögzített sorrendjükben (a képes is, a kép
/// nélküli is), utánuk a teljes mappafa (`picasa-mappanezet.md`, "Mindkét gyökér megkapja
/// ugyanazt az öt rendszermappát, ebben a sorrendben").
///
/// Az eredeti Picasa 3.9 (`0x004b6190`, `0x004b7830`, `0x004b0fb0`, `0x004b1c80`) a
/// gyökérre emelt rendszermappákat eltávolítja a szülőjükből, így azok nem jelennek meg
/// kétszer a meghajtó fáján belül, és a kivétel miatt kiürült köztes ágak is elmaradnak.
pub(crate) fn build_full_hierarchy(
    folders: &[MappaBemenet],
    rendszermappak: &[String],
) -> HierNode {
    let teljes = super::build_hierarchy(folders, false, &[]);
    if rendszermappak.is_empty() {
        return teljes;
    }
    let agak = rendszer_agak(&teljes, &[], rendszermappak, true);
    let rendszer_kulcsok = utkulcsok(agak.iter().map(|ag| ag.path.as_str()));
    let mut eredmeny = Vec::with_capacity(agak.len() + teljes.children.len());
    for ag in &agak {
        if let Some(szurt) = klonoz_szurve(ag, &rendszer_kulcsok, true) {
            eredmeny.push(szurt);
        }
    }
    for ag in &teljes.children {
        if let Some(szurt) = klonoz_szurve(ag, &rendszer_kulcsok, false) {
            eredmeny.push(szurt);
        }
    }
    HierNode {
        name: teljes.name.clone(),
        path: teljes.path.clone(),
        own: teljes.own,
        total: teljes.own + osszeg(&eredmeny),
        children: eredmeny,
    }
}

/// Egyszerűsített (`watched`) hierarchia: a figyelt gyökerek ágai, mellettük a
/// rendszermappák (`picasa-mappanezet.md`, "az öt rendszermappa"), az egygyermekes
/// köztes szintek a PicasaPy `simplify()` szerint összevonva (a spec erről hallgat).
///
/// Rendszermappa nem olvad bele a gyermekébe, mert a gyorsparancs célsora maga a
/// mappa. Figyelt ág nélkül a teljes fa marad az alap.
pub(crate) fn build_watched_hierarchy(
    folders: &[MappaBemenet],
    watched_roots: &[String],
    rendszermappak: &[String],
) -> HierNode {
    let teljes = super::build_hierarchy(folders, false, &[]);
    let figyelt = figyelt_agak(&teljes, watched_roots);
    let szukitett = !figyelt.is_empty();
    let mut agak: Vec<HierNode> = if szukitett {
        figyelt.into_iter().map(klonoz_iterativ).collect()
    } else {
        teljes.children.iter().map(klonoz_iterativ).collect()
    };
    let rendszer_agak = rendszer_agak(&teljes, &agak, rendszermappak, szukitett);
    agak.extend(rendszer_agak);
    let gyoker = gyoker_agakkal(&teljes, agak, rendszermappak);
    let rendszer = utkulcsok(rendszermappak.iter().map(String::as_str));
    simplify_megtartva(&gyoker, |node| rendszer.contains(&utkulcs(&node.path)))
}

/// A gyökér alá még felveendő rendszermappák a kapott sorrendben. A már ágként szereplő
/// kimarad; a fában mélyebben meglévő csak `meglevot_is` mellett jön, a részfájával együtt.
fn rendszer_agak(
    teljes: &HierNode,
    agak: &[HierNode],
    rendszermappak: &[String],
    meglevot_is: bool,
) -> Vec<HierNode> {
    let mut felvett = utkulcsok(agak.iter().map(|ag| ag.path.as_str()));
    let mut ujak = Vec::new();
    for mappa in rendszermappak {
        let kulcs = utkulcs(mappa);
        if !felvett.insert(kulcs.clone()) {
            continue;
        }
        let meglevo = keres_kulcsra(teljes, &kulcs);
        if !meglevot_is && meglevo.is_some() {
            continue;
        }
        ujak.push(meglevo.map_or_else(|| ures_mappa(mappa), klonoz_iterativ));
    }
    ujak
}

/// A virtuális gyökér a megadott ágakkal és az átfedés nélküli képszámmal.
fn gyoker_agakkal(teljes: &HierNode, agak: Vec<HierNode>, rendszermappak: &[String]) -> HierNode {
    let rendszer = utkulcsok(rendszermappak.iter().map(String::as_str));
    HierNode {
        name: teljes.name.clone(),
        path: teljes.path.clone(),
        own: teljes.own,
        total: teljes.own + atfedes_nelkuli_osszeg(&agak, &rendszer),
        children: agak,
    }
}

fn utkulcsok<'a>(utak: impl Iterator<Item = &'a str>) -> HashSet<String> {
    utak.map(utkulcs).collect()
}

/// Az útvonal összehasonlítási kulcsa: egységes elválasztó, záró perjel nélkül.
fn utkulcs(ut: &str) -> String {
    let egyseges = ut.replace('\\', "/");
    let levagott = egyseges.trim_end_matches('/');
    let alap = if levagott.is_empty() {
        egyseges.as_str()
    } else {
        levagott
    };
    if cfg!(windows) {
        alap.to_lowercase()
    } else {
        alap.to_owned()
    }
}

fn keres_kulcsra<'a>(root: &'a HierNode, kulcs: &str) -> Option<&'a HierNode> {
    let mut verem = vec![root];
    while let Some(node) = verem.pop() {
        if node.path != ROOT_PATH && utkulcs(&node.path) == kulcs {
            return Some(node);
        }
        verem.extend(node.children.iter());
    }
    None
}

/// Indexelt kép nélküli rendszermappa sora.
fn ures_mappa(ut: &str) -> HierNode {
    HierNode {
        name: utvonal_reszei(ut)
            .last()
            .map_or_else(|| ut.to_owned(), |&resz| resz.to_owned()),
        path: ut.trim_end_matches('/').to_owned(),
        own: 0,
        total: 0,
        children: Vec::new(),
    }
}

/// A gyökér képszáma: a rendszermappa miatt egymásba eső ágak képei egyszer számítanak.
/// Két egymásba ágyazott figyelt gyökér a PicasaPy szerint kétszer számít.
fn atfedes_nelkuli_osszeg(agak: &[HierNode], rendszer: &HashSet<String>) -> u128 {
    let kulcsok = agak.iter().map(|ag| utkulcs(&ag.path)).collect::<Vec<_>>();
    agak.iter()
        .zip(&kulcsok)
        .filter(|(_, kulcs)| {
            !kulcsok.iter().any(|szulo| {
                alatta(kulcs, szulo) && (rendszer.contains(*kulcs) || rendszer.contains(szulo))
            })
        })
        .map(|(ag, _)| ag.total)
        .sum()
}

fn alatta(ut: &str, szulo: &str) -> bool {
    ut.strip_prefix(szulo.trim_end_matches('/'))
        .is_some_and(|maradek| maradek.len() > 1 && maradek.starts_with('/'))
}

/// Iteratívan klónozza a részfát, kihagyva a `kizarando` útvonalkulcsú csomópontokat és az
/// általuk kiüresedett (`own == 0`, gyermektelen) köztes ágakat.
pub(super) fn klonoz_szurve(
    root: &HierNode,
    kizarando: &HashSet<String>,
    gyoker_marad: bool,
) -> Option<HierNode> {
    let mut verem = vec![(root, false)];
    let mut kesz = HashMap::<usize, Option<HierNode>>::new();
    while let Some((node, kesz_e)) = verem.pop() {
        let gyoker = std::ptr::eq(node, root);
        if !kesz_e {
            if (!gyoker || !gyoker_marad) && kizarando.contains(&utkulcs(&node.path)) {
                kesz.insert(node_kulcs(node), None);
                continue;
            }
            verem.push((node, true));
            verem.extend(node.children.iter().rev().map(|gyerek| (gyerek, false)));
            continue;
        }
        let children: Vec<HierNode> = node
            .children
            .iter()
            .filter_map(|gyerek| kesz.remove(&node_kulcs(gyerek)).flatten())
            .collect();
        if (!gyoker || !gyoker_marad)
            && !node.children.is_empty()
            && children.is_empty()
            && node.own == 0
        {
            kesz.insert(node_kulcs(node), None);
            continue;
        }
        let total = node.own + osszeg(&children);
        kesz.insert(
            node_kulcs(node),
            Some(HierNode {
                name: node.name.clone(),
                path: node.path.clone(),
                own: node.own,
                total,
                children,
            }),
        );
    }
    kesz.remove(&node_kulcs(root)).flatten()
}
