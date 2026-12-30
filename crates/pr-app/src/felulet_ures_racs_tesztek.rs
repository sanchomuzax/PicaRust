//! A rács üres állapota a valódi `Kezelo`-n: háttérüzenetek, időzítőütemek és figyelőszál.

use std::sync::mpsc::RecvTimeoutError;

use super::*;
use crate::munkasok::InduloAdat;
use crate::ures_allapot::tesztek::probaablak;
use crate::ures_allapot::{OlvasasJelzo, OLVASAS_KUSZOB};

const VARAKOZAS: Duration = Duration::from_secs(15);

struct Proba {
    kezelo: Kezelo,
    app: AppWindow,
    _arc_be: Receiver<Foto>,
}

/// Nem létező képtár: a valódi mappafigyelő itt nem talál változást.
fn gyoker() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("nincs-ilyen-keptar")
}

fn mappa(sorszam: usize, kep_db: usize) -> Mappa {
    let ut = gyoker().join(format!("album-{sorszam}"));
    Mappa {
        nev: format!("album-{sorszam}"),
        fotok: (0..kep_db)
            .map(|kep| Foto {
                ut: ut.join(format!("{kep}.jpg")),
                meret: 1,
                mtime_ns: 0,
            })
            .collect(),
        ut,
    }
}

/// A mappafigyelő üzenete arról, hogy a képtár `regi` állapotból `uj` lett.
fn valtozas(regi: &[Mappa], uj: Vec<Mappa>) -> Eredmeny {
    Eredmeny::Valtozasok {
        valtozasok: pr_scan::kulonbseg(regi, &uj),
        mappak: uj,
    }
}

/// A valódi figyelőszál egyetlen lépéssel, amely a teszt engedélyéig "olvas".
/// Az első csatorna a lépés kezdetét jelzi, és a szál végén bezárul.
fn lassu_figyelo(
    mut lepes_vege: impl FnMut() + Send + 'static,
) -> (Arc<OlvasasJelzo>, Receiver<()>, Sender<()>) {
    let (elindult_ki, elindult_be) = mpsc::channel();
    let (folytasd_ki, folytasd_be) = mpsc::channel::<()>();
    let jelzo = munkasok::indit_figyeloszalat(move || {
        elindult_ki.send(()).ok()?;
        folytasd_be.recv().ok()?;
        lepes_vege();
        None
    });
    (jelzo, elindult_be, folytasd_ki)
}

impl Proba {
    fn uj() -> Result<Self, String> {
        let (_, app) = probaablak()?;
        let munkak = Arc::new(Sorban::uj());
        let (eredmeny_ki, be) = mpsc::channel();
        let (felulet_ki, felulet_be) = mpsc::channel();
        let (arc_ki, arc_be) = mpsc::channel();
        let allapot = Rc::new(RefCell::new(Allapot::uj(KEZDO_OSZLOP, Arc::clone(&munkak))));
        let modell = Rc::new(RacsModell::uj(Rc::clone(&allapot)));
        let kereses = KeresesKezelo::uj(&app, Rc::clone(&allapot), Rc::clone(&modell));
        let diavetites = crate::diavetites_felulet::bekot(&app, &allapot, None, &eredmeny_ki);
        let importalas = importalas_felulet::ImportalasKezelo::ures(
            &allapot,
            &Rc::new(RefCell::default()),
            &felulet_ki,
        );
        let kezelo = Kezelo {
            importalas,
            rejtett_jelszo: Rc::default(),
            rejtett_parbeszed: None,
            jelszoajanlat_beallitas: None,
            rejtett_beallitas_betoltve: true,
            modell,
            allapot,
            oldalsav_kezelo: Rc::default(),
            be,
            tulajdonsag: crate::tulajdonsag_felulet::TulajdonsagFelulet::uj(
                crate::tulajdonsag_munkas::TulajdonsagMunkas::indit(eredmeny_ki.clone()),
            ),
            eredmeny_ki: eredmeny_ki.clone(),
            munkak,
            gyoker: gyoker(),
            gyorsinditas: Default::default(),
            gyorstar: None,
            elso_inditas: None,
            csak_gyoker: false,
            indulo: InduloAllapot::default(),
            mappa_sor: VecDeque::new(),
            racs_sorrend: Default::default(),
            arc_ki,
            arc_szamlalo: Arc::default(),
            sav: Default::default(),
            kijeloles: Kijeloles::uj(),
            felulet_ki,
            felulet_be,
            figyelot_indito_mappak: None,
            figyelo_ismert_almappak: HashSet::new(),
            figyelo_olvasas: Arc::default(),
            kizaras: None,
            kereses: Rc::new(RefCell::new(kereses)),
            diavetites,
            leiras_iro: munkasok::LeirasIro::indit(eredmeny_ki),
            szerkeszto: Rc::new(RefCell::new(crate::szerkeszto::Szerkeszto::default())),
            szerkeszto_munkas: None,
            meretfigyelo: Default::default(),
            athelyezes: Default::default(),
            duplikatum: crate::duplikatum_felulet::DuplikatumKezelo::uj(&app),
            idobelyeg: crate::felulet::idobelyeg_felulet::IdobelyegKezelo::uj(&app, None),
            serult: Default::default(),
        };
        Ok(Self {
            kezelo,
            app,
            _arc_be: arc_be,
        })
    }

    /// Egy időzítőütem; a visszatérés: látszik-e utána az üzenet.
    fn utem(&mut self) -> bool {
        self.kezelo.utem(&self.app);
        self.app.get_ures_racs_uzenet()
    }

    fn erkezik(&self, eredmeny: Eredmeny) -> Result<(), String> {
        self.kezelo
            .eredmeny_ki
            .send(eredmeny)
            .map_err(|_| "az eredménycsatorna bezárult".to_string())
    }

    fn betoltodik(&self, mappak: Vec<Mappa>) -> Result<(), String> {
        self.erkezik(Eredmeny::Indulo(Ok(InduloAdat {
            mappak,
            arc_kesz_kulcsok: HashSet::new(),
        })))
    }
}

#[test]
fn indulo_beolvasas_kozben_nem_latszik() -> Result<(), String> {
    let mut proba = Proba::uj()?;
    proba.app.set_ures_racs_uzenet(true);

    assert!(!proba.utem());
    Ok(())
}

#[test]
fn ures_sikeres_betoltes_utan_latszik() -> Result<(), String> {
    let mut proba = Proba::uj()?;
    assert!(!proba.utem(), "már a betöltés előtt látszik");

    proba.betoltodik(Vec::new())?;

    assert!(proba.utem());
    Ok(())
}

#[test]
fn sikertelen_betoltes_utan_az_allapotsori_hiba_mellett_latszik() -> Result<(), String> {
    let mut proba = Proba::uj()?;

    proba.erkezik(Eredmeny::Indulo(Err("teszt hiba".to_string())))?;

    assert!(proba.utem());
    proba.kezelo.allapotsor(&proba.app);
    assert_eq!(
        proba.app.get_allapot().as_str(),
        "A képtár betöltése nem sikerült: teszt hiba"
    );
    Ok(())
}

#[test]
fn a_varakozo_mappak_felveteleig_nem_latszik() -> Result<(), String> {
    let mut proba = Proba::uj()?;
    // kép nélküli mappák: a rács végig üres, de egy ütem nem veszi fel mindet
    proba.betoltodik(
        (0..MAX_MAPPANKENTI_UTEM + 8)
            .map(|sorszam| mappa(sorszam, 0))
            .collect(),
    )?;

    assert!(!proba.utem(), "várakozó mappák mellett látszik");
    assert_eq!(proba.kezelo.mappa_sor.len(), 8);
    assert!(proba.utem(), "az utolsó mappa felvétele után sem látszik");
    Ok(())
}

#[test]
fn nem_ures_racson_nem_latszik_es_a_kepek_eltunesekor_megjelenik() -> Result<(), String> {
    let mut proba = Proba::uj()?;
    let kepes = vec![mappa(0, 1)];
    proba.betoltodik(kepes.clone())?;
    proba.app.set_ures_racs_uzenet(true);
    assert!(!proba.utem(), "nem üres rácson látszik");

    proba.erkezik(valtozas(&kepes, Vec::new()))?;
    assert!(proba.utem(), "az utolsó kép törlése után nem látszik");

    proba.erkezik(valtozas(&[], kepes))?;
    assert!(!proba.utem(), "az új kép mellett is látszik");
    Ok(())
}

#[test]
fn a_kezelo_az_elinditott_mappafigyelo_jelzojet_tartja() -> Result<(), String> {
    let mut proba = Proba::uj()?;
    proba.betoltodik(Vec::new())?;
    proba.utem();

    // a másik példány a figyelő száláé: ugyanazt a jelzőt írja, amelyet a felület olvas
    assert_eq!(Arc::strong_count(&proba.kezelo.figyelo_olvasas), 2);
    Ok(())
}

#[test]
fn a_figyelo_olvasasa_kozben_nem_latszik() -> Result<(), String> {
    let mut proba = Proba::uj()?;
    proba.betoltodik(Vec::new())?;
    assert!(proba.utem());
    let (jelzo, olvaso, folytasd) = lassu_figyelo(|| {});
    proba.kezelo.figyelo_olvasas = jelzo;

    olvaso
        .recv_timeout(VARAKOZAS)
        .map_err(|hiba| format!("a figyelő nem kezdett olvasni: {hiba}"))?;
    std::thread::sleep(OLVASAS_KUSZOB);
    assert!(!proba.utem(), "a figyelő olvasása közben látszik");

    folytasd.send(()).map_err(|hiba| hiba.to_string())?;
    assert_eq!(
        olvaso.recv_timeout(VARAKOZAS),
        Err(RecvTimeoutError::Disconnected)
    );
    assert!(!proba.utem(), "az átadás üteme kimaradt");
    assert!(
        proba.utem(),
        "a változás nélküli olvasás után nem tér vissza"
    );
    Ok(())
}

#[test]
fn ures_keptarba_masolt_mappa_lassu_olvasasa_alatt_es_utan_sem_latszik() -> Result<(), String> {
    let mut proba = Proba::uj()?;
    proba.betoltodik(Vec::new())?;
    assert!(proba.utem());
    let ki = proba.kezelo.eredmeny_ki.clone();
    let (jelzo, olvaso, folytasd) = lassu_figyelo(move || {
        let _ = ki.send(valtozas(&[], vec![mappa(0, 3)]));
    });
    proba.kezelo.figyelo_olvasas = jelzo;

    olvaso
        .recv_timeout(VARAKOZAS)
        .map_err(|hiba| format!("a figyelő nem kezdett olvasni: {hiba}"))?;
    std::thread::sleep(OLVASAS_KUSZOB);
    assert!(!proba.utem(), "a másolt mappa olvasása közben látszik");

    folytasd.send(()).map_err(|hiba| hiba.to_string())?;
    assert_eq!(
        olvaso.recv_timeout(VARAKOZAS),
        Err(RecvTimeoutError::Disconnected)
    );
    for utem in 0..3 {
        assert!(!proba.utem(), "a képek megérkezése után látszik: {utem}");
    }
    assert_eq!(proba.kezelo.allapot.borrow().fotok.len(), 3);
    Ok(())
}
