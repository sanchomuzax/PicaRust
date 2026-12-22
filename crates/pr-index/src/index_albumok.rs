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
}
