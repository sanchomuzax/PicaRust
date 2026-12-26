//! A párbeszéd kiinduló idői (#912): index-adatból azonnal, annak híján a fájlból, háttérszálon.

use pr_index::AllapotAdat;
use pr_scan::Foto;

use crate::exportalas::metaadat::helyi_eltolas;
use crate::idobelyeg::{Idopont, KepIdo};
use crate::idobelyeg_iras::idopont_masodpercbol;

/// Egy megnyitandó kép.
pub(super) struct KepForras {
    pub(super) sor: usize,
    pub(super) foto: Foto,
    /// Az indexbeli felvételi idő és fájlidő; `None`, ha a képnek még nincs index-adata.
    index: Option<(Option<String>, Idopont)>,
}

impl KepForras {
    pub(super) fn uj(sor: usize, foto: Foto, adat: Option<&AllapotAdat>) -> Self {
        let index = adat.and_then(|adat| {
            let fajlido = Idopont::elemez(adat.fajl_ido.as_deref()?)?;
            Some((adat.felveteli_ido.clone(), fajlido))
        });
        Self { sor, foto, index }
    }

    fn indexbol(&self) -> Option<KepIdo> {
        self.index.clone().map(|(felvetel, fajlido)| KepIdo {
            sor: self.sor,
            felvetel,
            fajlido,
        })
    }

    /// A kép saját felvételi ideje az index kiolvasásával; a fájlidő csak akkor számít, ha a képben
    /// nincs ilyen (PicasaPy `_photo_datetime`). Olvashatatlan képnél hiba: becsült dátumot nem
    /// írunk a fájlba.
    fn fajlbol(&self) -> Result<KepIdo, String> {
        let ut = self.foto.ut.display();
        let felvetel = pr_index::felveteli_ido_fajlbol(&self.foto)
            .map_err(|hiba| format!("A kép felvételi ideje nem olvasható: {ut}: {hiba}"))?;
        let fajlido = helyi_idopont_ns(self.foto.mtime_ns)
            .ok_or_else(|| format!("A kép dátuma a tartományon kívül esik: {ut}"))?;
        Ok(KepIdo {
            sor: self.sor,
            felvetel,
            fajlido,
        })
    }
}

fn helyi_idopont_ns(mtime_ns: i128) -> Option<Idopont> {
    let mp = i64::try_from(mtime_ns.div_euclid(1_000_000_000)).ok()?;
    let mikro = u32::try_from(mtime_ns.rem_euclid(1_000_000_000) / 1000).ok()?;
    idopont_masodpercbol(mp.checked_add(helyi_eltolas(mp))?, mikro)
}

/// Csak index-adatból, lemezolvasás nélkül; `None`, ha valamelyik képhez a fájlt kell olvasni.
pub(super) fn indexbol(forrasok: &[KepForras]) -> Option<Vec<KepIdo>> {
    forrasok.iter().map(KepForras::indexbol).collect()
}

/// Háttérszálról: az index-adat nélküli képek a fájlból.
pub(super) fn fajlbol(forrasok: &[KepForras]) -> Result<Vec<KepIdo>, String> {
    forrasok
        .iter()
        .map(|forras| forras.indexbol().map_or_else(|| forras.fajlbol(), Ok))
        .collect()
}
