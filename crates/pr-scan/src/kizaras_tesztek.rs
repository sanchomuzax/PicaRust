//! A scanlist kizárt (`-`) mappái a bejárásban (#360): a PicasaPy `_walk` a kizárt gyökeret és
//! a fáját kihagyja (`_is_under_any`), a `_folder_manager_excludes_for_root` pedig csak a
//! bejárt gyökérrel azonos vagy alatta lévő kizárást adja át. A „mindig" és az „egyszer" állapot
//! a bejárást nem szűri, ahogy a PicasaPy-ban sem.

use std::path::{Path, PathBuf};

use crate::{fa_beolvas_hibaval_kizarasokkal, fa_beolvas_kizarasokkal};

struct Keptar(PathBuf);

impl Keptar {
    fn uj(nev: &str) -> Result<Self, String> {
        let munkafa = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or_else(|| "nem található a munkafa gyökere".to_string())?;
        let ut = munkafa
            .join(".tmp")
            .join(format!("picarust-kizaras-{nev}-{}", std::process::id()));
        if ut.exists() {
            std::fs::remove_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
        }
        for kep in [
            "gyoker.jpg",
            "nyito/a.jpg",
            "nyito/kizart/b.jpg",
            "nyito/kizart/mely/c.jpg",
            "nyito/kizart/mely/jelen/d.jpg",
            "nyito/kizartas/e.jpg",
            "nyito/masik/f.jpg",
        ] {
            let kep = ut.join(kep);
            if let Some(szulo) = kep.parent() {
                std::fs::create_dir_all(szulo).map_err(|hiba| hiba.to_string())?;
            }
            std::fs::write(&kep, b"kep").map_err(|hiba| hiba.to_string())?;
        }
        Ok(Self(
            std::fs::canonicalize(ut).map_err(|hiba| hiba.to_string())?,
        ))
    }

    fn ut(&self, resz: &str) -> PathBuf {
        self.0.join(resz)
    }

    fn mappak(&self, kizart: &[PathBuf]) -> Vec<String> {
        nevek(&self.0, &fa_beolvas_kizarasokkal(&self.0, kizart))
    }
}

impl Drop for Keptar {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn nevek(gyoker: &Path, mappak: &[crate::Mappa]) -> Vec<String> {
    mappak
        .iter()
        .map(|mappa| {
            mappa.ut.strip_prefix(gyoker).map_or_else(
                |_| mappa.ut.display().to_string(),
                // Windowson is perjeles név, hogy a várt lista platformfüggetlen legyen
                |resz| resz.display().to_string().replace('\\', "/"),
            )
        })
        .collect()
}

#[test]
fn kizaras_nelkul_minden_mappa_bekerul() -> Result<(), String> {
    let keptar = Keptar::uj("alap")?;
    assert_eq!(
        keptar.mappak(&[]),
        [
            "",
            "nyito",
            "nyito/kizart",
            "nyito/kizart/mely",
            "nyito/kizart/mely/jelen",
            "nyito/kizartas",
            "nyito/masik",
        ]
    );
    Ok(())
}

#[test]
fn a_kizart_mappa_a_fajaval_egyutt_kimarad_a_testverei_nem() -> Result<(), String> {
    let keptar = Keptar::uj("fa")?;
    assert_eq!(
        keptar.mappak(&[keptar.ut("nyito/kizart")]),
        ["", "nyito", "nyito/kizartas", "nyito/masik"],
        "a kizárt mappa, az alfái vagy a hasonló nevű testvér rossz helyen szerepel"
    );
    Ok(())
}

#[test]
fn a_kizart_gyoker_ures_eredmenyt_ad_es_nem_olvashatatlan() -> Result<(), String> {
    let keptar = Keptar::uj("gyoker")?;
    let jarat = fa_beolvas_hibaval_kizarasokkal(&keptar.0, std::slice::from_ref(&keptar.0));
    assert!(jarat.mappak.is_empty());
    assert!(
        jarat.olvashatatlan_mappak.is_empty(),
        "a szándékosan kizárt gyökér nem lehet ismeretlen részfa: {:?}",
        jarat.olvashatatlan_mappak
    );
    Ok(())
}

#[test]
fn a_gyoker_feletti_kizaras_nem_hat_a_gyokerre() -> Result<(), String> {
    // a PicasaPy csak a gyökérrel azonos vagy alatta lévő kizárást adja át a bejárónak
    let keptar = Keptar::uj("felette")?;
    let szulo = keptar.0.parent().ok_or("nincs szülő")?.to_path_buf();
    let nyito = keptar.ut("nyito");
    let bejaras = fa_beolvas_kizarasokkal(&nyito, &[szulo]);
    assert_eq!(
        nevek(&keptar.0, &bejaras),
        [
            "nyito",
            "nyito/kizart",
            "nyito/kizart/mely",
            "nyito/kizart/mely/jelen",
            "nyito/kizartas",
            "nyito/masik",
        ]
    );
    Ok(())
}

#[test]
fn a_mindig_es_az_egyszer_allapotu_mappa_bekerul_a_kizart_melle() -> Result<(), String> {
    // a scanlistben csak a `-` sorok szűrnek: a `+` és az előtag nélküli sor nem
    let keptar = Keptar::uj("allapotok")?;
    let scanlista = pr_scan_lista(&[
        (keptar.ut("nyito/masik"), "+"),
        (keptar.ut("nyito/kizartas"), ""),
        (keptar.ut("nyito/kizart"), "-"),
    ])?;
    let kizart: Vec<PathBuf> = scanlista.excluded.iter().map(PathBuf::from).collect();
    assert_eq!(
        keptar.mappak(&kizart),
        ["", "nyito", "nyito/kizartas", "nyito/masik"]
    );
    Ok(())
}

fn pr_scan_lista(sorok: &[(PathBuf, &str)]) -> Result<crate::scanlist::ScanList, String> {
    let szoveg: String = sorok
        .iter()
        .map(|(ut, jel)| format!("{jel}{}\n", ut.display()))
        .collect();
    crate::scanlist::read_scan_list(szoveg.as_bytes()).map_err(|hiba| format!("{hiba:?}"))
}

#[cfg(unix)]
#[test]
fn a_kizart_mappara_mutato_link_is_kimarad() -> Result<(), String> {
    // a PicasaPy a linken át elért mappát feloldja, mielőtt a kizárással összeveti
    let keptar = Keptar::uj("link")?;
    std::os::unix::fs::symlink(
        keptar.ut("nyito/kizart"),
        keptar.ut("nyito/link-a-kizartra"),
    )
    .map_err(|hiba| hiba.to_string())?;
    let mappak = keptar.mappak(&[keptar.ut("nyito/kizart")]);
    assert!(
        mappak.iter().all(|nev| !nev.contains("link-a-kizartra")),
        "a kizárt mappa a linkjén át bejutott: {mappak:?}"
    );
    Ok(())
}

/// A gyökér szimbolikus link, a Mappakezelő pedig a feloldott utat menti: a kizárásnak mindkét
/// alakban (feloldott és linkes) érvényesülnie kell. A link neve a folyamaton egyedi.
#[cfg(unix)]
#[test]
fn a_symlink_gyoker_alatti_kizaras_a_feloldott_utvonalat_koveti() -> Result<(), String> {
    use std::os::unix::fs::symlink;

    let keptar = Keptar::uj("symlink-gyoker")?;
    let link = keptar
        .0
        .parent()
        .ok_or_else(|| "nincs szülőmappa".to_string())?
        .join(format!("picarust-kizaras-link-{}", std::process::id()));
    if link.symlink_metadata().is_ok() {
        std::fs::remove_file(&link).map_err(|hiba| hiba.to_string())?;
    }
    symlink(&keptar.0, &link).map_err(|hiba| hiba.to_string())?;
    let _link = Symlink(link.clone());

    let varhato = ["", "nyito", "nyito/kizartas", "nyito/masik"];
    // a valós eset: a gyökér link, a mentett kizárás a feloldott út
    let feloldott = fa_beolvas_kizarasokkal(&link, &[keptar.ut("nyito/kizart")]);
    assert_eq!(
        nevek(&link, &feloldott),
        varhato,
        "a feloldott úton mentett kizárás nem fogta a linkes gyökér alatti mappát"
    );
    // a linkes alakban megadott kizárás is érvényes
    let linkes = fa_beolvas_kizarasokkal(&link, &[link.join("nyito/kizart")]);
    assert_eq!(
        nevek(&link, &linkes),
        varhato,
        "a linkes alakban megadott kizárás nem fogta a mappát"
    );
    Ok(())
}

#[cfg(unix)]
struct Symlink(PathBuf);

#[cfg(unix)]
impl Drop for Symlink {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

#[cfg(unix)]
#[test]
fn a_kizaras_linuxon_kis_es_nagybetu_erzekeny() -> Result<(), String> {
    // a PicasaPy `Path.resolve()` összevetése Linuxon betűérzékeny
    let keptar = Keptar::uj("betu")?;
    let mappak = keptar.mappak(&[keptar.ut("nyito/KIZART")]);
    assert!(
        mappak.contains(&"nyito/kizart".to_owned()),
        "a másképp írt nevű kizárás is kizárt: {mappak:?}"
    );
    Ok(())
}
