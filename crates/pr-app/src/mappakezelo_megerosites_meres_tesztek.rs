//! A modell és a futtatott PicasaPy mért tábláinak összevetése (#335).
//!
//! A táblákat a `tests/mappakezelo_megerosites_meres.py` méri (a valódi `FolderManagerDialog.qml`
//! a valódi vezérlőosztályok mögött, a lemez, az index és a háttérszál helyén rögzítőkkel; a bemenő
//! esetek a `tests/mappakezelo_megerosites_esetek.py` fájlban) és ágyazza be a
//! `tests/data/mappakezelo_megerosites_mintak.rs` fájlba; a mért fa a PicasaPy `f344ecf32`
//! commitja. A mérő `--check` kapcsolója a táblákat veti össze a futó PicasaPy mérésével. Ez a
//! Rust tesztfutásnak nem része: a táblák frissességét az átvevő a mérő újrafuttatásával nézi meg.
//!
//! - `PICASAPY_SZOVEGEK`: `kulcs|angol|magyar`.
//! - `PICASAPY_GOMBOK`: `ablak|elem|látható|felirat`.
//! - `PICASAPY_MEGHAJTOK`: `útvonal|teljes meghajtó|figyelmeztet figyelésre|egyszeri keresésre`.
//! - `PICASAPY_HELYZETEK`: `helyzet|figyelt|kizárt|tárolt bejegyzések|függő állapotok|függő
//!   arckapcsolók`.
//! - `PICASAPY_OROKLES`: `helyzet|útvonal|tárolt állapot|látható állapot|arckizárt|szülő
//!   arckizárt|kapcsoló él`.
//! - `PICASAPY_DONTESEK`: `kérelem|útvonal|már figyelt|hálózati|mappa|eredmény`.
//! - `PICASAPY_HATTEREK`: `kérelem|útvonal|már figyelt|mappa|eredmény`.
//! - `PICASAPY_KEZDETEK`: `jelenet|figyelt|kizárt|elnémítva`.
//! - `PICASAPY_JELENETEK`: `jelenet|lépés|párbeszéd nyitva|súgó nyitva|kérdés|elutasítás|látható
//!   figyelt|függő állapotok|függő arckapcsolók|vezérlőhívások|mentési terv|elnémítva|vezérlő
//!   figyelt|vezérlő kizárt|tárolt állapot|arcadatot tartalmazó mappák`. Az utolsó négy a
//!   visszajátszás bemenete.
//!
//! A sortörés a táblákban `⏎`, a hosszú kötőjel `\{2014}`. A spec és a PicasaPy eltéréseit a
//! modul fejkommentje sorolja fel; a tesztek ezeket egyenként, névvel és a spec szakaszával veszik
//! ki, és a mért meg a modell szerinti értéket is rögzítik.

use super::*;

#[path = "../tests/data/mappakezelo_megerosites_mintak.rs"]
mod mintak;

use mintak::*;

const SORTORES: &str = "⏎";
const NINCS: &str = "-";

/// A mért öröklődési sor értékei: látható állapot, arckizárt, szülő arckizárt, kapcsoló él.
type Ertekek = [&'static str; 4];

/// Egy névvel kivett sor: helyzet, útvonal, a PicasaPy mért és a modell spec szerinti értékei.
type Elteres = (&'static str, &'static str, Ertekek, Ertekek);

const NINCS_OROKLES: Ertekek = ["none", "0", "0", "0"];

const OROKLES_ELTERESEK: [Elteres; 13] = [
    // spec 5.4: a kizártság és a figyelés a meghajtó gyökeréről is öröklődik
    ("gyoker", "/m335", NINCS_OROKLES, ["always", "1", "1", "0"]),
    (
        "gyoker",
        "/m335/a",
        NINCS_OROKLES,
        ["always", "1", "1", "0"],
    ),
    (
        "meghajtogyoker",
        "C:\\a",
        NINCS_OROKLES,
        ["always", "1", "1", "0"],
    ),
    (
        "meghajtogyoker",
        "C:\\a\\b",
        NINCS_OROKLES,
        ["always", "1", "1", "0"],
    ),
    // spec 4.4/b és 14.2: a figyelt listában álló almappa saját bejegyzése dönt, a függő szülői
    // eltávolítás alatt is
    (
        "alfigyelt",
        "/m335/figyelt/al",
        NINCS_OROKLES,
        ["always", "0", "0", "1"],
    ),
    (
        "alfigyelt",
        "/m335/figyelt/al/mely",
        NINCS_OROKLES,
        ["always", "0", "0", "1"],
    ),
    // ugyanez a mentés utáni újranyitáskor, a szülő tárolt kizárása alatt
    (
        "alfigyelt_tarolt",
        "/m335/figyelt/al",
        NINCS_OROKLES,
        ["always", "0", "0", "1"],
    ),
    (
        "alfigyelt_tarolt",
        "/m335/figyelt/al/mely",
        NINCS_OROKLES,
        ["always", "0", "0", "1"],
    ),
    // spec 4.3: a gyerek saját bejegyzése felülírja a szülő (függő) választását
    (
        "tarolt_alatta",
        "/m335/figyelt/ki",
        ["always", "0", "0", "1"],
        NINCS_OROKLES,
    ),
    (
        "tarolt_alatta",
        "/m335/figyelt/ki/al",
        ["always", "0", "0", "1"],
        NINCS_OROKLES,
    ),
    // spec 4.3 és 5.4: a tárolt Mindig a legközelebbi saját bejegyzés; a futó PicasaPy
    // `stateFor` ezt a bejegyzést nem mutatja, ha a mappa nincs a látható figyelt listában.
    (
        "alap",
        "/m335/mindig",
        NINCS_OROKLES,
        ["always", "0", "0", "1"],
    ),
    // spec 5.4: a legközelebbi, bejegyzéssel bíró ős arckizárása öröklődik
    (
        "arc_beagyazott",
        "/m335/figyelt/titok/mely",
        ["always", "0", "0", "1"],
        ["always", "1", "0", "1"],
    ),
    (
        "arc_beagyazott",
        "/m335/figyelt/titok/mely/alatt",
        ["always", "0", "0", "1"],
        ["always", "1", "1", "0"],
    ),
];

fn mezok<const N: usize>(sor: &'static str) -> Result<[&'static str; N], String> {
    sor.split('|')
        .collect::<Vec<_>>()
        .try_into()
        .map_err(|_| format!("hibás sor: {sor}"))
}

fn elemek(mezo: &str) -> Vec<String> {
    mezo.split(',')
        .filter(|elem| !elem.is_empty())
        .map(str::to_owned)
        .collect()
}

fn parok(mezo: &str) -> impl Iterator<Item = (&str, &str)> {
    mezo.split(',').filter_map(|par| par.split_once('='))
}

fn igaz(mezo: &str) -> bool {
    mezo == "1"
}

fn bit(ertek: bool) -> String {
    u8::from(ertek).to_string()
}

fn egy_sorban(szoveg: &str) -> String {
    szoveg.replace('\n', SORTORES)
}

fn allapot(azonosito: &str) -> Result<ScanAllapot, String> {
    allapot_azonositobol(azonosito).ok_or_else(|| format!("ismeretlen állapot: {azonosito}"))
}

fn mert_felirat(kulcs: &str) -> Result<(String, String), String> {
    let rogzitett = |felirat: Felirat| (felirat.angol.to_owned(), felirat.magyar.to_owned());
    if let Some(ok) = kulcs.strip_prefix("elutasitas.") {
        let uzenet = Elutasitas::uj("%1", ElutasitasOk::azonositobol(ok)).uzenet();
        return Ok((uzenet.angol, uzenet.magyar));
    }
    Ok(rogzitett(match kulcs {
        "gomb.igen" => GOMB_IGEN,
        "gomb.nem" => GOMB_NEM,
        "gomb.ok" | "gomb.elutasitas_ok" => GOMB_OK,
        "gomb.megse" | "gomb.kerdes_megse" => GOMB_MEGSE,
        "gomb.sugo" => GOMB_SUGO,
        "gomb.bezar" => GOMB_BEZAR,
        "gomb.ne_kerdezze" => JELOLO_NE_KERDEZZE,
        "kerdes.watchWholeDrive" => KERDES_TELJES_MEGHAJTO,
        "kerdes.removeWatchedFolder" => KERDES_FIGYELT_ELTAVOLITAS,
        "kerdes.removeFacesFromExcludedFolder" => KERDES_ARC_KIZARAS,
        "sugo.cim" => SUGO_CIM,
        "sugo.szoveg" => SUGO_SZOVEG,
        _ => return Err(format!("ismeretlen szövegkulcs: {kulcs}")),
    }))
}

#[test]
fn a_szovegek_a_mert_szovegek() -> Result<(), String> {
    for sor in PICASAPY_SZOVEGEK.lines() {
        let [kulcs, angol, magyar] = mezok(sor)?;
        let (modell_angol, modell_magyar) = mert_felirat(kulcs)?;
        if kulcs == "sugo.cim" {
            // A projekt tiltja a nagykötőjelet, ezért csak ez az egy jel cserélhető a mért sorban.
            assert_eq!(angol.matches("\\{2014}").count(), 1, "a mért cím: {angol}");
            assert_eq!(
                magyar.matches("\\{2014}").count(),
                1,
                "a mért cím: {magyar}"
            );
            assert_eq!(modell_angol, angol.replace("\\{2014}", "-"));
            assert_eq!(modell_magyar, magyar.replace("\\{2014}", "-"));
        } else {
            assert_eq!(
                egy_sorban(&modell_angol),
                crate::programnev::felirat(angol),
                "{kulcs}"
            );
            assert_eq!(
                egy_sorban(&modell_magyar),
                crate::programnev::felirat(magyar),
                "{kulcs}"
            );
        }
    }
    assert_eq!(PICASAPY_SZOVEGEK.lines().count(), 17);
    Ok(())
}

/// Mért, látható elemek, amelyek a modell gombsorából névvel kimaradnak: ablak, elem, felirat.
const KIVETT_GOMBOK: [(&str, &str, &str); 5] = [
    // spec 6: a burkoló 1-es típusa Igen/Nem pár (`0x009bac47`), Mégse csak 2-es típustól volna
    ("folderManagerDriveWarning", "CancelButton", "Cancel"),
    ("faceDetectionConfirm", "CancelButton", "Cancel"),
    // a súgóablak saját gombja, nem a párbeszéd gombsorának eleme
    (
        "folderManagerDialog",
        "folderManagerHelpCloseButton",
        "Close",
    ),
    // a PicasaPy `folderManagerRejectNotice` QML-szivárgása; az integrátori döntés szerint csak OK
    ("folderManagerRejectNotice", "NoButton", ""),
    ("folderManagerRejectNotice", "CancelButton", "Cancel"),
];

/// Az ablak látható, nem jelölő elemei és feliratai a mért sorrendben, a névvel kivettek nélkül.
fn mert_gombok(ablak: &str) -> Result<Vec<(&'static str, &'static str)>, String> {
    let mut gombok = Vec::new();
    for sor in PICASAPY_GOMBOK.lines() {
        let [sor_ablaka, elem, lathato, felirat] = mezok(sor)?;
        let kivett = KIVETT_GOMBOK.contains(&(sor_ablaka, elem, felirat));
        if sor_ablaka == ablak && !elem.ends_with("RememberCheck") && igaz(lathato) && !kivett {
            gombok.push((elem, felirat));
        }
    }
    Ok(gombok)
}

/// A mért gombelem megnyomásának jelentése a visszajátszott lépések szerint.
fn mert_valasz(elem: &str) -> Result<Valasz, String> {
    match elem {
        "YesButton" => Ok(Valasz::Igen),
        "NoButton" => Ok(Valasz::Nem),
        "CancelButton" => Ok(Valasz::Elvetes),
        _ => Err(format!("ismeretlen gomb: {elem}")),
    }
}

#[test]
fn a_kerdesek_gombjai_a_mert_gombok_a_nevvel_kivett_elemek_nelkul() -> Result<(), String> {
    let utvonal = "/m335/figyelt".to_owned();
    for (ablak, kerdes) in [
        (
            "folderManagerDriveWarning",
            Kerdes::TeljesMeghajto {
                utvonal: utvonal.clone(),
            },
        ),
        (
            "folderManagerRemoveWatchedConfirm",
            Kerdes::FigyeltEltavolitas {
                utvonal: utvonal.clone(),
            },
        ),
        ("faceDetectionConfirm", Kerdes::ArcKizaras),
    ] {
        let mert = mert_gombok(ablak)?
            .into_iter()
            .map(|(elem, felirat)| Ok((felirat, mert_valasz(elem)?)))
            .collect::<Result<Vec<_>, String>>()?;
        let modell: Vec<_> = kerdes
            .gombok()
            .iter()
            .map(|gomb| (gomb.felirat.angol, gomb.valasz))
            .collect();
        assert_eq!(modell, mert, "{ablak}");
    }
    Ok(())
}

#[test]
fn az_elutasito_ablak_es_a_parbeszed_gombjai_a_mertek() -> Result<(), String> {
    let mert = mert_gombok("folderManagerRejectNotice")?;
    let modell: Vec<_> = ERTESITES_GOMBOK
        .iter()
        .map(|gomb| (gomb.azonosito.qml_azonosito(), gomb.felirat.angol))
        .collect();
    assert_eq!(modell, mert, "folderManagerRejectNotice");
    assert_eq!(modell, [("YesButton", "OK")]);

    let mert: Vec<_> = mert_gombok("folderManagerDialog")?
        .into_iter()
        .map(|(_, felirat)| felirat)
        .collect();
    let modell: Vec<_> = PARBESZED_GOMBOK.iter().map(|gomb| gomb.angol).collect();
    assert_eq!(modell, mert, "folderManagerDialog");

    let jelolo = PICASAPY_GOMBOK
        .lines()
        .find(|sor| sor.starts_with("folderManagerRejectNotice|RememberCheck|"))
        .ok_or("nincs mért elutasító jelölő")?;
    let [_, _, lathato, felirat] = mezok(jelolo)?;
    // A PicasaPy-ban véletlenül látható jelölő nem része a modellnek.
    assert_eq!(lathato, "1");
    assert_eq!(felirat, JELOLO_NE_KERDEZZE.angol);
    // minden névvel kivett elem tényleg látszik a futó PicasaPy ablakában
    for (ablak, elem, felirat) in KIVETT_GOMBOK {
        let sor = format!("{ablak}|{elem}|1|{felirat}");
        assert!(PICASAPY_GOMBOK.lines().any(|mert| mert == sor), "{sor}");
    }
    Ok(())
}

#[test]
fn a_teljes_meghajto_tablaja_egyezik() -> Result<(), String> {
    let ures = Munkamenet::nyit(&[], &[], &[]);
    for sor in PICASAPY_MEGHAJTOK.lines() {
        let [utvonal, teljes, mindig, egyszer] = mezok(sor)?;
        assert_eq!(teljes_meghajto(utvonal), igaz(teljes), "{utvonal:?}");
        let valasztott = ures.valassz(utvonal, ScanAllapot::Mindig);
        let figyelmeztet = valasztott.kerdes().map(Kerdes::kulcs) == Some(Kulcs::TeljesMeghajto);
        assert_eq!(figyelmeztet, igaz(mindig), "{utvonal:?}");
        let valasztott = ures.valassz(utvonal, ScanAllapot::Egyszer);
        assert_eq!(valasztott.kerdes().is_some(), igaz(egyszer), "{utvonal:?}");
    }
    assert_eq!(PICASAPY_MEGHAJTOK.lines().count(), 26);
    Ok(())
}

/// A helyzet munkamenete és a vezérlő tárolt bejegyzései.
fn helyzet(nev: &str) -> Result<(Munkamenet, &'static str), String> {
    for sor in PICASAPY_HELYZETEK.lines() {
        let [sor_neve, figyelt, kizart, taroltak, allapotok, arcok] = mezok(sor)?;
        if sor_neve != nev {
            continue;
        }
        let mut munkamenet = Munkamenet::nyit(&elemek(figyelt), &elemek(kizart), &[]);
        for (utvonal, azonosito) in parok(allapotok) {
            // a mérő a függő állapotot kérdés nélkül veszi át: a modell kérdésére itt Igen a válasz
            munkamenet = munkamenet.valassz(utvonal, allapot(azonosito)?);
            if munkamenet.kerdes().is_some() {
                munkamenet = munkamenet.valaszol(Valasz::Igen, false).munkamenet;
            }
        }
        for (utvonal, be) in parok(arcok) {
            munkamenet = munkamenet.arckapcsolo(utvonal, igaz(be), None);
        }
        assert_eq!(munkamenet.fuggo_allapotok().len(), parok(allapotok).count());
        assert_eq!(munkamenet.fuggo_arckapcsolok().len(), parok(arcok).count());
        return Ok((munkamenet, taroltak));
    }
    Err(format!("nincs ilyen helyzet: {nev}"))
}

/// A mért tárolt állapot bejegyzése: a legmélyebb ilyen állapotú tárolt mappa az útvonal fölött.
fn tarolt_bejegyzes<'a>(
    taroltak: &'a str,
    utvonal: &str,
    azonosito: &str,
) -> Result<Option<Tarolt<'a>>, String> {
    let Some(tarolt) = allapot_azonositobol(azonosito) else {
        return Ok(None);
    };
    parok(taroltak)
        .filter(|(gyoker, allapot)| {
            *allapot == azonosito
                && (utvonal == *gyoker || utvonal.starts_with(&format!("{gyoker}/")))
        })
        .max_by_key(|(gyoker, _)| gyoker.len())
        .map(|(gyoker, _)| {
            Some(Tarolt {
                gyoker,
                allapot: tarolt,
            })
        })
        .ok_or_else(|| format!("nincs tárolt bejegyzés: {utvonal} {azonosito}"))
}

#[test]
fn az_oroklodes_tablaja_egyezik_a_nevvel_kivett_sorok_kivetelevel() -> Result<(), String> {
    let mut kivett = 0;
    for sor in PICASAPY_OROKLES.lines() {
        let [nev, utvonal, tarolt, lathato, kizart, szulo, el] = mezok(sor)?;
        let (munkamenet, taroltak) = helyzet(nev)?;
        let tarolt = tarolt_bejegyzes(taroltak, utvonal, tarolt)?;
        let modell = [
            allapot_azonosito(munkamenet.allapot(utvonal, tarolt)).to_owned(),
            bit(munkamenet.arc_kizart(utvonal)),
            bit(munkamenet.szulo_arc_kizart(utvonal)),
            bit(munkamenet.arckapcsolo_elerheto(utvonal, tarolt)),
        ];
        let elteres = OROKLES_ELTERESEK
            .iter()
            .find(|(helyzet, ut, ..)| (*helyzet, *ut) == (nev, utvonal));
        if let Some((.., mert, vart)) = elteres {
            kivett += 1;
            assert_eq!([lathato, kizart, szulo, el], *mert, "{nev} {utvonal}");
            assert_eq!(modell, *vart, "{nev} {utvonal}");
        } else {
            assert_eq!(modell, [lathato, kizart, szulo, el], "{nev} {utvonal}");
        }
    }
    assert_eq!(kivett, OROKLES_ELTERESEK.len());
    assert_eq!(PICASAPY_OROKLES.lines().count(), 54);
    Ok(())
}

fn kerelem(azonosito: &str) -> Result<Kerelem, String> {
    match azonosito {
        "figyel" => Ok(Kerelem::Figyeles),
        "egyszer" => Ok(Kerelem::EgyszeriKereses),
        _ => Err(format!("ismeretlen kérelem: {azonosito}")),
    }
}

fn dontes_jele(dontes: &Dontes) -> String {
    match dontes {
        Dontes::Elfogad => "elfogad".to_owned(),
        Dontes::Elutasit(elutasitas) => format!(
            "elutasit:{}:{}",
            elutasitas.ok.azonosito(),
            elutasitas.utvonal
        ),
        Dontes::Kihagy => "kihagy".to_owned(),
        Dontes::HatterEllenorzes => "hatter".to_owned(),
    }
}

#[test]
fn az_elutasitasi_dontesek_egyeznek() -> Result<(), String> {
    for sor in PICASAPY_DONTESEK.lines() {
        let [muvelet, utvonal, figyelt, halozati, mappa, eredmeny] = mezok(sor)?;
        let teny = MappaTeny {
            mar_figyelt: igaz(figyelt),
            halozati: igaz(halozati),
            mappa: igaz(mappa),
        };
        let dontes = beadas_dontes(kerelem(muvelet)?, utvonal, teny);
        assert_eq!(dontes_jele(&dontes), eredmeny, "{sor}");
    }
    for sor in PICASAPY_HATTEREK.lines() {
        let [muvelet, utvonal, figyelt, mappa, eredmeny] = mezok(sor)?;
        let teny = MappaTeny {
            mar_figyelt: igaz(figyelt),
            halozati: true,
            mappa: igaz(mappa),
        };
        let dontes = hatter_dontes(kerelem(muvelet)?, utvonal, teny);
        assert_eq!(dontes_jele(&dontes), eredmeny, "{sor}");
    }
    assert_eq!(PICASAPY_DONTESEK.lines().count(), 22);
    assert_eq!(PICASAPY_HATTEREK.lines().count(), 12);
    Ok(())
}

/// A jelenet kezdete: zárt párbeszéd az előre elnémított kérdésekkel.
fn kezdet(nev: &str) -> Result<Munkamenet, String> {
    for sor in PICASAPY_KEZDETEK.lines() {
        let [sor_neve, figyelt, kizart, nemak] = mezok(sor)?;
        if sor_neve != nev {
            continue;
        }
        let nemak = elemek(nemak)
            .iter()
            .map(|azonosito| {
                Kulcs::azonositobol(azonosito).ok_or_else(|| format!("kulcs: {azonosito}"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        return Ok(Munkamenet::nyit(&elemek(figyelt), &elemek(kizart), &nemak).megse());
    }
    Err(format!("nincs kezdőállapot: {nev}"))
}

/// A visszajátszott lépés bemenete a mért sorból.
struct Bemenet {
    figyelt: Vec<String>,
    kizart: Vec<String>,
    tarolt: Option<ScanAllapot>,
    arcos: Vec<String>,
}

fn lep(
    munkamenet: &Munkamenet,
    lepes: &str,
    bemenet: &Bemenet,
) -> Result<(Munkamenet, Option<Mentes>), String> {
    let mut reszek = lepes.splitn(3, ' ');
    let fajta = reszek.next().unwrap_or_default();
    let elso = reszek.next().unwrap_or_default();
    let masodik = reszek.next().unwrap_or_default();
    let valasz = |valasz: Valasz| {
        let eredmeny = munkamenet.valaszol(valasz, fajta.ends_with('!'));
        (eredmeny.munkamenet, eredmeny.mentes)
    };
    let csak = |kovetkezo: Munkamenet| (kovetkezo, None);
    let tarolt = bemenet.tarolt.map(|allapot| Tarolt {
        gyoker: elso,
        allapot,
    });
    Ok(match fajta.trim_end_matches('!') {
        "nyit" => csak(munkamenet.ujranyit(&bemenet.figyelt, &bemenet.kizart)),
        "valaszt" => csak(munkamenet.valassz(masodik, allapot(elso)?)),
        // a mért kattintás az élő kapcsolót fordítja át
        "arc" => csak(munkamenet.arckapcsolo(elso, munkamenet.arc_kizart(elso), tarolt)),
        // a PicasaPy minden függő kizárásnál kérdez: itt mindegyik mappában van arcadat
        "ok" => munkamenet.ok(&bemenet.arcos),
        "megse" | "x" => csak(munkamenet.megse()),
        "esc" | "sugoesc" => csak(munkamenet.esc()),
        "sugo" => csak(munkamenet.sugo_megnyit()),
        "bezar" => csak(munkamenet.sugo_bezar()),
        "igen" => valasz(Valasz::Igen),
        "nem" => valasz(Valasz::Nem),
        "elvet" => valasz(Valasz::Elvetes),
        "ertesites" => {
            csak(munkamenet.elutasitva(Elutasitas::uj(masodik, ElutasitasOk::azonositobol(elso))))
        }
        "ertok" => csak(munkamenet.ertesites_valaszol()),
        "ertnem" | "ertmegse" => csak(munkamenet.clone()),
        _ => return Err(format!("ismeretlen lépés: {lepes}")),
    })
}

/// A mentés alatt jövő elutasítások; a jelenetekben a `rossz` kezdetű mappa nem létezik.
fn mentes_utan(munkamenet: Munkamenet, mentes: &Mentes) -> Munkamenet {
    mentes.hivasok().iter().fold(munkamenet, |eddig, hivas| {
        let (muvelet, utvonal) = match hivas {
            Vezerlohivas::Figyel(utvonal) => (Kerelem::Figyeles, utvonal),
            Vezerlohivas::EgyszerBeolvas(utvonal) => (Kerelem::EgyszeriKereses, utvonal),
            _ => return eddig,
        };
        let teny = MappaTeny {
            mar_figyelt: false,
            halozati: utvonal.starts_with("/halo/"),
            mappa: !utvonal.contains("/rossz"),
        };
        match beadas_dontes(muvelet, utvonal, teny) {
            Dontes::Elutasit(elutasitas) => eddig.mentesi_elutasitas(elutasitas),
            _ => eddig,
        }
    })
}

fn hivas_jele(hivas: &Vezerlohivas) -> String {
    match hivas {
        Vezerlohivas::Eltavolit(utvonal) => format!("eltavolit {utvonal}"),
        Vezerlohivas::Figyel(utvonal) => format!("figyel {utvonal}"),
        Vezerlohivas::Allapot(utvonal, allapot) => {
            format!("allapot {utvonal} {}", allapot_azonosito(*allapot))
        }
        Vezerlohivas::EgyszerBeolvas(utvonal) => format!("egyszer {utvonal}"),
        Vezerlohivas::Arcfelismeres(utvonal, be) => format!("arc {utvonal} {}", bit(*be)),
    }
}

fn mentes_jelei(mentes: Option<&Mentes>, figyelt: &str) -> [String; 2] {
    let Some(mentes) = mentes else {
        return [NINCS.to_owned(), NINCS.to_owned()];
    };
    let hivasok: Vec<String> = std::iter::once("begin".to_owned())
        .chain(mentes.hivasok().iter().map(hivas_jele))
        .chain(std::iter::once("commit".to_owned()))
        .collect();
    let terv = mentes.terv(&elemek(figyelt));
    let kizaras = if terv.faces_dirty() {
        terv.faces_excluded.join(",")
    } else {
        NINCS.to_owned()
    };
    let terv = format!(
        "figyelt={};sirko={};kizarasfajl={kizaras}",
        terv.watched.join(","),
        terv.tombstones.join(",")
    );
    [hivasok.join(";"), terv]
}

/// A függő párok a mért (kulcs szerint rendezett) alakban.
fn rendezett_parok<'a>(parok: impl Iterator<Item = (&'a String, String)>) -> String {
    let mut parok: Vec<(&String, String)> = parok.collect();
    parok.sort();
    parok
        .iter()
        .map(|(utvonal, ertek)| format!("{utvonal}={ertek}"))
        .collect::<Vec<_>>()
        .join(",")
}

/// A munkamenet látható állapota a mért sor 3-12. mezőjének alakjában.
fn lenyomat(munkamenet: &Munkamenet, mentes: Option<&Mentes>, figyelt: &str) -> [String; 10] {
    let nyitva = munkamenet.nyitva();
    let nyitottan = |ertek: String| if nyitva { ertek } else { NINCS.to_owned() };
    let kerdes = munkamenet.kerdes().map(|kerdes| {
        format!(
            "{};{};{}",
            kerdes.kulcs().azonosito(),
            kerdes.utvonal().unwrap_or_default(),
            kerdes.szoveg().angol
        )
    });
    let ertesites = munkamenet
        .ertesites()
        .map(|elutasitas| egy_sorban(&elutasitas.uzenet().angol));
    let allapotok = rendezett_parok(
        munkamenet
            .fuggo_allapotok()
            .iter()
            .map(|(utvonal, allapot)| (utvonal, allapot_azonosito(*allapot).to_owned())),
    );
    let arcok = rendezett_parok(
        munkamenet
            .fuggo_arckapcsolok()
            .iter()
            .map(|(utvonal, be)| (utvonal, bit(*be))),
    );
    let mut nemak: Vec<&str> = munkamenet
        .elnemitott()
        .iter()
        .map(|kulcs| kulcs.azonosito())
        .collect();
    nemak.sort_unstable();
    let [hivasok, terv] = mentes_jelei(mentes, figyelt);
    [
        bit(nyitva),
        bit(munkamenet.sugo_nyitva()),
        kerdes.unwrap_or_else(|| NINCS.to_owned()),
        ertesites.unwrap_or_else(|| NINCS.to_owned()),
        nyitottan(munkamenet.figyelt_lista().join(",")),
        nyitottan(allapotok),
        nyitottan(arcok),
        hivasok,
        terv,
        nemak.join(","),
    ]
}

/// Egy visszajátszott jelenetsor: a lépés, valamint a mért és a modell szerinti lenyomat.
struct Visszajatszas {
    jelenet: &'static str,
    lepes: &'static str,
    mert: [&'static str; 10],
    modell: [String; 10],
}

/// A mért jelenetek sorai a modellen lejátszva. A `vezerlo` a [`FELFUZESI_JELENET`] mentési
/// tervébe kerülő figyelt lista, ahol a modell hívásai a mértektől eltérnek.
fn visszajatszas(vezerlo: Option<&str>) -> Result<Vec<Visszajatszas>, String> {
    let mut jelenet = "";
    let mut munkamenet = Munkamenet::default();
    let mut sorok = Vec::new();
    for sor in PICASAPY_JELENETEK.lines() {
        let [nev, lepes, mert @ .., figyelt, kizart, tarolt, arcos] = mezok::<16>(sor)?;
        if nev != jelenet {
            jelenet = nev;
            munkamenet = kezdet(nev)?;
        }
        let bemenet = Bemenet {
            figyelt: elemek(figyelt),
            kizart: elemek(kizart),
            tarolt: allapot_azonositobol(tarolt),
            arcos: elemek(arcos),
        };
        let (kovetkezo, mentes) = lep(&munkamenet, lepes, &bemenet)?;
        munkamenet = match &mentes {
            Some(mentes) => mentes_utan(kovetkezo, mentes),
            None => kovetkezo,
        };
        let figyelt = vezerlo
            .filter(|_| nev == FELFUZESI_JELENET)
            .unwrap_or(figyelt);
        sorok.push(Visszajatszas {
            jelenet: nev,
            lepes,
            mert,
            modell: lenyomat(&munkamenet, mentes.as_ref(), figyelt),
        });
    }
    Ok(sorok)
}

#[test]
fn a_jelenetek_visszajatszasa_egyezik() -> Result<(), String> {
    let sorok = visszajatszas(None)?;
    for sor in sorok.iter().filter(|sor| {
        let a_sugo_esc_utani_bezaras = sor.jelenet == SUGO_ESC_JELENET
            && sor.lepes == "bezar"
            && sor.mert[0] == "0"
            && sor.mert[1] == "0";
        let nem_modellezett_elutasito_gomb =
            sor.jelenet == "elutasito_gombok" && matches!(sor.lepes, "ertnem" | "ertmegse");
        sor.jelenet != FELFUZESI_JELENET
            && sor.lepes != SUGO_ESC_LEPES
            && !a_sugo_esc_utani_bezaras
            && !nem_modellezett_elutasito_gomb
    }) {
        let mert = sor.mert.map(crate::programnev::felirat);
        assert_eq!(sor.modell, mert, "{} / {}", sor.jelenet, sor.lepes);
    }
    // Az integrátori döntés szerint Esc előbb bezárja a helyi súgót. A PicasaPy QML
    // eseményszivárgása ilyenkor bezárja a fő ablakot, és nyitva hagyja a súgót.
    let sugo_esc = sorok
        .iter()
        .find(|sor| sor.jelenet == SUGO_ESC_JELENET && sor.lepes == SUGO_ESC_LEPES)
        .ok_or("hiányzik a súgó Esc mérési sora")?;
    assert_eq!(sugo_esc.modell.join("|"), SUGO_ESC_MODELL);
    assert_eq!(sugo_esc.mert.join("|"), SUGO_ESC_MERT);
    let sugo_utan_bezar = sorok
        .iter()
        .find(|sor| {
            sor.jelenet == SUGO_ESC_JELENET
                && sor.lepes == "bezar"
                && sor.mert[0] == "0"
                && sor.mert[1] == "0"
        })
        .ok_or("hiányzik a súgó Esc utáni Bezárás mérési sora")?;
    assert_eq!(sugo_utan_bezar.modell, sugo_esc.modell);
    // A PicasaPy-ban véletlenül látható Nem és Mégse a modellt nem zárja be.
    for gomb in ["ertnem", "ertmegse"] {
        let sor = sorok
            .iter()
            .find(|sor| sor.jelenet == "elutasito_gombok" && sor.lepes == gomb)
            .ok_or("hiányzik a PicasaPy többletgombjának mérési sora")?;
        assert_eq!(sor.modell[3], "This folder cannot be opened:⏎/m335/uj");
        assert_eq!(sor.mert[3], NINCS);
    }
    let mut jelenetek: Vec<_> = sorok.iter().map(|sor| sor.jelenet).collect();
    jelenetek.dedup();
    assert_eq!(jelenetek.len(), PICASAPY_KEZDETEK.lines().count());
    assert_eq!(sorok.len(), 210);
    Ok(())
}

/// Az a jelenet, ahol a spec 14.2 (`0x007c2f5b`) és a PicasaPy eltér: a „Keresés mindig” a listában
/// még nem álló mappát a figyelt ős alatt is a végére fűzi, a PicasaPy a lefedett mappát nem.
const FELFUZESI_JELENET: &str = "orokolt_mindig";

/// A PicasaPy súgó Esc eseményének szándékosan eltérő kimenete.
const SUGO_ESC_JELENET: &str = "sugo";
const SUGO_ESC_LEPES: &str = "sugoesc";
const SUGO_ESC_MODELL: &str = concat!(
    "1|0|-|-|/m335/figyelt,/m335/kizart,/m335/uj|",
    "/m335/uj=always||-|-|"
);
const SUGO_ESC_MERT: &str = "0|1|-|-|-|-|-|-|-|";

/// A jelenet lépésenkénti, spec szerinti látható listája (a zárt párbeszédnél nincs lista).
const FELFUZOTT_LISTAK: [&str; 6] = [
    "/m335/figyelt,/m335/kizart",
    "/m335/figyelt,/m335/kizart,/m335/figyelt/al",
    "/m335/figyelt,/m335/kizart,/m335/figyelt/al,/m335/uj",
    "/m335/figyelt,/m335/kizart,/m335/figyelt/al,/m335/uj,/m335/uj/al",
    "/m335/figyelt,/m335/kizart,/m335/figyelt/al,/m335/uj,/m335/uj/al",
    NINCS,
];

/// Az OK spec szerinti hívássora: a felfűzött mappák figyelésre is kerülnek.
const FELFUZOTT_HIVASOK: &str = "begin;figyel /m335/figyelt/al;figyel /m335/uj;figyel /m335/uj/al;\
     allapot /m335/figyelt/al always;allapot /m335/uj always;allapot /m335/uj/al always;commit";

/// A vezérlő figyelt listája a spec szerinti hívások után.
const FELFUZOTT_VEZERLO: &str = "/m335/figyelt,/m335/kizart,/m335/figyelt/al,/m335/uj,/m335/uj/al";

#[test]
fn a_lefedett_mappa_mindig_valasztasa_a_spec_szerint_a_listara_kerul() -> Result<(), String> {
    let sorok: Vec<_> = visszajatszas(Some(FELFUZOTT_VEZERLO))?
        .into_iter()
        .filter(|sor| sor.jelenet == FELFUZESI_JELENET)
        .collect();
    assert_eq!(sorok.len(), FELFUZOTT_LISTAK.len());
    for (sor, lista) in sorok.iter().zip(FELFUZOTT_LISTAK) {
        // a mért sortól csak a látható lista, az OK gombnál a hívássor és a terv tér el
        let mut vart = sor.mert.map(str::to_owned);
        vart[4] = lista.to_owned();
        if sor.lepes == "ok" {
            vart[7] = FELFUZOTT_HIVASOK.to_owned();
            vart[8] = format!("figyelt={FELFUZOTT_VEZERLO};sirko=;kizarasfajl=-");
        }
        assert_eq!(sor.modell, vart, "{}", sor.lepes);
    }
    // a PicasaPy a figyelt mappa alatti választást nem veszi fel a listára
    assert_eq!(
        sorok.get(1).map(|sor| sor.mert[4]),
        FELFUZOTT_LISTAK.first().copied()
    );
    Ok(())
}
