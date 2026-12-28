use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use super::iras::{
    csere_ujraprobalva, dokumentum_frissit, dokumentum_frissit_cserevel, mappa_leiras_ir,
    mappa_leiras_olvas, szakasz_masol, szovegreteg_ir, szovegreteg_olvas,
};
use super::{Encoding, IniDocument, LineEnding};

static TESZT_SZAMLALO: AtomicU64 = AtomicU64::new(0);

struct TesztMappa(PathBuf);

impl TesztMappa {
    fn uj(nev: &str) -> Result<Self, String> {
        let az = TESZT_SZAMLALO.fetch_add(1, Ordering::Relaxed);
        let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or_else(|| "nem található a munkafa gyökere".to_string())?
            .join(".tmp")
            .join(format!("pr-ini-iras-{nev}-{}-{az}", std::process::id()));
        if gyoker.exists() {
            fs::remove_dir_all(&gyoker).map_err(|h| h.to_string())?;
        }
        fs::create_dir_all(&gyoker).map_err(|h| h.to_string())?;
        Ok(Self(gyoker))
    }
}

impl Drop for TesztMappa {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn szovegreteg_olvasasa_es_masolasa_a_forras_megtartasaval() -> Result<(), String> {
    let mappa = TesztMappa::uj("szovegreteg-masol")?;
    let forras = mappa.0.join("forras.ini");
    let cel = mappa.0.join("cel.ini");
    fs::write(&forras, b"[a.jpg]\r\ntext=1;Nyar\r\ntextactive=0\r\n")
        .map_err(|hiba| hiba.to_string())?;

    assert_eq!(
        szovegreteg_olvas(&forras, "a.jpg").map_err(|h| h.to_string())?,
        Some("1;Nyar".into())
    );
    szovegreteg_ir(&cel, &["b.jpg"], "1;Nyar", "7").map_err(|hiba| hiba.to_string())?;

    assert_eq!(
        fs::read(&cel).map_err(|hiba| hiba.to_string())?,
        b"[b.jpg]\r\ntext=1;Nyar\r\ntextactive=1\r\nbackuphash=7\r\n"
    );
    assert_eq!(
        fs::read(&forras).map_err(|hiba| hiba.to_string())?,
        b"[a.jpg]\r\ntext=1;Nyar\r\ntextactive=0\r\n"
    );
    Ok(())
}

#[test]
fn a_szakaszmasolas_visszavonasa_a_parhuzamos_modositast_meghagyja() -> Result<(), String> {
    let mappa = TesztMappa::uj("szakasz-visszavon")?;
    let forras = mappa.0.join("forras.ini");
    let cel = mappa.0.join("cel.ini");
    fs::write(&forras, b"[a.jpg]\r\nstar=yes\r\n").map_err(|h| h.to_string())?;
    fs::write(&cel, b"[b.jpg]\r\nstar=yes\r\n").map_err(|h| h.to_string())?;

    let masolat = szakasz_masol(&forras, &cel, "a.jpg", "a.jpg")
        .map_err(|h| h.to_string())?
        .ok_or("nem készült másolat")?;
    dokumentum_frissit(&cel, false, |doc| {
        doc.ertek_beallitva("b.jpg", "caption", "közben")
    })
    .map_err(|h| h.to_string())?;
    masolat.visszavon().map_err(|h| h.to_string())?;

    assert_eq!(
        fs::read(&cel).map_err(|h| h.to_string())?,
        "[b.jpg]\r\nstar=yes\r\ncaption=közben\r\n".as_bytes()
    );
    assert!(szakasz_masol(&forras, &cel, "nincs.jpg", "a.jpg")
        .map_err(|h| h.to_string())?
        .is_none());
    Ok(())
}

#[test]
fn ures_dokumentumba_crlf_sorveggel_es_uj_szakasszal_ir() -> Result<(), String> {
    let doc = IniDocument::ures()
        .ertek_beallitva("Picasa", "description", "Nyaralás")
        .map_err(|h| h.to_string())?;
    assert_eq!(doc.sorveg(), LineEnding::CrLf);
    let bytes = doc.serialize().map_err(|h| h.to_string())?;
    assert_eq!(bytes, b"[Picasa]\r\ndescription=Nyaral\xc3\xa1s\r\n");
    Ok(())
}

#[test]
fn meglevo_lf_sorveget_kommentet_es_ismeretlen_kulcsot_megoriz() -> Result<(), String> {
    let eredeti =
        b"; fejlec komment\n[Picasa]\nname=Album\n# koztes\ndate=2025-01-01\n[kep.jpg]\nstar=yes\n";
    let doc = IniDocument::parse(eredeti).map_err(|h| h.to_string())?;
    let modositott = doc
        .ertek_beallitva("Picasa", "description", "Első leírás")
        .map_err(|h| h.to_string())?;
    let kimenet = modositott.serialize().map_err(|h| h.to_string())?;
    assert_eq!(
        String::from_utf8_lossy(&kimenet),
        "; fejlec komment\n[Picasa]\nname=Album\n# koztes\ndate=2025-01-01\ndescription=Első leírás\n[kep.jpg]\nstar=yes\n"
    );

    let felulirt = modositott
        .ertek_beallitva("picasa", "DESCRIPTION", "Második")
        .map_err(|h| h.to_string())?;
    let kimenet2 = felulirt.serialize().map_err(|h| h.to_string())?;
    assert_eq!(
        String::from_utf8_lossy(&kimenet2),
        "; fejlec komment\n[Picasa]\nname=Album\n# koztes\ndate=2025-01-01\ndescription=Második\n[kep.jpg]\nstar=yes\n"
    );

    let torolt = felulirt
        .kulcs_torolve("Picasa", "description")
        .map_err(|h| h.to_string())?;
    assert_eq!(torolt.serialize().map_err(|h| h.to_string())?, eredeti);
    Ok(())
}

#[test]
fn uresre_valto_szakasz_eltunik_ha_toroljuk_az_egyetlen_kulcsot() -> Result<(), String> {
    let doc = IniDocument::parse(b"[Picasa]\r\ndescription=Teszt\r\n[a.jpg]\r\nstar=yes\r\n")
        .map_err(|h| h.to_string())?;
    let torolt = doc
        .kulcs_torolve("Picasa", "description")
        .map_err(|h| h.to_string())?;
    assert!(torolt.section("Picasa").is_none());
    assert_eq!(
        torolt.serialize().map_err(|h| h.to_string())?,
        b"[a.jpg]\r\nstar=yes\r\n"
    );
    Ok(())
}

#[test]
fn latin1_fajlba_nem_illo_karakternel_utf8_ra_valt() -> Result<(), String> {
    let mut bemenet = b"[Picasa]\nname=".to_vec();
    bemenet.push(0xe9); // latin-1 'é'
    bemenet.push(b'\n');
    let doc = IniDocument::parse(&bemenet).map_err(|h| h.to_string())?;
    assert_eq!(doc.encoding(), Encoding::Latin1);

    let modositott = doc
        .ertek_beallitva("Picasa", "description", "Őszi túra űrhajóval")
        .map_err(|h| h.to_string())?;
    assert_eq!(modositott.encoding(), Encoding::Utf8);
    let kimenet = modositott.serialize().map_err(|h| h.to_string())?;
    let szoveg = String::from_utf8(kimenet).map_err(|h| h.to_string())?;
    assert!(szoveg.contains("name=é\n"));
    assert!(szoveg.contains("description=Őszi túra űrhajóval\n"));
    Ok(())
}

#[test]
fn leiras_olvasas_es_iras_bak_mentessel_es_legacy_visszaesessel() -> Result<(), String> {
    let mappa = TesztMappa::uj("leiras")?;
    assert_eq!(mappa_leiras_olvas(&mappa.0), "");

    let legacy = mappa.0.join("Picasa.ini");
    fs::write(&legacy, "[Picasa]\ndescription=Régi leírás\n").map_err(|h| h.to_string())?;
    assert_eq!(mappa_leiras_olvas(&mappa.0), "Régi leírás");

    let mentett = mappa_leiras_ir(&mappa.0, "  Új leírás  ").map_err(|h| h.to_string())?;
    assert_eq!(mentett, "Új leírás");
    assert_eq!(mappa_leiras_olvas(&mappa.0), "Új leírás");
    assert!(mappa.0.join(".picasa.ini").is_file());

    let mentett2 = mappa_leiras_ir(&mappa.0, "Még újabb").map_err(|h| h.to_string())?;
    assert_eq!(mentett2, "Még újabb");
    let bak = mappa.0.join(".picasa.ini.bak");
    assert!(bak.is_file());
    let bak_szoveg = fs::read_to_string(&bak).map_err(|h| h.to_string())?;
    assert!(bak_szoveg.contains("description=Új leírás"));

    let ures = mappa_leiras_ir(&mappa.0, "   \t ").map_err(|h| h.to_string())?;
    assert_eq!(ures, "");
    assert_eq!(mappa_leiras_olvas(&mappa.0), "");
    Ok(())
}

#[test]
fn dokumentum_frissit_megorzi_az_eredeti_bomot() -> Result<(), String> {
    let mappa = TesztMappa::uj("bom")?;
    let ini = mappa.0.join(".picasa.ini");
    fs::write(&ini, b"\xef\xbb\xbf[a.jpg]\r\nstar=yes\r\n").map_err(|h| h.to_string())?;
    let doc = dokumentum_frissit(&ini, true, |doc| {
        doc.ertek_beallitva("Picasa", "description", "BOM teszt")
    })
    .map_err(|h| h.to_string())?;
    assert!(doc.has_bom());
    let nyers = fs::read(&ini).map_err(|h| h.to_string())?;
    assert!(nyers.starts_with(b"\xef\xbb\xbf"));
    assert_eq!(mappa_leiras_olvas(&mappa.0), "BOM teszt");
    Ok(())
}

#[test]
fn latin1_fajlban_a_beleillo_karakter_latin1_marad() -> Result<(), String> {
    let mut bemenet = b"[Picasa]\nname=".to_vec();
    bemenet.push(0xe9);
    bemenet.push(b'\n');
    let latin = IniDocument::parse(&bemenet).map_err(|h| h.to_string())?;
    assert_eq!(latin.encoding(), Encoding::Latin1);

    let modositott = latin
        .ertek_beallitva("Picasa", "description", "Béla")
        .map_err(|h| h.to_string())?;
    assert_eq!(modositott.encoding(), Encoding::Latin1);
    let kimenet = modositott.serialize().map_err(|h| h.to_string())?;
    assert_eq!(kimenet, b"[Picasa]\nname=\xe9\ndescription=B\xe9la\n");
    Ok(())
}

#[test]
fn sorvegjel_nelkuli_bevezeto_sor_lezarodik_az_uj_szakasz_elott() -> Result<(), String> {
    let doc = IniDocument::parse(b"; megjegyzes").map_err(|h| h.to_string())?;
    let modositott = doc
        .ertek_beallitva("Picasa", "description", "Új")
        .map_err(|h| h.to_string())?;
    let kimenet = modositott.serialize().map_err(|h| h.to_string())?;
    assert_eq!(
        String::from_utf8_lossy(&kimenet),
        "; megjegyzes\r\n[Picasa]\r\ndescription=Új\r\n"
    );
    Ok(())
}

#[test]
fn hianyzo_kulcs_vagy_szakasz_torlese_valtozatlanul_hagyja_a_dokumentumot() -> Result<(), String> {
    let eredeti = b"[a.jpg]\r\nstar=yes\r\n";
    let doc = IniDocument::parse(eredeti).map_err(|h| h.to_string())?;
    let nincs_szakasz = doc
        .kulcs_torolve("Picasa", "description")
        .map_err(|h| h.to_string())?;
    assert_eq!(
        nincs_szakasz.serialize().map_err(|h| h.to_string())?,
        eredeti
    );
    let nincs_kulcs = doc
        .kulcs_torolve("a.jpg", "description")
        .map_err(|h| h.to_string())?;
    assert_eq!(nincs_kulcs.serialize().map_err(|h| h.to_string())?, eredeti);
    Ok(())
}

#[test]
fn nem_letezo_fajl_torlesekor_nem_jon_letre_ures_ini() -> Result<(), String> {
    let mappa = TesztMappa::uj("nincs-fajl")?;
    let ures = mappa_leiras_ir(&mappa.0, "  ").map_err(|h| h.to_string())?;
    assert_eq!(ures, "");
    assert!(!mappa.0.join(".picasa.ini").exists());
    Ok(())
}

#[test]
fn parhuzamos_irasok_sem_hagynak_felig_kesz_fajlt_vagy_atmeneti_maradekot() -> Result<(), String> {
    let mappa = TesztMappa::uj("parhuzamos")?;
    let szalak: Vec<_> = (0..8)
        .map(|sorszam| {
            let ut = mappa.0.clone();
            std::thread::spawn(move || mappa_leiras_ir(&ut, &format!("Szöveg {sorszam}")))
        })
        .collect();
    for szal in szalak {
        szal.join()
            .map_err(|_| "az író szál pánikolt".to_string())?
            .map_err(|h| h.to_string())?;
    }
    let leiras = mappa_leiras_olvas(&mappa.0);
    assert!(leiras.starts_with("Szöveg "), "váratlan leírás: {leiras}");
    let maradekok = fs::read_dir(&mappa.0)
        .map_err(|h| h.to_string())?
        .filter_map(Result::ok)
        .filter(|bejegyzes| bejegyzes.file_name().to_string_lossy().contains(".tmp."))
        .count();
    assert_eq!(maradekok, 0);
    Ok(())
}

#[test]
fn a_csillag_torlese_szakaszt_megtartva_ures_kepszakaszt_hagy() -> Result<(), String> {
    // A PicasaPy 5396-os próbájának bájtjai.
    let doc = IniDocument::parse(b"[7.jpg]\r\nstar=yes\r\n").map_err(|h| h.to_string())?;
    let torolt = doc
        .kulcs_torolve_szakaszt_megtartva("7.jpg", "star")
        .map_err(|h| h.to_string())?;
    assert!(torolt.section("7.jpg").is_some());
    assert_eq!(
        torolt.serialize().map_err(|h| h.to_string())?,
        b"[7.jpg]\r\n"
    );

    // A többi sor megmarad, a szakasz nem ürül ki.
    let doc = IniDocument::parse(b"[7.jpg]\r\nstar=yes\r\ncaption=Nyaralas\r\n")
        .map_err(|h| h.to_string())?;
    let torolt = doc
        .kulcs_torolve_szakaszt_megtartva("7.jpg", "star")
        .map_err(|h| h.to_string())?;
    assert_eq!(
        torolt.serialize().map_err(|h| h.to_string())?,
        b"[7.jpg]\r\ncaption=Nyaralas\r\n"
    );
    Ok(())
}

#[test]
fn a_sima_kulcstorles_tovabbra_is_torli_az_uresse_valo_szakaszt() -> Result<(), String> {
    // A PicasaPy `with_removed` útja: a szakasz a kulccsal együtt eltűnik.
    let doc = IniDocument::parse(b"[7.jpg]\r\nstar=yes\r\n[8.jpg]\r\nstar=yes\r\n")
        .map_err(|h| h.to_string())?;
    let torolt = doc
        .kulcs_torolve("7.jpg", "star")
        .map_err(|h| h.to_string())?;
    assert_eq!(
        torolt.serialize().map_err(|h| h.to_string())?,
        b"[8.jpg]\r\nstar=yes\r\n"
    );
    Ok(())
}

/// A csere `hibas` darab `hiba` után sikerül; a visszaadott érték: hívások, várakozások (ms).
fn csere_proba(hibas: u32, hiba: io::ErrorKind) -> (io::Result<()>, u32, Vec<u128>) {
    let mut hivas = 0;
    let mut varakozasok = Vec::new();
    let eredmeny = csere_ujraprobalva(
        || {
            hivas += 1;
            if hivas <= hibas {
                Err(io::Error::from(hiba))
            } else {
                Ok(())
            }
        },
        |ido| varakozasok.push(ido.as_millis()),
    );
    (eredmeny, hivas, varakozasok)
}

#[test]
fn a_zarolt_ini_cseret_ujraprobalja() {
    // A PicasaPy 6043-as próbája: egyszer zárolt, utána sikeres.
    let (eredmeny, hivas, varakozasok) = csere_proba(1, io::ErrorKind::PermissionDenied);
    assert!(eredmeny.is_ok());
    assert_eq!((hivas, varakozasok), (2, vec![50]));
}

#[test]
fn a_tartos_zarolas_nyolc_ujraproba_utan_hibat_ad() {
    let (eredmeny, hivas, varakozasok) = csere_proba(u32::MAX, io::ErrorKind::PermissionDenied);
    assert!(eredmeny.is_err());
    assert_eq!(
        (hivas, varakozasok),
        (9, vec![50, 100, 150, 200, 250, 300, 350, 400])
    );
}

#[test]
fn a_nem_zarolasi_hiba_ujraproba_nelkul_visszajon() {
    let (eredmeny, hivas, varakozasok) = csere_proba(u32::MAX, io::ErrorKind::NotFound);
    assert!(eredmeny.is_err());
    assert_eq!((hivas, varakozasok), (1, Vec::new()));
}

#[test]
fn a_windows_megosztasi_hibakat_ujraprobalja() {
    // A Windows 32-es és 33-as megosztási és zárolási hibakódja is újrapróbál.
    for kod in [32, 33] {
        let mut hivas = 0;
        let eredmeny = csere_ujraprobalva(
            || {
                hivas += 1;
                if hivas == 1 {
                    Err(io::Error::from_raw_os_error(kod))
                } else {
                    Ok(())
                }
            },
            |_| {},
        );
        assert!(eredmeny.is_ok(), "a {kod} kód nem próbált újra");
        assert_eq!(hivas, 2);
    }
}

#[test]
fn a_dokumentum_frissit_ujraprobalja_az_egyszer_zarolt_cseret() -> Result<(), String> {
    // A PicasaPy 6043-as próbája: egyszer 32-es hiba, utána friss tartalom.
    let mappa = TesztMappa::uj("6043-zar")?;
    let ini = mappa.0.join(".picasa.ini");
    fs::write(&ini, "[a.jpg]\ncaption=eredeti\n").map_err(|h| h.to_string())?;
    let probak = std::cell::Cell::new(0);
    let csere = |forras: &Path, cel: &Path| {
        if cel == ini && probak.get() == 0 {
            probak.set(1);
            return Err(io::Error::from_raw_os_error(32));
        }
        probak.set(probak.get() + 1);
        fs::rename(forras, cel)
    };
    dokumentum_frissit_cserevel(
        &ini,
        false,
        |dokumentum| dokumentum.ertek_beallitva("a.jpg", "caption", "friss"),
        &csere,
    )
    .map_err(|h| h.to_string())?;
    assert_eq!(probak.get(), 2);
    let tartalom = fs::read_to_string(&ini).map_err(|h| h.to_string())?;
    assert_eq!(tartalom, "[a.jpg]\ncaption=friss\n");
    Ok(())
}
