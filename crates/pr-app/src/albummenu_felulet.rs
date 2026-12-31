//! Az albumsor és a Legutóbb frissítve sor helyi menüjének parancsai (#971), a PicasaPy
//! `FolderPaneMenus.qml` útja szerint. A kijelölés, a tulajdonságablak és a mappa
//! újraolvasása a meglévő utakon megy; a törlés, a rendezés és a névcímkék a felület
//! eseménysorán jutnak a kezelőhöz.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use pr_index::kepsorrend::{sorted_album, KepSorrendRekord};
use slint::{ComponentHandle, SharedString};

use super::super::racs_felulet::{FeluletiEsemeny, Ujraolvasas};
use super::super::Kezelo;
use crate::keptalca::felulet::album as keptalca_album;
use crate::{naplo, AppWindow, AthelyezesAllapot, HelyiMenuAllapot, MenuAllapot};

/// A két albummenü egy tétele.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AlbumMuvelet {
    OsszesKijelolese,
    KijelolesTorlese,
    KijelolesMegforditasa,
    IndexkepFrissites,
    ExportAsHtml,
    Torles,
    Leiras,
    Nevcimkek,
    /// A rendezés módja (`date`, `name`, `size`, `reverse`).
    Rendezes(&'static str),
    /// A Legutóbb frissítve menüjének azon tételei, amelyek a PicasaPy-ban sem tesznek
    /// semmit, mert ez a menü nem ad át albumazonosítót.
    Hatastalan,
}

/// A menütétel művelete. Ami mögött nincs PicaRust-funkció (HTML-export, Google Fotók,
/// online műveletek, a Legutóbb frissítve törlése), annak nincs.
pub(crate) fn tetel_muvelete(azonosito: &str) -> Option<AlbumMuvelet> {
    use AlbumMuvelet as M;
    Some(match azonosito {
        "albumMenuDelete" => M::Torles,
        "albumMenuEditDescription" => M::Leiras,
        "albumMenuAddNameTags" => M::Nevcimkek,
        "albumMenuSelectAll" | "recentMenuSelectAll" => M::OsszesKijelolese,
        "albumMenuClearSelection" | "recentMenuClearSelection" => M::KijelolesTorlese,
        "albumMenuInvertSelection" | "recentMenuInvertSelection" => M::KijelolesMegforditasa,
        "albumMenuRefreshThumbnails" | "recentMenuRefreshThumbnails" => M::IndexkepFrissites,
        "albumMenuExportAsHtml" | "recentMenuExportAsHtml" => M::ExportAsHtml,
        "albumMenuSortByDate" => M::Rendezes("date"),
        "albumMenuSortByName" => M::Rendezes("name"),
        "albumMenuSortBySize" => M::Rendezes("size"),
        "albumMenuSortReverse" => M::Rendezes("reverse"),
        "recentMenuEditDescription"
        | "recentMenuAddNameTags"
        | "recentMenuSortByDate"
        | "recentMenuSortByName"
        | "recentMenuSortBySize"
        | "recentMenuSortReverse" => M::Hatastalan,
        _ => return None,
    })
}

/// A kezelőnek küldött kérés vagy a háttérszál válasza.
pub(crate) enum AlbumMenuEsemeny {
    /// A megerősített törlés.
    Torles(String),
    /// Kiírva: az átírt mappák vagy a hiba szövege.
    Torolve(String, Result<Vec<PathBuf>, String>),
    /// Az album, a mód és igaz értékkel a csökkenő irány (Shift a választáskor).
    Rendezes(String, &'static str, bool),
    Nevcimkek(String),
}

fn kuld(esemeny: AlbumMenuEsemeny) {
    super::kuld_esemenyt(FeluletiEsemeny::AlbumMenu(esemeny));
}

pub(crate) fn vegrehajt(app: &AppWindow, muvelet: AlbumMuvelet) {
    let token = app.global::<HelyiMenuAllapot>().get_album_token();
    match muvelet {
        AlbumMuvelet::OsszesKijelolese => app.invoke_minden_kijeloles(),
        AlbumMuvelet::KijelolesTorlese => app.invoke_kijeloles_torles(),
        AlbumMuvelet::KijelolesMegforditasa => app.invoke_kijeloles_megfordit(),
        // a tulajdonságablak az album azonosítójára az album lapját nyitja (#1038)
        AlbumMuvelet::Leiras => app
            .global::<AthelyezesAllapot>()
            .invoke_mappa_tulajdonsag_kert(token),
        // a PicasaPy `resyncFolder(currentFolder)` útja: albumnézetben az előzőleg nyitott
        // mappa marad az aktuális
        AlbumMuvelet::IndexkepFrissites => {
            let mappa = crate::felulet::mappa_rendezes_felulet::cel_mappa(app, false);
            if let Some(mappa) = mappa {
                super::kuld_esemenyt(FeluletiEsemeny::MappaUjraolvasas(
                    mappa,
                    Ujraolvasas::Figyelo,
                ));
            }
        }
        AlbumMuvelet::Torles => kerdest_nyit(app, &token),
        AlbumMuvelet::ExportAsHtml => {
            let forras = if token.is_empty() {
                SharedString::default()
            } else {
                format!("album:{token}").into()
            };
            app.global::<crate::WebExportAllapot>()
                .invoke_nyitas_kerve(false, forras);
        }
        AlbumMuvelet::Nevcimkek => kuld(AlbumMenuEsemeny::Nevcimkek(token.into())),
        AlbumMuvelet::Rendezes(mod_ertek) => {
            // a PicasaPy `sortAlbum` útja: a választáskor lenyomott Shift a három
            // kulcsnál csökkenő irányt ad a rendezésnek, a fordított sorrenden nem változtat
            let csokkeno = app.global::<MenuAllapot>().get_valasztas_shift();
            kuld(AlbumMenuEsemeny::Rendezes(
                token.into(),
                mod_ertek,
                csokkeno,
            ));
        }
        AlbumMuvelet::Hatastalan => {}
    }
}

/// A törlés megerősítő ablaka (PicasaPy `_askDeleteAlbum`); ismeretlen tokennel nem nyílik.
fn kerdest_nyit(app: &AppWindow, token: &str) {
    use slint::Model;

    let nev = app
        .get_albumok()
        .iter()
        .find(|album| album.token == token)
        .map(|album| album.nev);
    let Some(nev) = nev else { return };
    let helyi = app.global::<HelyiMenuAllapot>();
    helyi.set_album_torles_token(token.into());
    helyi.set_album_torles_szoveg(format!("Biztosan törli a(z) \"{nev}\" albumot?").into());
    helyi.set_album_torles_kerdes(true);
}

/// A megerősítő ablak válaszának bekötése; az albumtagság bekötése hívja.
pub(super) fn bekot(app: &AppWindow) {
    let gyenge = app.as_weak();
    app.global::<HelyiMenuAllapot>()
        .on_album_torles_valasz(move |igen| {
            let Some(app) = gyenge.upgrade() else { return };
            let helyi = app.global::<HelyiMenuAllapot>();
            helyi.set_album_torles_kerdes(false);
            let token = helyi.get_album_torles_token();
            helyi.set_album_torles_token(Default::default());
            if igen && !token.is_empty() {
                kuld(AlbumMenuEsemeny::Torles(token.into()));
            }
        });
}

/// A tagok sorrendje a PicasaPy `sorted_album` szabálya szerint. Az indexből hiányzó tag a
/// lista végén marad, a mostani sorrendjében. Háttérszálon fut.
fn rendezett_tagok(
    tagok: Vec<PathBuf>,
    mod_ertek: &str,
    csokkeno: bool,
    gyorstar: Option<&Path>,
) -> Vec<PathBuf> {
    use crate::felulet::mappa_rendezes_felulet::{datum_kulcs, index_sorok};

    if mod_ertek == "reverse" {
        return tagok.into_iter().rev().collect();
    }
    let mut indexelt = HashMap::new();
    if let Some(gyorstar) = gyorstar {
        let mappak: BTreeSet<&Path> = tagok.iter().filter_map(|ut| ut.parent()).collect();
        for mappa in mappak {
            match index_sorok(gyorstar, mappa) {
                Ok(sorok) => indexelt.extend(sorok.into_iter().map(|sor| (sor.ut.clone(), sor))),
                Err(hiba) => naplo(&format!(
                    "az album rendezése: az index nem olvasható: {hiba}"
                )),
            }
        }
    }
    let (ismert, hianyzo): (Vec<PathBuf>, Vec<PathBuf>) =
        tagok.into_iter().partition(|ut| indexelt.contains_key(ut));
    let rekordok: Vec<KepSorrendRekord> = ismert
        .iter()
        .filter_map(|ut| {
            let sor = indexelt.get(ut)?;
            Some(KepSorrendRekord {
                mappa: ut.parent()?.to_string_lossy().into_owned(),
                nev: ut.file_name()?.to_string_lossy().into_owned(),
                meret: sor.meret,
                mtime_ns: sor.mtime_ns,
                datum_kulcs: datum_kulcs(sor),
            })
        })
        .collect();
    let utak: HashMap<(&str, &str), &PathBuf> = rekordok
        .iter()
        .zip(&ismert)
        .map(|(rekord, ut)| ((rekord.mappa.as_str(), rekord.nev.as_str()), ut))
        .collect();
    match sorted_album(&rekordok, mod_ertek, csokkeno) {
        Ok(rendezett) => rendezett
            .into_iter()
            .filter_map(|rekord| utak.get(&(rekord.mappa.as_str(), rekord.nev.as_str())))
            .map(|ut| (*ut).clone())
            .chain(hianyzo)
            .collect(),
        Err(hiba) => {
            naplo(&format!("az album rendezése nem indult el: {hiba:?}"));
            ismert.iter().cloned().chain(hianyzo).collect()
        }
    }
}

impl Kezelo {
    pub(in crate::felulet) fn album_menu_esemeny(
        &mut self,
        app: &AppWindow,
        esemeny: AlbumMenuEsemeny,
    ) {
        match esemeny {
            AlbumMenuEsemeny::Torles(token) => self.albumot_torol(token),
            AlbumMenuEsemeny::Torolve(token, eredmeny) => self.album_torolve(app, &token, eredmeny),
            AlbumMenuEsemeny::Rendezes(token, mod_ertek, csokkeno) => {
                self.albumot_rendez(token, mod_ertek, csokkeno)
            }
            AlbumMenuEsemeny::Nevcimkek(token) => self.album_arckeresese(&token),
        }
    }

    /// A tagok a rejtettekkel együtt: a PicasaPy művelete az egész albumra szól.
    fn album_tagjai(&self, token: &str) -> Vec<PathBuf> {
        self.oldalsav_kezelo
            .borrow()
            .albumok
            .albumlista
            .tagok(token, true)
    }

    /// Az írás a sorrendtartó írón megy, amelyet a program kilépéskor bevár.
    fn albumot_torol(&mut self, token: String) {
        let index_ut = self
            .gyorstar
            .as_deref()
            .map(|gyorstar| gyorstar.join(crate::munkasok::INDEX_FAJL));
        let tag_mappak: Vec<PathBuf> = self
            .album_tagjai(&token)
            .iter()
            .filter_map(|ut| ut.parent().map(PathBuf::from))
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let ki = self.felulet_ki.clone();
        self.athelyezes.irok.sorban(move || {
            let eredmeny = keptalca_album::albumot_torol(&token, &tag_mappak, index_ut.as_deref());
            let _ = ki.send(FeluletiEsemeny::AlbumMenu(AlbumMenuEsemeny::Torolve(
                token, eredmeny,
            )));
        });
    }

    /// A törölt album lekerül a listáról; ha épp ez volt nyitva, a nézet a teljes képtár.
    fn album_torolve(
        &mut self,
        app: &AppWindow,
        token: &str,
        eredmeny: Result<Vec<PathBuf>, String>,
    ) {
        let mappak = match eredmeny {
            Ok(mappak) => mappak,
            Err(hiba) => {
                let uzenet = format!("Az album törlése nem sikerült: {hiba}");
                crate::felulet::mappa_rendezes_felulet::hiba(app, uzenet);
                return;
            }
        };
        let nyitott = app.get_aktiv_album() == token;
        {
            let mut oldalsav = self.oldalsav_kezelo.borrow_mut();
            oldalsav.albumok.albumlista.album_torol(token);
            if nyitott {
                let mut allapot = self.allapot.borrow_mut();
                oldalsav.albumok.vissza_konyvtarba(
                    app,
                    &mut allapot,
                    &mut self.kijeloles,
                    &self.modell,
                );
            }
            oldalsav.szinkronizal(app);
        }
        if nyitott {
            app.set_gorgetes(0.0);
            self.kijeloles_kozzetetele(app);
        }
        for mappa in mappak {
            self.figyelo_olvasas.ujraolvasast_ker(mappa);
        }
    }

    fn albumot_rendez(&mut self, token: String, mod_ertek: &'static str, csokkeno: bool) {
        let tagok = self.album_tagjai(&token);
        let gyorstar = self.gyorstar.clone();
        let ki = self.felulet_ki.clone();
        self.athelyezes.irok.sorban(move || {
            use crate::felulet::mappa_rendezes_felulet::{album_atrendezes_es_iras, friss_sorrend};

            // az index olvasása közben a mappák beolvasása nem írhatja
            let index_ut = gyorstar
                .as_deref()
                .map(|gyorstar| gyorstar.join(crate::munkasok::INDEX_FAJL));
            let _sor = index_ut.as_deref().map(crate::index_sor::sorra_var);
            // a lemezen most álló sorrend: egy előző írás közben befejeződhetett
            let tagok = friss_sorrend(&token, tagok);
            let uj = rendezett_tagok(tagok, mod_ertek, csokkeno, gyorstar.as_deref());
            if let Some((uj, kimaradt)) = album_atrendezes_es_iras(&token, &uj, &uj, None) {
                let hiba = (!kimaradt.is_empty()).then(|| {
                    let uzenet = format!(
                        "Az album sorrendje nem íródott ki ezekben a mappákban: {}",
                        kimaradt.join("; ")
                    );
                    naplo(&uzenet);
                    uzenet
                });
                let _ = ki.send(FeluletiEsemeny::AlbumRendezesKesz(token, uj, hiba));
            }
        });
    }

    /// „Névcímkék hozzáadása” (PicasaPy `scanAlbum`): az album még fel nem dolgozott képei az
    /// arckereső sorába kerülnek.
    fn album_arckeresese(&mut self, token: &str) {
        let tagok: BTreeSet<PathBuf> = self.album_tagjai(token).into_iter().collect();
        for foto in self.teljes_konyvtar().iter().flat_map(|mappa| &mappa.fotok) {
            if !tagok.contains(&foto.ut)
                || crate::munkasok::arckeresesbol_kimarad(foto, &self.indulo.arc_kesz_kulcsok)
            {
                continue;
            }
            self.arc_szamlalo.hatterbe(foto.clone(), &self.arc_ki);
        }
    }
}
