//! A gyűjtemény-jelszó modelljének mért tesztjei (#329).
//!
//! A táblákat a `tests/gyujtemeny_jelszo_meres.py` méri a futtatott PicasaPy-n (a valódi
//! `CollectionPasswordDialog.qml` a valódi jelszókezelő osztályok mögött, valódi kattintásokkal) és
//! ágyazza be a `tests/data/gyujtemeny_jelszo_mintak.rs` fájlba; a mért fa a PicasaPy `f344ecf32`
//! commitja. A mérő `--check` kapcsolója a táblákat veti össze a méréssel. A jelszavak
//! mintaértékek, a láthatatlan jelek, a `|` és a `\` `\{kódpont}` alakban állnak.
//!
//! - `PICASAPY_MD5`: `jelszó|Picasa-lenyomat`.
//! - `PICASAPY_MODERN`: `jelszó|só hexában|erősebb lenyomat`.
//! - `PICASAPY_EGYEZIK`: `tárolt|jelszó|egyezik`.
//! - `PICASAPY_ELTERO_LENYOMATOK`: `fajta|tárolt vagy jelszó|jelszó|PicasaPy eredménye`.
//! - `PICASAPY_JELENETEK` és `PICASAPY_ELTERO_JELENETEK`: `név|kezdet|cél|tárolt|feloldva|kapcsoló`,
//!   utána `név|lépés|` és a [`Futas::lenyomat`] mezői (zárt párbeszédnél `zarva|...`).
//! - `PICASAPY_KAPCSOLO`: `jelszó|feloldva|tárolt kapcsoló|látszik|jelszót kér|utána látszik|
//!   utána tárolt`.
//! - `PICASAPY_FORDITASOK`: `kontextus|angol|magyar`.
//!
//! A fő jelenettáblában a modell két helyen tér el a PicasaPy-tól, ezt a [`spec_szerint`]
//! vezeti át a mért soron; a többi eltérés külön tesztben áll, a mért PicasaPy-sorral együtt.

use super::*;

#[path = "../tests/data/gyujtemeny_jelszo_mintak.rs"]
mod mintak;

use mintak::*;

const REJTETT: &str = "rejtett";
const SO: So = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];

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

/// A tábla sorai, mezőnként visszaalakítva.
pub(super) fn sorok(tabla: &str) -> Result<Vec<Vec<String>>, String> {
    tabla
        .lines()
        .map(|sor| {
            sor.split('|')
                .map(|mezo| jelekbol(mezo).ok_or_else(|| format!("hibás mező: {mezo}")))
                .collect()
        })
        .collect()
}

pub(super) fn bit(ertek: bool) -> &'static str {
    if ertek {
        "1"
    } else {
        "0"
    }
}

pub(super) fn mod_azonosito(uzemmod: Mod) -> &'static str {
    match uzemmod {
        Mod::Beallitas => "set",
        Mod::Kezeles => "manage",
        Mod::Csere => "change",
    }
}

#[test]
fn a_picasa_lenyomat_a_meres_szerinti() -> Result<(), String> {
    let tabla = sorok(PICASAPY_MD5)?;
    assert_eq!(tabla.len(), 17);
    for sor in tabla {
        let [jelszo, vart] = &sor[..] else {
            return Err(format!("hibás sor: {sor:?}"));
        };
        let jelszo = Jelszo::uj(jelszo);
        let lenyomat = Lenyomat::picasa(&jelszo);
        assert_eq!(lenyomat.szoveg(), vart, "{}", jelszo.szoveg());
        assert!(lenyomat.picasa_alaku() && !lenyomat.erosebb_alaku());
        assert!(lenyomat.egyezik(&jelszo));
    }
    Ok(())
}

#[test]
fn az_erosebb_lenyomat_bajtra_a_meres_szerinti() -> Result<(), String> {
    let tabla = sorok(PICASAPY_MODERN)?;
    assert_eq!(tabla.len(), 2);
    let so_hexa: String = SO.iter().map(|b| format!("{b:02x}")).collect();
    for sor in tabla {
        let [jelszo, so, vart] = &sor[..] else {
            return Err(format!("hibás sor: {sor:?}"));
        };
        assert_eq!(so, &so_hexa);
        let jelszo = Jelszo::uj(jelszo);
        let lenyomat = Lenyomat::erosebb(&jelszo, &SO);
        assert_eq!(lenyomat.szoveg(), vart);
        assert!(lenyomat.erosebb_alaku() && !lenyomat.picasa_alaku());
        assert!(lenyomat.egyezik(&jelszo));
    }
    Ok(())
}

#[test]
fn az_egyezes_a_meres_szerinti() -> Result<(), String> {
    let tabla = sorok(PICASAPY_EGYEZIK)?;
    assert!(tabla.len() > 90, "{}", tabla.len());
    for sor in tabla {
        let [tarolt, jelszo, vart] = &sor[..] else {
            return Err(format!("hibás sor: {sor:?}"));
        };
        let egyezik = Lenyomat::tarolt(tarolt).egyezik(&Jelszo::uj(jelszo));
        assert_eq!(bit(egyezik), vart, "{tarolt:?} / {jelszo:?}");
    }
    Ok(())
}

#[test]
fn ahol_a_modell_a_lenyomatban_eltero_a_meres_szerint() -> Result<(), String> {
    let tabla = sorok(PICASAPY_ELTERO_LENYOMATOK)?;
    let mut fajtak = Vec::new();
    for sor in &tabla {
        let [fajta, elso, jelszo, picasapy] = &sor[..] else {
            return Err(format!("hibás sor: {sor:?}"));
        };
        match fajta.as_str() {
            // a PicasaPy `int()`-je laza körszámot is elfogad; a jelszókapu zárva marad
            "laza_korszam" => {
                assert_eq!(picasapy, "1", "{elso:?}");
                assert!(
                    !Lenyomat::tarolt(elso).egyezik(&Jelszo::uj(jelszo)),
                    "{elso:?}"
                );
            }
            // a PicasaPy itt kivétellel megáll, a modell nem egyezést mond
            "tul_nagy_korszam" => {
                assert_eq!(picasapy, "OverflowError");
                assert!(!Lenyomat::tarolt(elso).egyezik(&Jelszo::uj(jelszo)));
            }
            // az eredeti Picasa NUL-ig számolja a jelszó hosszát (spec), a PicasaPy nem
            "nul_utan" => {
                assert!(elso.contains('\0'));
                assert_ne!(Lenyomat::picasa(&Jelszo::uj(elso)).szoveg(), picasapy);
            }
            "nul_elott" => {
                let teljes = format!("{elso}\0tok");
                assert_eq!(Lenyomat::picasa(&Jelszo::uj(&teljes)).szoveg(), picasapy);
            }
            _ => return Err(format!("ismeretlen fajta: {fajta}")),
        }
        fajtak.push(fajta.clone());
    }
    assert_eq!(fajtak.len(), 11);
    Ok(())
}

/// Egy mért jelenet visszajátszása a modellen.
struct Futas {
    allapot: GyujtemenyAllapot,
    kapcsolo: bool,
    parbeszed: Option<JelszoParbeszed>,
}

impl Futas {
    /// A `név|kezdet|cél|tárolt|feloldva|kapcsoló` sorból.
    fn kezdet(sor: &[String]) -> Result<Self, String> {
        let [_, kezdet, cel, tarolt, feloldva, kapcsolo] = sor else {
            return Err(format!("hibás kezdősor: {sor:?}"));
        };
        if kezdet != "kezdet" {
            return Err(format!("nem kezdősor: {sor:?}"));
        }
        let cel = if cel == REJTETT {
            Cel::RejtettMappak
        } else {
            Cel::Gyujtemeny(cel.clone())
        };
        Ok(Self {
            allapot: GyujtemenyAllapot {
                cel,
                lenyomat: Lenyomat::tarolt(tarolt),
                feloldva: feloldva == "1",
            },
            kapcsolo: kapcsolo == "1",
            parbeszed: None,
        })
    }

    fn lepj(&mut self, lepes: &str) -> Result<(), String> {
        if lepes == "ujra" {
            self.allapot.feloldva = false;
            self.parbeszed = None;
            return Ok(());
        }
        if lepes == "nyit" {
            self.parbeszed = Some(JelszoParbeszed::megnyit(self.allapot.clone()));
            return Ok(());
        }
        let p = self
            .parbeszed
            .clone()
            .ok_or_else(|| format!("zárt párbeszédre lépés: {lepes}"))?;
        let (muvelet, ertek) = lepes.split_once('=').unwrap_or((lepes, ""));
        let mezo = |betu: &str| match betu {
            "J" => Ok(Mezo::Jelenlegi),
            "U" => Ok(Mezo::Uj),
            "E" => Ok(Mezo::Ellenorzes),
            _ => Err(format!("ismeretlen mező: {betu}")),
        };
        let valasz = match muvelet {
            "J" | "U" | "E" => Valasz::Nyitva(p.with_mezo(mezo(muvelet)?, ertek)),
            "M" => Valasz::Nyitva(p.with_erosebb(ertek == "1")),
            "kuld" => p.bekuldes(&SO),
            "enter" => p.enter(mezo(ertek)?, &SO),
            "csere" => Valasz::Nyitva(p.csere_kerese()),
            "torol" => p.eltavolitas(),
            "megse" => Valasz::Lezarva(p.megse()),
            _ => return Err(format!("ismeretlen lépés: {lepes}")),
        };
        self.alkalmaz(valasz);
        Ok(())
    }

    fn alkalmaz(&mut self, valasz: Valasz) {
        match valasz {
            Valasz::Nyitva(parbeszed) => self.parbeszed = Some(parbeszed),
            Valasz::Lezarva(lezaras) => {
                self.allapot = self.allapot.alkalmaz(&lezaras);
                self.kapcsolo = lezaras.rejtett_kapcsolo.unwrap_or(self.kapcsolo);
                self.parbeszed = None;
            }
        }
    }

    fn tarolo_mezok(&self) -> String {
        let kapcsolo = match self.allapot.cel {
            Cel::RejtettMappak => format!(
                "{}:{}",
                bit(self.allapot.rejtettek_latszanak(self.kapcsolo)),
                bit(self.kapcsolo)
            ),
            Cel::Gyujtemeny(_) => "-".to_string(),
        };
        format!(
            "{}|{}|{kapcsolo}",
            self.allapot.lenyomat.szoveg(),
            bit(self.allapot.jelszo_kell())
        )
    }

    /// `nyitva|mód|cím|kérdés|láthatók JUE|J|U|E|gomb|küldhető|kezelőgombok|eltérés|hiba|
    /// pipa látható és bekapcsolt|tárolt|zárolt|kapcsoló`, zárva `zarva|tárolt|zárolt|kapcsoló`.
    fn lenyomat(&self) -> String {
        let tarolo = self.tarolo_mezok();
        let Some(p) = &self.parbeszed else {
            return format!("zarva|{tarolo}");
        };
        let mezok = [Mezo::Jelenlegi, Mezo::Uj, Mezo::Ellenorzes];
        let lathatok: String = mezok.iter().map(|m| bit(p.mezo_lathato(*m))).collect();
        let tartalom = mezok.map(|m| p.mezo(m).to_string()).join("|");
        let kezelo = bit(p.kezelo_gombok_lathatok());
        [
            "nyitva",
            mod_azonosito(p.uzemmod()),
            p.cim().angol,
            p.kerdes().angol,
            &lathatok,
            &tartalom,
            p.bekuldes_gomb().angol,
            bit(p.bekuldheto()),
            &format!("{kezelo}{kezelo}"),
            bit(p.eltero_jelzes().is_some()),
            "",
            &format!("{}{}", bit(p.erosebb_lathato()), bit(p.erosebb())),
            &tarolo,
        ]
        .join("|")
    }
}

const HIBAMEZO: usize = 12;

/// A mért PicasaPy-sor a spec szerinti modellre átvezetve:
///
/// - hibaüzenet nincs (a `Please provide a valid password` a spec szerint a webszerveré), és az
///   elutasított művelet kiüríti a jelenlegi jelszó mezőjét: a bekérő ismétlődik;
/// - két üres új mezőnél a beküldés élő: az üres új jelszó töröl.
fn spec_szerint(lepes: &str, mert: &[String]) -> Vec<String> {
    let mut sor = mert.to_vec();
    if sor.first().map(String::as_str) != Some("nyitva") || sor.len() <= HIBAMEZO {
        return sor;
    }
    let muvelet = ["kuld", "csere", "torol"].contains(&lepes) || lepes.starts_with("enter=");
    if !sor[HIBAMEZO].is_empty() {
        sor[HIBAMEZO] = String::new();
        if muvelet {
            sor[5] = String::new();
            sor[9] = bit(sor[1] != "manage" && sor[6] == sor[7]).to_string();
        }
    }
    if sor[1] != "manage" && sor[6].is_empty() && sor[7].is_empty() {
        sor[9] = "1".to_string();
    }
    sor
}

/// Egy tábla egy jelenetének sorai.
fn jelenet(tabla: &str, nev: &str) -> Result<Vec<Vec<String>>, String> {
    let ki: Vec<Vec<String>> = sorok(tabla)?
        .into_iter()
        .filter(|sor| sor.first().map(String::as_str) == Some(nev))
        .collect();
    if ki.is_empty() {
        return Err(format!("nincs ilyen jelenet: {nev}"));
    }
    Ok(ki)
}

#[test]
fn a_jelenetek_a_meres_szerinti() -> Result<(), String> {
    let mut futas: Option<Futas> = None;
    let mut lepesek = 0;
    let mut jelenetek = 0;
    for sor in sorok(PICASAPY_JELENETEK)? {
        let [nev, lepes, ..] = &sor[..] else {
            return Err(format!("hibás sor: {sor:?}"));
        };
        if lepes == "kezdet" {
            futas = Some(Futas::kezdet(&sor)?);
            jelenetek += 1;
            continue;
        }
        let futas = futas.as_mut().ok_or("nincs kezdősor")?;
        futas.lepj(lepes)?;
        let vart = spec_szerint(lepes, &sor[2..]).join("|");
        assert_eq!(futas.lenyomat(), vart, "{nev} / {lepes}");
        lepesek += 1;
    }
    assert_eq!(jelenetek, 15);
    assert!(lepesek > 140, "{lepesek}");
    Ok(())
}

/// A jelenet visszajátszása; a visszatérés a modell lenyomata minden lépés után, a mért sorral.
fn visszajatszva(nev: &str) -> Result<Vec<(String, String, String)>, String> {
    let sorok = jelenet(PICASAPY_ELTERO_JELENETEK, nev)?;
    let (elso, tobbi) = sorok.split_first().ok_or("üres jelenet")?;
    let mut futas = Futas::kezdet(elso)?;
    tobbi
        .iter()
        .map(|sor| {
            let lepes = sor.get(1).ok_or("hibás sor")?;
            futas.lepj(lepes)?;
            Ok((lepes.clone(), futas.lenyomat(), sor[2..].join("|")))
        })
        .collect()
}

const TITOK: &str = "201016e8206a5f42aa527090511504d5";

#[test]
fn feloldott_gyujtemenynel_a_csere_nem_ker_jelenlegi_jelszot_a_spec_szerint() -> Result<(), String>
{
    let lepesek = jelenet(PICASAPY_ELTERO_JELENETEK, "feloldott_csere")?;
    // a PicasaPy feloldott gyűjteménynél is a jelenlegi jelszót kéri
    assert!(lepesek[2].join("|").contains("|csere|nyitva|manage|"));
    assert!(lepesek[4]
        .join("|")
        .contains("|Please provide a valid password|"));
    let mut futas = Futas::kezdet(&lepesek[0])?;
    futas.lepj("nyit")?;
    futas.lepj("csere")?;
    assert_eq!(
        futas.lenyomat(),
        format!(
            "nyitva|change|Password Entry|Please enter a password to use for this collection|\
             011||||Add/Change a password...|1|00|0||00|{TITOK}|0|-"
        )
    );
    Ok(())
}

#[test]
fn feloldott_gyujtemenynel_a_torles_gomb_nem_ker_jelszot_a_spec_szerint() -> Result<(), String> {
    let lepesek = visszajatszva("feloldott_eltavolitas")?;
    let (_, modell, picasapy) = lepesek.last().ok_or("üres")?;
    assert!(picasapy.contains("|Please provide a valid password|"));
    assert_eq!(modell, "zarva||0|-");
    Ok(())
}

#[test]
fn feloldott_rejtett_mappaknal_a_csere_a_spec_szerint_indul() -> Result<(), String> {
    let lepesek = visszajatszva("feloldott_rejtett")?;
    let (lepes, modell, picasapy) = &lepesek[1];
    assert_eq!(lepes, "csere");
    assert!(picasapy.starts_with("nyitva|manage|"));
    assert!(modell.starts_with("nyitva|change|"), "{modell}");
    assert!(modell.contains("|011||||"), "{modell}");
    Ok(())
}

#[test]
fn a_valtozatlan_jelszo_cseret_a_gyujtemenynel_a_picasapy_szerint_nem_fogadja_el(
) -> Result<(), String> {
    let lepesek = visszajatszva("valtozatlan_jelszo")?;
    for (lepes, modell, picasapy) in &lepesek {
        let sor: Vec<String> = picasapy.split('|').map(str::to_string).collect();
        // itt nem rossz jelszó az elutasítás oka: a mezők megmaradnak
        assert_eq!(modell, &spec_szerint("", &sor).join("|"), "{lepes}");
    }
    let (_, modell, picasapy) = lepesek.last().ok_or("üres")?;
    assert!(picasapy.contains("|Please provide a valid password|"));
    assert!(modell.starts_with("nyitva|change|"), "{modell}");
    assert!(modell.contains("|titok|titok|titok|"), "{modell}");
    Ok(())
}

#[test]
fn a_valtozatlan_jelszo_a_rejtett_mappaknal_elfogadott() -> Result<(), String> {
    for (lepes, modell, picasapy) in visszajatszva("valtozatlan_rejtett")? {
        let sor: Vec<String> = picasapy.split('|').map(str::to_string).collect();
        assert_eq!(modell, spec_szerint(&lepes, &sor).join("|"), "{lepes}");
    }
    Ok(())
}

#[test]
fn az_ures_uj_jelszo_beallitaskor_a_spec_szerint_bekuldheto() -> Result<(), String> {
    let lepesek = visszajatszva("ures_uj")?;
    let (_, nyitott, picasapy) = &lepesek[0];
    assert!(picasapy.contains("|Add/Change a password...|0|"));
    assert!(nyitott.contains("|Add/Change a password...|1|"));
    let (_, bekuldve, picasapy) = &lepesek[1];
    assert!(picasapy.starts_with("nyitva|set|"));
    assert_eq!(bekuldve, "zarva||0|-");
    Ok(())
}

#[test]
fn a_rejtett_kepek_kapcsoloja_a_meres_szerinti() -> Result<(), String> {
    let tabla = sorok(PICASAPY_KAPCSOLO)?;
    assert_eq!(tabla.len(), 8);
    for sor in tabla {
        let [van, feloldva, kapcsolo, latszik, ker, utana, tarolt_utana] = &sor[..] else {
            return Err(format!("hibás sor: {sor:?}"));
        };
        let allapot = GyujtemenyAllapot {
            cel: Cel::RejtettMappak,
            lenyomat: Lenyomat::tarolt(if van == "1" { TITOK } else { "" }),
            feloldva: feloldva == "1",
        };
        let tarolt = kapcsolo == "1";
        assert_eq!(bit(allapot.rejtettek_latszanak(tarolt)), latszik, "{sor:?}");
        let uj_tarolt = match allapot.rejtett_kepek_kapcsolo(tarolt) {
            KapcsoloValasz::Atallit(uj) => {
                assert_eq!(ker, "0", "{sor:?}");
                uj
            }
            KapcsoloValasz::JelszotKer(parbeszed) => {
                assert_eq!(ker, "1", "{sor:?}");
                assert_eq!(parbeszed.uzemmod(), Mod::Kezeles);
                tarolt
            }
        };
        assert_eq!(bit(uj_tarolt), tarolt_utana, "{sor:?}");
        assert_eq!(
            bit(allapot.rejtettek_latszanak(uj_tarolt)),
            utana,
            "{sor:?}"
        );
    }
    Ok(())
}

#[test]
fn a_feliratok_a_picasapy_forditasaival_egyeznek() -> Result<(), String> {
    let feliratok = [
        CIM,
        KERDES_HASZNALAT,
        KERDES_MEGNYITAS,
        ELLENORZES_SUGO,
        NEM_EGYEZNEK,
        GOMB_MEGADAS,
        GOMB_TORLES,
        GOMB_MEGNYITAS,
        GOMB_MEGSE,
        KAPCSOLO_EROSEBB,
        HATOKOR_FIGYELMEZTETES,
    ];
    let tabla = sorok(PICASAPY_FORDITASOK)?;
    assert_eq!(tabla.len(), feliratok.len());
    for (sor, felirat) in tabla.iter().zip(feliratok) {
        let [_, angol, magyar] = &sor[..] else {
            return Err(format!("hibás sor: {sor:?}"));
        };
        // a QML a gombfeliratból kiveszi a gyorsbillentyű `&` jelét
        assert_eq!(
            felirat.angol,
            crate::programnev::felirat(&angol.replace('&', ""))
        );
        assert_eq!(
            felirat.magyar,
            crate::programnev::felirat(&magyar.replace('&', ""))
        );
    }
    Ok(())
}
