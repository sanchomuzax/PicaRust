//! A „Mappa tulajdonságai” ablak (#968), a PicasaPy `FolderPropertiesDialog` mappa-ága. A mappa
//! ini-jét háttérszál olvassa, a változtatásokat háttérszál írja ki a modell sorrendjében; a felület
//! szála csak a mezőket viszi át, majd a fejlécet és a mappalistát frissíti. Az átnevezés a
//! mappaáthelyezés (#937) útján megy, így a bélyegképek, a figyelt mappák és az index is követik.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::Arc;

use pr_index::mappa_rendezes::MappaRendezesiSor;
use pr_index::Index;
use pr_ini::iras::{betolt_vagy_ures, mappa_leiras_ir};
use pr_ini::tulajdonsag::{mappa_datum_ir, mappa_helyszin_ir, mappa_nevet_ir, mappa_zene_ir};
use slint::ComponentHandle;

use super::mappa_felulet::{self, atvetelre_var, kiserok_atirasa, UZENET_BEOLVASAS};
use super::{bezar, AthelyezesKezelo, Szakasz};
use crate::athelyezes::mappa::vedett::Vedett;
use crate::athelyezes::mappa::{mappat_atnevez, MappaMuveletek};
use crate::athelyezes::uj_mappa;
use crate::felulet::Kezelo;
use crate::mappa_tulajdonsag::{
    DatumAlak, Gomb, MappaAdat, MappaTenyek, Naptarnap, OkHiba, Piszkozat, Valtozas,
};
use crate::munkasok::figyelt_gyokerek::feloldott_utvonal;
use crate::munkasok::INDEX_FAJL;
use crate::szerkeszto_munkas::MentesKapu;
use crate::ures_allapot::OlvasasJelzo;
use crate::{naplo, AppWindow, AthelyezesAllapot, AthelyezesLap, HibasavAllapot, UjMappaAllapot};

#[path = "athelyezes_felulet_album_tulajdonsag.rs"]
pub(super) mod album;

/// A dátummező alakja (PicasaPy magyar beállítás).
const DATUM_ALAK: &str = "yyyy. MM. dd.";

/// Az ablak állapota a nyitástól a mentés végéig.
pub(super) enum Lepes {
    /// A mappa ini-je töltődik.
    Betoltes(Receiver<MappaAdat>),
    /// A nyitott ablak a tárolt értékekkel.
    Ablak(MappaAdat),
    /// A háttérszál ment; az ablak addig nyitva áll, és nem fogad választ.
    Mentes {
        adat: MappaAdat,
        uzenetek: Receiver<Uzenet>,
    },
    /// Az „Album tulajdonságai” ablak lépései (#1038).
    AlbumBetoltes(Receiver<album::AlbumAdat>),
    AlbumAblak(album::AlbumAdat),
    AlbumMentes(Receiver<album::MentesVege>),
}

/// A mentő szál üzenetei.
pub(super) enum Uzenet {
    /// Az átnevezés nem történt meg: a hibaablak nyílik, a párbeszéd nyitva marad.
    Megtagadva(String),
    /// Az átnevezés lefutott, a felület a mappaáthelyezés útján követi.
    Atnevezve(Box<mappa_felulet::Kesz>),
    Kesz(Box<Vege>),
}

/// A mentés eredménye.
pub(super) struct Vege {
    /// A mappa a mentés után.
    mappa: PathBuf,
    /// A kiírt leírás, ha az írás sikerült.
    leiras: Option<String>,
    /// A mappalista az index mappasoraiból frissül (dátum vagy név változott).
    sorok: Option<Vec<MappaRendezesiSor>>,
    /// Az utolsó írási hiba a hibasávra.
    hiba: Option<String>,
    /// Az ablak nyitva marad (a névsor vagy a helyszín nem íródott ki).
    nyitva: bool,
}

/// Amit a mentő szál a felület szálától kap.
struct Keres {
    adat: MappaAdat,
    piszkozat: Piszkozat,
    szerkesztes_alatt: bool,
    gyorstar: Option<PathBuf>,
    gyoker: PathBuf,
    figyelo: Arc<OlvasasJelzo>,
    /// A mentő szál kapuja: az átnevezés idejére zárva (#1135).
    kapu: MentesKapu,
}

/// A tárolt tulajdonságok a mappa ini-jéből; olvashatatlan fájlnál üres mezők.
fn adat_olvas(mappa: &Path) -> MappaAdat {
    let alap = MappaAdat {
        utvonal: mappa.to_string_lossy().into_owned(),
        ..MappaAdat::default()
    };
    let dokumentum = match betolt_vagy_ures(&mappa.join(".picasa.ini")) {
        Ok(dokumentum) => dokumentum,
        Err(hiba) => {
            naplo(&format!("mappatulajdonsag olvasasa: {hiba}"));
            return alap;
        }
    };
    let szakasz = dokumentum.section("Picasa");
    let ertek = |kulcs: &str| szakasz.and_then(|szakasz| szakasz.get(kulcs));
    MappaAdat {
        datum: Index::ini_mappadatum(&dokumentum).and_then(|iso| naptarnap(&iso)),
        leiras: ertek("description").unwrap_or_default().to_owned(),
        helyszin: ertek("location").unwrap_or_default().to_owned(),
        zene_be: ertek("usemusic").is_some_and(logikai),
        zene_fajl: ertek("music").unwrap_or_default().to_owned(),
        ..alap
    }
}

fn logikai(ertek: &str) -> bool {
    matches!(
        ertek.trim().to_ascii_lowercase().as_str(),
        "1" | "true" | "yes" | "on"
    )
}

fn naptarnap(iso: &str) -> Option<Naptarnap> {
    let mut reszek = iso.split('-');
    Naptarnap::uj(
        reszek.next()?.parse().ok()?,
        reszek.next()?.parse().ok()?,
        reszek.next()?.parse().ok()?,
    )
}

/// Igaz, ha a szülőben a megadott néven az átnevezettől eltérő bejegyzés áll.
fn foglalt_nev(forras: &Path, nev: &str) -> bool {
    let cel = forras.with_file_name(nev);
    cel.symlink_metadata().is_ok()
        && std::fs::canonicalize(&cel).ok() != std::fs::canonicalize(forras).ok()
}

/// Az átnevezés védelme a PicasaPy-ban a gyökér, a rendszerutak és a saját könyvtár (#968).
fn rendszermappa(ut: &Path) -> bool {
    let valtozo = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    let vedett = Vedett::uj(std::env::var_os(valtozo).map(PathBuf::from), Vec::new());
    vedett.vedett(ut) || vedett.vedett(&feloldott_utvonal(ut))
}

/// A mentő szál: a modell változtatásai a PicasaPy sorrendjében.
fn mentes(keres: Keres, ki: &Sender<Uzenet>) {
    let forras = PathBuf::from(&keres.adat.utvonal);
    let foglalt = |nev: &str| foglalt_nev(&forras, nev);
    let tenyek = MappaTenyek {
        letezik: forras.is_dir(),
        rendszermappa: rendszermappa(&forras),
        kep_szerkesztes_alatt: keres.szerkesztes_alatt,
        nev_foglalt: &foglalt,
    };
    let valtozasok = match keres.piszkozat.lezar(Gomb::Ok, &tenyek) {
        Ok(valtozasok) => valtozasok,
        Err(OkHiba::Atnevezes(hiba)) => {
            let _ = ki.send(Uzenet::Megtagadva(hiba.to_string()));
            return;
        }
        Err(OkHiba::HibasDatum | OkHiba::NincsMappanev) => {
            let _ = ki.send(Uzenet::Kesz(Box::new(Vege {
                mappa: forras.clone(),
                leiras: None,
                sorok: None,
                hiba: None,
                nyitva: true,
            })));
            return;
        }
    };
    let atnevezes = valtozasok.iter().find_map(|valtozas| match valtozas {
        Valtozas::Atnevezes { cel, .. } => Some(cel.clone()),
        _ => None,
    });
    // a mappafigyelő a zár alatt áll, amíg az index az új útra nem került
    let mut athelyezesek = atnevezes.as_ref().map(|_| keres.figyelo.athelyezes_zar());
    let mut atvetel = None;
    // a mentő szál az ini-írások végéig vár, hogy ne versenyezzenek egy fájlért (#1135)
    let mut kapuorzo = atnevezes.as_ref().map(|_| keres.kapu.zar(&forras));
    if let (Some(cel), Some(lista)) = (&atnevezes, athelyezesek.as_mut()) {
        // indexhiba mellett a lemezes átnevezés el sem indul, ahogy a PicasaPy a régi nevet
        // állítja vissza: a forrás ép marad, a cél nem jön létre (#937)
        if let Some(gyorstar) = keres.gyorstar.as_deref() {
            let index_ut = gyorstar.join(INDEX_FAJL);
            if index_ut.symlink_metadata().is_ok() {
                let _sor = crate::index_sor::sorra_var(&index_ut);
                if let Err(hiba) = Index::megnyit(&index_ut) {
                    let _ = ki.send(Uzenet::Megtagadva(format!(
                        "Az index nem nyitható meg, ezért a mappa nem nevezhető át: {hiba}"
                    )));
                    return;
                }
            }
        }
        if let Err(hiba) = mappat_atnevez(&forras, cel, &MappaMuveletek::valodi()) {
            let _ = ki.send(Uzenet::Megtagadva(hiba));
            return;
        }
        if let Some(orzo) = kapuorzo.as_mut() {
            orzo.sikerult(cel);
        }
        atvetel = Some(kiserok_atirasa(
            keres.gyorstar.as_deref(),
            &keres.gyoker,
            lista,
            forras.clone(),
            cel.clone(),
            None,
        ));
    }
    let mut vege = Vege {
        mappa: atnevezes.clone().unwrap_or_else(|| forras.clone()),
        leiras: None,
        sorok: None,
        hiba: None,
        nyitva: false,
    };
    let datum_irva = irasok(valtozasok, &mut vege);
    drop(kapuorzo);
    if let Some((kesz, varakozas)) = atvetel {
        let elkuldve = ki.send(Uzenet::Atnevezve(kesz)).is_ok();
        atvetelre_var(varakozas, elkuldve, keres.gyorstar.as_deref());
    }
    if datum_irva || atnevezes.is_some() {
        vege.sorok = mappasorok(keres.gyorstar.as_deref(), &vege.mappa, datum_irva);
    }
    let _ = ki.send(Uzenet::Kesz(Box::new(vege)));
}

/// Az ini-írások. A névsor vagy a helyszín hibája leállítja a sort, a többi egymástól független;
/// igaz, ha a kézi dátum kiíródott.
fn irasok(valtozasok: Vec<Valtozas>, vege: &mut Vege) -> bool {
    let ini_hiba = |mappa: &Path, hiba: std::io::Error| {
        naplo(&format!("mappatulajdonsag mentese: {hiba}"));
        format!("{}: {hiba}", mappa.join(".picasa.ini").display())
    };
    let mut datum_irva = false;
    for valtozas in valtozasok {
        match valtozas {
            Valtozas::Atnevezes { .. } => {}
            Valtozas::NevSor { mappa, nev } => {
                if let Err(hiba) = mappa_nevet_ir(&mappa, &nev) {
                    vege.hiba = Some(ini_hiba(&mappa, hiba));
                    vege.nyitva = true;
                    return datum_irva;
                }
            }
            Valtozas::Helyszin { mappa, helyszin } => {
                if let Err(hiba) =
                    mappa_helyszin_ir(&mappa, helyszin.as_deref().unwrap_or_default())
                {
                    vege.hiba = Some(ini_hiba(&mappa, hiba));
                    vege.nyitva = true;
                    return datum_irva;
                }
            }
            Valtozas::Leiras { mappa, leiras } => {
                match mappa_leiras_ir(&mappa, leiras.as_deref().unwrap_or_default()) {
                    Ok(szoveg) => vege.leiras = Some(szoveg),
                    Err(hiba) => vege.hiba = Some(ini_hiba(&mappa, hiba)),
                }
            }
            Valtozas::Datum { mappa, datum } => {
                let iso = datum.map_or_else(String::new, Naptarnap::iso);
                match mappa_datum_ir(&mappa, &iso) {
                    Ok(()) => datum_irva = true,
                    Err(hiba) => vege.hiba = Some(ini_hiba(&mappa, hiba)),
                }
            }
            Valtozas::Zene {
                mappa,
                bekapcsolva,
                fajl,
            } => {
                let fajl = fajl.as_deref().unwrap_or_default();
                if let Err(hiba) = mappa_zene_ir(&mappa, bekapcsolva, fajl) {
                    vege.hiba = Some(ini_hiba(&mappa, hiba));
                }
            }
        }
    }
    datum_irva
}

/// A mappalista sorai az indexből, a mappa frissített dátumával. A rejtett mappa sora is
/// benne van, különben a sorok cseréjekor elveszne a dátuma (#1112).
fn mappasorok(
    gyorstar: Option<&Path>,
    mappa: &Path,
    datum_irva: bool,
) -> Option<Vec<MappaRendezesiSor>> {
    let index_ut = gyorstar?.join(INDEX_FAJL);
    if !index_ut.is_file() {
        return None;
    }
    let _sor = crate::index_sor::sorra_var(&index_ut);
    let sorok = Index::megnyit(&index_ut).and_then(|mut index| {
        if datum_irva {
            index.mappa_datumot_frissit(mappa)?;
        }
        index.mappa_rendezesi_sorok(true)
    });
    sorok
        .map_err(|hiba| naplo(&format!("a mappalista frissitese: {hiba}")))
        .ok()
}

/// A mezők kitöltése és az ablak megjelenítése.
fn ablakot_mutat(app: &AppWindow, adat: &MappaAdat, ma: &str) {
    let piszkozat = Piszkozat::megnyit(adat.clone(), DatumAlak::uj(DATUM_ALAK));
    let mezok = app.global::<UjMappaAllapot>();
    mezok.set_album_mod(false);
    mezok.set_meglevo_mappa(true);
    mezok.set_nev(piszkozat.nev().into());
    mezok.set_datum(piszkozat.datum_mezo().into());
    mezok.set_zene_be(piszkozat.zene_be());
    mezok.set_zene(piszkozat.zene_fajl().into());
    mezok.set_zene_hiba(Default::default());
    mezok.set_hely(piszkozat.helyszin().into());
    mezok.set_leiras(piszkozat.leiras().into());
    mezok.set_hiba(Default::default());
    mezok.set_naptar_nyitva(false);
    mezok.set_ma(ma.into());
    app.global::<AthelyezesAllapot>()
        .set_lap(AthelyezesLap::UjMappa);
}

/// A mezőkben álló értékek a piszkozatban; `None`, ha a dátum hibás.
fn piszkozat_a_mezokbol(app: &AppWindow, adat: &MappaAdat) -> Option<Piszkozat> {
    let mezok = app.global::<UjMappaAllapot>();
    let datum = uj_mappa::datum_iso(&mezok.get_datum())?;
    Some(
        Piszkozat::megnyit(adat.clone(), DatumAlak::uj(DATUM_ALAK))
            .with_nev(&mezok.get_nev())
            .with_datum_szoveg(&datum)
            .with_leiras(&mezok.get_leiras())
            .with_helyszin(&mezok.get_hely())
            .with_zene_be(mezok.get_zene_be())
            .with_zene_fajl(&mezok.get_zene()),
    )
}

/// Az ablak bezárása; a még nyitott zeneválasztó eredménye már nem kell.
fn ablakot_zar(kezelo: &mut AthelyezesKezelo, app: &AppWindow) {
    kezelo.zene.fut = None;
    kezelo.szakasz = Szakasz::Nyugalom;
    bezar(app);
}

impl Kezelo {
    /// Megnyitás a mappasor dupla kattintásából, a helyi menüből és a Mappa menüből.
    pub(in crate::felulet) fn mappa_tulajdonsag_nyitas(&mut self, mappa: PathBuf) {
        if !matches!(self.athelyezes.szakasz, Szakasz::Nyugalom) || mappa.as_os_str().is_empty() {
            return;
        }
        // albumnézetben a menüsor az album azonosítóját adja át, nem mappa útvonalát;
        // a jelzés maga a lista, a felület szála nem nyúl a lemezhez (#1038)
        let token = mappa.to_string_lossy().into_owned();
        let album = {
            let oldalsav = self.oldalsav_kezelo.borrow();
            let lista = &oldalsav.albumok.albumlista;
            lista
                .albumok()
                .iter()
                .find(|sor| sor.token() == token)
                .map(|_sor| lista.tagok(&token, true))
        };
        if let Some(tagok) = album {
            let (ki, be) = mpsc::channel();
            let gyorstar = self.gyorstar.clone();
            std::thread::spawn(move || {
                let _ = ki.send(album::olvas(token, tagok, gyorstar));
            });
            self.athelyezes.szakasz = Szakasz::Tulajdonsag(Box::new(Lepes::AlbumBetoltes(be)));
            return;
        }
        // a közben eltűnt album azonosítója nem mehet tovább (#1038); relatív útja csak a
        // relatív gyökérrel indított képtár mappájának lehet
        let gyoker = &self.gyoker;
        if !mappa.is_absolute() && (gyoker.as_os_str().is_empty() || !mappa.starts_with(gyoker)) {
            return;
        }
        // Windowson a mappafa köztes sora `/` jellel tagolt
        let mappa: PathBuf = mappa.components().collect();
        let (ki, be) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = ki.send(adat_olvas(&mappa));
        });
        self.athelyezes.szakasz = Szakasz::Tulajdonsag(Box::new(Lepes::Betoltes(be)));
    }

    /// Válasz a látszó párbeszédre: a tulajdonságok ablaka itt, a többi a fájlműveleteké.
    pub(in crate::felulet) fn athelyezes_valasz(&mut self, app: &AppWindow, kod: i32) {
        match std::mem::take(&mut self.athelyezes.szakasz) {
            Szakasz::Tulajdonsag(lepes) => self.mappa_tulajdonsag_valasz(app, *lepes, kod),
            szakasz => {
                self.athelyezes.szakasz = szakasz;
                self.athelyezes.valasz(app, kod, self.gyorstar.as_deref());
            }
        }
    }

    fn mappa_tulajdonsag_valasz(&mut self, app: &AppWindow, lepes: Lepes, kod: i32) {
        if matches!(
            lepes,
            Lepes::AlbumAblak(_) | Lepes::AlbumBetoltes(_) | Lepes::AlbumMentes(_)
        ) {
            return self.album_tulajdonsag_valasz(app, lepes, kod);
        }
        let adat = match lepes {
            Lepes::Ablak(adat) if kod != 0 => adat,
            Lepes::Ablak(_) | Lepes::Betoltes(_) => {
                return ablakot_zar(&mut self.athelyezes, app);
            }
            // mentés közben nincs mit dönteni
            lepes @ Lepes::Mentes { .. } => return self.tulajdonsag_all(lepes),
            // az album lépései fent már elmentek
            lepes => return self.tulajdonsag_all(lepes),
        };
        // hibás dátummal az ablak nyitva marad, a beírt mezők nem vesznek el
        let Some(piszkozat) = piszkozat_a_mezokbol(app, &adat) else {
            return self.tulajdonsag_all(Lepes::Ablak(adat));
        };
        let uj_nev = Path::new(&adat.utvonal)
            .file_name()
            .is_some_and(|mai| mai != piszkozat.nev());
        if uj_nev && !self.kesz_az_indulas() {
            app.global::<UjMappaAllapot>()
                .set_hiba(UZENET_BEOLVASAS.into());
            return self.tulajdonsag_all(Lepes::Ablak(adat));
        }
        let keres = Keres {
            szerkesztes_alatt: app.get_nezo_nyitva()
                && self
                    .allapot
                    .borrow()
                    .nezo_celkep_ut()
                    .is_some_and(|kep| kep.starts_with(&adat.utvonal)),
            adat: adat.clone(),
            piszkozat,
            gyorstar: self.gyorstar.clone(),
            gyoker: self.gyoker.clone(),
            figyelo: Arc::clone(&self.figyelo_olvasas),
            kapu: self.mentes_kapu(),
        };
        if let Some(szal) = self.athelyezes.szal.take() {
            let _ = szal.join();
        }
        let (ki, be) = mpsc::channel();
        self.athelyezes.szal = Some(std::thread::spawn(move || mentes(keres, &ki)));
        self.tulajdonsag_all(Lepes::Mentes { adat, uzenetek: be });
    }

    fn tulajdonsag_all(&mut self, lepes: Lepes) {
        self.athelyezes.szakasz = Szakasz::Tulajdonsag(Box::new(lepes));
    }

    /// Az időzítőütemben: a beolvasás és a mentés üzenetei.
    pub(in crate::felulet) fn mappa_tulajdonsag_utem(&mut self, app: &AppWindow) {
        loop {
            let lepes = match std::mem::take(&mut self.athelyezes.szakasz) {
                Szakasz::Tulajdonsag(lepes) => *lepes,
                szakasz => {
                    self.athelyezes.szakasz = szakasz;
                    return;
                }
            };
            match lepes {
                Lepes::Betoltes(be) => match be.try_recv() {
                    Ok(adat) => {
                        ablakot_mutat(app, &adat, &self.mai_nap_iso());
                        self.tulajdonsag_all(Lepes::Ablak(adat));
                    }
                    Err(TryRecvError::Empty) => return self.tulajdonsag_all(Lepes::Betoltes(be)),
                    Err(TryRecvError::Disconnected) => return,
                },
                Lepes::Mentes { adat, uzenetek } => match uzenetek.try_recv() {
                    Ok(Uzenet::Megtagadva(szoveg)) => {
                        app.global::<UjMappaAllapot>().set_hiba(szoveg.into());
                        self.tulajdonsag_all(Lepes::Ablak(adat));
                    }
                    Ok(Uzenet::Atnevezve(kesz)) => {
                        let adat = MappaAdat {
                            utvonal: kesz.uj().to_string_lossy().into_owned(),
                            ..adat
                        };
                        self.mappa_athelyezve(app, *kesz);
                        self.tulajdonsag_all(Lepes::Mentes { adat, uzenetek });
                    }
                    Ok(Uzenet::Kesz(vege)) => self.mappa_tulajdonsag_mentve(app, adat, *vege),
                    Err(TryRecvError::Empty) => {
                        return self.tulajdonsag_all(Lepes::Mentes { adat, uzenetek });
                    }
                    Err(TryRecvError::Disconnected) => {
                        app.global::<HibasavAllapot>()
                            .set_szoveg("A mappa mentése váratlanul megszakadt.".into());
                        ablakot_zar(&mut self.athelyezes, app);
                    }
                },
                Lepes::AlbumBetoltes(be) => match be.try_recv() {
                    Ok(adat) => {
                        album::ablakot_mutat(app, &adat, &self.mai_nap_iso());
                        self.tulajdonsag_all(Lepes::AlbumAblak(adat));
                    }
                    Err(TryRecvError::Empty) => {
                        return self.tulajdonsag_all(Lepes::AlbumBetoltes(be))
                    }
                    Err(TryRecvError::Disconnected) => return,
                },
                Lepes::AlbumMentes(uzenetek) => match uzenetek.try_recv() {
                    Ok(vege) => self.album_mentes_vege(app, vege),
                    Err(TryRecvError::Empty) => {
                        return self.tulajdonsag_all(Lepes::AlbumMentes(uzenetek))
                    }
                    Err(TryRecvError::Disconnected) => {
                        let hiba = "Az albumot nem sikerült menteni.";
                        app.global::<HibasavAllapot>().set_szoveg(hiba.into());
                        ablakot_zar(&mut self.athelyezes, app);
                    }
                },
                lepes @ (Lepes::Ablak(_) | Lepes::AlbumAblak(_)) => {
                    return self.tulajdonsag_all(lepes);
                }
            }
        }
    }

    fn mappa_tulajdonsag_mentve(&mut self, app: &AppWindow, adat: MappaAdat, vege: Vege) {
        if let Some(sorok) = vege.sorok {
            // a rács is rendeződik az új dátum szerint, nem csak a hasáb (#1112)
            self.nezet_adat_es_racs(app, sorok);
        }
        if let Some(leiras) = vege.leiras {
            let sorok = self
                .allapot
                .borrow_mut()
                .mappa_leiras_frissit(&vege.mappa, Some(leiras));
            for sor in sorok {
                self.modell.sor_valtozott(sor);
            }
        }
        if let Some(hiba) = vege.hiba {
            app.global::<HibasavAllapot>().set_szoveg(hiba.into());
        }
        if vege.nyitva {
            self.tulajdonsag_all(Lepes::Ablak(adat));
        } else {
            ablakot_zar(&mut self.athelyezes, app);
        }
    }

    /// Az átkerült mappa régi helyén maradt példány üzenete.
    pub(super) fn maradek_hibaja(&mut self, app: &AppWindow, maradek: Option<PathBuf>) {
        if let Some(maradek) = maradek {
            self.athelyezes.hiba(
                app,
                format!(
                    "A mappa átkerült, de a régi példányt nem sikerült teljesen törölni. A \
                     maradék itt van: {}",
                    maradek.display()
                ),
            );
        }
    }

    fn mai_nap_iso(&self) -> String {
        let eltolas = self
            .oldalsav_kezelo
            .borrow()
            .albumok
            .albumlista
            .helyi_eltolas_mp();
        super::uj_mappa_ablak::mai_nap(eltolas)
    }
}

#[cfg(test)]
#[path = "athelyezes_felulet_tulajdonsag_tesztek.rs"]
mod tesztek;
