//! A legutóbb megnyitott mappa (PicasaPy `currentFolder`) karbantartása: elrejtéskor elenged,
//! átnevezéskor az új útra áll (a #660 L1 lelete), kizáráskor marad. A fa ágának becsukása vagy a
//! nézet váltása nem nyúl hozzá. Induláskor és figyelt gyökér eltávolítása után visszaáll (#735).

use super::{OldalsavKezelo, OLDALSAV_SOR};
use crate::beallitas_tar::KULCS_UTOLSO_MAPPA;
use crate::elrendezes;
use crate::mappalista_nezet::TaroltErtek;
use crate::munkasok::{InduloBeallitas, Mappa};
use crate::racsmodell::Allapot;
use crate::{AppWindow, MappaElem};
use pr_scan::Valtozasok;
use slint::{ComponentHandle, Model};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Instant;

#[derive(Default)]
pub(super) struct UtolsoMappa {
    pub(super) tarolt: Option<String>,
    pub(super) mentett: Option<String>,
    /// A visszaállított mappa, amelynek a fejléce még nem ért a rács tetejére.
    pub(super) gorgetendo: Option<String>,
    /// A Mappakezelő OK után még frissülő rácshoz tartozó visszaállított mappa; mellette, hogy a
    /// kizárás háttérszálon készülő eredménye még hátravan-e.
    pub(super) mappakezelo_gorgetendo: Option<(String, bool)>,
    /// A Mappakezelő OK után ez a mappa vár arra, hogy az oldalsáv újra elrendeződjön.
    pub(super) oldalsav_gorgetendo: Option<String>,
    /// Igaz, ha a mappalista az induló képtárból épült (indexadat nélkül).
    pub(super) indulasi_lista: bool,
    pub(super) figyelt_gyokerek: Vec<String>,
    /// Az értesítőről megnyitott, a rácsban még nem látható mappa és a várakozás határideje.
    pub(super) vart_mentett: Option<(String, Instant)>,
    /// A programból indított mappatörlések: az aktív mappa ezektől kijelölt marad, akkor is, ha
    /// a mappafigyelő a törlés válasza előtt jelzi az eltűnést (#942).
    pub(super) sajat_torlesek: HashSet<PathBuf>,
}
impl UtolsoMappa {
    /// A tárolt mappa és a figyelt gyökerek az induló beállításból.
    pub(super) fn indulo_beallitas(&mut self, indulo: &InduloBeallitas) {
        self.tarolt.clone_from(&indulo.tarolt.utolso_mappa);
        self.figyelt_gyokerek.clone_from(&indulo.figyelt_gyokerek);
    }
}
impl OldalsavKezelo {
    fn aktiv_mappa(&self) -> Option<&Path> {
        self.modell.aktiv_ut().map(Path::new)
    }
    /// PicasaPy `toggleFolderHidden`: az újonnan elrejtett aktív mappa elenged, ha a rejtettek nem
    /// látszanak. A rejtettek megjelenítésének kapcsolása magában nem ürít.
    pub(super) fn aktiv_elrejtesnel(&mut self, uj_rejtettek: &HashSet<PathBuf>) {
        let most_rejtette_el = self.aktiv_mappa().is_some_and(|aktiv| {
            uj_rejtettek.contains(aktiv) && !self.rejtett_mappak.contains(aktiv)
        });
        if most_rejtette_el && !self.rejtettek_latszanak {
            self.modell.aktivat_elenged();
        }
    }
    /// PicasaPy `removeWatchedFolder`: a `kiveve` alá eső aktív mappa elenged.
    pub(crate) fn aktiv_kivetelnel(&mut self, kiveve: impl Fn(&Path) -> bool) {
        if self.aktiv_mappa().is_some_and(kiveve) {
            self.modell.aktivat_elenged();
        }
    }
    /// Ha a korábban kiürült aktív mappa közben eltűnt a lemezről, elengedi.
    pub(crate) fn aktiv_ha_meg_az_elenged(&mut self, app: &AppWindow, ut: &Path) {
        if self.aktiv_mappa() == Some(ut) {
            self.modell.aktivat_elenged();
            self.szinkronizal(app);
        }
    }
    /// A Mappakezelő OK mentésének átvétele: visszaadja, hogy változott-e a kizárás, elvitte-e
    /// kivett figyelt gyökér az aktív mappát, és mik a kivett gyökerek.
    pub(crate) fn mappakezelo_beallitas_atvetele(
        &mut self,
        figyelt: Vec<String>,
        kizart: Vec<String>,
        befoglalo: Vec<String>,
    ) -> (bool, bool, Vec<PathBuf>) {
        let (kivett, elengedte) = self.figyelt_valtas(&figyelt);
        self.modell.frissit_figyelt_gyokerek(figyelt);
        let valtozott = self.kizart_gyokerek != kizart
            || (!kizart.is_empty() && self.befoglalo_gyokerek != befoglalo);
        self.kizart_gyokerek = kizart;
        self.befoglalo_gyokerek = befoglalo;
        self.frissit_adatok();
        (valtozott, elengedte, kivett)
    }
    /// A Mappakezelő párbeszéd megnyitásakor betöltött állapot átvétele ugrás nélkül.
    pub(crate) fn mappakezelo_betoltes_atvetele(
        &mut self,
        app: &AppWindow,
        figyelt: Vec<String>,
        kizart: Vec<String>,
        befoglalo: Vec<String>,
    ) -> bool {
        let (valtozott, elengedte, kivett) =
            self.mappakezelo_beallitas_atvetele(figyelt, kizart, befoglalo);
        if elengedte {
            if let Some((cel, _)) = self.visszaallitando_mappa(&kivett) {
                self.visszaallitottat_jelol(&cel);
            }
        }
        self.szinkronizal(app);
        valtozott
    }
    /// A Mappakezelő OK után kijelöli a visszaállított mappát, és az oldalsávot hozzá görgeti.
    pub(crate) fn mappakezelo_utan_visszaallit(
        &mut self,
        app: &AppWindow,
        kivett: &[PathBuf],
    ) -> Option<(String, bool)> {
        let eredmeny = self.visszaallitando_mappa(kivett);
        if let Some((cel, _)) = &eredmeny {
            self.visszaallitottat_jelol(cel);
            if self.modell.fa_nezet() {
                self.modell.reveal_path_belso(cel);
                self.modell.ujraepit();
            }
        }
        self.szinkronizal(app);
        if let Some((cel, _)) = &eredmeny {
            if !aktiv_sorhoz_gorget_ellenorizve(app) {
                self.utolso.oldalsav_gorgetendo = Some(cel.clone());
            }
        }
        eredmeny
    }
    pub(crate) fn mappakezelo_gorgetest_jegyez(&mut self, ut: String, var_kizaras: bool) {
        self.utolso.mappakezelo_gorgetendo = Some((ut, var_kizaras));
    }
    /// A kizárás eredménye megjött: a következő rácsfrissítés már az utolsó, amelyre várni kell.
    pub(crate) fn mappakezelo_kizaras_megjott(&mut self) {
        if let Some((_, var_kizaras)) = &mut self.utolso.mappakezelo_gorgetendo {
            *var_kizaras = false;
        }
    }
    /// A visszaállított mappa, ha a rácsnak most hozzá kell görgetnie. A jegyzés addig él, amíg a
    /// mappa a rácsba kerül és a kizárás eredménye megjön, vagy amíg más mappa lesz az aktív.
    pub(crate) fn mappakezelo_gorgetes_atvetele(&mut self, allapot: &Allapot) -> Option<String> {
        let (ut, var_kizaras) = self.utolso.mappakezelo_gorgetendo.take()?;
        if self.modell.aktiv_ut() != Some(ut.as_str()) {
            return None;
        }
        let a_racsban = allapot.mappa_index_ut(&ut).is_some();
        if var_kizaras || !a_racsban {
            self.utolso.mappakezelo_gorgetendo = Some((ut.clone(), var_kizaras));
        }
        a_racsban.then_some(ut)
    }
    /// Igaz, ha a változás az aktív mappát vagy egy alatta levőt érinthet.
    pub(crate) fn aktiv_eltunhetett(&self, valtozasok: &Valtozasok) -> bool {
        self.aktiv_mappa().is_some_and(|aktiv| {
            valtozasok
                .megszunt_mappak
                .iter()
                .any(|ut| ut.starts_with(aktiv))
        })
    }
    /// A programból indított mappatörlés, a lemezművelet előtt.
    pub(crate) fn sajat_torles_indul(&mut self, ut: &Path) {
        self.utolso.sajat_torlesek.insert(ut.to_path_buf());
    }
    /// A meghiúsult törlés után a mappa későbbi eltűnése már külső változás.
    pub(crate) fn sajat_torles_meghiusult(&mut self, ut: &Path) {
        self.utolso.sajat_torlesek.remove(ut);
    }
    /// A mappafigyelő változása után: ha az új képtárban az aktív mappa alatt nincs semmi, az
    /// átnevezett helyére áll (PicasaPy `renameFolder`), különben elenged.
    pub(crate) fn aktiv_a_valtozas_utan(
        &mut self,
        valtozasok: &Valtozasok,
        regi: &[Mappa],
        uj: &[Mappa],
    ) {
        let Some(aktiv) = self.aktiv_mappa().map(Path::to_path_buf) else {
            return;
        };
        if uj.iter().any(|mappa| mappa.ut.starts_with(&aktiv)) {
            return;
        }
        let sajat = &self.utolso.sajat_torlesek;
        if sajat.iter().any(|torolt| aktiv.starts_with(torolt)) {
            return;
        }
        // a kiürült, de meglevő aktív mappa kijelölt marad (#735); a háttérszál jelzi,
        // megvan-e. Ha csak a betűk térnek el, az új út akkor is érvényes.
        let letezik = valtozasok.letezo_megszunt_mappak.contains(&aktiv);
        match atnevezett_ut(&aktiv, valtozasok, regi, uj) {
            Some(uj_ut) if !letezik || (cfg!(windows) && csak_betut_valt(&aktiv, &uj_ut)) => {
                let uj_ut = uj_ut.to_string_lossy().into_owned();
                self.modell.kijelol_utat(&uj_ut);
                self.utolso_mappat_ment(&uj_ut);
            }
            _ if letezik => {}
            _ => self.modell.aktivat_elenged(),
        }
    }
    /// A figyelt lista átvétele: visszaadja a kivett gyökereket, és hogy elvittek-e aktív
    /// mappát (#735).
    pub(super) fn figyelt_valtas(&mut self, figyelt: &[String]) -> (Vec<PathBuf>, bool) {
        let regi = &self.utolso.figyelt_gyokerek;
        let kivett: Vec<PathBuf> = regi
            .iter()
            .filter(|g| !figyelt.contains(g))
            .map(PathBuf::from)
            .collect();
        self.utolso.figyelt_gyokerek = figyelt.to_vec();
        let volt_aktiv = self.modell.aktiv_ut().is_some();
        self.aktiv_kivetelnel(|ut| kivett.iter().any(|gyoker| ut.starts_with(gyoker)));
        (kivett, volt_aktiv && self.modell.aktiv_ut().is_none())
    }
    pub(crate) fn utolso_mappat_ment(&mut self, ut: &str) {
        if self.utolso.mentett.as_deref() != Some(ut) {
            self.utolso.mentett = Some(ut.to_owned());
            if let Some(iro) = &self.iro {
                iro.ment(vec![(
                    KULCS_UTOLSO_MAPPA,
                    TaroltErtek::Szoveg(utvonal_kodol(ut)),
                )]);
            }
        }
    }
    /// PicasaPy `focusFolder`: csak sima mappanézetben követi a rács fókuszát.
    pub(super) fn fokusz_tiltott(&self, app: &AppWindow) -> bool {
        let k = app.global::<crate::felulet_generalt::KeresoAllapot>();
        self.albumok.aktiv_e()
            || super::kereses_aktiv(app)
            || k.get_csillag_aktiv()
            || k.get_arc_aktiv()
            || k.get_video_aktiv()
            || k.get_dupe_aktiv()
    }
    /// Mappa megnyitása (PicasaPy `selectFolder`): a mappa kijelölt lesz és mentődik, bekapcsolt
    /// szűrőgomb mellett is. A rácsbeli képkattintás csak fókuszál (`focusFolder`), az nem ment.
    pub(crate) fn mappat_nyit(&mut self, app: &AppWindow, ut: &str) {
        if !self.albumok.aktiv_e() && !super::kereses_aktiv(app) {
            self.utolso_mappat_ment(ut);
            self.modell.kijelol_utat(ut);
            self.szinkronizal(app);
            self.elerhetetlen_tajekoztatas(app, ut);
        }
    }

    /// Minden mappaváltás szól, ha a mappa most nem elérhető, ahogy a PicasaPy
    /// `selectFolder` ága (#1021). Keresés közben nem szól: a PicasaPy
    /// `selectFolderKeepSearch` ága sem ad ilyen jelet.
    pub(super) fn elerhetetlen_tajekoztatas(&self, app: &AppWindow, ut: &str) {
        if !super::kereses_aktiv(app) && self.modell.elerhetetlen_e(ut) {
            let sav = app.global::<crate::HibasavAllapot>();
            let szoveg = "Ez a mappa jelenleg nem elérhető (például lecsatolt meghajtó vagy hálózati megosztás). A képei az adatbázisban maradnak, a bélyegképek a gyorsítótárból látszanak, de az eredeti fájlok most nem nyithatók meg és nem szerkeszthetők.";
            sav.set_ertesites_szoveg(szoveg.into());
            sav.set_szoveg(szoveg.into());
        }
    }
    /// Az értesítőről megnyitott mappa még nincs a rácsban: a határidőig várunk rá.
    pub(crate) fn mentett_mappara_var(&mut self, ut: &str, hatarido: Instant) {
        self.utolso.vart_mentett = Some((ut.to_owned(), hatarido));
    }
    /// A várt mappa, amint megjelent a rácsban; a várakozás ezzel véget ér. Lejárat után, vagy
    /// ha közben görgettek vagy máshova váltottak, nincs mire görgetni.
    pub(crate) fn vart_mentett_mappa(
        &mut self,
        app: &AppWindow,
        a_racsban_van: impl FnOnce(&str) -> bool,
    ) -> Option<String> {
        let (ut, hatarido) = self.utolso.vart_mentett.take()?;
        let elhagyta = self.fokusz_tiltott(app)
            || app.get_racs_felhasznalo_gorgetett()
            || self.modell.aktiv_ut() != Some(ut.as_str());
        if elhagyta || Instant::now() > hatarido {
            return None;
        }
        if a_racsban_van(&ut) {
            return Some(ut);
        }
        self.utolso.vart_mentett = Some((ut, hatarido));
        None
    }
    /// PicasaPy `restoreSession`: az első mappaadatra kijelöli a mentett (vagy az első látható)
    /// mappát, és a rácsot a fejlécéhez viszi, amint a tartalom engedi (#735).
    pub(crate) fn visszaallitas(
        &mut self,
        app: &AppWindow,
        allapot: &Rc<RefCell<Allapot>>,
        betoltes_kesz: bool,
    ) {
        if let Some(ut) = self.utolso.oldalsav_gorgetendo.clone() {
            if self.modell.aktiv_ut() != Some(ut.as_str()) || aktiv_sorhoz_gorget_ellenorizve(app) {
                self.utolso.oldalsav_gorgetendo = None;
            }
        }
        if let Some(ut) = self.utolso.gorgetendo.clone() {
            self.gorgetes_folytatasa(app, allapot, &ut, betoltes_kesz);
            return;
        }
        let van_adat = self.volt_nezet_adat || self.utolso.indulasi_lista;
        if self.utolso.mentett.is_some() || !van_adat {
            return;
        }
        if let Some(ut) = self.modell.aktiv_ut().map(str::to_owned) {
            // a tárolt gyorsmappa-gyökér kijelölése nem kézi választás: a mentett mappa áll vissza
            if !self.modell.rendszer_gyoker_valasztva() {
                self.utolso_mappat_ment(&ut);
                return;
            }
        }
        let Some((cel, cel_kepes)) = self.visszaallitando_mappa(&[]) else {
            return;
        };
        self.visszaallitottat_jelol(&cel);
        self.szinkronizal(app);
        // indulás óta görgetett a felhasználó: kijelölés van, ugrás nincs
        if !app.get_racs_felhasznalo_gorgetett() && app.get_gorgetes() == 0.0 {
            aktiv_sorhoz_gorget(app);
            // a kiürült mappa nincs a rácsban, arra nem kell várni
            if cel_kepes {
                self.utolso.gorgetendo = Some(cel.clone());
                self.gorgetes_folytatasa(app, allapot, &cel, betoltes_kesz);
            }
        }
    }
    fn visszaallitottat_jelol(&mut self, ut: &str) {
        self.modell.kijelol_utat(ut);
        self.olvasatlan_torlese(ut);
        self.utolso_mappat_ment(ut);
    }
    /// A mentett mappa, ha látszik, különben az első látható; mellette, hogy van-e benne kép. A
    /// `kivett` gyökerek alatti mappa nem jön szóba.
    fn visszaallitando_mappa(&self, kivett: &[PathBuf]) -> Option<(String, bool)> {
        let szabaly = self.lathatosag();
        let latszik = |ut: &str| {
            let ut = Path::new(ut);
            !kivett.iter().any(|gyoker| ut.starts_with(gyoker))
                && szabaly.latszik(ut)
                && (self.rejtettek_latszanak || !self.rejtett_mappak.contains(ut))
        };
        let jeloltek: BTreeMap<&str, u64> = self
            .nezet_sorok
            .iter()
            .filter(|sor| latszik(&sor.ut))
            .map(|sor| (sor.ut.as_str(), sor.kep_db))
            .collect();
        // csak az indexben szereplő mappa áll vissza; futás közben a legutóbb mentett számít
        let utolso = &self.utolso;
        let mentett = utolso.mentett.as_deref().or(utolso.tarolt.as_deref());
        let (ut, db) = mentett
            .and_then(|ut| jeloltek.get_key_value(ut))
            .or_else(|| jeloltek.first_key_value())?;
        Some(((*ut).to_owned(), *db > 0))
    }
    /// Amíg a beolvasás tart, a rács minden ütemben a fejléchez igazodik, mert alatta még nőhet
    /// a tartalom. Vége, ha a fejléc a rács tetejére ért, a beolvasás befejeződött, a felhasználó
    /// görgetett vagy mást választott, vagy a mappa kiürült.
    fn gorgetes_folytatasa(
        &mut self,
        app: &AppWindow,
        allapot: &Rc<RefCell<Allapot>>,
        ut: &str,
        betoltes_kesz: bool,
    ) {
        let elengedi = app.get_racs_felhasznalo_gorgetett()
            || self.fokusz_tiltott(app)
            || self.modell.aktiv_ut() != Some(ut)
            || self
                .nezet_sorok
                .iter()
                .any(|sor| sor.ut == ut && sor.kep_db == 0);
        if !elengedi {
            super::gorgetes_mappara(app, allapot, ut);
        }
        if elengedi || betoltes_kesz || fejlec_felul(app, &allapot.borrow(), ut) {
            self.utolso.gorgetendo = None;
        }
    }
}
/// Igaz, ha a mappa fejléce a rács tetején áll.
fn fejlec_felul(app: &AppWindow, allapot: &Allapot, ut: &str) -> bool {
    let mappa = allapot.mappa_index_ut(ut);
    let sor = mappa.and_then(|mappa| elrendezes::mappa_sora(&allapot.sorok, mappa));
    sor.is_some_and(|sor| {
        let teteje = elrendezes::sor_teteje(&allapot.sorok, sor, allapot.sor_magassag());
        app.get_racs_magassag() > 0.0 && (app.get_gorgetes() + teteje).abs() < 0.5
    })
}
fn csak_betut_valt(regi: &Path, uj: &Path) -> bool {
    regi != uj && regi.to_string_lossy().to_lowercase() == uj.to_string_lossy().to_lowercase()
}
pub(crate) fn utvonal_kodol(ut: &str) -> String {
    [('%', "%25"), ('\n', "%0A"), ('\r', "%0D"), (' ', "%20")]
        .iter()
        .fold(ut.to_owned(), |s, (a, b)| s.replace(*a, b))
}
/// Helyben írja át az oldalsáv sorait. Ha egy megmaradó sor fajtája vagy a nézet (`uj_nezet`)
/// változik, a sor más elemekből áll: ilyenkor teljes csere kell, mert a Slint 1.14 a rajzolás
/// közben eldobott feltételes elemtől leáll ("RefCell already borrowed", #735).
pub(super) fn lista_frissit(
    lista: &slint::VecModel<crate::MappaElem>,
    elemek: Vec<crate::MappaElem>,
    uj_nezet: bool,
    ugyanaz: impl Fn(&crate::MappaElem, &crate::MappaElem) -> bool,
) {
    let kozos = elemek.len().min(lista.row_count());
    let mas_felepites = elemek
        .iter()
        .zip(lista.iter())
        .any(|(uj, regi)| uj.fajta != regi.fajta);
    if uj_nezet || mas_felepites {
        lista.set_vec(elemek);
        return;
    }
    for (index, elem) in elemek.iter().take(kozos).enumerate() {
        if !lista
            .row_data(index)
            .is_some_and(|regi| ugyanaz(&regi, elem))
        {
            lista.set_row_data(index, elem.clone());
        }
    }
    while lista.row_count() > elemek.len() {
        lista.remove(lista.row_count() - 1);
    }
    for elem in elemek.into_iter().skip(kozos) {
        lista.push(elem);
    }
}
pub(crate) fn aktiv_sorhoz_gorget(app: &AppWindow) {
    let _ = aktiv_sorhoz_gorget_ellenorizve(app);
}
fn aktiv_sorhoz_gorget_ellenorizve(app: &AppWindow) -> bool {
    let Ok(index) = u16::try_from(app.get_aktiv_mappa()) else {
        return true;
    };
    let (teteje, magassag) = (f32::from(index) * OLDALSAV_SOR, app.get_oldalsav_magassag());
    let most = -app.get_oldalsav_gorgetes();
    if teteje < most || teteje + OLDALSAV_SOR > most + magassag {
        let sorok = app.get_mappak().row_count() as f32;
        let legalul = (sorok * OLDALSAV_SOR - magassag).max(0.0);
        // csak a látótér széléig mozdul, mint a PicasaPy `ensurePaneRowVisible`-je
        let szelig = if teteje < most {
            teteje
        } else {
            teteje + OLDALSAV_SOR - magassag
        };
        let mut hely = szelig.clamp(0.0, legalul);
        // a Slint ListView a felépített sorokon túlra ugrásnál sorhatárra kerekít lefelé, és a
        // célsor alja kilógna: nagy ugrásnál ezért a következő sorhatárra megyünk (#967)
        if hely - most > magassag {
            hely = ((hely / OLDALSAV_SOR).ceil() * OLDALSAV_SOR).min(legalul);
        }
        let cel = -hely;
        app.set_oldalsav_gorgetes(cel);
        return (app.get_oldalsav_gorgetes() - cel).abs() <= 0.5;
    }
    true
}

/// Egy mappa tartalmának ujjlenyomata: a fájlok neve, mérete és módosítási ideje.
fn tartalom(mappa: &Mappa) -> BTreeSet<(Option<&OsStr>, u64, i128)> {
    mappa
        .fotok
        .iter()
        .map(|foto| (foto.ut.file_name(), foto.meret, foto.mtime_ns))
        .collect()
}
/// Az átnevezett aktív mappa új útja. Minden alatta eltűnt mappához azonos tartalmú, azonos belső
/// helyű új mappa kell; `None`, ha ezek nem pontosan egy új helyet adnak.
fn atnevezett_ut(
    aktiv: &Path,
    valtozasok: &Valtozasok,
    regi: &[Mappa],
    uj: &[Mappa],
) -> Option<PathBuf> {
    let mut kozos: Option<HashSet<PathBuf>> = None;
    for eltunt in &valtozasok.megszunt_mappak {
        let Ok(belso) = eltunt.strip_prefix(aktiv) else {
            continue;
        };
        let regi_tartalom = tartalom(regi.iter().find(|mappa| mappa.ut == *eltunt)?);
        let helyek: HashSet<PathBuf> = uj
            .iter()
            .filter(|mappa| valtozasok.uj_mappak.contains(&mappa.ut))
            .filter(|mappa| tartalom(mappa) == regi_tartalom)
            .filter_map(|mappa| eleje(&mappa.ut, belso))
            .collect();
        kozos = Some(match kozos {
            Some(eddigi) => eddigi.intersection(&helyek).cloned().collect(),
            None => helyek,
        });
    }
    let mut helyek = kozos?.into_iter();
    let elso = helyek.next()?;
    helyek.next().is_none().then_some(elso)
}
/// A `belso` végű útvonal eleje; `None`, ha az útvonal nem így végződik.
fn eleje(ut: &Path, belso: &Path) -> Option<PathBuf> {
    let melyseg = belso.components().count();
    let eleje = ut.ends_with(belso).then(|| ut.ancestors().nth(melyseg));
    eleje.flatten().map(Path::to_path_buf)
}

#[cfg(test)]
mod tesztek {
    use super::*;
    use crate::munkasok::Foto;
    fn mappa(ut: &str, meret: u64) -> Mappa {
        Mappa {
            ut: PathBuf::from(ut),
            nev: ut.to_owned(),
            fotok: vec![Foto {
                ut: Path::new(ut).join("a.jpg"),
                meret,
                mtime_ns: 1,
            }],
        }
    }
    fn uj_helye(aktiv: &str, regi: &[Mappa], uj: &[Mappa]) -> Option<PathBuf> {
        let utak = |mappak: &[Mappa]| mappak.iter().map(|m| m.ut.clone()).collect();
        let valtozasok = Valtozasok {
            megszunt_mappak: utak(regi),
            uj_mappak: utak(uj),
            ..Default::default()
        };
        atnevezett_ut(Path::new(aktiv), &valtozasok, regi, uj)
    }
    #[test]
    fn egyertelmu_atnevezesnel_az_uj_hely_adodik_660() {
        let regi = [mappa("t/A/B", 1), mappa("t/A/C/D", 2)];
        let uj = [mappa("t/Z/B", 1), mappa("t/Z/C/D", 2)];
        assert_eq!(uj_helye("t/A", &regi, &uj), Some(PathBuf::from("t/Z")));
    }
    #[test]
    fn ket_egyforma_jelolt_kozul_egyiket_sem_valasztja_660() {
        let regi = [mappa("t/A", 1)];
        let uj = [mappa("t/Y", 1), mappa("t/Z", 1)];
        assert_eq!(uj_helye("t/A", &regi, &uj), None);
    }
    #[test]
    fn mas_tartalmu_uj_mappa_nem_atnevezes_660() {
        let regi = [mappa("t/A", 1)];
        let uj = [mappa("t/Z", 2)];
        assert_eq!(uj_helye("t/A", &regi, &uj), None);
    }
    #[test]
    fn a_reszben_athelyezett_mappa_nem_atnevezes_660() {
        let regi = [mappa("t/A/B", 1), mappa("t/A/C", 2)];
        let uj = [mappa("t/Y/B", 1), mappa("t/Z/C", 2)];
        assert_eq!(uj_helye("t/A", &regi, &uj), None);
    }
}

#[cfg(test)]
#[path = "oldalsav_aktiv_735_kep_tesztek.rs"]
mod kep_735;
#[cfg(test)]
#[path = "oldalsav_aktiv_735_tesztek.rs"]
mod tesztek_735;
#[cfg(test)]
#[path = "oldalsav_aktiv_735_folytatas_tesztek.rs"]
mod tesztek_735_folytatas;
#[cfg(test)]
#[path = "oldalsav_aktiv_735_zaro_tesztek.rs"]
mod tesztek_735_zaro;

/// A Slint két üres képet nem tekint egyenlőnek, ezért a borító csak akkor számít,
/// ha a sornak van borítója.
pub(super) fn ugyanaz_a_sor(a: &MappaElem, b: &MappaElem) -> bool {
    let MappaElem {
        nev,
        db,
        fajta,
        kategoria,
        gyujtemenyben,
        bezart,
        ut,
        melyseg,
        van_gyerek,
        kibontva,
        olvasatlan,
        elerhetetlen,
        borito,
        van_borito,
        koztes,
        kijelolt,
    } = a;
    *nev == b.nev
        && *db == b.db
        && *fajta == b.fajta
        && *kategoria == b.kategoria
        && *gyujtemenyben == b.gyujtemenyben
        && *bezart == b.bezart
        && *ut == b.ut
        && *melyseg == b.melyseg
        && *van_gyerek == b.van_gyerek
        && *kibontva == b.kibontva
        && *olvasatlan == b.olvasatlan
        && *elerhetetlen == b.elerhetetlen
        && *koztes == b.koztes
        && *kijelolt == b.kijelolt
        && *van_borito == b.van_borito
        && (!van_borito || *borito == b.borito)
}

#[cfg(test)]
mod elerhetetlen_tesztek {
    use std::collections::HashSet;
    use std::path::Path;
    use std::time::{Duration, Instant};

    use slint::platform::{Key, WindowEvent};
    use slint::{ComponentHandle, LogicalPosition, Model, PhysicalSize};

    use super::super::super::mappalista_felulet_tesztek::TesztGyorstar;
    use super::super::super::oldalsav_olvasatlan_felulet_tesztek::kattint_a_sorra;
    use super::super::super::Kezelo;
    use super::super::*;
    use crate::albumok_olvasas::AlbumForras;
    use crate::felulet_generalt::KeresoAllapot;
    use crate::munkasok::figyelt_gyokerek::{fa_beolvas_figyelt_gyokerekkel, feloldott_utvonal};
    use crate::munkasok::{indexbol_megtartott_mappak, ElerhetetlenFigyelo, Eredmeny, INDEX_FAJL};
    use crate::ures_allapot::tesztek::probaablak;
    use crate::HibasavAllapot;

    const SZOVEG: &str = "Ez a mappa jelenleg nem elérhető (például lecsatolt meghajtó vagy hálózati megosztás). A képei az adatbázisban maradnak, a bélyegképek a gyorsítótárból látszanak, de az eredeti fájlok most nem nyithatók meg és nem szerkeszthetők.";

    fn sor(kezelo: &Kezelo, ut: &str) -> Result<(usize, MappaElem), String> {
        let modell = kezelo.oldalsav_lista();
        (0..modell.row_count())
            .find_map(|index| {
                modell
                    .row_data(index)
                    .filter(|elem| elem.ut.as_str() == ut)
                    .map(|elem| (index, elem))
            })
            .ok_or_else(|| format!("hiányzó mappasor: {ut}"))
    }

    fn kepes_mappa(ut: &Path) -> Result<(), String> {
        std::fs::create_dir_all(ut).map_err(|hiba| hiba.to_string())?;
        std::fs::write(ut.join("kep-0.jpg"), b"ke").map_err(|hiba| hiba.to_string())
    }

    /// Valódi újraindítás: az első indulás indexel, a nem fő figyelt gyökér eltűnik,
    /// a második indulás bejárása nem találja, az indexből mégis jelölve kerül a listára,
    /// és az indexfrissítés sem törli (#1021).
    #[test]
    fn a_nem_elerheto_mappa_jelolt_kattintasra_tajekoztat_es_visszatereskor_tisztul(
    ) -> Result<(), String> {
        let gyorstar = TesztGyorstar::uj("elerhetetlen-1021")?;
        let helyi = gyorstar.0.join("helyi");
        let kulso = gyorstar.0.join("kulso");
        let kulso_el = gyorstar.0.join("kulso-el");
        let almappa = kulso.join("almappa");
        kepes_mappa(&helyi)?;
        kepes_mappa(&almappa)?;
        // csillag, rejtettség és albumtagság az ini-ben, lecsatolás után is megmarad
        std::fs::write(
            almappa.join(".picasa.ini"),
            "[.album:nyar]\nname=Nyár\ntoken=<redacted>\n[kep-0.jpg]\nstar=yes\nhidden=yes\nalbums=nyar\n",
        )
        .map_err(|hiba| hiba.to_string())?;
        let helyi_ut = feloldott_utvonal(&helyi);
        let almappa_ut = feloldott_utvonal(&almappa);
        let jeloltek = vec![
            helyi_ut.to_string_lossy().into_owned(),
            feloldott_utvonal(&kulso).to_string_lossy().into_owned(),
        ];

        // első indulás: a bejárás és az indexfrissítés rögzíti mindkét mappát
        let elso = fa_beolvas_figyelt_gyokerekkel(&helyi, &jeloltek, &[]);
        assert!(elso.iter().any(|m| m.ut == almappa_ut), "az első bejárás nem találta");
        AlbumForras::uj(&gyorstar.0).olvas(&elso);

        // a külső gyökér leválik: üres csatolási pont marad a helyén, azonos
        // eszközön, a program újraindul
        std::fs::rename(&kulso, &kulso_el).map_err(|hiba| hiba.to_string())?;
        std::fs::create_dir(&kulso).map_err(|hiba| hiba.to_string())?;
        let bejart = fa_beolvas_figyelt_gyokerekkel(&helyi, &jeloltek, &[]);
        assert!(!bejart.iter().any(|m| m.ut == almappa_ut), "a bejárás megtalálta");
        let megtartott = indexbol_megtartott_mappak(&gyorstar.0, &jeloltek, &[], &bejart);
        assert_eq!(megtartott.len(), 1, "az indexből nem a lecsatolt mappa jött vissza");
        assert_eq!(megtartott[0].ut, almappa_ut);
        assert_eq!(megtartott[0].fotok.len(), 1, "a megőrzött mappa képei elvesztek");
        let mut masodik = bejart;
        masodik.extend(megtartott);
        masodik.sort_by(|bal, jobb| bal.ut.cmp(&jobb.ut));

        // a második indulás indexfrissítése nem törli a lecsatolt mappát az indexből
        AlbumForras::uj(&gyorstar.0).olvas(&masodik);
        let index = pr_index::Index::megnyit(&gyorstar.0.join(INDEX_FAJL))
            .map_err(|hiba| hiba.to_string())?;
        let index_sor = index
            .mappak()
            .map_err(|hiba| hiba.to_string())?
            .into_iter()
            .find(|sor| sor.ut == almappa_ut)
            .ok_or_else(|| "a lecsatolt mappa eltűnt az indexből".to_owned())?;
        assert_eq!(index_sor.kep_db, 1, "az indexbeli képszám megváltozott");
        drop(index);

        // a lista jelölve mutatja, a helyi mappa jelöletlen
        let (ablak, app) = probaablak()?;
        ablak.set_size(PhysicalSize::new(1000, 680));
        let mut kezelo =
            Kezelo::teszt_uj_indulo_nelkul(&app, gyorstar.0.clone(), gyorstar.0.clone());
        kezelo.teszt_betolt_figyelo_nelkul(&app, masodik.clone())?;
        let mut figyelo = ElerhetetlenFigyelo::uj();
        let kezdet = Instant::now();
        let lista = figyelo
            .frissites(&masodik, kezdet)
            .ok_or_else(|| "a figyelő első mérése nem küldött üzenetet".to_owned())?;
        assert_eq!(lista, HashSet::from([almappa_ut.clone()]));
        kezelo.egy_eredmeny(&app, Eredmeny::ElerhetetlenMappak(lista));
        let almappa_szoveg = almappa_ut.to_string_lossy().into_owned();
        let helyi_szoveg = helyi_ut.to_string_lossy().into_owned();
        let (almappa_index, almappa_sor) = sor(&kezelo, &almappa_szoveg)?;
        assert!(almappa_sor.elerhetetlen, "a nem elérhető mappa sora nem jelölt");
        assert_eq!(almappa_sor.db, 1, "a nem elérhető mappa képei eltűntek a sorról");
        assert!(!sor(&kezelo, &helyi_szoveg)?.1.elerhetetlen, "elérhető mappa jelölt");

        // valódi kattintásra tájékoztató sáv jelenik meg, a mappa megnyílik
        kattint_a_sorra(&ablak, &app, almappa_index);
        let sav = app.global::<HibasavAllapot>();
        assert_eq!(sav.get_szoveg().as_str(), SZOVEG);
        assert_eq!(sav.get_szoveg(), sav.get_ertesites_szoveg(), "nem tájékoztató színű");
        assert_eq!(app.get_aktiv_mappa(), almappa_index as i32, "a mappa nem nyílt meg");
        // rácsbeli képkattintás és nyílbillentyű nem hozza fel újra a sávot (#1021)
        sav.set_szoveg(Default::default());
        sav.set_ertesites_szoveg(Default::default());
        let kep_id = kezelo.allapot.borrow().fotok.iter().position(|foto| {
            foto.ut.parent() == Some(almappa_ut.as_path())
        }).ok_or_else(|| "a lecsatolt mappa képe nincs a rácsban".to_owned())?;
        app.invoke_kep_kattintas(kep_id as i32, false, false);
        assert!(sav.get_szoveg().is_empty(), "kép kattintására újra megjelent a sáv");
        for esemeny in [WindowEvent::KeyPressed { text: Key::RightArrow.into() },
            WindowEvent::KeyReleased { text: Key::RightArrow.into() }] {
            app.window().dispatch_event(esemeny);
        }
        kezelo.utem(&app);
        assert!(sav.get_szoveg().is_empty(), "nyílbillentyű után újra megjelent a sáv");

        // keresés közben a választás nem szól, ahogy a PicasaPy keresési ága sem
        let (helyi_index, _) = sor(&kezelo, &helyi_szoveg)?;
        kattint_a_sorra(&ablak, &app, helyi_index);
        sav.set_szoveg(Default::default());
        sav.set_ertesites_szoveg(Default::default());
        let kereso = app.global::<KeresoAllapot>();
        kereso.set_szoveg("kep".into());
        kereso.set_mezo_elhagyva(false);
        kattint_a_sorra(&ablak, &app, almappa_index);
        assert!(sav.get_szoveg().is_empty(), "keresés közben is tájékoztató jelent meg");
        kereso.set_szoveg(Default::default());

        // a görgő is léptet és szól: a helyi sorról a következő mappára lép
        let (helyi_index, _) = sor(&kezelo, &helyi_szoveg)?;
        kattint_a_sorra(&ablak, &app, helyi_index);
        sav.set_szoveg(Default::default());
        sav.set_ertesites_szoveg(Default::default());
        let helyzet = LogicalPosition::new(
            60.0,
            app.get_mappafejlec_y() + 33.0 + helyi_index as f32 * 22.0,
        );
        app.window()
            .dispatch_event(WindowEvent::PointerMoved { position: helyzet });
        app.window().dispatch_event(WindowEvent::PointerScrolled {
            position: helyzet,
            delta_x: 0.0,
            delta_y: -60.0,
        });
        slint::platform::update_timers_and_animations();
        assert_eq!(sav.get_szoveg().as_str(), SZOVEG, "a léptetés nem szólt");

        // a gyökér visszatérésekor a következő mérés törli a jelölést
        std::fs::remove_dir(&kulso).map_err(|hiba| hiba.to_string())?;
        std::fs::rename(&kulso_el, &kulso).map_err(|hiba| hiba.to_string())?;
        assert_eq!(
            figyelo.frissites(&masodik, kezdet + Duration::from_secs(9)),
            None,
            "a figyelő tíz másodpercen belül újra mért"
        );
        let lista = figyelo
            .frissites(&masodik, kezdet + Duration::from_secs(10))
            .ok_or_else(|| "visszatérés után nem jött törlés".to_owned())?;
        assert!(lista.is_empty());
        kezelo.egy_eredmeny(&app, Eredmeny::ElerhetetlenMappak(lista));
        assert!(!sor(&kezelo, &almappa_szoveg)?.1.elerhetetlen, "maradt a jelölés");
        assert_eq!(
            figyelo.frissites(&masodik, kezdet + Duration::from_secs(20)),
            None,
            "változatlan listára is üzenet jött"
        );

        // újrainduló figyelő első mérése üres listával is üzen, a jelölés nem ragad be
        let mut uj_figyelo = ElerhetetlenFigyelo::uj();
        assert_eq!(
            uj_figyelo.frissites(&masodik, Instant::now()),
            Some(HashSet::new()),
            "az újrainduló figyelő első mérése nem küldött üres listát"
        );

        sav.set_szoveg(Default::default());
        sav.set_ertesites_szoveg(Default::default());
        let (helyi_index, _) = sor(&kezelo, &helyi_szoveg)?;
        kattint_a_sorra(&ablak, &app, helyi_index);
        assert!(sav.get_szoveg().is_empty(), "elérhető mappánál is tájékoztató jelent meg");
        Ok(())
    }
}
