//! A címkelista párbeszéd tesztjei a mért lépéssorokkal.

use super::super::{Cimkelista, Iras, Kimenet};
use super::meres::{self, ListaAllapot, ListaLepes};
use super::{betoltve, konyvtar, szovegek};

fn nyitott(kepek: &[&[&str]], irasvedett: bool) -> Cimkelista {
    let (allapot, _) = betoltve(&[], None, &["r0"], None, &[]);
    Cimkelista::megnyit(allapot, &konyvtar(kepek), irasvedett)
}

fn leptet(parbeszed: &Cimkelista, lepes: &ListaLepes, irasvedett: bool) -> (Cimkelista, Kimenet) {
    let csendes = |uj: Cimkelista| (uj, Kimenet::default());
    match *lepes {
        ListaLepes::Beir(szoveg) => csendes(parbeszed.beirva(szoveg)),
        ListaLepes::Add => parbeszed.hozzaadas(),
        ListaLepes::Enter => parbeszed.enter(),
        ListaLepes::Kijelol(sor) => csendes(parbeszed.kijelolve(sor)),
        ListaLepes::Remove => parbeszed.eltavolitas(),
        ListaLepes::Done => csendes(parbeszed.kesz()),
        ListaLepes::Ujra => csendes(Cimkelista::megnyit(
            parbeszed.gyorscimkek().clone(),
            parbeszed.kepek(),
            irasvedett,
        )),
    }
}

/// A párbeszéd mellett a hívó oldalát is vizsgálja: a kiadott változásokból és írásokból
/// épített tár (`kepek`, `legutobbi`) egyezik a PicasaPy lemezre került állapotával.
fn ellenoriz(
    parbeszed: &Cimkelista,
    vart: &ListaAllapot,
    kepek: &[Vec<String>],
    legutobbi: &[String],
    hol: &str,
) {
    assert_eq!(parbeszed.cimkek().to_vec(), szovegek(vart.cimkek), "{hol}");
    assert_eq!(parbeszed.kijelolt(), vart.kijelolt, "{hol}");
    assert_eq!(parbeszed.mezo(), vart.mezo, "{hol}");
    assert_eq!(parbeszed.mezo_engedelyezett(), vart.mezo_engedett, "{hol}");
    assert_eq!(parbeszed.hozzaadas_engedelyezett(), vart.hozzaadas, "{hol}");
    assert_eq!(
        parbeszed.eltavolitas_engedelyezett(),
        vart.eltavolitas,
        "{hol}"
    );
    assert_eq!(
        parbeszed.figyelmeztetes_lathato(),
        vart.figyelmeztetes,
        "{hol}"
    );
    assert_eq!(parbeszed.nyitva(), vart.nyitva, "{hol}");
    assert_eq!(kepek.to_vec(), konyvtar(vart.kepek), "{hol}");
    assert_eq!(parbeszed.kepek(), kepek, "{hol}");
    assert_eq!(legutobbi.to_vec(), szovegek(vart.legutobbi), "{hol}");
}

#[test]
pub(super) fn a_cimkelista_lepesei_egyeznek_a_meressel() -> Result<(), String> {
    for minta in meres::CIMKELISTA {
        let nev = minta.nev;
        let (allapot, _) = betoltve(&[], minta.foglalas, minta.legutobbi, None, &[]);
        let mut parbeszed = Cimkelista::megnyit(allapot, &konyvtar(minta.kepek), minta.irasvedett);
        let mut kepek = parbeszed.kepek().to_vec();
        let mut legutobbi = szovegek(minta.legutobbi);
        ellenoriz(
            &parbeszed,
            &minta.nyitas,
            &kepek,
            &legutobbi,
            &format!("{nev}: nyitás"),
        );
        for (sorszam, (lepes, vart)) in minta.lepesek.iter().enumerate() {
            let hol = format!("{nev}: {sorszam}. lépés");
            let (uj, kimenet) = leptet(&parbeszed, lepes, minta.irasvedett);
            parbeszed = uj;
            for valtozas in kimenet.kepek {
                let kep = kepek
                    .get_mut(valtozas.sor)
                    .ok_or_else(|| format!("{hol}: nincs ilyen sor: {}", valtozas.sor))?;
                assert_ne!(*kep, valtozas.cimkek, "{hol}: változatlan kép írása");
                *kep = valtozas.cimkek;
            }
            for iras in kimenet.irasok {
                match iras {
                    Iras::Legutobbi(lista) => legutobbi = lista,
                    mas => return Err(format!("{hol}: váratlan írás: {mas:?}")),
                }
            }
            ellenoriz(&parbeszed, vart, &kepek, &legutobbi, &hol);
        }
    }
    Ok(())
}

#[test]
fn a_hozzaadas_gombja_a_qml_trim_szerint_engedelyezett() {
    let parbeszed = nyitott(&[&["a"]], false);
    for &(be, vart) in meres::GOMB_MINTAK {
        assert_eq!(
            parbeszed.beirva(be).hozzaadas_engedelyezett(),
            vart,
            "{be:?}"
        );
    }
}

#[test]
fn az_irasvedett_kijelolesen_az_enter_sem_ir() {
    let parbeszed = nyitott(&[&["a"]], true).kijelolve(0);
    assert_eq!(parbeszed.enter(), (parbeszed.clone(), Kimenet::default()));
    assert_eq!(parbeszed.beirva("b"), parbeszed);
}

#[test]
fn a_bezart_parbeszed_semmire_nem_reagal() {
    let zart = nyitott(&[&["a", "b"]], false)
        .kijelolve(0)
        .beirva("uj")
        .kesz();
    let valtozatlan = (zart.clone(), Kimenet::default());
    assert_eq!(zart.beirva("mas"), zart);
    assert_eq!(zart.kijelolve(1), zart);
    assert_eq!(zart.hozzaadas(), valtozatlan);
    assert_eq!(zart.enter(), valtozatlan);
    assert_eq!(zart.eltavolitas(), valtozatlan);
}

#[test]
fn a_nem_letezo_sor_es_a_kijeloles_nelkuli_eltavolitas_hatastalan() {
    let parbeszed = nyitott(&[&["a"]], false);
    assert_eq!(parbeszed.kijelolve(1), parbeszed);
    assert_eq!(
        parbeszed.eltavolitas(),
        (parbeszed.clone(), Kimenet::default())
    );
}

#[test]
fn a_frissites_az_ujraolvasott_kepekbol_epit_listat_es_torli_a_kijelolest() {
    let (modositott, _) = nyitott(&[&["a"]], false).beirva("b").hozzaadas();
    assert_eq!(modositott.cimkek(), ["b", "a"]);

    // sikertelen írás után a hívó a lemezen maradt címkéket adja vissza
    let friss = modositott
        .kijelolve(0)
        .beirva("tovabb")
        .frissit(&konyvtar(&[&[" a ", ""]]));
    assert_eq!(friss.cimkek(), ["a"]);
    assert_eq!(friss.kepek(), konyvtar(&[&["a"]]));
    assert_eq!(friss.kijelolt(), None);
    assert_eq!(friss.mezo(), "tovabb");
    assert_eq!(friss.gyorscimkek(), modositott.gyorscimkek());
}
