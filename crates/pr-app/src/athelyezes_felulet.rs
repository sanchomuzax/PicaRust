//! Az áthelyezés felülete (#548): a húzás célsora, a PicasaPy párbeszédei és a háttérszál.
//!
//! A felület szála itt sem nyúl a lemezhez: a bemenet beolvasása és a mozgatás is külön szálon
//! fut. A rácsot és a képszámokat a mappafigyelő frissíti.
use super::racs_felulet::FeluletiEsemeny;
use crate::athelyezes;
use crate::fajlmuveletek::{
    osszegzes, FajlmuveletBemenet, FajlmuveletFolyamat, InditasMod, KotegEredmeny, MuveletFajta,
    ParbeszedAllapot, UtSzabaly, UtkozesHazirend, VegrehajtasiTerv,
};
use crate::rendszer_vagolap::{Fajlok, RendszerAllapot};
use crate::{AppWindow, AthelyezesAllapot, AthelyezesLap, HibasavAllapot, UjMappaAllapot};
use slint::{ComponentHandle, SharedString};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread::JoinHandle;
use std::time::Instant;
#[path = "exportalas_felulet.rs"]
mod export_felulet;
#[path = "exportalas_beallitas.rs"]
pub(crate) mod exportalas_beallitas;
#[path = "exportalt_mappak.rs"]
mod exportalt_mappak;
#[path = "hatterkep_felulet.rs"]
pub(super) mod hatterkep_felulet;
use export_felulet::{ExportInditas, ExportUzenet};
#[path = "athelyezes_felulet_cel.rs"]
mod cel_sor;
#[path = "athelyezes_felulet_ejtes.rs"]
mod ejtes;
#[path = "athelyezes_felulet_feliratok.rs"]
mod feliratok;
#[path = "athelyezes_felulet_figyelt.rs"]
mod figyelt_atvetel;
#[path = "athelyezes_felulet_mappa.rs"]
pub(crate) mod mappa_felulet;
#[path = "athelyezes_felulet_sor.rs"]
mod sor;
#[path = "athelyezes_felulet_tulajdonsag.rs"]
mod tulajdonsag_ablak;
#[path = "athelyezes_felulet_uj_mappa.rs"]
mod uj_mappa_ablak;
use uj_mappa_ablak::bezar;
pub(crate) use uj_mappa_ablak::felosztas_kerve;
#[path = "athelyezes_vagolap.rs"]
mod vagolap;
pub(crate) use cel_sor::{album_a_pontban, cel_a_pontban, uj_album_a_pontban};
#[cfg(test)]
use cel_sor::{sor_a_pontban, Hasab};
use exportalas_beallitas::ExportBeallitasok;
use feliratok::{halad_feliratok, megszakadt, szamlalo};
/// A húzás és a párbeszédek visszahívásai; a döntés az eseménysorban születik, hogy a húzás
/// előtti kattintás biztosan megelőzze.
pub(super) fn bekot(app: &AppWindow, felulet_ki: &Sender<FeluletiEsemeny>) {
    let allapot = app.global::<AthelyezesAllapot>();
    ejtes::bekot(app, felulet_ki);
    let ki = felulet_ki.clone();
    allapot.on_uj_mappa_kert(move |album| {
        let _ = ki.send(FeluletiEsemeny::AthelyezesUjMappaba(album));
    });
    let ki = felulet_ki.clone();
    allapot.on_atnevezes_kert(move || {
        let _ = ki.send(FeluletiEsemeny::AtnevezesKerelem);
    });
    let ki = felulet_ki.clone();
    allapot.on_mappa_athelyezes_kert(move |ut| {
        let _ = ki.send(FeluletiEsemeny::MappaAthelyezesKerelem(ut.as_str().into()));
    });
    let ki = felulet_ki.clone();
    allapot.on_export_kert(move || {
        let _ = ki.send(FeluletiEsemeny::ExportalasKerelem);
    });
    hatterkep_felulet::bekot(app, felulet_ki);
    let ki = felulet_ki.clone();
    app.global::<crate::felulet_generalt::HatterkepAllapot>()
        .on_kerve(move || {
            let _ = ki.send(FeluletiEsemeny::HatterkepKerelem);
        });
    let ki = felulet_ki.clone();
    allapot.on_export_valasz(move |kod| {
        let _ = ki.send(FeluletiEsemeny::ExportalasValasz(kod));
    });
    allapot.on_export_nev_szures(|nev, szam| exportalas_beallitas::szures(&nev, szam).into());
    let gyenge = app.as_weak();
    allapot.on_atnevezes_szures(move |uj, regi| {
        let szurt = atnevezes::szures(&uj, &regi);
        let _ = gyenge
            .upgrade()
            .map(|a| atnevezes::allapot_frissit(&a, &szurt));
        szurt.into()
    });
    uj_mappa_ablak::bekot(app, felulet_ki);
    let ki = felulet_ki.clone();
    allapot.on_valasz(move |kod| {
        let _ = ki.send(FeluletiEsemeny::AthelyezesValasz(kod));
    });
    let ki = felulet_ki.clone();
    allapot.on_fajlmuvelet_kert(move |kod| {
        let _ = ki.send(FeluletiEsemeny::FajlmuveletKerelem(kod));
    });
    let ki = felulet_ki.clone();
    allapot.on_rendszer_vagolap_kerve(move || {
        let _ = ki.send(FeluletiEsemeny::RendszerVagolapKeres);
    });
}
/// A végrehajtó szál üzenetei.
enum Jelentes {
    Halad(usize, usize, f64),
    Kesz(KotegEredmeny),
}
#[derive(Default)]
enum Szakasz {
    #[default]
    Nyugalom,
    /// A háttérszál olvassa a mappákat.
    Elokeszites(
        Receiver<Result<Option<FajlmuveletBemenet>, String>>,
        InditasMod,
    ),
    /// Megerősítés vagy névütközés.
    Kerdes(Box<FajlmuveletFolyamat>),
    /// Az „Áthelyezés új mappába” ablak a kijelölt képekkel.
    UjMappa(Vec<PathBuf>),
    Felosztas(Vec<PathBuf>), // Mappa felosztása itt (#1000)
    /// Az „Album tulajdonságai” ablak (#602) azzal a mappával, amelyhez az üres album tartozik.
    UjAlbumAblak(Option<PathBuf>),
    Atnevezes(Vec<atnevezes::Atnevezendo>),
    /// Az Exportálás mappába párbeszéd a kijelölt képekkel (#738).
    Exportalas(Vec<PathBuf>),
    ExportalasBetoltes(Vec<PathBuf>, Receiver<ExportBeallitasok>),
    /// A célmappa vizsgálata az elfogadás után (#738).
    ExportalasEllenorzes(Box<ExportInditas>, Receiver<Result<bool, String>>),
    /// A meglévő célmappa felülírás kérdése (#738).
    ExportalasKerdes(Box<ExportInditas>),
    /// A háttérszál exportál, a haladása és az eredménye itt érkezik.
    ExportalasVegrehajtas(Receiver<ExportUzenet>),
    AtnevezesVegrehajtas(Receiver<atnevezes::VegrehajtasEredmeny>),
    /// A háttérszál létrehozza a mappát, és beolvassa a bemenetet.
    UjMappaElokeszites(Receiver<Result<FajlmuveletBemenet, String>>),
    /// A külön szál az új üres albumot írja a profil-indexbe (#602).
    UjAlbum(Receiver<Result<(String, Option<String>), String>>),
    Vegrehajtas {
        jelentesek: Receiver<Jelentes>,
        cel: PathBuf,
        muvelet: MuveletFajta,
        /// A köteg a fájl-vágólapról indult; hibátlan lefutás után az kiürül.
        vagolaprol: bool,
    },
    /// Összegzés vagy hiba, az OK-ra vár.
    Lezaras,
    /// A rendszer vágólapjának olvasása a beillesztés előtt, a célponttal (#988).
    VagolapOlvasas(Receiver<Option<Fajlok>>, vagolap::BeillesztesCel),
    /// Egy mappa áthelyezése (#937); az üzenetei a `mappa_uzenetek` csatornán jönnek.
    MappaAthelyezes,
    /// A Mappa tulajdonságai ablak (#968) a nyitástól a mentés végéig.
    Tulajdonsag(Box<tulajdonsag_ablak::Lepes>),
}
/// Az áthelyezés folyamata; egyszerre egy kérés fut.
#[derive(Default)]
pub(super) struct AthelyezesKezelo {
    szakasz: Szakasz,
    szal: Option<JoinHandle<()>>,
    /// Az új mappa ablakának zeneválasztója (#562).
    zene: uj_mappa_ablak::ZeneValasztas,
    /// A tálca „Új album” pontjából nyitott ablak képei (#967); üres albumnál üres.
    uj_album_kepei: Vec<PathBuf>,
    felosztas_fut: bool, // a kész felosztás után az új mappa nyílik meg (#1000)
    felosztas_cel: Option<(PathBuf, Instant)>,
    /// A hibával megállt új album képei: a mappáikat újra kell olvasni.
    pub(super) felbemaradt_album: Vec<PathBuf>,
    /// Az átnevezés dátum- és képméret-jelölője, a tárolt állásukkal (#599).
    jelolok: (bool, bool),
    jelolo_mentett: Option<(bool, bool)>,
    jelolo_betoltes: Option<Receiver<(bool, bool)>>,
    /// Átnevezés után visszaállítandó kijelölés célútjai, határidővel.
    kijeloles_celok: Vec<PathBuf>,
    kijeloles_hatarido: Option<Instant>,
    /// Az átnevezés során ténylegesen megváltozott (régi, új) útvonalpárok.
    atnevezes_parok: Vec<(PathBuf, PathBuf)>,
    /// Ugyanezek a feliratkövetőnek, egyszeri átadásra (#922).
    atadando_parok: Vec<(PathBuf, PathBuf)>,
    /// A modellcsere pillanatában kiolvasott kijelölés, kurzor és horgony.
    modellcsere_pillanatkep: Option<atnevezes::KijelolesPillanatkep>,
    atnevezendo_eredeti_utak: Vec<PathBuf>,
    nezo_atnevezes: bool,
    /// Az átnevezés után, a rács frissülése előtt bezárt vagy ellapozott néző.
    nezo_elhagyva: bool,
    export_beallitas: Option<ExportBeallitasok>,
    export_gyorstar: Option<PathBuf>,
    export_iro: Option<std::rc::Rc<crate::beallitas_tar::BeallitasIro>>,
    /// A cél meghajtójának szabad helye; a próbák cserélik, üresen a valódi (#738).
    export_szabad_hely: Option<fn(&Path) -> Option<u64>>,
    /// A Tallózás mappaválasztója; a próbák cserélik (#738).
    export_mappa_valaszto: Option<crate::picasa_atvetel_felulet::MappaValaszto>,
    export_tallozas_fut: Option<Receiver<Result<Option<PathBuf>, String>>>,
    /// A célmappa megnyitója: a program indításakor a valódi, a próbákban hamis (#738).
    export_mappa_nyito: Option<std::sync::Arc<dyn crate::lemezen_megkeres::Indito>>,
    pub(super) rendszer_vagolap: RendszerAllapot,
    /// A megnyitás hibája a háttérszálról.
    export_nyitas_hiba: Option<Receiver<String>>,
    /// Az oldalsáv „Exportált képek” sorai (#738).
    exportalt: exportalt_mappak::ExportaltMappak,
    pub(super) hatterkep_cel: Option<PathBuf>, // megerősítésre váró kép (#930)
    pub(super) hatterkep_fut: Option<hatterkep_felulet::HatterFutas>,
    pub(super) hatterkep_szal: Option<JoinHandle<()>>,
    pub(super) hatterkep_kepek: Option<PathBuf>, // a próbák cserélik, üresen a valódi
    pub(super) hatterkep_beallito: Option<fn(&Path) -> Option<&'static str>>,
    /// A mappaáthelyezés (#937) célválasztója; a próbák cserélik.
    mappa_valaszto: Option<crate::picasa_atvetel_felulet::MappaValaszto>,
    mappa_uzenetek: Option<Receiver<mappa_felulet::Uzenet>>,
    varakozo: std::collections::VecDeque<FeluletiEsemeny>,
    varakozo_fut: bool,
    varakozo_latott: bool,
    varakozo_torles_fut: bool,
    varakozo_torles_var: bool,
    pub(super) varakozo_iras_fut: bool,
    varakozo_mappa_torles: Option<PathBuf>,
    futo_mappa_torlesek: Vec<PathBuf>,
    varakozo_racs: Option<(Vec<PathBuf>, Instant)>,
    mappa_mozgat: std::sync::Arc<std::sync::atomic::AtomicBool>, // túl van a célválasztón
    /// Az áthelyezés ellen védett mappák lekérdezése.
    vedett_betoltes: Option<Receiver<crate::athelyezes::mappa::vedett::Vedett>>,
    pub(super) irok: crate::mappa_muveletek::IroSzalak, // a kilépés megvárja (#942)
    pub(super) f5: crate::mappa_f5::F5Sor,              // egy futó, egy várakozó (#1001)
    album_beillesztes_keres: Option<(String, Vec<PathBuf>)>,
    #[cfg(test)]
    pub(super) masolas_teszt_muveletek: Option<athelyezes::Muveletek>,
}
impl Drop for AthelyezesKezelo {
    /// Kilépéskor a folyamatban lévő áthelyezés és háttérkép befejeződik, nem szakad félbe.
    fn drop(&mut self) {
        if let Some(szal) = self.hatterkep_szal.take() {
            let _ = szal.join();
        }
        // a csatorna eldobása engedi tovább a nyugtára váró áthelyezést
        if self.mappa_uzenetek.take().is_some()
            && !self.mappa_mozgat.load(std::sync::atomic::Ordering::SeqCst)
        {
            // a nyitott célválasztóra a kilépés nem vár: a szál a csatorna nélkül nem mozgat
            return;
        }
        // a tulajdonságok átnevezése (#968) a nyugtájára vár: az eldobott üzenet engedi tovább
        self.szakasz = Szakasz::default();
        if let Some(szal) = self.szal.take() {
            let _ = szal.join();
        }
    }
}
impl AthelyezesKezelo {
    /// A program kezelője: a célmappát a rendszer fájlkezelője nyitja meg.
    pub(super) fn valodi() -> Self {
        // a `Drop` miatt a struktúra-kiterjesztés (`..default()`) nem használható
        let mut kezelo = Self::default();
        kezelo.export_mappa_nyito = Some(std::sync::Arc::new(
            crate::lemezen_megkeres_felulet::ValodiIndito,
        ));
        kezelo.vedettek_betoltese();
        kezelo
    }
    /// Új kérés a húzásból; a saját mappájára ejtett képekkel nincs teendő.
    pub(super) fn kerelem(&mut self, utak: Vec<PathBuf>, cel: PathBuf) {
        if !matches!(self.szakasz, Szakasz::Nyugalom) || utak.is_empty() {
            return;
        }
        self.elokeszit(utak, cel, InditasMod::MappabaAthelyezes, true);
    }
    /// A külön szálak eredménye itt érkezik meg. Az új album azonosítóját
    /// és nevét visszaadja, hogy a hívó megnyissa (#602). Ha az írás nem
    /// sikerül, hiba jelenik meg, és a nézet marad.
    pub(super) fn utem(&mut self, app: &AppWindow) -> Option<(String, Option<String>)> {
        self.zene_utem(app);
        self.export_tallozas_utem(app);
        self.hatterkep_utem(app);
        self.export_nyitas_utem(app);
        self.rendszer_vagolap.kozzetesz(app);
        if let Some(eredmeny) = self.rendszer_vagolap.menu_olvasast_felvesz() {
            vagolap::menu_vagolap_alkalmaz(app, eredmeny);
            crate::menusor_felulet::frissits(app);
        }
        let mut uj_album = None;
        if let Some(be) = self.jelolo_betoltes.take() {
            match be.try_recv() {
                Ok(jelolok) => {
                    self.jelolok = jelolok;
                    self.jelolo_mentett = Some(jelolok);
                    atnevezes::jelolok_frissit(app, jelolok);
                }
                Err(TryRecvError::Empty) => self.jelolo_betoltes = Some(be),
                Err(TryRecvError::Disconnected) => self.jelolo_mentett = Some(self.jelolok),
            }
        }
        match std::mem::take(&mut self.szakasz) {
            Szakasz::Elokeszites(be, inditas) => match be.try_recv() {
                Ok(Ok(Some(bemenet))) => {
                    let folyamat = FajlmuveletFolyamat::indit(inditas, bemenet);
                    self.kovetkezo_lepes(app, Box::new(folyamat));
                }
                Ok(Ok(None)) => {}
                Ok(Err(hiba)) => self.hiba(app, hiba),
                Err(TryRecvError::Empty) => self.szakasz = Szakasz::Elokeszites(be, inditas),
                Err(TryRecvError::Disconnected) => {
                    self.hiba(app, "a mappák beolvasása megszakadt".to_owned());
                }
            },
            Szakasz::UjMappaElokeszites(be) => match be.try_recv() {
                Ok(Ok(bemenet)) => {
                    let mut folyamat =
                        FajlmuveletFolyamat::indit(InditasMod::MappabaAthelyezes, bemenet);
                    // a PicasaPy itt nem kérdez, névütközésnél átnevez
                    folyamat.megerosites_valasz(true);
                    folyamat.utkozes_valasz(Some(UtkozesHazirend::Atnevezes));
                    self.kovetkezo_lepes(app, Box::new(folyamat));
                }
                Ok(Err(hiba)) => self.hiba(app, hiba),
                Err(TryRecvError::Empty) => self.szakasz = Szakasz::UjMappaElokeszites(be),
                Err(TryRecvError::Disconnected) => {
                    self.hiba(app, "az új mappa előkészítése megszakadt".to_owned());
                }
            },
            Szakasz::UjAlbum(be) => match be.try_recv() {
                Ok(Ok(kesz)) => uj_album = Some(kesz),
                Ok(Err(hiba)) => {
                    crate::naplo(&format!("uj album: {hiba}"));
                    // a hiba előtt kiírt mappák tagsága már a lemezen van
                    self.felbemaradt_album = std::mem::take(&mut self.uj_album_kepei);
                    app.global::<HibasavAllapot>().set_szoveg(hiba.into());
                }
                Err(TryRecvError::Empty) => self.szakasz = Szakasz::UjAlbum(be),
                Err(TryRecvError::Disconnected) => {
                    app.global::<HibasavAllapot>()
                        .set_szoveg("Az albumot nem sikerült menteni.".into());
                }
            },
            szakasz @ Szakasz::Vegrehajtas { .. } => self.haladas(app, szakasz),
            Szakasz::VagolapOlvasas(be, cel) => self.vagolap_olvasas_utem(app, be, cel),
            Szakasz::AtnevezesVegrehajtas(be) => match be.try_recv() {
                Ok(eredmeny) => {
                    if eredmeny.celok.is_empty() {
                        self.atnevezendo_eredeti_utak.clear();
                        self.atnevezes_parok.clear();
                        self.modellcsere_pillanatkep = None;
                        self.nezo_atnevezes = false;
                        self.nezo_elhagyva = false;
                    }
                    for (regi, uj) in &eredmeny.parok {
                        self.varakozokat_atir(regi, uj);
                    }
                    self.kijeloles_celok = eredmeny.celok;
                    self.atadando_parok.clone_from(&eredmeny.parok);
                    self.atnevezes_parok = eredmeny.parok;
                    self.kijeloles_hatarido =
                        Some(Instant::now() + std::time::Duration::from_secs(10));
                    bezar(app);
                    if let Some(hiba) = eredmeny.hiba {
                        app.global::<HibasavAllapot>().set_szoveg(hiba.into());
                    }
                }
                Err(TryRecvError::Empty) => self.szakasz = Szakasz::AtnevezesVegrehajtas(be),
                Err(TryRecvError::Disconnected) => {
                    self.hiba(app, "az átnevezés váratlanul megszakadt".to_owned())
                }
            },
            Szakasz::ExportalasBetoltes(utak, be) => match be.try_recv() {
                Ok(beallitas) => self.export_parbeszed_nyit(app, utak, beallitas),
                Err(TryRecvError::Empty) => self.szakasz = Szakasz::ExportalasBetoltes(utak, be),
                Err(TryRecvError::Disconnected) => {
                    self.export_parbeszed_nyit(app, utak, ExportBeallitasok::default())
                }
            },
            Szakasz::ExportalasEllenorzes(inditas, be) => {
                self.export_ellenorzes_utem(app, inditas, be)
            }
            Szakasz::ExportalasVegrehajtas(be) => self.export_haladas_utem(app, be),
            egyeb => self.szakasz = egyeb,
        }
        uj_album
    }
    /// Válasz a látszó párbeszédre.
    pub(super) fn valasz(&mut self, app: &AppWindow, kod: i32, gyorstar: Option<&Path>) {
        // hibás dátummal a tulajdonságok ablaka nyitva marad, a beírt mezők nem vesznek el
        if kod != 0
            && matches!(
                self.szakasz,
                Szakasz::UjMappa(_) | Szakasz::Felosztas(_) | Szakasz::UjAlbumAblak(_)
            )
            && athelyezes::uj_mappa::datum_iso(&app.global::<UjMappaAllapot>().get_datum())
                .is_none()
        {
            return;
        }
        match std::mem::take(&mut self.szakasz) {
            Szakasz::Kerdes(mut folyamat) => {
                if matches!(folyamat.allapot(), ParbeszedAllapot::Megerosites(_)) {
                    folyamat.megerosites_valasz(kod == 1 || kod == 3);
                } else {
                    match kod {
                        0 => folyamat.utkozes_valasz(None),
                        1 => folyamat.utkozes_valasz(Some(UtkozesHazirend::Atnevezes)),
                        2 => folyamat.utkozes_valasz(Some(UtkozesHazirend::Kihagyas)),
                        // ütközésnél az Enter nem dönt a felhasználó helyett
                        _ => folyamat.allapot(),
                    };
                }
                self.kovetkezo_lepes(app, folyamat);
            }
            Szakasz::UjMappa(utak) => self.uj_mappa_valasz(app, utak, kod),
            Szakasz::Felosztas(utak) => self.felosztas_valasz(app, utak, kod),
            Szakasz::UjAlbumAblak(mappa) => self.uj_album_valasz(app, mappa, kod, gyorstar),
            Szakasz::Atnevezes(utak) => atnevezes::valasz(self, app, utak, kod),
            Szakasz::ExportalasKerdes(inditas) => self.export_kerdes_valasz(app, *inditas, kod),
            Szakasz::Lezaras => bezar(app),
            egyeb => self.szakasz = egyeb,
        }
    }
    /// A modell állapotához tartozó párbeszéd, vagy a végrehajtás indítása.
    fn kovetkezo_lepes(&mut self, app: &AppWindow, folyamat: Box<FajlmuveletFolyamat>) {
        let felulet = app.global::<AthelyezesAllapot>();
        match folyamat.allapot() {
            ParbeszedAllapot::Megerosites(p) => {
                felulet.set_torles_jelolo(false);
                felulet.set_cim(p.cim_magyar.into());
                felulet.set_szoveg(SharedString::from(p.uzenet_magyar.as_str()));
                felulet.set_gomb(p.elfogado_magyar.into());
                felulet.set_lap(AthelyezesLap::Megerosites);
                self.szakasz = Szakasz::Kerdes(folyamat);
            }
            ParbeszedAllapot::UtkozesValasztas(p) => {
                felulet.set_cim(p.cim_magyar.into());
                felulet.set_szoveg(p.uzenet_magyar.into());
                felulet.set_torles_jelolo(false);
                felulet.set_lap(AthelyezesLap::Utkozes);
                self.szakasz = Szakasz::Kerdes(folyamat);
            }
            ParbeszedAllapot::VegrehajtasraKesz(terv) => self.indit(app, terv.clone()),
            ParbeszedAllapot::Megszakitva => bezar(app),
        }
    }
    fn indit(&mut self, app: &AppWindow, terv: VegrehajtasiTerv) {
        let felulet = app.global::<AthelyezesAllapot>();
        let osszes = terv.lepesek.len();
        let muvelet = terv.muvelet;
        // a hibánál megálló köteg a vágólapról beillesztett (PicasaPy `_stop_on_failure`)
        let vagolaprol = terv.megall_hibanal && terv.felosztas_kiserok.is_none();
        if vagolaprol {
            app.invoke_kijeloles_torles();
        }
        // PicasaPy: a haladás ablaka az első jelentésre nyílik, itt csak a szövege készül el
        let (cim, cel_szoveg) = halad_feliratok(muvelet, &terv.celmappa);
        felulet.set_cim(cim.into());
        felulet.set_cel_szoveg(cel_szoveg.into());
        felulet.set_szamlalo(szamlalo(muvelet, 0, osszes, 0.0));
        felulet.set_arany(0.0);
        felulet.set_torles_jelolo(false);
        felulet.set_lap(AthelyezesLap::Nincs);
        if let Some(szal) = self.szal.take() {
            let _ = szal.join();
        }
        let cel = terv.celmappa.clone();
        let muveletek = vagolap::futo_muveletek(self);
        let (ki, be) = mpsc::channel();
        self.szal = Some(std::thread::spawn(move || {
            // a méreteket mozgatás előtt kell megmérni (a PicasaPy utána méri, ezért nem ír sebességet)
            let meretek: Vec<u64> = terv
                .lepesek
                .iter()
                .map(|lepes| std::fs::metadata(&lepes.forras).map_or(0, |adat| adat.len()))
                .collect();
            let kezdet = Instant::now();
            let mut bajt = 0_u64;
            let eredmeny = athelyezes::vegrehajt(&terv, &muveletek, &mut |kesz, ossz| {
                bajt += meretek.get(kesz.saturating_sub(1)).copied().unwrap_or(0);
                let eltelt = kezdet.elapsed().as_secs_f64();
                let sebesseg = if eltelt > 0.0 {
                    bajt as f64 / eltelt
                } else {
                    0.0
                };
                let _ = ki.send(Jelentes::Halad(kesz, ossz, sebesseg));
            });
            let _ = ki.send(Jelentes::Kesz(eredmeny));
        }));
        self.szakasz = Szakasz::Vegrehajtas {
            jelentesek: be,
            cel,
            muvelet,
            vagolaprol,
        };
    }
    fn haladas(&mut self, app: &AppWindow, szakasz: Szakasz) {
        let Szakasz::Vegrehajtas {
            jelentesek,
            cel,
            muvelet,
            vagolaprol,
        } = szakasz
        else {
            return;
        };
        let felulet = app.global::<AthelyezesAllapot>();
        loop {
            match jelentesek.try_recv() {
                Ok(Jelentes::Halad(kesz, osszes, sebesseg)) => {
                    felulet.set_szamlalo(szamlalo(muvelet, kesz, osszes, sebesseg));
                    felulet.set_arany(kesz as f32 / osszes.max(1) as f32);
                    // egy fájlnál nincs mit nézni, az utolsónál bezár
                    felulet.set_torles_jelolo(false);
                    felulet.set_lap(if osszes > 1 && kesz < osszes {
                        AthelyezesLap::Halad
                    } else {
                        AthelyezesLap::Nincs
                    });
                }
                Ok(Jelentes::Kesz(eredmeny)) => {
                    if std::mem::take(&mut self.felosztas_fut)
                        && !eredmeny.kesz.is_empty()
                        && eredmeny.hibas.is_empty()
                    {
                        self.felosztas_cel = Some((
                            cel.clone(),
                            Instant::now() + std::time::Duration::from_secs(10),
                        ));
                    }
                    crate::keptalca::felulet::athelyezve(app, &eredmeny.kesz);
                    if muvelet == MuveletFajta::Athelyezes {
                        for (regi, uj) in &eredmeny.kesz {
                            self.varakozokat_atir(regi, uj);
                        }
                        let celok = athelyezes::racs_celok(&eredmeny.kesz);
                        self.varakozo_racs =
                            Some((celok, Instant::now() + std::time::Duration::from_secs(10)));
                    }
                    for (ut, hiba) in &eredmeny.hibas {
                        crate::naplo(&format!(
                            "fajlmuvelet ({muvelet:?}): {} -> {}: {hiba}",
                            ut.display(),
                            cel.display()
                        ));
                    }
                    if vagolaprol {
                        self.urites_sikeres_beillesztes_utan(app, &eredmeny);
                    }
                    let lap = osszegzes(muvelet, &eredmeny, UtSzabaly::futo());
                    match lap {
                        Some(lap) => {
                            felulet.set_cim(lap.cim_magyar.into());
                            felulet.set_szoveg(SharedString::from(lap.uzenet_magyar.as_str()));
                            felulet.set_torles_jelolo(false);
                            felulet.set_lap(AthelyezesLap::Osszegzes);
                            self.szakasz = Szakasz::Lezaras;
                        }
                        None => bezar(app),
                    }
                    return;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.hiba(app, megszakadt(muvelet).to_owned());
                    return;
                }
            }
        }
        self.szakasz = Szakasz::Vegrehajtas {
            jelentesek,
            cel,
            muvelet,
            vagolaprol,
        };
    }
}
impl super::Kezelo {
    /// Az Exportálás párbeszéd nyitása a megőrzött beállításokkal (#738).
    pub(super) fn exportalas_nyitas(&mut self, app: &AppWindow) {
        if !matches!(self.athelyezes.szakasz, Szakasz::Nyugalom) {
            return;
        }
        // nyitott nézőben a látott kép a forrás; rácsban a tálca, ha van benne kép (#967)
        let utak = if app.get_nezo_nyitva() {
            self.allapot.borrow().nezo_celkep_ut().into_iter().collect()
        } else {
            Some(crate::keptalca::felulet::talca_utak())
                .filter(|utak| !utak.is_empty())
                .unwrap_or_else(|| self.allapot.borrow().kijelolt_utak())
        };
        self.exportalas_nyitas_utak(app, utak);
    }
    pub(super) fn exportalas_nyitas_utak(&mut self, app: &AppWindow, utak: Vec<PathBuf>) {
        if !matches!(self.athelyezes.szakasz, Szakasz::Nyugalom) || utak.is_empty() {
            return;
        }
        self.athelyezes.export_gyorstar = self.gyorstar.clone();
        self.athelyezes.export_iro = self.oldalsav_kezelo.borrow().iro.clone();
        if let Some(b) = self.athelyezes.export_beallitas.clone() {
            self.athelyezes.export_parbeszed_nyit(app, utak, b);
        } else if let Some(gyorstar) = self.gyorstar.clone() {
            let (ki, be) = mpsc::channel();
            std::thread::spawn(move || {
                let _ = ki.send(ExportBeallitasok::beolvas(&gyorstar));
            });
            self.athelyezes.szakasz = Szakasz::ExportalasBetoltes(utak, be);
        } else {
            self.athelyezes
                .export_parbeszed_nyit(app, utak, ExportBeallitasok::default());
        }
    }
}
impl AthelyezesKezelo {
    /// A párbeszéd nyitása a megőrzött beállításokkal (#738).
    fn export_parbeszed_nyit(&mut self, app: &AppWindow, utak: Vec<PathBuf>, b: ExportBeallitasok) {
        let f = app.global::<AthelyezesAllapot>();
        let hely = if b.hely.is_empty() {
            std::env::var_os("USERPROFILE")
                .or_else(|| std::env::var_os("HOME"))
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("."))
                .join("Pictures")
                .join("Picasa")
                .join("Exportálások")
                .to_string_lossy()
                .into_owned()
        } else {
            b.hely.clone()
        };
        f.set_export_hely(hely.into());
        f.set_export_meret_index(b.meret_index as i32);
        f.set_export_meret(b.sajat_meret.to_string().into());
        f.set_export_atmeretez(b.atmeretezes);
        f.set_export_minoseg(b.minoseg_fokozat as i32);
        f.set_export_egyeni(b.minoseg as i32);
        f.set_export_film_teljes(b.teljes_film);
        f.set_export_sorszamozas(b.szamok);
        f.set_export_vizjel(b.vizjel);
        f.set_export_vizjel_szoveg(b.vizjel_szoveg.clone().into());
        let nev = utak[0]
            .parent()
            .and_then(|mappa| mappa.file_name())
            .map(|nev| exportalas_beallitas::szures(&nev.to_string_lossy(), false))
            .filter(|nev| !nev.is_empty())
            .unwrap_or_else(|| exportalas_beallitas::ALAP_MAPPANEV.to_owned());
        f.set_export_nev(nev.into());
        f.set_export_van_film(utak.iter().any(|ut| {
            pr_scan::fajltipusok::media_fajta(ut) == Some(pr_scan::fajltipusok::Fajta::Video)
        }));
        self.export_beallitas = Some(b);
        f.set_export_nyitva(true);
        self.szakasz = Szakasz::Exportalas(utak);
    }
}
impl AthelyezesKezelo {
    /// Válasz az export párbeszédére: 0 Mégse, 1 Exportálás, 2 Tallózás.
    pub(super) fn export_valasz(&mut self, app: &AppWindow, kod: i32, gyorstar: Option<&Path>) {
        let Szakasz::Exportalas(utak) = std::mem::take(&mut self.szakasz) else {
            return;
        };
        if kod == 2 {
            self.export_tallozas(app);
            self.szakasz = Szakasz::Exportalas(utak);
            return;
        }
        self.export_tallozas_fut = None; // késve érkező választás nem ír a következő párbeszédbe
        let f = app.global::<AthelyezesAllapot>();
        if kod != 1 {
            // Mégse: semmi nem íródik, de a Tallózással választott hely
            // ugyanabban a futásban megmarad (ExportDialogs.qml onOpened)
            if let Some(b) = &mut self.export_beallitas {
                b.hely = f.get_export_hely().to_string();
            }
            f.set_export_nyitva(false);
            return;
        }
        // üres helynél a gomb tiltott; üres névnél a cél maga a választott hely
        let Some(cel) = exportalas_beallitas::celmappa(
            &PathBuf::from(f.get_export_hely().as_str()),
            &f.get_export_nev(),
        ) else {
            self.szakasz = Szakasz::Exportalas(utak);
            return;
        };
        f.set_export_nyitva(false);
        // elfogadáskor a kilenc beállítás mentődik; a hely csak az induló exporttal (#738)
        // a PicasaPy szerint a 0 és az üres mező 800-ként tárolódik (az export eredeti méretű)
        let meret = f.get_export_meret().trim().parse::<u32>();
        let meret = meret
            .ok()
            .filter(|m| *m > 0)
            .map_or(800, |m| m.min(100_000));
        let tarolt = ExportBeallitasok {
            hely: f.get_export_hely().to_string(),
            meret_index: usize::try_from(f.get_export_meret_index().clamp(0, 6)).unwrap_or(3),
            sajat_meret: meret,
            atmeretezes: f.get_export_atmeretez(),
            minoseg_fokozat: usize::try_from(f.get_export_minoseg().clamp(0, 4)).unwrap_or(0),
            minoseg: u32::try_from(f.get_export_egyeni().clamp(0, 100)).unwrap_or(85),
            teljes_film: f.get_export_film_teljes(),
            szamok: f.get_export_sorszamozas(),
            vizjel: f.get_export_vizjel(),
            vizjel_szoveg: f.get_export_vizjel_szoveg().to_string(),
        };
        tarolt.ment(self.export_iro.as_ref(), self.export_gyorstar.as_deref());
        let hely = tarolt.hely.clone();
        self.export_beallitas = Some(tarolt);
        use crate::exportalas::{Beallitasok, MinosegFokozat};
        let beallitasok = Beallitasok {
            max_meret: f
                .get_export_atmeretez()
                .then(|| f.get_export_meret().trim().parse::<u32>().ok())
                .flatten()
                .filter(|meret| *meret > 0),
            fokozat: match f.get_export_minoseg() {
                1 => MinosegFokozat::Normal,
                2 => MinosegFokozat::Maximalis,
                3 => MinosegFokozat::Minimalis,
                4 => MinosegFokozat::Egyeni(
                    u8::try_from(f.get_export_egyeni().clamp(0, 100)).unwrap_or(85),
                ),
                _ => MinosegFokozat::Automatikus,
            },
            sorszamozas: f.get_export_sorszamozas(),
            vizjel: (f.get_export_vizjel() && !f.get_export_vizjel_szoveg().is_empty())
                .then(|| f.get_export_vizjel_szoveg().to_string()),
            film_teljes: f.get_export_film_teljes(),
        };
        // a meglévő célmappára kérdés jön, az export csak utána indul (#738)
        let urithet = cel != Path::new(&hely);
        self.export_ellenorzes(ExportInditas {
            utak,
            cel,
            hely,
            urithet,
            beallitasok,
            gyorstar: gyorstar.map(Path::to_path_buf),
        });
    }
}
#[path = "atnevezes_felulet.rs"]
mod atnevezes;
#[cfg(test)]
#[path = "athelyezes_felulet_tesztek.rs"]
mod tesztek;
#[cfg(test)]
mod export_tesztek {
    use crate::felulet::racs_tesztek::Proba;
    use crate::{AthelyezesAllapot, AthelyezesLap};
    use slint::platform::{Key, WindowEvent};
    use slint::ComponentHandle;
    fn f(p: &Proba) -> AthelyezesAllapot<'_> {
        p.app.global()
    }
    #[test]
    fn a_menu_es_a_talca_megnyitja_az_export_parbeszedet_es_exportal() -> Result<(), String> {
        let mut p = Proba::uj(680)?;
        // valódi forráskép lemezen, hogy az export eredménye is mérhető legyen
        let gyoker = std::env::temp_dir().join(format!("pr-export-738-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&gyoker);
        let forras = gyoker.join("album").join("0.jpg");
        std::fs::create_dir_all(gyoker.join("album")).map_err(|h| h.to_string())?;
        image::RgbImage::from_pixel(64, 48, image::Rgb([200, 30, 30]))
            .save(&forras)
            .map_err(|h| h.to_string())?;
        p.kezelo.allapot.borrow_mut().fotok[0].ut = forras;
        p.kep_kattintas(0, &[])?;
        p.kezelo.utem(&p.app);
        assert!(f(&p).get_export_engedelyezett());
        p.menupont_kattintas("menuFile", "menuFileExport")?;
        p.kezelo.utem(&p.app);
        assert!(f(&p).get_export_nyitva());
        assert_eq!(f(&p).get_export_nev(), "album");
        // a rendszer saját elválasztóival, Windowson se keveredjen a kétféle perjel
        let vege: std::path::PathBuf = ["Pictures", "Picasa", "Exportálások"].iter().collect();
        assert!(f(&p).get_export_hely().ends_with(&*vege.to_string_lossy()));
        assert!(!f(&p).get_export_van_film());
        p.app.window().dispatch_event(WindowEvent::KeyPressed {
            text: Key::Escape.into(),
        });
        p.kezelo.utem(&p.app);
        assert!(!f(&p).get_export_nyitva());
        p.kattint(642.0, 653.0, &[]);
        p.kezelo.utem(&p.app);
        assert!(f(&p).get_export_nyitva(), "a tálca gombja nem nyitotta meg");
        f(&p).set_export_hely(gyoker.to_string_lossy().into_owned().into());
        f(&p).set_export_nev("cel".into());
        p.kattint(666.0, 532.0, &[]);
        for _ in 0..200 {
            p.kezelo.utem(&p.app);
            if f(&p).get_lap() == AthelyezesLap::Osszegzes {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(f(&p).get_lap(), AthelyezesLap::Osszegzes);
        assert!(f(&p).get_szoveg().contains("1 kép exportálva."));
        let kesz = gyoker.join("cel").join("0.jpg");
        assert!(kesz.is_file(), "az exportált kép nincs a célmappában");
        assert_eq!(
            image::image_dimensions(&kesz).map_err(|h| h.to_string())?,
            (64, 48)
        );
        let _ = std::fs::remove_dir_all(&gyoker);
        Ok(())
    }
}
