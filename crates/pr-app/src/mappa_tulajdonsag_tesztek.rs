//! A mappatulajdonság-modell tesztjei a PicasaPy futtatott értékeivel (#279).

use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::*;

#[path = "../tests/data/mappa_tulajdonsag_honapnevek.rs"]
mod honapnevek;
#[path = "../tests/data/mappa_tulajdonsag_mintak.rs"]
mod mintak;

use honapnevek::{TeruletNevek, HONAPNEV_MINTAK, TERULET_NEVEK};
use mintak::{
    Alap, Hatas, Muvelet, OkMinta, DATUM_ALAKOK, DATUM_ELEMZESEK, NEVEK, NYITASOK, OK_ESETEK,
    ZENE_SZURO, ZENE_UTAK, ZENE_UTAK_WINDOWS,
};

/// A tábla `$` jelét helyettesítő képzelt gyökér.
const GYOKER: &str = "/gy";

fn helyettesit(szoveg: &str) -> String {
    szoveg.replace('$', GYOKER)
}

/// Windowson az útvonalak fordított perjellel jönnek vissza; a tábla Linuxon mért.
fn perjeles(szoveg: &str) -> String {
    szoveg.replace('\\', "/")
}

fn nap(iso: &str) -> Result<Naptarnap, String> {
    let mut reszek = iso.split('-');
    let mut resz = || {
        reszek
            .next()
            .and_then(|r| r.parse::<u16>().ok())
            .ok_or_else(|| format!("hibás ISO-nap a táblában: {iso}"))
    };
    let (ev, honap, napja) = (resz()?, resz()?, resz()?);
    u8::try_from(honap)
        .ok()
        .zip(u8::try_from(napja).ok())
        .and_then(|(h, n)| Naptarnap::uj(ev, h, n))
        .ok_or_else(|| format!("nem létező nap a táblában: {iso}"))
}

fn adat(alap: &Alap) -> Result<MappaAdat, String> {
    let datum = if alap.datum.is_empty() {
        None
    } else {
        Some(nap(alap.datum)?)
    };
    Ok(MappaAdat {
        // a Windows-útvonal nem tartalmaz `$` jelet, így változatlan marad
        utvonal: helyettesit(alap.utvonal),
        datum,
        leiras: alap.leiras.to_owned(),
        helyszin: alap.helyszin.to_owned(),
        zene_be: alap.zene_be,
        zene_fajl: helyettesit(alap.zene_fajl),
    })
}

/// A terület hónapneveivel kiegészített dátumalak, ahogy a hívó a programban megadja.
fn datum_alak(terulet: &str, minta: &str) -> DatumAlak {
    let alak = DatumAlak::uj(minta);
    let nevek = |t: &TeruletNevek| HonapNevek {
        rovid: t.rovid.map(str::to_owned),
        hosszu: t.hosszu.map(str::to_owned),
        onallo: t.onallo.map(str::to_owned),
    };
    TERULET_NEVEK
        .iter()
        .find(|t| t.terulet == terulet)
        .map_or_else(|| alak.clone(), |t| alak.with_honapnevek(nevek(t)))
}

fn muvelet(p: &Piszkozat, m: &Muvelet) -> Result<Piszkozat, String> {
    Ok(match m {
        Muvelet::Nev(nev) => p.with_nev(nev),
        Muvelet::DatumSzoveg(szoveg) => p.with_datum_szoveg(szoveg),
        Muvelet::AutomatikusDatum => p.with_automatikus_datum(),
        Muvelet::Naptar(ev, honap, napja) => {
            p.with_valasztott_datum(Naptarnap::uj(*ev, *honap, *napja).ok_or("hibás naptári nap")?)
        }
        Muvelet::Hely(hely) => p.with_helyszin(hely),
        Muvelet::Leiras(leiras) => p.with_leiras(leiras),
        Muvelet::ZeneBe(be) => p.with_zene_be(*be),
        Muvelet::ZeneFajl(fajl) => p.with_zene_fajl(fajl),
        Muvelet::Tallozas(url) => p.with_tallozott_zene(&helyettesit(url)),
    })
}

fn vart_valtozas(hatas: &Hatas) -> Result<Valtozas, String> {
    let ut = |s: &str| PathBuf::from(helyettesit(s));
    let szoveg = |s: &Option<&str>| s.map(helyettesit);
    Ok(match hatas {
        Hatas::Atnevez(forras, cel) => Valtozas::Atnevezes {
            forras: ut(forras),
            cel: ut(cel),
        },
        Hatas::Nev(mappa, nev) => Valtozas::NevSor {
            mappa: ut(mappa),
            nev: (*nev).to_owned(),
        },
        Hatas::Hely(mappa, hely) => Valtozas::Helyszin {
            mappa: ut(mappa),
            helyszin: szoveg(hely),
        },
        Hatas::Leiras(mappa, leiras) => Valtozas::Leiras {
            mappa: ut(mappa),
            leiras: szoveg(leiras),
        },
        Hatas::Datum(mappa, datum) => Valtozas::Datum {
            mappa: ut(mappa),
            datum: datum.map(nap).transpose()?,
        },
        Hatas::Zene(mappa, be, fajl) => Valtozas::Zene {
            mappa: ut(mappa),
            bekapcsolva: *be,
            fajl: szoveg(fajl),
        },
    })
}

/// Rendben lévő, átnevezhető mappa foglalt nevek nélkül.
fn szabad_tenyek() -> MappaTenyek<'static> {
    MappaTenyek {
        letezik: true,
        rendszermappa: false,
        kep_szerkesztes_alatt: false,
        nev_foglalt: &|_| false,
    }
}

fn proba_adat(utvonal: &str) -> Result<MappaAdat, String> {
    Ok(MappaAdat {
        utvonal: utvonal.to_owned(),
        datum: Some(nap("2019-07-04")?),
        leiras: "Leírás".to_owned(),
        helyszin: "Vízpart".to_owned(),
        zene_be: true,
        zene_fajl: "/zene/nyar.mp3".to_owned(),
    })
}

fn proba_piszkozat() -> Result<Piszkozat, String> {
    Ok(Piszkozat::megnyit(
        proba_adat("/gy/regi")?,
        DatumAlak::uj("yyyy. MM. dd."),
    ))
}

/// A tábla egy OK/Mégse esetének lejátszása: a piszkozat és a lezárás eredménye.
fn lejatszas(m: &OkMinta) -> Result<(Piszkozat, Result<Vec<Valtozas>, OkHiba>), String> {
    let szabaly = if m.windows {
        UtSzabaly::Windows
    } else {
        UtSzabaly::Posix
    };
    let mut p =
        Piszkozat::megnyit(adat(&m.alap)?, datum_alak(m.terulet, m.minta)).with_utszabaly(szabaly);
    for lepes in m.muveletek {
        p = muvelet(&p, lepes)?;
    }
    let foglalt = |nev: &str| m.foglalt.contains(&nev);
    let tenyek = MappaTenyek {
        letezik: m.letezik,
        rendszermappa: m.rendszer,
        kep_szerkesztes_alatt: m.szerkesztes,
        nev_foglalt: &foglalt,
    };
    let gomb = if m.ok_gomb { Gomb::Ok } else { Gomb::Megse };
    let kapott = p.lezar(gomb, &tenyek);
    Ok((p, kapott))
}

#[test]
fn a_nyitas_mezoi_a_mert_ertekek() -> Result<(), String> {
    for m in NYITASOK {
        let p = Piszkozat::megnyit(adat(&m.alap)?, datum_alak(m.terulet, m.minta));
        assert_eq!(p.nev(), m.mezo_nev, "{}: név", m.nev);
        assert_eq!(p.datum_mezo(), m.mezo_datum, "{}: dátum", m.nev);
        assert_eq!(p.leiras(), m.mezo_leiras, "{}: leírás", m.nev);
        assert_eq!(p.helyszin(), m.mezo_helyszin, "{}: helyszín", m.nev);
        assert_eq!(p.zene_be(), m.mezo_zene_be, "{}: zene jelölő", m.nev);
        assert_eq!(p.zene_fajl(), m.mezo_zene_fajl, "{}: zenefájl", m.nev);
        assert_eq!(p.zene_mezo_engedett(), m.zene_mezo_engedett, "{}", m.nev);
        assert_eq!(p.zene_mezo_engedett(), m.tallozas_engedett, "{}", m.nev);
        assert_eq!(p.ok_engedett(), m.ok_engedett, "{}: OK", m.nev);
        let naptar = p.naptar_kezdonap().map(Naptarnap::iso).unwrap_or_default();
        assert_eq!(naptar, m.naptar_nap, "{}: naptár", m.nev);
    }
    Ok(())
}

#[test]
fn az_ok_es_a_megse_a_mert_valtozasokat_adja() -> Result<(), String> {
    for m in OK_ESETEK {
        let (p, kapott) = lejatszas(m)?;
        assert_eq!(p.ok_engedett(), m.ok_engedett, "{}: OK gomb", m.nev);
        let vart = m
            .hatasok
            .iter()
            .map(vart_valtozas)
            .collect::<Result<Vec<_>, _>>()?;
        if !m.ok_gomb {
            assert_eq!(kapott, Ok(Vec::new()), "{}: Mégse", m.nev);
            assert!(vart.is_empty() && !m.nyitva, "{}", m.nev);
        } else if !m.ok_engedett {
            assert_eq!(kapott, Err(OkHiba::HibasDatum), "{}", m.nev);
            assert!(vart.is_empty() && m.nyitva, "{}", m.nev);
        } else if !m.hiba.is_empty() {
            let Err(OkHiba::Atnevezes(hiba)) = kapott else {
                return Err(format!("{}: átnevezési hiba helyett {kapott:?}", m.nev));
            };
            assert_eq!(
                perjeles(&hiba.to_string()),
                helyettesit(m.hiba),
                "{}",
                m.nev
            );
            assert!(vart.is_empty() && m.nyitva, "{}", m.nev);
        } else if m.nyitva {
            assert_eq!(kapott, Err(OkHiba::NincsMappanev), "{}", m.nev);
            assert!(vart.is_empty(), "{}", m.nev);
        } else {
            assert_eq!(kapott, Ok(vart), "{}", m.nev);
        }
    }
    Ok(())
}

#[test]
fn a_nevtisztitas_es_az_atnevezesi_hibak_a_mertek() -> Result<(), String> {
    for m in NEVEK {
        let foglalt = |nev: &str| m.foglalt.contains(&nev);
        let tenyek = MappaTenyek {
            nev_foglalt: &foglalt,
            ..szabad_tenyek()
        };
        let kapott = proba_piszkozat()?
            .with_nev(m.beirt)
            .lezar(Gomb::Ok, &tenyek);
        if !m.hiba.is_empty() {
            let Err(OkHiba::Atnevezes(hiba)) = kapott else {
                return Err(format!("{:?}: hiba helyett {kapott:?}", m.beirt));
            };
            assert_eq!(hiba.to_string(), m.hiba, "{:?}", m.beirt);
            continue;
        }
        assert_eq!(nevtisztitas(m.beirt), m.cel, "{:?}", m.beirt);
        let valtozasok = kapott.map_err(|h| format!("{:?}: {h:?}", m.beirt))?;
        let cel = PathBuf::from("/gy").join(m.cel);
        let atnevezes = Valtozas::Atnevezes {
            forras: PathBuf::from("/gy/regi"),
            cel: cel.clone(),
        };
        assert_eq!(
            valtozasok.contains(&atnevezes),
            m.cel != "regi",
            "{:?}",
            m.beirt
        );
        assert!(
            valtozasok.contains(&Valtozas::NevSor {
                mappa: cel,
                nev: m.cel.to_owned(),
            }),
            "{:?}: {valtozasok:?}",
            m.beirt
        );
    }
    Ok(())
}

#[test]
fn a_datummezo_alakja_a_mert() -> Result<(), String> {
    for (minta, iso, mezo) in DATUM_ALAKOK {
        assert_eq!(
            DatumAlak::uj(minta).formaz(nap(iso)?),
            *mezo,
            "{minta} {iso}"
        );
    }
    Ok(())
}

/// A mért elemzés: `None` hibás, "" automatikus, különben az ISO-nap.
fn elemzes_a_mert(
    alak: &DatumAlak,
    szoveg: &str,
    vart: Option<&str>,
    hol: &str,
) -> Result<(), String> {
    let kapott = alak.elemez(szoveg);
    match vart {
        None => assert_eq!(kapott, Datum::Hibas(szoveg.to_owned()), "{hol} {szoveg:?}"),
        Some("") => assert_eq!(kapott, Datum::Automatikus, "{hol} {szoveg:?}"),
        Some(iso) => {
            let Datum::Valasztott(n) = kapott else {
                return Err(format!("{hol} {szoveg:?}: {iso} helyett {kapott:?}"));
            };
            assert_eq!(n.iso(), iso, "{hol} {szoveg:?}");
        }
    }
    Ok(())
}

#[test]
fn a_beirt_datum_elemzese_a_mert() -> Result<(), String> {
    for (minta, szoveg, vart) in DATUM_ELEMZESEK {
        elemzes_a_mert(&DatumAlak::uj(minta), szoveg, *vart, minta)?;
    }
    Ok(())
}

#[test]
fn a_honapneves_datummezo_kiirasa_es_visszaolvasasa_a_mert() -> Result<(), String> {
    for m in HONAPNEV_MINTAK {
        let alak = datum_alak(m.terulet, m.minta);
        let hol = format!("{} {}", m.terulet, m.minta);
        for (iso, mezo, vissza) in m.alakok {
            assert_eq!(alak.formaz(nap(iso)?), *mezo, "{hol} {iso}");
            elemzes_a_mert(&alak, mezo, *vissza, &hol)?;
        }
    }
    Ok(())
}

#[test]
fn a_honapneves_beirt_datum_elemzese_a_mert() -> Result<(), String> {
    for m in HONAPNEV_MINTAK {
        let alak = datum_alak(m.terulet, m.minta);
        let hol = format!("{} {}", m.terulet, m.minta);
        for (szoveg, vart) in m.elemzesek {
            elemzes_a_mert(&alak, szoveg, *vart, &hol)?;
        }
    }
    Ok(())
}

#[test]
fn a_zeneutvonal_a_mert_helyi_alak() {
    for (szabaly, tabla) in [
        (UtSzabaly::Posix, ZENE_UTAK),
        (UtSzabaly::Windows, ZENE_UTAK_WINDOWS),
    ] {
        for (beirt, helyi) in tabla {
            assert_eq!(
                helyi_utvonal(beirt, szabaly),
                *helyi,
                "{szabaly:?} {beirt:?}"
            );
        }
    }
}

/// Az OK-ra kimenő zeneváltozás fájlútvonala.
fn mentett_zene(p: &Piszkozat) -> Result<Option<String>, String> {
    p.lezar(Gomb::Ok, &szabad_tenyek())
        .map_err(|h| format!("{h:?}"))?
        .into_iter()
        .find_map(|v| match v {
            Valtozas::Zene { fajl, .. } => Some(fajl),
            _ => None,
        })
        .ok_or_else(|| "nincs zeneváltozás".to_owned())
}

#[test]
fn a_windowsos_zene_url_vegponttol_vegpontig_a_mert_alak() -> Result<(), String> {
    // a Windows-szabályt a teszt választja, így Linuxon és Windowson ugyanazt méri
    let nyitott = proba_piszkozat()?.with_utszabaly(UtSzabaly::Windows);
    assert!(ZENE_UTAK_WINDOWS
        .iter()
        .any(|(beirt, helyi)| beirt.starts_with("file:///C:/") && helyi.starts_with("C:\\")));
    for (beirt, helyi) in ZENE_UTAK_WINDOWS {
        let tallozott = nyitott.with_tallozott_zene(beirt);
        assert_eq!(tallozott.zene_fajl(), *helyi, "{beirt:?}: tallózás");
        let vart = (!helyi.is_empty()).then(|| (*helyi).to_owned());
        for p in [tallozott, nyitott.with_zene_fajl(beirt)] {
            assert_eq!(mentett_zene(&p)?, vart, "{beirt:?}: mentés");
        }
    }
    Ok(())
}

#[test]
fn a_megnyitott_piszkozat_a_futo_gep_utvonalszabalyat_hasznalja() -> Result<(), String> {
    let p = proba_piszkozat()?.with_tallozott_zene("file:///C:/a.mp3");
    let vart = if cfg!(windows) {
        "C:\\a.mp3"
    } else {
        "/C:/a.mp3"
    };
    assert_eq!(p.zene_fajl(), vart);
    Ok(())
}

#[test]
fn a_tallozas_szuroje_a_platform_hangformatumai() {
    let [elso, masodik] = zene_kiterjesztesek();
    let kapott = format!("Music files (*.{elso}, *.{masodik})");
    let vart = if cfg!(windows) {
        // az eredeti `album.fen` `win_filter` értéke
        "Music files (*.mp3, *.wma)"
    } else {
        ZENE_SZURO
    };
    assert_eq!(kapott, vart);
}

#[test]
fn a_meghajtobetus_url_elejerol_a_perjel_lekerul() {
    assert_eq!(meghajto_perjel_nelkul("/C:/Zene/a.mp3"), "C:/Zene/a.mp3");
    assert_eq!(meghajto_perjel_nelkul("/c:"), "c:");
    assert_eq!(meghajto_perjel_nelkul("/zene/a.mp3"), "/zene/a.mp3");
    assert_eq!(meghajto_perjel_nelkul("//gep/C:/a.mp3"), "//gep/C:/a.mp3");
    assert_eq!(meghajto_perjel_nelkul("/C:zene"), "/C:zene");
}

#[test]
fn a_tiltott_nev_nem_megy_ki_atnevezeskent() -> Result<(), String> {
    for tiltott in ["", " . ", "/\\:*?\"<>|", "com1", "LPT9.txt"] {
        let kapott = proba_piszkozat()?
            .with_nev(tiltott)
            .lezar(Gomb::Ok, &szabad_tenyek());
        assert!(
            matches!(kapott, Err(OkHiba::Atnevezes(_))),
            "{tiltott:?}: {kapott:?}"
        );
    }
    Ok(())
}

#[test]
fn a_megse_utan_semmi_sem_megy_ki() -> Result<(), String> {
    let kuldheto = proba_piszkozat()?
        .with_nev("uj")
        .with_leiras("más")
        .with_zene_be(false);
    // ugyanez OK-val kimenne, tehát a Mégse nem azért üres, mert nincs mit küldeni
    let ok_utan = kuldheto.lezar(Gomb::Ok, &szabad_tenyek());
    assert!(ok_utan.is_ok_and(|valtozasok| !valtozasok.is_empty()));
    let hibas = kuldheto.with_datum_szoveg("nem-datum");
    for p in [kuldheto, hibas] {
        assert_eq!(p.lezar(Gomb::Megse, &szabad_tenyek()), Ok(Vec::new()));
    }
    Ok(())
}

#[test]
fn az_automatikus_datum_a_kezi_felulirast_torli() -> Result<(), String> {
    let p = proba_piszkozat()?.with_automatikus_datum();
    assert_eq!(p.datum(), Datum::Automatikus);
    let valtozasok = p
        .lezar(Gomb::Ok, &szabad_tenyek())
        .map_err(|h| format!("{h:?}"))?;
    assert!(valtozasok.contains(&Valtozas::Datum {
        mappa: PathBuf::from("/gy/regi"),
        datum: None,
    }));
    Ok(())
}

#[test]
fn a_piszkozat_modositasa_uj_peldanyt_ad() -> Result<(), String> {
    let eredeti = proba_piszkozat()?;
    let masolat = eredeti.clone();
    let uj = eredeti.with_nev("x").with_automatikus_datum();
    assert_ne!(uj, masolat);
    assert_eq!(eredeti, masolat);
    Ok(())
}

#[test]
fn a_naptari_nap_csak_letezo_napot_fogad() {
    assert!(Naptarnap::uj(2020, 2, 29).is_some());
    assert!(Naptarnap::uj(2000, 2, 29).is_some());
    assert!(Naptarnap::uj(1900, 2, 29).is_none());
    assert!(Naptarnap::uj(2019, 2, 29).is_none());
    assert!(Naptarnap::uj(2019, 4, 31).is_none());
    assert!(Naptarnap::uj(2019, 13, 1).is_none());
    assert!(Naptarnap::uj(2019, 1, 0).is_none());
    assert!(Naptarnap::uj(99, 1, 1).is_none());
    assert!(Naptarnap::uj(10000, 1, 1).is_none());
}

#[test]
fn az_atnevezesi_hiba_a_mert_cimu_hibaablakot_adja() -> Result<(), String> {
    let hibas: Vec<_> = OK_ESETEK.iter().filter(|m| !m.hiba.is_empty()).collect();
    assert!(!hibas.is_empty(), "a táblában nincs átnevezési hiba");
    for m in hibas {
        let (_, kapott) = lejatszas(m)?;
        let ablak = kapott
            .err()
            .and_then(|hiba| hiba.hibaablak())
            .ok_or_else(|| format!("{}: nincs hibaablak", m.nev))?;
        assert_eq!(ablak.cim, m.hiba_cim, "{}", m.nev);
        assert_eq!(perjeles(&ablak.szoveg), helyettesit(m.hiba), "{}", m.nev);
    }
    Ok(())
}

#[test]
fn hibas_datumnal_es_nevtelen_mappanal_nincs_hibaablak() {
    assert_eq!(OkHiba::HibasDatum.hibaablak(), None);
    assert_eq!(OkHiba::NincsMappanev.hibaablak(), None);
}

/// Ideiglenes mappa a munkafa `.tmp/` alatt, benne a `regi` mappa egy képpel és inivel.
struct Probamappa {
    gyoker: PathBuf,
    jogok: Vec<(PathBuf, fs::Permissions)>,
}

impl Probamappa {
    fn uj(nev: &str) -> Result<Self, String> {
        let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or("nincs meg a munkafa gyökere")?
            .join(".tmp")
            .join(format!("picarust-tulajdonsag-{nev}-{}", std::process::id()));
        let mappa = gyoker.join("regi");
        let io = |hiba: std::io::Error| hiba.to_string();
        fs::create_dir_all(&mappa).map_err(io)?;
        fs::write(mappa.join("a.jpg"), b"kep").map_err(io)?;
        fs::write(mappa.join(".picasa.ini"), "[Picasa]\nlocation=Vízpart\n").map_err(io)?;
        Ok(Self {
            gyoker,
            jogok: Vec::new(),
        })
    }

    /// A fa minden eleme csak olvasható lesz (rootként a jogosultság nem véd, a pillanatkép igen).
    fn csak_olvashato(mut self) -> Result<Self, String> {
        for (ut, _, _) in pillanatkep(&self.gyoker)?.into_iter().rev() {
            let jogok = fs::metadata(&ut).map_err(|h| h.to_string())?.permissions();
            let mut szukitett = jogok.clone();
            szukitett.set_readonly(true);
            fs::set_permissions(&ut, szukitett).map_err(|h| h.to_string())?;
            self.jogok.push((ut, jogok));
        }
        Ok(self)
    }
}

impl Drop for Probamappa {
    fn drop(&mut self) {
        for (ut, jogok) in self.jogok.drain(..).rev() {
            let _ = fs::set_permissions(ut, jogok);
        }
        let _ = fs::remove_dir_all(&self.gyoker);
    }
}

type Bejegyzes = (PathBuf, Option<Vec<u8>>, SystemTime);

/// A fa minden eleme útvonal szerint rendezve: tartalom (mappánál `None`) és módosítási idő.
fn pillanatkep(ut: &Path) -> Result<Vec<Bejegyzes>, String> {
    let io = |hiba: std::io::Error| hiba.to_string();
    let adatok = fs::metadata(ut).map_err(io)?;
    let ido = adatok.modified().map_err(io)?;
    if !adatok.is_dir() {
        return Ok(vec![(ut.to_owned(), Some(fs::read(ut).map_err(io)?), ido)]);
    }
    let mut gyerekek = fs::read_dir(ut)
        .map_err(io)?
        .map(|bejegyzes| bejegyzes.map(|b| b.path()).map_err(io))
        .collect::<Result<Vec<_>, _>>()?;
    gyerekek.sort();
    let mut ki = vec![(ut.to_owned(), None, ido)];
    for gyerek in gyerekek {
        ki.extend(pillanatkep(&gyerek)?);
    }
    Ok(ki)
}

#[test]
fn a_lezar_csak_muveletleirast_ad_a_lemez_valtozatlan() -> Result<(), String> {
    // írható fán a megtörtént írás látszik, csak olvashatón a hibára futó kísérlet
    for proba in [
        Probamappa::uj("irhato")?,
        Probamappa::uj("zart")?.csak_olvashato()?,
    ] {
        let forras = proba.gyoker.join("regi");
        let cel = proba.gyoker.join("uj");
        let p = Piszkozat::megnyit(
            proba_adat(&forras.to_string_lossy())?,
            DatumAlak::uj("yyyy. MM. dd."),
        )
        .with_nev("uj")
        .with_helyszin("Part")
        .with_leiras("más")
        .with_automatikus_datum()
        .with_zene_be(false);
        let elotte = pillanatkep(&proba.gyoker)?;
        let kapott = p.lezar(Gomb::Ok, &szabad_tenyek());
        assert_eq!(pillanatkep(&proba.gyoker)?, elotte);
        assert!(forras.is_dir() && !cel.exists());
        // a leírás mind a hatféle írást kéri, tehát volna mit a lemezre vinni
        let mappa = cel.clone();
        let vart = vec![
            Valtozas::Atnevezes { forras, cel },
            Valtozas::NevSor {
                mappa: mappa.clone(),
                nev: "uj".to_owned(),
            },
            Valtozas::Helyszin {
                mappa: mappa.clone(),
                helyszin: Some("Part".to_owned()),
            },
            Valtozas::Leiras {
                mappa: mappa.clone(),
                leiras: Some("más".to_owned()),
            },
            Valtozas::Datum {
                mappa: mappa.clone(),
                datum: None,
            },
            Valtozas::Zene {
                mappa,
                bekapcsolva: false,
                fajl: Some(helyi_utvonal("/zene/nyar.mp3", UtSzabaly::futo())),
            },
        ];
        assert_eq!(kapott, Ok(vart));
    }
    Ok(())
}
