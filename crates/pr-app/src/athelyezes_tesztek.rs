//! A lemezen végzett áthelyezés próbái (#548), kizárólag ideiglenes mappán.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;
use crate::fajlmuveletek::{
    FajlmuveletFolyamat, InditasMod, MuveletFajta, ParbeszedAllapot, UtkozesHazirend,
    VegrehajtasiTerv,
};

type Eredmeny = Result<(), String>;

/// Ideiglenes képtár ékezetes, szóközös mappanevekkel; eldobáskor törlődik.
pub(crate) struct Tar {
    pub(crate) gyoker: PathBuf,
}

impl Tar {
    pub(crate) fn uj(nev: &str) -> Result<Self, String> {
        let gyoker = std::env::temp_dir().join(format!("pr-athelyez-{nev}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&gyoker);
        fs::create_dir_all(&gyoker).map_err(|e| e.to_string())?;
        // a windowsos CI rövid néven adja az ideiglenes mappát (RUNNER~1), a program teljes néven tartja
        let feloldott = gyoker.canonicalize().map_err(|e| e.to_string())?;
        let gyoker = match feloldott.to_str().and_then(|ut| ut.strip_prefix(r"\\?\")) {
            Some(ut) => PathBuf::from(ut),
            None => feloldott,
        };
        Ok(Self { gyoker })
    }

    pub(crate) fn mappa(&self, nev: &str) -> Result<PathBuf, String> {
        let ut = self.gyoker.join(nev);
        fs::create_dir_all(&ut).map_err(|e| e.to_string())?;
        Ok(ut)
    }
}

impl Drop for Tar {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.gyoker);
    }
}

pub(crate) fn ir(ut: &Path, tartalom: &[u8]) -> Eredmeny {
    if let Some(szulo) = ut.parent() {
        fs::create_dir_all(szulo).map_err(|e| e.to_string())?;
    }
    fs::write(ut, tartalom).map_err(|e| e.to_string())
}

fn olvas(ut: &Path) -> Result<Vec<u8>, String> {
    fs::read(ut).map_err(|e| format!("{}: {e}", ut.display()))
}

/// A mappa közvetlen fájljai név szerint (a rejtettek is).
fn fajlok(mappa: &Path) -> Result<Vec<String>, String> {
    let mut nevek = Vec::new();
    for elem in fs::read_dir(mappa).map_err(|e| e.to_string())? {
        let elem = elem.map_err(|e| e.to_string())?;
        if elem.path().is_file() {
            nevek.push(elem.file_name().to_string_lossy().into_owned());
        }
    }
    nevek.sort();
    Ok(nevek)
}

/// A képtár mappáinak fájlideje útvonal szerint csökken (perces lépésekkel): a PicasaPy dátum
/// szerinti rendezése is ezt a sorrendet adja, egyforma dátumnál viszont útvonal szerint
/// visszafelé állítaná (#1112). A képek a hét napnál frissebbek maradnak.
pub(crate) fn datumozas_utvonal_szerint(gyoker: &Path) -> Eredmeny {
    let mut mappak = vec![gyoker.to_path_buf()];
    let mut kovetkezo = 0;
    while kovetkezo < mappak.len() {
        for elem in fs::read_dir(&mappak[kovetkezo]).map_err(|e| e.to_string())? {
            let ut = elem.map_err(|e| e.to_string())?.path();
            if ut.is_dir() {
                mappak.push(ut);
            }
        }
        kovetkezo += 1;
    }
    mappak.sort_by(|a, b| a.to_string_lossy().cmp(&b.to_string_lossy()));
    let most = std::time::SystemTime::now();
    let mut orak = 0;
    for mappa in mappak {
        let nevek = fajlok(&mappa)?;
        orak += u64::from(!nevek.is_empty());
        let ido = most - std::time::Duration::from_secs(60 * orak);
        for nev in nevek {
            fs::File::options()
                .write(true)
                .open(mappa.join(nev))
                .and_then(|fajl| fajl.set_modified(ido))
                .map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// Rendezési sorok útvonal szerint csökkenő, kitalált dátumokkal: a lemez nélküli próbákban a
/// PicasaPy dátum szerinti rendezése is ezt a sorrendet adja (#1112).
pub(crate) fn datumozott_sorok(
    mappak: &[crate::munkasok::Mappa],
) -> Vec<pr_index::mappa_rendezes::MappaRendezesiSor> {
    crate::oldalsav::rendezesi_sorok_mappakbol(mappak)
        .into_iter()
        .zip((1..3000_u32).rev())
        .map(|(sor, mp)| pr_index::mappa_rendezes::MappaRendezesiSor {
            // egy éven belül, hogy a hasábban ne keletkezzen mappánként évszámsor
            datum: Some(format!("2000-01-01T00:{:02}:{:02}", mp / 60, mp % 60)),
            ..sor
        })
        .collect()
}

/// A modell terve a megadott házirenddel, a megerősítés elfogadása után.
fn terv(
    utak: Vec<PathBuf>,
    cel: &Path,
    hazirend: UtkozesHazirend,
) -> Result<VegrehajtasiTerv, String> {
    let bemenet = bemenet_beolvas(utak, cel).map_err(|e| e.to_string())?;
    let mut folyamat = FajlmuveletFolyamat::indit(InditasMod::MappabaAthelyezes, bemenet);
    folyamat.megerosites_valasz(true);
    folyamat.utkozes_valasz(Some(hazirend));
    match folyamat.allapot() {
        ParbeszedAllapot::VegrehajtasraKesz(terv) => Ok(terv.clone()),
        egyeb => Err(format!("nem végrehajtható állapot: {egyeb:?}")),
    }
}

fn athelyez(
    utak: Vec<PathBuf>,
    cel: &Path,
    muveletek: &Muveletek,
) -> Result<KotegEredmeny, String> {
    let terv = terv(utak, cel, UtkozesHazirend::Atnevezes)?;
    Ok(vegrehajt(&terv, muveletek, &mut |_, _| {}))
}

#[test]
fn a_kep_a_szakaszaval_az_eredetijevel_es_a_pillanatkepevel_megy() -> Eredmeny {
    let tar = Tar::uj("teljes")?;
    let forras = tar.mappa("Nyári képek")?;
    let cel = tar.mappa("Őszi válogatás")?;
    let kep = forras.join("Tó partja.jpg");
    ir(&kep, b"szerkesztett")?;
    ir(&forras.join("b.jpg"), b"marad")?;
    ir(&forras.join(".picasaoriginals/Tó partja.jpg"), b"eredeti")?;
    ir(
        &forras.join(".picasaoriginals/.picasa.ini"),
        "[Tó partja.jpg]\r\nfilters=autolight=1;\r\n".as_bytes(),
    )?;
    ir(
        &forras.join(".picasaoriginals/.picasapy-snapshots/Tó partja.1.jpg"),
        b"pillanatkep",
    )?;
    ir(
        &forras.join(".picasa.ini"),
        "[Picasa]\r\nname=Nyár\r\n[Tó partja.jpg]\r\nstar=yes\r\ncaption=Naplemente\r\n[b.jpg]\r\nrotate=rotate(1)\r\n"
            .as_bytes(),
    )?;
    ir(
        &cel.join(".picasa.ini"),
        "[Picasa]\r\nname=Ősz\r\n".as_bytes(),
    )?;

    let eredmeny = athelyez(vec![kep.clone()], &cel, &Muveletek::valodi())?;

    assert_eq!(eredmeny.hibas, Vec::new());
    assert_eq!(
        eredmeny.kesz,
        vec![(kep.clone(), cel.join("Tó partja.jpg"))]
    );
    assert!(!kep.exists());
    assert_eq!(olvas(&cel.join("Tó partja.jpg"))?, b"szerkesztett");
    assert_eq!(
        olvas(&cel.join(".picasaoriginals/Tó partja.jpg"))?,
        b"eredeti"
    );
    assert_eq!(
        olvas(&cel.join(".picasaoriginals/.picasapy-snapshots/Tó partja.1.jpg"))?,
        b"pillanatkep"
    );
    assert!(!forras.join(".picasaoriginals/Tó partja.jpg").exists());
    assert_eq!(
        olvas(&forras.join(".picasa.ini"))?,
        "[Picasa]\r\nname=Nyár\r\n[b.jpg]\r\nrotate=rotate(1)\r\n".as_bytes()
    );
    assert_eq!(
        olvas(&cel.join(".picasa.ini"))?,
        "[Picasa]\r\nname=Ősz\r\n[Tó partja.jpg]\r\nstar=yes\r\ncaption=Naplemente\r\n".as_bytes()
    );
    assert_eq!(
        olvas(&cel.join(".picasaoriginals/.picasa.ini"))?,
        "[Tó partja.jpg]\r\nfilters=autolight=1;\r\n".as_bytes()
    );
    Ok(())
}

#[test]
fn masolasnal_a_forras_megmarad_es_a_kiserokkel_az_ini_szakasszal_masolodik() -> Eredmeny {
    let tar = Tar::uj("masolas-kiserok")?;
    let forras = tar.mappa("innen")?;
    let cel = tar.mappa("ide")?;
    let kep = forras.join("a.jpg");
    ir(&kep, b"kep")?;
    ir(&forras.join("Originals/a.jpg"), b"eredeti")?;
    ir(&forras.join("Originals/a.1.jpg"), b"pillanatkep")?;
    ir(
        &forras.join(".picasa.ini"),
        b"[a.jpg]\r\nstar=yes\r\ntext=felirat\r\n",
    )?;
    let bemenet = bemenet_beolvas(vec![kep.clone()], &cel).map_err(|e| e.to_string())?;
    let terv =
        match FajlmuveletFolyamat::indit(InditasMod::Kozvetlen(MuveletFajta::Masolas), bemenet)
            .allapot()
        {
            ParbeszedAllapot::VegrehajtasraKesz(terv) => terv.clone(),
            allapot => return Err(format!("nem végrehajtható állapot: {allapot:?}")),
        };

    let eredmeny = vegrehajt(&terv, &Muveletek::valodi(), &mut |_, _| {});

    assert!(eredmeny.hibas.is_empty(), "{:?}", eredmeny.hibas);
    assert!(kep.is_file(), "másoláskor a forrás maradjon meg");
    assert_eq!(olvas(&kep)?, b"kep");
    assert_eq!(olvas(&cel.join("a.jpg"))?, b"kep");
    assert_eq!(olvas(&cel.join("Originals/a.jpg"))?, b"eredeti");
    assert_eq!(olvas(&cel.join("Originals/a.1.jpg"))?, b"pillanatkep");
    assert_eq!(
        olvas(&cel.join(".picasa.ini"))?,
        b"[a.jpg]\r\nstar=yes\r\ntext=felirat\r\n"
    );
    Ok(())
}

#[test]
fn utkozo_nevnel_atnevezes_vagy_kihagyas_es_semmi_nem_irodik_felul() -> Eredmeny {
    let tar = Tar::uj("utkozes")?;
    let forras = tar.mappa("innen")?;
    let cel = tar.mappa("ide")?;
    ir(&forras.join("a.jpg"), b"uj kep")?;
    ir(&forras.join(".picasa.ini"), b"[a.jpg]\r\nstar=yes\r\n")?;
    ir(&cel.join("a.jpg"), b"regi kep")?;

    let kihagyas = terv(vec![forras.join("a.jpg")], &cel, UtkozesHazirend::Kihagyas)?;
    let eredmeny = vegrehajt(&kihagyas, &Muveletek::valodi(), &mut |_, _| {});
    assert_eq!(eredmeny.kihagyott, vec![forras.join("a.jpg")]);
    assert_eq!(olvas(&forras.join("a.jpg"))?, b"uj kep");
    assert_eq!(olvas(&cel.join("a.jpg"))?, b"regi kep");

    let eredmeny = athelyez(vec![forras.join("a.jpg")], &cel, &Muveletek::valodi())?;
    assert_eq!(eredmeny.hibas, Vec::new());
    assert_eq!(olvas(&cel.join("a.jpg"))?, b"regi kep");
    assert_eq!(olvas(&cel.join("a-1.jpg"))?, b"uj kep");
    assert_eq!(
        olvas(&cel.join(".picasa.ini"))?,
        b"[a-1.jpg]\r\nstar=yes\r\n"
    );
    Ok(())
}

#[test]
fn a_terv_utan_keletkezett_azonos_nevu_fajlt_sem_irja_felul() -> Eredmeny {
    let tar = Tar::uj("verseny")?;
    let forras = tar.mappa("innen")?;
    let cel = tar.mappa("ide")?;
    ir(&forras.join("a.jpg"), b"uj kep")?;
    let terv = terv(vec![forras.join("a.jpg")], &cel, UtkozesHazirend::Atnevezes)?;
    ir(&cel.join("a.jpg"), b"kozben erkezett")?;

    let eredmeny = vegrehajt(&terv, &Muveletek::valodi(), &mut |_, _| {});

    assert_eq!(eredmeny.hibas.len(), 1);
    assert_eq!(olvas(&forras.join("a.jpg"))?, b"uj kep");
    assert_eq!(olvas(&cel.join("a.jpg"))?, b"kozben erkezett");
    Ok(())
}

/// Más fájlrendszer: a hardlink nem megy.
fn kotes_nelkul(_: &Path, _: &Path) -> io::Result<()> {
    Err(io::Error::from(io::ErrorKind::Unsupported))
}

/// Megcsonkított másolat (tele lemez, hálózati hiba).
fn csonka_masolat(forras: &Path, cel: &Path) -> io::Result<()> {
    let bajtok = fs::read(forras)?;
    fs::write(cel, &bajtok[..bajtok.len() / 2])
}

/// Azonos hosszúságú, de más tartalmú másolat.
fn romlott_masolat(forras: &Path, cel: &Path) -> io::Result<()> {
    let mut bajtok = fs::read(forras)?;
    if let Some(utolso) = bajtok.last_mut() {
        *utolso = utolso.wrapping_add(1);
    }
    fs::write(cel, bajtok)
}

#[test]
fn mas_fajlrendszerre_ellenorzott_masolat_utan_torli_a_forrast() -> Eredmeny {
    let tar = Tar::uj("masolat")?;
    let forras = tar.mappa("innen")?;
    let cel = tar.mappa("ide")?;
    let tartalom = vec![7_u8; 200_000];
    ir(&forras.join("a.jpg"), &tartalom)?;
    let ido = fs::metadata(forras.join("a.jpg"))
        .and_then(|adat| adat.modified())
        .map_err(|e| e.to_string())?;
    let muveletek = Muveletek {
        kot: kotes_nelkul,
        ..Muveletek::valodi()
    };

    let eredmeny = athelyez(vec![forras.join("a.jpg")], &cel, &muveletek)?;

    assert_eq!(eredmeny.hibas, Vec::new());
    assert!(!forras.join("a.jpg").exists());
    assert_eq!(olvas(&cel.join("a.jpg"))?, tartalom);
    let uj_ido = fs::metadata(cel.join("a.jpg"))
        .and_then(|adat| adat.modified())
        .map_err(|e| e.to_string())?;
    assert_eq!(uj_ido, ido, "a módosítási idő a képpel megy");
    assert_eq!(fajlok(&cel)?, vec!["a.jpg"], "nem maradhat ideiglenes fájl");
    Ok(())
}

/// Más lemez, de a célmappán belül van hardlink (ez a szokásos eset).
fn kotes_csak_mappan_belul(forras: &Path, cel: &Path) -> io::Result<()> {
    if forras.parent() != cel.parent() {
        return Err(io::Error::from(io::ErrorKind::CrossesDevices));
    }
    fs::hard_link(forras, cel)
}

#[test]
fn hibas_masolatnal_a_forras_megmarad() -> Eredmeny {
    type Muvelet = fn(&Path, &Path) -> io::Result<()>;
    let kotesek: [(&str, Muvelet); 2] = [
        ("nincs-kotes", kotes_nelkul),
        ("mas-lemez", kotes_csak_mappan_belul),
    ];
    let masolasok: [(&str, Muvelet); 2] =
        [("csonka", csonka_masolat), ("romlott", romlott_masolat)];
    for (kot_nev, kot) in kotesek {
        for (masol_nev, masol) in masolasok {
            let nev = format!("{kot_nev}-{masol_nev}");
            let tar = Tar::uj(&nev)?;
            let forras = tar.mappa("innen")?;
            let cel = tar.mappa("ide")?;
            ir(&forras.join("a.jpg"), b"0123456789")?;
            let muveletek = Muveletek {
                kot,
                masol,
                ..Muveletek::valodi()
            };

            let eredmeny = athelyez(vec![forras.join("a.jpg")], &cel, &muveletek)?;

            assert_eq!(eredmeny.hibas.len(), 1, "{nev}");
            assert_eq!(olvas(&forras.join("a.jpg"))?, b"0123456789", "{nev}");
            assert_eq!(fajlok(&cel)?, Vec::<String>::new(), "{nev}");
        }
    }
    Ok(())
}

/// A `zarolt` nevű mappából nem lehet törölni (írásvédett forrás, nyitva tartott fájl).
fn zarolt_forras(ut: &Path) -> io::Result<()> {
    let zarolt = ut.parent().and_then(Path::file_name) == Some("zarolt".as_ref());
    if zarolt {
        return Err(io::Error::from(io::ErrorKind::PermissionDenied));
    }
    fs::remove_file(ut)
}

#[test]
fn ha_a_forras_nem_torolheto_a_celban_nem_marad_masolat() -> Eredmeny {
    let tar = Tar::uj("zarolt")?;
    let forras = tar.mappa("zarolt")?;
    let cel = tar.mappa("ide")?;
    ir(&forras.join("a.jpg"), b"kep")?;
    ir(&forras.join(".picasa.ini"), b"[a.jpg]\r\nstar=yes\r\n")?;
    ir(&forras.join(".picasaoriginals/a.jpg"), b"eredeti")?;
    let muveletek = Muveletek {
        torol: zarolt_forras,
        ..Muveletek::valodi()
    };

    let eredmeny = athelyez(vec![forras.join("a.jpg")], &cel, &muveletek)?;

    assert_eq!(eredmeny.hibas.len(), 1);
    assert_eq!(olvas(&forras.join("a.jpg"))?, b"kep");
    assert_eq!(olvas(&forras.join(".picasaoriginals/a.jpg"))?, b"eredeti");
    assert_eq!(
        olvas(&forras.join(".picasa.ini"))?,
        b"[a.jpg]\r\nstar=yes\r\n"
    );
    assert!(!cel.join("a.jpg").exists(), "nem maradhat kettőzött kép");
    assert!(!cel.join(".picasa.ini").exists());
    Ok(())
}

/// A `b.jpg` törlése elbukik: a köteg közepén szakad meg egy kép áthelyezése.
fn b_nem_torolheto(ut: &Path) -> io::Result<()> {
    let forrasban = ut.parent().and_then(Path::file_name) == Some("innen".as_ref());
    if forrasban && ut.file_name() == Some("b.jpg".as_ref()) {
        return Err(io::Error::from(io::ErrorKind::Interrupted));
    }
    fs::remove_file(ut)
}

#[test]
fn a_felbeszakadt_koteg_egyetlen_kepet_sem_veszit() -> Eredmeny {
    let tar = Tar::uj("felbeszakad")?;
    let forras = tar.mappa("innen")?;
    let cel = tar.mappa("ide")?;
    for nev in ["a.jpg", "b.jpg", "c.jpg"] {
        ir(&forras.join(nev), nev.as_bytes())?;
    }
    let muveletek = Muveletek {
        torol: b_nem_torolheto,
        ..Muveletek::valodi()
    };
    let utak = vec![
        forras.join("a.jpg"),
        forras.join("b.jpg"),
        forras.join("c.jpg"),
    ];
    let terv = terv(utak, &cel, UtkozesHazirend::Atnevezes)?;
    let mut haladas = Vec::new();

    let eredmeny = vegrehajt(&terv, &muveletek, &mut |kesz, ossz| {
        haladas.push((kesz, ossz))
    });

    assert_eq!(eredmeny.kesz.len(), 2);
    assert_eq!(eredmeny.hibas.len(), 1);
    assert_eq!(haladas, vec![(1, 3), (2, 3), (3, 3)]);
    assert_eq!(olvas(&cel.join("a.jpg"))?, b"a.jpg");
    assert_eq!(olvas(&forras.join("b.jpg"))?, b"b.jpg");
    assert_eq!(olvas(&cel.join("c.jpg"))?, b"c.jpg");
    Ok(())
}

fn irasvedett(_: &Path, _: &Path) -> io::Result<()> {
    Err(io::Error::from(io::ErrorKind::PermissionDenied))
}

#[test]
fn irasvedett_celnal_minden_kep_a_helyen_marad_es_az_ok_latszik() -> Eredmeny {
    let tar = Tar::uj("irasvedett")?;
    let forras = tar.mappa("innen")?;
    let cel = tar.mappa("védett cél")?;
    ir(&forras.join("a.jpg"), b"kep")?;
    ir(&forras.join(".picasa.ini"), b"[a.jpg]\r\nstar=yes\r\n")?;
    let muveletek = Muveletek {
        kot: irasvedett,
        masol: irasvedett,
        ..Muveletek::valodi()
    };

    let eredmeny = athelyez(vec![forras.join("a.jpg")], &cel, &muveletek)?;

    assert_eq!(eredmeny.hibas.len(), 1);
    assert!(
        eredmeny.hibas[0].1.contains("írásvédett"),
        "{:?}",
        eredmeny.hibas
    );
    assert_eq!(olvas(&forras.join("a.jpg"))?, b"kep");
    assert_eq!(
        olvas(&forras.join(".picasa.ini"))?,
        b"[a.jpg]\r\nstar=yes\r\n"
    );
    assert_eq!(fajlok(&cel)?, Vec::<String>::new());
    Ok(())
}

#[test]
fn a_sajat_mappajaban_levo_kep_nem_kerul_a_tervbe() -> Eredmeny {
    let tar = Tar::uj("sajat")?;
    let a = tar.mappa("a")?;
    let b = tar.mappa("b")?;
    ir(&a.join("1.jpg"), b"1")?;
    ir(&b.join("2.jpg"), b"2")?;
    let utak = vec![a.join("1.jpg"), b.join("2.jpg")];

    assert_eq!(mas_mappaban_levok(utak.clone(), &b), vec![a.join("1.jpg")]);
    assert_eq!(
        mas_mappaban_levok(utak, &a.join(".")),
        vec![b.join("2.jpg")]
    );
    Ok(())
}

#[test]
fn eltunt_celmappanal_a_bemenet_hibat_ad() -> Eredmeny {
    let tar = Tar::uj("eltunt")?;
    let forras = tar.mappa("innen")?;
    ir(&forras.join("a.jpg"), b"kep")?;

    assert!(bemenet_beolvas(vec![forras.join("a.jpg")], &tar.gyoker.join("nincs")).is_err());
    assert_eq!(olvas(&forras.join("a.jpg"))?, b"kep");
    Ok(())
}

#[test]
fn eltunt_forrasnal_a_vagolapos_koteg_a_fajlhibaig_elokeszul_es_megall() -> Eredmeny {
    let tar = Tar::uj("988-eltunt-forras")?;
    let forras = tar.mappa("forras")?;
    let cel = tar.mappa("cel")?;
    let elso = forras.join("elso.jpg");
    let utolso = forras.join("utolso.jpg");
    ir(&elso, b"elso")?;
    ir(&utolso, b"utolso")?;

    let eltunt_mappa = tar.gyoker.join("eltunt-mappa").join("mappa-kep.jpg");
    let bemenet = bemenet_beolvas(
        vec![elso.clone(), eltunt_mappa.clone(), utolso.clone()],
        &cel,
    )
    .map_err(|hiba| format!("a forrásmappa hibája leállította az előkészítést: {hiba}"))?;
    assert_eq!(
        bemenet.kijelolt_utak,
        [elso.clone(), eltunt_mappa.clone(), utolso.clone()]
    );

    let terv = crate::fajlmuveletek::tervez_muveletet(
        MuveletFajta::Masolas,
        UtkozesHazirend::Atnevezes,
        &bemenet,
        true,
    );
    let eredmeny = vegrehajt(&terv, &Muveletek::valodi(), &mut |_, _| {});
    assert_eq!(eredmeny.kesz, [(elso.clone(), cel.join("elso.jpg"))]);
    assert_eq!(eredmeny.hibas[0].0, eltunt_mappa);
    assert_eq!(eredmeny.meg_sem_probalva.len(), 1);
    assert_eq!(eredmeny.meg_sem_probalva[0], utolso);
    assert!(cel.join("elso.jpg").is_file());
    assert!(!cel.join("utolso.jpg").exists());
    let osszegzo = crate::fajlmuveletek::osszegzes(
        MuveletFajta::Masolas,
        &eredmeny,
        crate::fajlmuveletek::UtSzabaly::futo(),
    )
    .ok_or_else(|| "hiányzó forráshoz nem készült összegző".to_owned())?;
    assert!(
        osszegzo.hibaok.contains("mappa-kep.jpg"),
        "{}",
        osszegzo.hibaok
    );
    assert!(!osszegzo.hibaok.contains("cel"), "{}", osszegzo.hibaok);

    let hiaba_fajl = forras.join("eltunt-fajl.jpg");
    let bemenet = bemenet_beolvas(vec![elso.clone(), hiaba_fajl.clone(), utolso.clone()], &cel)
        .map_err(|hiba| hiba.to_string())?;
    let terv = crate::fajlmuveletek::tervez_muveletet(
        MuveletFajta::Masolas,
        UtkozesHazirend::Atnevezes,
        &bemenet,
        true,
    );
    let eredmeny = vegrehajt(&terv, &Muveletek::valodi(), &mut |_, _| {});
    assert_eq!(eredmeny.hibas[0].0, hiaba_fajl);
    assert_eq!(eredmeny.meg_sem_probalva, [utolso]);
    Ok(())
}

/// Kísérő eredetivel és annak ini-szakaszával; a forrás eredeti-mappájának ini-jét nem lehet
/// átírni (a biztonsági mentés helyén mappa áll).
fn felbe_marado_kisero(tar: &Tar) -> Result<(PathBuf, PathBuf), String> {
    let forras = tar.mappa("innen")?;
    let cel = tar.mappa("ide")?;
    ir(&forras.join("a.jpg"), b"szerkesztett")?;
    ir(&forras.join(".picasaoriginals/a.jpg"), b"eredeti")?;
    ir(
        &forras.join(".picasaoriginals/.picasa.ini"),
        b"[a.jpg]\r\nfilters=autolight=1;\r\n",
    )?;
    fs::create_dir(forras.join(".picasaoriginals/.picasa.ini.bak")).map_err(|e| e.to_string())?;
    Ok((forras, cel))
}

#[test]
fn a_felbemaradt_kisero_ini_atvitel_a_celbol_is_visszavonodik() -> Eredmeny {
    let tar = Tar::uj("felbe-kisero")?;
    let (forras, cel) = felbe_marado_kisero(&tar)?;

    let eredmeny = athelyez(vec![forras.join("a.jpg")], &cel, &Muveletek::valodi())?;

    assert_eq!(eredmeny.hibas.len(), 1);
    assert_eq!(olvas(&forras.join("a.jpg"))?, b"szerkesztett");
    assert_eq!(olvas(&forras.join(".picasaoriginals/a.jpg"))?, b"eredeti");
    assert_eq!(
        olvas(&forras.join(".picasaoriginals/.picasa.ini"))?,
        b"[a.jpg]\r\nfilters=autolight=1;\r\n"
    );
    assert!(!cel.join("a.jpg").exists());
    // a frissen született ini (és a mentése) sem maradhat, különben a mappa sem törölhető
    assert!(
        !cel.join(".picasaoriginals").exists(),
        "árva maradt a célban"
    );
    Ok(())
}

#[test]
fn a_visszavonas_a_celban_mar_allt_szakaszt_visszateszi() -> Eredmeny {
    let tar = Tar::uj("felbe-arva")?;
    let (forras, cel) = felbe_marado_kisero(&tar)?;
    let arva = "[a.jpg]\r\ncrop=rect64(1)\r\n[z.jpg]\r\nstar=yes\r\n";
    ir(&cel.join(".picasaoriginals/.picasa.ini"), arva.as_bytes())?;

    let eredmeny = athelyez(vec![forras.join("a.jpg")], &cel, &Muveletek::valodi())?;

    assert_eq!(eredmeny.hibas.len(), 1);
    assert_eq!(
        olvas(&cel.join(".picasaoriginals/.picasa.ini"))?,
        arva.as_bytes()
    );
    Ok(())
}

#[test]
fn ha_a_celba_nem_irhato_a_szakasz_az_uzenet_megmondja_hol_van_a_kep_es_a_beallitas() -> Eredmeny {
    let tar = Tar::uj("uzenet-cel")?;
    let forras = tar.mappa("innen")?;
    let cel = tar.mappa("ide")?;
    ir(&forras.join("a.jpg"), b"kep")?;
    let regi = "[a.jpg]\r\nstar=yes\r\n";
    ir(&forras.join("Picasa.ini"), regi.as_bytes())?;
    fs::create_dir(cel.join(".picasa.ini")).map_err(|e| e.to_string())?;

    let eredmeny = athelyez(vec![forras.join("a.jpg")], &cel, &Muveletek::valodi())?;

    assert_eq!(eredmeny.hibas.len(), 1);
    let ok = &eredmeny.hibas[0].1;
    for resz in [
        cel.join("a.jpg").display().to_string(),
        cel.join(".picasa.ini").display().to_string(),
        forras.join("Picasa.ini").display().to_string(),
        "itt maradtak".to_owned(),
    ] {
        assert!(ok.contains(&resz), "hiányzik: {resz}\n{ok}");
    }
    assert!(
        !ok.contains(&forras.join(".picasa.ini").display().to_string()),
        "nem létező ini: {ok}"
    );
    assert_eq!(olvas(&cel.join("a.jpg"))?, b"kep");
    assert_eq!(olvas(&forras.join("Picasa.ini"))?, regi.as_bytes());
    Ok(())
}

#[test]
fn ha_a_regi_bejegyzes_nem_torolheto_az_uzenet_mindket_ini_t_emliti() -> Eredmeny {
    let tar = Tar::uj("uzenet-forras")?;
    let forras = tar.mappa("innen")?;
    let cel = tar.mappa("ide")?;
    ir(&forras.join("a.jpg"), b"kep")?;
    ir(&forras.join(".picasa.ini"), b"[a.jpg]\r\nstar=yes\r\n")?;
    fs::create_dir(forras.join(".picasa.ini.bak")).map_err(|e| e.to_string())?;

    let eredmeny = athelyez(vec![forras.join("a.jpg")], &cel, &Muveletek::valodi())?;

    assert_eq!(eredmeny.hibas.len(), 1);
    let ok = &eredmeny.hibas[0].1;
    for resz in [
        cel.join("a.jpg").display().to_string(),
        forras.join(".picasa.ini").display().to_string(),
        "mindkét mappa".to_owned(),
        "[a.jpg]".to_owned(),
    ] {
        assert!(ok.contains(&resz), "hiányzik: {resz}\n{ok}");
    }
    assert_eq!(olvas(&cel.join(".picasa.ini"))?, b"[a.jpg]\r\nstar=yes\r\n");
    Ok(())
}

static EGYSZERI_TORLESEK: AtomicUsize = AtomicUsize::new(0);
static TARTOS_TORLESEK: AtomicUsize = AtomicUsize::new(0);

/// Átmeneti zár (víruskereső, szinkronprogram): a forrás törlése először elbukik.
fn egyszer_zarolt(ut: &Path) -> io::Result<()> {
    let forrasban = ut.parent().and_then(Path::file_name) == Some("innen".as_ref());
    if forrasban && EGYSZERI_TORLESEK.fetch_add(1, Ordering::SeqCst) == 0 {
        return Err(io::Error::from(io::ErrorKind::PermissionDenied));
    }
    fs::remove_file(ut)
}

fn tartosan_zarolt(ut: &Path) -> io::Result<()> {
    if ut.parent().and_then(Path::file_name) == Some("innen".as_ref()) {
        TARTOS_TORLESEK.fetch_add(1, Ordering::SeqCst);
        return Err(io::Error::from(io::ErrorKind::PermissionDenied));
    }
    fs::remove_file(ut)
}

#[test]
fn atmeneti_zarolasnal_egyszer_ujraprobal_es_tartosnal_hibat_ad() -> Eredmeny {
    for (nev, torol, hibas, hivas) in [
        (
            "atmeneti",
            egyszer_zarolt as fn(&Path) -> io::Result<()>,
            0,
            &EGYSZERI_TORLESEK,
        ),
        ("tartos", tartosan_zarolt, 1, &TARTOS_TORLESEK),
    ] {
        let tar = Tar::uj(nev)?;
        let forras = tar.mappa("innen")?;
        let cel = tar.mappa("ide")?;
        ir(&forras.join("a.jpg"), b"kep")?;
        let muveletek = Muveletek {
            torol,
            ..Muveletek::valodi()
        };
        let kezdet = std::time::Instant::now();

        let eredmeny = athelyez(vec![forras.join("a.jpg")], &cel, &muveletek)?;

        assert!(kezdet.elapsed().as_millis() >= 100, "{nev}: nem várt");
        assert_eq!(eredmeny.hibas.len(), hibas, "{nev}");
        assert_eq!(hivas.load(Ordering::SeqCst), 2, "{nev}");
        assert_eq!(forras.join("a.jpg").exists(), hibas == 1, "{nev}");
        assert_eq!(cel.join("a.jpg").exists(), hibas == 0, "{nev}");
    }
    Ok(())
}

#[test]
#[cfg(unix)]
fn olvashatatlan_kiseromappanal_a_kep_nem_kerul_at_a_kisero_nelkul() -> Eredmeny {
    let tar = Tar::uj("olvashatatlan")?;
    let forras = tar.mappa("innen")?;
    let cel = tar.mappa("ide")?;
    ir(&forras.join("a.jpg"), b"kep")?;
    // önmagára mutató hivatkozás: a mappa nem olvasható (root alatt is)
    std::os::unix::fs::symlink("Originals", forras.join("Originals")).map_err(|e| e.to_string())?;

    let eredmeny = athelyez(vec![forras.join("a.jpg")], &cel, &Muveletek::valodi())?;

    assert_eq!(eredmeny.hibas.len(), 1);
    let ok = &eredmeny.hibas[0].1;
    assert!(
        ok.contains(&forras.join("Originals").display().to_string()),
        "{ok}"
    );
    assert_eq!(olvas(&forras.join("a.jpg"))?, b"kep");
    assert!(!cel.join("a.jpg").exists());
    Ok(())
}

#[path = "athelyezes_masolas_988_tesztek.rs"]
mod masolas_988;
