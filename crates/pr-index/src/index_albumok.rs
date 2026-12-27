//! Az `Index` nyilvános Albumok műveletei.

use crate::albumok::{self, IndexAlbumMappaAdat, IndexUresAlbum};
use crate::{Hiba, Index};
use pr_scan::Mappa;

impl Index {
    /// A mappák képei és albumdefiníciói az Albumok szakaszhoz.
    pub fn album_mappa_adatok(&self, mappak: &[Mappa]) -> Result<Vec<IndexAlbumMappaAdat>, Hiba> {
        albumok::album_mappa_adatok(&self.kapcsolat, mappak)
    }

    /// Tag nélküli albumot tárol az indexben, ha a célmappa indexelt.
    /// `false` esetén a mappa nem része az indexnek.
    pub fn ures_albumot_ment(&mut self, album: &IndexUresAlbum) -> Result<bool, Hiba> {
        albumok::ures_albumot_ment(&mut self.kapcsolat, album)
    }

    /// Az indexben tárolt, tag nélküli albumok a mentett mezőikkel, a mentés sorrendjében.
    pub fn ures_albumok(&self) -> Result<Vec<IndexUresAlbum>, Hiba> {
        albumok::ures_albumok(&self.kapcsolat)
    }

    /// A tagot kapott album üres rekordjának törlése (PicasaPy `_remove_empty_album`):
    /// innentől a `.picasa.ini` az album forrása.
    pub fn ures_albumot_torol(&mut self, token: &str) -> Result<(), Hiba> {
        albumok::ures_albumot_torol(&self.kapcsolat, token)
    }
}
