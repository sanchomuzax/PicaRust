//! A Picasa-adatimport kiegészítő lépései (#439): központi névjegyzék és rejtettmappa-jelszó.

use std::path::Path;

use crate::beallitas_tar;
pub(super) const HIDDEN_PWD_KEY: &str = "view/hiddenPasswordHash";
/// A PicasaPy `SHOW_HIDDEN_KEY` kulcsa; a jelszó átvétele hamisra írja.
pub(super) const SHOW_HIDDEN_KEY: &str = "view/showHidden";

/// A db3 `contacts/contacts.xml` egyesítése a központi névtárral (`merge_contacts_xml`).
///
/// A contacts.xml elhagyható, a hibája nem állítja meg az adatimportot, csak a naplóba kerül.
pub(super) fn nevjegyzek_egyesites(db3_mappa: &Path, index_fajl: &Path) -> Option<String> {
    let forras = pr_index::pmp_importer::nevjegyzek_mappa(db3_mappa)
        .join("contacts")
        .join("contacts.xml");
    let cel = pr_index::pmp_contacts_tar::central_contacts_path(index_fajl);
    if let Err(hiba) = pr_index::pmp_contacts_tar::merge_contacts_xml(&forras, &cel) {
        return Some(format!(
            "A Picasa contacts.xml nem vehető át: {} ({hiba})",
            db3_mappa.display()
        ));
    }
    None
}

/// A db3 `catdata` `Hidden Folders` jelszólenyomata, ha még nincs saját tárolt jelszó.
///
/// A PicasaPy `adoptHiddenPasswordHash` szerint a már tárolt jelszó elsőbbséget élvez, és
/// ilyenkor semmi nem történik. A fájlba írást a felület közös mentősora végzi.
pub(super) fn rejtett_jelszo_atvetel(db3_mappa: &Path, index_fajl: &Path) -> Option<String> {
    let lenyomat = pr_index::pmp_rejtett_jelszo::read_hidden_password_hash(db3_mappa)?;
    let gyorstar = index_fajl
        .parent()
        .filter(|ut| !ut.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let van_sajat =
        beallitas_tar::ertek(gyorstar, HIDDEN_PWD_KEY).is_some_and(|ertek| !ertek.is_empty());
    (!van_sajat).then_some(lenyomat)
}
