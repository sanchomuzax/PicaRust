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
/// korábbi egyezését eltávolítja a három listából (Windowson a perjel és a betűméret eltérését is),
/// majd az új állapotnak megfelelő listához fűzi. Üres út esetén a listát nem módosítja,
/// és a jelenlegi listák bájtjait adja vissza.
#[must_use]
pub fn set_scan_state(scanlist: &mut ScanList, path: &str, state: ScanAllapot) -> Vec<u8> {
    if path.is_empty() {
        return write_scan_list(&scanlist.scanned, &scanlist.excluded, &scanlist.included);
    }
    scanlist.scanned.retain(|item| !azonos_utvonal(item, path));
    scanlist.excluded.retain(|item| !azonos_utvonal(item, path));
    scanlist.included.retain(|item| !azonos_utvonal(item, path));
    match state {
        ScanAllapot::Mindig => scanlist.included.push(path.to_owned()),
        ScanAllapot::Egyszer => scanlist.scanned.push(path.to_owned()),
        ScanAllapot::Kizar => scanlist.excluded.push(path.to_owned()),
    }
    write_scan_list(&scanlist.scanned, &scanlist.excluded, &scanlist.included)
}

fn windowsos_utvonal(ut: &str) -> bool {
    let bajtok = ut.as_bytes();
    (bajtok.len() >= 2 && bajtok[0].is_ascii_alphabetic() && bajtok[1] == b':')
        || ut.starts_with(r"\\")
        || ut.starts_with("//")
}

/// Az eredeti Picasa záró perjellel tárolja a mappát, a program anélkül: a kettő ugyanaz.
fn windowsos_alak(ut: &str) -> String {
    let egyseges = ut.replace('\\', "/").to_lowercase();
    egyseges.trim_end_matches('/').to_owned()
}

fn azonos_utvonal(bal: &str, jobb: &str) -> bool {
    if windowsos_utvonal(bal) && windowsos_utvonal(jobb) {
        windowsos_alak(bal) == windowsos_alak(jobb)
    } else {
        bal == jobb
    }
}

#[cfg(test)]
mod tesztek {
    use super::{set_scan_state, ScanAllapot};
    use crate::scanlist::ScanList;

    #[test]
    fn windowsos_utvonalvaltaskor_az_iras_a_regi_alakot_is_kiveszi() {
        let mut scanlista = ScanList {
            scanned: vec![r"C:\Users\Felhasznalo\Pictures\Trip".to_owned()],
            excluded: vec![r"c:/users/felhasznalo/pictures/trip".to_owned()],
            included: Vec::new(),
        };

        let bajtok = set_scan_state(
            &mut scanlista,
            r"c:/USERS/felhasznalo/Pictures/TRIP",
            ScanAllapot::Mindig,
        );

        assert!(scanlista.scanned.is_empty());
        assert!(scanlista.excluded.is_empty());
        assert_eq!(scanlista.included, [r"c:/USERS/felhasznalo/Pictures/TRIP"]);
        assert_eq!(
            crate::scanlist::read_scan_list(&bajtok),
            Ok(scanlista),
            "a kiírt scanlista is csak az új állapotot tartalmazza"
        );
    }

    #[test]
    fn a_picasa_zaro_perjeles_bejegyzese_is_ugyanaz_a_mappa_662() {
        let mut scanlista = ScanList {
            scanned: Vec::new(),
            excluded: vec![r"C:\Kepek\Nyar\".to_owned(), r"C:\Kepek\Nyar2".to_owned()],
            included: Vec::new(),
        };

        let bajtok = set_scan_state(&mut scanlista, r"C:\Kepek\Nyar", ScanAllapot::Mindig);

        assert_eq!(scanlista.excluded, [r"C:\Kepek\Nyar2"]);
        assert_eq!(scanlista.included, [r"C:\Kepek\Nyar"]);
        assert_eq!(crate::scanlist::read_scan_list(&bajtok), Ok(scanlista));
    }
}
