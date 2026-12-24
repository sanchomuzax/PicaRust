//! A Mappakezelő figyelmeztetéseinek és megerősítéseinek szabálytesztjei (#335). A mért
//! táblákkal való összevetés a `mappakezelo_megerosites_meres_tesztek.rs` fájlban van.

use super::*;

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const FIGYELT: &str = "/kepek";
const KIZART: &str = "/kepek/titok";

fn lista(elemek: &[&str]) -> Vec<String> {
    elemek.iter().map(|elem| (*elem).to_owned()).collect()
}

fn nyitott() -> Munkamenet {
    Munkamenet::nyit(&lista(&[FIGYELT]), &[], &[])
}

#[test]
fn a_teljes_meghajto_figyelese_elobb_figyelmeztet() {
    for meghajto in ["/", "C:", "C:\\", "z:/"] {
        let kerdez = nyitott().valassz(meghajto, ScanAllapot::Mindig);
        let vart = Kerdes::TeljesMeghajto {
            utvonal: meghajto.to_owned(),
        };
        assert_eq!(kerdez.kerdes(), Some(&vart), "{meghajto}");
        // válaszig sem a lista, sem a függő módosítás nem változik, és az OK sem ment
        assert_eq!(kerdez.figyelt_lista(), lista(&[FIGYELT]).as_slice());
        assert!(kerdez.fuggo_allapotok().is_empty());
        assert_eq!(kerdez.ok(&[]), (kerdez.clone(), None));
    }
}

#[test]
fn a_teljes_meghajto_egyszeri_keresese_es_eltavolitasa_nem_kerdez() {
    for allapot in [ScanAllapot::Egyszer, ScanAllapot::Kizar] {
        assert_eq!(nyitott().valassz("C:\\", allapot).kerdes(), None);
    }
}

#[test]
fn a_nem_a_teljes_meghajtonal_az_elozo_valasztast_is_eltavolitasra_allitja() {
    let elotte = nyitott().valassz("C:\\", ScanAllapot::Egyszer);
    assert_eq!(elotte.kerdes(), None);
    let kerdez = elotte.valassz("C:\\", ScanAllapot::Mindig);
    let nem = kerdez.valaszol(Valasz::Nem, false);
    assert_eq!(nem.munkamenet.allapot("C:\\", None), ScanAllapot::Kizar);
    assert_eq!(nem.mentes, None);
    let igen = kerdez.valaszol(Valasz::Igen, false);
    assert_eq!(igen.munkamenet.allapot("C:\\", None), ScanAllapot::Mindig);
    assert_eq!(
        igen.munkamenet.figyelt_lista(),
        lista(&[FIGYELT, "C:\\"]).as_slice()
    );
    let elvetve = kerdez.valaszol(Valasz::Elvetes, true);
    assert_eq!(elvetve.munkamenet, elotte);
    assert_eq!(elvetve.elnemitando, None);
}

#[test]
fn a_figyelt_mappa_eltavolitasa_kerdez_a_tobbi_mappae_nem() {
    let kerdez = nyitott().valassz(FIGYELT, ScanAllapot::Kizar);
    assert_eq!(
        kerdez.kerdes().map(Kerdes::kulcs),
        Some(Kulcs::FigyeltEltavolitas)
    );
    assert_eq!(kerdez.kerdes().and_then(Kerdes::utvonal), Some(FIGYELT));
    assert_eq!(kerdez.valaszol(Valasz::Nem, false).munkamenet, nyitott());
    assert_eq!(
        kerdez.valaszol(Valasz::Elvetes, false).munkamenet,
        nyitott()
    );
    assert_eq!(kerdez.esc(), nyitott());
    let igen = kerdez.valaszol(Valasz::Igen, false).munkamenet;
    assert_eq!(igen.allapot(FIGYELT, None), ScanAllapot::Kizar);
    assert!(igen.figyelt_lista().is_empty());
    // almappa, ismeretlen mappa és a még el nem mentett felvétel eltávolítása nem kérdez
    for utvonal in ["/kepek/al", "/mas"] {
        let valasztott = nyitott().valassz(utvonal, ScanAllapot::Kizar);
        assert_eq!(valasztott.kerdes(), None, "{utvonal}");
    }
    let felvett = nyitott().valassz("/uj", ScanAllapot::Mindig);
    assert_eq!(felvett.valassz("/uj", ScanAllapot::Kizar).kerdes(), None);
}

#[test]
fn az_arcos_mappa_kizarasa_megerosites_nelkul_nem_mentodik() -> Result<(), String> {
    let arcos = lista(&["/kepek/al/2024"]);
    let kizarna = nyitott().arckapcsolo("/kepek/al", false, None);
    assert_eq!(kizarna.fuggo_kizarasok(), vec!["/kepek/al"]);
    let (kerdez, mentes) = kizarna.ok(&arcos);
    assert_eq!(mentes, None);
    assert!(kerdez.nyitva());
    assert_eq!(kerdez.kerdes(), Some(&Kerdes::ArcKizaras));
    // a kérdés alatt az újabb OK és a Mégse sem hat
    assert_eq!(kerdez.ok(&arcos), (kerdez.clone(), None));
    assert_eq!(kerdez.megse(), kerdez);
    for elutasito in [Valasz::Nem, Valasz::Elvetes] {
        let eredmeny = kerdez.valaszol(elutasito, true);
        assert_eq!(eredmeny.mentes, None, "{elutasito:?}");
        assert_eq!(eredmeny.elnemitando, None);
        assert_eq!(eredmeny.munkamenet, kizarna);
    }
    assert_eq!(kerdez.esc(), kizarna);
    let igen = kerdez.valaszol(Valasz::Igen, false);
    assert!(!igen.munkamenet.nyitva());
    let mentes = igen.mentes.ok_or("az Igen után nincs mentés")?;
    assert_eq!(
        mentes.hivasok(),
        [Vezerlohivas::Arcfelismeres("/kepek/al".to_owned(), false)]
    );
    let terv = mentes.terv(&lista(&[FIGYELT]));
    assert!(terv.faces_dirty());
    assert_eq!(terv.faces_excluded, lista(&["/kepek/al"]));
    Ok(())
}

#[test]
fn adat_nelkul_vagy_mar_kizart_mappanal_nincs_arckerdes() -> Result<(), String> {
    let kizarna = nyitott().arckapcsolo("/kepek/al", false, None);
    for arcos in [lista(&[]), lista(&["/kepek", "/kepek/alma", "/mas"])] {
        let (lezart, mentes) = kizarna.ok(&arcos);
        assert!(!lezart.nyitva(), "{arcos:?}");
        assert!(mentes.is_some(), "{arcos:?}");
    }
    // az eddig is kizárt mappa vissza- és újbóli kikapcsolása nem töröl semmit
    let kizart = Munkamenet::nyit(&lista(&[FIGYELT]), &lista(&[KIZART]), &[]);
    let vissza = kizart
        .arckapcsolo(KIZART, true, None)
        .arckapcsolo(KIZART, false, None);
    assert!(vissza.fuggo_kizarasok().is_empty());
    let (_, mentes) = vissza.ok(&lista(&[KIZART]));
    let mentes = mentes.ok_or("nincs mentés")?;
    assert!(!mentes.terv(&lista(&[FIGYELT])).faces_dirty());
    Ok(())
}

#[test]
/// Spec 5.4: a már kizárt almappa arcadata nem válik újonnan kizárttá a szülő módosításakor.
fn a_mar_kizart_gyermek_arcadata_nem_indit_uj_kerdest() {
    let munkamenet = Munkamenet::nyit(&lista(&[FIGYELT]), &lista(&["/kepek/al"]), &[])
        .arckapcsolo(FIGYELT, false, None);
    let (eredmeny, mentes) = munkamenet.ok(&lista(&["/kepek/al/arc"]));

    assert_eq!(eredmeny.kerdes(), None);
    assert!(!eredmeny.nyitva());
    assert!(mentes.is_some());
}

#[test]
fn a_ne_kerdezze_csak_igen_valasznal_nemit() -> Result<(), String> {
    let kerdez = nyitott().valassz(FIGYELT, ScanAllapot::Kizar);
    assert_eq!(kerdez.valaszol(Valasz::Nem, true).elnemitando, None);
    assert_eq!(kerdez.valaszol(Valasz::Igen, false).elnemitando, None);
    let igen = kerdez.valaszol(Valasz::Igen, true);
    assert_eq!(igen.elnemitando, Some(Kulcs::FigyeltEltavolitas));
    let ujra = igen.munkamenet.megse().ujranyit(&lista(&[FIGYELT]), &[]);
    assert_eq!(ujra.valassz(FIGYELT, ScanAllapot::Kizar).kerdes(), None);
    // a többi kérdés nem némult el vele
    assert!(ujra.valassz("/", ScanAllapot::Mindig).kerdes().is_some());
    let nema = Munkamenet::nyit(&lista(&[FIGYELT]), &[], &[Kulcs::ArcKizaras]);
    let (lezart, mentes) = nema
        .arckapcsolo(FIGYELT, false, None)
        .ok(&lista(&[FIGYELT]));
    assert_eq!(lezart.kerdes(), None);
    mentes.ok_or("az elnémított kérdés után nincs mentés")?;
    Ok(())
}

#[test]
fn a_megse_es_az_esc_elveti_a_fuggo_modositasokat() -> Result<(), String> {
    let modositott = nyitott()
        .valassz("/uj", ScanAllapot::Mindig)
        .arckapcsolo(FIGYELT, false, None);
    for lezart in [modositott.megse(), modositott.esc()] {
        assert!(!lezart.nyitva());
        assert!(lezart.fuggo_allapotok().is_empty());
        assert!(lezart.fuggo_arckapcsolok().is_empty());
        assert_eq!(lezart.figyelt_lista(), lista(&[FIGYELT]).as_slice());
        let (_, mentes) = lezart.ujranyit(&lista(&[FIGYELT]), &[]).ok(&[]);
        assert!(mentes.ok_or("nincs mentés")?.hivasok().is_empty());
    }
    Ok(())
}

#[test]
fn az_esc_elobb_a_sugoablakot_zarja_be() {
    let modositott = nyitott().valassz("/uj", ScanAllapot::Mindig);
    let sugo = modositott.sugo_megnyit();
    assert!(sugo.sugo_nyitva());
    assert_eq!(sugo.valassz("/mas", ScanAllapot::Mindig), sugo);
    assert_eq!(sugo.ok(&[]), (sugo.clone(), None));
    assert_eq!(sugo.megse(), sugo);
    assert_eq!(sugo.sugo_bezar(), modositott);
    let esc = sugo.esc();
    assert!(esc.nyitva());
    assert!(!esc.sugo_nyitva());
    assert_eq!(esc.fuggo_allapotok(), modositott.fuggo_allapotok());
    assert_eq!(esc, modositott);
    let masodik_esc = esc.esc();
    assert!(!masodik_esc.nyitva());
    assert!(masodik_esc.fuggo_allapotok().is_empty());
}

#[test]
fn az_elutasito_ablak_csak_nyitott_parbeszednel_latszik() {
    let elutasitas = Elutasitas::uj("/uj", ElutasitasOk::NemMappa);
    let latszik = nyitott().elutasitva(elutasitas.clone());
    assert_eq!(latszik.ertesites(), Some(&elutasitas));
    assert_eq!(latszik.valassz("/mas", ScanAllapot::Mindig), latszik);
    assert_eq!(latszik.megse(), latszik);
    assert_eq!(latszik.esc(), nyitott());
    assert_eq!(latszik.ertesites_ok(), nyitott());
    // zárt párbeszéd a futás közbeni jelzést eldobja
    let zart = nyitott().megse();
    assert_eq!(zart.elutasitva(elutasitas.clone()), zart);
    // a mentés közbeni jelzés a következő megnyitáskor látszik
    let kesobb = zart.mentesi_elutasitas(elutasitas.clone());
    assert_eq!(kesobb.ertesites(), None);
    assert_eq!(kesobb.esc(), kesobb);
    assert_eq!(kesobb.ertesites_ok(), kesobb);
    let ujra = kesobb.ujranyit(&lista(&[FIGYELT]), &[]);
    assert_eq!(ujra.ertesites(), Some(&elutasitas));
    assert_eq!(
        elutasitas.uzenet().magyar,
        "Ez a mappa nem nyitható meg:\n/uj"
    );
}

#[test]
/// A mért `elutasitas_kerdes` jelenetben a vezérlő jelzése nyitott kérdés fölé kerül.
fn az_elutasitas_a_nyitott_kerdes_felett_latszik_es_utana_folytatodik() {
    let kerdezes = nyitott().valassz("/", ScanAllapot::Mindig);
    let elutasitas = Elutasitas::uj("/uj", ElutasitasOk::NemMappa);
    let ablak = kerdezes.elutasitva(elutasitas.clone());

    assert_eq!(ablak.kerdes(), kerdezes.kerdes());
    assert_eq!(ablak.ertesites(), Some(&elutasitas));
    assert_eq!(ablak.valaszol(Valasz::Igen, false).munkamenet, ablak);

    let folytatott = ablak.ertesites_ok();
    assert_eq!(folytatott.kerdes(), kerdezes.kerdes());
    assert_eq!(folytatott.ertesites(), None);
    let valasz = folytatott.valaszol(Valasz::Igen, false);
    assert_eq!(valasz.munkamenet.allapot("/", None), ScanAllapot::Mindig);
}

#[test]
fn a_zart_parbeszed_semmit_nem_vegez() {
    let zart = Munkamenet::default();
    assert_eq!(zart.valassz("/", ScanAllapot::Mindig), zart);
    assert_eq!(zart.arckapcsolo("/", false, None), zart);
    assert_eq!(zart.ok(&[]), (zart.clone(), None));
    assert_eq!(zart.megse(), zart);
    assert_eq!(zart.esc(), zart);
    assert_eq!(zart.sugo_megnyit(), zart);
    assert_eq!(zart.valaszol(Valasz::Igen, true).munkamenet, zart);
}

#[test]
fn a_meghajto_gyokerenek_allapota_oroklodik() {
    for (gyoker, mappa, melyebb) in [("/", "/m", "/m/a"), ("C:\\", "C:\\m", "C:\\m\\a")] {
        let munkamenet = Munkamenet::nyit(&lista(&[gyoker]), &lista(&[gyoker]), &[]);
        assert_eq!(munkamenet.allapot(melyebb, None), ScanAllapot::Mindig);
        assert!(munkamenet.arc_kizart(mappa), "{mappa}");
        assert!(munkamenet.arc_kizart(melyebb), "{melyebb}");
        assert!(!munkamenet.arckapcsolo_elerheto(mappa, None), "{mappa}");
        assert!(munkamenet.arckapcsolo_elerheto(gyoker, None), "{gyoker}");
        assert_eq!(munkamenet.arckapcsolo(mappa, true, None), munkamenet);
    }
}

/// A szülő eltávolítása a kérdés Igen válaszával.
fn eltavolitva(munkamenet: &Munkamenet) -> Munkamenet {
    munkamenet
        .valassz(FIGYELT, ScanAllapot::Kizar)
        .valaszol(Valasz::Igen, false)
        .munkamenet
}

fn hivasai(munkamenet: &Munkamenet) -> Result<Vec<Vezerlohivas>, String> {
    let (_, mentes) = munkamenet.ok(&[]);
    Ok(mentes.ok_or("nincs mentés")?.hivasok().to_vec())
}

/// Spec 5.2/b (`0x007c4184`) és 4.4/b: az Eltávolítás csak a kiválasztott bejegyzést veszi le a
/// látható figyelt listáról, a listán maradt almappa figyelt marad.
#[test]
fn a_kulon_figyelt_almappa_a_szulo_eltavolitasa_utan_is_figyelt() -> Result<(), String> {
    let eltavolitott = eltavolitva(&Munkamenet::nyit(&lista(&[FIGYELT, "/kepek/al"]), &[], &[]));
    assert_eq!(
        eltavolitott.figyelt_lista(),
        lista(&["/kepek/al"]).as_slice()
    );
    for (mappa, vart) in [
        (FIGYELT, ScanAllapot::Kizar),
        ("/kepek/mas", ScanAllapot::Kizar),
        ("/kepek/al", ScanAllapot::Mindig),
        ("/kepek/al/mely", ScanAllapot::Mindig),
    ] {
        assert_eq!(eltavolitott.allapot(mappa, None), vart, "{mappa}");
    }
    assert!(eltavolitott.arckapcsolo_elerheto("/kepek/al", None));
    assert_eq!(
        hivasai(&eltavolitott)?,
        [
            Vezerlohivas::Eltavolit(FIGYELT.to_owned()),
            Vezerlohivas::Allapot(FIGYELT.to_owned(), ScanAllapot::Kizar),
        ]
    );
    // mentés utáni újranyitás: a szülő tárolt kizárása sem fedi el a figyelt almappát
    let tarolt = Some(Tarolt {
        gyoker: FIGYELT,
        allapot: ScanAllapot::Kizar,
    });
    let ujra = Munkamenet::nyit(&lista(&["/kepek/al"]), &[], &[]);
    assert_eq!(ujra.allapot("/kepek/al", tarolt), ScanAllapot::Mindig);
    assert_eq!(ujra.allapot("/kepek/mas", tarolt), ScanAllapot::Kizar);
    Ok(())
}

/// Spec 14.2 (`0x007c2f5b`): a „Keresés mindig” a listában még nem álló mappát felveszi, figyelt ős
/// alatt is; a szülő eltávolítása után a mappa figyelve marad.
#[test]
fn a_figyelt_os_alatti_mindig_a_szulo_eltavolitasa_utan_is_megmarad() -> Result<(), String> {
    let felvett = nyitott().valassz("/kepek/al", ScanAllapot::Mindig);
    assert_eq!(
        felvett.figyelt_lista(),
        lista(&[FIGYELT, "/kepek/al"]).as_slice()
    );
    assert_eq!(felvett.valassz("/kepek/al", ScanAllapot::Mindig), felvett);
    let eltavolitott = eltavolitva(&felvett);
    assert_eq!(
        eltavolitott.figyelt_lista(),
        lista(&["/kepek/al"]).as_slice()
    );
    assert_eq!(eltavolitott.allapot("/kepek/al", None), ScanAllapot::Mindig);
    assert_eq!(
        hivasai(&eltavolitott)?,
        [
            Vezerlohivas::Eltavolit(FIGYELT.to_owned()),
            Vezerlohivas::Figyel("/kepek/al".to_owned()),
            Vezerlohivas::Allapot("/kepek/al".to_owned(), ScanAllapot::Mindig),
            Vezerlohivas::Allapot(FIGYELT.to_owned(), ScanAllapot::Kizar),
        ]
    );
    Ok(())
}

/// Spec 4.3 és 5.4: a gyerek tárolt bejegyzése felülírja a szülő függő választását; az
/// örökölt `Egyszer` nem (#747), azonos mappán a függő választás az erősebb.
#[test]
fn a_melyebb_tarolt_bejegyzes_a_szulo_fuggo_valasztasat_felulirja() {
    let szulo = nyitott().valassz(FIGYELT, ScanAllapot::Mindig);
    for allapot in [ScanAllapot::Kizar, ScanAllapot::Egyszer] {
        let tarolt = Some(Tarolt {
            gyoker: "/kepek/ki",
            allapot,
        });
        assert_eq!(szulo.allapot("/kepek/ki", tarolt), allapot);
        // az örökölt „egyszer" alatt a figyelt szülő állapota látszik (#747)
        let almappa = if allapot == ScanAllapot::Egyszer {
            ScanAllapot::Mindig
        } else {
            allapot
        };
        assert_eq!(szulo.allapot("/kepek/ki/al", tarolt), almappa);
        // más ágon álló tárolt bejegyzés nem hat
        assert_eq!(szulo.allapot("/kepek/kint", tarolt), ScanAllapot::Mindig);
        let gyerek = szulo.valassz("/kepek/ki", ScanAllapot::Mindig);
        assert_eq!(gyerek.allapot("/kepek/ki/al", tarolt), ScanAllapot::Mindig);
        // a szülőn álló tárolt bejegyzés nem írja felül a gyerek függő választását
        let os = Some(Tarolt {
            gyoker: FIGYELT,
            allapot,
        });
        assert_eq!(gyerek.allapot("/kepek/ki/al", os), ScanAllapot::Mindig);
    }
}

/// A PicasaPy `folderManagerStateFor` szerint a tárolt „mindig” az almappákra is érvényes (#695).
#[test]
fn a_tarolt_mindig_allapot_oroklodik_almappara_695() {
    let tarolt = Some(Tarolt {
        gyoker: "/kepek",
        allapot: ScanAllapot::Mindig,
    });
    let munkamenet = Munkamenet::nyit(&[], &[], &[]);

    for ut in ["/kepek", "/kepek/al", "/kepek/al/mely"] {
        assert_eq!(munkamenet.allapot(ut, tarolt), ScanAllapot::Mindig, "{ut}");
    }
    assert_eq!(munkamenet.allapot("/kepek2", tarolt), ScanAllapot::Kizar);
}

#[test]
/// A már képtárba került „egyszer” mappa almappáinak is az egyszeri ikonja van (#695).
fn a_tarolt_egyszer_allapot_ikonja_latszik_almappan() {
    let tarolt = Some(Tarolt {
        gyoker: "/kepek",
        allapot: ScanAllapot::Egyszer,
    });
    let munkamenet = Munkamenet::nyit(&[], &[], &[]);

    assert_eq!(munkamenet.allapot("/kepek", tarolt), ScanAllapot::Egyszer);
    assert_eq!(
        munkamenet.allapot("/kepek/al", tarolt),
        ScanAllapot::Egyszer
    );
}

/// A PicasaPy futtatása (#747): figyelt `/a` és tárolt „egyszer" `/a/b` mellett az `/a/b`
/// „egyszer", az `/a/b/c` „mindig"; függő „Eltávolítás" `/a`-n az `/a/b/c` is „eltávolítás".
#[test]
fn a_figyelt_mappa_egyszeri_almappajanak_almappaja_figyelt_747() {
    let tarolt = Some(Tarolt {
        gyoker: "/a/b",
        allapot: ScanAllapot::Egyszer,
    });
    let figyelt = Munkamenet::nyit(&lista(&["/a"]), &[], &[]);
    assert_eq!(figyelt.allapot("/a/b", tarolt), ScanAllapot::Egyszer);
    assert_eq!(figyelt.allapot("/a/b/c", tarolt), ScanAllapot::Mindig);
    let eltavolitva = figyelt
        .valassz("/a", ScanAllapot::Kizar)
        .valaszol(Valasz::Igen, false)
        .munkamenet;
    assert_eq!(eltavolitva.allapot("/a/b/c", tarolt), ScanAllapot::Kizar);
    // függő „mindig" a szülőn ugyanígy erősebb, mint a tárolt „egyszer" almappa
    let ujra_figyelt = Munkamenet::nyit(&[], &[], &[]).valassz("/a", ScanAllapot::Mindig);
    assert_eq!(ujra_figyelt.allapot("/a/b/c", tarolt), ScanAllapot::Mindig);
    // közbeeső tárolt kizárás alatt az örökölt „egyszer" nem ad „mindig"-et (#747)
    let kizart = Some(Tarolt {
        gyoker: "/a/x",
        allapot: ScanAllapot::Kizar,
    });
    assert_eq!(figyelt.allapot("/a/x/y/z", kizart), ScanAllapot::Kizar);
    // figyelt szülő nélkül az almappa a #695 szerint „egyszer" marad
    assert_eq!(
        Munkamenet::nyit(&[], &[], &[]).allapot("/a/b/c", tarolt),
        ScanAllapot::Egyszer
    );
}

#[test]
/// A mért `PICASAPY_DONTESEK` és `PICASAPY_HATTEREK` üres útvonalas eseteit részletezi.
fn az_ures_utvonal_dontesei_eltero_kapukon_mennek_at() {
    for kerelem in [Kerelem::Figyeles, Kerelem::EgyszeriKereses] {
        assert_eq!(
            beadas_dontes(
                kerelem,
                "",
                MappaTeny {
                    mar_figyelt: true,
                    mappa: true,
                    ..MappaTeny::default()
                }
            ),
            Dontes::Elutasit(Elutasitas::uj("", ElutasitasOk::NemVeheto))
        );
        assert_eq!(
            hatter_dontes(kerelem, "", MappaTeny::default()),
            Dontes::Elutasit(Elutasitas::uj("", ElutasitasOk::NemMappa))
        );
    }
}

/// Spec 5.4 (`0x007c5ef0`): a legközelebbi, bejegyzéssel bíró ős dönt, ezért a külön kizárt almappa
/// a szülő visszakapcsolása után is kizárt marad.
#[test]
fn a_kulon_kizart_almappa_a_szulo_visszakapcsolasa_utan_is_kizart() -> Result<(), String> {
    const MELY: &str = "/kepek/titok/mely";
    let kizart = lista(&[KIZART, MELY]);
    let vissza = Munkamenet::nyit(&lista(&[FIGYELT]), &kizart, &[]).arckapcsolo(KIZART, true, None);
    for (mappa, vart) in [
        (KIZART, false),
        ("/kepek/titok/mas", false),
        (MELY, true),
        ("/kepek/titok/mely/a", true),
    ] {
        assert_eq!(vissza.arc_kizart(mappa), vart, "{mappa}");
    }
    assert!(vissza.arckapcsolo_elerheto(MELY, None));
    assert!(!vissza.arckapcsolo(MELY, true, None).arc_kizart(MELY));
    let (_, mentes) = vissza.ok(&[]);
    let mentes = mentes.ok_or("nincs mentés")?;
    assert_eq!(mentes.piszkozat().faces_removed, lista(&[KIZART]));
    assert_eq!(
        mentes.terv(&lista(&[FIGYELT])).faces_excluded,
        lista(&[MELY])
    );
    Ok(())
}

#[test]
fn a_mentes_a_236_piszkozatat_tolti_ki() -> Result<(), String> {
    let modositott = nyitott()
        .valassz(FIGYELT, ScanAllapot::Kizar)
        .valaszol(Valasz::Igen, false)
        .munkamenet
        .valassz("/uj", ScanAllapot::Egyszer);
    let (_, mentes) = modositott.ok(&[]);
    let mentes = mentes.ok_or("nincs mentés")?;
    assert_eq!(
        mentes.hivasok(),
        [
            Vezerlohivas::Eltavolit(FIGYELT.to_owned()),
            Vezerlohivas::Allapot(FIGYELT.to_owned(), ScanAllapot::Kizar),
            Vezerlohivas::Allapot("/uj".to_owned(), ScanAllapot::Egyszer),
            Vezerlohivas::EgyszerBeolvas("/uj".to_owned()),
        ]
    );
    assert_eq!(mentes.piszkozat().tombstones, lista(&[FIGYELT]));
    assert!(!mentes.terv(&[]).faces_dirty());
    Ok(())
}

#[test]
fn az_azonositok_oda_vissza_egyeznek() {
    for kulcs in Kulcs::MIND {
        assert_eq!(Kulcs::azonositobol(kulcs.azonosito()), Some(kulcs));
    }
    assert_eq!(Kulcs::azonositobol("ismeretlen"), None);
    for ok in [
        ElutasitasOk::MarFigyelt,
        ElutasitasOk::NemMappa,
        ElutasitasOk::NemVeheto,
    ] {
        assert_eq!(ElutasitasOk::azonositobol(ok.azonosito()), ok);
    }
}

/// Egy bejegyzés pillanatképe: útvonal, fájltartalom (mappánál nincs) és módosítási idő.
type Bejegyzes = (PathBuf, Option<Vec<u8>>, SystemTime);

fn pillanatkep(mappa: &Path) -> std::io::Result<Vec<Bejegyzes>> {
    let mut utvonalak = std::fs::read_dir(mappa)?
        .map(|bejegyzes| bejegyzes.map(|bejegyzes| bejegyzes.path()))
        .collect::<std::io::Result<Vec<_>>>()?;
    utvonalak.sort();
    let mut kep = vec![(mappa.to_path_buf(), None, mappa.metadata()?.modified()?)];
    for utvonal in utvonalak {
        if utvonal.is_dir() {
            kep.extend(pillanatkep(&utvonal)?);
        } else {
            let tartalom = std::fs::read(&utvonal)?;
            let ido = utvonal.metadata()?.modified()?;
            kep.push((utvonal, Some(tartalom), ido));
        }
    }
    Ok(kep)
}

/// Kérdéseket, ablakokat és gombokat bejáró munkamenet a `gyoker` alatti valódi mappákon; az OK
/// mentését adja vissza.
fn teljes_munkamenet(gyoker: &str) -> Option<Mentes> {
    let ut = |nev: &str| format!("{gyoker}/{nev}");
    let (kepek, al, titok, uj) = (ut("kepek"), ut("kepek/al"), ut("kepek/titok"), ut("uj"));
    let nyitva = Munkamenet::nyit(
        std::slice::from_ref(&kepek),
        std::slice::from_ref(&titok),
        &[],
    );
    let szerkesztett = nyitva
        .valassz("/", ScanAllapot::Mindig)
        .valaszol(Valasz::Elvetes, false)
        .munkamenet
        .valassz(&kepek, ScanAllapot::Kizar)
        .valaszol(Valasz::Igen, true)
        .munkamenet
        .valassz(&uj, ScanAllapot::Mindig)
        .valassz(&al, ScanAllapot::Egyszer)
        .valassz(&titok, ScanAllapot::Egyszer)
        .arckapcsolo(&titok, true, None)
        .arckapcsolo(&uj, false, None)
        .sugo_megnyit()
        .sugo_bezar()
        .elutasitva(Elutasitas::uj(&al, ElutasitasOk::NemMappa))
        .ertesites_ok();
    let _ = (szerkesztett.megse(), szerkesztett.esc());
    let (kerdez, _) = szerkesztett.ok(std::slice::from_ref(&uj));
    kerdez.valaszol(Valasz::Igen, true).mentes
}

/// A lemezmentesség viselkedésből: a munkamenet az OK mentési tervével együtt a valódi mappán
/// semmit nem hoz létre, nem töröl és nem ír át.
#[test]
fn a_teljes_munkamenet_a_valodi_mappan_semmit_nem_valtoztat() -> Result<(), String> {
    let hiba = |hiba: std::io::Error| hiba.to_string();
    let egyedi = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|hiba| hiba.to_string())?
        .as_nanos();
    let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../.tmp")
        .join(format!("pr_mappakezelo_megerosites_{egyedi}"));
    std::fs::create_dir_all(&gyoker).map_err(hiba)?;
    for mappa in ["kepek/al", "kepek/titok", "uj"] {
        std::fs::create_dir_all(gyoker.join(mappa)).map_err(hiba)?;
    }
    for fajl in [
        "kepek/a.jpg",
        "kepek/.picasa.ini",
        "watchedfolders.txt",
        "frexcludefolders.txt",
        "scanlist.txt",
    ] {
        std::fs::write(gyoker.join(fajl), fajl).map_err(hiba)?;
    }
    let elotte = pillanatkep(&gyoker).map_err(hiba)?;
    let szoveg = gyoker.to_str().ok_or("nem szöveges útvonal")?;
    let terv = teljes_munkamenet(szoveg).map(|mentes| mentes.terv(&[format!("{szoveg}/uj")]));
    let utana = pillanatkep(&gyoker).map_err(hiba)?;
    std::fs::remove_dir_all(&gyoker).map_err(hiba)?;
    // a munkamenet nem üres: van sírkő és arckizárás, amit a hívónak ki kellene írnia
    let terv = terv.ok_or("nincs mentés")?;
    assert!(!terv.tombstones.is_empty());
    assert!(terv.faces_dirty());
    assert_eq!(elotte.len(), 10);
    assert_eq!(utana, elotte);
    Ok(())
}

const FOFAJL: &str = "mappakezelo_megerosites.rs";

/// A modell forrásfájljai; új almodul ide is felkerül (a teszt ellenőrzi).
const MODELL_FORRASOK: [(&str, &str); 4] = [
    (
        "mappakezelo_megerosites.rs",
        include_str!("mappakezelo_megerosites.rs"),
    ),
    (
        "mappakezelo_megerosites_dontes.rs",
        include_str!("mappakezelo_megerosites_dontes.rs"),
    ),
    (
        "mappakezelo_megerosites_szovegek.rs",
        include_str!("mappakezelo_megerosites_szovegek.rs"),
    ),
    (
        "mappakezelo_megerosites_utak.rs",
        include_str!("mappakezelo_megerosites_utak.rs"),
    ),
];

/// Az egyetlen megengedett külső behozatal: a #236 mentési modelljének tiszta típusai.
const MENTESI_MODELL: &str =
    "use pr_scan::mappakezelo::{MappakezeloMentesiTerv, MappakezeloPiszkozat, ScanAllapot};";
/// A tiszta Windows-útvonal összevetést a közös, fájlrendszert nem elérő segéd végzi.
const WINDOWS_UTVONALAK: &str =
    "use crate::mappakezelo_utvonalak::{windows_alatt, windows_melyseg};";

#[test]
fn a_modell_nem_ir_lemezre_mert_nem_er_el_fajlkezelest() {
    let behozatalok: usize = MODELL_FORRASOK
        .iter()
        .map(|(_, forras)| forras.matches(MENTESI_MODELL).count())
        .sum();
    assert_eq!(behozatalok, 1);
    assert_eq!(
        MODELL_FORRASOK
            .iter()
            .map(|(_, forras)| forras.matches(WINDOWS_UTVONALAK).count())
            .sum::<usize>(),
        1
    );
    for (nev, forras) in MODELL_FORRASOK {
        let kod: String = forras
            .lines()
            .filter(|sor| !sor.trim_start().starts_with("//"))
            .filter(|sor| *sor != MENTESI_MODELL)
            .filter(|sor| *sor != WINDOWS_UTVONALAK)
            .collect::<Vec<_>>()
            .join("\n");
        // a főfájlból a `super::` a program gyökeréig érne; az almodul csak a szövegeket éri el vele
        let felfele = if nev == FOFAJL {
            kod.clone()
        } else {
            kod.replace("use super::szovegek::", "")
        };
        assert!(!felfele.contains("super::"), "{nev}: super::");
        assert_eq!(tiltott_forrasjel(&kod), None, "{nev}");
    }
}

#[test]
fn a_lemezmentesseg_vizsgalata_minden_almodult_lefed() {
    assert_eq!(
        kulso_almodulok("mod uj_modul;"),
        vec!["uj_modul.rs".to_owned()]
    );
    assert_eq!(
        kulso_almodulok("#[path = \"sajat.rs\"]\nmod modul;"),
        vec!["sajat.rs".to_owned()]
    );

    let almodulok: Vec<String> = MODELL_FORRASOK
        .iter()
        .flat_map(|(_, forras)| kulso_almodulok(forras))
        .filter(|nev| !nev.ends_with("tesztek.rs"))
        .collect();
    assert_eq!(almodulok.len(), MODELL_FORRASOK.len() - 1);
    for almodul in almodulok {
        assert!(MODELL_FORRASOK.iter().any(|(nev, _)| *nev == almodul));
    }

    for (forras, tiltott) in [
        ("use std :: fs;", "std::"),
        ("include_str!(\"minta\");", "include_str!"),
        ("include_bytes!(\"minta\");", "include_bytes!"),
    ] {
        assert_eq!(tiltott_forrasjel(forras), Some(tiltott), "{forras}");
    }
}

/// A modellből tiltott lemez- és felületfüggő forrásmintát adja vissza.
fn tiltott_forrasjel(forras: &str) -> Option<&'static str> {
    let kod: String = forras
        .chars()
        .filter(|karakter| !karakter.is_whitespace())
        .collect();
    [
        "std::",
        "pr_",
        "slint",
        "crate::",
        "externcrate",
        "include!",
        "include_str!",
        "include_bytes!",
        "save_folder_manager",
        "set_scan_state",
        "write_",
    ]
    .into_iter()
    .find(|tiltott| kod.contains(tiltott))
}

/// A külső `mod x;` vagy `#[path = "x.rs"] mod y;` fájlneve, tesztmodulok nélkül.
fn kulso_almodulok(forras: &str) -> Vec<String> {
    let mut eredmeny = Vec::new();
    let mut utvonal: Option<String> = None;
    let mut tesztmodul = false;
    for sor in forras.lines().map(str::trim) {
        if sor == "#[cfg(test)]" {
            tesztmodul = true;
        } else if let Some(nev) = sor
            .strip_prefix("#[path = \"")
            .and_then(|resz| resz.strip_suffix("\"]"))
        {
            utvonal = Some(nev.to_owned());
        } else if sor.ends_with(';') {
            let modul = sor
                .strip_prefix("mod ")
                .or_else(|| sor.strip_prefix("pub mod "))
                .or_else(|| sor.strip_prefix("pub(crate) mod "));
            if let Some(modul) = modul.and_then(|nev| nev.strip_suffix(';')) {
                if !tesztmodul {
                    eredmeny.push(utvonal.take().unwrap_or_else(|| format!("{modul}.rs")));
                } else {
                    utvonal = None;
                }
                tesztmodul = false;
            }
        } else if !sor.is_empty() && !sor.starts_with('#') {
            tesztmodul = false;
            utvonal = None;
        }
    }
    eredmeny
}

/// A perjel kezdetű út szülőjét csak a perjel választja el (#747).
#[test]
fn a_perjel_kezdetu_ut_szuloje_csak_perjellel_valik_el_747() {
    use super::utak::szulo;
    assert_eq!(szulo(r"/kepek/egy\ketto"), Some("/kepek"));
    assert_eq!(szulo(r"/kepek/egy\ketto/al"), Some(r"/kepek/egy\ketto"));
    assert_eq!(szulo("/kepek"), Some("/"));
    assert_eq!(szulo("/"), None);
    assert_eq!(szulo(r"C:\kepek\al"), Some(r"C:\kepek"));
}
