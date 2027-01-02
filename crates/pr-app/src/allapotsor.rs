//! Az alsó állapotsor (#377), a PicasaPy `app/qml/PicasaPy/TrayInfoBar.qml` szerint: fut valami
//! a háttérben, akkor annak a neve; egy kijelölt képnél a kép adatai; különben a kijelölt, illetve
//! a látszó képek darabszáma, dátuma, lemezmérete és címkéi (`app/formatting_status.py`). A
//! képadatokat a háttérszálak küldik az indexből (`Eredmeny::AllapotAdatok`), a sáv csak a
//! memóriából számol.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use pr_index::AllapotAdat;
use slint::{ComponentHandle, SharedString};

use self::hattermunka::{Hatterjelzo, MunkaHelyzet};
use super::Kezelo;
use crate::felulet_generalt::{
    AthelyezesAllapot, DuplikatumAllapot, HibasavAllapot, ImportalasAllapot, KeptalcaAllapot,
    KeresoAllapot,
};
use crate::idobelyeg::NaptariNap;
use crate::munkasok::{AllapotAdatok, Foto};
use crate::racsmodell::Allapot;
use crate::AppWindow;

const MEZO_ELVALASZTO: &str = "   ";
const ELOTAG_JEL: &str = " > ";
const HAROMPONT: &str = "...";
const FEJ_ARANY: f32 = 0.6;

/// A PicasaPy kétlépcsős rövidítése. A mérőt a megjelenített betű adja meg.
fn allapot_roviditese(szoveg: &str, hely: f32, mut szelesseg: impl FnMut(&str) -> f32) -> String {
    if szoveg.is_empty() || hely <= 0.0 {
        return szoveg.to_owned();
    }
    if szelesseg(szoveg) <= hely {
        return szoveg.to_owned();
    }

    let elotag_nelkuli = elotag_nelkuli(szoveg);
    let mut meres = szelesseg;
    if elotag_nelkuli != szoveg && meres(&elotag_nelkuli) <= hely {
        return elotag_nelkuli;
    }
    nev_kozepen_vagva(&elotag_nelkuli, hely, meres)
}

/// Az első mező `mappa > ` előtagja, a dátumban és a címkékben szereplő `>` érintetlen marad.
fn elotag_nelkuli(szoveg: &str) -> String {
    let (nev, farok, elvalaszto) = elso_mezo(szoveg);
    let Some(hely) = nev.find(ELOTAG_JEL) else {
        return szoveg.to_owned();
    };
    format!("{}{}{}", &nev[hely + ELOTAG_JEL.len()..], elvalaszto, farok)
}

/// A név közepét vágja, a jobb oldali mezőket változatlanul hagyja.
fn nev_kozepen_vagva(szoveg: &str, hely: f32, mut szelesseg: impl FnMut(&str) -> f32) -> String {
    let (nev, farok, elvalaszto) = elso_mezo(szoveg);
    let karakterek: Vec<char> = nev.chars().collect();
    if karakterek.len() <= HAROMPONT.len() {
        return szoveg.to_owned();
    }

    let maradek = if elvalaszto.is_empty() {
        String::new()
    } else {
        format!("{elvalaszto}{farok}")
    };
    let maradek_szel = if maradek.is_empty() {
        0.0
    } else {
        szelesseg(&maradek)
    };
    let nev_hely = hely - maradek_szel - szelesseg(HAROMPONT);
    if nev_hely <= 0.0 {
        return format!("{HAROMPONT}{elvalaszto}{farok}");
    }

    let fej_hely = nev_hely * FEJ_ARANY;
    let far_hely = nev_hely - fej_hely;
    let mut fej = String::new();
    for hossz in 1..=karakterek.len() {
        let jelolt: String = karakterek[..hossz].iter().collect();
        if szelesseg(&jelolt) > fej_hely {
            break;
        }
        fej = jelolt;
    }
    let mut far = String::new();
    for hossz in 1..=karakterek.len() - fej.chars().count() {
        let jelolt: String = karakterek[karakterek.len() - hossz..].iter().collect();
        if szelesseg(&jelolt) > far_hely {
            break;
        }
        far = jelolt;
    }

    format!("{fej}{HAROMPONT}{far}{elvalaszto}{farok}")
}

/// Az első mező és az utána következő, változatlan mezősor.
fn elso_mezo(szoveg: &str) -> (&str, &str, &str) {
    szoveg
        .split_once(MEZO_ELVALASZTO)
        .map_or((szoveg, "", ""), |(nev, farok)| {
            (nev, farok, MEZO_ELVALASZTO)
        })
}

/// A valódi állapotsor betűjével mér, majd visszaállítja a rövidített feliratot.
pub(super) fn allapotot_kiirva_rovidit(app: &AppWindow, szoveg: &str) {
    let hely = allapotsor_hely(app);
    let rovid = allapot_roviditese(szoveg, hely, |jelolt| {
        app.set_allapot(jelolt.into());
        app.get_allapot_szoveg_szelesseg()
    });
    app.set_allapot(rovid.into());
}

fn allapotsor_hely(app: &AppWindow) -> f32 {
    let ablak = app.window();
    ablak.size().width as f32 / ablak.scale_factor() - 40.0
}

const HONAPOK: [&str; 12] = [
    "január",
    "február",
    "március",
    "április",
    "május",
    "június",
    "július",
    "augusztus",
    "szeptember",
    "október",
    "november",
    "december",
];

/// A hét napjai hétfőtől.
const NAPNEVEK: [&str; 7] = [
    "hétfő",
    "kedd",
    "szerda",
    "csütörtök",
    "péntek",
    "szombat",
    "vasárnap",
];

/// Egy kép, ahogy az összesítő látja. A dátumok `ÉÉÉÉ-HH-NN` kezdetűek.
#[derive(Clone, Copy)]
struct Tetel<'a> {
    meret: u64,
    felvetel: Option<&'a str>,
    fajlnap: Option<&'a str>,
    kulcsszavak: Option<&'a str>,
    cimkek: &'a [String],
}

/// Egy képhalmaz legkorábbi és legkésőbbi napja.
#[derive(Clone, Copy, Default)]
struct Szelsok<'a>(Option<(&'a str, &'a str)>);

impl<'a> Szelsok<'a> {
    fn bovitve(self, datum: Option<&'a str>) -> Self {
        let Some(datum) = datum.filter(|datum| !datum.is_empty()) else {
            return self;
        };
        let vege = datum.char_indices().nth(10).map_or(datum.len(), |(i, _)| i);
        let nap = datum.get(..vege).unwrap_or(datum);
        Self(Some(self.0.map_or((nap, nap), |(elso, utolso)| {
            (elso.min(nap), utolso.max(nap))
        })))
    }
}

/// A mappafejlécek dátuma (PicasaPy `first_date_text`): a mappa legkorábbi felvételi napja, és
/// csak ha egyetlen képének sincs felvételi ideje, a legkorábbi fájlidő napja.
fn mappa_datumok(adatok: &AllapotAdatok) -> HashMap<PathBuf, String> {
    let mut szelsok = HashMap::<&Path, (Szelsok, Szelsok)>::new();
    for (ut, adat) in adatok {
        let Some(mappa) = Path::new(ut).parent() else {
            continue;
        };
        let (felvetel, fajl) = szelsok.entry(mappa).or_default();
        *felvetel = felvetel.bovitve(adat.felveteli_ido.as_deref());
        *fajl = fajl.bovitve(adat.fajl_ido.as_deref());
    }
    szelsok
        .into_iter()
        .filter_map(|(mappa, (felvetel, fajl))| {
            let (elso, _) = felvetel.0.or(fajl.0)?;
            Some((mappa.to_path_buf(), hosszu_datum(elso)))
        })
        .collect()
}

/// A PicasaPy `status_text` szövege. A felvételi dátumok mindent vagy semmit alapon számítanak:
/// a fájlidő csak akkor, ha a halmazban egyetlen képnek sincs felvételi ideje.
fn szoveg<'a>(tetelek: impl Iterator<Item = Tetel<'a>>) -> String {
    let mut db = 0_usize;
    let mut bajt = 0_u64;
    let mut felvetel = Szelsok::default();
    let mut fajl = Szelsok::default();
    let mut cimkek = BTreeMap::<&str, usize>::new();
    for tetel in tetelek {
        db += 1;
        bajt = bajt.saturating_add(tetel.meret);
        felvetel = felvetel.bovitve(tetel.felvetel);
        fajl = fajl.bovitve(tetel.fajlnap);
        for cimke in kulcsszo_elemek(tetel.kulcsszavak, tetel.cimkek) {
            *cimkek.entry(cimke).or_default() += 1;
        }
    }
    if db == 0 {
        return "0 kép".to_string();
    }
    let meret = meretszoveg(bajt);
    let farok = match felvetel.0.or(fajl.0) {
        None => format!("   {meret} a lemezen"),
        Some((elso, utolso)) => {
            // a két alak között a kiírt dátumok egyezése dönt, mint az eredetiben
            let (elso, utolso) = (hosszu_datum(elso), hosszu_datum(utolso));
            if elso == utolso {
                format!("     {elso}      {meret}/lemez")
            } else {
                format!("     {elso}-{utolso}     {meret} a lemezen")
            }
        }
    };
    format!("{db} kép{farok}{}", cimkeresz(cimkek))
}

/// A Qt magyar hosszú dátuma (`2026. január 2., péntek`); érvénytelen napra üres, mint ott.
fn hosszu_datum(iso: &str) -> String {
    let Some(nap) = naptari_nap(iso) else {
        return String::new();
    };
    let honapnev = HONAPOK.get(usize::from(nap.honap()).saturating_sub(1));
    let napnev = usize::try_from(nap.heti_nap())
        .ok()
        .and_then(|sorszam| NAPNEVEK.get(sorszam));
    format!(
        "{:04}. {} {}., {}",
        nap.ev(),
        honapnev.copied().unwrap_or_default(),
        nap.nap(),
        napnev.copied().unwrap_or_default()
    )
}

fn naptari_nap(iso: &str) -> Option<NaptariNap> {
    let mut reszek = iso.split('-');
    let (ev, honap, nap) = (reszek.next()?, reszek.next()?, reszek.next()?);
    if reszek.next().is_some() || (ev.len(), honap.len(), nap.len()) != (4, 2, 2) {
        return None;
    }
    NaptariNap::uj(ev.parse().ok()?, honap.parse().ok()?, nap.parse().ok()?)
        .filter(|nap| nap.ev() >= 1)
}

/// A PicasaPy `format_size`: bájt és KB egészre, MB-tól egy tizedesre, tizedesvesszővel.
fn meretszoveg(bajt: u64) -> String {
    let mut oszto = 1_u64;
    for (egyseg, tizedes) in [("bájt", 0), ("KB", 0), ("MB", 1), ("GB", 1)] {
        if bajt < oszto * 1024 {
            return egyseggel(bajt, oszto, tizedes, egyseg);
        }
        oszto *= 1024;
    }
    egyseggel(bajt, oszto, 1, "TB")
}

fn egyseggel(bajt: u64, oszto: u64, tizedes: usize, egyseg: &str) -> String {
    let ertek = bajt as f64 / oszto as f64;
    format!("{ertek:.tizedes$} {egyseg}").replace('.', ",")
}

/// A feltételes címkerész: darabszám szerint csökkenő, azon belül név szerinti sorrendben.
fn cimkeresz(cimkek: BTreeMap<&str, usize>) -> String {
    if cimkek.is_empty() {
        return String::new();
    }
    let mut sorrend: Vec<(&str, usize)> = cimkek.into_iter().collect();
    // a stabil rendezés megtartja a térkép név szerinti sorrendjét
    sorrend.sort_by_key(|&(_, db)| std::cmp::Reverse(db));
    let lista: Vec<String> = sorrend
        .iter()
        .map(|(nev, db)| format!("{nev} ({db})"))
        .collect();
    format!("     Címkék: {}", lista.join(", "))
}

/// Az index adata a képhez; amíg nincs, a bejárás mérete, dátum nélkül.
fn tetel<'a>(adat: Option<&'a AllapotAdat>, foto: &Foto) -> Tetel<'a> {
    Tetel {
        meret: adat.map_or(foto.meret, |adat| adat.meret),
        felvetel: adat.and_then(|adat| adat.felveteli_ido.as_deref()),
        fajlnap: adat.and_then(|adat| adat.fajl_ido.as_deref()),
        kulcsszavak: adat.and_then(|adat| adat.kulcsszavak.as_deref()),
        cimkek: adat.map_or(&[], |adat| adat.cimkek.as_slice()),
    }
}

/// A megadott képek összesítő szövege.
pub(super) fn kepek_szovege<'a>(
    adatok: &'a AllapotAdatok,
    fotok: impl IntoIterator<Item = &'a Foto>,
) -> String {
    szoveg(
        fotok
            .into_iter()
            .map(|foto| tetel(adatok.get(foto.ut.as_os_str()), foto)),
    )
}

/// A PicasaPy `trayInfo()` szövege a képtálca tartalmából, a rács kijelölésétől függetlenül.
pub(crate) fn talca_info(fotok: &[(Foto, Option<AllapotAdat>)]) -> String {
    match fotok {
        [] => String::new(),
        [(foto, adat)] => egy_kep_szovege(adat.as_ref(), foto),
        _ => {
            let adatok: AllapotAdatok = fotok
                .iter()
                .filter_map(|(foto, adat)| {
                    adat.clone()
                        .map(|adat| (foto.ut.as_os_str().to_os_string(), adat))
                })
                .collect();
            kepek_szovege(&adatok, fotok.iter().map(|(foto, _)| foto))
        }
    }
}

/// Egyetlen kijelölt kép sora, a PicasaPy `app/formatting_info.py` `photo_info_text`
/// függvénye szerint (hívója a `controller_content_info_mixin.photoInfo`; a `TrayInfoBar.qml`
/// pontosan egy kijelölt képnél ezt írja a `status_text` helyett): név, dátum, tárolt
/// képméret, fájlméret, címkék, három szóközzel elválasztva.
fn egy_kep_szovege(adat: Option<&AllapotAdat>, foto: &Foto) -> String {
    kep_sora(adat, foto, None)
}

/// A PicasaPy `viewerInfo` sora: mappa és név, képmezők, számláló, majd címkék.
fn nezo_sora(adat: Option<&AllapotAdat>, foto: &Foto, sorszam: usize, osszes: usize) -> String {
    let mappa = foto
        .ut
        .parent()
        .and_then(Path::file_name)
        .map_or_else(String::new, |nev| nev.to_string_lossy().into_owned());
    format!(
        "{mappa} > {}",
        kep_sora(adat, foto, Some(format!("({osszes} / {sorszam})")))
    )
}

fn kep_sora(adat: Option<&AllapotAdat>, foto: &Foto, szamlalo: Option<String>) -> String {
    let nev = foto.ut.file_name().unwrap_or(foto.ut.as_os_str());
    let mut reszek = vec![nev.to_string_lossy().into_owned()];
    reszek.extend(adat.and_then(kep_datuma));
    if let Some((Some(szeles), Some(magas))) = adat.map(|adat| (adat.szelesseg, adat.magassag)) {
        if szeles > 0 && magas > 0 {
            reszek.push(format!("{szeles}x{magas} képpont"));
        }
    }
    reszek.push(meretszoveg(adat.map_or(foto.meret, |adat| adat.meret)));
    reszek.extend(szamlalo);
    let cimkek: Vec<&str> = adat
        .map(|adat| kulcsszo_elemek(adat.kulcsszavak.as_deref(), &adat.cimkek).collect())
        .unwrap_or_default();
    if !cimkek.is_empty() {
        reszek.push(format!("Címkék: {}", cimkek.join(", ")));
    }
    reszek.join("   ")
}

/// A PicasaPy `_info_datum` szabálya: a felvételi idő, annak híján a fájlidő. Az érthetetlen
/// felvételi idő nem esik vissza a fájlidőre.
fn kep_datuma(adat: &AllapotAdat) -> Option<String> {
    let felvetel = adat.felveteli_ido.as_deref().filter(|ido| !ido.is_empty());
    match felvetel {
        Some(ido) => pontos_idopont(ido),
        None => adat
            .fajl_ido
            .as_deref()
            .filter(|_| adat.fajl_ido_pozitiv)
            .and_then(pontos_idopont),
    }
}

/// `ÉÉÉÉ-HH-NNTóó:pp:mm` alakú időből `ÉÉÉÉ. HH. NN. ó:pp:mm`; minden más alak `None`.
fn pontos_idopont(ido: &str) -> Option<String> {
    let (datum, napszak) = ido.split_once('T')?;
    let nap = naptari_nap(datum)?;
    let mut reszek = napszak.split(':');
    let ora = ketjegyu(reszek.next()?, 24)?;
    let perc = ketjegyu(reszek.next()?, 60)?;
    let masodperc = ketjegyu(reszek.next()?, 60)?;
    reszek.next().is_none().then(|| {
        format!(
            "{:04}. {:02}. {:02}. {ora}:{perc:02}:{masodperc:02}",
            nap.ev(),
            nap.honap(),
            nap.nap()
        )
    })
}

/// Pontosan két számjegy, a megadott határ alatt.
fn ketjegyu(szoveg: &str, hatar: u8) -> Option<u8> {
    let alakja_jo = szoveg.len() == 2 && szoveg.bytes().all(|jegy| jegy.is_ascii_digit());
    let ertek: u8 = szoveg.parse().ok().filter(|_| alakja_jo)?;
    (ertek < hatar).then_some(ertek)
}

/// A kulcsszólista nem üres, szóközeitől megfosztott nevei.
fn cimke_nevek(lista: &str) -> impl Iterator<Item = &str> {
    lista
        .split(',')
        .map(str::trim)
        .filter(|cimke| !cimke.is_empty())
}

/// Kollázs készítése közbeni várakozó szöveg (`TrayBar.collageWaitText`).
pub(super) const KOLLAZS_VARAKOZAS: &str = "Várakozás a kollázs elkészítésére…";

/// A néző rövid állapotsor-szövege (`viewerInfoShort=true`): név, dátum, felbontás, méret,
/// címkék, a `mappa > ` előtag és az `(összes / aktuális)` számláló nélkül.
pub(super) fn nezo_rovid_szoveg(allapot: &Allapot) -> String {
    allapot
        .nezo_horgony()
        .and_then(|id| allapot.fotok.get(id))
        .map_or_else(String::new, |foto| {
            egy_kep_szovege(allapot.felirat_adatok().get(foto.ut.as_os_str()), foto)
        })
}

/// A kép címkenevei: az elsődleges `kulcsszavak` mezőből, annak híján a `cimkek` vektorból.
fn kulcsszo_elemek<'a>(
    kulcsszavak: Option<&'a str>,
    cimkek: &'a [String],
) -> impl Iterator<Item = &'a str> {
    let kulcsszo_lista = kulcsszavak.into_iter().flat_map(cimke_nevek);
    let vektor_lista = kulcsszavak
        .is_none()
        .then_some(cimkek)
        .into_iter()
        .flatten()
        .flat_map(|cimke| cimke_nevek(cimke));
    kulcsszo_lista.chain(vektor_lista)
}

/// Az állapotsor tartalma a PicasaPy `TrayInfoBar` sorrendjében: egy kijelölt képnél annak
/// adatai, többnél a kijelölés, kijelölés nélkül a teljes látszó nézet összesítése
/// (`controller_photo_list_mixin._show`), nem az aktív mappáé.
fn tartalom(adatok: &AllapotAdatok, allapot: &Allapot, kijelolt: &[usize]) -> String {
    let foto = |id: &usize| allapot.fotok.get(*id);
    match kijelolt {
        [egy] => foto(egy).map_or_else(String::new, |foto| {
            egy_kep_szovege(adatok.get(foto.ut.as_os_str()), foto)
        }),
        [] if allapot.racs_szurt() => {
            let latszo = allapot
                .fotok
                .iter()
                .enumerate()
                .filter(|&(id, _)| allapot.foto_helye(id).is_some())
                .map(|(_, foto)| foto);
            kepek_szovege(adatok, latszo)
        }
        [] => kepek_szovege(adatok, &allapot.fotok),
        _ => kepek_szovege(adatok, kijelolt.iter().filter_map(foto)),
    }
}

/// A néző adatsora. Elrejtett nézett képnél, mint a PicasaPy-ban, a sorszámára lépő képé (#718).
fn nezo_szovege(allapot: &Allapot, id: Option<usize>) -> String {
    id.and_then(|id| {
        let foto = allapot.fotok.get(id)?;
        let sorszam = allapot.foto_helye(id)?.checked_add(1)?;
        let adat = allapot.felirat_adatok().get(foto.ut.as_os_str());
        Some(nezo_sora(adat, foto, sorszam, allapot.lathato_db()))
    })
    .unwrap_or_default()
}

/// A rácsban és a nézőben látható, magasabb elsőbbségű állapotok.
#[derive(Clone, Default)]
pub(super) struct PrioritasSzovegek {
    pub(super) altalanos: Option<String>,
    pub(super) nezo: Option<String>,
}

impl PrioritasSzovegek {
    fn mindketto(szoveg: String) -> Self {
        Self {
            altalanos: Some(szoveg.clone()),
            nezo: Some(szoveg),
        }
    }
}

#[derive(Default)]
pub(super) struct SavAllapot {
    pub(super) prioritas: PrioritasSzovegek,
    nyers_szoveg: Option<String>,
}

/// A néző közvetlen eseményei nem várják meg a következő időzítőütemet.
pub(super) type StatusPrioritas = Rc<RefCell<SavAllapot>>;

/// Egy közös szabály választja ki az ütemezett és az azonnali frissítés feliratát.
fn allapotsor_szovege(
    app: &AppWindow,
    allapot: &Allapot,
    prioritasok: &PrioritasSzovegek,
    kepadatok: impl FnOnce() -> String,
) -> String {
    let prioritas = if app.get_nezo_nyitva() {
        prioritasok.nezo.as_ref()
    } else {
        prioritasok.altalanos.as_ref()
    };
    if let Some(prioritas) = prioritas {
        return prioritas.clone();
    }
    if app.get_kollazs_keszul() {
        return KOLLAZS_VARAKOZAS.to_owned();
    }
    if app.get_nezo_nyitva() && app.get_nezo_rovid_allapot() {
        return nezo_rovid_szoveg(allapot);
    }
    // a nézőn kívül a tálca az elsődleges forrás (PicasaPy `trayInfoText`); üres tálcánál marad a mai
    let talca = app.global::<KeptalcaAllapot>().get_info();
    if !app.get_nezo_nyitva() && !talca.is_empty() {
        return talca.into();
    }
    kepadatok()
}

/// A néző és a lapozás közvetlen eseményei nem várják meg a következő időzítőütemet. A
/// rácsban és a nézőben látszó elsőbbségi feliratot csak az időzítőütem állítja: az azonnali
/// frissítés olvassa, de nem írja át, különben a másik nézet felirata elveszne.
pub(super) fn esemenykori_frissites(
    app: &AppWindow,
    allapot: &Allapot,
    prioritas: &StatusPrioritas,
    kijelolt: &[usize],
) {
    let szoveg = {
        let status = prioritas.borrow();
        allapotsor_szovege(app, allapot, &status.prioritas, || {
            if app.get_nezo_nyitva() {
                nezo_szovege(allapot, allapot.nezo_horgony())
            } else {
                tartalom(allapot.felirat_adatok(), allapot, kijelolt)
            }
        })
    };
    prioritas.borrow_mut().nyers_szoveg = Some(szoveg.clone());
    allapotot_kiirva_rovidit(app, &szoveg);
}

/// A legutóbb kiszámolt tartalom és ami alapján készült. A teljes képtár összesítése sok
/// képnél drága, ezért a felület szálán csak változáskor számolunk újra.
struct Gyorsitott {
    valtozat: u64,
    nezo_nyitva: bool,
    nezo: Option<usize>,
    kijelolt: Vec<usize>,
    szoveg: String,
}

/// A tartalom ennyinként frissül a háttérből érkező változások miatt.
const FRISSITES: Duration = Duration::from_millis(500);

/// A felhasználói bevitel látható nyomai: a rács és az oldalsáv görgetése, a keresőszó.
type Nyom = (f32, f32, SharedString);

/// Az állapotsor gyors reagálású állapotjelzői: kollázs, néző, rövid alak, nézett kép.
type AllapotJelzo = (bool, bool, bool, Option<usize>, SharedString);

/// Az állapotsor saját állapota a kezelőben.
#[derive(Default)]
pub(super) struct Sav {
    jelzo: Hatterjelzo,
    nyom: Option<Nyom>,
    utolso_rajz: Option<Instant>,
    utolso_felirat: Option<String>,
    utolso_jelzo: AllapotJelzo,
    tartalom: RefCell<Option<Gyorsitott>>,
    prioritas: StatusPrioritas,
    utolso_szel: Cell<Option<f32>>,
}

impl Sav {
    fn allapotot_kiirva_rovidit(&self, app: &AppWindow, szoveg: &str) {
        self.prioritas.borrow_mut().nyers_szoveg = Some(szoveg.to_owned());
        allapotot_kiirva_rovidit(app, szoveg);
        self.utolso_szel.set(Some(allapotsor_hely(app)));
    }

    pub(super) fn ujrarovidit(&self, app: &AppWindow) {
        let Some(szoveg) = self.prioritas.borrow().nyers_szoveg.clone() else {
            return;
        };
        allapotot_kiirva_rovidit(app, &szoveg);
        self.utolso_szel.set(Some(allapotsor_hely(app)));
    }

    /// Felhasználói bevitel: a csendben végezhető háttérmunka felirata visszahúzódik.
    pub(super) fn bevitel(&mut self, most: Instant) {
        self.jelzo.bevitel(most);
    }

    pub(super) fn prioritas(&self) -> StatusPrioritas {
        Rc::clone(&self.prioritas)
    }
}

impl Kezelo {
    /// Az időzítő üteme: a bevitel és a háttérmunka követése. A sáv fél másodpercenként, a
    /// munkafelirat változásakor azonnal frissül.
    pub(super) fn allapotsor_utem(&mut self, app: &AppWindow, most: Instant) {
        let nyom = (
            app.get_gorgetes(),
            app.get_oldalsav_gorgetes(),
            app.global::<KeresoAllapot>().get_szoveg(),
        );
        let elozo = self.sav.nyom.replace(nyom.clone());
        if elozo.is_some_and(|elozo| elozo != nyom) {
            self.sav.bevitel(most);
        }
        let helyzet = self.munkahelyzet(app);
        self.sav.jelzo.frissit(helyzet, most);
        app.global::<KeptalcaAllapot>()
            .set_hatter_munka(self.sav.jelzo.sav_latszik());
        let felirat = self.sav.jelzo.felirat();
        let jelzo = (
            app.get_kollazs_keszul(),
            app.get_nezo_nyitva(),
            app.get_nezo_rovid_allapot(),
            self.allapot.borrow().nezo_horgony(),
            app.global::<KeptalcaAllapot>().get_info(),
        );
        let hely = allapotsor_hely(app);
        let meret_valtozott = self
            .sav
            .utolso_szel
            .get()
            .is_some_and(|utolso| utolso != hely);
        let esedekes = self
            .sav
            .utolso_rajz
            .is_none_or(|ido| most.saturating_duration_since(ido) >= FRISSITES);
        if esedekes || felirat != self.sav.utolso_felirat || jelzo != self.sav.utolso_jelzo {
            self.sav.utolso_rajz = Some(most);
            self.sav.utolso_felirat = felirat;
            self.sav.utolso_jelzo = jelzo;
            self.allapotsor(app);
        } else if meret_valtozott {
            self.sav.ujrarovidit(app);
        }
    }

    fn munkahelyzet(&self, app: &AppWindow) -> MunkaHelyzet {
        let arc = &self.arc_szamlalo;
        let import = app.global::<ImportalasAllapot>();
        let hibasav = app.global::<HibasavAllapot>();
        MunkaHelyzet {
            mappak_toltese: self.indulo.kesz && !self.mappa_sor.is_empty(),
            indulo_betoltes: !self.indulo.kesz,
            modositott_mappak: self.kereses.borrow().adatkeres_fuggoben(),
            lathato_belyegkepek: self.allapot.borrow().belyegkepre_var(),
            hatter_belyegkepek: self.munkak.van_hatterben(),
            arckereses: arc.kesz.load(Ordering::SeqCst) < arc.osszes.load(Ordering::SeqCst),
            szinindexeles: self.kereses.borrow().szinindex_fut(),
            szerkesztesi_elonezet: self
                .szerkeszto_munkas
                .as_ref()
                .is_some_and(crate::szerkeszto_munkas::SzerkesztoMunkas::render_fut),
            poszter_keszul: app.global::<crate::PoszterAllapot>().get_keszul(),
            kollazs_keszul: app.get_kollazs_keszul(),
            exportalas: crate::exportalas::export_fut(),
            importalas: import.get_importalas_fut() || import.get_beolvasas_fut(),
            mappa_athelyezes: app.global::<AthelyezesAllapot>().get_mappa_mozog(),
            csoportos_szerkesztes: crate::felulet::csoportos_szerkesztes_felulet::munka_fut(),
            duplikatumkereses: app.global::<DuplikatumAllapot>().get_keres_folyamatban(),
            kep_mentes: hibasav.get_mentes_haladas()
                || hibasav.get_mentes_db() > 0
                || hibasav.get_mentes_eredeti_fut(),
            nezo_nyitva: app.get_nezo_nyitva(),
        }
    }

    pub(super) fn allapot_adatok_erkeztek(
        &mut self,
        app: &AppWindow,
        adatok: Option<AllapotAdatok>,
        kerelmek: usize,
    ) {
        self.kereses.borrow_mut().adatok_megjottek(kerelmek);
        if let Some(adatok) = adatok {
            if !self.kereses.borrow().adatkeres_fuggoben() {
                self.oldalsav_kezelo.borrow_mut().index_frissites_kesz(true);
            }
            let datumok = mappa_datumok(&adatok);
            let mut erintett = BTreeSet::new();
            {
                let mut allapot = self.allapot.borrow_mut();
                erintett.extend(allapot.datumok_beallit(datumok));
                erintett.extend(allapot.felirat_adatok_beallit(adatok));
            }
            // a néző sávja is a friss feliratot mutassa (#610)
            app.global::<crate::KepalairasAllapot>().invoke_frissites(0);
            for sor in erintett {
                self.modell.sor_valtozott(sor);
            }
            self.sav.tartalom.take();
            crate::keptalca::felulet::adatok_frissultek(app);
        }
        self.allapotsor(app);
    }

    pub(super) fn allapotsor(&self, app: &AppWindow) {
        let kereses_hiba = self.kereses.borrow().hibaszoveg();
        let prioritasok = if let Some(szoveg) = self.indulo.allapotszoveg().or(kereses_hiba) {
            PrioritasSzovegek::mindketto(szoveg)
        } else if !self.indulo.kesz {
            PrioritasSzovegek::mindketto("Képtár betöltése...".to_owned())
        } else {
            PrioritasSzovegek {
                altalanos: self.sav.jelzo.felirat(),
                nezo: self.sav.jelzo.nezo_felirat(),
            }
        };
        let allapot = self.allapot.borrow();
        let szoveg = allapotsor_szovege(app, &allapot, &prioritasok, || {
            self.kepadatok_szovege(app, &allapot)
        });
        self.sav.prioritas.borrow_mut().prioritas = prioritasok;
        self.sav.allapotot_kiirva_rovidit(app, &szoveg);
    }

    fn kepadatok_szovege(&self, app: &AppWindow, allapot: &Allapot) -> String {
        let nezo_nyitva = app.get_nezo_nyitva();
        let nezo = nezo_nyitva.then(|| allapot.nezo_horgony()).flatten();
        let kijelolt = self.kijeloles.kijelolt();
        let mut tarolo = self.sav.tartalom.borrow_mut();
        let kesz = tarolo.as_ref().filter(|gyors| {
            gyors.valtozat == allapot.valtozat()
                && gyors.nezo_nyitva == nezo_nyitva
                && gyors.nezo == nezo
                && gyors.kijelolt == kijelolt
        });
        if let Some(gyors) = kesz {
            return gyors.szoveg.clone();
        }
        let szoveg = if app.get_nezo_nyitva() {
            nezo_szovege(allapot, nezo)
        } else {
            tartalom(allapot.felirat_adatok(), allapot, kijelolt)
        };
        *tarolo = Some(Gyorsitott {
            valtozat: allapot.valtozat(),
            nezo_nyitva,
            nezo,
            kijelolt: kijelolt.to_vec(),
            szoveg: szoveg.clone(),
        });
        szoveg
    }

    #[cfg(test)]
    pub(super) fn szinindex_allapotsor_teszthez(&mut self, app: &AppWindow, most: Instant) {
        let helyzet = MunkaHelyzet {
            szinindexeles: true,
            ..MunkaHelyzet::default()
        };
        self.sav.jelzo.frissit(helyzet, most);
        self.sav
            .jelzo
            .frissit(helyzet, most + Duration::from_millis(300));
        self.allapotsor(app);
    }
}

#[path = "hattermunka.rs"]
pub(super) mod hattermunka;

#[cfg(test)]
#[path = "allapotsor_tesztek.rs"]
pub(super) mod tesztek;
