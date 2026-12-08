//! A rejtett mappák jelszóajánlatának tesztjei (#329).
//!
//! A mérce a `docs/specs/picasa-mappakezelo.md` #5700 táblája. A mért táblákat a
//! `tests/gyujtemeny_jelszo_ajanlat_meres.py` méri a futtatott PicasaPy-n (a valódi
//! `toggleFolderHidden` és `moveFolderToCollection`, a `MainWindowDialogStack.qml` ajánlata és
//! jelszópárbeszéde, valódi kattintásokkal és billentyűkkel) és ágyazza be a
//! `tests/data/gyujtemeny_jelszo_ajanlat_mintak.rs` fájlba; a mért fa a PicasaPy `f344ecf32`
//! commitja.
//!
//! - `AJANLAT_JELENETEK` és `AJANLAT_FOKUSZ`: `név|kezdet|tárolt lenyomat`, utána `név|lépés|` és
//!   `jelszóablak|lenyomat|tárolt beállítás|ajánlatok száma|ajánlat`. A nyitott ajánlat mezői
//!   `cím|üzenet|igen|nem|mégse látszik|jelölő felirata|jelölve|fókusz`, zárva `-`. A
//!   beállítás hiányzó kulcsnál `-`, különben `=érték`.
//! - `AJANLAT_FELTETEL`: `parancs|tárolt lenyomat|feloldva|némítva|ajánlatok száma`.
//! - `AJANLAT_BEALLITAS`: `tárolt beállítás|ajánlatok száma` egy elrejtésre.
//! - `AJANLAT_FORDITASOK`: `kontextus|angol|magyar`.
//!
//! Az `irhatatlan=x` és az `eltunik=x` lépés egy elrejtés lemezhiba mellett (írhatatlan ini,
//! eltűnt mappa). A modellnek nincs lemeze, ezért ezek is az `Elrejtes` parancsot adják neki, és
//! a modell sorának a hibás elrejtés után mért sorral kell egyeznie. Azt, hogy a bekötött hívó
//! hiba mellett is `Elrejtes` parancsot ad, ez a teszt nem fedi.

use super::meres_tesztek::{bit, mod_azonosito, sorok};
use super::*;

#[path = "../tests/data/gyujtemeny_jelszo_ajanlat_mintak.rs"]
mod mintak;

use mintak::*;

const SO: So = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
const TITOK: &str = "201016e8206a5f42aa527090511504d5";
/// A tárolt beállítás, amely elnémítja az ajánlatot.
const NEMITVA: Option<&str> = Some("true");

fn rejtett(lenyomat: &str, feloldva: bool) -> GyujtemenyAllapot {
    GyujtemenyAllapot {
        cel: Cel::RejtettMappak,
        lenyomat: Lenyomat::tarolt(lenyomat),
        feloldva,
    }
}

fn uj_ajanlat() -> Result<JelszoAjanlat, String> {
    rejtett("", false)
        .jelszoajanlat(MappaParancs::Elrejtes, None)
        .ok_or_else(|| "nincs ajánlat".to_string())
}

fn parancs(nev: &str) -> Result<MappaParancs, String> {
    match nev {
        "rejt" | "athelyez" | "irhatatlan" | "eltunik" => Ok(MappaParancs::Elrejtes),
        "fed" => Ok(MappaParancs::Felfedes),
        _ => Err(format!("ismeretlen parancs: {nev}")),
    }
}

/// Egy mért jelenet visszajátszása a modellen.
struct Futas {
    allapot: GyujtemenyAllapot,
    beallitas: Option<String>,
    ajanlat: Option<JelszoAjanlat>,
    fokusz: AjanlatElem,
    parbeszed: Option<JelszoParbeszed>,
    ajanlatok: u32,
}

impl Futas {
    fn kezdet(lenyomat: &str) -> Self {
        Self {
            allapot: rejtett(lenyomat, false),
            beallitas: None,
            ajanlat: None,
            fokusz: JelszoAjanlat::KEZDO_FOKUSZ,
            parbeszed: None,
            ajanlatok: 0,
        }
    }

    fn lepj(&mut self, lepes: &str) -> Result<(), String> {
        let (muvelet, ertek) = lepes.split_once('=').unwrap_or((lepes, ""));
        match muvelet {
            "rejt" | "athelyez" | "fed" | "irhatatlan" | "eltunik" => {
                self.mappaparancs(parancs(muvelet)?);
            }
            // a nézetkapcsoló nem mappaparancs
            "nezet" => {}
            "ujra" => {
                self.ajanlat = None;
                self.parbeszed = None;
                self.allapot.feloldva = false;
            }
            "jelol" | "fokusz" | "igen" | "nem" | "escape" | "enter" => {
                self.ajanlatlepes(muvelet, ertek)?;
            }
            _ => self.jelszolepes(muvelet, ertek)?,
        }
        Ok(())
    }

    fn mappaparancs(&mut self, parancs: MappaParancs) {
        let ajanlat = self
            .allapot
            .jelszoajanlat(parancs, self.beallitas.as_deref());
        if let Some(ajanlat) = ajanlat {
            self.ajanlat = Some(ajanlat);
            self.fokusz = JelszoAjanlat::KEZDO_FOKUSZ;
            self.ajanlatok += 1;
        }
    }

    fn ajanlatlepes(&mut self, muvelet: &str, ertek: &str) -> Result<(), String> {
        let ajanlat = self
            .ajanlat
            .clone()
            .ok_or_else(|| format!("nincs nyitott ajánlat: {muvelet}"))?;
        let valasz = match muvelet {
            "jelol" => {
                self.fokusz = AjanlatElem::Jelolo;
                AjanlatValasz::Nyitva(ajanlat.with_jelolt(!ajanlat.jelolt()))
            }
            "fokusz" => {
                self.fokusz = match ertek {
                    "i" => AjanlatElem::Igen,
                    "n" => AjanlatElem::Nem,
                    _ => return Err(format!("ismeretlen fókusz: {ertek}")),
                };
                AjanlatValasz::Nyitva(ajanlat)
            }
            "igen" => AjanlatValasz::Lezarva(ajanlat.elfogadas()),
            "nem" => AjanlatValasz::Lezarva(ajanlat.elutasitas()),
            "escape" => AjanlatValasz::Lezarva(ajanlat.bezaras()),
            _ => ajanlat.enter(self.fokusz),
        };
        match valasz {
            AjanlatValasz::Nyitva(ajanlat) => self.ajanlat = Some(ajanlat),
            AjanlatValasz::Lezarva(lezaras) => {
                self.ajanlat = None;
                if let Some(ertek) = lezaras.beallitas {
                    self.beallitas = Some(ertek.to_string());
                }
                self.parbeszed = lezaras.parbeszed;
            }
        }
        Ok(())
    }

    fn jelszolepes(&mut self, muvelet: &str, ertek: &str) -> Result<(), String> {
        if muvelet == "torol_jelszo" {
            let valasz = JelszoParbeszed::megnyit(self.allapot.clone())
                .with_mezo(Mezo::Jelenlegi, ertek)
                .eltavolitas();
            self.jelszovalasz(valasz);
            return Ok(());
        }
        let p = self
            .parbeszed
            .clone()
            .ok_or_else(|| format!("nincs nyitott jelszópárbeszéd: {muvelet}"))?;
        let valasz = match muvelet {
            "U" => Valasz::Nyitva(p.with_mezo(Mezo::Uj, ertek)),
            "E" => Valasz::Nyitva(p.with_mezo(Mezo::Ellenorzes, ertek)),
            "kuld" => p.bekuldes(&SO),
            "megse" => Valasz::Lezarva(p.megse()),
            _ => return Err(format!("ismeretlen lépés: {muvelet}")),
        };
        self.jelszovalasz(valasz);
        Ok(())
    }

    fn jelszovalasz(&mut self, valasz: Valasz) {
        match valasz {
            Valasz::Nyitva(parbeszed) => self.parbeszed = Some(parbeszed),
            Valasz::Lezarva(lezaras) => {
                self.allapot = self.allapot.alkalmaz(&lezaras);
                self.parbeszed = None;
            }
        }
    }

    fn lenyomat(&self) -> String {
        let jelszoablak = self.parbeszed.as_ref().map_or_else(
            || "-".to_string(),
            |p| {
                let rejtett = bit(p.allapot().cel == Cel::RejtettMappak);
                format!("{}:{rejtett}", mod_azonosito(p.uzemmod()))
            },
        );
        let beallitas = self
            .beallitas
            .as_ref()
            .map_or_else(|| "-".to_string(), |ertek| format!("={ertek}"));
        let ajanlat = self.ajanlat.as_ref().map_or_else(
            || "-".to_string(),
            |a| {
                let fokusz = match self.fokusz {
                    AjanlatElem::Igen => "i",
                    AjanlatElem::Nem => "n",
                    AjanlatElem::Jelolo => "j",
                };
                // a modellnek nincs Mégse gombja: a mért mező `0`
                [
                    a.cim().angol,
                    a.uzenet().angol,
                    a.igen_gomb().angol,
                    a.nem_gomb().angol,
                    "0",
                    a.jelolo_felirat().angol,
                    bit(a.jelolt()),
                    fokusz,
                ]
                .join("|")
            },
        );
        format!(
            "{jelszoablak}|{}|{beallitas}|{}|{ajanlat}",
            self.allapot.lenyomat.szoveg(),
            self.ajanlatok
        )
    }
}

/// Egy tábla összes jelenetének visszajátszása; a visszatérés a jelenetek és a lépések száma.
fn visszajatszva(tabla: &str) -> Result<(u32, u32), String> {
    let mut futas: Option<Futas> = None;
    let (mut jelenetek, mut lepesek) = (0, 0);
    for sor in sorok(tabla)? {
        let [nev, lepes, mert @ ..] = &sor[..] else {
            return Err(format!("hibás sor: {sor:?}"));
        };
        if lepes == "kezdet" {
            let lenyomat = mert.first().ok_or("hibás kezdősor")?;
            futas = Some(Futas::kezdet(lenyomat));
            jelenetek += 1;
            continue;
        }
        let futas = futas.as_mut().ok_or("nincs kezdősor")?;
        futas
            .lepj(lepes)
            .map_err(|hiba| format!("{nev} / {lepes}: {hiba}"))?;
        assert_eq!(futas.lenyomat(), mert.join("|"), "{nev} / {lepes}");
        lepesek += 1;
    }
    Ok((jelenetek, lepesek))
}

#[test]
fn a_jelszoajanlat_jelenetei_a_meres_szerinti() -> Result<(), String> {
    assert_eq!(visszajatszva(AJANLAT_JELENETEK)?, (12, 62));
    Ok(())
}

#[test]
fn az_enter_a_fokuszban_allo_gombot_nyomja_a_meres_szerinti() -> Result<(), String> {
    assert_eq!(visszajatszva(AJANLAT_FOKUSZ)?, (3, 16));
    Ok(())
}

#[test]
fn az_ajanlat_feltetele_a_meres_szerinti() -> Result<(), String> {
    let tabla = sorok(AJANLAT_FELTETEL)?;
    assert_eq!(tabla.len(), 48);
    for sor in tabla {
        let [muvelet, lenyomat, feloldva, nemitva, szam] = &sor[..] else {
            return Err(format!("hibás sor: {sor:?}"));
        };
        let beallitas = if nemitva == "1" { NEMITVA } else { None };
        let ajanlat =
            rejtett(lenyomat, feloldva == "1").jelszoajanlat(parancs(muvelet)?, beallitas);
        assert_eq!(bit(ajanlat.is_some()), szam, "{sor:?}");
    }
    Ok(())
}

#[test]
fn a_tarolt_beallitas_nemitasa_a_meres_szerinti() -> Result<(), String> {
    let tabla = sorok(AJANLAT_BEALLITAS)?;
    assert_eq!(tabla.len(), 10);
    for sor in tabla {
        let [tarolt, szam] = &sor[..] else {
            return Err(format!("hibás sor: {sor:?}"));
        };
        let ajanlat =
            rejtett("", false).jelszoajanlat(MappaParancs::Elrejtes, tarolt.strip_prefix('='));
        assert_eq!(bit(ajanlat.is_some()), szam, "{tarolt:?}");
    }
    Ok(())
}

#[test]
fn az_ajanlat_feliratai_a_picasapy_forditasaval_egyeznek() -> Result<(), String> {
    let feliratok = [
        AJANLAT_CIM,
        AJANLAT_UZENET,
        AJANLAT_IGEN,
        AJANLAT_NEM,
        AJANLAT_NE_KERDEZZE,
    ];
    let tabla = sorok(AJANLAT_FORDITASOK)?;
    assert_eq!(tabla.len(), feliratok.len());
    for (sor, felirat) in tabla.iter().zip(feliratok) {
        let [_, angol, magyar] = &sor[..] else {
            return Err(format!("hibás sor: {sor:?}"));
        };
        assert_eq!(felirat.angol, angol);
        assert_eq!(felirat.magyar, magyar);
    }
    Ok(())
}

#[test]
fn csak_a_jelszo_nelkuli_rejtett_mappak_elrejtese_ajanl_jelszot() {
    let nincs = rejtett("", false);
    assert!(nincs.jelszoajanlat(MappaParancs::Elrejtes, None).is_some());
    assert_eq!(nincs.jelszoajanlat(MappaParancs::Felfedes, None), None);
    for feloldva in [false, true] {
        let van = rejtett(TITOK, feloldva);
        assert_eq!(van.jelszoajanlat(MappaParancs::Elrejtes, None), None);
    }
    let gyujtemeny = GyujtemenyAllapot {
        cel: Cel::Gyujtemeny("Család".to_string()),
        ..nincs
    };
    assert_eq!(gyujtemeny.jelszoajanlat(MappaParancs::Elrejtes, None), None);
}

#[test]
fn a_bejelolt_ne_kerdezze_ujra_mindket_gombnal_elnemitja_a_kovetkezo_ajanlatot(
) -> Result<(), String> {
    let jelolt = uj_ajanlat()?.with_jelolt(true);
    for lezaras in [jelolt.elfogadas(), jelolt.elutasitas()] {
        assert_eq!(lezaras.beallitas, Some(AJANLAT_NEMITO_ERTEK));
        let kovetkezo = rejtett("", false).jelszoajanlat(MappaParancs::Elrejtes, lezaras.beallitas);
        assert_eq!(kovetkezo, None);
    }
    Ok(())
}

#[test]
fn jeloles_nelkul_egyik_dontes_sem_irja_a_beallitast() -> Result<(), String> {
    let ajanlat = uj_ajanlat()?;
    assert!(!ajanlat.jelolt(), "a jelölő üresen indul");
    let vissza = ajanlat.with_jelolt(true).with_jelolt(false);
    for lezaras in [
        ajanlat.elfogadas(),
        ajanlat.elutasitas(),
        vissza.elfogadas(),
        vissza.elutasitas(),
    ] {
        assert_eq!(lezaras.beallitas, None);
    }
    Ok(())
}

#[test]
fn a_bezaras_bejelolt_jelolovel_sem_ir_es_nem_nyit_semmit() -> Result<(), String> {
    for ajanlat in [uj_ajanlat()?, uj_ajanlat()?.with_jelolt(true)] {
        assert_eq!(
            ajanlat.bezaras(),
            AjanlatLezaras {
                beallitas: None,
                parbeszed: None,
            }
        );
    }
    Ok(())
}

#[test]
fn csak_az_elfogadott_ajanlat_nyit_jelszoparbeszedet() -> Result<(), String> {
    let ajanlat = uj_ajanlat()?.with_jelolt(true);
    assert_eq!(ajanlat.elutasitas().parbeszed, None);
    let parbeszed = ajanlat.elfogadas().parbeszed.ok_or("nincs párbeszéd")?;
    assert_eq!(parbeszed.uzemmod(), Mod::Beallitas);
    assert_eq!(parbeszed.allapot().cel, Cel::RejtettMappak);
    assert_eq!(parbeszed.figyelmeztetes(), Some(HATOKOR_FIGYELMEZTETES));
    assert!(parbeszed.erosebb_lathato());
    Ok(())
}

#[test]
fn az_enter_a_fokuszban_allo_elemet_nyomja() -> Result<(), String> {
    assert_eq!(JelszoAjanlat::KEZDO_FOKUSZ, AjanlatElem::Igen);
    let ajanlat = uj_ajanlat()?.with_jelolt(true);
    assert_eq!(
        ajanlat.enter(AjanlatElem::Igen),
        AjanlatValasz::Lezarva(ajanlat.elfogadas())
    );
    assert_eq!(
        ajanlat.enter(AjanlatElem::Nem),
        AjanlatValasz::Lezarva(ajanlat.elutasitas())
    );
    assert_eq!(
        ajanlat.enter(AjanlatElem::Jelolo),
        AjanlatValasz::Nyitva(ajanlat.clone())
    );
    Ok(())
}
