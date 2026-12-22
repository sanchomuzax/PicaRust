//! Az importálás modelljének mért tesztjei (#309).
//!
//! A táblákat a `tests/importalas_meres.py` méri a futtatott PicasaPy-n (a valódi
//! `ImportSourceDialog.qml` a valódi `ImportSourceController` mögött) és ágyazza be a
//! `tests/data/importalas_mintak.rs` fájlba; a mért fa a PicasaPy `f344ecf32` commitja. A mérő
//! `--check` kapcsolója a táblákat veti össze a méréssel. Az ideiglenes forrásfa gyökerét `$`
//! jelöli.
//!
//! - `PICASAPY_FORRASOK`: `kulcs|DCIM|idegen fájlok|jelölt:másodpéldány,...` vagy
//!   `kulcs|DCIM|hiba|üzenet`.
//! - `PICASAPY_MEGHAJTOK`: `kulcs|kötetnév|felirat|DCIM a gyökérben|törölhető meghajtóként`.
//! - `PICASAPY_JELENETEK`: `jelenet|lépés|` és a [`lenyomat`] mezői a lépés után.
//! - `PICASAPY_NEVEK`: `kézi mappanév|érvényes`; a láthatatlan jelek `\{kódpont}` alakban.
//! - `PICASAPY_VALASZTASOK`: `tárolt mód|tárolt törlés|mód a panelen|törlés a panelen`.
//! - `PICASAPY_FIGYELMEZTETES`: `pásztázott|összes|másodpéldány|idegen|angol|magyar`.
//! - `PICASAPY_FORDITASOK`: `kontextus|angol|magyar` a `picasapy_hu.qm` szerint.
//!
//! A sortörés a táblákban `⏎`. A spec és a PicasaPy eltéréseit a modul fejkommentje sorolja fel;
//! ezeket a lenyomat nem tartalmazza (gombfeliratok, üres állapot, „nincs forrás” felirat).

use super::*;

#[path = "../tests/data/importalas_mintak.rs"]
mod mintak;

use mintak::*;

const SORTORES: &str = "⏎";

fn egy_sorban(szoveg: &str) -> String {
    szoveg.replace('\n', SORTORES)
}

/// A mérő `\{kódpont}` jelöléseinek visszaalakítása.
fn jelekbol(mezo: &str) -> Option<String> {
    let mut darabok = mezo.split("\\{");
    let mut ki = darabok.next().unwrap_or_default().to_string();
    for darab in darabok {
        let (kod, maradek) = darab.split_once('}')?;
        ki.push(char::from_u32(u32::from_str_radix(kod, 16).ok()?)?);
        ki.push_str(maradek);
    }
    Some(ki)
}

fn mezok(sor: &str) -> Vec<&str> {
    sor.split('|').collect()
}

fn forras_sora(kulcs: &str) -> Vec<&'static str> {
    PICASAPY_FORRASOK
        .lines()
        .map(mezok)
        .find(|sor| sor.first() == Some(&kulcs))
        .unwrap_or_default()
}

fn jeloltek(lista: &str) -> Vec<Jelolt> {
    lista
        .split(',')
        .filter_map(|elem| elem.rsplit_once(':'))
        .map(|(utvonal, masodpeldany)| Jelolt::uj(utvonal, masodpeldany == "1"))
        .collect()
}

/// A panel a forrás mért beolvasási eredményével (vagy hibájával).
fn beolvasva(panel: &ImportPanel, kulcs: &str) -> ImportPanel {
    match forras_sora(kulcs)[..] {
        [_, _, "hiba", uzenet] => panel.with_beolvasasi_hiba(uzenet),
        [_, _, idegen, lista] => {
            panel.with_beolvasas(&jeloltek(lista), idegen.parse().unwrap_or(usize::MAX))
        }
        _ => panel.with_beolvasasi_hiba("nincs mért forrás"),
    }
}

fn dcim(kulcs: &str) -> bool {
    forras_sora(kulcs).get(1) == Some(&"1")
}

fn forras(fajta: &str, kulcs: &str) -> Forras {
    let utvonal = format!("$/{kulcs}");
    match fajta {
        "meghajto" => Forras::Meghajto(Meghajto::uj(&utvonal, kulcs, dcim(kulcs))),
        "elozmeny" => Forras::Elozmeny(utvonal),
        "fajlok" => Forras::Fajlok(
            ["F_1.jpg", "F_2.jpg", "F_3.txt"]
                .map(|nev| format!("{utvonal}/{nev}"))
                .to_vec(),
        ),
        _ => Forras::Mappa(utvonal),
    }
}

fn rovid_nev(utvonal: &str) -> &str {
    utvonal.rsplit('/').next().unwrap_or(utvonal)
}

fn utvonal(panel: &ImportPanel, nev: &str) -> String {
    panel
        .elonezet()
        .kepek()
        .iter()
        .map(Kep::utvonal)
        .find(|ut| rovid_nev(ut) == nev)
        .unwrap_or("nincs ilyen jelölt")
        .to_string()
}

fn indulas(parancs: &ImportParancs) -> String {
    let nevek: Vec<&str> = parancs
        .tetelek()
        .iter()
        .map(|kep| rovid_nev(kep.utvonal()))
        .collect();
    format!(
        "indul:{}:{}:{}:{}",
        parancs.elnevezes().azonosito(),
        parancs.masolas_utan().azonosito(),
        parancs.mappanev(),
        nevek.join("+")
    )
}

/// A panel és a nyitott kérdés mögött várakozó parancs a lépés után, a lépés eseményével.
struct Futas {
    panel: ImportPanel,
    varakozo: Option<ImportParancs>,
    esemeny: String,
}

fn keres(panel: ImportPanel, mod_: ImportMod) -> Futas {
    let (varakozo, esemeny) = match panel.keres(mod_) {
        Keres::Tiltott => (None, String::new()),
        Keres::Indul(parancs) => (None, indulas(&parancs)),
        Keres::Kerdez { kerdes, parancs } => (
            Some(parancs),
            format!(
                "kerdes:{}:{}",
                kerdes.igen.angol,
                egy_sorban(&kerdes.uzenet.angol)
            ),
        ),
    };
    Futas {
        panel,
        varakozo,
        esemeny,
    }
}

fn elonezet_lepes(panel: &ImportPanel, fajta: &str, ertek: &str) -> Option<Elonezet> {
    let e = panel.elonezet();
    Some(match fajta {
        "auto" => e.with_auto_kizaras(ertek == "1"),
        "csillag" => e.with_csillag(&utvonal(panel, ertek)),
        "forgat" => {
            let (nev, delta) = ertek.split_once(':')?;
            e.with_forgatas(&utvonal(panel, nev), delta.parse().ok()?)
        }
        "kizar" => e.with_kizaras(&utvonal(panel, ertek)),
        "bevon" => e.with_bevonas(&utvonal(panel, ertek)),
        "mindkizar" => e.with_mind_kizarva(),
        "mindbevon" => e.with_mind_bevonva(),
        "lep" => e.with_lepes(ertek.parse().ok()?),
        "jelol" => e.with_kijeloles_valtas(ertek.parse().ok()?),
        _ => return None,
    })
}

fn lepes(elozo: Futas, muvelet: &str) -> Futas {
    let (fajta, ertek) = muvelet.split_once(':').unwrap_or((muvelet, ""));
    let Futas {
        panel, varakozo, ..
    } = elozo;
    let uj = match fajta {
        "meghajto" | "mappa" | "elozmeny" | "fajlok" => {
            beolvasva(&panel.with_forras(forras(fajta, ertek)), ertek)
        }
        "cel" => panel.with_cel(if ertek == "van" { "$/cel" } else { "" }),
        "nev" => panel.with_mappanev(ertek),
        "mod" => panel.with_elnevezes(Elnevezes::azonositobol(ertek).unwrap_or(Elnevezes::Datum)),
        "utan" => {
            panel.with_masolas_utan(MasolasUtan::azonositobol(ertek).unwrap_or(MasolasUtan::Marad))
        }
        "folyamat" => panel.with_folyamatban(ertek == "1"),
        "keres" => {
            let mod_ = if ertek == "mind" {
                ImportMod::Mind
            } else {
                ImportMod::Kijelolt
            };
            return keres(panel, mod_);
        }
        "enter" => {
            let mod_ = panel.enter_gomb();
            return keres(panel, mod_);
        }
        "igen" | "megse" => {
            let esemeny = match (&varakozo, fajta) {
                (Some(parancs), "igen") => indulas(parancs),
                (Some(_), _) => String::new(),
                (None, _) => "nincs nyitott kérdés".to_string(),
            };
            return Futas {
                panel,
                varakozo: None,
                esemeny,
            };
        }
        "figyelmeztetes" => {
            let esemeny = format!(
                "figyelmeztetes:{}",
                egy_sorban(&panel.figyelmeztetes().angol)
            );
            return Futas {
                panel,
                varakozo,
                esemeny,
            };
        }
        _ => match elonezet_lepes(&panel, fajta, ertek) {
            Some(elonezet) => panel.with_elonezet(elonezet),
            None => {
                return Futas {
                    panel,
                    varakozo,
                    esemeny: format!("ismeretlen lépés: {muvelet}"),
                }
            }
        },
    };
    Futas {
        panel: uj,
        varakozo,
        esemeny: String::new(),
    }
}

fn b(ertek: bool) -> char {
    if ertek {
        '1'
    } else {
        '0'
    }
}

fn kep_lenyomata(kep: &Kep) -> String {
    let mut jelek = String::new();
    for (igaz, jel) in [
        (kep.masodpeldany(), 'D'),
        (kep.kizart(), 'X'),
        (kep.csillag(), 'S'),
        (kep.kijelolt(), 'K'),
    ] {
        if igaz {
            jelek.push(jel);
        }
    }
    format!("{}={jelek}{}", rovid_nev(kep.utvonal()), kep.forgatas())
}

/// A modell állapota a mérő lenyomatának alakjában.
fn lenyomat(futas: &Futas) -> String {
    let panel = &futas.panel;
    let e = panel.elonezet();
    let gombok = panel.gombok();
    let kepek: Vec<String> = e.kepek().iter().map(kep_lenyomata).collect();
    [
        panel.tipp().angol().to_string(),
        [
            gombok.import_all,
            gombok.import_selected,
            e.elozo_engedett(),
            e.kovetkezo_engedett(),
        ]
        .map(b)
        .iter()
        .collect(),
        format!("{}/{}", gombok.kijelolt_darab, e.kijelolt_darab()),
        e.aktualis_sorszam().to_string(),
        kepek.join(","),
        format!(
            "{}:{}",
            b(panel.torolheto_forras()),
            panel.ervenyes_masolas_utan().azonosito()
        ),
        e.masodpeldany_szoveg().unwrap_or_default(),
        panel.talalat_szoveg().unwrap_or_default(),
        b(panel.ures_allapot_szoveg().is_some()).to_string(),
        panel.hiba().unwrap_or_default().to_string(),
        panel.forras().utvonal_szoveg().unwrap_or_default(),
        e.kizaro_felirat().unwrap_or_default().to_string(),
        futas.esemeny.clone(),
    ]
    .join("|")
}

#[test]
fn a_jelenetek_minden_lepese_a_mert_picasapy_szerint_alakul() {
    let mut futas: Option<Futas> = None;
    let mut elteresek = Vec::new();
    let mut lepesek = 0;
    for sor in PICASAPY_JELENETEK.lines() {
        let Some((jelenet, maradek)) = sor.split_once('|') else {
            continue;
        };
        let Some((muvelet, vart)) = maradek.split_once('|') else {
            continue;
        };
        let uj = match futas.take() {
            Some(elozo) if muvelet != "kezdet" => lepes(elozo, muvelet),
            _ => Futas {
                panel: ImportPanel::uj(true),
                varakozo: None,
                esemeny: String::new(),
            },
        };
        let kapott = lenyomat(&uj);
        let vart = crate::programnev::felirat(vart);
        if kapott != vart {
            elteresek.push(format!(
                "{jelenet} / {muvelet}\n  várt:   {vart}\n  kapott: {kapott}"
            ));
        }
        lepesek += 1;
        futas = Some(uj);
    }
    assert!(lepesek > 150, "kevés mért lépés: {lepesek}");
    assert!(
        elteresek.is_empty(),
        "{} eltérés:\n{}",
        elteresek.len(),
        elteresek.join("\n")
    );
}

#[test]
fn a_kartyatorles_figyelmeztetese_minden_tenyre_a_mert_szoveg() {
    let mut sorok = 0;
    for sor in PICASAPY_FIGYELMEZTETES.lines() {
        let [pasztazott, osszes, masod, idegen, angol, magyar] = mezok(sor)[..] else {
            assert!(sor.is_empty(), "hibás mért sor: {sor}");
            continue;
        };
        let tenyek = KartyaTenyek {
            pasztazott: pasztazott == "1",
            osszes: osszes.parse().unwrap_or(usize::MAX),
            masodpeldany: masod.parse().unwrap_or(usize::MAX),
            ismeretlen: idegen.parse().unwrap_or(usize::MAX),
        };
        let szoveg = torles_figyelmeztetes(&tenyek);
        assert_eq!(
            egy_sorban(&szoveg.angol),
            crate::programnev::felirat(angol),
            "{sor}"
        );
        assert_eq!(
            egy_sorban(&szoveg.magyar),
            crate::programnev::felirat(magyar),
            "{sor}"
        );
        sorok += 1;
    }
    assert_eq!(sorok, 48);
}

#[test]
fn a_kezi_mappanev_ervenyessege_a_mert_panel_szerint_dol_el() {
    let mut sorok = 0;
    for sor in PICASAPY_NEVEK.lines() {
        let [nev, ervenyes] = mezok(sor)[..] else {
            continue;
        };
        let nev = jelekbol(nev);
        assert!(nev.is_some(), "nem olvasható név: {sor}");
        assert_eq!(
            ervenyes_mappanev(&nev.unwrap_or_default()),
            ervenyes == "1",
            "{sor}"
        );
        sorok += 1;
    }
    assert!(sorok > 50, "kevés mért név: {sorok}");
}

#[test]
fn a_tarolt_valasztasok_a_mert_panel_szerint_toltodnek_be() {
    let tarolt = |mezo: &'static str| (mezo != "-").then_some(mezo);
    let mut sorok = 0;
    for sor in PICASAPY_VALASZTASOK.lines() {
        let [mod_, utan, vart_mod, vart_utan] = mezok(sor)[..] else {
            continue;
        };
        let valasztas = TaroltValasztas::beolvas(tarolt(mod_), tarolt(utan));
        assert_eq!(valasztas.elnevezes.azonosito(), vart_mod, "{sor}");
        assert_eq!(valasztas.masolas_utan.azonosito(), vart_utan, "{sor}");
        sorok += 1;
    }
    assert_eq!(sorok, 12);
}

#[test]
fn a_meghajtok_felirata_es_torolhetosege_a_mert_panel_szerint_all() {
    let mut sorok = 0;
    for sor in PICASAPY_MEGHAJTOK.lines() {
        let [kulcs, nev, felirat, dcim_van, torolheto] = mezok(sor)[..] else {
            continue;
        };
        let meghajto = Forras::Meghajto(Meghajto::uj(&format!("$/{kulcs}"), nev, dcim_van == "1"));
        assert_eq!(meghajto.felirat_angol().as_deref(), Some(felirat), "{sor}");
        assert_eq!(meghajto.torolheto(), torolheto == "1", "{sor}");
        sorok += 1;
    }
    assert_eq!(sorok, 4);
}

/// A mért fordítás, mindkét nyelven a saját program nevével.
fn forditas(angol: &str) -> String {
    PICASAPY_FORDITASOK
        .lines()
        .map(mezok)
        .find(|sor| {
            sor.get(1)
                .is_some_and(|mert| crate::programnev::felirat(mert) == angol)
        })
        .and_then(|sor| sor.get(2).copied())
        .map_or_else(
            || "nincs mért fordítás".to_owned(),
            crate::programnev::felirat,
        )
}

#[test]
fn a_magyar_feliratok_a_picasapy_forditasaval_egyeznek() {
    for tipp in Tipp::MIND {
        assert_eq!(tipp.magyar(), forditas(tipp.angol()));
    }
    for szoveg in [
        MASOLT_TORLES_KERDES,
        MASOLT_TORLES_IGEN,
        MIND_TORLES_IGEN,
        GOMB_MEGSE,
        GOMB_IMPORT_ALL,
        GOMB_IMPORT_SELECTED,
        KAPCSOLO_MASODPELDANYOK,
    ] {
        assert_eq!(szoveg.magyar, forditas(szoveg.angol), "{}", szoveg.angol);
    }
}
