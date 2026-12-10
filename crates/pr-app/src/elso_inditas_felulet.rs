//! Az első indítás párbeszédének bekötése az ablakba (#410).
//!
//! A döntést és a lemezműveleteket háttérszál végzi (`elso_inditas.rs`); a felület szála csak a
//! kész választ jeleníti meg. A beolvasás a döntés után indul: első indításkor a „Folytatás”
//! mappáival, Esc lenyomására üres képtárral (a kérdés a következő induláskor újra jön).

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, Sender};

use slint::platform::Key;
use slint::{ComponentHandle, SharedString};

use pr_scan::elso_inditas::{
    ElsoInditasValasztas, KIHAGYAS_BEALLITAS_ERTEKE, KIHAGYAS_BEALLITAS_KULCSA,
};

use super::Kezelo;
use crate::beallitas_tar::BeallitasIro;
use crate::elso_inditas::{self, Folytatas, Kerdes, Kornyezet, Parbeszed, Terv};
use crate::mappalista_nezet::TaroltErtek;
use crate::programnev;
use crate::{naplo, AppWindow, ElsoInditasAllapot};

// A feliratok a PicasaPy `InitialScanDialog` fordításai (`picasapy_hu.ts`); a programnevet a
// `programnev::felirat` cseréli.
const CIM: &str = "PicasaPy";
const KERDES: &str = "A PicasaPy készen áll arra, hogy képeket keressen a számítógépen";
const SZUK_FELIRAT: &str = "Keresés csak a Dokumentumok és a Képek mappában, valamint az asztalon";
const SZUK_RESZLET: &str =
    "Akkor válassza ezt az opciót, ha csak ezekben a mappákban tárolja képeit.";
const SZELES_FELIRAT: &str = "Képek keresése a teljes számítógépen";
const SZELES_RESZLET: &str = "Akkor válassza ezt az opciót, ha különböző mappákban tárolja a \
képeket a számítógépen, különösen akkor, ha a képek egynél több meghajtón találhatók.";
const MIGRACIOS_KERDES: &str = "A Picasa egyik régebbi verziója van a számítógépre telepítve. \
Frissíti a meglévő képtárat, vagy újrakeresi a képeket a számítógépen?";
const FRISSITES_FELIRAT: &str = "A meglévő képtár frissítése";
const FRISSITES_RESZLET: &str = "Akkor válassza ezt az opciót, ha a Picasa 1-es verziójában \
kulcsszavakat vagy egyéni albumokat használ, és ezeket a Picasa 3-as verziójában is meg \
szeretné őrizni.";
const UJRA_FELIRAT: &str = "Képek ismételt keresése a saját gépen";
const UJRA_RESZLET: &str = "Akkor válassza ezt az opciót, ha szélesebb körű keresést szeretne \
futtatni a számítógépen, amely a kiterjesztett képadatokra is kiterjed. A művelet megőrzi az \
eddigi szerkesztéseket és elrendezéseket, de nem őrzi meg a kulcsszavakat. A keresés eltarthat \
néhány percig.";
const MEGNYUGTATAS: &str = "Miközben a program képeket keres, soha nem másolja vagy helyezi őket \
új helyre. Az Eszközök menüből elérhető Mappakezelő eszközzel megadhatja, hogy a PicasaPy mely \
mappákat jelenítse meg";
const FOLYTATAS_FELIRAT: &str = "Folytatás";

/// A billentyűzettel bejárható vezérlők száma: a két választás és a gomb.
const VEZERLOK: i32 = 3;

/// A nyitott párbeszéd állapota a felület szálán.
struct Nyitott {
    parbeszed: Parbeszed,
    kerdes: Kerdes,
}

/// A háttérszál és a felület közös csatornájának üzenete.
enum Uzenet {
    Terv(Terv),
    /// A párbeszéd lezárult: ezekkel a mappákkal indulhat a beolvasás.
    Kesz {
        gyokerek: Vec<PathBuf>,
        /// Igaz, ha a felhasználó választott, tehát a kérdés többé nem jön.
        valasztott: bool,
        /// Igaz, ha a mentés után az átvételi ajánlatnak is meg kell nyílnia.
        import_kell: bool,
    },
}

/// Az induláskor futó kérdés: amíg a beolvasás el nem indul, a `Kezelo` tartja.
pub(crate) struct ElsoInditas {
    be: Receiver<Uzenet>,
    gyorstar: PathBuf,
    allapot: Rc<RefCell<Option<Nyitott>>>,
}

fn megjelenit(app: &AppWindow, nyitott: &Nyitott) {
    let ui = app.global::<ElsoInditasAllapot>();
    let szoveg = |s: &str| SharedString::from(programnev::felirat(s));
    let Nyitott { parbeszed, kerdes } = nyitott;
    let [kerdes_szoveg, elso, elso_reszlet, masodik, masodik_reszlet] = if parbeszed.migracios_lepes
    {
        [
            MIGRACIOS_KERDES,
            FRISSITES_FELIRAT,
            FRISSITES_RESZLET,
            UJRA_FELIRAT,
            UJRA_RESZLET,
        ]
    } else {
        [
            KERDES,
            SZUK_FELIRAT,
            SZUK_RESZLET,
            SZELES_FELIRAT,
            SZELES_RESZLET,
        ]
    };
    // a hatókör előre látszik, de a migrációs lépésben nincs
    let hatokor = match (parbeszed.migracios_lepes, parbeszed.szeles) {
        (true, _) => String::new(),
        (false, true) => kerdes.szeles.join("\n"),
        (false, false) => kerdes.szuk.join("\n"),
    };
    ui.set_cim(szoveg(CIM));
    ui.set_kerdes(szoveg(kerdes_szoveg));
    ui.set_elso_felirat(szoveg(elso));
    ui.set_elso_reszlet(szoveg(elso_reszlet));
    ui.set_masodik_felirat(szoveg(masodik));
    ui.set_masodik_reszlet(szoveg(masodik_reszlet));
    ui.set_hatokor(hatokor.into());
    ui.set_megnyugtatas(szoveg(MEGNYUGTATAS));
    ui.set_folytatas_felirat(szoveg(FOLYTATAS_FELIRAT));
    ui.set_szeles(parbeszed.szeles);
    ui.set_nyitva(true);
}

fn zard(app: &AppWindow) {
    let ui = app.global::<ElsoInditasAllapot>();
    ui.set_nyitva(false);
    ui.set_fokusz(-1);
}

fn valaszd(app: &AppWindow, allapot: &RefCell<Option<Nyitott>>, szeles: bool) {
    if let Some(nyitott) = allapot.borrow_mut().as_mut() {
        nyitott.parbeszed = Parbeszed {
            szeles,
            ..nyitott.parbeszed
        };
        megjelenit(app, nyitott);
    }
}

/// A „meglévő képtár frissítése” választás után a Picasa-átvétel kérése: a PicasaPy
/// `MainWindowDialogStack.qml` migrációs ága az `InitialScanDialog` bezárása után
/// `discoveryController.openImportDialog()`-gal nyitja az átvételi ajánlatot, a PicaRustban ez a
/// #333 `picasa-offer-requested` visszahívása. A feltételt (`import_kell`) a
/// [`Parbeszed::folytat`] adja, és tesztek rögzítik.
fn kerd_picasa_atvetelt(app: &AppWindow) {
    app.invoke_picasa_offer_requested();
}

/// A „Folytatás”: a következő lépés, vagy bezárás és a választott mappák mentése háttérszálon.
fn folytasd(
    app: &AppWindow,
    allapot: &RefCell<Option<Nyitott>>,
    gyorstar: &Path,
    ki: &Sender<Uzenet>,
) {
    let mut hely = allapot.borrow_mut();
    let Some(mut nyitott) = hely.take() else {
        return;
    };
    match nyitott.parbeszed.folytat() {
        Folytatas::Nyitva(kovetkezo) => {
            nyitott.parbeszed = kovetkezo;
            megjelenit(app, &nyitott);
            *hely = Some(nyitott);
        }
        Folytatas::Alkalmaz {
            valasztas,
            import_kell,
        } => {
            zard(app);
            let mappak = match valasztas {
                ElsoInditasValasztas::Szuku => nyitott.kerdes.szuk,
                ElsoInditasValasztas::Szeles => nyitott.kerdes.szeles,
            };
            mentsd_hatterben(gyorstar.to_path_buf(), mappak, import_kell, ki.clone());
        }
    }
}

fn mentsd_hatterben(gyorstar: PathBuf, mappak: Vec<String>, import_kell: bool, ki: Sender<Uzenet>) {
    std::thread::spawn(move || {
        let (gyokerek, valasztott) = match elso_inditas::alkalmaz(&gyorstar, &mappak) {
            Ok(gyokerek) => (gyokerek, true),
            Err(hiba) => {
                // a beolvasás ettől még indul; a kérdés a következő induláskor újra jön
                naplo(&hiba);
                (mappak.into_iter().map(PathBuf::from).collect(), false)
            }
        };
        // ha a program közben bezárult, nincs kinek küldeni
        let _ = ki.send(Uzenet::Kesz {
            gyokerek,
            valasztott,
            import_kell,
        });
    });
}

fn billentyu(
    app: &AppWindow,
    allapot: &RefCell<Option<Nyitott>>,
    gyorstar: &Path,
    ki: &Sender<Uzenet>,
    (szoveg, shift): (&str, bool),
) {
    let ui = app.global::<ElsoInditasAllapot>();
    let kulcs = |k: Key| szoveg == SharedString::from(k).as_str();
    if kulcs(Key::Escape) {
        // PicasaPy `closePolicy: Popup.CloseOnEscape`: a bezárás nem vesz fel mappát, nem menti a
        // kihagyást és nem kér átvételt; a program az üres képtárral fut tovább
        if allapot.borrow_mut().take().is_some() {
            zard(app);
            let _ = ki.send(Uzenet::Kesz {
                gyokerek: Vec::new(),
                valasztott: false,
                import_kell: false,
            });
        }
    } else if kulcs(Key::Backtab) || (kulcs(Key::Tab) && shift) {
        let elozo = ui.get_fokusz().max(0) + VEZERLOK - 1;
        ui.set_fokusz(elozo % VEZERLOK);
    } else if kulcs(Key::Tab) {
        ui.set_fokusz((ui.get_fokusz() + 1) % VEZERLOK);
    } else if szoveg == " " {
        match ui.get_fokusz() {
            0 => valaszd(app, allapot, false),
            1 => valaszd(app, allapot, true),
            2 => folytasd(app, allapot, gyorstar, ki),
            _ => {}
        }
    }
}

impl ElsoInditas {
    /// Háttérszálon felméri a gépet, és beköti a párbeszéd eseményeit.
    fn indit(
        app: &AppWindow,
        gyorstar: PathBuf,
        parancssori_gyoker: Option<PathBuf>,
        kornyezet: impl FnOnce() -> Kornyezet + Send + 'static,
    ) -> Self {
        let (ki, be) = mpsc::channel();
        let allapot = Rc::new(RefCell::new(None));
        let ui = app.global::<ElsoInditasAllapot>();

        let (gyenge, a) = (app.as_weak(), Rc::clone(&allapot));
        ui.on_valasztas(move |szeles| {
            if let Some(app) = gyenge.upgrade() {
                valaszd(&app, &a, szeles);
            }
        });
        let (gyenge, a) = (app.as_weak(), Rc::clone(&allapot));
        let (mappa, kuldo) = (gyorstar.clone(), ki.clone());
        ui.on_folytatas(move || {
            if let Some(app) = gyenge.upgrade() {
                folytasd(&app, &a, &mappa, &kuldo);
            }
        });
        let (gyenge, a) = (app.as_weak(), Rc::clone(&allapot));
        let (mappa, kuldo) = (gyorstar.clone(), ki.clone());
        ui.on_billentyu(move |szoveg, shift| {
            if let Some(app) = gyenge.upgrade() {
                billentyu(&app, &a, &mappa, &kuldo, (szoveg.as_str(), shift));
            }
        });

        let (mappa, kuldo) = (gyorstar.clone(), ki.clone());
        std::thread::spawn(move || {
            let terv =
                elso_inditas::indulasi_terv(&mappa, parancssori_gyoker.as_deref(), kornyezet);
            let _ = kuldo.send(Uzenet::Terv(terv));
        });
        Self {
            be,
            gyorstar,
            allapot,
        }
    }
}

impl Kezelo {
    /// Az induló beolvasás: létező parancssori gyökérrel azonnal, különben a figyelt mappákkal,
    /// első indításkor a párbeszéd után (PicasaPy `_resolve_roots` és `openIfNeeded`). A PicasaPy
    /// is csak a létező, parancssorban kapott mappát veszi gyökérnek, így csak mellette hamis a
    /// `needs_initial_scan`; a nem létezőt figyelmen kívül hagyja. A létezés lemezművelet, ezért a
    /// döntés a háttérszálon születik.
    pub(crate) fn indulj(
        &mut self,
        app: &AppWindow,
        gyorstar: &Path,
        parancssori_gyoker: Option<PathBuf>,
        kornyezet: impl FnOnce() -> Kornyezet + Send + 'static,
    ) {
        self.elso_inditas = Some(ElsoInditas::indit(
            app,
            gyorstar.to_path_buf(),
            parancssori_gyoker,
            kornyezet,
        ));
    }

    /// A kérdés háttérválaszai; a beolvasás elindulásakor a kérdés állapota megszűnik.
    pub(super) fn elso_inditas_utem(&mut self, app: &AppWindow) {
        let Some(kerdes) = &self.elso_inditas else {
            return;
        };
        let Ok(uzenet) = kerdes.be.try_recv() else {
            return;
        };
        let (gyokerek, valasztott, csak_gyoker, import_kell) = match uzenet {
            Uzenet::Terv(Terv::Kerdezz(tartalom)) => {
                let nyitott = Nyitott {
                    parbeszed: Parbeszed::uj(tartalom.migracio),
                    kerdes: tartalom,
                };
                megjelenit(app, &nyitott);
                *kerdes.allapot.borrow_mut() = Some(nyitott);
                return;
            }
            Uzenet::Terv(Terv::Indulj(gyokerek)) => (gyokerek, false, false, false),
            Uzenet::Terv(Terv::Parancssor(gyoker)) => (vec![gyoker], false, true, false),
            Uzenet::Kesz {
                gyokerek,
                valasztott,
                import_kell,
            } => (gyokerek, valasztott, false, import_kell),
        };
        let gyorstar = kerdes.gyorstar.clone();
        self.elso_inditas = None;
        if valasztott {
            self.jegyezd_meg_a_valasztast();
        }
        self.olvasd_be(&gyorstar, &gyokerek, csak_gyoker);
        // a választás mentése már lezárult (PicasaPy: `applyInitialScan`, majd `importRequested`);
        // hibás mentésnél is megnyílik, mert a PicasaPy sem különbözteti meg
        if import_kell {
            kerd_picasa_atvetelt(app);
        }
    }

    /// A kérdés többé nem jön (PicasaPy: `startup/skipinitialscan`). A beállításokat egyetlen
    /// háttérszál írja, ezért itt is azon át megy.
    fn jegyezd_meg_a_valasztast(&self) {
        let iro: Option<Rc<BeallitasIro>> = self.oldalsav_kezelo.borrow().iro.clone();
        if let Some(iro) = iro {
            iro.ment(vec![(
                KIHAGYAS_BEALLITAS_KULCSA,
                TaroltErtek::Szoveg(KIHAGYAS_BEALLITAS_ERTEKE.to_owned()),
            )]);
        }
    }
}

#[cfg(test)]
#[path = "elso_inditas_felulet_tesztek.rs"]
mod tesztek;
