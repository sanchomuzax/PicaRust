//! A „Megnyitás ezzel” modell (#332) összevetése a futtatott PicasaPy-méréssel.
//!
//! A táblákat a `crates/pr-app/tests/megnyitas_ezzel_meres.py` írja; a mezőket `|`, a
//! listaelemeket (a mező végén is) `~` zárja, a különleges jelek `{uXXXX}` alakúak. A `@K` a
//! mintaképek mappája.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::Path;

use super::{
    parancs_argumentumai, AlmenuSor, DesktopFajl, Hiba, Kep, Kornyezet, MimeApps, Parancs,
    Programlista, Rendszer, TipusTabla, ValasztasKeres, Valaszto, INDITASI_HIBA, MEGNYITAS_GOMB,
    MEGSE_GOMB, MENU_CIM, MENU_NATIV, MENU_VALASZTO, URES_LISTA, VALASZTO_CIM,
};

include!("../tests/data/megnyitas_ezzel_meres.rs");

type Eredmeny = Result<(), String>;

/// Az `Exec` sorok, amelyeknél a PicasaPy argumentumlistája magával a képpel kezdődik.
const KEPET_INDITO_SOROK: [&str; 5] = ["%f", "%U --x", "\"\" %f", "%i", "%f nezo"];

/// A `{uXXXX}` jelölések feloldása.
fn dekodol(mezo: &str) -> Result<String, String> {
    let mut reszek = mezo.split('{');
    let mut ki = reszek.next().unwrap_or_default().to_owned();
    for resz in reszek {
        let (kod, utana) = resz
            .split_once('}')
            .ok_or_else(|| format!("hibás mező: {mezo}"))?;
        let jel = kod
            .strip_prefix('u')
            .and_then(|hexa| u32::from_str_radix(hexa, 16).ok())
            .and_then(char::from_u32)
            .ok_or_else(|| format!("hibás kód: {kod}"))?;
        ki.push(jel);
        ki.push_str(utana);
    }
    Ok(ki)
}

/// Egy listamező elemei: minden elemet `~` zár.
fn elemek(mezo: &str) -> Result<Vec<String>, String> {
    let mut nyers: Vec<&str> = mezo.split('~').collect();
    if nyers.pop() != Some("") {
        return Err(format!("lezáratlan listamező: {mezo}"));
    }
    nyers.into_iter().map(dekodol).collect()
}

/// A tábla sorai nyers mezőkkel; minden sornak pontosan `N` mezője van.
fn sorok<const N: usize>(tabla: &str) -> Result<Vec<[&str; N]>, String> {
    let ki: Vec<[&str; N]> = tabla
        .lines()
        .map(|sor| {
            let mezok: Vec<&str> = sor.split('|').collect();
            <[&str; N]>::try_from(mezok).map_err(|_| format!("hibás mezőszám: {sor}"))
        })
        .collect::<Result<_, _>>()?;
    if ki.is_empty() {
        return Err("üres mért tábla".to_owned());
    }
    Ok(ki)
}

fn szam(mezo: &str) -> Result<usize, String> {
    mezo.parse().map_err(|_| format!("nem szám: {mezo}"))
}

/// A QML `selectedIndex` értéke: `-1` a kijelöletlen.
fn kijeloles(mezo: &str) -> Result<Option<usize>, String> {
    if mezo == "-1" {
        Ok(None)
    } else {
        szam(mezo).map(Some)
    }
}

fn tipusok() -> Result<TipusTabla, String> {
    let sorai = sorok::<2>(PICASAPY_RENDSZERTABLA)?
        .into_iter()
        .map(|[kiterjesztes, tipus]| Ok((dekodol(kiterjesztes)?, dekodol(tipus)?)))
        .collect::<Result<Vec<_>, String>>()?;
    Ok(TipusTabla::beepitett().with_rendszer(sorai))
}

/// A lista adott sorszámú eleme; a hiányzó korábbiakat üresen pótolja.
fn elem<'a, T: Default>(lista: &'a mut Vec<T>, sorszam: &str) -> Result<&'a mut T, String> {
    let sorszam = szam(sorszam)?;
    if lista.len() <= sorszam {
        lista.resize_with(sorszam + 1, T::default);
    }
    lista
        .get_mut(sorszam)
        .ok_or_else(|| format!("nincs {sorszam}. elem"))
}

fn programlista(eset: &str) -> Result<Programlista, String> {
    let mut mimeapps: Vec<MimeApps> = Vec::new();
    let mut gyorsitotarak: Vec<BTreeMap<String, String>> = Vec::new();
    for [nev, forras, szakasz, tipus, ertek] in sorok::<5>(PICASAPY_TARSITASOK)? {
        if nev != eset {
            continue;
        }
        let (tipus, ertek) = (dekodol(tipus)?, dekodol(ertek)?);
        match szakasz {
            "alap" => elem(&mut mimeapps, forras)?
                .alapertelmezett
                .insert(tipus, ertek),
            "hozzaadott" => elem(&mut mimeapps, forras)?.hozzaadott.insert(tipus, ertek),
            "gyorsitotar" => elem(&mut gyorsitotarak, forras)?.insert(tipus, ertek),
            egyeb => return Err(format!("ismeretlen szakasz: {egyeb}")),
        };
    }
    let mut bejegyzesek: Vec<DesktopFajl> = Vec::new();
    for [nev, azonosito, mezok] in sorok::<3>(PICASAPY_BEJEGYZESEK)? {
        if nev != eset {
            continue;
        }
        let elemei = elemek(mezok)?;
        let (parok, maradek) = elemei.as_chunks::<2>();
        if !maradek.is_empty() {
            return Err(format!("páratlan mezőlista: {azonosito}"));
        }
        bejegyzesek.push(DesktopFajl {
            azonosito: dekodol(azonosito)?,
            mezok: parok
                .iter()
                .map(|[kulcs, ertek]| (kulcs.clone(), ertek.clone()))
                .collect(),
        });
    }
    Ok(Programlista {
        mimeapps,
        gyorsitotarak,
        bejegyzesek,
        regisztralt: Vec::new(),
    })
}

/// Egy mért jelenet bemenete a modell számára.
struct Jelenet {
    nev: String,
    ut: String,
    lang: String,
    elerheto: bool,
    programok: Programlista,
}

impl Jelenet {
    fn kep(&self) -> Kep<'_> {
        Kep {
            ut: Path::new(&self.ut),
            elerheto: self.elerheto,
        }
    }

    fn kornyezet<'a>(&'a self, tipusok: &'a TipusTabla, rendszer: Rendszer) -> Kornyezet<'a> {
        Kornyezet {
            rendszer,
            tipusok,
            programok: &self.programok,
            nyelv: &self.lang,
        }
    }
}

fn jelenetek() -> Result<Vec<Jelenet>, String> {
    sorok::<4>(PICASAPY_ESETEK)?
        .into_iter()
        .map(|[nev, ut, lang, letezik]| {
            Ok(Jelenet {
                nev: nev.to_owned(),
                ut: dekodol(ut)?,
                lang: dekodol(lang)?,
                elerheto: letezik == "1",
                programok: programlista(nev)?,
            })
        })
        .collect()
}

fn jelenet<'a>(jelenetek: &'a [Jelenet], nev: &str) -> Result<&'a Jelenet, String> {
    jelenetek
        .iter()
        .find(|j| j.nev == nev)
        .ok_or_else(|| format!("nincs ilyen jelenet: {nev}"))
}

fn argumentumok(mezo: &str) -> Result<Vec<OsString>, String> {
    Ok(elemek(mezo)?.into_iter().map(OsString::from).collect())
}

/// A modell egy ponton szándékosan eltér: ha a PicasaPy argumentumlistája magával a képpel
/// kezdődne (a kép indulna programként), a modell hibát ad.
fn kepet_inditana(argv: &[OsString], ut: &str) -> bool {
    argv.first().is_some_and(|elso| elso == ut)
}

#[test]
fn a_beepitett_tipustabla_a_mert_python_tabla() -> Eredmeny {
    let tabla = TipusTabla::beepitett();
    let mut ismert = 0;
    for [kiterjesztes, tipus] in sorok::<2>(PICASAPY_BEEPITETT)? {
        let ut = format!("/k/a.{kiterjesztes}");
        let vart = Some(dekodol(tipus)?).filter(|t| !t.is_empty());
        ismert += usize::from(vart.is_some());
        assert_eq!(tabla.tipus(Path::new(&ut)), vart.as_deref(), "{ut}");
    }
    // a modell beépített táblájában nincs a mérésen kívüli bejegyzés
    assert_eq!(tabla.darab(), ismert);
    Ok(())
}

/// A mért útvonal-típus sorok összevetése a tábla felismerésével.
fn tipusok_egyeznek(tabla: &TipusTabla, mert: &str) -> Eredmeny {
    for [ut, tipus] in sorok::<2>(mert)? {
        let ut = dekodol(ut)?;
        let vart = Some(dekodol(tipus)?).filter(|t| !t.is_empty());
        assert_eq!(tabla.tipus(Path::new(&ut)), vart.as_deref(), "{ut}");
    }
    Ok(())
}

#[test]
fn a_tipusfelismeres_a_rendszertablaval_a_mert() -> Eredmeny {
    tipusok_egyeznek(&tipusok()?, PICASAPY_TIPUSOK)
}

/// A `PICASAPY_BEEPITETT_UTAK` sorai: a tömörítő utótagok szabálya rendszertábla nélkül.
#[test]
fn a_tomorito_utotagok_a_beepitett_tablaval_a_mertek() -> Eredmeny {
    tipusok_egyeznek(&TipusTabla::beepitett(), PICASAPY_BEEPITETT_UTAK)
}

#[test]
fn a_jelenetek_programlistaja_a_mert() -> Eredmeny {
    let tipusok = tipusok()?;
    let mert = sorok::<4>(PICASAPY_LISTAK)?;
    for j in jelenetek()? {
        let vart = mert
            .iter()
            .filter(|sor| sor[0] == j.nev)
            .map(|[_, azonosito, nev, exec]| {
                Ok((dekodol(azonosito)?, dekodol(nev)?, dekodol(exec)?))
            })
            .collect::<Result<Vec<_>, String>>()?;
        let kapott: Vec<(String, String, String)> = j
            .kornyezet(&tipusok, Rendszer::Egyeb)
            .programok_a_kephez(j.kep())
            .into_iter()
            .map(|p| (p.azonosito, p.nev, p.exec))
            .collect();
        assert_eq!(kapott, vart, "{}", j.nev);
    }
    Ok(())
}

#[test]
fn a_valaszto_nyitaskori_allapota_a_mert() -> Eredmeny {
    let tipusok = tipusok()?;
    let jelenetek = jelenetek()?;
    let mert = sorok::<6>(PICASAPY_VALASZTO)?;
    assert_eq!(mert.len(), jelenetek.len());
    for [nev, kijelolt, elo, ures, lista, nevek] in mert {
        let j = jelenet(&jelenetek, nev)?;
        let valaszto = Valaszto::nyit(&j.kornyezet(&tipusok, Rendszer::Egyeb), j.kep());
        assert_eq!(valaszto.kijelolt(), kijeloles(kijelolt)?, "{nev}");
        assert_eq!(valaszto.megnyithato(), elo == "1", "{nev}");
        assert_eq!(valaszto.ures(), ures == "1", "{nev}");
        assert_eq!(!valaszto.ures(), lista == "1", "{nev}");
        let kapott: Vec<&str> = valaszto
            .programok()
            .iter()
            .map(|p| p.nev.as_str())
            .collect();
        assert_eq!(kapott, elemek(nevek)?, "{nev}");
    }
    Ok(())
}

#[test]
fn a_kattintas_a_megnyitas_es_az_ujranyitas_a_mert() -> Eredmeny {
    let tipusok = tipusok()?;
    let jelenetek = jelenetek()?;
    for sor in sorok::<8>(PICASAPY_VALASZTASOK)? {
        let [nev, kattintott, utana, fajta, argv, uj, ujranyitva, valtozatlan] = sor;
        let j = jelenet(&jelenetek, nev)?;
        let kornyezet = j.kornyezet(&tipusok, Rendszer::Egyeb);
        let valaszto = Valaszto::nyit(&kornyezet, j.kep()).with_kijeloles(szam(kattintott)?);
        assert_eq!(valaszto.kijelolt(), kijeloles(utana)?, "{nev}");
        assert_eq!(fajta, "ok", "{nev}");
        let vart = Parancs {
            argv: argumentumok(argv)?,
            uj_munkamenet: uj == "1",
        };
        assert_eq!(
            valaszto.megnyitas(&kornyezet, j.elerheto),
            Some(Ok(vart)),
            "{nev}"
        );
        // a PicasaPy nem jegyez meg semmit: a lemez változatlan, az újranyitás újra az első sor
        assert_eq!(valtozatlan, "1", "{nev}");
        let ujra = Valaszto::nyit(&kornyezet, j.kep());
        assert_eq!(ujra.kijelolt(), kijeloles(ujranyitva)?, "{nev}");
        // a PicaRust a #332 kérésére megjegyzi: a választott programot jelöli ki újra
        let valasztott = valaszto
            .kijelolt_program()
            .ok_or("nincs kijelölt program")?;
        let megjegyzett = ujra.with_megjegyzett(Some(&valasztott.azonosito));
        assert_eq!(megjegyzett.kijelolt(), valaszto.kijelolt(), "{nev}");
        assert_eq!(ujra.with_megjegyzett(Some("eltunt.desktop")), ujra, "{nev}");
        assert_eq!(ujra.with_megjegyzett(None), ujra, "{nev}");
    }
    Ok(())
}

#[test]
fn az_inditas_eredmenyei_a_mertek() -> Eredmeny {
    let tipusok = tipusok()?;
    let jelenetek = jelenetek()?;
    let mut elteres = Vec::new();
    for [nev, azonosito, fajta, ertek, uj] in sorok::<5>(PICASAPY_INDITASOK)? {
        let j = jelenet(&jelenetek, nev)?;
        let kapott = j
            .kornyezet(&tipusok, Rendszer::Egyeb)
            .inditas(j.kep(), &dekodol(azonosito)?);
        match fajta {
            "ok" => {
                let argv = argumentumok(ertek)?;
                if kepet_inditana(&argv, &j.ut) {
                    elteres.push(nev);
                    assert_eq!(kapott, Err(Hiba::HibasParancs), "{nev} {azonosito}");
                } else {
                    let vart = Parancs {
                        argv,
                        uj_munkamenet: uj == "1",
                    };
                    assert_eq!(kapott, Ok(vart), "{nev} {azonosito}");
                }
            }
            "hiba" => {
                let hiba = kapott
                    .err()
                    .ok_or_else(|| format!("{nev}: hibát vártunk"))?;
                assert_eq!(
                    vec![hiba.uzenet(Path::new(&j.ut)).angol],
                    elemek(ertek)?,
                    "{nev} {azonosito}"
                );
            }
            "kivetel" => {
                // a PicasaPy itt kezeletlen kivételt dob, a modell hibát ad
                assert_eq!(elemek(ertek)?, ["ValueError"]);
                assert_eq!(kapott, Err(Hiba::HibasParancs), "{nev} {azonosito}");
            }
            egyeb => return Err(format!("ismeretlen eredmény: {egyeb}")),
        }
    }
    assert_eq!(elteres, ["csak_mezokod"]);
    Ok(())
}

#[test]
fn az_exec_sorok_argumentumai_a_mertek() -> Eredmeny {
    let mut elteres = Vec::new();
    for [exec, ut, fajta, ertek] in sorok::<4>(PICASAPY_EXEC)? {
        let (exec, ut) = (dekodol(exec)?, dekodol(ut)?);
        let kapott = parancs_argumentumai(&exec, Path::new(&ut));
        match fajta {
            "ok" => {
                let argv = argumentumok(ertek)?;
                if kepet_inditana(&argv, &ut) {
                    elteres.push(exec.clone());
                    assert_eq!(kapott, Err(Hiba::HibasParancs), "{exec:?}");
                } else {
                    assert_eq!(kapott, Ok(argv), "{exec:?} {ut:?}");
                }
            }
            "kivetel" => assert_eq!(kapott, Err(Hiba::HibasParancs), "{exec:?}"),
            egyeb => return Err(format!("ismeretlen eredmény: {egyeb}")),
        }
    }
    assert_eq!(elteres, KEPET_INDITO_SOROK);
    Ok(())
}

/// A `PICASAPY_KEPINDITAS` sorai, valódi indítással mérve. Nem futtatható képen a PicasaPy vége
/// ugyanaz a hibaüzenet, mint a modellé; futtatható jogú képen a PicasaPy a kép tartalmát
/// futtatja, a modell ott szándékosan eltér.
#[test]
fn a_kepet_indito_exec_sorra_a_modell_nem_ad_parancsot() -> Eredmeny {
    const UT: &str = "@K/Kepek/kep.jpg";
    let mut uzenettel = Vec::new();
    let mut elindulna = Vec::new();
    for [exec, futtathato, fajta, ertek] in sorok::<4>(PICASAPY_KEPINDITAS)? {
        let exec = dekodol(exec)?;
        let kapott = parancs_argumentumai(&exec, Path::new(UT));
        assert_eq!(kapott, Err(Hiba::HibasParancs), "{exec:?}");
        match (futtathato, fajta) {
            ("0", "hiba") => {
                let uzenet = Hiba::HibasParancs.uzenet(Path::new(UT));
                assert_eq!(elemek(ertek)?, [uzenet.angol], "{exec:?}");
                uzenettel.push(exec);
            }
            ("1", "elindult") => {
                assert!(kepet_inditana(&argumentumok(ertek)?, UT), "{exec:?}");
                elindulna.push(exec);
            }
            egyeb => return Err(format!("váratlan mért indítás: {exec:?} {egyeb:?}")),
        }
    }
    assert_eq!(uzenettel, KEPET_INDITO_SOROK);
    assert_eq!(elindulna, KEPET_INDITO_SOROK);
    Ok(())
}

/// A `PICASAPY_RENDSZEREK` sorai: a héj párbeszédének szabálya a `sys.platform` nevekre,
/// bármely célrendszeren mind a négy mért soron ellenőrizve.
#[test]
fn a_hej_parbeszed_szabalya_a_mert_platformsorokon() -> Eredmeny {
    for [platform, nativ] in sorok::<2>(PICASAPY_RENDSZEREK)? {
        let windows = Rendszer::platformbol(platform) == Rendszer::Windows;
        assert_eq!(windows, nativ == "1", "{platform}");
    }
    Ok(())
}

/// A futó célrendszer a `PICASAPY_RENDSZEREK` saját sorát kapja. A sort a szabványkönyvtár
/// célrendszerneve választja ki, nem a modell `cfg!` feltétele; a Windows és a Linux sort a két
/// CI-gép futtatja.
#[test]
fn a_futo_rendszer_a_sajat_mert_platformsora() -> Eredmeny {
    let platform = match std::env::consts::OS {
        "windows" => "win32",
        "macos" => "darwin",
        egyeb => egyeb,
    };
    let sorai = sorok::<2>(PICASAPY_RENDSZEREK)?;
    let [_, nativ] = sorai
        .iter()
        .find(|sor| sor[0] == platform)
        .ok_or_else(|| format!("nincs mért sor: {platform}"))?;
    let windows = Rendszer::futo() == Rendszer::Windows;
    assert_eq!(windows, *nativ == "1", "{platform}");
    Ok(())
}

#[test]
fn a_hej_parbeszed_csak_windowson_a_mert() -> Eredmeny {
    let tipusok = TipusTabla::beepitett();
    let programok = Programlista::default();
    let kornyezet = Kornyezet {
        rendszer: Rendszer::Windows,
        tipusok: &tipusok,
        programok: &programok,
        nyelv: "",
    };
    for [nev, ut, fajta, ertek, uj] in sorok::<5>(PICASAPY_NATIV)? {
        let ut = dekodol(ut)?;
        let kep = Kep {
            ut: Path::new(&ut),
            elerheto: nev != "nem_letezo",
        };
        let ValasztasKeres::Nativ(kapott) = kornyezet.valasztas_keres(kep) else {
            return Err(format!("{nev}: Windowson a héj párbeszéde jön"));
        };
        match (nev, fajta) {
            ("letezo" | "windows_ut", "ok") => {
                let vart = Parancs {
                    argv: argumentumok(ertek)?,
                    uj_munkamenet: uj == "1",
                };
                assert_eq!(kapott, Ok(vart), "{nev}");
            }
            ("nem_letezo", "hiba") => {
                let hiba = kapott.err().ok_or("hibát vártunk")?;
                assert_eq!(vec![hiba.uzenet(Path::new(&ut)).angol], elemek(ertek)?);
            }
            // az indítás a hívóé: a modell azt a parancsot adja, amelynek indítása a
            // PicasaPyban elbukott (`PICASAPY_NATIV_KISERLET`), és a mért üzenet a modellé
            ("inditasi_hiba", "hiba") => {
                let kiserletek = sorok::<3>(PICASAPY_NATIV_KISERLET)?;
                let [_, argv, uj] = kiserletek
                    .iter()
                    .find(|sor| sor[0] == nev)
                    .ok_or("nincs mért kísérlet")?;
                let vart = Parancs {
                    argv: argumentumok(argv)?,
                    uj_munkamenet: *uj == "1",
                };
                assert_eq!(kapott, Ok(vart), "{nev}");
                assert_eq!(elemek(ertek)?, [INDITASI_HIBA.angol]);
            }
            egyeb => return Err(format!("ismeretlen sor: {egyeb:?}")),
        }
    }
    Ok(())
}

/// A PicasaPy helyi menüje a mért jelenetekben. Windowson (a `nativ` = 1 sor) a PicasaPy egyetlen
/// natív tételt mutat; ott a PicaRust szándékosan eltér (#395, spec 6.3): a héj tölti fel az
/// almenüt, ezért a mért tételt csak a felirata őrzi, a menü pedig a választó pontig üres.
#[test]
fn a_helyi_menu_tarsitas_resze_a_mert() -> Eredmeny {
    let tipusok = tipusok()?;
    let jelenetek = jelenetek()?;
    let ures = Programlista::default();
    for [nev, nativ, tetelek, almenu] in sorok::<4>(PICASAPY_MENU)? {
        if nativ == "1" {
            assert_eq!(
                vec![format!("contextMenuOpenWithNative:{}", MENU_NATIV.angol)],
                elemek(tetelek)?,
                "{nev}"
            );
            let kornyezet = Kornyezet {
                rendszer: Rendszer::Windows,
                tipusok: &tipusok,
                programok: &ures,
                nyelv: "",
            };
            let kep = Kep {
                ut: Path::new("@K/kep.jpg"),
                elerheto: true,
            };
            assert_eq!(kornyezet.menu(kep), [AlmenuSor::Valaszto], "{nev}");
            continue;
        }
        let j = jelenet(&jelenetek, nev)?;
        let sorok = j.kornyezet(&tipusok, Rendszer::Egyeb).menu(j.kep());
        let kapott_sorok: Vec<String> = sorok
            .into_iter()
            .map(|sor| match sor {
                AlmenuSor::Program(p) => {
                    format!("contextMenuOpenWithApp_{}:{}", p.azonosito, p.nev)
                }
                AlmenuSor::Elvalaszto => "elvalaszto".to_owned(),
                AlmenuSor::Valaszto => {
                    format!("contextMenuOpenWithChoose:{}", MENU_VALASZTO.angol)
                }
            })
            .collect();
        let vart_tetel = format!("contextMenuOpenWith:{}", MENU_CIM.angol);
        assert_eq!(vec![vart_tetel], elemek(tetelek)?, "{nev}");
        assert_eq!(kapott_sorok, elemek(almenu)?, "{nev}");
    }
    Ok(())
}

#[test]
fn a_feliratok_es_hibauzenetek_a_mertek() -> Eredmeny {
    let nincs = Path::new("@K/Kepek/kep.png.nincs");
    let mut lefedve = 0;
    for [kulcs, angol, magyar] in sorok::<3>(PICASAPY_SZOVEGEK)? {
        let kapott = match kulcs {
            "valaszto_cim" => VALASZTO_CIM,
            "megnyitas" => MEGNYITAS_GOMB,
            "megse" => MEGSE_GOMB,
            "ures_lista" => URES_LISTA,
            "menu_cim" => MENU_CIM,
            "menu_valaszto" => MENU_VALASZTO,
            "menu_nativ" => MENU_NATIV,
            "inditasi_hiba" => INDITASI_HIBA,
            "nincs_fajl" => {
                let uzenet = Hiba::NincsFajl.uzenet(nincs);
                assert_eq!(uzenet.angol, dekodol(angol)?);
                assert_eq!(uzenet.magyar, dekodol(magyar)?);
                lefedve += 1;
                continue;
            }
            egyeb => return Err(format!("ismeretlen felirat: {egyeb}")),
        };
        assert_eq!(kapott.angol, dekodol(angol)?, "{kulcs}");
        assert_eq!(kapott.magyar, dekodol(magyar)?, "{kulcs}");
        for hiba in [Hiba::NincsProgram, Hiba::HibasParancs] {
            if kulcs == "inditasi_hiba" {
                assert_eq!(hiba.uzenet(nincs).angol, dekodol(angol)?);
                assert_eq!(hiba.uzenet(nincs).magyar, dekodol(magyar)?);
            }
        }
        lefedve += 1;
    }
    assert_eq!(lefedve, 9);
    Ok(())
}
