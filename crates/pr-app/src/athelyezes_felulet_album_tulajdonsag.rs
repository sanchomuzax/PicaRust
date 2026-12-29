//! Az „Album tulajdonságai” ablak (#1038): háttérszál olvassa és menti a mezőket.
use super::{ablakot_zar, Lepes};
use crate::athelyezes::uj_mappa;
use crate::felulet::Kezelo;
use crate::index_sor::{sorra_var, IndexSor};
use crate::keptalca::felulet::album::{mezoket_ir, AlbumDef};
use crate::munkasok::INDEX_FAJL;
use crate::{naplo, AppWindow, AthelyezesAllapot, AthelyezesLap, HibasavAllapot, UjMappaAllapot};
use pr_index::{Index, IndexUresAlbum};
use pr_ini::iras::betolt_vagy_ures;
use pr_ini::mezok::albums;
use slint::ComponentHandle;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
#[derive(Default)]
pub(in crate::felulet::athelyezes_felulet) struct AlbumAdat {
    token: String,
    def: AlbumDef,
    mappak: Vec<PathBuf>,
    fuggo: Option<PathBuf>,
    /// Az index olvasási hibája: az OK ilyenkor hibát ír, nem ment.
    index_hiba: Option<String>,
}
pub(in crate::felulet::athelyezes_felulet) type MentesVege = (AlbumAdat, Option<String>);
/// Az index megnyitása a közös sorban állva; a hiba nem vész el (#1038).
fn index_nyit(gyorstar: Option<&Path>) -> Result<Option<(IndexSor, Index)>, String> {
    let ut = gyorstar
        .map(|gy| gy.join(INDEX_FAJL))
        .filter(|ut| ut.symlink_metadata().is_ok());
    let Some(ut) = ut else { return Ok(None) };
    let sor = sorra_var(&ut);
    Index::megnyit(&ut)
        .map(|index| Some((sor, index)))
        .map_err(|hiba| format!("Az albumot nem sikerült menteni: {hiba}"))
}
type Jeloltek = Result<
    (
        Option<(IndexSor, Index)>,
        Vec<PathBuf>,
        Option<IndexUresAlbum>,
    ),
    String,
>;
fn jeloltek(
    gyorstar: Option<&Path>,
    token: &str,
    tovabbi: impl Iterator<Item = PathBuf>,
) -> Jeloltek {
    let index = index_nyit(gyorstar)?;
    let (mut jeloltek, fuggo) = match &index {
        Some((_, index)) => {
            let hiba = |hiba: pr_index::Hiba| format!("Az albumot nem sikerült menteni: {hiba}");
            let mappak = index
                .mappak()
                .map_err(hiba)?
                .into_iter()
                .map(|sor| sor.ut)
                .collect();
            let fuggo = index
                .ures_albumok()
                .map_err(hiba)?
                .into_iter()
                .find(|a| a.token == token);
            (mappak, fuggo)
        }
        None => (Vec::new(), None),
    };
    for mappa in tovabbi {
        if !jeloltek.contains(&mappa) {
            jeloltek.push(mappa);
        }
    }
    Ok((index, jeloltek, fuggo))
}
/// Az album mezői háttérszálon; a név csak a tárolt mezőből jön (#1038).
pub(super) fn olvas(token: String, tagok: Vec<PathBuf>, gyorstar: Option<PathBuf>) -> AlbumAdat {
    let mut adat = AlbumAdat {
        token,
        ..Default::default()
    };
    let szulok = tagok
        .iter()
        .filter_map(|tag| tag.parent().map(Path::to_path_buf));
    let (jeloltek, fuggo) = match jeloltek(gyorstar.as_deref(), &adat.token.clone(), szulok) {
        Ok((_, jeloltek, fuggo)) => (jeloltek, fuggo),
        Err(hiba) => {
            adat.index_hiba = Some(hiba);
            (Vec::new(), None)
        }
    };
    for mappa in jeloltek {
        let Ok(dokumentum) = betolt_vagy_ures(&mappa.join(".picasa.ini")) else {
            continue;
        };
        let Some(album) = albums(&dokumentum).find(|album| album.token == adat.token) else {
            continue;
        };
        if adat.mappak.is_empty() {
            adat.def.nev = album
                .name
                .filter(|n| !n.trim().is_empty())
                .unwrap_or_default()
                .into();
            adat.def.datum = album.date.unwrap_or_default().into();
            adat.def.hely = album.location.unwrap_or_default().into();
            adat.def.leiras = album.description.unwrap_or_default().into();
            adat.def.zene = Some((album.use_music, album.music_file.into()));
        }
        adat.mappak.push(mappa);
    }
    if adat.mappak.is_empty() {
        if let Some(fuggo) = fuggo {
            adat.def.nev = fuggo
                .nev
                .filter(|nev| !nev.trim().is_empty())
                .unwrap_or_default();
            (adat.def.datum, adat.def.hely, adat.def.leiras) =
                (fuggo.datum, fuggo.hely, fuggo.leiras);
            (adat.def.zene, adat.fuggo) = (Some((fuggo.zene_be, fuggo.zene)), Some(fuggo.mappa));
        }
    }
    adat
}
/// A mentő szál (#1038): a szakaszt hordozó mappákba, üres albumnál az indexbe ment.
fn mentes(mut adat: AlbumAdat, def: &AlbumDef, gyorstar: Option<PathBuf>) -> MentesVege {
    let tovabbi: Vec<PathBuf> = adat.mappak.iter().chain(&adat.fuggo).cloned().collect();
    let (mut index, jeloltek, fuggo) = match jeloltek(
        gyorstar.as_deref(),
        &adat.token.clone(),
        tovabbi.into_iter(),
    ) {
        Ok(par) => par,
        Err(hiba) => return (adat, Some(hiba)),
    };
    if let Some(fuggo) = fuggo {
        adat.fuggo = Some(fuggo.mappa.clone());
        adat.mappak.clear();
        let Some((_, index)) = &mut index else {
            return (adat, Some("Az albumot nem sikerült menteni.".into()));
        };
        let (zene_be, zene) = def.zene.clone().unwrap_or_default();
        let uj = IndexUresAlbum {
            token: adat.token.clone(),
            mappa: fuggo.mappa,
            nev: Some(def.nev.trim().to_owned()).filter(|nev| !nev.is_empty()),
            datum: def.datum.trim().to_owned(),
            hely: def.hely.trim().to_owned(),
            leiras: def.leiras.trim().to_owned(),
            zene_be,
            zene: zene.trim().to_owned(),
        };
        return match index.ures_albumot_ment(&uj) {
            Ok(true) => {
                adat.def.nev = uj.nev.unwrap_or_default();
                (adat, None)
            }
            Ok(false) => (adat, Some("Az albumot nem sikerült menteni.".into())),
            Err(hiba) => (
                adat,
                Some(format!("Az albumot nem sikerült menteni: {hiba}")),
            ),
        };
    }
    drop(index);
    adat.fuggo = None;
    // a szakasz megléte dönt, ahogy a PicasaPy (#1038)
    adat.mappak = jeloltek
        .into_iter()
        .filter(|mappa| {
            betolt_vagy_ures(&mappa.join(".picasa.ini"))
                .is_ok_and(|dok| dok.section(&format!(".album:{}", adat.token)).is_some())
        })
        .collect();
    if adat.mappak.is_empty() {
        // szakasz és függő rekord nélküli albumnál az OK csendben nem ír
        return (adat, None);
    }
    // részleges írás után is minden érintett mappa újra olvasandó
    match mezoket_ir(&adat.mappak, &adat.token, def) {
        Ok(()) => {
            adat.def.nev = def.nev.trim().to_owned();
            (adat, None)
        }
        Err(hiba) => (adat, Some(hiba)),
    }
}
pub(super) fn ablakot_mutat(app: &AppWindow, adat: &AlbumAdat, ma: &str) {
    let mezok = app.global::<UjMappaAllapot>();
    mezok.set_album_mod(true);
    mezok.set_meglevo_mappa(false);
    mezok.set_nev(adat.def.nev.as_str().into());
    // csak az ISO dátum fordul magyarra, az ismeretlen alak marad (#1038)
    let datum = if uj_mappa::datum_iso(&adat.def.datum).as_deref() == Some(&adat.def.datum) {
        uj_mappa::datum_mezo(&adat.def.datum)
    } else {
        adat.def.datum.clone()
    };
    mezok.set_datum(datum.into());
    let (zene_be, zene) = adat.def.zene.clone().unwrap_or_default();
    mezok.set_zene_be(zene_be);
    mezok.set_zene(zene.into());
    mezok.set_zene_hiba(Default::default());
    mezok.set_hely(adat.def.hely.as_str().into());
    mezok.set_leiras(adat.def.leiras.as_str().into());
    mezok.set_hiba(Default::default());
    mezok.set_naptar_nyitva(false);
    mezok.set_ma(ma.into());
    app.global::<AthelyezesAllapot>()
        .set_lap(AthelyezesLap::UjMappa);
}
impl Kezelo {
    /// Válasz az „Album tulajdonságai” ablakra (#1038).
    pub(super) fn album_tulajdonsag_valasz(&mut self, app: &AppWindow, lepes: Lepes, kod: i32) {
        let adat = match lepes {
            Lepes::AlbumAblak(adat) if kod != 0 => adat,
            Lepes::AlbumAblak(_) | Lepes::AlbumBetoltes(_) => {
                return ablakot_zar(&mut self.athelyezes, app);
            }
            lepes => return self.tulajdonsag_all(lepes),
        };
        let mezok = app.global::<UjMappaAllapot>();
        // hibás dátummal az ablak nyitva marad, a beírt mezők nem vesznek el
        let Some(datum) = uj_mappa::datum_iso(&mezok.get_datum()) else {
            return self.tulajdonsag_all(Lepes::AlbumAblak(adat));
        };
        // indexhibánál a PicasaPy bezárja az ablakot, a hiba a sávra kerül (#1038)
        if let Some(hiba) = &adat.index_hiba {
            app.global::<HibasavAllapot>()
                .set_szoveg(hiba.as_str().into());
            return ablakot_zar(&mut self.athelyezes, app);
        }
        let def = AlbumDef {
            nev: mezok.get_nev().into(),
            datum,
            hely: mezok.get_hely().into(),
            leiras: mezok.get_leiras().into(),
            zene: Some((mezok.get_zene_be(), mezok.get_zene().into())),
        };
        if let Some(szal) = self.athelyezes.szal.take() {
            let _ = szal.join();
        }
        let (ki, be) = mpsc::channel();
        let gyorstar = self.gyorstar.clone();
        self.athelyezes.szal = Some(std::thread::spawn(move || {
            let _ = ki.send(mentes(adat, &def, gyorstar));
        }));
        self.tulajdonsag_all(Lepes::AlbumMentes(be));
    }
    /// A mentés vége: minden érintett mappa újra olvasandó (#1038).
    pub(super) fn album_mentes_vege(&mut self, app: &AppWindow, vege: MentesVege) {
        let (adat, hiba) = vege;
        for mappa in adat.mappak.iter().chain(&adat.fuggo) {
            self.figyelo_olvasas.ujraolvasast_ker(mappa.clone());
        }
        match hiba {
            None => {
                let mut oldalsav = self.oldalsav_kezelo.borrow_mut();
                let ures = adat.fuggo.is_some();
                // üres névnél az ini és a beépített sor neve marad (#1038)
                if ures || !adat.def.nev.trim().is_empty() {
                    oldalsav
                        .albumok
                        .albumlista
                        .nevet_frissit(&adat.token, &adat.def.nev, ures);
                }
                oldalsav.albumok.szinkronizal(app);
            }
            Some(hiba) => {
                naplo(&format!("album tulajdonsagainak mentese: {hiba}"));
                app.global::<HibasavAllapot>()
                    .set_szoveg(hiba.as_str().into());
            }
        }
        ablakot_zar(&mut self.athelyezes, app);
    }
}
#[cfg(test)]
#[path = "athelyezes_felulet_album_tulajdonsag_tesztek.rs"]
mod tesztek;
