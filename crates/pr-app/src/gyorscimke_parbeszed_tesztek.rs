//! A gyorscímkék beállító párbeszédének tesztjei: jelöltek, gombállapot, lépések, lezárás.
//!
//! A spec-idézetek forrása a `paritas-ellenorzes.md` "a Quick Tags Autofill jelöltforrása,
//! sorrendje és kihagyási szabálya" (2026-11-15) kiegészítésének számozott pontjai.

use super::super::{Beallito, Gyorscimkek, Iras, Lezaras, MEZOK_SZAMA};
use super::meres::{self, BeallitoAllapot, BeallitoLepes, BeallitoMinta};
use super::{betoltve, konyvtar, spec_gombok, szovegek};

/// A jelöltek, ahol a spec eltér a PicasaPy-tól. 2. pont: "minden elemet vesszőnél (`0x2c`)
/// tokenekre bont (`0x009881d0`: tokenenként legfeljebb `0x80` bájt, szóközlevágás nincs)"
/// (a PicasaPy levágja a szóközöket). 5. pont: a legutóbbiak csak bekapcsolt foglalásnál esnek
/// ki, bájtra pontos egyezéssel (a PicasaPy kikapcsolva is kiveszi őket).
const SPEC_SZERINTI_JELOLTEK: [(&str, &[&str]); 5] = [
    (
        "elso_elofordulas",
        &[
            "alfa", "zeta", " beta", "alfa ", " Gamma", "beta ", "nap", "Nap", "delta",
        ],
    ),
    (
        "recent_kiesik",
        &["zeta", " beta", "alfa ", " Gamma", "beta ", "Nap", "delta"],
    ),
    (
        "recent_harmadik_marad",
        &["zeta", " beta", "alfa ", " Gamma", "beta ", "Nap", "delta"],
    ),
    (
        "kikapcsolt_foglalas",
        &[
            "alfa", "zeta", " beta", "alfa ", " Gamma", "beta ", "nap", "Nap", "delta",
        ],
    ),
    ("csak_recent_kikapcsolva", &["x", "y"]),
];

/// A kitöltés utáni mezők, ahol a spec eltér a PicasaPy-tól (5. és 4. pont).
const SPEC_SZERINTI_BEALLITO: [(&str, &[&str]); 2] = [
    ("elteres_szabad_recent", &["alfa", "beta", "gamma"]),
    (
        "elteres_rejtett_mezo",
        &["alfa", "kézi", "alfa", "beta", "gamma"],
    ),
];

/// A lezárás utáni gombok, ahol a spec eltér a PicasaPy-tól: a Mégse a kattintáskor kiírt
/// Legutóbbiak kapcsolót nem állítja vissza (a PicasaPy `onRejected`-je igen). 1. pont: "A
/// recent-jelölőnégyzet értéke ezzel szemben azonnal íródik (`0x0083f2f0`, majd a
/// preferencia-író `0x00401900`), és a `0x0083f210` Mégse ága csak a jelzőt állítja és bezár,
/// a kapcsolót nem állítja vissza".
const SPEC_SZERINTI_MEGSE: [(&str, &[&str]); 2] = [
    ("megse_mindent_visszaallit", &["m0", "m1", "m2"]),
    ("pipa_be_megse", &["r0"]),
];

fn tiz_mezo(elso: &[&str]) -> Vec<String> {
    let mut mezok = szovegek(elso);
    mezok.resize(MEZOK_SZAMA, String::new());
    mezok
}

fn bejaras(kepek: &[Vec<String>]) -> impl Iterator<Item = &[String]> {
    kepek.iter().map(Vec::as_slice)
}

fn nyitott(mezok: &[&str], foglalas: Option<&str>, kepek: &[Vec<String>]) -> Beallito {
    let (allapot, _) = betoltve(mezok, foglalas, &[], None, &[]);
    Beallito::megnyit(&allapot, bejaras(kepek))
}

fn leptet(
    parbeszed: &Beallito,
    lepes: &BeallitoLepes,
    kepek: &[Vec<String>],
) -> (Beallito, Option<Iras>) {
    match *lepes {
        BeallitoLepes::Beir(hely, szoveg) | BeallitoLepes::Gepel(hely, szoveg) => {
            (parbeszed.mezo_beirasa(hely, szoveg), None)
        }
        BeallitoLepes::Pipa => {
            let (uj, iras) = parbeszed.foglalas_valtas();
            (uj, Some(iras))
        }
        BeallitoLepes::Kitolt => (parbeszed.kitoltes(bejaras(kepek)), None),
    }
}

fn ellenoriz(parbeszed: &Beallito, vart: &BeallitoAllapot, hol: &str) {
    assert_eq!(parbeszed.mezok().to_vec(), szovegek(&vart.mezok), "{hol}");
    assert_eq!(parbeszed.foglalt(), vart.pipa, "{hol}");
    assert_eq!(parbeszed.kitoltes_engedelyezett(), vart.kitoltes, "{hol}");
    for (hely, &engedett) in vart.engedett.iter().enumerate() {
        assert_eq!(parbeszed.mezo_engedelyezett(hely), engedett, "{hol}/{hely}");
        // a mérő a helyőrzőket a mező engedélyezettségéhez kötve ellenőrizte
        let helyorzo = if engedett { "Tag" } else { "(automatic)" };
        assert_eq!(parbeszed.helyorzo(hely), helyorzo, "{hol}/{hely}");
    }
}

fn nyit_mintat(minta: &BeallitoMinta, kepek: &[Vec<String>]) -> Beallito {
    let (allapot, irasok) = betoltve(minta.mezok, minta.foglalas, minta.legutobbi, None, &[]);
    assert!(irasok.is_empty(), "{}", minta.nev);
    Beallito::megnyit(&allapot, bejaras(kepek))
}

#[test]
pub(super) fn a_jeloltek_egyeznek_a_meressel_es_a_spec_foglalasi_szabalyaval() {
    let mut eltero = 0;
    for minta in meres::JELOLTEK {
        let kepek = konyvtar(minta.konyvtar);
        let (allapot, _) = betoltve(&[], minta.foglalas, minta.legutobbi, None, &[]);
        let parbeszed = Beallito::megnyit(&allapot, bejaras(&kepek));
        let spec = SPEC_SZERINTI_JELOLTEK
            .iter()
            .find(|(nev, _)| *nev == minta.nev);
        let vart = spec.map_or(minta.vart, |&(_, jeloltek)| jeloltek);
        if spec.is_some() {
            assert_ne!(vart, minta.vart, "{}: nincs eltérés", minta.nev);
            eltero += 1;
        }
        assert_eq!(
            parbeszed.jeloltek(bejaras(&kepek)),
            szovegek(vart),
            "{}",
            minta.nev
        );
        assert_eq!(
            parbeszed.kitoltes_engedelyezett(),
            !vart.is_empty(),
            "{}",
            minta.nev
        );
    }
    assert_eq!(eltero, SPEC_SZERINTI_JELOLTEK.len());
}

/// A mintát a mért lépésekkel végigjátssza; minden lépés után összeveti az ablak állapotát és
/// az azonnali írást: csak a jelölőnégyzet kattintása ír.
fn vegigjatsz(minta: &BeallitoMinta, kepek: &[Vec<String>]) -> Beallito {
    let nev = minta.nev;
    let mut parbeszed = nyit_mintat(minta, kepek);
    ellenoriz(&parbeszed, &minta.nyitas, &format!("{nev}: nyitás"));
    for (sorszam, (lepes, vart)) in minta.lepesek.iter().enumerate() {
        let hol = format!("{nev}: {sorszam}. lépés");
        let (uj, iras) = leptet(&parbeszed, lepes, kepek);
        let pipa = matches!(lepes, BeallitoLepes::Pipa);
        assert_eq!(iras, pipa.then_some(Iras::Foglalas(vart.pipa)), "{hol}");
        parbeszed = uj;
        ellenoriz(&parbeszed, vart, &hol);
    }
    parbeszed
}

/// A lezárás eredménye a mért végállapot ellen. Visszaadja, hogy a mintában a spec eltér-e a
/// PicasaPy-tól (`SPEC_SZERINTI_MEGSE`).
fn ellenorzi_a_lezarast(minta: &BeallitoMinta, veg: &Gyorscimkek, irasok: &[Iras]) -> bool {
    let nev = minta.nev;
    let (kezdet, _) = betoltve(minta.mezok, minta.foglalas, minta.legutobbi, None, &[]);
    let utolso = minta.lepesek.last().map(|(_, allapot)| allapot);
    let pipa = utolso.map_or(minta.nyitas.pipa, |allapot| allapot.pipa);

    assert_eq!(veg.mezok().to_vec(), szovegek(&minta.veg_mezok), "{nev}");
    assert_eq!(veg.foglalt(), pipa, "{nev}");
    assert_eq!(veg.legutobbi(), kezdet.legutobbi(), "{nev}");

    // a lezárás csak a mezőket írhatja: a kapcsoló a kattintáskor már kiíródott
    let mezo_iras = (veg.mezok() != kezdet.mezok()).then(|| Iras::Mezok(veg.mezok().to_vec()));
    let vart_irasok: Vec<Iras> = mezo_iras.into_iter().collect();
    assert_eq!(irasok, vart_irasok, "{nev}");
    if minta.megse {
        assert!(irasok.is_empty(), "{nev}: a Mégse nem írhat");
    }

    let spec = SPEC_SZERINTI_MEGSE
        .iter()
        .find(|(spec_nev, _)| *spec_nev == nev);
    // eltérés pontosan ott van, ahol a PicasaPy a kapcsolót visszaállította
    assert_eq!(spec.is_some(), pipa != minta.veg_foglalt, "{nev}");
    let vart = spec.map_or_else(
        || spec_gombok(&minta.veg_gombok, minta.veg_foglalt, minta.legutobbi),
        |&(_, gombok)| tiz_mezo(gombok),
    );
    assert_eq!(veg.gombok().to_vec(), vart, "{nev}");
    if spec.is_some() {
        assert!(minta.megse, "{nev}");
        assert_ne!(vart, szovegek(&minta.veg_gombok), "{nev}: nincs eltérés");
    }
    spec.is_some()
}

#[test]
pub(super) fn a_beallito_lepesei_es_a_lezaras_egyeznek_a_meressel() {
    let mut vizsgalt = 0;
    let mut megse_elteres = 0;
    for minta in meres::BEALLITO {
        if SPEC_SZERINTI_BEALLITO
            .iter()
            .any(|(nev, _)| *nev == minta.nev)
        {
            continue;
        }
        let kepek = konyvtar(minta.konyvtar);
        let lezaras = if minta.megse {
            Lezaras::Megse
        } else {
            Lezaras::Ok
        };
        let (veg, irasok) = vegigjatsz(minta, &kepek).lezar(lezaras);
        megse_elteres += usize::from(ellenorzi_a_lezarast(minta, &veg, &irasok));
        vizsgalt += 1;
    }
    assert_eq!(megse_elteres, SPEC_SZERINTI_MEGSE.len());
    assert_eq!(
        vizsgalt + SPEC_SZERINTI_BEALLITO.len(),
        meres::BEALLITO.len()
    );
}

#[test]
fn a_kitoltes_a_spec_szerint_ter_el_a_picasapy_tol() -> Result<(), String> {
    for (nev, spec) in SPEC_SZERINTI_BEALLITO {
        let minta = meres::BEALLITO
            .iter()
            .find(|minta| minta.nev == nev)
            .ok_or_else(|| format!("hiányzó minta: {nev}"))?;
        let kepek = konyvtar(minta.konyvtar);
        let parbeszed = minta
            .lepesek
            .iter()
            .fold(nyit_mintat(minta, &kepek), |elozo, (lepes, _)| {
                leptet(&elozo, lepes, &kepek).0
            });
        assert_eq!(parbeszed.mezok().to_vec(), tiz_mezo(spec), "{nev}");
        assert_ne!(tiz_mezo(spec), szovegek(&minta.veg_mezok), "{nev}");
    }
    Ok(())
}

#[test]
fn a_letiltott_mezo_es_a_nem_letezo_hely_nem_irhato() {
    let parbeszed = nyitott(&["m0"], None, &[]);
    assert_eq!(parbeszed.mezo_beirasa(0, "x"), parbeszed);
    assert_eq!(parbeszed.mezo_beirasa(1, "x"), parbeszed);
    assert_eq!(parbeszed.mezo_beirasa(MEZOK_SZAMA, "x"), parbeszed);
    assert!(!parbeszed.mezo_engedelyezett(MEZOK_SZAMA));
    assert_eq!(parbeszed.mezo_beirasa(2, "x").mezok()[2], "x");
}

#[test]
fn a_kitoltes_jelolt_nelkul_nem_hat() {
    let parbeszed = nyitott(&["", "", "kézi"], None, &[]);
    assert!(!parbeszed.kitoltes_engedelyezett());
    assert_eq!(parbeszed.kitoltes(bejaras(&[])), parbeszed);
}

#[test]
fn a_lezaras_valtozas_nelkul_nem_ir() {
    let parbeszed = nyitott(&["m0", "m1"], None, &konyvtar(&[&["alfa"]]));
    assert!(parbeszed.lezar(Lezaras::Ok).1.is_empty());
    assert!(parbeszed.lezar(Lezaras::Megse).1.is_empty());
}

/// Az 1. pont: "A recent-jelölőnégyzet értéke ezzel szemben azonnal íródik (`0x0083f2f0`, majd
/// a preferencia-író `0x00401900`), és a `0x0083f210` Mégse ága csak a jelzőt állítja és bezár,
/// a kapcsolót nem állítja vissza"; ugyanott a mezőkről: "a Mégse elveti őket". Zárókör 2, A6:
/// "Visszaállító írás nincs".
#[test]
fn a_kapcsolo_a_kattintaskor_irodik_es_a_megse_nem_allitja_vissza() {
    let parbeszed = nyitott(&["m0", "m1"], None, &konyvtar(&[&["alfa"]]));
    let (kikapcsolt, iras) = parbeszed.foglalas_valtas();
    assert_eq!(iras, Iras::Foglalas(false));
    let beirt = kikapcsolt.mezo_beirasa(0, "eldobando");

    // a nyitott ablak alatt tárolt állapot: a megnyitáskori mezők, a kapcsoló új állása
    let tarolt = beirt.tarolt_allapot();
    assert!(!tarolt.foglalt());
    assert_eq!(tarolt.gombok()[..2], ["m0", "m1"]);

    let (veg, irasok) = beirt.lezar(Lezaras::Megse);
    assert!(irasok.is_empty());
    assert_eq!(veg, tarolt);

    // OK-ra a kapcsoló nem íródik újra, csak a változott mezők
    let (veg, irasok) = beirt.lezar(Lezaras::Ok);
    assert_eq!(irasok, vec![Iras::Mezok(veg.mezok().to_vec())]);
    assert_eq!(veg.gombok()[0], "eldobando");
    assert!(!veg.foglalt());
    assert!(kikapcsolt.lezar(Lezaras::Ok).1.is_empty());

    // a visszakattintás újra ír
    let (vissza, iras) = kikapcsolt.foglalas_valtas();
    assert_eq!(iras, Iras::Foglalas(true));
    assert!(vissza.tarolt_allapot().foglalt());
}

#[test]
fn a_kitoltes_a_jeloltek_sorrendjeben_a_harmadik_helytol_halad() {
    let kepek = konyvtar(&[&["elso", "masodik"], &["harmadik"]]);
    let parbeszed = nyitott(&[], None, &kepek).kitoltes(bejaras(&kepek));
    assert_eq!(
        parbeszed.mezok()[..5],
        ["", "", "elso", "masodik", "harmadik"]
    );
}

/// A 2. pont: "minden elemet vesszőnél (`0x2c`) tokenekre bont (`0x009881d0`: tokenenként
/// legfeljebb `0x80` bájt, szóközlevágás nincs), a tokeneket új sztringkészletbe teszi";
/// A 3. pont: "Az egyedítés kis- és nagybetűre érzékeny (bájtra pontos)". Az üres tokent a bontó
/// kihagyja (A4), a csupa szóköz nem üres.
#[test]
fn a_jelolt_token_a_szokozeivel_egyutt_marad() {
    let kepek = konyvtar(&[
        &["alfa"],
        &[" alfa", "alfa ", "alfa"],
        &[" beta,gamma ,,", " ", ""],
    ]);
    let vart = ["alfa", " alfa", "alfa ", " beta", "gamma ", " "];

    let szabad = nyitott(&[], Some("false"), &kepek);
    assert_eq!(szabad.jeloltek(bejaras(&kepek)), szovegek(&vart));
    let kitoltve = szabad.kitoltes(bejaras(&kepek));
    assert_eq!(kitoltve.mezok().to_vec(), tiz_mezo(&vart));

    // a szóközös alak a legutóbbi "alfa" mellett is jelölt marad (5. pont)
    let (allapot, _) = betoltve(&[], None, &["alfa"], None, &[]);
    let foglalt = Beallito::megnyit(&allapot, bejaras(&kepek));
    assert_eq!(foglalt.jeloltek(bejaras(&kepek)), szovegek(&vart[1..]));
}

/// A Zárókör 2 A4 pontja: "Az egyetlen eltérés a 128 bájtos levágás, amelyet **nem** másolunk:
/// egy többbájtos UTF-8 karaktert félbevághatna", és a zárókör döntése: "Nem nyílik jegy ...
/// a 128 bájtos tokenlevágás másolása (A4, tudatos eltérés)". Az Autofill 2. pontja szerint az
/// eredeti bontója (`0x009881d0`) a jelölteknél is 128 bájtnál vágna; a mért PicasaPy sem vág.
#[test]
fn a_128_bajtnal_hosszabb_jelolt_nem_vagodik_le() -> Result<(), String> {
    let minta = meres::JELOLTEK
        .iter()
        .find(|minta| minta.nev == "hosszu_token")
        .ok_or("hiányzó minta: hosszu_token")?;
    let &[token] = minta.vart else {
        return Err(format!("egy jelölt kell: {:?}", minta.vart));
    };
    assert!(token.len() > 128 && !token.is_char_boundary(128));

    let kepek = konyvtar(minta.konyvtar);
    let parbeszed = nyitott(&[], None, &kepek);
    assert_eq!(parbeszed.jeloltek(bejaras(&kepek)), szovegek(&[token]));
    let kitoltve = parbeszed.kitoltes(bejaras(&kepek));
    assert_eq!(kitoltve.mezok()[2], token);
    assert_eq!(kitoltve.lezar(Lezaras::Ok).0.mezok()[2], token);
    Ok(())
}

/// A 6. pont: "A `0x0083ea00` felépítéskor (`0x0083efc5`) ugyanazt a `0x0063d260`-at 10-es
/// korláttal hívja; ha a lista üres, a `quicktagconfig/autofill` vezérlő `+0x20e` bájtját 1-re
/// állítja". Az egyedített forrásból legfeljebb a két legutóbbi esik ki, ezért a 10-es és a
/// nagyobb kör a gomb állását nem választja el: a kör abból látszik, meddig olvassa a
/// megnyitás a könyvtárat.
#[test]
fn a_megnyitas_a_gombhoz_a_forras_elso_tiz_tokenjeig_olvas() {
    // az ismételt token nem számít a tízbe: a tizedik egyedi token a 11. képen van
    let ismetelt = (0..2).map(|_| vec!["ism".to_owned()]);
    let kepek: Vec<Vec<String>> = ismetelt
        .chain((0..25).map(|sorszam| vec![format!("c{sorszam:02}")]))
        .collect();
    let legutobbiak: [&[&str]; 3] = [&[], &["ism", "c00"], &["c07", "c08"]];
    for legutobbi in legutobbiak {
        let (allapot, _) = betoltve(&[], None, legutobbi, None, &[]);
        let mut olvasott = 0;
        let parbeszed = Beallito::megnyit(&allapot, bejaras(&kepek).inspect(|_| olvasott += 1));
        assert_eq!(olvasott, 11, "{legutobbi:?}");
        assert!(parbeszed.kitoltes_engedelyezett(), "{legutobbi:?}");
    }
}

/// Az 5. és 6. pont: a 10-es lekérdezés ugyanazzal a bontással és legutóbbi-szűrővel fut.
#[test]
fn a_gomb_csak_jelolt_nelkul_tiltott() {
    let esetek: [(&[&str], Option<&str>, bool); 6] = [
        (&[], None, false),
        (&[",,", ""], None, false),
        (&["x,y"], None, false),
        (&["x,y"], Some("false"), true),
        (&["x,y", "z"], None, true),
        (&["x,y, y"], None, true),
    ];
    for (elemek, foglalas, vart) in esetek {
        let kepek = konyvtar(&[elemek]);
        let (allapot, _) = betoltve(&[], foglalas, &["x", "y"], None, &[]);
        let parbeszed = Beallito::megnyit(&allapot, bejaras(&kepek));
        assert_eq!(parbeszed.kitoltes_engedelyezett(), vart, "{elemek:?}");
    }
}

/// A 6. pont: a gomb állását a `0x0083ea00` felépítéskor állítja be; a tiltott gomb a későbbi
/// tartalomra sem tölt, az engedélyezett pedig üres forrásnál sem lesz tiltott.
#[test]
fn a_gomb_allasa_a_megnyitaskor_dol_el() {
    let ures = konyvtar(&[&[]]);
    let teli = konyvtar(&[&["alfa"]]);
    let tiltott = nyitott(&[], None, &ures);
    assert!(!tiltott.kitoltes_engedelyezett());
    assert_eq!(tiltott.kitoltes(bejaras(&teli)), tiltott);

    let engedett = nyitott(&[], None, &teli);
    assert!(engedett.kitoltes_engedelyezett());
    assert_eq!(engedett.kitoltes(bejaras(&ures)), engedett);
}

/// A 2. pont: "A `0x0083f580` jelöltjeit a `0x0063d260([ablak+0x268], lista, 100)` adja": a
/// lekérdezés a kattintásé, nem a megnyitásé. 4. pont (b): az ablak betöltött listája a
/// kattintások között megmarad.
#[test]
fn a_jelolteket_a_kitoltes_pillanataban_kerdezi_le() {
    let megnyitaskor = konyvtar(&[&["regi"]]);
    let kattintaskor = konyvtar(&[&["uj", "regi"]]);
    let kesobb = konyvtar(&[&["harmadik", "uj", "regi"]]);

    let parbeszed = nyitott(&[], None, &megnyitaskor).kitoltes(bejaras(&kattintaskor));
    assert_eq!(parbeszed.mezok()[..5], ["", "", "uj", "regi", ""]);

    let parbeszed = parbeszed.mezo_beirasa(2, "").kitoltes(bejaras(&kesobb));
    assert_eq!(parbeszed.mezok()[..5], ["", "", "harmadik", "regi", ""]);
}

/// A 4. és 5. pont: a kezdőmező a jelölőnégyzet pillanatnyi állását, a legutóbbi-szűrő a panel
/// megnyitáskori másolatát (`+0x350`) követi.
#[test]
fn a_szuro_a_megnyitaskori_a_kezdomezo_a_pillanatnyi_foglalast_koveti() {
    let kepek = konyvtar(&[&["r0", "x"]]);
    for (foglalas, vart) in [(None, ["x", ""]), (Some("false"), ["r0", "x"])] {
        let (allapot, _) = betoltve(&[], foglalas, &["r0"], None, &[]);
        let (atvaltott, _) = Beallito::megnyit(&allapot, bejaras(&kepek)).foglalas_valtas();
        let parbeszed = atvaltott.kitoltes(bejaras(&kepek));
        let elso = if parbeszed.foglalt() { 2 } else { 0 };
        assert_eq!(parbeszed.mezok()[elso..elso + 2], vart, "{foglalas:?}");
    }
}
