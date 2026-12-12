//! A Társítás-almenü valódi próbája Windowson (#395): egy saját kiterjesztéshez, a felhasználó
//! regisztrációs adatbázisában (`HKCU\Software\Classes`) két próbaprogramot regisztrálunk, az
//! egyiket az `OpenWithList` és az `Applications`, a másikat az `OpenWithProgids` és a ProgID
//! útján. A valódi lemezolvasó és a valódi indító a háttérszálon megtalálja és elindítja őket:
//! a próbaprogram (egy `.cmd`) fájlba írja az argumentumát.
//!
//! A teszt minden rendszeren fordul, de csak Windowson fut: máshol nincs regisztrációs adatbázis,
//! a PowerShell és a `.cmd` sem. A Linuxon futó felületi tesztek ugyanezt az utat hamis
//! olvasóval és indítóval próbálják (`megnyitas_ezzel_felulet_tesztek.rs`).

use std::path::Path;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use super::lekerdezes::{futtat as powershell_futtat, ps_szoveg};
use super::munkas::{self, Keres, Valasz};
use super::probamappa::Probamappa;
use super::{inditas, lemez, Szolgaltatasok};
use crate::megnyitas_ezzel::Rendszer;

type Eredmeny = Result<(), String>;

const KITERJESZTES: &str = ".picarustproba395";
const HATARIDO: Duration = Duration::from_secs(60);

/// Az OpenWithList és az Applications útján regisztrált program.
const LISTA_PROGRAM: &str = "picarust-proba-lista.cmd";
/// Az OpenWithProgids és a ProgID útján regisztrált program.
const PROGID: &str = "picarustproba395.progid";
/// A ProgID programjának ékezetes neve: a Unicode-út is próbára kerül.
const PROGID_NEV: &str = "Próba program";

/// A próbaregisztráció; eldobáskor törli a kulcsait.
struct Probaregisztracio;

impl Probaregisztracio {
    fn uj(mappa: &Path) -> Result<Self, String> {
        let parancs = |fajl: &str| format!("\"{}\" \"%1\"", mappa.join(fajl).display());
        for (fajl, kimenet) in [("proba-lista.cmd", "lista"), ("proba-progid.cmd", "progid")] {
            // a kimenet a parancsfájl mellé kerül; a `>` elöl áll, hogy a kép neve végén álló
            // számjegyet a parancsértelmező ne vegye átirányítási azonosítónak
            let tartalom = format!("@echo off\r\n>\"%~dp0{kimenet}.txt\" echo %~1\r\n");
            std::fs::write(mappa.join(fajl), tartalom).map_err(|hiba| hiba.to_string())?;
        }
        let kulcs = |ut: &str, ertek: Option<(&str, &str)>| {
            let beallit = ertek.map_or(String::new(), |(nev, adat)| {
                format!("$k.SetValue({}, {}); ", ps_szoveg(nev), ps_szoveg(adat))
            });
            format!(
                "$k = $cu.CreateSubKey({}); {beallit}$k.Close()\n",
                ps_szoveg(&format!(r"Software\Classes\{ut}"))
            )
        };
        let szkript = [
            "$cu = [Microsoft.Win32.Registry]::CurrentUser\n".to_owned(),
            kulcs(
                &format!(r"{KITERJESZTES}\OpenWithList\{LISTA_PROGRAM}"),
                None,
            ),
            kulcs(
                &format!(r"Applications\{LISTA_PROGRAM}\shell\open\command"),
                Some(("", &parancs("proba-lista.cmd"))),
            ),
            kulcs(
                &format!(r"{KITERJESZTES}\OpenWithProgids"),
                Some((PROGID, "")),
            ),
            kulcs(
                &format!(r"{PROGID}\shell\open"),
                Some(("FriendlyAppName", PROGID_NEV)),
            ),
            kulcs(
                &format!(r"{PROGID}\shell\open\command"),
                Some(("", &parancs("proba-progid.cmd"))),
            ),
        ]
        .concat();
        powershell_futtat(&szkript).ok_or("a próbaregisztráció nem sikerült")?;
        Ok(Self)
    }
}

impl Drop for Probaregisztracio {
    fn drop(&mut self) {
        let torol = |ut: &str| {
            format!(
                "$cu.DeleteSubKeyTree({}, $false)\n",
                ps_szoveg(&format!(r"Software\Classes\{ut}"))
            )
        };
        let szkript = [
            "$cu = [Microsoft.Win32.Registry]::CurrentUser\n".to_owned(),
            torol(KITERJESZTES),
            torol(&format!(r"Applications\{LISTA_PROGRAM}")),
            torol(PROGID),
        ]
        .concat();
        // a takarítás hibája a tesztet nem buktatja
        let _ = powershell_futtat(&szkript);
    }
}

/// Megvárja, amíg a háttérszál minden eddigi kérést elvégez.
fn szinkron(keresek: &mpsc::Sender<Keres>) -> Eredmeny {
    let (ki, be) = mpsc::channel();
    keresek
        .send(Keres::Szinkron(ki))
        .map_err(|hiba| hiba.to_string())?;
    be.recv_timeout(HATARIDO)
        .map_err(|_| "a háttérszál nem válaszolt".to_owned())
}

/// A próbaprogram kimenetfájljának tartalma, amint megjelenik.
fn kimenet(mappa: &Path, nev: &str) -> Result<String, String> {
    let kezdet = Instant::now();
    loop {
        let szoveg = std::fs::read_to_string(mappa.join(nev)).unwrap_or_default();
        if szoveg.ends_with('\n') {
            return Ok(szoveg.trim_end().to_owned());
        }
        if kezdet.elapsed() > HATARIDO {
            return Err(format!("a próbaprogram nem írta meg: {nev}"));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[test]
fn windowson_a_regisztralt_proba_program_az_almenube_kerul_es_a_kep_utjaval_indul() -> Eredmeny {
    if !cfg!(windows) {
        return Ok(());
    }
    let mappa = Probamappa::uj("windows-regiszter")?;
    let kep = mappa.ut().join(format!("proba kep{KITERJESZTES}"));
    std::fs::write(&kep, b"x").map_err(|hiba| hiba.to_string())?;
    let _regisztracio = Probaregisztracio::uj(mappa.ut())?;

    let (keresek, valaszok) = munkas::indit(Szolgaltatasok {
        rendszer: Rendszer::Windows,
        forras: Box::new(lemez::LemezForras::valodi()),
        indito: Box::new(inditas::ValodiIndito),
        emlek: mappa.ut().join("tarsitasok.ini"),
    });
    keresek
        .send(Keres::Menu {
            sorszam: 1,
            kep: kep.clone(),
        })
        .map_err(|hiba| hiba.to_string())?;
    let Valasz::Menu { programok, .. } = valaszok
        .recv_timeout(HATARIDO)
        .map_err(|_| "nem érkezett meg a lista".to_owned())?
    else {
        return Err("nem a lista érkezett".to_owned());
    };
    let kapott: Vec<(&str, &str)> = programok
        .iter()
        .map(|p| (p.azonosito.as_str(), p.nev.as_str()))
        .collect();
    // a héj sorrendje: előbb az OpenWithProgids, utána az OpenWithList
    let lista_azonosito = format!(r"Applications\{LISTA_PROGRAM}");
    assert_eq!(
        kapott,
        [
            (PROGID, PROGID_NEV),
            (lista_azonosito.as_str(), "picarust-proba-lista"),
        ]
    );

    for (azonosito, kimeneti_fajl) in [
        (lista_azonosito.as_str(), "lista.txt"),
        (PROGID, "progid.txt"),
    ] {
        keresek
            .send(Keres::Inditas {
                kep: kep.clone(),
                azonosito: azonosito.to_owned(),
                jegyezd: false,
            })
            .map_err(|hiba| hiba.to_string())?;
        assert_eq!(
            kimenet(mappa.ut(), kimeneti_fajl)?,
            kep.display().to_string(),
            "{azonosito}"
        );
    }
    szinkron(&keresek)?;
    assert!(
        valaszok.try_recv().is_err(),
        "az indítások nem adhatnak hibaüzenetet"
    );
    Ok(())
}
