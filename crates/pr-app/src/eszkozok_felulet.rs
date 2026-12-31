//! Az Eszközök menü keresési eredmények mentése albumként tétele (#1002, PicasaPy `saveSearchAsAlbum`, `saveSearchConfirm`). A Fotómegjelenítő beállítása tétele szürke marad, amíg a két jelölő hatása nincs bekötve. Az albumírás háttérszálon megy, a felület szála nem nyúl lemezhez.
use crate::felulet_generalt::{EszkozokAllapot, KeresoAllapot};
use crate::keptalca::felulet::album::{tagokat_ir, AlbumDef, Definicio};
use crate::mappa_muveletek::IroSzalak;
use crate::racsmodell::Allapot;
use crate::{AppWindow, HibasavAllapot};
use slint::{ComponentHandle, Timer, TimerMode};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;
/// E fölött kérdez vissza a mentés (PicasaPy `saveSearchConfirm` küszöbe).
const KERDESES_KUSZOB: usize = 1000;
struct Bekotes {
    allapot: Rc<RefCell<Allapot>>,
    /// A megerősítésre váró mentés neve; a találatokat a megerősítés rögzíti.
    varo: RefCell<Option<String>>,
    /// A közös, sorrendtartó író: az albumírás a többi írással egy sorban fut, a kilépés megvárja.
    /// A másolat eldobása nem várja be az írásokat a felület szálán, az eredeti példány várja be.
    irok: RefCell<std::mem::ManuallyDrop<IroSzalak>>,
    album_kesz_ki: Sender<(String, Vec<PathBuf>, Result<(), String>)>,
    album_kesz: Receiver<(String, Vec<PathBuf>, Result<(), String>)>,
    ido: Timer,
}
thread_local! {
    /// A látszó találatok száma a menü engedélye miatt, szálanként külön.
    static TALALAT_DB: Cell<i32> = const { Cell::new(0) };
    /// Saját album írásaink száma; csak a saját vég csökkenti.
    static SAJAT_IRAS: Cell<usize> = const { Cell::new(0) };
    /// Igaz, amíg keresésre válasz várunk: a régi rács addig nem menthető.
    static VALASZRA_VAR: Cell<bool> = const { Cell::new(false) };
}
pub(crate) fn kereses_talalat_db() -> i32 {
    TALALAT_DB.with(Cell::get)
}
pub(crate) fn sajat_iras_fut() -> bool {
    SAJAT_IRAS.with(Cell::get) > 0
}
/// Minden keresést küldő út ezt hívja: a régi rács a válaszig nem menthető.
pub(crate) fn kereses_valaszra_var(var: bool) {
    VALASZRA_VAR.with(|jelzo| jelzo.set(var));
}
/// A keresés kezelője írja: a rács a legutóbbi keresés és szűrő válaszát mutatja-e. A mentés
/// tétele csak a megválaszolt keresést és szűrőt mentheti.
pub(crate) fn kereses_megvalaszolva(app: &AppWindow, igen: bool) {
    let eszkozok = app.global::<EszkozokAllapot>();
    eszkozok.set_kereses_megvalaszolva(igen);
    if !igen {
        // az előző keresés találatszáma nem élhet tovább: a válasz utáni ütem számolja újra
        eszkozok.set_kereses_talalat_db(0);
        TALALAT_DB.with(|db| db.set(0));
    }
}
/// A keresés mentésének saját vége: token, képek és az írás eredménye.
pub(crate) struct MentettKeresesKesz {
    pub(crate) utak: Vec<PathBuf>,
    pub(crate) eredmeny: Result<(), String>,
}
/// A megérkezett saját végek kivétele; a számláló csak itt csökken.
pub(crate) fn mentett_kereses_kesz() -> Vec<MentettKeresesKesz> {
    BEKOTES.with(|bekotes| {
        let bekotes = bekotes.borrow();
        let Some(b) = bekotes.as_ref() else {
            return Vec::new();
        };
        let mut keszek = Vec::new();
        while let Ok((token, utak, eredmeny)) = b.album_kesz.try_recv() {
            SAJAT_IRAS.with(|db| db.set(db.get().saturating_sub(1)));
            let _ = token;
            keszek.push(MentettKeresesKesz { utak, eredmeny });
        }
        keszek
    })
}
thread_local! {
    static BEKOTES: RefCell<Option<Bekotes>> = const { RefCell::new(None) };
}
/// Élő szöveges keresés-e (a PicasaPy `search` és `search-folder` nézetének megfelelője): az elhagyott mezőszöveg és a szűrőgomb önmagában nem az.
fn kereses_szovege(app: &AppWindow) -> Option<String> {
    let mezo = app.global::<KeresoAllapot>();
    let szoveg = mezo.get_szoveg().trim().to_owned();
    // a másodpéldány-nézet nem menthető, és csak a megválaszolt keresés menthető: a
    // jelzőt a keresés kezelője írja, szöveg- és szűrőváltáskor is, így a régi
    // találat nem kerülhet az új névvel vagy új szűrővel albumba
    let megvalaszolva = app.global::<EszkozokAllapot>().get_kereses_megvalaszolva();
    (!mezo.get_mezo_elhagyva()
        && !mezo.get_dupe_aktiv()
        && !szoveg.is_empty()
        && megvalaszolva
        && !VALASZRA_VAR.with(Cell::get))
    .then_some(szoveg)
}
/// A rácsban látszó találatok útjai, a látott sorrendben. A rejtett és a zárt gyűjtemény képe nem látszik, ezért albumba sem kerül.
fn lathato_utak(allapot: &Allapot) -> Vec<PathBuf> {
    if !allapot.szurt() {
        return Vec::new();
    }
    let mut helyek: Vec<(usize, PathBuf)> = allapot
        .fotok
        .iter()
        .enumerate()
        .filter_map(|(id, foto)| allapot.foto_helye(id).map(|hely| (hely, foto.ut.clone())))
        .collect();
    helyek.sort_by_key(|(hely, _)| *hely);
    helyek.into_iter().map(|(_, ut)| ut).collect()
}
/// Új album tokenje: 32 hex karakter. Ahol van, a rendszer véletlen forrása adja;
/// tartaléka az idő, a folyamat azonosítója és egy számláló keveréke.
fn album_token() -> String {
    let mut bajtok = [0_u8; 16];
    let olvasott = std::fs::File::open("/dev/urandom")
        .and_then(|mut fajl| std::io::Read::read_exact(&mut fajl, &mut bajtok))
        .is_ok();
    if !olvasott {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |ido| ido.as_nanos());
        static SZAMLALO: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let sorszam = SZAMLALO.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        bajtok = (nanos
            ^ u128::from(std::process::id()) << 64
            ^ u128::from(sorszam.wrapping_mul(0x9e37_79b9_7f4a_7c15)))
        .to_be_bytes();
    }
    bajtok.iter().map(|b| format!("{b:02x}")).collect()
}
/// Az album kiírása háttérszálon; a definíció minden érintett mappa `.picasa.ini` fájljába bekerül, a tagsággal együtt, mint a PicasaPyban.
fn albumot_ir(nev: String, utak: Vec<PathBuf>) {
    // a fogadó oldal nem cserélődik: gyors második mentés sem nyeli el az első végét
    BEKOTES.with(|bekotes| {
        let bekotes = bekotes.borrow();
        let Some(b) = bekotes.as_ref() else { return };
        let ki = b.album_kesz_ki.clone();
        SAJAT_IRAS.with(|db| db.set(db.get() + 1));
        b.irok.borrow_mut().sorban(move || {
            let token = album_token();
            let def = AlbumDef {
                nev,
                datum: String::new(),
                hely: String::new(),
                leiras: String::new(),
                zene: None,
            };
            let eredmeny = tagokat_ir(&utak, &token, &Definicio::Uj(def));
            let _ = ki.send((token, utak, eredmeny));
        });
    });
}
/// Ha a mentés nem indulhat el, a PicasaPy üzenete jelenik meg.
fn sikertelen(app: &AppWindow) {
    app.global::<HibasavAllapot>()
        .set_szoveg("A keresési eredményeket nem sikerült albumként menteni.".into());
}
/// A menüpont művelete: 1000 találat felett előbb kérdez, különben csendben létrejön az album, a keresés szövege lesz a neve, és nem nyílik meg.
pub(crate) fn kereses_mentese(app: &AppWindow) {
    // nyitott fájlművelet ablakában nem mentünk; sorban álló írás mellett igen,
    // mint a PicasaPyban, az ini írásokat zár sorosítja (#1002)
    let athelyezes = app.global::<crate::AthelyezesAllapot>();
    if athelyezes.get_nyitva()
        || athelyezes.get_torles_azonnali()
        || athelyezes.get_lap() != crate::AthelyezesLap::Nincs
    {
        return;
    }
    let Some(nev) = kereses_szovege(app) else {
        return sikertelen(app);
    };
    // a küszöb az összes találatot nézi, mint a PicasaPy `searchResultCount`
    // értéke: mappára szűkítve sem csökken
    let (utak, osszes) = BEKOTES.with(|bekotes| {
        bekotes
            .borrow()
            .as_ref()
            .and_then(|b| {
                b.allapot
                    .try_borrow()
                    .ok()
                    .map(|a| (lathato_utak(&a), a.talalat_db()))
            })
            .unwrap_or_default()
    });
    if utak.is_empty() {
        return;
    }
    if utak.len().max(osszes) > KERDESES_KUSZOB {
        BEKOTES.with(|bekotes| {
            if let Some(b) = bekotes.borrow().as_ref() {
                *b.varo.borrow_mut() = Some(nev);
            }
        });
        app.global::<EszkozokAllapot>()
            .set_kereses_mentes_kerdes(true);
    } else {
        albumot_ir(nev, utak);
    }
}
/// A keresés mentésének bekötése.
pub(crate) fn bekot(app: &AppWindow, allapot: Rc<RefCell<Allapot>>, irok: IroSzalak) {
    let (album_kesz_ki, album_kesz) = mpsc::channel();
    BEKOTES.with(|bekotes| {
        *bekotes.borrow_mut() = Some(Bekotes {
            allapot,
            varo: RefCell::new(None),
            irok: RefCell::new(std::mem::ManuallyDrop::new(irok)),
            album_kesz_ki,
            album_kesz,
            ido: Timer::default(),
        });
    });
    let allapot = app.global::<EszkozokAllapot>();
    let gyenge = app.as_weak();
    allapot.on_kereses_mentes_valasz(move |igen| {
        let Some(app) = gyenge.upgrade() else { return };
        app.global::<EszkozokAllapot>()
            .set_kereses_mentes_kerdes(false);
        let varo = BEKOTES.with(|b| b.borrow().as_ref().and_then(|b| b.varo.borrow_mut().take()));
        if igen {
            // a találatok a megerősítés után kerülnek albumba; ha a keresés közben megváltozott
            // vagy épp újrafut, album nem készül, és ezt a program meg is mondja
            let nev = varo.filter(|nev| kereses_szovege(&app).as_ref() == Some(nev));
            let utak = BEKOTES.with(|b| {
                b.borrow()
                    .as_ref()
                    .and_then(|b| b.allapot.try_borrow().ok().map(|a| lathato_utak(&a)))
                    .unwrap_or_default()
            });
            match nev {
                Some(nev) if !utak.is_empty() => albumot_ir(nev, utak),
                _ => sikertelen(&app),
            }
        }
    });
    // Az ütem: az albumírás vége és a találatszám. Csak memóriát olvas.
    let gyenge = app.as_weak();
    BEKOTES.with(|bekotes| {
        if let Some(b) = bekotes.borrow().as_ref() {
            b.ido
                .start(TimerMode::Repeated, Duration::from_millis(100), move || {
                    let Some(app) = gyenge.upgrade() else { return };
                    utem(&app);
                });
        }
    });
}
fn utem(app: &AppWindow) {
    let eszkozok = app.global::<EszkozokAllapot>();
    BEKOTES.with(|bekotes| {
        let bekotes = bekotes.borrow();
        let Some(b) = bekotes.as_ref() else { return };
        // a saját vég a kezelő ütemében dolgozódik fel MentettKeresesKesz eseményként
        let szoveg = kereses_szovege(app).unwrap_or_default();
        // a tétel engedélye csak a nézettől és a találat számától függ, sorban álló
        // írástól nem, mint a PicasaPy saját feltétele
        let db = if !szoveg.is_empty() {
            b.allapot
                .try_borrow()
                .map(|a| if a.szurt() { a.lathato_db() } else { 0 })
                .unwrap_or(0)
        } else {
            0
        };
        let db = i32::try_from(db).unwrap_or(i32::MAX);
        TALALAT_DB.with(|talalat| talalat.set(db));
        if eszkozok.get_kereses_talalat_db() != db {
            eszkozok.set_kereses_talalat_db(db);
        }
    });
}
/// A mentés saját vége a kezelő ütemében: a várakozási jelzőt csak ez törli,
/// más írás vége nem. Az album a mappák újra olvasásával jelenik meg, mert az
/// új token sora a memóriabeli albumlistában még nem létezik.
pub(crate) fn mentes_vege(kezelo: &mut super::Kezelo, app: &AppWindow) {
    for kesz in mentett_kereses_kesz() {
        kezelo.eszkozok_mentese_kesz();
        if kesz.eredmeny.is_err() {
            sikertelen(app);
        }
        kezelo.talca_mappak_ujraolvasasa(&kesz.utak);
    }
}
