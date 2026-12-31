//! A részeredmény-tár próbái (#658): a tárból folytatott számolás képpontra azonos a teljes
//! újraszámolással, és csak az új lépések futnak le.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Barrier};

use image::{Rgb, RgbImage};

use super::{Reszeredmenyek, HORGONY};
use crate::vagas::{
    alkalmaz_vagassal, tenyleges_lepesek, Kimaradt, TESZT_KIS_KEPEN, TESZT_OSSZEOMLAS,
};

const BOVEN: usize = 64 * 1024 * 1024;
const VAGAS: &str = "rect64(20002000e000e000)";

fn mintakep() -> Arc<RgbImage> {
    Arc::new(RgbImage::from_fn(48, 36, |x, y| {
        Rgb([
            ((67 * x + 29 * y + 11) % 256) as u8,
            ((17 * x + 83 * y + 37) % 256) as u8,
            ((113 * x + 41 * y + 73) % 256) as u8,
        ])
    }))
}

/// Az állapotfüggő lépések mind szerepelnek: szemcseszámláló, alfa, döntés és vágás, keret,
/// retus a leképezés után.
const TAGOK: [&str; 14] = [
    "blur=1,0.500000;",
    "grain=1;",
    "tilt=1,0.400000,0.000000;",
    "tilt=1,-0.200000,0.000000;",
    "crop64=1,20002000e000e000;",
    "grain2=1;",
    "PicnikGrain=1,10.000000,1.000000;",
    "Border=1,4.000000,2.000000,0.000000,00ff0000,0000ff00,0.000000;",
    "retouch=1,40004000600060000800;",
    "Polaroid=1,10.000000,00ffffff;",
    "grain=1;",
    "MuseumMatte=1,3.000000,2.000000,001a0e03,00f0eae4;",
    "Invert=1;",
    "DropShadow=1,4.000000,90.000000,3.000000,00000000,00ffffff,0.500000;",
];

fn lanc(tagok: usize) -> String {
    TAGOK.iter().take(tagok).copied().collect()
}

fn teljes(kep: &RgbImage, lanc: &str, crop: Option<&str>, arany: f64) -> RgbImage {
    alkalmaz_vagassal(&tenyleges_lepesek(lanc, crop), kep, arany)
}

fn tarbol(
    tar: &Reszeredmenyek,
    kep: &Arc<RgbImage>,
    lanc: &str,
    crop: Option<&str>,
    arany: f64,
) -> Result<super::Kimenet, String> {
    tar.alkalmaz(kep, &tenyleges_lepesek(lanc, crop), arany, &|| false)
        .ok_or_else(|| "a számolás megszakadt".to_owned())
}

#[test]
fn a_folytatas_csak_az_uj_lepest_futtatja_es_keppontra_azonos_658() -> Result<(), String> {
    let kep = mintakep();
    for (crop, arany) in [(None, 1.0), (Some(VAGAS), 1.0), (Some(VAGAS), 0.5)] {
        let tar = Reszeredmenyek::uj(BOVEN);
        let mut hatalyos_elotte = 0;
        for tagok in 1..=TAGOK.len() {
            let lanc = lanc(tagok);
            let hatalyos = super::hatalyos_lepesek(&tenyleges_lepesek(&lanc, crop)).len();
            let kimenet = tarbol(&tar, &kep, &lanc, crop, arany)?;
            assert_eq!(
                *kimenet.kep,
                teljes(&kep, &lanc, crop, arany),
                "{tagok} tag, vágás {crop:?}, arány {arany}"
            );
            assert_eq!(
                kimenet.szamolt_lepesek,
                hatalyos - hatalyos_elotte,
                "{tagok} tag: csak az új lépés fusson"
            );
            hatalyos_elotte = hatalyos;
        }
        assert_eq!(tar.szamolt_lepesek(), hatalyos_elotte);
    }
    Ok(())
}

#[test]
fn visszavonasnal_es_ujranal_semmi_nem_fut_ujra_658() -> Result<(), String> {
    let kep = mintakep();
    let tar = Reszeredmenyek::uj(BOVEN);
    for tagok in 1..=TAGOK.len() {
        tarbol(&tar, &kep, &lanc(tagok), None, 1.0)?;
    }
    let eddig = tar.szamolt_lepesek();
    // visszavonások egészen az üres láncig, majd újra előre
    for tagok in (0..TAGOK.len()).rev().chain(1..=TAGOK.len()) {
        let lanc = lanc(tagok);
        let kimenet = tarbol(&tar, &kep, &lanc, None, 1.0)?;
        assert_eq!(kimenet.szamolt_lepesek, 0, "{tagok} tag");
        assert_eq!(*kimenet.kep, teljes(&kep, &lanc, None, 1.0), "{tagok} tag");
    }
    assert_eq!(tar.szamolt_lepesek(), eddig);
    Ok(())
}

#[test]
fn mas_forras_arany_vagy_vagas_nem_kap_idegen_reszeredmenyt_658() -> Result<(), String> {
    let kep = mintakep();
    let masik = Arc::new((*kep).clone());
    let tar = Reszeredmenyek::uj(BOVEN);
    let lanc = lanc(8);
    let hatalyos = |crop| super::hatalyos_lepesek(&tenyleges_lepesek(&lanc, crop)).len();
    assert_eq!(
        tarbol(&tar, &kep, &lanc, None, 1.0)?.szamolt_lepesek,
        hatalyos(None)
    );
    // ugyanaz a tartalom, de másik kép: a kulcs a forrás azonossága
    assert_eq!(
        tarbol(&tar, &masik, &lanc, None, 1.0)?.szamolt_lepesek,
        hatalyos(None)
    );
    let felezve = tarbol(&tar, &kep, &lanc, None, 0.5)?;
    assert_eq!(felezve.szamolt_lepesek, hatalyos(None));
    assert_eq!(*felezve.kep, teljes(&kep, &lanc, None, 0.5));
    // a vágás a negyedik lépés után lép be: addig közös az előtag, utána nem
    let vagva = tarbol(&tar, &kep, &lanc, Some(VAGAS), 1.0)?;
    assert_eq!(vagva.szamolt_lepesek, hatalyos(Some(VAGAS)) - 4);
    assert_eq!(*vagva.kep, teljes(&kep, &lanc, Some(VAGAS), 1.0));
    Ok(())
}

#[test]
fn a_megszakitas_a_megkezdett_lepes_utan_megall_es_a_resz_megmarad_658() -> Result<(), String> {
    let kep = mintakep();
    let tar = Reszeredmenyek::uj(BOVEN);
    let lanc = "Invert=1;bw=1;sepia=1;warm=1;";
    let megszakitva = tar.alkalmaz(&kep, &tenyleges_lepesek(lanc, None), 1.0, &|| true);
    assert!(
        megszakitva.is_none(),
        "a megszakított számolás nem ad képet"
    );
    assert_eq!(tar.szamolt_lepesek(), 1, "csak a megkezdett lépés fut le");
    let folytatva = tarbol(&tar, &kep, lanc, None, 1.0)?;
    assert_eq!(folytatva.szamolt_lepesek, 3, "a kész lépés a tárból jön");
    assert_eq!(*folytatva.kep, teljes(&kep, lanc, None, 1.0));
    // az egylépéses előnézet megszakítás mellett is elkészül
    let egy = tar.alkalmaz(&kep, &tenyleges_lepesek("gamma=1,1.5;", None), 1.0, &|| {
        true
    });
    assert!(egy.is_some());
    Ok(())
}

#[test]
fn a_tar_a_memoriakorlat_alatt_marad_es_a_kep_akkor_is_azonos_658() -> Result<(), String> {
    let kep = mintakep();
    let egy_kep = kep.as_raw().len();
    let korlat = 6 * egy_kep;
    let tar = Reszeredmenyek::uj(korlat);
    let tagok = ["Invert=1;", "bw=1;", "warm=1;", "sepia=1;", "gamma=1,1.2;"];
    let lanc = |hossz: usize| -> String { tagok.iter().cycle().take(hossz).copied().collect() };
    for hossz in 1..=30 {
        let lanc = lanc(hossz);
        let kimenet = tarbol(&tar, &kep, &lanc, None, 1.0)?;
        assert_eq!(kimenet.szamolt_lepesek, 1, "{hossz} lépés");
        assert_eq!(
            *kimenet.kep,
            teljes(&kep, &lanc, None, 1.0),
            "{hossz} lépés"
        );
        assert!(tar.foglalt() <= korlat, "{hossz} lépés: {}", tar.foglalt());
    }
    // a közelmúlt lépései megvannak, a régebbiekhez a horgonytól kell számolni
    assert_eq!(tarbol(&tar, &kep, &lanc(29), None, 1.0)?.szamolt_lepesek, 0);
    let regi = tarbol(&tar, &kep, &lanc(13), None, 1.0)?;
    assert!(
        regi.szamolt_lepesek > 0 && regi.szamolt_lepesek < HORGONY,
        "a 13. lépéshez {} lépés futott",
        regi.szamolt_lepesek
    );
    assert_eq!(*regi.kep, teljes(&kep, &lanc(13), None, 1.0));
    // egy képnél kisebb korláttal semmi nem tárolódik, a kép mégis jó
    let szuk = Reszeredmenyek::uj(egy_kep - 1);
    assert_eq!(
        *tarbol(&szuk, &kep, &lanc(5), None, 1.0)?.kep,
        teljes(&kep, &lanc(5), None, 1.0)
    );
    assert_eq!(szuk.foglalt(), 0);
    Ok(())
}

#[test]
fn a_kimarado_es_az_osszeomlo_lepes_nevvel_jelenik_meg_a_tobbi_rakerul_658() -> Result<(), String> {
    let kep = mintakep();
    let tar = Reszeredmenyek::uj(BOVEN);
    let lanc = format!("Boost=1,hibas;save=1;Invert=1;gamma=1,{TESZT_OSSZEOMLAS};");
    let kimenet = tarbol(&tar, &kep, &lanc, None, 1.0)?;
    assert_eq!(*kimenet.kep, teljes(&kep, "Invert=1;", None, 1.0));
    let nevek: Vec<&str> = kimenet.kimaradt.iter().map(|k| k.nev.as_str()).collect();
    assert_eq!(nevek, ["boost", "gamma"], "a save jelző szándékosan üres");
    assert!(kimenet.kimaradt[0].ok.contains("Hibás paraméter"));
    assert_eq!(kimenet.kimaradt[1].ok, "a számolás váratlanul leállt");
    // a tárból folytatva is megmarad, mi maradt ki korábban
    let folytatas = tarbol(&tar, &kep, &format!("{lanc}bw=1;"), None, 1.0)?;
    assert_eq!(folytatas.szamolt_lepesek, 1);
    assert_eq!(folytatas.kimaradt, kimenet.kimaradt);
    assert_eq!(*folytatas.kep, teljes(&kep, "Invert=1;bw=1;", None, 1.0));
    // a tár nélküli út ugyanígy túléli az összeomló lépést
    assert_eq!(
        teljes(&kep, &lanc, None, 1.0),
        teljes(&kep, "Invert=1;", None, 1.0)
    );
    assert_eq!(
        Kimaradt {
            nev: "gamma".to_owned(),
            ok: "a számolás váratlanul leállt".to_owned()
        },
        kimenet.kimaradt[1]
    );
    Ok(())
}

/// A hibás és az üres vágás, valamint a vágás utáni újradöntés kimaradó lépése sem néma: névvel
/// és okkal a kimaradt lépések közé kerül, a többi lépés pedig rákerül a képre (#658).
#[test]
fn a_hibas_es_az_ures_vagas_es_a_kimarado_dontes_nevvel_jelenik_meg_658() -> Result<(), String> {
    let kep = mintakep();
    let tar = Reszeredmenyek::uj(BOVEN);
    let kimaradt = |nev: &str, ok: &str| Kimaradt {
        nev: nev.to_owned(),
        ok: ok.to_owned(),
    };
    let ures_kulcs = Some("rect64(8000000080008000)");
    let dontes = "tilt=1,0.400000,0.000000;";

    // üres téglalap: a bal és a jobb széle ugyanaz
    let ures = "bw=1;crop64=1,8000000080008000;Invert=1;";
    let kimenet = tarbol(&tar, &kep, ures, ures_kulcs, 1.0)?;
    assert_eq!(*kimenet.kep, teljes(&kep, "bw=1;Invert=1;", None, 1.0));
    assert_eq!(
        kimenet.kimaradt,
        [kimaradt("crop64", "üres vágási téglalap")]
    );
    // a tárból folytatva is megmarad, hogy a vágás kimaradt
    let folytatas = tarbol(&tar, &kep, &format!("{ures}bw=1;"), ures_kulcs, 1.0)?;
    assert_eq!(folytatas.szamolt_lepesek, 1);
    assert_eq!(folytatas.kimaradt, kimenet.kimaradt);

    // hibás téglalap: sem a kulcs, sem a lánc saját értéke nem olvasható
    let kimenet = tarbol(&tar, &kep, "bw=1;crop64=1,zz;", Some("zz"), 1.0)?;
    assert_eq!(*kimenet.kep, teljes(&kep, "bw=1;", None, 1.0));
    assert_eq!(
        kimenet.kimaradt,
        [kimaradt("crop64", "hibás vágási téglalap")]
    );

    // döntés utáni üres vágás: a döntött kép marad
    let lanc = format!("{dontes}crop64=1,8000000080008000;");
    let kimenet = tarbol(&tar, &kep, &lanc, ures_kulcs, 1.0)?;
    assert_eq!(*kimenet.kep, teljes(&kep, dontes, None, 1.0));
    assert_eq!(
        kimenet.kimaradt,
        [kimaradt("crop64", "üres vágási téglalap")]
    );

    // a vágás utáni újradöntés lépése a kivágott, keskeny képen összeomlik: a vágás rákerül a
    // képre, a döntés névvel marad ki
    let lanc = format!("tilt=1,0.400000,{TESZT_KIS_KEPEN};crop64=1,40004000c000c000;");
    let kulcs = Some("rect64(40004000c000c000)");
    let kimenet = tarbol(&tar, &kep, &lanc, kulcs, 1.0)?;
    assert_eq!(kimenet.kep.dimensions(), (24, 18));
    assert_eq!(
        kimenet.kimaradt,
        [kimaradt("tilt", "a számolás váratlanul leállt")]
    );

    // ép vágásnál és ép újradöntésnél nincs kimaradt lépés
    let lanc = format!("{dontes}crop64=1,40004000c000c000;");
    assert!(tarbol(&tar, &kep, &lanc, kulcs, 1.0)?.kimaradt.is_empty());
    Ok(())
}

#[test]
fn ket_szal_ugyanazt_a_lepest_nem_szamolja_ketszer_658() -> Result<(), String> {
    let kep = mintakep();
    let tar = Reszeredmenyek::uj(BOVEN);
    let lanc = lanc(TAGOK.len());
    let lepesek = tenyleges_lepesek(&lanc, None);
    let hatalyos = super::hatalyos_lepesek(&lepesek).len();
    let sorompo = Barrier::new(4);
    let jo = AtomicUsize::new(0);
    let vart = teljes(&kep, &lanc, None, 1.0);
    std::thread::scope(|szalak| {
        for _ in 0..4 {
            szalak.spawn(|| {
                sorompo.wait();
                let kimenet = tar.alkalmaz(&kep, &lepesek, 1.0, &|| false);
                if kimenet.is_some_and(|kimenet| *kimenet.kep == vart) {
                    jo.fetch_add(1, Ordering::Relaxed);
                }
            });
        }
    });
    assert_eq!(
        jo.load(Ordering::Relaxed),
        4,
        "mind a négy szál jó képet kap"
    );
    assert_eq!(tar.szamolt_lepesek(), hatalyos, "minden lépés egyszer fut");
    Ok(())
}

#[test]
fn a_tar_ervenyteleniti_a_lecserelt_kepet_korulvagast_lancot_es_felbontast_7385_1115(
) -> Result<(), String> {
    let tar = Reszeredmenyek::uj(BOVEN);
    let kep1 = mintakep();
    let alap_lanc = lanc(8);
    let kimenet1 = tarbol(&tar, &kep1, &alap_lanc, None, 1.0)?;
    assert_eq!(*kimenet1.kep, teljes(&kep1, &alap_lanc, None, 1.0));

    // 1. Lecserélt kép tartalma teljes újraszámolást vált ki.
    let kep2 = Arc::new(RgbImage::from_fn(48, 36, |x, y| {
        Rgb([((x * 13 + 7) % 256) as u8, ((y * 19 + 5) % 256) as u8, 200])
    }));
    let kimenet2 = tarbol(&tar, &kep2, &alap_lanc, None, 1.0)?;
    assert_eq!(*kimenet2.kep, teljes(&kep2, &alap_lanc, None, 1.0));
    assert!(tar.szamolt_lepesek() > 0);

    // 2. Körülvágás változása és színkezelés-váltás (Invert előtag beszúrása).
    let vagva = tarbol(&tar, &kep2, &alap_lanc, Some(VAGAS), 1.0)?;
    assert_eq!(*vagva.kep, teljes(&kep2, &alap_lanc, Some(VAGAS), 1.0));
    let forditott_lanc = format!("Invert=1;{alap_lanc}");
    let szinvaltva = tarbol(&tar, &kep2, &forditott_lanc, Some(VAGAS), 1.0)?;
    assert_eq!(
        *szinvaltva.kep,
        teljes(&kep2, &forditott_lanc, Some(VAGAS), 1.0)
    );

    // 3. Gyors előnézeti arányváltás érvényteleníti a nagyobb léptékű részeredményt.
    let kisl = tarbol(&tar, &kep2, &forditott_lanc, Some(VAGAS), 0.5)?;
    assert_eq!(*kisl.kep, teljes(&kep2, &forditott_lanc, Some(VAGAS), 0.5));

    // 4. Megszakított (elavult) több lépéses render nem mérgezi a következő teljes számítást.
    let friss_lanc =
        "Invert=1;Border=1,4.000000,2.000000,0.000000,00ff0000,0000ff00,0.000000;retouch=1,40004000600060000800;";
    let megszakitva = tar.alkalmaz(&kep1, &tenyleges_lepesek(friss_lanc, None), 1.0, &|| true);
    assert!(megszakitva.is_none());
    let helyreallt = tarbol(&tar, &kep1, friss_lanc, None, 1.0)?;
    assert_eq!(*helyreallt.kep, teljes(&kep1, friss_lanc, None, 1.0));
    Ok(())
}
