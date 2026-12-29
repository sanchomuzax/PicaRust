//! Az „Áthelyezés új mappába” ablak (#548): megnyitás, válasz, majd a mappa létrehozása és a
//! kötegelt áthelyezés háttérszálon. Mérce: PicasaPy `moveSelectionToNewFolder`: az OK után nincs
//! külön megerősítés, névütközésnél átnevezés. A zene `Tallózás…` gombja (#562) a fájlválasztót
//! szintén háttérszálon nyitja, hogy a felület közben éljen.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::Arc;

use pr_ini::tulajdonsag::MappaTulajdonsagok;
use slint::{ComponentHandle, ModelRc, VecModel};

use super::super::racs_felulet::FeluletiEsemeny;
use super::mappa_felulet::jelzi;
use super::{AthelyezesKezelo, Szakasz};
use crate::athelyezes::{self, naptar, uj_mappa};
use crate::fajlvalaszto::{self, FajlValaszto};
use crate::keptalca::felulet::album::{tagokat_ir, AlbumDef, Definicio};
use crate::{
    AppWindow, AthelyezesAllapot, AthelyezesLap, HibasavAllapot, NaptarNap, TarsitasAllapot,
    UjMappaAllapot,
};

/// A PicasaPy `untitledFolderName`.
const NEVTELEN: &str = "Névtelen";
/// A PicasaPy `createEmptyAlbum` hibája a magyar fordítás szerint (`picasapy_hu.ts`).
const ALBUM_MAPPA_HIBA: &str = "Albumot csak indexelt képmappába lehet menteni.";

/// A zenefájl választása: a cserélhető választó és a nyitva lévő ablak eredménye.
pub(super) struct ZeneValasztas {
    pub(super) valaszto: FajlValaszto,
    pub(super) fut: Option<Receiver<Result<Option<PathBuf>, String>>>,
}

impl Default for ZeneValasztas {
    fn default() -> Self {
        Self {
            valaszto: fajlvalaszto::rendszer_valaszto(),
            fut: None,
        }
    }
}

/// Az ablak visszahívásai: a zene gombja, a dátum ellenőrzése és a lenyíló naptár.
pub(super) fn bekot(app: &AppWindow, felulet_ki: &Sender<FeluletiEsemeny>) {
    let mezok = app.global::<UjMappaAllapot>();
    let ki = felulet_ki.clone();
    mezok.on_zene_tallozas(move || {
        let _ = ki.send(FeluletiEsemeny::AthelyezesZeneTallozas);
    });
    mezok.on_datum_jo(|szoveg| uj_mappa::datum_iso(&szoveg).is_some());
    let ki = felulet_ki.clone();
    app.global::<AthelyezesAllapot>()
        .on_mappa_tulajdonsag_kert(move |ut| {
            let ut = ut.as_str().into();
            let _ = ki.send(FeluletiEsemeny::MappaTulajdonsagKerelem(ut));
        });
    let gyenge = app.as_weak();
    mezok.on_naptar_nyit(move || {
        let Some(app) = gyenge.upgrade() else { return };
        let mezok = app.global::<UjMappaAllapot>();
        let datum = mezok.get_datum();
        mezok.set_naptar_honap(naptar::mutatott_honap(&datum, &mezok.get_ma()));
        mezok.set_naptar_valasztott(datum);
        mezok.set_naptar_nyitva(true);
    });
    mezok.on_naptar_cim(|honap| naptar::cim(honap).into());
    mezok.on_naptar_napok(|honap, valasztott| {
        let valasztott = uj_mappa::datum_iso(&valasztott);
        let napok: Vec<NaptarNap> = naptar::racs(honap)
            .into_iter()
            .map(|nap| NaptarNap {
                szam: nap.nap.to_string().into(),
                mezo: uj_mappa::datum_mezo(&nap.iso).into(),
                sajat: nap.sajat_honap,
                valasztott: valasztott.as_deref() == Some(nap.iso.as_str()),
            })
            .collect();
        ModelRc::new(VecModel::from(napok))
    });
}

impl super::super::Kezelo {
    /// Fájl > Áthelyezés új mappába: nézőben a filmszalag középső képével, rácsban a kijelölt
    /// képekkel nyílik; az új mappa az első kép mappájában jön létre, dátuma a fókuszképé. Az
    /// `album` kérés a Fájl > Új album (#602).
    pub(in super::super) fn uj_mappaba(&mut self, app: &AppWindow, album: bool) {
        let (utak, felvetel, celmappa) = self.uj_mappaba_rogzites(app);
        self.uj_mappaba_utak(app, album, utak, felvetel, celmappa);
    }
    pub(in super::super) fn uj_mappaba_rogzites(
        &self,
        app: &AppWindow,
    ) -> (Vec<PathBuf>, Option<String>, Option<PathBuf>) {
        let (utak, fokusz, felvetel) = {
            let allapot = self.allapot.borrow();
            let ut = |id: &usize| allapot.fotok.get(*id).map(|foto| foto.ut.clone());
            let (utak, fokusz) = if app.get_nezo_nyitva() {
                let fokusz = allapot.nezo_celkep_ut();
                let utak = fokusz.iter().cloned().collect();
                (utak, fokusz)
            } else {
                let utak: Vec<PathBuf> = self.kijeloles.kijelolt().iter().filter_map(ut).collect();
                let fokusz = self.kijeloles.kurzor().as_ref().and_then(ut);
                (utak, fokusz)
            };
            let felvetel = fokusz.as_ref().or_else(|| utak.first()).and_then(|ut| {
                let adat = allapot.felirat_adatok().get(ut.as_os_str())?;
                adat.felveteli_ido.clone()
            });
            (utak, fokusz, felvetel)
        };
        let (megnyitott, elso_mappa) = {
            let oldalsav = self.oldalsav_kezelo.borrow();
            (
                oldalsav.modell.aktiv_ut().map(PathBuf::from),
                oldalsav.modell.elso_lathato_mappa().map(PathBuf::from),
            )
        };
        let celmappa = album_celmappa(megnyitott, utak.first().or(fokusz.as_ref()), elso_mappa);
        (utak, felvetel, celmappa)
    }
    pub(in super::super) fn uj_mappaba_utak(
        &mut self,
        app: &AppWindow,
        album: bool,
        utak: Vec<PathBuf>,
        felvetel: Option<String>,
        celmappa: Option<PathBuf>,
    ) {
        let eltolas = self
            .oldalsav_kezelo
            .borrow()
            .albumok
            .albumlista
            .helyi_eltolas_mp();
        let ma = mai_nap(eltolas);
        if album {
            self.athelyezes.uj_album_nyitas(app, celmappa, &ma);
        } else {
            self.athelyezes
                .uj_mappa_nyitas(app, utak, felvetel.as_deref(), &ma);
        }
    }
}

impl super::super::Kezelo {
    pub(in super::super) fn sorban_allt_torles_vissza(
        &mut self,
        app: &AppWindow,
        utak: Vec<PathBuf>,
    ) {
        self.athelyezes.varakozo_torles_fut = false;
        self.athelyezes.varakozo_torles_var = true;
        self.athelyezes.varakozo_fut = false;
        self.athelyezes.varakozo_latott = false;
        self.athelyezes
            .varakozo
            .push_front(FeluletiEsemeny::TorlesKerelem(utak));
        self.sor_jelzes(app);
    }
    pub(in super::super) fn torles_kesz_es_sor(&mut self, app: &AppWindow, utak: Vec<PathBuf>) {
        if utak.is_empty() {
            // idegen törlés vége: csak a rá várakozó sorból vett törlést engedi tovább
            self.athelyezes.varakozo_torles_var = false;
        } else {
            self.torles_kesz(app, &utak);
        }
    }
    pub(in super::super) fn mappa_esemeny_es_sor(
        &mut self,
        app: &AppWindow,
        e: crate::mappa_muveletek::MappaEsemeny,
    ) {
        use crate::mappa_muveletek::MappaEsemeny as M;
        match &e {
            M::Torles(ut, _) => self.futo_mappa_torlest_jegyez(ut),
            M::Eltavolitas(ut) if self.gyorstar.is_some() => self.futo_mappa_torlest_jegyez(ut),
            M::Torolve(ut, _) | M::Eltavolitva(ut, _) => {
                if let Some(hely) = self
                    .athelyezes
                    .futo_mappa_torlesek
                    .iter()
                    .position(|futo| futo == ut)
                {
                    self.athelyezes.futo_mappa_torlesek.remove(hely);
                } else if self.athelyezes.varakozo_mappa_torles.as_ref() == Some(ut) {
                    self.varakozo_torles_kesz();
                }
            }
            _ => {}
        }
        self.mappa_esemeny(app, e);
    }
    fn futo_mappa_torlest_jegyez(&mut self, ut: &Path) {
        if !self
            .athelyezes
            .futo_mappa_torlesek
            .contains(&ut.to_path_buf())
        {
            self.athelyezes.futo_mappa_torlesek.push(ut.to_path_buf());
        }
    }
    pub(in super::super) fn sor_jelzes(&self, app: &AppWindow) {
        let mozog = matches!(self.athelyezes.szakasz, Szakasz::MappaAthelyezes)
            || !self.athelyezes.varakozo.is_empty();
        app.global::<AthelyezesAllapot>().set_mappa_mozog(mozog);
    }
    pub(in crate::felulet) fn varakozok_uteme(&mut self, app: &AppWindow) {
        self.sor_jelzes(app);
        loop {
            if self.athelyezes.varakozo.is_empty() {
                if self.athelyezes.varakozo_latott {
                    self.athelyezes.varakozo_fut = false;
                    self.athelyezes.varakozo_latott = false;
                }
                return;
            }
            if self.varakozo_foglalt(app) {
                self.athelyezes.varakozo_latott |= self.athelyezes.varakozo_fut;
                return;
            }
            if self.athelyezes.varakozo_fut && !self.athelyezes.varakozo_latott {
                return;
            }
            self.athelyezes.varakozo_fut = false;
            self.athelyezes.varakozo_latott = false;
            let Some(esemeny) = self.athelyezes.varakozo.pop_front() else {
                return;
            };
            self.sor_jelzes(app);
            use crate::mappa_muveletek::MappaEsemeny as M;
            use FeluletiEsemeny as E;
            let torles = matches!(
                esemeny,
                E::TorlesKerelem(_) | E::Mappa(M::Torles(..) | M::Eltavolitas(_))
            );
            let indult = self.varakozo_indit(app, esemeny);
            self.athelyezes.varakozo_latott = self.varakozo_foglalt(app);
            self.athelyezes.varakozo_fut = true;
            if !indult || (!torles && !self.athelyezes.varakozo_latott) {
                self.athelyezes.varakozo_fut = false;
                continue;
            }
            return;
        }
    }
    fn varakozo_foglalt(&self, app: &AppWindow) -> bool {
        // a rács frissítésére várakozás a gyökéren kívüli, másik figyelt mappába húzott képekre
        // is szól (#1093), különben a következő kérés a rács frissülése előtt elmaradna
        let racs = self.athelyezes.varakozo_racs.as_ref();
        let racs_var = racs.is_some_and(|(utak, hatar)| {
            let fotok = &self.allapot.borrow().fotok;
            std::time::Instant::now() < *hatar
                && utak.iter().any(|ut| !fotok.iter().any(|f| &f.ut == ut))
        });
        use crate::mappa_muveletek::MappaEsemeny as M;
        let elso_idegen = match self.athelyezes.varakozo.front() {
            Some(FeluletiEsemeny::Mappa(M::Torles(ut, _) | M::Eltavolitas(ut))) => {
                self.athelyezes.futo_mappa_torlesek.contains(ut)
            }
            _ => false,
        };
        // a sor nem indul a futó Mentés vagy Visszaállítás, a nyitott mentési párbeszéd és
        // az albumba írás háttérszála mellett (#1093), különben a második mentési kérés
        // a foglalt jelző miatt elveszne
        crate::mentes_eredeti_felulet::foglalt()
            || app.global::<crate::MentesAllapot>().get_parbeszed() != 0
            || self.athelyezes.irok.foglalt_e()
            || self.athelyezes.varakozo_torles_fut
            || self.athelyezes.varakozo_torles_var
            || elso_idegen
            || racs_var
            || !self.athelyezes.kijeloles_celok.is_empty()
            || !matches!(self.athelyezes.szakasz, Szakasz::Nyugalom)
            || app.global::<AthelyezesAllapot>().get_lap() != crate::AthelyezesLap::Nincs
            || !app.global::<TarsitasAllapot>().get_hiba().is_empty()
            || app
                .global::<crate::felulet_generalt::ImportalasAllapot>()
                .get_nyitva()
    }
    pub(in crate::felulet) fn varakozo_indit(
        &mut self,
        app: &AppWindow,
        esemeny: FeluletiEsemeny,
    ) -> bool {
        use FeluletiEsemeny as E;
        let rogzitett = match &esemeny {
            E::AthelyezesKerelemUtak(u, _)
            | E::ExportalasKerelemUtak(u)
            | E::AtnevezesKerelemUtak(u)
            | E::TorlesKerelem(u)
            | E::MentesKerelemUtak(u, _)
            | E::Talca(
                crate::keptalca::felulet::TalcaEsemeny::AlbumhozAd(_, u)
                | crate::keptalca::felulet::TalcaEsemeny::AlbumbolKivesz(_, u)
                | crate::keptalca::felulet::TalcaEsemeny::UjAlbumKepekkel(u),
            )
            | E::UjMappabaUtak(false, u, ..) => Some(u),
            _ => None,
        };
        if let Some(utak) = rogzitett {
            let allapot = self.allapot.borrow();
            let van = utak
                .iter()
                .any(|ut| allapot.fotok.iter().any(|f| &f.ut == ut));
            if !utak.is_empty() && !van {
                jelzi(app, "A sorban álló kérés képei már nincsenek a képtárban.");
                return false;
            }
        }
        match esemeny {
            E::SorbanAlltMappaElmaradt => {
                jelzi(
                    app,
                    "A sorban álló kérés elmaradt, mert a mappa közben megváltozott.",
                );
                return false;
            }
            E::MappaAthelyezesKerelem(ut) => self.mappa_athelyezes_kerelem(app, ut, true),
            E::Talca(
                talca @ (crate::keptalca::felulet::TalcaEsemeny::AlbumhozAd(..)
                | crate::keptalca::felulet::TalcaEsemeny::AlbumbolKivesz(..)
                | crate::keptalca::felulet::TalcaEsemeny::UjAlbumKepekkel(..)),
            ) => self.talca_esemeny(app, talca),
            E::MentesKerelemUtak(utak, vissza) => {
                crate::mentes_eredeti_felulet::sorbol_indit(app, utak, vissza);
            }
            E::MappaTulajdonsagKerelem(ut) => self.mappa_tulajdonsag_nyitas(ut),
            E::AthelyezesKerelemUtak(utak, cel) => self.athelyezes.kerelem(utak, cel),
            E::ExportalasKerelemUtak(utak) => self.exportalas_nyitas_utak(app, utak),
            E::AtnevezesKerelemUtak(utak) => self.atnevezes_nyitas_utak(app, utak),
            E::UjMappabaUtak(album, utak, felvetel, celmappa) => {
                self.uj_mappaba_utak(app, album, utak, felvetel, celmappa)
            }
            E::ImportalasKerelem => self.importalas.nyitas(app),
            E::FajlmuveletKerelem(_) => {
                let cel = crate::lemezen_megkeres_felulet::megnyitott_mappa(app).filter(|m| {
                    let a = self.allapot.borrow();
                    !a.szurt()
                        || a.mappa_index_ut(&m.to_string_lossy())
                            .is_some_and(|i| a.fejlec_db(i) > 0)
                });
                self.athelyezes.vagolap_beillesztes(app, cel);
            }
            E::TalcaUjAlbumUtak(kepek, cel) => {
                self.uj_mappaba_utak(app, true, Vec::new(), None, cel);
                self.athelyezes.uj_album_kepei(kepek);
            }
            E::Mappa(e) => {
                use crate::mappa_muveletek::MappaEsemeny as M;
                let ut = match &e {
                    M::Torles(ut, _) => Some(ut.clone()),
                    M::Eltavolitas(ut) if self.gyorstar.is_some() => Some(ut.clone()),
                    _ => None,
                };
                self.athelyezes.varakozo_torles_fut = ut.is_some();
                self.athelyezes.varakozo_mappa_torles = ut;
                self.mappa_esemeny(app, e);
            }
            E::TorlesKerelem(utak) => {
                if self.athelyezes.varakozo_torles_fut {
                    self.athelyezes.varakozo_torles_fut = false;
                    self.athelyezes.varakozo_torles_var = true;
                    self.athelyezes.varakozo.push_front(E::TorlesKerelem(utak));
                    self.sor_jelzes(app);
                    return true;
                }
                self.athelyezes.varakozo_torles_fut = true;
                crate::lemezen_megkeres_felulet::rogzitett_torles(utak);
                app.global::<AthelyezesAllapot>().invoke_torles_kert();
                crate::lemezen_megkeres_felulet::rogzitett_torles(Vec::new());
            }
            _ => return false,
        }
        true
    }
    pub(in crate::felulet) fn varakozo_torles_kesz(&mut self) {
        self.athelyezes.varakozo_torles_fut = false;
        self.athelyezes.varakozo_mappa_torles = None;
        if self.athelyezes.varakozo_fut {
            self.athelyezes.varakozo_latott = true;
        }
    }
}
impl AthelyezesKezelo {
    pub(super) fn hiba(&mut self, app: &AppWindow, uzenet: String) {
        let lap = crate::fajlmuveletek::hiba_parbeszed("move", uzenet);
        let felulet = app.global::<AthelyezesAllapot>();
        felulet.set_cim(lap.cim_magyar.into());
        felulet.set_szoveg(lap.uzenet.as_str().into());
        felulet.set_torles_jelolo(false);
        felulet.set_lap(AthelyezesLap::Hiba);
        self.szakasz = Szakasz::Lezaras;
    }
}
pub(super) fn bezar(app: &AppWindow) {
    app.global::<AthelyezesAllapot>().set_torles_jelolo(false);
    app.global::<AthelyezesAllapot>().set_export_eredmeny(false);
    app.global::<AthelyezesAllapot>()
        .set_lap(AthelyezesLap::Nincs);
}
/// A mai nap ISO alakban, a helyi idő UTC-eltérésével.
pub(super) fn mai_nap(eltolas_mp: i64) -> String {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .and_then(|ido| i64::try_from(ido.as_secs()).ok())
        .and_then(|mp| crate::oldalsav::naptar_datum(mp.saturating_add(eltolas_mp)))
        .map_or_else(String::new, |(ev, ho, nap)| {
            format!("{ev:04}-{ho:02}-{nap:02}")
        })
}

/// Az üres album mappája a PicasaPy mérése szerint: a legutóbb megnyitott mappa (`currentFolder`,
/// album-nézetben is megmarad), enélkül a kijelölt vagy a fókuszban lévő kép mappája
/// (`newAlbumFolderPath`). Friss indítás után, kattintás előtt egyik sincs meg: ilyenkor a
/// könyvtár első látható mappája a cél, hogy az Új album kattintás nélkül is működik (#687).
fn album_celmappa(
    megnyitott: Option<PathBuf>,
    kep: Option<&PathBuf>,
    elso_mappa: Option<PathBuf>,
) -> Option<PathBuf> {
    megnyitott
        .or_else(|| {
            kep.and_then(|ut| ut.parent())
                .filter(|mappa| !mappa.as_os_str().is_empty())
                .map(Path::to_path_buf)
        })
        .or(elso_mappa)
}

impl AthelyezesKezelo {
    /// Az ablak a PicasaPy `openFor` kezdőértékeivel; kijelölés nélkül nem nyílik. A `felvetel` a
    /// fókuszban lévő kép ideje, a `ma` a mai nap ISO alakban.
    pub(in super::super) fn uj_mappa_nyitas(
        &mut self,
        app: &AppWindow,
        utak: Vec<PathBuf>,
        felvetel: Option<&str>,
        ma: &str,
    ) {
        if !matches!(self.szakasz, Szakasz::Nyugalom) || utak.is_empty() {
            return;
        }
        self.ablakot_nyit(app, false, &uj_mappa::kezdo_datum(felvetel, ma), ma);
        self.szakasz = Szakasz::UjMappa(utak);
    }

    /// Az „Album tulajdonságai” ablak (PicasaPy `openNewAlbum`): a kijelölés nem számít, a dátum
    /// a mai nap, a `mappa` az a mappa, amelyhez az üres album tartozik. Nyitott párbeszéd
    /// mellett a kérés hatástalan, a nyitott ablak módját sem állítja át.
    pub(in super::super) fn uj_album_nyitas(
        &mut self,
        app: &AppWindow,
        mappa: Option<PathBuf>,
        ma: &str,
    ) {
        if !matches!(self.szakasz, Szakasz::Nyugalom) {
            return;
        }
        self.ablakot_nyit(app, true, ma, ma);
        self.uj_album_kepei.clear();
        self.szakasz = Szakasz::UjAlbumAblak(mappa);
    }

    /// A most nyitott „Album tulajdonságai” ablak az OK-ra ezeket a képeket veszi fel (#967).
    pub(in super::super) fn uj_album_kepei(&mut self, kepek: Vec<PathBuf>) {
        if matches!(self.szakasz, Szakasz::UjAlbumAblak(_)) {
            self.uj_album_kepei = kepek;
        }
    }

    /// A most nyitott „Album tulajdonságai” ablak dátummezője a képmenü PicasaPy-dátumával (#990).
    pub(in super::super) fn uj_album_datum(&self, app: &AppWindow, datum: &str) {
        if matches!(self.szakasz, Szakasz::UjAlbumAblak(_)) {
            app.global::<UjMappaAllapot>()
                .set_datum(uj_mappa::datum_mezo(datum).into());
        }
    }

    /// A létrejött album tagjai, egyszeri felhasználásra.
    pub(in super::super) fn uj_album_tagjai(&mut self) -> Vec<PathBuf> {
        std::mem::take(&mut self.uj_album_kepei)
    }

    /// A mezők kezdőértékei és az ablak megjelenítése; a módot csak a sikeres nyitás állítja.
    fn ablakot_nyit(&mut self, app: &AppWindow, album: bool, datum: &str, ma: &str) {
        let mezok = app.global::<UjMappaAllapot>();
        mezok.set_album_mod(album);
        mezok.set_meglevo_mappa(false);
        mezok.set_hiba(Default::default());
        mezok.set_nev(NEVTELEN.into());
        mezok.set_datum(uj_mappa::datum_mezo(datum).into());
        mezok.set_zene_be(false);
        mezok.set_zene(Default::default());
        mezok.set_zene_hiba(Default::default());
        // egy korábbi, még nyitott választó eredménye nem ide tartozik
        self.zene.fut = None;
        mezok.set_hely(Default::default());
        mezok.set_leiras(Default::default());
        mezok.set_naptar_nyitva(false);
        mezok.set_ma(ma.into());
        app.global::<AthelyezesAllapot>()
            .set_lap(AthelyezesLap::UjMappa);
    }

    /// A `Tallózás…`: csak bejelölt zenénél, egyszerre egy választóval, külön szálon.
    pub(in super::super) fn zene_tallozas(&mut self, app: &AppWindow) {
        let mezok = app.global::<UjMappaAllapot>();
        let nyitva = matches!(
            self.szakasz,
            Szakasz::UjMappa(_) | Szakasz::UjAlbumAblak(_) | Szakasz::Tulajdonsag(_)
        );
        if !nyitva || !mezok.get_zene_be() || self.zene.fut.is_some() {
            return;
        }
        mezok.set_zene_hiba(Default::default());
        let valaszto = Arc::clone(&self.zene.valaszto);
        let (ki, be) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = ki.send(valaszto(&fajlvalaszto::zene_szuro()));
        });
        self.zene.fut = Some(be);
    }

    /// Az időzítőütemben: a választott útvonal a mezőbe kerül, Mégse után a mező marad.
    pub(super) fn zene_utem(&mut self, app: &AppWindow) {
        let Some(be) = &self.zene.fut else { return };
        let eredmeny = match be.try_recv() {
            Ok(eredmeny) => eredmeny,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("a választó megszakadt".to_owned()),
        };
        self.zene.fut = None;
        let mezok = app.global::<UjMappaAllapot>();
        match eredmeny {
            Ok(Some(ut)) => mezok.set_zene(ut.to_string_lossy().as_ref().into()),
            Ok(None) => {}
            Err(hiba) => {
                crate::naplo(&format!("zene tallozas: {hiba}"));
                mezok.set_zene_hiba(format!("A fájlválasztó nem indult el: {hiba}").into());
            }
        }
    }

    /// OK vagy Enter: a mappa az első kép mappájában jön létre, a képek oda kerülnek.
    pub(super) fn uj_mappa_valasz(&mut self, app: &AppWindow, utak: Vec<PathBuf>, kod: i32) {
        bezar(app);
        self.zene.fut = None;
        if kod == 0 {
            return;
        }
        let mezok = app.global::<UjMappaAllapot>();
        let nev = mezok.get_nev().to_string();
        let Some(datum) = uj_mappa::datum_iso(&mezok.get_datum()) else {
            return;
        };
        let tulajdonsagok = MappaTulajdonsagok {
            datum,
            zene_be: mezok.get_zene_be(),
            zene: mezok.get_zene().into(),
            hely: mezok.get_hely().into(),
            leiras: mezok.get_leiras().into(),
        };
        let (ki, be) = mpsc::channel();
        std::thread::spawn(move || {
            let eredmeny = utak
                .first()
                .and_then(|ut| ut.parent())
                .ok_or_else(|| "a kép mappája ismeretlen".to_owned())
                .and_then(|szulo| uj_mappa::letrehoz(szulo, &nev, &tulajdonsagok))
                .and_then(|cel| {
                    athelyezes::bemenet_beolvas(utak, &cel)
                        .map_err(|hiba| format!("{}: {hiba}", cel.display()))
                });
            let _ = ki.send(eredmeny);
        });
        self.szakasz = Szakasz::UjMappaElokeszites(be);
    }

    /// OK vagy Enter az „Album tulajdonságai” ablakon: az üres album a profil-indexbe kerül.
    /// Célmappa vagy index nélkül a PicasaPy hibája jelenik meg, és a nézet marad.
    pub(super) fn uj_album_valasz(
        &mut self,
        app: &AppWindow,
        mappa: Option<PathBuf>,
        kod: i32,
        gyorstar: Option<&Path>,
    ) {
        bezar(app);
        self.zene.fut = None;
        if kod == 0 {
            return;
        }
        let mezok = app.global::<UjMappaAllapot>();
        let Some(datum) = uj_mappa::datum_iso(&mezok.get_datum()) else {
            return;
        };
        let album = AlbumMezok {
            nev: mezok.get_nev().into(),
            datum,
            zene_be: mezok.get_zene_be(),
            zene: mezok.get_zene().into(),
            hely: mezok.get_hely().into(),
            leiras: mezok.get_leiras().into(),
        };
        if !self.uj_album_kepei.is_empty() {
            let kepek = self.uj_album_kepei.clone();
            self.szakasz = Szakasz::UjAlbum(kepes_albumot_ir(kepek, album));
            return;
        }
        let (Some(mappa), Some(gyorstar)) = (mappa, gyorstar) else {
            app.global::<HibasavAllapot>()
                .set_szoveg(ALBUM_MAPPA_HIBA.into());
            return;
        };
        // A PicasaPy a tag nélküli albumot a profil-indexbe menti (#602).
        let nev = album_mezo(&album.nev);
        let index_ut = gyorstar.join(crate::munkasok::INDEX_FAJL);
        let (ki, be) = mpsc::channel();
        std::thread::spawn(move || {
            let _ =
                ki.send(albumot_ir(&index_ut, &mappa, &album).map(|azonosito| (azonosito, nev)));
        });
        self.szakasz = Szakasz::UjAlbum(be);
    }
}

/// Új album a kijelölt képekkel (PicasaPy `createAlbumWithProperties`, #967): a definíció és a
/// tagság a képek mappáinak `.picasa.ini` fájljaiba kerül, háttérszálon.
fn kepes_albumot_ir(
    kepek: Vec<PathBuf>,
    album: AlbumMezok,
) -> Receiver<Result<(String, Option<String>), String>> {
    let (ki, be) = mpsc::channel();
    std::thread::spawn(move || {
        let nev = album_mezo(&album.nev);
        let token = album_token();
        let def = AlbumDef {
            nev: nev.clone().unwrap_or_default(),
            datum: album.datum,
            hely: album_mezo(&album.hely).unwrap_or_default(),
            leiras: album_mezo(&album.leiras).unwrap_or_default(),
            zene: Some((album.zene_be, album.zene)),
        };
        let eredmeny = tagokat_ir(&kepek, &token, &Definicio::Uj(def));
        let _ = ki.send(eredmeny.map(|()| (token, nev)));
    });
    be
}

struct AlbumMezok {
    nev: String,
    datum: String,
    zene_be: bool,
    zene: String,
    hely: String,
    leiras: String,
}

fn album_token() -> String {
    let mut bajtok = [0_u8; 16];
    let olvasott = std::fs::File::open("/dev/urandom")
        .and_then(|mut fajl| std::io::Read::read_exact(&mut fajl, &mut bajtok))
        .is_ok();
    if !olvasott {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |ido| ido.as_nanos());
        let kevert = nanos ^ u128::from(std::process::id()) << 64;
        bajtok = kevert.to_be_bytes();
    }
    bajtok.iter().map(|b| format!("{b:02x}")).collect()
}

fn album_mezo(ertek: &str) -> Option<String> {
    let egy_soros = ertek.replace(['\r', '\n'], " ");
    let vagott = egy_soros.trim();
    (!vagott.is_empty()).then(|| vagott.to_owned())
}

/// A PicasaPy módjára az üres album mezőit a profil-indexbe menti.
fn albumot_ir(index_ut: &Path, mappa: &Path, album: &AlbumMezok) -> Result<String, String> {
    let token = album_token();
    let adat = pr_index::IndexUresAlbum {
        token: token.clone(),
        mappa: mappa.to_path_buf(),
        nev: album_mezo(&album.nev),
        datum: album.datum.clone(),
        hely: album.hely.clone(),
        leiras: album.leiras.clone(),
        zene_be: album.zene_be,
        zene: album.zene.clone(),
    };
    let _sor = crate::index_sor::sorra_var(index_ut);
    let mut index = pr_index::Index::megnyit(index_ut)
        .map_err(|hiba| format!("Az albumot nem sikerült menteni: {hiba}"))?;
    let indexelt = index
        .ures_albumot_ment(&adat)
        .map_err(|hiba| format!("Az albumot nem sikerült menteni: {hiba}"))?;
    if !indexelt {
        return Err(ALBUM_MAPPA_HIBA.to_owned());
    }
    Ok(token)
}

#[cfg(test)]
mod tesztek {
    use super::super::super::racs_tesztek::Proba;
    use super::*;
    use slint::platform::{PointerEventButton, WindowEvent};
    use slint::{LogicalPosition, SharedString};

    struct IdeiglenesMappa(PathBuf);

    impl std::ops::Deref for IdeiglenesMappa {
        type Target = Path;

        fn deref(&self) -> &Self::Target {
            &self.0
        }
    }

    impl Drop for IdeiglenesMappa {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn ideiglenes_mappa(nev: &str) -> Result<IdeiglenesMappa, String> {
        let ut = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or("nem található a munkafa gyökere")?
            .join(".tmp")
            .join(format!("pr-602-{nev}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&ut);
        std::fs::create_dir_all(&ut).map_err(|h| h.to_string())?;
        std::fs::write(
            ut.join(".picasa.ini"),
            "[.album:regi]\r\nname=Regi album\r\ntoken=regi\r\n[b.jpg]\r\nstar=yes\r\n",
        )
        .map_err(|h| h.to_string())?;
        Ok(IdeiglenesMappa(ut))
    }

    fn rajzol(proba: &Proba) -> Vec<slint::Rgb8Pixel> {
        proba.ablak.request_redraw();
        let magassag = proba.ablak.size().height as usize;
        let mut puffer = vec![slint::Rgb8Pixel::default(); 1000 * magassag];
        proba.ablak.draw_if_needed(|rajzolo| {
            rajzolo.render(&mut puffer, 1000);
        });
        puffer
    }

    fn parbeszed_elmozdulas(magassag: u32) -> f32 {
        ((magassag as f32 - 315.0) / 2.0).round() - 183.0
    }

    fn kattint(proba: &mut Proba, x: f32, y: f32) {
        rajzol(proba);
        let position = LogicalPosition::new(x, y);
        let button = PointerEventButton::Left;
        proba
            .app
            .window()
            .dispatch_event(WindowEvent::PointerMoved { position });
        proba
            .app
            .window()
            .dispatch_event(WindowEvent::PointerPressed { position, button });
        proba
            .app
            .window()
            .dispatch_event(WindowEvent::PointerReleased { position, button });
        proba.kezelo.utem(&proba.app);
        rajzol(proba);
    }

    fn gepel(proba: &mut Proba, szoveg: &str) {
        for betu in szoveg.chars() {
            let text: SharedString = betu.to_string().into();
            proba
                .app
                .window()
                .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
            proba
                .app
                .window()
                .dispatch_event(WindowEvent::KeyReleased { text });
        }
        proba.kezelo.utem(&proba.app);
    }

    #[path = "athelyezes_felulet_uj_mappa_602_tesztek.rs"]
    mod album_602;
}
