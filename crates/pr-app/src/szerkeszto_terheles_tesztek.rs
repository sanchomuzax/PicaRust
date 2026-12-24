//! Terheléses próbák: sok egymásra rakott szerkesztés egyetlen képen (#658).

use crate::effekt_katalogus::{ful_csempei, Valtozat};
use crate::effekt_parameterek::Fajta;
use crate::kepernyokep::picasapy_referencia_fajl;
use crate::szerkeszto::{
    crop_olvasasa, filters_mentese, filters_olvasasa, render_vagassal, Szerkeszto,
};
use crate::szerkeszto_tar::{szamol_vegig, Szamolt};
use crate::szerkeszto_vagas::VagasKeret;
use image::{Rgb, RgbImage};
use pr_render::reszeredmeny::Reszeredmenyek;
use std::io::Write;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::Arc;

const MIB: usize = 1024 * 1024;
/// A keretek növelik a képet: e fölött a lépésenkénti próba az eredeti képről folytatja.
const NOVEKEDESI_HATAR: u32 = 480;
const VAGAS: &str = "20002000e000e000";

/// A próba saját mappája a munkafa `.tmp` könyvtárában; a végén törlődik.
struct TesztMappa(PathBuf);

impl TesztMappa {
    fn uj(nev: &str) -> Result<Self, String> {
        let mappa = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or("nem található a munkafa gyökere")?
            .join(".tmp")
            .join(format!("picarust-{nev}-{}", std::process::id()));
        if mappa.exists() {
            std::fs::remove_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
        }
        std::fs::create_dir_all(&mappa).map_err(|hiba| hiba.to_string())?;
        Ok(Self(mappa))
    }
}

impl Drop for TesztMappa {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct Veletlen(u64);

impl Veletlen {
    fn kovetkezo(&mut self, hatar: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 33) as usize) % hatar.max(1)
    }
}

fn probakep(szel: u32, mag: u32) -> RgbImage {
    RgbImage::from_fn(szel, mag, |x, y| {
        let hullam = ((x * 7 + y * 13) % 97) as u8;
        Rgb([
            (x * 255 / szel.max(1)) as u8,
            (y * 255 / mag.max(1)) as u8 ^ hullam,
            128_u8.wrapping_add(hullam),
        ])
    })
}

fn valtozatok() -> Vec<&'static Valtozat> {
    (2..=5)
        .flat_map(ful_csempei)
        .flat_map(|csempe| std::iter::once(&csempe.alap).chain(csempe.shift.as_ref()))
        .collect()
}

/// Egy effekt a csempe és a panel valódi műveleteivel; az `allas` 0: alap, 1: minimum, 2: maximum, 3: vegyes.
fn effektet_rak(
    szerkeszto: &mut Szerkeszto,
    valtozat: &Valtozat,
    allas: usize,
) -> Result<(), String> {
    if !szerkeszto.effekt_piszkozat_kezdese(valtozat.kulcs, valtozat.bejegyzes) {
        szerkeszto.lancot_fuz(valtozat.bejegyzes, valtozat.kulcs);
        return Ok(());
    }
    for (index, param) in szerkeszto
        .effekt_piszkozat_parameterei()
        .into_iter()
        .enumerate()
    {
        let felso = allas == 2 || (allas == 3 && index % 2 == 0);
        match (allas, param.fajta) {
            (0, _) | (_, Fajta::Szin) => {}
            (_, Fajta::Jelolo) => {
                szerkeszto.effekt_piszkozat_jelolo(index, felso);
            }
            (_, Fajta::Csuszka | Fajta::Puck) => {
                let ertek = if felso { param.maximum } else { param.minimum };
                szerkeszto.effekt_piszkozat_csuszka(index, ertek);
            }
        }
    }
    if szerkeszto.effekt_piszkozat_alkalmazasa() {
        Ok(())
    } else {
        Err(format!(
            "{}: a panel Alkalmazás gombja nem rögzített",
            valtozat.kulcs
        ))
    }
}

/// A lánc utolsó lépése külön, szigorúan: a hiba és az összeomlás szövege.
fn utolso_lepes(elotte: &RgbImage, uj_resz: &str) -> Result<RgbImage, String> {
    match catch_unwind(AssertUnwindSafe(|| {
        pr_render::alkalmaz_szigoruan(uj_resz, elotte)
    })) {
        Ok(Ok(kep)) => Ok(kep),
        Ok(Err(hiba)) => Err(format!(
            "KIMARAD {uj_resz} {:?}: {hiba}",
            elotte.dimensions()
        )),
        Err(_) => Err(format!("OSSZEOMLIK {uj_resz} {:?}", elotte.dimensions())),
    }
}

fn uj_szerkeszto(kep: &Arc<RgbImage>) -> Szerkeszto {
    let mut szerkeszto = Szerkeszto::default();
    szerkeszto.betoltes_kezdese(1);
    szerkeszto.kep_betoltve(1, String::new(), Arc::clone(kep));
    szerkeszto
}

fn tarbol(tar: &Reszeredmenyek, kep: &Arc<RgbImage>, sz: &Szerkeszto) -> Result<Szamolt, String> {
    szamol_vegig(tar, kep, sz.lanc(), sz.crop(), 1.0)
        .ok_or_else(|| "a számolás megszakadt".to_owned())
}

/// A szerkesztő eszközeinek száma az [`eszkozt_rak`] sorrendjében.
const ESZKOZOK: usize = 6;

/// A szerkesztő egy eszköze a panel valódi műveleteivel: kiegyenesítés, vágás, retusálás,
/// vörösszem, finomhangolás vagy derítőfény. A név, a lánc tagjának kezdete és az, hogy az eszköz
/// rögzített-e lépést.
fn eszkozt_rak(szerkeszto: &mut Szerkeszto, eszkoz: usize) -> (&'static str, &'static str, bool) {
    match eszkoz {
        0 => ("Kiegyenesítés", "tilt=", szerkeszto.tilt_veglegesitese(0.3)),
        1 => {
            let keret = VagasKeret {
                bal: 0.1,
                felso: 0.1,
                jobb: 0.9,
                also: 0.9,
            };
            let meret = szerkeszto.forras_meret();
            (
                "Vágás",
                "crop64=",
                szerkeszto.vagas_alkalmazasa(keret, meret),
            )
        }
        2 => {
            szerkeszto.retouch_megnyitasa();
            let _ = szerkeszto.retouch_kattintas(0.3, 0.3);
            let folt = szerkeszto.retouch_kattintas(0.6, 0.6).is_some();
            (
                "Retusálás",
                "retouch=",
                folt && szerkeszto.retouch_alkalmazasa(),
            )
        }
        3 => {
            szerkeszto.set_aktiv_eszkoz("redeye");
            let _ = szerkeszto.vorosszem_nyitas();
            let regio = szerkeszto
                .vorosszem_regio_hozzaadasa(0.4, 0.4, 0.15, 0.15)
                .is_some();
            let rogzitett = regio && szerkeszto.vorosszem_alkalmazasa();
            szerkeszto.set_aktiv_eszkoz("");
            ("Vörösszem", "redeye=", rogzitett)
        }
        4 => {
            let _ = szerkeszto.finom_elonezet_muvelettel("finom-fill", 0.3);
            let _ = szerkeszto.finom_elonezet_muvelettel("finom-shadows", 0.2);
            (
                "Finomhangolás",
                "finetune",
                szerkeszto.finom_veglegesitese(),
            )
        }
        _ => (
            "Derítőfény",
            "fill=",
            szerkeszto.deritofeny_veglegesitese(0.4),
        ),
    }
}

/// A hat eszköz egymás után. Mindegyik után a lánc képe a tárból készül: a lépés akkor került a
/// képre, ha a láncban ott van, és a számolás nem jelez kimaradt lépést.
fn eszkozoket_rak(
    szerkeszto: &mut Szerkeszto,
    tar: &Reszeredmenyek,
    kep: &Arc<RgbImage>,
    leletek: &mut Vec<String>,
) -> Result<usize, String> {
    let mut lepesek = 0;
    for eszkoz in 0..ESZKOZOK {
        let (nev, tag, sikerult) = eszkozt_rak(szerkeszto, eszkoz);
        lepesek += 1;
        if !sikerult {
            leletek.push(format!("{nev}: az eszköz nem rögzített lépést"));
            continue;
        }
        if !szerkeszto.lanc().contains(tag) {
            leletek.push(format!("{nev}: a láncban nincs `{tag}` lépés"));
        }
        if let Some(szoveg) = tarbol(tar, kep, szerkeszto)?.figyelmeztetes {
            leletek.push(format!("{nev}: {szoveg}"));
        }
    }
    Ok(lepesek)
}

/// A PicasaPy keretkorlátja: a kimenet legfeljebb a forrás 128-szorosa lehet. A csupa maximumra
/// húzott Keret a legkisebb képen ezt túllépi, ezért a PicasaPy ugyanazon a képen ugyanúgy
/// kihagyja, és a kihagyott lépések közt jelzi (mérve 2026-12-22: 37x23 és 37x27 képen
/// `kihagyott: ('Border',)`, 300x200-on a keret rákerül).
fn picasapy_is_kihagyja(uj_resz: &str, elotte: &RgbImage) -> bool {
    let (szel, mag) = elotte.dimensions();
    uj_resz.starts_with("Border=")
        && u64::from(szel + 400) * u64::from(mag + 400) > 128 * u64::from(szel) * u64::from(mag)
}

/// A mentett lánc újraolvasva teljes: az ini a láncot és a vágást adja vissza, a korábbi
/// forgatás megmarad, és az újranyitott szerkesztőben minden lépés visszavonható.
fn mentes_es_ujraolvasas(
    mappa: &TesztMappa,
    kep: &Arc<RgbImage>,
    szerkeszto: &Szerkeszto,
) -> Result<(), String> {
    let ini = mappa.0.join(".picasa.ini");
    let szoveg = |hiba: std::io::Error| hiba.to_string();
    std::fs::write(&ini, "[kep.png]\nrotate=rotate(1)\n").map_err(szoveg)?;
    filters_mentese(&ini, "kep.png", szerkeszto.lanc(), szerkeszto.crop()).map_err(szoveg)?;
    let lanc = filters_olvasasa(&ini, "kep.png").map_err(szoveg)?;
    let crop = crop_olvasasa(&ini, "kep.png").map_err(szoveg)?;
    assert_eq!(lanc, szerkeszto.lanc(), "az ini lánca teljes");
    assert_eq!(crop.as_deref(), szerkeszto.crop(), "az ini vágása egyezik");
    let tartalom = std::fs::read_to_string(&ini).map_err(szoveg)?;
    assert!(tartalom.contains("rotate=rotate(1)"), "a forgatás megmarad");
    let mut ujranyitott = Szerkeszto::default();
    ujranyitott.betoltes_kezdese(1);
    ujranyitott.kep_betoltve_vagassal(1, lanc, crop, None, Arc::clone(kep));
    let tagok = szerkeszto
        .lanc()
        .split(';')
        .filter(|tag| !tag.is_empty())
        .count();
    let mut visszavont = 0;
    while ujranyitott.visszavonas() {
        visszavont += 1;
    }
    assert_eq!(visszavont, tagok, "újranyitva minden lépés visszavonható");
    assert_eq!(ujranyitott.lanc(), "");
    Ok(())
}

#[test]
fn sok_szerkesztes_egy_kepen_minden_lepes_rakerul_658() -> Result<(), String> {
    let mut leletek: Vec<String> = Vec::new();
    let mut lepesek = 0_usize;
    let mut jelzett_kimaradas = 0_usize;
    let osszes = valtozatok();
    let mut veletlen = Veletlen(658);
    let mappa = TesztMappa::uj("658-terheles")?;
    for (szel, mag) in [(240, 160), (120, 180), (37, 23)] {
        let kep = Arc::new(probakep(szel, mag));
        for menet in 0..8 {
            let mut szerkeszto = uj_szerkeszto(&kep);
            let tar = Reszeredmenyek::uj(64 * MIB);
            lepesek += eszkozoket_rak(&mut szerkeszto, &tar, &kep, &mut leletek)?;
            let eszkozok_utan = tarbol(&tar, &kep, &szerkeszto)?;
            assert_eq!(
                *eszkozok_utan.kep,
                render_vagassal(&kep, szerkeszto.lanc(), szerkeszto.crop(), 1.0)?,
                "az eszközök képe a tárból és újraszámolva azonos ({szel}x{mag}, {menet}. menet)"
            );
            let mut mostani = (*eszkozok_utan.kep).clone();
            let mut sorrend: Vec<usize> = (0..osszes.len()).collect();
            if menet >= 4 {
                for hely in (1..sorrend.len()).rev() {
                    sorrend.swap(hely, veletlen.kovetkezo(hely + 1));
                }
            }
            for index in sorrend {
                let valtozat = osszes[index];
                let elotte = szerkeszto.lanc().to_owned();
                if let Err(hiba) = effektet_rak(&mut szerkeszto, valtozat, menet % 4) {
                    leletek.push(hiba);
                    continue;
                }
                lepesek += 1;
                let Some(uj_resz) = szerkeszto.lanc().strip_prefix(elotte.as_str()) else {
                    leletek.push(format!("{}: a korábbi lánc megváltozott", valtozat.kulcs));
                    continue;
                };
                match utolso_lepes(&mostani, uj_resz) {
                    Ok(uj) => mostani = uj,
                    Err(_) if picasapy_is_kihagyja(uj_resz, &mostani) => {
                        // a kimaradás nem néma: a felület megnevezi az effektet és az okot
                        let forras = Arc::new(mostani.clone());
                        let jelzes =
                            szamol_vegig(&Reszeredmenyek::uj(0), &forras, uj_resz, None, 1.0)
                                .and_then(|szamolt| szamolt.figyelmeztetes)
                                .unwrap_or_default();
                        let nev = crate::szerkeszto::muvelet_neve(valtozat.kulcs);
                        if jelzes.starts_with(&format!("nem került a képre: {nev} (")) {
                            jelzett_kimaradas += 1;
                        } else {
                            leletek.push(format!("NEMA KIMARADAS {uj_resz}: `{jelzes}`"));
                        }
                    }
                    Err(hiba) => leletek.push(hiba),
                }
                if mostani.width().max(mostani.height()) > NOVEKEDESI_HATAR {
                    mostani = (*kep).clone();
                }
            }
            mentes_es_ujraolvasas(&mappa, &kep, &szerkeszto)?;
        }
    }
    leletek.sort();
    leletek.dedup();
    if leletek.is_empty() {
        let sor = format!(
            "TERHELES-658 {lepesek} lépés mind a képre került; a PicasaPy-val egyezően kihagyott \
             és a felületen jelzett keret: {jelzett_kimaradas}\n"
        );
        let _ = std::io::stdout().write_all(sor.as_bytes());
        Ok(())
    } else {
        Err(format!(
            "{lepesek} lépésből {} eltérő hiba:\n{}",
            leletek.len(),
            leletek.join("\n")
        ))
    }
}

/// Hosszú lánc után egy újabb effekt számolása nem függ a lánc hosszától: mindig csak az új
/// lépés fut le. A próba a lefutott lépéseket számolja, nem a terhelt gép idejét.
#[test]
fn hosszu_lanc_teljes_ideje_merve_658() -> Result<(), String> {
    let kep = Arc::new(probakep(820, 545));
    let osszes = valtozatok();
    let tar = Reszeredmenyek::uj(256 * MIB);
    let mut szerkeszto = uj_szerkeszto(&kep);
    for (sorszam, valtozat) in osszes.iter().take(40).enumerate() {
        effektet_rak(&mut szerkeszto, valtozat, 0)?;
        let szamolt = tarbol(&tar, &kep, &szerkeszto)?;
        assert_eq!(
            szamolt.szamolt_lepesek,
            1,
            "a(z) {}. effekt ({}) után csak az új lépés fusson",
            sorszam + 1,
            valtozat.kulcs
        );
        assert_eq!(szamolt.figyelmeztetes, None, "{}", valtozat.kulcs);
    }
    assert_eq!(tar.szamolt_lepesek(), 40);

    // negyven lépés után egy egyszerű effekt: egyetlen lépés, mint az üres láncon
    szerkeszto.lancot_fuz("Invert=1;", "Invert");
    let negyvenegyedik = tarbol(&tar, &kep, &szerkeszto)?;
    assert_eq!(negyvenegyedik.szamolt_lepesek, 1);
    let rovid = szamol_vegig(&tar, &kep, "Invert=1;", None, 1.0).ok_or("megszakadt")?;
    assert_eq!(rovid.szamolt_lepesek, negyvenegyedik.szamolt_lepesek);
    assert_eq!(
        *negyvenegyedik.kep,
        render_vagassal(&kep, szerkeszto.lanc(), None, 1.0)?,
        "a tárból folytatott kép képpontra azonos a teljes újraszámolással"
    );

    // Visszavonás és Újra: a kért állapot már megvan, semmi nem fut le
    let eddig = tar.szamolt_lepesek();
    for _ in 0..5 {
        assert!(szerkeszto.visszavonas());
        assert_eq!(tarbol(&tar, &kep, &szerkeszto)?.szamolt_lepesek, 0);
    }
    for _ in 0..5 {
        assert!(szerkeszto.ujra());
        assert_eq!(tarbol(&tar, &kep, &szerkeszto)?.szamolt_lepesek, 0);
    }
    assert_eq!(tar.szamolt_lepesek(), eddig);
    Ok(())
}

fn elteres(resz: &RgbImage, teljes: &RgbImage) -> Option<String> {
    if resz == teljes {
        return None;
    }
    if resz.dimensions() != teljes.dimensions() {
        return Some(format!(
            "méret {:?}, újraszámolva {:?}",
            resz.dimensions(),
            teljes.dimensions()
        ));
    }
    let eltero = resz
        .pixels()
        .zip(teljes.pixels())
        .filter(|(egyik, masik)| egyik != masik)
        .count();
    Some(format!("{eltero} képpont eltér"))
}

#[test]
fn a_reszeredmenyes_es_a_teljes_ujraszamolas_keppontra_azonos_658() -> Result<(), String> {
    let kep = Arc::new(probakep(96, 64));
    let osszes = valtozatok();
    let mut leletek = Vec::new();
    let crop = format!("rect64({VAGAS})");

    // minden effekt állapotfüggő előzmény után (alfa, szemcseszámláló, döntés), állapotfüggő
    // folytatással és a döntés utáni vágással
    let elotte = "blur=1,0.500000;grain=1;tilt=1,0.300000,0.000000;";
    let utana = format!("grain=1;PicnikGrain=1,10.000000,0;crop64=1,{VAGAS};");
    for valtozat in &osszes {
        let tar = Reszeredmenyek::uj(64 * MIB);
        let effekttel = format!("{elotte}{}", valtozat.bejegyzes);
        let vegig = format!("{effekttel}{utana}");
        for (lanc, crop) in [
            (elotte, None),
            (effekttel.as_str(), None),
            (vegig.as_str(), Some(crop.as_str())),
        ] {
            let resz = szamol_vegig(&tar, &kep, lanc, crop, 1.0).ok_or("megszakadt")?;
            let teljes = render_vagassal(&kep, lanc, crop, 1.0)?;
            if let Some(hiba) = elteres(&resz.kep, &teljes) {
                leletek.push(format!("{}: {hiba} ({lanc})", valtozat.kulcs));
            }
        }
    }

    // húsz véletlen lánc: effektek és eszközlépések vegyesen, visszalépéssel és új folytatással
    let eszkozok = [
        "tilt=1,0.250000,0.000000;".to_owned(),
        format!("crop64=1,{VAGAS};"),
        "retouch=2,80008000400080002000;".to_owned(),
        "fill=1,0.400000;".to_owned(),
        "finetune2=1,0.200000,0.100000,0.100000,00000000,0.000000;".to_owned(),
    ];
    let mut veletlen = Veletlen(20);
    for sorszam in 0..20 {
        let tar = Reszeredmenyek::uj(64 * MIB);
        let tagok: Vec<&str> = (0..14)
            .map(|_| {
                let melyik = veletlen.kovetkezo(osszes.len() + eszkozok.len());
                osszes
                    .get(melyik)
                    .map_or_else(|| eszkozok[melyik - osszes.len()].as_str(), |v| v.bejegyzes)
            })
            .collect();
        // a lánc lépésenként nő 12 tagig, visszalép 8-ra, majd más folytatást kap
        let hosszak = (1..=12).chain([8]).map(|hossz| tagok[..hossz].concat());
        let elagazas = [tagok[..8].concat(), tagok[12..].concat()].concat();
        for (lepes, lanc) in hosszak.chain([elagazas]).enumerate() {
            let crop = lanc.contains("crop64=").then_some(crop.as_str());
            let resz = szamol_vegig(&tar, &kep, &lanc, crop, 1.0).ok_or("megszakadt")?;
            if !matches!(lepes, 5 | 11 | 12 | 13) {
                continue;
            }
            let teljes = render_vagassal(&kep, &lanc, crop, 1.0)?;
            if let Some(hiba) = elteres(&resz.kep, &teljes) {
                leletek.push(format!("{sorszam}. véletlen lánc: {hiba} ({lanc})"));
            }
        }
    }
    assert!(leletek.is_empty(), "{}", leletek.join("\n"));
    Ok(())
}

/// Ennyi képpont térhet el a PicasaPy kimenetétől a három hosszú láncon. A mérés mindhárom
/// láncon 0 eltérő képpont (2026-12-22 és 2026-12-23, a Colab-sor Linux gépén), az effektek
/// pedig egyenként is pontos egyezéssel vannak a PicasaPy tábláihoz kötve a `pr-render`
/// elvárásaiban, a CI Linux és Windows gépén is. Pontos lépések lánca pontos, kerekítési
/// tartalékra nincs ok: egyetlen eltérő képpont is hiba.
const PICASAPY_TURES_KEPPONT: usize = 0;

/// Csatornánkénti legnagyobb eltérés képpontonként; a két kép mérete azonos.
fn keppont_kulonbsegek(sajat: &RgbImage, masik: &RgbImage) -> Vec<u8> {
    sajat
        .pixels()
        .zip(masik.pixels())
        .map(|(egyik, masik)| {
            (0..3)
                .map(|c| egyik.0[c].abs_diff(masik.0[c]))
                .max()
                .unwrap_or(0)
        })
        .collect()
}

/// A PicasaPy ugyanazon három hosszú láncának kimenetéhez mért eltérés, képpontra. A láncok a
/// katalógus csempebejegyzései három csoportban (együtt minden effekt); a referenciát a
/// `crates/pr-app/tests/hosszu_lanc_picasapy.py` állítja elő. A próba a mért eltérést kiírja, és
/// a [`PICASAPY_TURES_KEPPONT`] fölötti eltérésre elbukik. Rontás-kontroll: az első lépése nélkül
/// számolt lánc képének el kell térnie a referenciától, különben az egyezés semmit nem bizonyít.
#[test]
fn a_harom_hosszu_lanc_elterese_a_picasapytol_658() -> Result<(), String> {
    let szoveg = |hiba: image::ImageError| hiba.to_string();
    let keszlet = "picasapy-hosszu-lanc";
    let forras = image::open(picasapy_referencia_fajl(&format!("{keszlet}/forras.png"))?)
        .map_err(szoveg)?
        .into_rgb8();
    assert_eq!(
        forras,
        probakep(300, 200),
        "a referencia forrásképe a próba mintája"
    );
    let forras = Arc::new(forras);
    let lancok =
        std::fs::read_to_string(picasapy_referencia_fajl(&format!("{keszlet}/lancok.txt"))?)
            .map_err(|hiba| hiba.to_string())?;
    let bejegyzesek: Vec<&str> = valtozatok().iter().map(|v| v.bejegyzes).collect();
    let katalogus: Vec<String> = bejegyzesek
        .chunks(bejegyzesek.len().div_ceil(3))
        .map(<[&str]>::concat)
        .collect();
    let sorok: Vec<&str> = lancok.lines().collect();
    assert_eq!(sorok.len(), 3, "három hosszú lánc referenciája kell");
    let tar = Reszeredmenyek::uj(64 * MIB);
    let mut jelentes = String::new();
    let mut hibak = Vec::new();
    for (sor, mostani) in sorok.iter().zip(&katalogus) {
        let (nev, lanc) = sor.split_once('|').ok_or("hibás lancok.txt sor")?;
        assert_eq!(
            lanc, mostani,
            "{nev}: a katalógus változott, a referencia elavult"
        );
        let picasapy = image::open(picasapy_referencia_fajl(&format!("{keszlet}/{nev}.png"))?)
            .map_err(szoveg)?
            .into_rgb8();
        let szamolt = szamol_vegig(&tar, &forras, lanc, None, 1.0).ok_or("megszakadt")?;
        assert_eq!(
            szamolt.figyelmeztetes, None,
            "{nev}: minden lépés a képre kerül"
        );
        let lepes = lanc.split(';').filter(|tag| !tag.is_empty()).count();
        if szamolt.kep.dimensions() != picasapy.dimensions() {
            hibak.push(format!(
                "{nev}: méret {:?}, PicasaPy {:?}",
                szamolt.kep.dimensions(),
                picasapy.dimensions()
            ));
            continue;
        }
        let szinek: std::collections::HashSet<[u8; 3]> =
            picasapy.pixels().map(|keppont| keppont.0).collect();
        if szinek.len() < 256 {
            hibak.push(format!(
                "{nev}: a referencia csak {} színű, az egyezés nem mond semmit",
                szinek.len()
            ));
        }
        let kulonbsegek = keppont_kulonbsegek(&szamolt.kep, &picasapy);
        let osszes = kulonbsegek.len().max(1);
        let eltero = kulonbsegek.iter().filter(|&&k| k > 0).count();
        let nyolc_folott = kulonbsegek.iter().filter(|&&k| k > 8).count();
        let legnagyobb = kulonbsegek.iter().copied().max().unwrap_or(0);
        let atlag = kulonbsegek.iter().map(|&k| f64::from(k)).sum::<f64>() / osszes as f64;
        jelentes.push_str(&format!(
            "PICASAPY-ELTERES {nev}: {lepes} lépés, {}x{}, eltérő képpont {eltero}/{osszes}, \
             8 fölött {nyolc_folott}, legnagyobb {legnagyobb}, átlag {atlag:.3}\n",
            picasapy.width(),
            picasapy.height()
        ));
        if eltero > PICASAPY_TURES_KEPPONT {
            hibak.push(format!(
                "{nev}: {eltero} képpont eltér a PicasaPy-tól, a tűrés {PICASAPY_TURES_KEPPONT}"
            ));
        }
        // rontás-kontroll: egy kihagyott lépést a mérésnek észre kell vennie
        let elso_nelkul = lanc.split_once(';').map_or("", |(_, tobbi)| tobbi);
        let rontott = szamol_vegig(&tar, &forras, elso_nelkul, None, 1.0).ok_or("megszakadt")?;
        let rontott_eltero = if rontott.kep.dimensions() == picasapy.dimensions() {
            keppont_kulonbsegek(&rontott.kep, &picasapy)
                .iter()
                .filter(|&&k| k > 0)
                .count()
        } else {
            osszes
        };
        jelentes.push_str(&format!(
            "PICASAPY-ELTERES-RONTAS {nev}: az első lépés nélkül {rontott_eltero}/{osszes} \
             képpont tér el\n"
        ));
        let eszrevette = rontott_eltero > PICASAPY_TURES_KEPPONT;
        if !eszrevette {
            hibak.push(format!(
                "{nev}: a kihagyott első lépést a mérés nem vette észre"
            ));
        }
    }
    let _ = std::io::stdout().write_all(jelentes.as_bytes());
    assert!(hibak.is_empty(), "{}\n{jelentes}", hibak.join("\n"));
    Ok(())
}

/// A lánc tagjainak száma.
fn tagok_szama(lanc: &str) -> usize {
    lanc.split(';').filter(|tag| !tag.is_empty()).count()
}

/// A teljes lánc egyben (#658): a katalógus minden effektje a csempe és a panel valódi
/// műveleteivel, közéjük keverve a szerkesztő eszközei (minden hatodik effekt után a soron
/// következő, így mindegyik sorra kerül), jóval harminc lépés fölött, visszaállítás nélkül, a
/// keretektől és a vágásoktól változó méretű képen. A tárral számolt kép négy úton is azonos a tár
/// nélküli teljes újraszámolással: szerkesztés közben lépésenként folytatva, üres tárból egyben,
/// szűk, folyamatosan kiszorító tárból, és a mentett lánc újranyitása után, a megnyitás valódi
/// útján (`nagy_kep`: ini-olvasás, dekódolás, számolás a közös tárból).
#[test]
fn a_teljes_hosszu_lanc_egyben_a_tarbol_es_ujraszamolva_keppontra_azonos_658() -> Result<(), String>
{
    let kep = Arc::new(probakep(240, 160));
    let osszes = valtozatok();
    let mappa = TesztMappa::uj("658-teljes-lanc")?;
    let mut szerkeszto = uj_szerkeszto(&kep);
    let tar = Reszeredmenyek::uj(256 * MIB);
    let mut eszkoz_lepesek = [0_usize; ESZKOZOK];
    let mut hibak = Vec::new();
    for (sorszam, valtozat) in osszes.iter().enumerate() {
        effektet_rak(&mut szerkeszto, valtozat, 0)?;
        if sorszam % ESZKOZOK == ESZKOZOK - 1 {
            let eszkoz = (sorszam / ESZKOZOK) % ESZKOZOK;
            let elotte = szerkeszto.lanc().to_owned();
            let (nev, tag, sikerult) = eszkozt_rak(&mut szerkeszto, eszkoz);
            if sikerult && szerkeszto.lanc() != elotte && szerkeszto.lanc().contains(tag) {
                eszkoz_lepesek[eszkoz] += 1;
            } else if eszkoz_lepesek[eszkoz] == 0 {
                hibak.push(format!(
                    "{nev}: az effektek közé kevert eszköz nem rögzített lépést"
                ));
            }
        }
        // ahogy szerkesztés közben: minden művelet után a tárból folytatott kép készül
        if let Some(szoveg) = tarbol(&tar, &kep, &szerkeszto)?.figyelmeztetes {
            hibak.push(format!("{} után: {szoveg}", valtozat.kulcs));
        }
    }
    let lanc = szerkeszto.lanc().to_owned();
    let crop = szerkeszto.crop().map(str::to_owned);
    let lepesek = tagok_szama(&lanc);
    assert!(lepesek >= 30, "a lánc csak {lepesek} lépés");
    assert!(
        eszkoz_lepesek.iter().all(|&darab| darab >= 1),
        "minden eszköz szerepeljen az effektek között: {eszkoz_lepesek:?}"
    );

    // a mérce: a teljes lánc egyben, tár nélkül
    let teljes = render_vagassal(&kep, &lanc, crop.as_deref(), 1.0)?;
    let lepesenkent = tarbol(&tar, &kep, &szerkeszto)?;
    if let Some(hiba) = elteres(&lepesenkent.kep, &teljes) {
        hibak.push(format!("lépésenként folytatva: {hiba}"));
    }
    let egyben = szamol_vegig(
        &Reszeredmenyek::uj(256 * MIB),
        &kep,
        &lanc,
        crop.as_deref(),
        1.0,
    )
    .ok_or("megszakadt")?;
    assert!(
        egyben.szamolt_lepesek >= 30,
        "az üres tárból egyben csak {} lépés futott",
        egyben.szamolt_lepesek
    );
    if let Some(hiba) = elteres(&egyben.kep, &teljes) {
        hibak.push(format!("üres tárból egyben: {hiba}"));
    }
    // szűk tár: néhány állapot fér bele, a többit a lánc növekedése közben kiszorítja
    let szuk = Reszeredmenyek::uj(2 * MIB);
    let tagok: Vec<&str> = lanc.split_inclusive(';').collect();
    for hossz in (5..tagok.len()).step_by(5).chain([tagok.len()]) {
        let elotag = tagok[..hossz].concat();
        let elotag_crop = crop.as_deref().filter(|_| elotag.contains("crop64="));
        let szamolt = szamol_vegig(&szuk, &kep, &elotag, elotag_crop, 1.0).ok_or("megszakadt")?;
        if hossz == tagok.len() {
            if let Some(hiba) = elteres(&szamolt.kep, &teljes) {
                hibak.push(format!("szűk, kiszorító tárból: {hiba}"));
            }
        }
    }

    // mentés, majd újranyitás a megnyitás valódi útján
    let foto = mappa.0.join("kep.png");
    kep.save(&foto).map_err(|hiba| hiba.to_string())?;
    let ini = mappa.0.join(".picasa.ini");
    filters_mentese(&ini, "kep.png", &lanc, crop.as_deref()).map_err(|hiba| hiba.to_string())?;
    let (ki, be) = std::sync::mpsc::channel();
    let meret = std::fs::metadata(&foto).map_or(0, |adat| adat.len());
    crate::munkasok::nagy_kep(
        1,
        1,
        crate::munkasok::Foto {
            ut: foto,
            meret,
            mtime_ns: 1,
        },
        None,
        ki,
    );
    // a felirat betöltése megelőzi a képet
    let szoveg = be
        .recv_timeout(std::time::Duration::from_secs(120))
        .map_err(|hiba| format!("a felirat nem érkezett meg: {hiba}"))?;
    assert!(matches!(
        szoveg,
        crate::munkasok::Eredmeny::SzovegBetoltes { .. }
    ));
    let megnyitas = be
        .recv_timeout(std::time::Duration::from_secs(120))
        .map_err(|hiba| format!("a megnyitás nem adott eredményt: {hiba}"))?;
    let crate::munkasok::Eredmeny::Nagy {
        kep: megnyitott,
        lanc: nyitott_lanc,
        crop: nyitott_crop,
        filters_hiba,
        figyelmeztetes,
        eredeti,
        ..
    } = megnyitas
    else {
        return Err("nem a megnyitott kép eredménye érkezett".to_owned());
    };
    assert_eq!(nyitott_lanc, lanc, "az újraolvasott lánc teljes");
    assert_eq!(nyitott_crop, crop, "az újraolvasott vágás egyezik");
    assert_eq!(filters_hiba, None);
    assert_eq!(
        figyelmeztetes, None,
        "újranyitva is minden lépés a képre kerül"
    );
    let megnyitott = megnyitott.ok_or("a megnyitott képnek nincs képe")?;
    let megnyitott = RgbImage::from_raw(megnyitott.szel, megnyitott.mag, megnyitott.rgb)
        .ok_or("hibás képpuffer")?;
    if let Some(hiba) = elteres(&megnyitott, &teljes) {
        hibak.push(format!("mentés és újranyitás után: {hiba}"));
    }
    // az újranyitott szerkesztő ugyanebből a láncból folytat: a képe is ugyanaz
    let eredeti = eredeti.ok_or("a megnyitott képnek nincs forrása")?;
    let mut ujranyitott = Szerkeszto::default();
    ujranyitott.betoltes_kezdese(1);
    ujranyitott.kep_betoltve_vagassal(1, nyitott_lanc, nyitott_crop, None, eredeti.clone());
    let ujra = szamol_vegig(
        &Reszeredmenyek::uj(256 * MIB),
        &eredeti.kep,
        ujranyitott.lanc(),
        ujranyitott.crop(),
        eredeti.arany,
    )
    .ok_or("megszakadt")?;
    if let Some(hiba) = elteres(&ujra.kep, &teljes) {
        hibak.push(format!("az újranyitott szerkesztő képe: {hiba}"));
    }

    let sor = format!(
        "TELJES-LANC-658 {lepesek} lépés egyben, {}x{} képpont, eszközlépések az effektek \
         között: {eszkoz_lepesek:?}; lépésenként, egyben, szűk tárból és újranyitva is \
         képpontra azonos a tár nélküli újraszámolással\n",
        teljes.width(),
        teljes.height()
    );
    let _ = std::io::stdout().write_all(sor.as_bytes());
    assert!(hibak.is_empty(), "{}", hibak.join("\n"));
    Ok(())
}
