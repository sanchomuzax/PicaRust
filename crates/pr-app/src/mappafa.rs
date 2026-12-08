//! A lapos mappalistából felépített, változtathatatlan hierarchia.

use std::collections::{BTreeSet, HashMap, HashSet};

/// A PicasaPy `ROOT_PATH` értéke: a virtuális gyökér nem valódi mappát jelöl.
pub const ROOT_PATH: &str = "";

/// Egy lapos mappalista útvonala és saját képszáma.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MappaBemenet {
    pub path: String,
    pub count: u128,
}

/// Egy mappafa-csomópont. A mezők csak olvashatók, a módosítás új fát ad.
#[derive(Debug)]
pub struct HierNode {
    name: String,
    path: String,
    own: u128,
    total: u128,
    children: Vec<HierNode>,
}

impl Clone for HierNode {
    fn clone(&self) -> Self {
        klonoz_iterativ(self)
    }
}

impl PartialEq for HierNode {
    fn eq(&self, other: &Self) -> bool {
        let mut vizsgalando = vec![(self, other)];
        while let Some((bal, jobb)) = vizsgalando.pop() {
            if bal.name != jobb.name
                || bal.path != jobb.path
                || bal.own != jobb.own
                || bal.total != jobb.total
                || bal.children.len() != jobb.children.len()
            {
                return false;
            }
            vizsgalando.extend(bal.children.iter().zip(&jobb.children));
        }
        true
    }
}

impl Eq for HierNode {}

impl Drop for HierNode {
    fn drop(&mut self) {
        let mut feldolgozando = std::mem::take(&mut self.children);
        while let Some(mut node) = feldolgozando.pop() {
            feldolgozando.append(&mut node.children);
        }
    }
}

impl HierNode {
    /// A megjelenő név, tömörített láncnál annak teljes neve.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// A valódi mappaútvonal vagy a virtuális gyökér üres útvonala.
    pub fn path(&self) -> &str {
        &self.path
    }

    /// A csomópont saját képeinek száma.
    pub fn own(&self) -> u128 {
        self.own
    }

    /// A csomópont és minden leszármazott képeinek száma.
    pub fn total(&self) -> u128 {
        self.total
    }

    /// A gyermekcsomópontok rendezett, változtathatatlan nézete.
    pub fn children(&self) -> &[HierNode] {
        &self.children
    }
}

/// A lapított fanézet egyik sora.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sor {
    kind: SorFajta,
    name: String,
    path: String,
    depth: usize,
    count: u128,
    own: u128,
    has_children: bool,
    expanded: bool,
    mentetlen: Option<bool>,
    mentes_ut: Option<String>,
}

impl Sor {
    /// A sor típusa.
    pub fn kind(&self) -> SorFajta {
        self.kind
    }

    /// A megjelenő név.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// A mappához tartozó útvonal.
    pub fn path(&self) -> &str {
        &self.path
    }

    /// A virtuális gyökér mélysége nulla.
    pub fn depth(&self) -> usize {
        self.depth
    }

    /// A részfa képeinek száma.
    pub fn count(&self) -> u128 {
        self.count
    }

    /// A mappa saját képeinek száma.
    pub fn own(&self) -> u128 {
        self.own
    }

    /// Jelzi, hogy van-e a szűrő szerint látható gyermek.
    pub fn has_children(&self) -> bool {
        self.has_children
    }

    /// Jelzi, hogy a sor gyermekei megjelennek-e.
    pub fn expanded(&self) -> bool {
        self.expanded
    }

    /// A szűrt nézetben igaz, ha a sor maga a célmappák között van.
    pub fn mentetlen(&self) -> Option<bool> {
        self.mentetlen
    }

    /// A szűrt nézet céljának eredeti útvonala.
    pub fn mentes_ut(&self) -> Option<&str> {
        self.mentes_ut.as_deref()
    }
}

/// A lapított sor megkülönbözteti a virtuális gyökeret a valódi mappától.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SorFajta {
    Gyoker,
    Mappa,
}

impl SorFajta {
    /// A PicasaPy sorformátumában használt típusnév.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Gyoker => "root",
            Self::Mappa => "folder",
        }
    }
}

#[derive(Debug)]
struct EpitoCsomopont {
    name: String,
    own: u128,
    real_path: Option<String>,
    children: Vec<EpitoCsomopont>,
    child_index: HashMap<String, usize>,
}

impl EpitoCsomopont {
    fn uj(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            own: 0,
            real_path: None,
            children: Vec::new(),
            child_index: HashMap::new(),
        }
    }
}

fn gyermek_indexe(szulo: &mut EpitoCsomopont, nev: &str) -> usize {
    if let Some(index) = szulo.child_index.get(nev) {
        *index
    } else {
        let index = szulo.children.len();
        szulo.children.push(EpitoCsomopont::uj(nev));
        szulo.child_index.insert(nev.to_owned(), index);
        index
    }
}

fn utvonal_reszei(ut: &str) -> Vec<&str> {
    ut.split(['/', '\\'])
        .filter(|resz| !resz.is_empty())
        .collect()
}

fn beszur(gyoker: &mut EpitoCsomopont, ut: &str, kep_db: u128) {
    let reszek = utvonal_reszei(ut);
    if reszek.is_empty() {
        return;
    }

    let mut szulo = gyoker;
    if ut.starts_with('/') {
        let index = gyermek_indexe(szulo, "/");
        szulo = &mut szulo.children[index];
    }

    for (index, resz) in reszek.iter().enumerate() {
        let gyerek_index = gyermek_indexe(szulo, resz);
        let gyerek = &mut szulo.children[gyerek_index];
        if index + 1 == reszek.len() {
            gyerek.own += kep_db;
            gyerek.real_path = Some(ut.to_owned());
        }
        szulo = gyerek;
    }
}

fn osszeg(gyerekek: &[HierNode]) -> u128 {
    gyerekek.iter().map(|gyerek| gyerek.total).sum()
}

fn osszefuz(szulo: &str, nev: &str) -> String {
    if szulo.is_empty() || szulo == "/" {
        format!("{szulo}{nev}")
    } else {
        format!("{szulo}/{nev}")
    }
}

struct FagyasztottAdat {
    name: String,
    path: String,
    own: u128,
    children: Vec<usize>,
}

fn befagyaszt(nyers: EpitoCsomopont) -> HierNode {
    let mut adatok = Vec::<FagyasztottAdat>::new();
    let mut verem: Vec<(EpitoCsomopont, Option<usize>, String)> =
        vec![(nyers, None, String::new())];
    while let Some((mut csomopont, szulo, szulo_ut)) = verem.pop() {
        csomopont
            .children
            .sort_by_cached_key(|gyerek| gyerek.name.to_lowercase());
        let szamitott_ut = if csomopont.name == "/" {
            "/".to_owned()
        } else {
            osszefuz(&szulo_ut, &csomopont.name)
        };
        let ut = csomopont
            .real_path
            .take()
            .unwrap_or_else(|| szamitott_ut.clone());
        let index = adatok.len();
        adatok.push(FagyasztottAdat {
            name: csomopont.name,
            path: ut,
            own: csomopont.own,
            children: Vec::new(),
        });
        if let Some(szulo_index) = szulo {
            adatok[szulo_index].children.push(index);
        }
        for gyerek in std::mem::take(&mut csomopont.children).into_iter().rev() {
            verem.push((gyerek, Some(index), szamitott_ut.clone()));
        }
    }

    let mut felek = std::iter::repeat_with(|| None)
        .take(adatok.len())
        .collect::<Vec<Option<HierNode>>>();
    for index in (0..adatok.len()).rev() {
        let gyerek_indexek = std::mem::take(&mut adatok[index].children);
        let mut children = Vec::with_capacity(gyerek_indexek.len());
        for gyerek_index in gyerek_indexek {
            if let Some(gyerek) = felek[gyerek_index].take() {
                children.push(gyerek);
            }
        }
        let total = adatok[index].own + osszeg(&children);
        felek[index] = Some(HierNode {
            name: std::mem::take(&mut adatok[index].name),
            path: std::mem::take(&mut adatok[index].path),
            own: adatok[index].own,
            total,
            children,
        });
    }
    felek[0].take().unwrap_or_else(|| HierNode {
        name: String::new(),
        path: ROOT_PATH.to_owned(),
        own: 0,
        total: 0,
        children: Vec::new(),
    })
}

/// Hierarchiát épít a lapos mappalistából.
///
/// Az egyszerűsített változat a PicasaPy mért viselkedése szerint először a
/// figyelt ágakra szűkít, majd összevonja az egygyermekes, saját kép nélküli
/// köztes szinteket. Üres vagy nem található figyelőlista mellett a teljes fa marad.
pub fn build_hierarchy(
    folders: &[MappaBemenet],
    simplified: bool,
    watched_roots: &[String],
) -> HierNode {
    let mut nyers = EpitoCsomopont::uj("");
    for mappa in folders {
        beszur(&mut nyers, &mappa.path, mappa.count);
    }
    let mut root = befagyaszt(nyers);
    if simplified {
        root = figyelt_gyokerekre_szur(root, watched_roots);
        root = simplify(&root);
    }
    root
}

/// Teljes hierarchia: elöl a rendszermappák a rögzített sorrendjükben (a képes is, a kép
/// nélküli is), utánuk a teljes mappafa (`picasa-mappanezet.md`, "Mindkét gyökér megkapja
/// ugyanazt az öt rendszermappát, ebben a sorrendben").
pub(crate) fn build_full_hierarchy(
    folders: &[MappaBemenet],
    rendszermappak: &[String],
) -> HierNode {
    let teljes = build_hierarchy(folders, false, &[]);
    if rendszermappak.is_empty() {
        return teljes;
    }
    let mut agak = rendszer_agak(&teljes, &[], rendszermappak, true);
    // a rendszermappaként már felvett felső ág nem szerepel kétszer
    let rendszer_kulcsok = utkulcsok(agak.iter().map(|ag| ag.path.as_str()));
    agak.extend(
        teljes
            .children
            .iter()
            .filter(|ag| !rendszer_kulcsok.contains(&utkulcs(&ag.path)))
            .map(klonoz_iterativ),
    );
    gyoker_agakkal(&teljes, agak, rendszermappak)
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
    let teljes = build_hierarchy(folders, false, &[]);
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

fn node_kulcs(node: &HierNode) -> usize {
    std::ptr::from_ref(node) as usize
}

fn klonoz_iterativ(root: &HierNode) -> HierNode {
    let mut verem = vec![(root, false)];
    let mut kesz = HashMap::<usize, HierNode>::new();
    while let Some((node, kesz_e)) = verem.pop() {
        if kesz_e {
            let children = node
                .children
                .iter()
                .filter_map(|gyerek| kesz.remove(&node_kulcs(gyerek)))
                .collect();
            kesz.insert(
                node_kulcs(node),
                HierNode {
                    name: node.name.clone(),
                    path: node.path.clone(),
                    own: node.own,
                    total: node.total,
                    children,
                },
            );
        } else {
            verem.push((node, true));
            verem.extend(node.children.iter().rev().map(|gyerek| (gyerek, false)));
        }
    }
    kesz.remove(&node_kulcs(root)).unwrap_or_else(|| HierNode {
        name: root.name.clone(),
        path: root.path.clone(),
        own: root.own,
        total: root.total,
        children: Vec::new(),
    })
}

/// Összevonja az egygyermekes, saját fotó nélküli köztes szinteket.
///
/// A virtuális gyökér mindig külön sor marad.
pub fn simplify(root: &HierNode) -> HierNode {
    simplify_megtartva(root, |_| false)
}

/// A `megtart` szerinti csomópontok akkor is önálló sorok maradnak, ha egy gyermekük van.
fn simplify_megtartva(root: &HierNode, megtart: impl Fn(&HierNode) -> bool) -> HierNode {
    let virtualis_gyoker = root.path == ROOT_PATH && root.name.is_empty();
    let mut verem = vec![(root, false)];
    let mut kesz = HashMap::<usize, HierNode>::new();
    while let Some((node, kesz_e)) = verem.pop() {
        if !kesz_e {
            verem.push((node, true));
            verem.extend(node.children.iter().rev().map(|gyerek| (gyerek, false)));
            continue;
        }

        let mut children = node
            .children
            .iter()
            .filter_map(|gyerek| kesz.remove(&node_kulcs(gyerek)))
            .collect::<Vec<_>>();
        let uj = if !(virtualis_gyoker && std::ptr::eq(node, root))
            && node.own == 0
            && children.len() == 1
            && !megtart(node)
        {
            let mut egyetlen = children.remove(0);
            egyetlen.name = if node.name == "/" {
                format!("/{}", egyetlen.name)
            } else {
                format!("{}/{}", node.name, egyetlen.name)
            };
            egyetlen
        } else {
            HierNode {
                name: node.name.clone(),
                path: node.path.clone(),
                own: node.own,
                total: node.total,
                children,
            }
        };
        kesz.insert(node_kulcs(node), uj);
    }
    kesz.remove(&node_kulcs(root)).unwrap_or_else(|| HierNode {
        name: root.name.clone(),
        path: root.path.clone(),
        own: root.own,
        total: root.total,
        children: Vec::new(),
    })
}

fn keres<'a>(root: &'a HierNode, ut: &str) -> Option<&'a HierNode> {
    let mut verem = vec![root];
    while let Some(node) = verem.pop() {
        if node.path == ut {
            return Some(node);
        }
        for gyerek in node.children.iter().rev() {
            let prefix = format!("{}/", gyerek.path.trim_end_matches('/'));
            if ut == gyerek.path || ut.starts_with(&prefix) {
                verem.push(gyerek);
            }
        }
    }
    None
}

/// A figyelt gyökerek csomópontjai; a két karakternél rövidebb bejegyzések kimaradnak.
fn figyelt_agak<'a>(root: &'a HierNode, watched_roots: &[String]) -> Vec<&'a HierNode> {
    let utak = watched_roots
        .iter()
        .filter(|ut| ut.chars().count() >= 3)
        .collect::<BTreeSet<_>>();
    utak.into_iter()
        .filter_map(|ut| {
            let levagott = ut.trim_end_matches('/');
            let keresett = if levagott.is_empty() {
                ut.as_str()
            } else {
                levagott
            };
            keres(root, keresett)
        })
        .filter(|csomopont| !std::ptr::eq(*csomopont, root))
        .collect()
}

fn figyelt_gyokerekre_szur(root: HierNode, watched_roots: &[String]) -> HierNode {
    let szukitett = {
        let agak = figyelt_agak(&root, watched_roots);
        (!agak.is_empty()).then(|| HierNode {
            name: root.name.clone(),
            path: root.path.clone(),
            own: root.own,
            total: agak.iter().map(|ag| ag.total).sum(),
            children: agak.into_iter().map(klonoz_iterativ).collect(),
        })
    };
    szukitett.unwrap_or(root)
}

/// Visszaadja azon csomópontok útvonalát, amelyeknek van gyermekük.
pub fn expandable_paths(root: &HierNode) -> BTreeSet<String> {
    let mut utak = BTreeSet::new();
    let mut verem = vec![root];
    while let Some(node) = verem.pop() {
        if !node.children.is_empty() {
            utak.insert(node.path.clone());
        }
        verem.extend(node.children.iter());
    }
    utak
}

/// Kinyitott útvonalak szerint megjelenítendő sorokká lapítja a fát.
pub fn flatten<I, S>(root: &HierNode, expanded: I) -> Vec<Sor>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let open = expanded
        .into_iter()
        .map(|ut| ut.as_ref().to_owned())
        .collect::<HashSet<_>>();
    let mut sorok = Vec::new();
    let mut verem = vec![(root, 0, SorFajta::Gyoker)];
    while let Some((node, depth, kind)) = verem.pop() {
        let expanded = open.contains(&node.path) && !node.children.is_empty();
        sorok.push(Sor {
            kind,
            name: node.name.clone(),
            path: node.path.clone(),
            depth,
            count: node.total,
            own: node.own,
            has_children: !node.children.is_empty(),
            expanded,
            mentetlen: None,
            mentes_ut: None,
        });
        if expanded {
            verem.extend(
                node.children
                    .iter()
                    .rev()
                    .map(|gyerek| (gyerek, depth + 1, SorFajta::Mappa)),
            );
        }
    }
    sorok
}

fn mentett_ut(
    node: &HierNode,
    cel_terkep: &HashMap<String, String>,
    alak: &impl Fn(&str) -> String,
) -> String {
    if node.path == ROOT_PATH {
        String::new()
    } else {
        cel_terkep
            .get(&alak(&node.path))
            .cloned()
            .unwrap_or_default()
    }
}

fn tartalmaz_celt(
    root: &HierNode,
    cel_terkep: &HashMap<String, String>,
    alak: &impl Fn(&str) -> String,
    gyorsitotar: &mut HashMap<String, bool>,
) -> bool {
    let mut verem = vec![(root, false)];
    while let Some((node, kesz_e)) = verem.pop() {
        if gyorsitotar.contains_key(&node.path) {
            continue;
        }
        if !kesz_e {
            verem.push((node, true));
            verem.extend(
                node.children
                    .iter()
                    .rev()
                    .filter(|gyerek| !gyorsitotar.contains_key(&gyerek.path))
                    .map(|gyerek| (gyerek, false)),
            );
            continue;
        }

        let van_cel = !mentett_ut(node, cel_terkep, alak).is_empty()
            || node
                .children
                .iter()
                .any(|gyerek| gyorsitotar.get(&gyerek.path).copied().unwrap_or(false));
        gyorsitotar.insert(node.path.clone(), van_cel);
    }
    gyorsitotar.get(&root.path).copied().unwrap_or(false)
}

/// A célmappákat és őseiket tartalmazó szűrt sorokat adja vissza.
///
/// Az `alak` mindkét útvonalból az összehasonlításhoz használt kulcsot készíti,
/// így a rendszerfüggő és az indexelt útvonalformák is egyeztethetők. A sor a
/// cél eredeti alakját is őrzi.
pub fn szurt_sorok<I, S, F>(root: &HierNode, celok: I, alak: F) -> Vec<Sor>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
    F: Fn(&str) -> String,
{
    let mut cel_terkep = HashMap::new();
    for cel in celok {
        let eredeti = cel.as_ref().to_owned();
        cel_terkep.insert(alak(&eredeti), eredeti);
    }
    let mut gyorsitotar = HashMap::new();
    tartalmaz_celt(root, &cel_terkep, &alak, &mut gyorsitotar);
    let mut sorok = Vec::new();
    let mut verem = vec![(root, 0, SorFajta::Gyoker)];
    while let Some((node, depth, kind)) = verem.pop() {
        let cel_gyerekek = node
            .children
            .iter()
            .filter(|gyerek| gyorsitotar.get(&gyerek.path).copied().unwrap_or(false))
            .collect::<Vec<_>>();
        let cel = mentett_ut(node, &cel_terkep, &alak);
        sorok.push(Sor {
            kind,
            name: node.name.clone(),
            path: node.path.clone(),
            depth,
            count: node.total,
            own: node.own,
            has_children: !cel_gyerekek.is_empty(),
            expanded: !cel_gyerekek.is_empty(),
            mentetlen: Some(!cel.is_empty()),
            mentes_ut: Some(cel),
        });
        verem.extend(
            cel_gyerekek
                .into_iter()
                .rev()
                .map(|gyerek| (gyerek, depth + 1, SorFajta::Mappa)),
        );
    }
    sorok
}

#[cfg(test)]
#[path = "mappafa_tesztek.rs"]
mod tesztek;

#[cfg(test)]
#[path = "mappafa_rendszer_tesztek.rs"]
mod rendszer_tesztek;
