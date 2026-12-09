//! A bejárás négy szabálya a futtatott PicasaPy-méréssel egyezik (#238).
#![cfg(unix)]

use std::ops::Deref;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use pr_scan::fajltipusok::Csoport;
use pr_scan::{
    fa_beolvas, fa_beolvas_beallitasokkal, fa_beolvas_hibaval, fa_beolvas_kikapcsolt_csoportokkal,
    BejarasBeallitas, Mappa, NevSzuro,
};

include!("adatok/picasapy_szabalyok_meres.rs");

const CSOPORTOK: [&str; 5] = ["rejtett", "link", "nev", "ini", "minden"];

struct TesztFa(PathBuf);

impl TesztFa {
    fn uj(nev: &str) -> Result<Self, String> {
        let munkafa = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or_else(|| "nem talalhato a munkafa gyokere".to_string())?;
        let ut = munkafa
            .join(".tmp")
            .join(format!("picarust-szabalyok-{nev}-{}", std::process::id()));
        if ut.exists() {
            std::fs::remove_dir_all(&ut).map_err(|e| e.to_string())?;
        }
        std::fs::create_dir_all(&ut).map_err(|e| e.to_string())?;
        let fa = Self(ut);
        fa.felepit()?;
        Ok(fa)
    }

    /// A mérőszkript fája: a fajta `fajl`, `link` (a cél `@x`: a fa alatti abszolút útvonal).
    fn felepit(&self) -> Result<(), String> {
        for (fajta, relativis_ut, cel) in PICASAPY_SZABALYOK_FA {
            let ut = self.0.join(relativis_ut);
            if let Some(szulo) = ut.parent() {
                std::fs::create_dir_all(szulo).map_err(|e| e.to_string())?;
            }
            match *fajta {
                "fajl" => std::fs::write(&ut, b"x").map_err(|e| e.to_string())?,
                "link" => {
                    let cel = cel
                        .strip_prefix('@')
                        .map_or_else(|| PathBuf::from(cel), |x| self.0.join(x));
                    symlink(cel, &ut).map_err(|e| e.to_string())?;
                }
                egyeb => return Err(format!("ismeretlen fajta: {egyeb}")),
            }
        }
        Ok(())
    }

    fn gyoker(&self, relativis: &str) -> PathBuf {
        if relativis == "." {
            self.0.clone()
        } else {
            self.0.join(relativis)
        }
    }
}

impl Deref for TesztFa {
    type Target = Path;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl Drop for TesztFa {
    fn drop(&mut self) {
        // A remove_dir_all a linkeket nem követi: csak a linket törli.
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn kimenet(mappak: &[Mappa], fa: &Path) -> Result<String, String> {
    let mut sorok = Vec::new();
    for mappa in mappak {
        let relativis = mappa.ut.strip_prefix(fa).map_err(|e| e.to_string())?;
        let fajlok = mappa
            .fotok
            .iter()
            .filter_map(|foto| foto.ut.file_name())
            .map(|nev| nev.to_string_lossy())
            .collect::<Vec<_>>()
            .join(",");
        sorok.push(format!("{}|{fajlok}", relativis.to_string_lossy()));
    }
    Ok(sorok.join("\n"))
}

fn szuro(nev: &str, otthon: &Path) -> Result<NevSzuro, String> {
    match nev {
        "alap" => Ok(NevSzuro::alapertelmezett_otthonnal(Some(otthon))),
        "ures" => Ok(NevSzuro::ures()),
        "kivetel" => {
            Ok(NevSzuro::alapertelmezett_otthonnal(Some(otthon)).kivetellel(&["Originals"]))
        }
        egyeb => Err(format!("ismeretlen szuro: {egyeb}")),
    }
}

fn mert_forgatokonyv_ellenorzese(fa: &TesztFa, nev: &str) -> Result<(), String> {
    let Some((_, relativis, szuro_neve, ini, vart)) = PICASAPY_SZABALYOK_MERES
        .iter()
        .copied()
        .find(|sor| sor.0 == nev)
    else {
        return Err(format!("nincs ilyen mért forgatókönyv: {nev}"));
    };
    let otthon = fa.join("otthon");
    let kikapcsolt = match nev {
        "nev_png_kikapcsolt" => &[Csoport::Png][..],
        "minden_ini_kikapcsolt" => &[Csoport::Filmek, Csoport::Quicktime][..],
        _ => &[],
    };
    let mut beallitas = BejarasBeallitas::alap()
        .szurovel(szuro(szuro_neve, &otthon)?)
        .ini_mappakkal(ini);
    beallitas.kikapcsolt = kikapcsolt.to_vec();
    assert_eq!(beallitas.kikapcsolt.as_slice(), kikapcsolt);
    let mappak = fa_beolvas_beallitasokkal(&fa.gyoker(relativis), &beallitas);
    assert_eq!(
        kimenet(&mappak, fa)?,
        vart,
        "eltérő bejárási eredmény: {nev}"
    );
    Ok(())
}

fn csoport_ellenorzese(csoport: &str) -> Result<(), String> {
    let fa = TesztFa::uj(csoport)?;
    let mut futott = 0;
    for (nev, _, _, _, _) in PICASAPY_SZABALYOK_MERES {
        if !nev.starts_with(csoport) {
            continue;
        }
        mert_forgatokonyv_ellenorzese(&fa, nev)?;
        futott += 1;
    }
    assert!(futott > 0, "nincs forgatókönyv a csoporthoz: {csoport}");
    Ok(())
}

#[test]
fn a_rejtett_almappak_kimaradnak_a_rejtett_fajlok_es_a_rejtett_gyoker_nem() -> Result<(), String> {
    csoport_ellenorzese("rejtett")
}

#[test]
fn a_szimbolikus_linkeket_koveti_a_koroket_es_a_torott_linkeket_kihagyja() -> Result<(), String> {
    csoport_ellenorzese("link")
}

#[test]
fn a_nevszuro_a_picasapy_alapertekeivel_es_teljes_neves_egyezessel_szur() -> Result<(), String> {
    csoport_ellenorzese("nev")
}

#[test]
fn a_nevszuro_a_link_nevet_es_celnevet_meres_szerint_kezeli() -> Result<(), String> {
    mert_forgatokonyv_ellenorzese(&TesztFa::uj("nev_link")?, "nev_link")
}

#[test]
fn az_utvonal_elotagja_komponenshataron_illeszkedik() -> Result<(), String> {
    mert_forgatokonyv_ellenorzese(&TesztFa::uj("nev_cache_testver")?, "nev_cache_testver")
}

#[test]
fn a_kikapcsolt_fajltipus_csoport_nevszures_mellett_is_meres_szerint_mukodik() -> Result<(), String>
{
    mert_forgatokonyv_ellenorzese(&TesztFa::uj("nev_png_kikapcsolt")?, "nev_png_kikapcsolt")
}

#[test]
fn az_ini_mappa_csak_a_kapcsolovel_kerul_be() -> Result<(), String> {
    csoport_ellenorzese("ini")
}

#[test]
fn a_vegyes_fa_a_negy_szabalyt_egyutt_is_a_meressel_egyezoen_adja() -> Result<(), String> {
    csoport_ellenorzese("minden")
}

#[test]
fn a_negy_szabaly_kikapcsolt_videocsoportokkal_is_picasapy_meres_szerint_mukodik(
) -> Result<(), String> {
    mert_forgatokonyv_ellenorzese(
        &TesztFa::uj("minden_ini_kikapcsolt")?,
        "minden_ini_kikapcsolt",
    )
}

#[test]
fn minden_forgatokonyv_valamelyik_csoportba_esik() {
    let besorolt = PICASAPY_SZABALYOK_MERES
        .iter()
        .filter(|sor| CSOPORTOK.iter().any(|csoport| sor.0.starts_with(csoport)))
        .count();
    assert_eq!(besorolt, PICASAPY_SZABALYOK_MERES.len());
}

/// A futó felhasználó otthonától független, gyári szűrős mért forgatókönyvek: a hibagyűjtő
/// bejárás a saját otthonával építi a szűrőt.
const HIBAGYUJTO_FORGATOKONYVEK: [&str; 9] = [
    "rejtett_alap",
    "rejtett_gyoker",
    "link_mappa",
    "link_fajl",
    "link_kor",
    "nev_alap",
    "nev_gyoker",
    "nev_link",
    "ini_alap",
];

#[test]
fn a_hibagyujto_bejaras_is_a_meres_szerinti_szabalyokkal_jar() -> Result<(), String> {
    let fa = TesztFa::uj("hibagyujto")?;
    for nev in HIBAGYUJTO_FORGATOKONYVEK {
        let (_, relativis, _, _, vart) = PICASAPY_SZABALYOK_MERES
            .iter()
            .copied()
            .find(|sor| sor.0 == nev)
            .ok_or_else(|| format!("nincs ilyen mért forgatókönyv: {nev}"))?;
        let bejaras = fa_beolvas_hibaval(&fa.gyoker(relativis));
        assert_eq!(
            kimenet(&bejaras.mappak, &fa)?,
            vart,
            "eltérő hibagyűjtő bejárás: {nev}"
        );
        assert_eq!(bejaras.olvashatatlan_mappak, Vec::<PathBuf>::new(), "{nev}");
    }
    Ok(())
}

#[test]
fn a_regi_belepok_is_az_uj_szabalyok_szerint_jarnak() -> Result<(), String> {
    let fa = TesztFa::uj("regi")?;
    let (_, relativis, _, _, vart) = PICASAPY_SZABALYOK_MERES
        .iter()
        .copied()
        .find(|sor| sor.0 == "nev_alap")
        .ok_or_else(|| "nincs nev_alap mérés".to_string())?;
    let gyoker = fa.gyoker(relativis);
    assert_eq!(
        kimenet(&fa_beolvas(&gyoker), &fa)?,
        vart,
        "fa_beolvas: nev_alap"
    );
    assert_eq!(
        kimenet(&fa_beolvas_kikapcsolt_csoportokkal(&gyoker, &[]), &fa)?,
        vart,
        "fa_beolvas_kikapcsolt_csoportokkal: nev_alap"
    );
    Ok(())
}
