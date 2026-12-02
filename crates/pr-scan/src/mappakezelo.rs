//! A Mappakezelő mentési piszkozatának és tervének modellje.

use crate::exclude::write_exclude_folders;
use crate::scanlist::{write_scan_list, ScanList};
use crate::watched::write_watched_folders;

/// A Mappakezelő mentési tervének egy lépése.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MentesiLepes {
    /// A végleges figyelt lista kiírása.
    Figyelt,
    /// A törölt mappák sírköveinek átadása.
    Sirkovek,
    /// A végleges arckizárási lista kiírása.
    Arckizaras,
    /// A mentés utáni záró lépés.
    Befejezes,
}

/// A Mappakezelőben az OK gomb megnyomásáig összegyűjtött módosítások.
///
/// A piszkozat nem ír beállításfájlt. Minden módosító metódus új példányt
/// ad, és az arckizárás utolsó állapota felülírja a korábbi kattintásokat.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MappakezeloPiszkozat {
    /// Az eltávolított mappák sírkövei, ismétlés nélkül.
    pub tombstones: Vec<String>,
    /// Az arcfelismerésből újonnan kizárandó mappák.
    pub faces_added: Vec<String>,
    /// Az arcfelismerésből visszaengedendő mappák.
    pub faces_removed: Vec<String>,
}

impl MappakezeloPiszkozat {
    /// Sírkövet ad a mappához, ha még nem szerepel a piszkozatban.
    #[must_use]
    pub fn with_tombstone(&self, path: &str) -> Self {
        if self.tombstones.iter().any(|item| item == path) {
            return self.clone();
        }
        let mut uj = self.clone();
        uj.tombstones.push(path.to_owned());
        uj
    }

    /// Beállítja a mappa arcfelismerési kapcsolóját a legutóbbi állapotra.
    ///
    /// A `true` érték a korábbi kizárás visszavonása, a `false` érték új
    /// kizárás. A mappa egyszerre csak az egyik változáslistában szerepel.
    /// A hívó csak tényleges listaállapot-változáskor hívja ezt a metódust.
    /// Az útvonal előzetes normalizálása szintén a hívó feladata.
    #[must_use]
    pub fn with_face_change(&self, path: &str, enabled: bool) -> Self {
        let mut uj = self.clone();
        uj.faces_added.retain(|item| item != path);
        uj.faces_removed.retain(|item| item != path);
        if enabled {
            uj.faces_removed.push(path.to_owned());
        } else {
            uj.faces_added.push(path.to_owned());
        }
        uj
    }

    /// A piszkozatot a hívó végleges listáival mentési tervvé alakítja.
    #[must_use]
    pub fn to_plan(&self, watched: &[String], faces_excluded: &[String]) -> MappakezeloMentesiTerv {
        MappakezeloMentesiTerv {
            watched: watched.to_vec(),
            tombstones: self.tombstones.clone(),
            faces_excluded: faces_excluded.to_vec(),
            faces_added: self.faces_added.clone(),
            faces_removed: self.faces_removed.clone(),
        }
    }
}

/// A Mappakezelő OK gombja által kiírandó végleges értékek.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MappakezeloMentesiTerv {
    /// A figyelt mappák végleges sorrendje.
    pub watched: Vec<String>,
    /// A törölt mappákhoz rögzítendő sírkövek.
    pub tombstones: Vec<String>,
    /// Az arcfelismerésből kizárt mappák végleges sorrendje.
    pub faces_excluded: Vec<String>,
    /// Az új arckizárások, amelyek megnyitják a kizárási fájl kapuját.
    pub faces_added: Vec<String>,
    /// A visszavont arckizárások, amelyek megnyitják a kizárási fájl kapuját.
    pub faces_removed: Vec<String>,
}

impl MappakezeloMentesiTerv {
    /// Igaz, ha az arckizárási fájl mentési kapuja nyitva van.
    #[must_use]
    pub fn faces_dirty(&self) -> bool {
        !self.faces_added.is_empty() || !self.faces_removed.is_empty()
    }
}

/// A PicasaPy Mappakezelőjének mentési sorrendje.
///
/// A hívó adja át a fájlokat író callbackeket. A figyelt lista és a
/// sírkövek írója mindig lefut, az arckizárási író csak változáskor. A
/// `finish` hiba esetén is lefut, ahogy a PicasaPy `finally` ága teszi.
pub fn save_folder_manager<E>(
    plan: &MappakezeloMentesiTerv,
    mut write_watched: impl FnMut(&[u8]) -> Result<(), E>,
    mut write_tombstones: impl FnMut(&[String]) -> Result<(), E>,
    mut write_faces: impl FnMut(&[u8]) -> Result<(), E>,
    mut finish: impl FnMut() -> Result<(), E>,
) -> Result<Vec<MentesiLepes>, E> {
    let mut steps = Vec::new();
    let mentes = (|| {
        write_watched(&write_watched_folders(&plan.watched))?;
        steps.push(MentesiLepes::Figyelt);
        write_tombstones(&plan.tombstones)?;
        steps.push(MentesiLepes::Sirkovek);
        if plan.faces_dirty() {
            write_faces(&write_exclude_folders(&plan.faces_excluded))?;
            steps.push(MentesiLepes::Arckizaras);
        }
        Ok(())
    })();

    match finish() {
        Err(error) => Err(error),
        Ok(()) => {
            mentes?;
            steps.push(MentesiLepes::Befejezes);
            Ok(steps)
        }
    }
}

/// A mappa három lehetséges scanlist-állapota.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScanAllapot {
    /// A mappa mindig bekerül a bejárásba.
    Mindig,
    /// A mappa egyetlen bejárásra kerül be.
    Egyszer,
    /// A mappa kizárt gyökérként kerül a scanlistbe.
    Kizar,
}

/// Egy mappa állapotát átvezeti a scanlistben, és visszaadja a fájl bájtjait.
///
/// A `path` legyen már normalizált, ahogy a PicasaPy vezérlője a
/// `setFolderManagerState` hívás előtt előállítja. A megadott út minden
/// korábbi, pontos egyezését eltávolítja a három listából, majd az új
/// állapotnak megfelelő listához fűzi. Üres út esetén a listát nem módosítja,
/// és a jelenlegi listák bájtjait adja vissza.
#[must_use]
pub fn set_scan_state(scanlist: &mut ScanList, path: &str, state: ScanAllapot) -> Vec<u8> {
    if path.is_empty() {
        return write_scan_list(&scanlist.scanned, &scanlist.excluded, &scanlist.included);
    }
    scanlist.scanned.retain(|item| item != path);
    scanlist.excluded.retain(|item| item != path);
    scanlist.included.retain(|item| item != path);
    match state {
        ScanAllapot::Mindig => scanlist.included.push(path.to_owned()),
        ScanAllapot::Egyszer => scanlist.scanned.push(path.to_owned()),
        ScanAllapot::Kizar => scanlist.excluded.push(path.to_owned()),
    }
    write_scan_list(&scanlist.scanned, &scanlist.excluded, &scanlist.included)
}
