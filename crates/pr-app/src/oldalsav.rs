//! A bal oldalsáv és a Nézet ▸ Mappanézet menü felülethez kötött modellje (#342).
//!
//! A `mappalista_nezet` és `mappafa` modellekből állítja elő a Slint-listaelemeket,
//! az évszám-/hónapelválasztókat, a fejlécfeliratot és a 13 menütétel pipáit/tiltásait.
//! Lemezműveletet nem végez.
//!
//! A menü 13 tétele a #342 jegyet és a PicasaPy `PicasaFolderViewMenu.qml` fájlját
//! követi. Ez eltér a `picasa-mappanezet.md` leírásától, amely szerint az eredeti
//! Mappanézet almenüben három szerkezeti tétel áll, a rendezés pedig külön helyen van.

use crate::athelyezes::mappa::atirt_ut;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

use pr_index::mappa_rendezes::MappaRendezesiSor;
use pr_ini::folder_category::HIDDEN_FOLDERS_CATEGORY;
use slint::{Image, SharedString};

use crate::gyujtemeny_lista::{self, Gyujtemeny};
use crate::mappafa::{self, MappaBemenet};
use crate::mappalista_nezet::{
    MappalistaKimenet, MappalistaNezetAllapot, MenuTetel, RendszerMappak, TaroltBeallitas,
    ValasztasEredmeny,
};
use crate::munkasok::Mappa;
use crate::{MappaElem, NezetMenuAllapot};

#[path = "oldalsav_elvalasztok.rs"]
mod elvalasztok;
#[path = "oldalsav_gyujtemenyek.rs"]
mod gyujtemenyek;
#[path = "oldalsav_sorok.rs"]
mod sorepites;
pub(crate) use gyujtemenyek::{BeepitettSor, Valtas};

pub(crate) const HONAPOK: [&str; 12] = [
    "Január",
    "Február",
    "Március",
    "Április",
    "Május",
    "Június",
    "Július",
    "Augusztus",
    "Szeptember",
    "Október",
    "November",
    "December",
];

/// A sor helye a hasábon; ugyanaz a mappa több helyen is állhat.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Csoport {
    /// A Mappák listája vagy fája.
    #[default]
    Lista,
    /// Egy saját gyűjtemény alatti sor.
    Gyujtemeny,
    /// A fanézet Rejtett mappák csoportja: a mappa a fában is megvan.
    RejtettMasolat,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct OldalsavSor {
    fajta: &'static str,
    nev: String,
    ut: String,
    db: i32,
    melyseg: i32,
    van_gyerek: bool,
    kibontva: bool,
    koztes: bool,
    csoport: Csoport,
}

/// A bal oldalsáv és nézetmenü teljes állapota, lemezolvasás nélkül.
pub struct OldalsavModell {
    nezet: MappalistaNezetAllapot,
    rendszer_mappak: RendszerMappak,
    figyelt_gyokerek: Vec<String>,
    fa_rendszermappak: Vec<String>,
    kibontott: BTreeSet<String>,
    volt_ag_muvelet: bool,
    csukott: bool,
    aktiv_ut: Option<String>,
    /// A kattintott sor helye: ugyanaz az útvonal az egyszerűsített fában két sorban is állhat.
    aktiv_sor: Option<usize>,
    /// Az olvasatlan mappák a megnyitásukig: az összehasonlító alak az eredeti útvonalhoz.
    olvasatlan_mappak: HashMap<String, PathBuf>,
    lapos_sorok: Vec<MappaRendezesiSor>,
    /// A látszó gyűjtemények: a definíciók és a mappákban találtak.
    gyujtemenyek: Vec<Gyujtemeny>,
    /// A tárolandó lista; a talált nevek csak a felhasználó változtatásakor kerülnek bele.
    definiciok: Vec<Gyujtemeny>,
    /// A talált gyűjtemények becsukott fejlécei ebben a munkamenetben, összehasonlító alakban.
    /// A becsukás nevet nem ment, mint a PicasaPy-ban.
    talalt_csukott: HashSet<String>,
    /// Igaz, ha a tárolt gyűjtemény-definíciók már megérkeztek.
    gyujtemenyek_betoltve: bool,
    /// A betöltés előtt végzett változtatások: a tárolt listára is érvényesek.
    koztes_valtasok: Vec<Valtas>,
    rejtett_lapos_utak: HashSet<String>,
    fa_bemenet: Vec<MappaBemenet>,
    utolso_sorok: Vec<OldalsavSor>,
}

impl OldalsavModell {
    /// Létrehozza az oldalsáv modelljét a tárolt beállításokból.
    pub fn uj(
        tarolt: &TaroltBeallitas<'_>,
        rendszer_mappak: RendszerMappak,
        figyelt_gyokerek: Vec<String>,
    ) -> Self {
        let nezet = MappalistaNezetAllapot::betolt(tarolt);
        let mut kibontott = BTreeSet::new();
        if nezet.fa_nezet() {
            kibontott.insert(mappafa::ROOT_PATH.to_owned());
        }
        Self {
            nezet,
            rendszer_mappak,
            figyelt_gyokerek,
            fa_rendszermappak: Vec::new(),
            kibontott,
            volt_ag_muvelet: false,
            csukott: false,
            aktiv_ut: None,
            aktiv_sor: None,
            olvasatlan_mappak: HashMap::new(),
            lapos_sorok: Vec::new(),
            gyujtemenyek: Vec::new(),
            definiciok: Vec::new(),
            talalt_csukott: HashSet::new(),
            gyujtemenyek_betoltve: false,
            koztes_valtasok: Vec::new(),
            rejtett_lapos_utak: HashSet::new(),
            fa_bemenet: Vec::new(),
            utolso_sorok: Vec::new(),
        }
    }

    /// Frissíti a környezeti adatokat (rendszermappák és figyelt gyökerek) háttérből érkezve.
    pub fn frissit_kornyezet(
        &mut self,
        rendszer_mappak: RendszerMappak,
        fa_rendszermappak: Vec<String>,
        figyelt_gyokerek: Vec<String>,
    ) {
        self.rendszer_mappak = rendszer_mappak;
        self.fa_rendszermappak = fa_rendszermappak;
        self.figyelt_gyokerek = figyelt_gyokerek;
        self.ujraepit();
    }

    /// Frissíti a Mappakezelő által mentett figyelt gyökereket.
    pub fn frissit_figyelt_gyokerek(&mut self, figyelt_gyokerek: Vec<String>) {
        self.figyelt_gyokerek = figyelt_gyokerek;
        self.ujraepit();
    }

    /// Alkalmazza az induláskor betöltött beállításokat, ha még nem volt felhasználói váltás.
    pub fn alkalmaz_tarolt(&mut self, tarolt: &TaroltBeallitas<'_>) {
        self.nezet = MappalistaNezetAllapot::betolt(tarolt);
        if self.nezet.fa_nezet() && !self.volt_ag_muvelet {
            self.kibontott.insert(mappafa::ROOT_PATH.to_owned());
            if let Some(gyoker) = self.nezet.rendszer_gyoker() {
                if let Some(ut) = self.rendszer_mappak.feloldott(gyoker).map(str::to_owned) {
                    self.reveal_path_belso(&ut);
                    self.kijelol_utat(&ut);
                }
            } else if let Some(ut) = self.alapertelmezett_kibontando_ut() {
                self.reveal_path_belso(&ut);
            }
        }
        self.ujraepit();
    }

    /// A mappák az indexből, a nézet rendezésétől függetlenül (az Időrendnek).
    pub fn lapos_sorok(&self) -> &[MappaRendezesiSor] {
        &self.lapos_sorok
    }

    /// A könyvtár első látható mappája: a rejtett sorok a látható sorok után állnak, és
    /// csak rejtett mappa esetén nincs ilyen sor, mint a PicasaPy induló választása szerint (#687).
    pub fn elso_lathato_mappa(&self) -> Option<&str> {
        self.lapos_sorok
            .iter()
            .filter(|sor| !gyujtemenyek::kulon_szakaszban(sor.kategoria.as_deref()))
            .find(|sor| !self.rejtett_lapos_utak.contains(&sor.ut))
            .map(|sor| sor.ut.as_str())
    }

    /// Frissíti a mappalista forrásadatait a háttérből kapott rendezési sorokból.
    pub fn frissit_adatok(&mut self, lapos_sorok: Vec<MappaRendezesiSor>) {
        self.frissit_adatok_csoporttal(lapos_sorok, Vec::new());
    }

    /// A lapos nézet rejtett mappáit külön csoportba teszi; a fa a teljes listából épül.
    pub fn frissit_adatok_csoporttal(
        &mut self,
        mut lathato_sorok: Vec<MappaRendezesiSor>,
        rejtett_sorok: Vec<MappaRendezesiSor>,
    ) {
        self.rejtett_lapos_utak = rejtett_sorok.iter().map(|sor| sor.ut.clone()).collect();
        lathato_sorok.extend(rejtett_sorok);
        let lapos_sorok = lathato_sorok;
        self.fa_bemenet = lapos_sorok
            .iter()
            .map(|sor| MappaBemenet {
                path: sor.ut.clone(),
                count: u128::from(sor.kep_db),
            })
            .collect();
        self.lapos_sorok = lapos_sorok;
        self.gyujtemenyek_ujraszamol();
        if self.nezet.fa_nezet() && !self.volt_ag_muvelet {
            self.kibontott.insert(mappafa::ROOT_PATH.to_owned());
            if let Some(ut) = self.alapertelmezett_kibontando_ut() {
                self.reveal_path_belso(&ut);
            }
        }
        self.ujraepit();
    }

    /// Az új képek szülőmappái olvasatlanok lesznek, amíg a felhasználó meg nem nyitja őket.
    pub fn uj_kepek_erkeztek(&mut self, kepek: &[PathBuf]) {
        for mappa in kepek.iter().filter_map(|kep| kep.parent()) {
            self.olvasatlanra_jelol(mappa);
        }
    }

    /// Az indexben tárolt olvasatlan mappák átvétele induláskor.
    pub fn olvasatlan_betoltese(&mut self, mappak: &HashSet<PathBuf>) {
        for mappa in mappak {
            self.olvasatlanra_jelol(mappa);
        }
    }

    /// A mappa megnyitása: törli az olvasatlan jelölést. A válasz a törölt jelölés eredeti
    /// útvonala, ha a mappa olvasatlan volt; az indexben csak ilyenkor van mit törölni. Ez a
    /// közös törlés: a sorkattintás, az Időrend és a Mappanézet menü is ezt hívja.
    pub fn megnyitva(&mut self, ut: &str) -> Option<PathBuf> {
        self.olvasatlan_mappak.remove(&osszehasonlito_alak(ut))
    }

    fn olvasatlanra_jelol(&mut self, mappa: &Path) {
        self.olvasatlan_mappak.insert(
            osszehasonlito_alak(&mappa.to_string_lossy()),
            mappa.to_path_buf(),
        );
    }

    /// Végrehajt egy menüválasztást. Ismeretlen vagy tiltott tételnél `None`, ekkor
    /// semmi nem változik.
    pub fn valaszt_menu(&mut self, azonosito: &str) -> Option<ValasztasEredmeny> {
        // a fanézet helyi menüje (#1001, PicasaPy `expandAll` és `collapseAll`): a kibontott halmaz egyszerre áll be, egyetlen újraépítés mellett, tárolt érték nélkül
        if matches!(azonosito, "hierMenuExpandAll" | "hierMenuCollapseAll") {
            self.volt_ag_muvelet = true; self.kibontott = match (azonosito, self.kimenet()) {
                ("hierMenuExpandAll", MappalistaKimenet::Fa { fa, .. }) => mappafa::expandable_paths(&fa),
                _ => BTreeSet::new(),
            };
            self.ujraepit(); return Some(ValasztasEredmeny { felfedendo_ut: None, tarolt_valtozasok: Vec::new() });
        }
        let tetel = MenuTetel::from_menu_azonosito(azonosito)
            .or_else(|| MenuTetel::from_helyi_azonosito(azonosito))?;
        let (asztal_elerheto, kepek_elerheto) = self.gyorsparancsok_elerhetosege();
        if !self
            .nezet
            .menu_engedelyezve(tetel, asztal_elerheto, kepek_elerheto)
        {
            return None;
        }
        let eredmeny = self.nezet.valaszt_menutetelt(tetel, &self.rendszer_mappak);
        if let Some(ut) = &eredmeny.felfedendo_ut {
            // a célsor csak nyitott mappalistában látszhat
            self.csukott = false;
            self.reveal_path_belso(ut);
            self.kijelol_utat(ut);
        } else if self.nezet.fa_nezet() && !self.volt_ag_muvelet {
            self.kibontott.insert(mappafa::ROOT_PATH.to_owned());
            if let Some(ut) = self.alapertelmezett_kibontando_ut() {
                self.reveal_path_belso(&ut);
            }
        }
        self.ujraepit();
        Some(eredmeny)
    }

    /// Kinyitja vagy becsukja a fa adott sorindexű ágát.
    pub fn ag_kapcsol(&mut self, index: usize) {
        let Some(sor) = self.utolso_sorok.get(index) else {
            return;
        };
        if !sor.van_gyerek {
            return;
        }
        if sor.fajta == "collection" {
            let nev = sor.nev.clone();
            self.gyujtemeny_kapcsol(&nev);
            return;
        }
        let ut = sor.ut.clone();
        self.volt_ag_muvelet = true;
        if self.kibontott.contains(&ut) {
            self.kibontott.remove(&ut);
        } else {
            self.kibontott.insert(ut);
        }
        self.ujraepit();
    }

    /// Feldolgoz egy kattintást a lista `index`-edik során; visszaadja a megnyitandó mappa útvonalát.
    pub fn sor_kattintas(&mut self, index: usize) -> Option<String> {
        let sor = self.utolso_sorok.get(index)?;
        match sor.fajta {
            "year" | "hidden" => None,
            "collection" => {
                let nev = sor.nev.clone();
                self.gyujtemeny_kapcsol(&nev);
                None
            }
            "root" => {
                self.ag_kapcsol(index);
                None
            }
            _ => {
                let ut = sor.ut.clone();
                self.aktiv_ut = Some(ut.clone());
                self.aktiv_sor = Some(index);
                Some(ut)
            }
        }
    }

    /// A kijelölt mappától `lepes` mappával lejjebb (negatívnál feljebb) álló fő mappasor.
    /// A gyűjteménybeli másolatok kimaradnak, a lista szélén megáll (#1019).
    pub fn szomszed_mappa_sora(&self, lepes: i32) -> Option<usize> {
        let mappak: Vec<usize> = self
            .utolso_sorok
            .iter()
            .enumerate()
            .filter(|(_, sor)| sor.fajta == "folder" && sor.csoport == Csoport::Lista)
            .map(|(index, _)| index)
            .collect();
        let utolso = mappak.len().checked_sub(1)?;
        let mostani = self.aktiv_ut.as_deref().and_then(|aktiv| {
            let aktiv = osszehasonlito_alak(aktiv);
            mappak
                .iter()
                .position(|&index| osszehasonlito_alak(&self.utolso_sorok[index].ut) == aktiv)
        });
        let tavolsag = usize::try_from(lepes.unsigned_abs()).ok()?;
        let cel = match mostani {
            None => 0,
            Some(hely) if lepes < 0 => hely.saturating_sub(tavolsag),
            Some(hely) => hely.saturating_add(tavolsag).min(utolso),
        };
        if mostani == Some(cel) {
            return None;
        }
        mappak.get(cel).copied()
    }

    /// Kijelöli a megadott mappát.
    pub fn kijelol_utat(&mut self, ut: &str) {
        let aktiv_sor = self.aktiv_sor.filter(|&index| {
            self.utolso_sorok.get(index).is_some_and(|sor| {
                sor.fajta == "folder" && osszehasonlito_alak(&sor.ut) == osszehasonlito_alak(ut)
            })
        });
        self.aktiv_ut = Some(ut.to_owned());
        self.aktiv_sor = aktiv_sor;
    }

    /// Az áthelyezett mappa (#937) kijelölése, nyitott ágai és olvasatlan jelölése az új útra áll.
    pub(crate) fn mappat_atir(&mut self, regi: &Path, uj: &Path) {
        let atir = |ut: &str| {
            atirt_ut(Path::new(ut), regi, uj).map(|cel| cel.to_string_lossy().into_owned())
        };
        self.kibontott = std::mem::take(&mut self.kibontott)
            .into_iter()
            .map(|ut| atir(&ut).unwrap_or(ut))
            .collect();
        self.olvasatlan_mappak = std::mem::take(&mut self.olvasatlan_mappak)
            .into_values()
            .map(|ut| atirt_ut(&ut, regi, uj).unwrap_or(ut))
            .map(|ut| (osszehasonlito_alak(&ut.to_string_lossy()), ut))
            .collect();
        if let Some(aktiv) = self.aktiv_ut.as_deref().and_then(atir) {
            self.kijelol_utat(&aktiv);
        }
    }

    /// A tárolt rendszermappa-gyökér célsora ki van-e jelölve.
    pub fn rendszer_gyoker_valasztva(&self) -> bool {
        self.nezet.rendszer_gyoker().is_some()
    }

    /// Összecsukja vagy kinyitja a teljes mappalistát a fejlécen.
    pub fn fejlec_kapcsol(&mut self) {
        self.csukott = !self.csukott;
        self.ujraepit();
    }

    /// Igaz, ha a mappalista fejléc alatt össze van csukva.
    pub fn csukott(&self) -> bool {
        self.csukott
    }

    /// Igaz, ha a bal oldalsáv fanézetben van.
    pub fn fa_nezet(&self) -> bool {
        self.nezet.fa_nezet()
    }

    /// A rács mappablokkjainak rendezése: mód és irány (#1066).
    pub fn racs_rendezes(&self) -> (&str, bool) {
        self.nezet.racs_rendezes()
    }

    /// Igaz, ha az "Indexképek megjelenítése a könyvtárban" aktív (lapos módban használható).
    pub fn belyegkepek_latszanak(&self) -> bool {
        self.nezet.fa_nezet() || self.nezet.belyegkepek()
    }

    /// A hasáb fejlécfelirata: a spec két rögzített szövege, a három rendszermappánál
    /// a mappa saját neve.
    pub fn fejlec_szoveg(&self) -> String {
        match self.nezet.fejlec_felirat(&self.rendszer_mappak).as_str() {
            "Default View" => "Alapértelmezett nézet".to_owned(),
            "My Computer" => "Sajátgép".to_owned(),
            mappanev => mappanev.to_owned(),
        }
    }

    /// A hasáb mappáinak száma, a nézet elválasztói és fa-ágai nélkül.
    pub fn mappa_db(&self) -> usize {
        self.lapos_sorok
            .iter()
            .filter(|sor| {
                self.rejtett_lapos_utak.contains(&sor.ut)
                    || !gyujtemenyek::kulon_szakaszban(sor.kategoria.as_deref())
            })
            .count()
    }

    /// A nézetmenü 13 tételének pipái és engedélyezései a Slint-felület számára.
    pub fn menu_allapot(&self) -> NezetMenuAllapot {
        let (asztal_elerheto, kepek_elerheto) = self.gyorsparancsok_elerhetosege();
        NezetMenuAllapot {
            flat_pipa: self.nezet.menu_pipa(MenuTetel::FlatFolderView),
            tree_pipa: self.nezet.menu_pipa(MenuTetel::TreeView),
            sort_date_pipa: self.nezet.menu_pipa(MenuTetel::SortByDate),
            sort_recent_pipa: self.nezet.menu_pipa(MenuTetel::SortByRecent),
            sort_size_pipa: self.nezet.menu_pipa(MenuTetel::SortBySize),
            sort_name_pipa: self.nezet.menu_pipa(MenuTetel::SortByName),
            sort_reverse_pipa: self.nezet.menu_pipa(MenuTetel::SortReverse),
            legutobbi_pipa: self.nezet.menu_pipa(MenuTetel::SortByChanged),
            shortcut_desktop_pipa: self.nezet.menu_pipa(MenuTetel::ShortcutDesktop),
            shortcut_desktop_aktiv: self.nezet.menu_engedelyezve(
                MenuTetel::ShortcutDesktop,
                asztal_elerheto,
                kepek_elerheto,
            ),
            shortcut_mydocs_pipa: self.nezet.menu_pipa(MenuTetel::ShortcutMyDocuments),
            shortcut_mypics_pipa: self.nezet.menu_pipa(MenuTetel::ShortcutMyPictures),
            shortcut_mypics_aktiv: self.nezet.menu_engedelyezve(
                MenuTetel::ShortcutMyPictures,
                asztal_elerheto,
                kepek_elerheto,
            ),
            shortcut_mycomputer_pipa: self.nezet.menu_pipa(MenuTetel::ShortcutMyComputer),
            album_thumbs_pipa: self.nezet.menu_pipa(MenuTetel::AlbumThumbnails),
            album_thumbs_aktiv: self.nezet.menu_engedelyezve(
                MenuTetel::AlbumThumbnails,
                asztal_elerheto,
                kepek_elerheto,
            ),
            simplified_pipa: self.nezet.menu_pipa(MenuTetel::SimplifiedTreeView),
        }
    }

    /// A legutóbb megnyitott mappa útja; album-nézetben és becsukott ág mellett is megmarad
    /// (PicasaPy `currentFolder`).
    pub fn aktiv_ut(&self) -> Option<&str> {
        self.aktiv_ut.as_deref()
    }

    /// Az elrejtett vagy a képtárból kivett aktív mappát elengedi (#660).
    pub(crate) fn aktivat_elenged(&mut self) {
        self.aktiv_ut = None;
        self.aktiv_sor = None;
    }

    /// Az aktív mappa sorindexe a jelenlegi listában, vagy -1, ha nincs.
    pub fn aktiv_sor_index(&self) -> i32 {
        let Some(aktiv) = self.aktiv_ut.as_deref() else {
            return -1;
        };
        let cel = osszehasonlito_alak(aktiv);
        let egyezik =
            |sor: &OldalsavSor| sor.fajta == "folder" && osszehasonlito_alak(&sor.ut) == cel;
        self.aktiv_sor
            .filter(|&index| self.utolso_sorok.get(index).is_some_and(egyezik))
            .or_else(|| {
                self.utolso_sorok
                    .iter()
                    .enumerate()
                    .filter(|(_, sor)| egyezik(sor))
                    .min_by_key(|(_, sor)| (sor.csoport != Csoport::Lista, sor.melyseg))
                    .map(|(index, _)| index)
            })
            .and_then(|index| i32::try_from(index).ok())
            .unwrap_or(-1)
    }

    /// Előállítja a Slint `VecModel<MappaElem>` sorait, opcionális előnézeti borítókkal.
    pub fn slint_elemek(&self, boritok: &HashMap<String, Image>) -> Vec<MappaElem> {
        let mutat_boritot = self.belyegkepek_latszanak();
        let kijeloltek = self.kijelolt_sorok();
        self.utolso_sorok
            .iter()
            .enumerate()
            .map(|(index, sor)| {
                let borito = if mutat_boritot && sor.fajta == "folder" {
                    boritok.get(&sor.ut).cloned()
                } else {
                    None
                };
                let kategoria = if sor.fajta == "collection" {
                    Some(sor.nev.as_str())
                } else if self.rejtett_lapos_utak.contains(&sor.ut) {
                    // a rejtett mappa menüje a megjelenítést kínálja, az áthelyezést nem
                    Some(HIDDEN_FOLDERS_CATEGORY)
                } else {
                    self.lapos_sorok
                        .iter()
                        .find(|elem| elem.ut == sor.ut)
                        .and_then(|elem| elem.kategoria.as_deref())
                };
                MappaElem {
                    nev: SharedString::from(sor.nev.as_str()),
                    db: sor.db,
                    fajta: SharedString::from(sor.fajta),
                    kategoria: SharedString::from(kategoria.unwrap_or_default()),
                    gyujtemenyben: sor.csoport == Csoport::Gyujtemeny,
                    kijelolt: kijeloltek.contains(&index),
                    bezart: sor.fajta == "collection" && self.gyujtemeny_bezart(&sor.nev),
                    // a fanézet csak a gyökérsort szedi félkövérrel (PicasaPy `FolderHierarchyView`)
                    olvasatlan: !self.nezet.fa_nezet()
                        && sor.fajta == "folder"
                        && self
                            .olvasatlan_mappak
                            .contains_key(&osszehasonlito_alak(&sor.ut)),
                    ut: SharedString::from(sor.ut.as_str()),
                    melyseg: sor.melyseg,
                    van_gyerek: sor.van_gyerek,
                    kibontva: sor.kibontva,
                    koztes: sor.koztes,
                    van_borito: borito.is_some(),
                    borito: borito.unwrap_or_default(),
                }
            })
            .collect()
    }

    fn gyujtemeny_kapcsol(&mut self, nev: &str) {
        let csukott = self.gyujtemenyek.iter().any(|gy| {
            gy.csukott && gyujtemeny_lista::kulcs(&gy.nev) == gyujtemeny_lista::kulcs(nev)
        });
        self.gyujtemeny_valtas(Valtas::Csukott(nev.to_owned(), !csukott));
    }

    fn gyorsparancsok_elerhetosege(&self) -> (bool, bool) {
        let utak: Vec<&str> = self.lapos_sorok.iter().map(|sor| sor.ut.as_str()).collect();
        self.nezet
            .gyorsparancsok_elerhetosege(&utak, &self.rendszer_mappak, cfg!(windows))
    }

    fn alapertelmezett_kibontando_ut(&self) -> Option<String> {
        self.aktiv_ut
            .clone()
            .or_else(|| self.lapos_sorok.first().map(|s| s.ut.clone()))
    }

    pub(crate) fn reveal_path_belso(&mut self, cel_ut: &str) {
        self.kibontott.insert(mappafa::ROOT_PATH.to_owned());
        if let MappalistaKimenet::Fa { fa, .. } = self.kimenet() {
            for jelolt in mappafa::expandable_paths(&fa) {
                if os_e(&jelolt, cel_ut) {
                    self.kibontott.insert(jelolt);
                }
            }
        }
    }

    fn kimenet(&self) -> MappalistaKimenet {
        self.nezet.mappalista_kimenet(
            &self.lapos_sorok,
            &self.fa_bemenet,
            &self.figyelt_gyokerek,
            &self.fa_rendszermappak,
        )
    }
}

pub(crate) fn naptar_datum(mp: i64) -> Option<(i64, usize, i64)> {
    let napok = mp.div_euclid(86_400) + 719_468;
    let era = if napok >= 0 {
        napok / 146_097
    } else {
        (napok - 146_096) / 146_097
    };
    let nap_era = napok - era * 146_097;
    let ev_era = (nap_era - nap_era / 1_460 + nap_era / 36_524 - nap_era / 146_096) / 365;
    let mut ev = ev_era + era * 400;
    let ev_napja = nap_era - (365 * ev_era + ev_era / 4 - ev_era / 100);
    let honap_kezdet = (5 * ev_napja + 2) / 153;
    let nap = ev_napja - (153 * honap_kezdet + 2) / 5 + 1;
    let honap = honap_kezdet + if honap_kezdet < 10 { 3 } else { -9 };
    ev += i64::from(honap <= 2);
    let honap = usize::try_from(honap).ok()?;
    (1..=12).contains(&honap).then_some((ev, honap, nap))
}

pub(crate) fn osszehasonlito_alak(ut: &str) -> String {
    if cfg!(windows) {
        ut.to_lowercase().replace('\\', "/")
    } else {
        ut.replace('\\', "/")
    }
}

fn os_e(jelolt: &str, cel: &str) -> bool {
    if jelolt.is_empty() || jelolt == cel {
        return false;
    }
    let jelolt = osszehasonlito_alak(jelolt);
    let cel = osszehasonlito_alak(cel);
    if jelolt == cel || !cel.starts_with(&jelolt) {
        return false;
    }
    jelolt.ends_with('/') || cel.as_bytes().get(jelolt.len()) == Some(&b'/')
}

/// Bejárási mappákból képez rendezési sorokat, ha nem áll rendelkezésre SQLite-index.
pub fn rendezesi_sorok_mappakbol(mappak: &[Mappa]) -> Vec<MappaRendezesiSor> {
    let mut sorok: Vec<MappaRendezesiSor> = mappak
        .iter()
        .map(|mappa| {
            let osszmeret = mappa.fotok.iter().map(|f| f.meret).sum();
            let utolso_valtozas = mappa.fotok.iter().map(|f| f.mtime_ns).max().unwrap_or(0);
            let legregebbi = mappa
                .fotok
                .iter()
                .map(|f| f.mtime_ns)
                .filter(|&ns| ns > 0)
                .min();
            let datum = legregebbi.and_then(iso_datum_ns);
            MappaRendezesiSor {
                nev: mappa_alapnev(&mappa.ut, &mappa.nev),
                ut: mappa.ut.to_string_lossy().into_owned(),
                kep_db: mappa.fotok.len() as u64,
                datum,
                osszmeret,
                utolso_valtozas,
                kategoria: None,
            }
        })
        .collect();
    sorok.sort_by(|a, b| a.ut.cmp(&b.ut));
    sorok
}

fn mappa_alapnev(ut: &Path, fallback: &str) -> String {
    ut.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| fallback.to_owned())
}

pub(crate) fn iso_datum_ns(mtime_ns: i128) -> Option<String> {
    let mp = i64::try_from(mtime_ns.div_euclid(1_000_000_000)).ok()?;
    let (ev, honap, nap) = naptar_datum(mp)?;
    let masodperc_napban = mp.rem_euclid(86_400);
    let ora = masodperc_napban / 3600;
    let perc = (masodperc_napban % 3600) / 60;
    let mp_maradek = masodperc_napban % 60;
    Some(format!(
        "{ev:04}-{honap:02}-{nap:02}T{ora:02}:{perc:02}:{mp_maradek:02}"
    ))
}

#[cfg(test)]
mod tesztek {
    use super::*;

    #[path = "oldalsav_elvalasztok_1115_tesztek.rs"]
    mod elvalasztok_1115;
    #[path = "oldalsav_904_tesztek.rs"]
    mod gyujtemenyek_904;
    #[path = "oldalsav_tobbszoros_ut_tesztek.rs"]
    mod tobbszoros_ut;

    #[test]
    fn uj_kep_olvasatlan_marad_kijelolesig_es_megnyitaskor_torlodik() {
        let mut modell = OldalsavModell::uj(
            &TaroltBeallitas::default(),
            RendszerMappak::default(),
            Vec::new(),
        );
        modell.frissit_adatok(vec![MappaRendezesiSor {
            nev: "megse-mappa".to_owned(),
            ut: "/keptar/megse-mappa".to_owned(),
            kep_db: 1,
            datum: None,
            osszmeret: 1,
            utolso_valtozas: 1,
            kategoria: None,
        }]);

        modell.uj_kepek_erkeztek(&[Path::new("/keptar/megse-mappa/kep.jpg").to_path_buf()]);
        assert!(modell
            .slint_elemek(&HashMap::new())
            .iter()
            .any(|sor| sor.ut == "/keptar/megse-mappa" && sor.olvasatlan));

        modell.kijelol_utat("/keptar/megse-mappa");
        assert!(modell
            .slint_elemek(&HashMap::new())
            .iter()
            .any(|sor| sor.ut == "/keptar/megse-mappa" && sor.olvasatlan));

        let index = modell
            .utolso_sorok
            .iter()
            .position(|sor| sor.ut == "/keptar/megse-mappa")
            .unwrap_or(usize::MAX);
        assert_eq!(
            modell.sor_kattintas(index).as_deref(),
            Some("/keptar/megse-mappa")
        );
        // a kattintás önmagában nem töröl: a hívó dönt (keresés közben a jelölés marad)
        assert!(modell
            .slint_elemek(&HashMap::new())
            .iter()
            .any(|sor| sor.ut == "/keptar/megse-mappa" && sor.olvasatlan));

        assert_eq!(
            modell.megnyitva("/keptar/megse-mappa"),
            Some(PathBuf::from("/keptar/megse-mappa"))
        );
        assert_eq!(modell.megnyitva("/keptar/megse-mappa"), None);
        assert!(!modell
            .slint_elemek(&HashMap::new())
            .iter()
            .any(|sor| sor.ut == "/keptar/megse-mappa" && sor.olvasatlan));
    }

    #[test]
    fn a_fanezet_olvasatlan_mappasora_nem_felkover_a_lapos_igen() {
        let sor = || MappaRendezesiSor {
            nev: "Photos".to_owned(),
            ut: "/watched/Photos".to_owned(),
            kep_db: 1,
            datum: None,
            osszmeret: 1,
            utolso_valtozas: 1,
            kategoria: None,
        };
        let uj = |fa_nezet: &str| {
            let mut modell = OldalsavModell::uj(
                &TaroltBeallitas {
                    fa_nezet: Some(fa_nezet),
                    ..TaroltBeallitas::default()
                },
                RendszerMappak::default(),
                vec!["/watched".to_owned()],
            );
            modell.frissit_adatok(vec![sor()]);
            modell.uj_kepek_erkeztek(&[PathBuf::from("/watched/Photos/kep.jpg")]);
            modell.reveal_path_belso("/watched/Photos");
            modell.ujraepit();
            modell.slint_elemek(&HashMap::new())
        };

        let fa = uj("true");
        assert!(
            fa.iter()
                .any(|elem| elem.fajta == "folder" && elem.ut == "/watched/Photos"),
            "a fanézet mappasora hiányzik, a próba nem mér semmit"
        );
        assert!(
            fa.iter().all(|elem| !elem.olvasatlan),
            "a fanézet mappasora félkövér"
        );
        assert!(uj("false")
            .iter()
            .any(|elem| elem.ut == "/watched/Photos" && elem.olvasatlan));
    }
}
