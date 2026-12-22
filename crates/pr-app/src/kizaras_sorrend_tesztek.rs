//! A mentett kizárás és a többi háttérüzenet sorrendje (#535). Az üzeneteket a próba kézzel, a
//! vizsgált sorrendben adja a vezérlőnek, ezért az eredmény nem függ a szálak ütemezésétől.

use std::rc::Rc;
use std::time::{Duration, Instant};

use slint::platform::software_renderer::MinimalSoftwareWindow;
use slint::Model;

use super::super::mappalista_felulet_tesztek::TesztGyorstar;
use super::*;
use crate::mappakezelo_felulet::Valtozas;
use crate::munkasok::figyelt_gyokerek::feloldott_utvonal;
use crate::munkasok::picasa::kizaras_szalak;
use crate::munkasok::{Eredmeny, Foto, InduloAdat};

const HATARIDO: Duration = Duration::from_secs(60);

struct Proba {
    app: AppWindow,
    kezelo: Kezelo,
    gyoker: PathBuf,
    _ablak: Rc<MinimalSoftwareWindow>,
    // utoljára: a mappa a vezérlő megszűnése után törlődik
    gyorstar: TesztGyorstar,
}

impl Proba {
    fn uj(nev: &str) -> Result<Self, String> {
        let gyorstar = TesztGyorstar::uj(nev)?;
        let gyoker = gyorstar.0.join("keptar");
        std::fs::create_dir_all(&gyoker).map_err(|hiba| hiba.to_string())?;
        let gyoker = feloldott_utvonal(&gyoker);
        let (ablak, app) = crate::ures_allapot::tesztek::probaablak()?;
        let kezelo = Kezelo::teszt_uj_indulo_nelkul(&app, gyoker.clone(), gyorstar.0.clone());
        Ok(Self {
            app,
            kezelo,
            gyoker,
            _ablak: ablak,
            gyorstar,
        })
    }

    /// Mappa valódi fájlokkal a képtárban, a bejárás eredményének alakjában.
    fn mappa(&self, nev: &str, kepek: &[&str]) -> Result<Mappa, String> {
        let ut = self.gyoker.join(nev);
        std::fs::create_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
        let fotok = kepek
            .iter()
            .map(|kep| {
                let ut = ut.join(kep);
                std::fs::write(&ut, b"kep").map_err(|hiba| hiba.to_string())?;
                Ok(Foto {
                    ut,
                    meret: 3,
                    mtime_ns: 0,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        Ok(Mappa {
            ut,
            nev: nev.to_owned(),
            fotok,
        })
    }

    fn betolt(&mut self, mappak: Vec<Mappa>) -> Result<(), String> {
        self.kezelo.teszt_betolt_figyelo_nelkul(&self.app, mappak)
    }

    /// A Mappakezelő mentésének üzenete a megadott mappák kizárásával.
    fn kizaras_mentese(&mut self, mappak: &[&str]) {
        let kizart = mappak
            .iter()
            .map(|nev| self.gyoker.join(nev).to_string_lossy().into_owned())
            .collect();
        let figyelt = vec![self.gyoker.to_string_lossy().into_owned()];
        self.kezelo.mappakezelo_valtozas(
            &self.app,
            Valtozas::Beallitasok(figyelt.clone(), kizart, figyelt),
        );
    }

    /// A Mappakezelő mentésének üzenete figyelt (befoglaló) és kizárt mappákkal (#662).
    fn bejegyzesek_mentese(&mut self, figyelt: &[&str], kizart: &[&str]) {
        let utak = |nevek: &[&str]| -> Vec<String> {
            nevek
                .iter()
                .map(|nev| self.gyoker.join(nev).to_string_lossy().into_owned())
                .collect()
        };
        let (figyelt, kizart) = (utak(figyelt), utak(kizart));
        self.kezelo.mappakezelo_valtozas(
            &self.app,
            Valtozas::Beallitasok(figyelt.clone(), kizart, figyelt),
        );
    }

    /// Megvárja a kizárás háttérszálát, aztán feldolgozza az addig beérkezett üzeneteket.
    fn bevar(&mut self) -> Result<(), String> {
        kizaras_szalak::bevar()?;
        self.kezelo.eredmenyek(&self.app);
        Ok(())
    }

    /// Egy bejárás eredményének üzenete a `regi` és az `uj` lista különbségével.
    fn bejaras(&mut self, regi: &[Mappa], uj: Vec<Mappa>) {
        let valtozasok = pr_scan::kulonbseg(regi, &uj);
        self.kezelo.egy_eredmeny(
            &self.app,
            Eredmeny::Valtozasok {
                valtozasok,
                mappak: uj,
            },
        );
    }

    fn racsban(&self, mappa: &str, kep: &str) -> bool {
        let ut = self.gyoker.join(mappa).join(kep);
        self.kezelo
            .allapot
            .borrow()
            .fotok
            .iter()
            .any(|foto| foto.ut == ut)
    }

    fn oldalsavban(&self, mappa: &str) -> bool {
        let ut = self.gyoker.join(mappa).to_string_lossy().into_owned();
        let lista = self.kezelo.oldalsav_lista();
        (0..lista.row_count())
            .filter_map(|sor| lista.row_data(sor))
            .any(|sor| sor.ut.as_str() == ut)
    }

    fn index(&self) -> Result<pr_index::Index, String> {
        pr_index::Index::megnyit(&self.gyorstar.0.join(munkasok::INDEX_FAJL))
            .map_err(|hiba| hiba.to_string())
    }
}

#[test]
fn a_mentes_utan_beolvasott_uj_mappa_megmarad_a_racsban_az_oldalsavban_es_az_indexben(
) -> Result<(), String> {
    let mut p = Proba::uj("sorrend-uj-mappa")?;
    let kizart = p.mappa("kizart", &["kizart-kep.jpg"])?;
    let marado = p.mappa("marado", &["marado-kep.jpg"])?;
    let uj = p.mappa("uj", &["uj-kep.jpg"])?;
    p.index()?
        .frissit(&[kizart.clone(), marado.clone()])
        .map_err(|hiba| hiba.to_string())?;
    p.betolt(vec![kizart, marado])?;
    let gyorstar = p.gyorstar.0.clone();
    p.kezelo.inditsd_a_keresot(&p.app, &gyorstar);

    // a mentés szála ebben a sorrendben küld: előbb a beállítás, aztán a beolvasott mappa
    p.kizaras_mentese(&["kizart"]);
    p.kezelo
        .mappakezelo_valtozas(&p.app, Valtozas::BeolvasottMappak(vec![uj]));
    p.bevar()?;

    assert!(
        !p.racsban("kizart", "kizart-kep.jpg"),
        "a kizárt kép maradt"
    );
    assert!(p.racsban("marado", "marado-kep.jpg"));
    assert!(
        p.racsban("uj", "uj-kep.jpg"),
        "a közben beolvasott mappa eltűnt a rácsból"
    );
    assert!(p.oldalsavban("uj"), "a közben beolvasott mappa eltűnt");
    assert!(!p.oldalsavban("kizart"));

    p.kezelo.keress(&p.app, "kep");
    p.kezelo.varj_keresesre(&p.app, HATARIDO)?;
    let index: Vec<PathBuf> = p
        .index()?
        .keres("kep")
        .map_err(|hiba| hiba.to_string())?
        .into_iter()
        .map(|sor| sor.ut)
        .collect();
    assert!(
        index.contains(&p.gyoker.join("uj").join("uj-kep.jpg")),
        "a közben beolvasott mappa nincs az indexben: {index:?}"
    );
    assert!(!index.contains(&p.gyoker.join("kizart").join("kizart-kep.jpg")));
    Ok(())
}

#[test]
fn a_mentes_elott_indult_bejaras_kesobbi_eredmenye_nem_hozza_vissza_a_kizart_mappat(
) -> Result<(), String> {
    let mut p = Proba::uj("sorrend-elavult-utana")?;
    let kizart = p.mappa("kizart", &["kizart-kep.jpg"])?;
    let marado = p.mappa("marado", &["marado-kep.jpg"])?;
    p.betolt(vec![kizart.clone(), marado.clone()])?;
    p.kizaras_mentese(&["kizart"]);
    p.bevar()?;

    let frissult = p.mappa("marado", &["marado-kep.jpg", "friss-kep.jpg"])?;
    p.bejaras(&[kizart.clone(), marado], vec![kizart, frissult]);

    assert!(
        !p.racsban("kizart", "kizart-kep.jpg"),
        "az elavult eredmény visszahozta a kizárt képet"
    );
    assert!(!p.oldalsavban("kizart"));
    assert!(p.racsban("marado", "friss-kep.jpg"));
    Ok(())
}

#[test]
fn a_mentes_es_a_kizaras_eredmenye_kozott_erkezo_uj_kep_megmarad() -> Result<(), String> {
    let mut p = Proba::uj("sorrend-elavult-elotte")?;
    let kizart = p.mappa("kizart", &["kizart-kep.jpg"])?;
    let marado = p.mappa("marado", &["marado-kep.jpg"])?;
    p.betolt(vec![kizart.clone(), marado.clone()])?;
    p.kizaras_mentese(&["kizart"]);

    let frissult = p.mappa("marado", &["marado-kep.jpg", "friss-kep.jpg"])?;
    p.bejaras(&[kizart.clone(), marado], vec![kizart, frissult]);
    p.bevar()?;

    assert!(!p.racsban("kizart", "kizart-kep.jpg"));
    assert!(
        p.racsban("marado", "friss-kep.jpg"),
        "a kizárás egy régebbi listát tett vissza, az új kép eltűnt"
    );
    Ok(())
}

#[test]
fn a_mentes_utan_erkezo_indulo_beolvasas_nem_mutatja_a_kizart_mappat() -> Result<(), String> {
    let mut p = Proba::uj("sorrend-indulo")?;
    let kizart = p.mappa("kizart", &["kizart-kep.jpg"])?;
    let marado = p.mappa("marado", &["marado-kep.jpg"])?;

    // a felhasználó az induló beolvasás alatt ment; a beolvasás még a régi kizárásokkal indult
    p.kizaras_mentese(&["kizart"]);
    p.bevar()?;
    p.betolt(vec![kizart, marado])?;

    assert!(
        !p.racsban("kizart", "kizart-kep.jpg"),
        "az induló beolvasás megmutatta a kizárt képet"
    );
    assert!(p.racsban("marado", "marado-kep.jpg"));
    Ok(())
}

#[test]
fn a_meg_sorban_allo_mappak_a_kizaras_utan_is_bekerulnek() -> Result<(), String> {
    const DB: usize = 40;
    let mut p = Proba::uj("sorrend-sorban")?;
    let mappak = (0..DB)
        .map(|i| p.mappa(&format!("m{i:02}"), &["kep.jpg"]))
        .collect::<Result<Vec<_>, _>>()?;
    p.kezelo
        .eredmeny_ki
        .send(Eredmeny::Indulo(Ok(InduloAdat {
            mappak,
            arc_kesz_kulcsok: HashSet::new(),
        })))
        .map_err(|hiba| hiba.to_string())?;
    p.kezelo.eredmenyek(&p.app);
    p.kezelo.figyelot_indito_mappak = None;
    p.kezelo.utem(&p.app);
    assert!(
        !p.kezelo.mappa_sor.is_empty(),
        "előfeltétel: a mappák egy része még sorban áll"
    );

    p.kizaras_mentese(&["m00", "m35"]);
    p.bevar()?;
    while !p.kezelo.mappa_sor.is_empty() {
        p.kezelo.utem(&p.app);
    }

    for i in 0..DB {
        assert_eq!(
            p.racsban(&format!("m{i:02}"), "kep.jpg"),
            i != 0 && i != 35,
            "m{i:02} mappa a rácsban"
        );
    }
    assert!(p.oldalsavban("m39"), "a sorban álló mappa eltűnt");
    Ok(())
}

#[test]
fn a_lassu_hatterszal_eredmenyet_a_proba_a_szal_befejezeseig_megvarja() -> Result<(), String> {
    const KESES: Duration = Duration::from_millis(1500);
    let mut p = Proba::uj("sorrend-lassu")?;
    let kizart = p.mappa("kizart", &["kizart-kep.jpg"])?;
    let marado = p.mappa("marado", &["marado-kep.jpg"])?;
    p.betolt(vec![kizart, marado])?;

    // a terhelt gép lassú szálát utánozza: a kizárás szála a késleltetés után küld
    kizaras_szalak::keses_beallit(KESES);
    let inditas = Instant::now();
    p.kizaras_mentese(&["kizart"]);
    p.kezelo.eredmenyek(&p.app);
    assert!(
        p.racsban("kizart", "kizart-kep.jpg"),
        "a rács a szál eredménye nélkül megváltozott"
    );

    p.bevar()?;
    assert!(
        inditas.elapsed() >= KESES,
        "a próba nem várta meg a háttérszál befejezését"
    );
    assert!(
        !p.racsban("kizart", "kizart-kep.jpg"),
        "a kizárt kép maradt"
    );
    assert!(p.racsban("marado", "marado-kep.jpg"));
    Ok(())
}

#[test]
fn a_mindent_kizaro_mentes_megtartja_a_korabbi_allapotot() -> Result<(), String> {
    let mut p = Proba::uj("sorrend-mindent")?;
    let kizart = p.mappa("kizart", &["kizart-kep.jpg"])?;
    p.betolt(vec![kizart])?;

    p.kizaras_mentese(&["kizart"]);
    p.bevar()?;

    assert!(
        p.racsban("kizart", "kizart-kep.jpg"),
        "a mindent kizáró mentés kiürítette a képtárat"
    );
    Ok(())
}

/// A `hivatkozas` mappa a `kizart` mappára mutató link; a képtárban a `marado` mellett áll.
/// Visszaadja a két betöltött mappát.
#[cfg(unix)]
fn linkes_keptar(p: &mut Proba) -> Result<(Mappa, Mappa), String> {
    p.mappa("kizart", &["kizart-kep.jpg"])?;
    let marado = p.mappa("marado", &["marado-kep.jpg"])?;
    let link_ut = p.gyoker.join("hivatkozas");
    std::os::unix::fs::symlink(p.gyoker.join("kizart"), &link_ut)
        .map_err(|hiba| hiba.to_string())?;
    let link = Mappa {
        nev: "hivatkozas".to_owned(),
        fotok: vec![Foto {
            ut: link_ut.join("kizart-kep.jpg"),
            meret: 3,
            mtime_ns: 0,
        }],
        ut: link_ut,
    };
    p.betolt(vec![link.clone(), marado.clone()])?;
    Ok((link, marado))
}

#[cfg(unix)]
#[test]
fn a_linken_at_kizart_mappa_kiesik_es_elavult_eredmennyel_sem_jon_vissza() -> Result<(), String> {
    let mut p = Proba::uj("sorrend-link")?;
    let (link, marado) = linkes_keptar(&mut p)?;

    p.kizaras_mentese(&["kizart"]);
    p.bevar()?;
    assert!(!p.racsban("hivatkozas", "kizart-kep.jpg"));
    assert!(p.racsban("marado", "marado-kep.jpg"));

    p.bejaras(std::slice::from_ref(&marado), vec![link, marado.clone()]);
    assert!(
        !p.racsban("hivatkozas", "kizart-kep.jpg"),
        "az elavult eredmény visszahozta a linken át kizárt képet"
    );
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_keson_erkezo_regi_talalat_nem_irja_felul_az_ujat() -> Result<(), String> {
    let mut p = Proba::uj("sorrend-keson")?;
    let (link, marado) = linkes_keptar(&mut p)?;
    p.kizaras_mentese(&["kizart"]);
    p.bevar()?;

    // egy korábbi mentés (más kizárásokkal) szála csak most ér célba
    let regi = crate::munkasok::picasa::KizartMappak {
        kizart: Vec::new(),
        befoglalo: Vec::new(),
        mappak: HashSet::new(),
    };
    p.kezelo.egy_eredmeny(&p.app, Eredmeny::Kizaras(regi));
    p.bejaras(std::slice::from_ref(&marado), vec![link, marado.clone()]);

    assert!(
        !p.racsban("hivatkozas", "kizart-kep.jpg"),
        "a későn érkező régi találat felülírta az újat"
    );
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_visszavont_kizaras_talalata_nem_rejti_tovabb_a_mappat() -> Result<(), String> {
    let mut p = Proba::uj("sorrend-visszavont")?;
    let (link, marado) = linkes_keptar(&mut p)?;
    p.kizaras_mentese(&["kizart"]);
    p.bevar()?;

    p.kizaras_mentese(&[]);
    p.bejaras(std::slice::from_ref(&marado), vec![link, marado.clone()]);

    assert!(
        p.racsban("hivatkozas", "kizart-kep.jpg"),
        "a visszavont kizárás régi találata továbbra is elrejti a mappát"
    );
    Ok(())
}

/// A közös szabály a mentés után és a figyelő körében is érvényes: a kizárt szülő alatti figyelt
/// mappa a rácsban és az oldalsávban marad, a nem figyelt testvére eltűnik (#662).
#[test]
fn a_kizart_szulo_alatti_figyelt_mappa_a_mentes_es_a_figyelo_kore_utan_is_latszik_662(
) -> Result<(), String> {
    let mut p = Proba::uj("sorrend-662-figyelt")?;
    // a rendszer elválasztójával, hogy az oldalsáv szöveges útja Windowson is egyezzen
    let alatta = |nev: &str| format!("szulo{}{nev}", std::path::MAIN_SEPARATOR);
    let (egyeb_nev, figyelt_nev) = (alatta("egyeb"), alatta("figyelt"));
    let egyeb = p.mappa(&egyeb_nev, &["egyeb-kep.jpg"])?;
    let figyelt = p.mappa(&figyelt_nev, &["figyelt-kep.jpg"])?;
    p.betolt(vec![egyeb.clone(), figyelt.clone()])?;

    p.bejegyzesek_mentese(&[figyelt_nev.as_str()], &["szulo"]);
    p.bevar()?;

    assert!(
        p.racsban(&figyelt_nev, "figyelt-kep.jpg"),
        "a kizárt szülő alatti figyelt mappa képe eltűnt a rácsból"
    );
    assert!(
        p.oldalsavban(&figyelt_nev),
        "a kizárt szülő alatti figyelt mappa eltűnt az oldalsávból"
    );
    assert!(!p.racsban(&egyeb_nev, "egyeb-kep.jpg"));
    assert!(!p.oldalsavban(&egyeb_nev));

    // a figyelő köre: a figyelt mappa új képe megérkezik, a kizárt testvér nem jön vissza
    let bovult = p.mappa(&figyelt_nev, &["figyelt-kep.jpg", "uj-kep.jpg"])?;
    p.bejaras(&[figyelt], vec![egyeb, bovult]);
    assert!(
        p.racsban(&figyelt_nev, "uj-kep.jpg"),
        "a figyelő köre nem hozta a kizárt szülő alatti figyelt mappa új képét"
    );
    assert!(p.oldalsavban(&figyelt_nev));
    assert!(!p.racsban(&egyeb_nev, "egyeb-kep.jpg"));
    assert!(!p.oldalsavban(&egyeb_nev));
    Ok(())
}
