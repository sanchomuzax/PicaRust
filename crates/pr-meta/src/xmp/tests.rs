//! Az XMP-modul belső egységtesztjei.
//!
//! A zlib-vektorok a Python `zlib.decompressobj().decompress(adat, korlat)` hívásának mért
//! kimenetei; a `float()` elvárások a Python mért kimenetei. A keresési korlátok tesztjei a
//! modul dokumentációjában deklarált számokat rögzítik.

use super::csomag;
use super::fa::{Elem, Fa, Nev};
use super::inflate::{kibont, Kibontas};
use super::szam::python_float;
use super::xml::{elemez, Hiba, MAX_BAJT, MAX_MELYSEG};
use super::{csomag_szemelynevek, NS_AUX, NS_MPREG, NS_MPRI, NS_MWG, NS_RDF, NS_STAREA};

fn hex(szoveg: &str) -> Vec<u8> {
    let (parok, _) = szoveg.as_bytes().as_chunks::<2>();
    parok
        .iter()
        .filter_map(|par| u8::from_str_radix(std::str::from_utf8(par).ok()?, 16).ok())
        .collect()
}

fn kesz(szoveg: &str) -> Kibontas {
    Kibontas::Kesz(szoveg.as_bytes().to_vec())
}

const TELJES: &str = "78da4b4c4a4e49050005c801f0";
const TAROLT: &str = "7801010500faff616263646505c801f0";
const NAGY_KORLAT: usize = 1 << 20;

#[test]
fn a_teljes_folyamat_kibomlik_es_a_vegi_szemet_nem_szamit() {
    assert_eq!(kibont(&hex(TELJES), NAGY_KORLAT), kesz("abcde"));
    assert_eq!(kibont(&hex(TAROLT), NAGY_KORLAT), kesz("abcde"));
    let szemetes = format!("{TELJES}deadbeef");
    assert_eq!(kibont(&hex(&szemetes), NAGY_KORLAT), kesz("abcde"));
}

#[test]
fn a_csonka_folyam_a_mar_kibontott_reszt_adja() {
    let folyam = hex(TELJES);
    let elvart = [
        (0, ""),
        (1, ""),
        (3, ""),
        (4, "a"),
        (5, "ab"),
        (6, "abc"),
        (7, "abcd"),
        (8, "abcde"),
        (11, "abcde"),
        (12, "abcde"),
    ];
    for (hossz, szoveg) in elvart {
        let vagott = folyam.get(..hossz).unwrap_or_default();
        assert_eq!(kibont(vagott, NAGY_KORLAT), kesz(szoveg), "hossz {hossz}");
    }
}

#[test]
fn a_korlat_pontos_elerese_kesz_eggyel_tobb_tul_nagy() {
    assert_eq!(kibont(&hex(TELJES), 5), kesz("abcde"));
    assert_eq!(kibont(&hex(TELJES), 4), Kibontas::Tulnagy);
    assert_eq!(kibont(&hex(TAROLT), 5), kesz("abcde"));
    assert_eq!(kibont(&hex(TAROLT), 4), Kibontas::Tulnagy);
}

#[test]
fn a_korlatnal_a_be_nem_olvasott_bemenet_dont() {
    let folyam = hex(TELJES);
    assert_eq!(kibont(folyam.get(..8).unwrap_or_default(), 4), kesz("abcd"));
    assert_eq!(
        kibont(folyam.get(..9).unwrap_or_default(), 4),
        Kibontas::Tulnagy
    );
    let tarolt = hex(TAROLT);
    assert_eq!(
        kibont(tarolt.get(..11).unwrap_or_default(), 4),
        kesz("abcd")
    );
    assert_eq!(
        kibont(tarolt.get(..12).unwrap_or_default(), 4),
        Kibontas::Tulnagy
    );
}

#[test]
fn az_atfedo_masolas_az_ismetlodo_mintat_adja() {
    assert_eq!(
        kibont(&hex("78da4b4c02420005ba01e8"), NAGY_KORLAT),
        kesz("ababa")
    );
}

#[test]
fn a_hibas_folyamatok_zlib_hibat_adnak() {
    let hibasak = [
        ("rossz adler", "78da4b4c4a4e49050005c801f1"),
        ("rossz fejléc", "7800"),
        ("blokktípus 3", "78da07"),
        ("tárolt hossz", "78da01050000006162636465"),
        ("szótár", "78bb00000000"),
        ("távolság túl messze", "78da4b04420003ce0185"),
        ("hosszkód 286", "78da4b1c030000000000"),
        ("távolságkód 30", "78da4b043e0000000000"),
        ("HLIT 287", "78daf50000"),
        ("HDIST 31", "78da051e00"),
        ("túlfoglalt hosszkód-tábla", "78da05009204"),
        ("hiányos hosszkód-tábla", "78da05000200"),
        ("ismétlés előző nélkül", "78da05000224"),
        (
            "nincs blokkvég",
            "78da050002040000000000000000000000000000000000000000000000000000000000000000",
        ),
        (
            "üres hosszkód-tábla elég bittel",
            "78da050000000000000000000000000000000000000000000000000000000000000000000000000000000000",
        ),
    ];
    for (nev, folyam) in hibasak {
        assert_eq!(kibont(&hex(folyam), NAGY_KORLAT), Kibontas::Hibas, "{nev}");
    }
}

#[test]
fn a_hianyos_bemenet_nem_hiba_hanem_ures_kimenet() {
    assert_eq!(kibont(&[], NAGY_KORLAT), kesz(""));
    assert_eq!(kibont(&hex("78"), NAGY_KORLAT), kesz(""));
    assert_eq!(kibont(&hex("78bb000000"), NAGY_KORLAT), kesz(""));
    assert_eq!(kibont(&hex("78da0500"), NAGY_KORLAT), kesz(""));
}

#[test]
fn a_python_float_szabalyai() {
    let szamok = [
        ("1_0", 10.0),
        ("1_000.5", 1000.5),
        (" \u{a0} 5\u{2003}", 5.0),
        ("\u{663}.\u{665}", 3.5),
        ("\u{661}_\u{662}", 12.0),
        ("\u{ff11}\u{ff12}", 12.0),
        ("+.5e1", 5.0),
        ("5.", 5.0),
        ("1e1_0", 1e10),
        ("1.5_5", 1.55),
        ("1e-400", 0.0),
    ];
    for (szoveg, elvart) in szamok {
        assert_eq!(python_float(szoveg), Some(elvart), "{szoveg:?}");
    }
    let hibasak = [
        "1__0",
        "_1",
        "1_",
        "0x1",
        "1e",
        "",
        "1 2",
        "1,5",
        "\x1c7\x1f",
        "1_e5",
        "3\0",
        "\u{200b}1",
    ];
    for szoveg in hibasak {
        assert_eq!(python_float(szoveg), None, "{szoveg:?}");
    }
    assert!(python_float("nan").is_some_and(f64::is_nan));
    assert_eq!(python_float("-inf"), Some(f64::NEG_INFINITY));
    assert_eq!(python_float("+Infinity"), Some(f64::INFINITY));
    assert_eq!(python_float("1e400"), Some(f64::INFINITY));
    assert_eq!(python_float("-1e400"), Some(f64::NEG_INFINITY));
}

fn beagyazott(melyseg: usize) -> String {
    format!("{}{}", "<a>".repeat(melyseg), "</a>".repeat(melyseg))
}

#[test]
fn az_xml_melyseg_korlatja_pontos() {
    assert!(elemez(&beagyazott(MAX_MELYSEG)).is_ok());
    assert!(elemez(&beagyazott(MAX_MELYSEG + 1)).is_err());
}

/// Pontosan `hossz` bájtos, érvényes XML: a kitöltés egy elem szövege.
fn ervenyes_xml(hossz: usize) -> String {
    let (eleje, vege) = ("<a>", "</a>");
    format!(
        "{eleje}{}{vege}",
        "x".repeat(hossz.saturating_sub(eleje.len() + vege.len()))
    )
}

#[test]
fn az_xml_meret_korlatja_pontos() {
    let hataron = ervenyes_xml(MAX_BAJT);
    assert_eq!(hataron.len(), MAX_BAJT);
    assert!(elemez(&hataron).is_ok());
    let folotte = ervenyes_xml(MAX_BAJT + 1);
    assert_eq!(folotte.len(), MAX_BAJT + 1);
    assert!(elemez(&folotte).is_err());
}

/// Pontosan `hossz` bájtos, érvényes XML-csomag sorvégekkel. A sorvégek normalizálása a szöveget
/// a felére rövidíti, így a méretkorlátot itt csak a csomag nyers bájtjain álló kapu léphet túl.
fn sorveges_csomag(hossz: usize) -> Vec<u8> {
    let (eleje, vege) = (b"<a>".as_slice(), b"</a>".as_slice());
    let kitoltes = hossz.saturating_sub(eleje.len() + vege.len());
    let mut csomag = eleje.to_vec();
    csomag.extend(b"\r\n".iter().copied().cycle().take(kitoltes));
    csomag.extend_from_slice(vege);
    csomag
}

#[test]
fn a_csomag_meretkapuja_a_nyers_bajtokat_meri() {
    let hataron = sorveges_csomag(MAX_BAJT);
    assert_eq!(hataron.len(), MAX_BAJT);
    assert!(csomag::elemez(&hataron).is_some());
    let folotte = sorveges_csomag(MAX_BAJT + 1);
    assert_eq!(folotte.len(), MAX_BAJT + 1);
    assert!(csomag::elemez(&folotte).is_none());
}

#[test]
fn a_csomag_meretkapuja_a_szeleken_levo_parnat_nem_szamolja() {
    let mut parnas = b" \0".to_vec();
    parnas.extend(sorveges_csomag(MAX_BAJT));
    parnas.extend_from_slice(b"\0\0 \n");
    assert!(csomag::elemez(&parnas).is_some());
}

#[test]
fn a_bejaras_kerete_elfogy() -> Result<(), Hiba> {
    let fa = elemez("<a xmlns='u'><a><a/></a></a>")?;
    let mut elegendo = 3;
    assert_eq!(fa.bejar(0, "u", "a", &mut elegendo), Some(vec![0, 1, 2]));
    let mut keves = 2;
    assert!(fa.bejar(0, "u", "a", &mut keves).is_none());
    Ok(())
}

fn fa_elemszama(fa: &Fa) -> usize {
    fa.elemek.len()
}

#[test]
fn az_elemzo_a_dokumentum_sorrendjeben_epiti_a_fat() -> Result<(), Hiba> {
    let fa = elemez("<r xmlns='u'><a/><b><c/></b></r>")?;
    assert_eq!(fa_elemszama(&fa), 4);
    let mut keret = 100;
    let nevek: Vec<usize> = fa.bejar(0, "u", "c", &mut keret).unwrap_or_default();
    assert_eq!(nevek, vec![3]);
    Ok(())
}

/// A deklarált keresési keret: elemlátogatások száma.
const LATOGATAS_KERET: usize = 8_000_000;
/// A deklarált névméret-korlát egysége és a korlát MiB-ban.
const MIB: usize = 1 << 20;
const NEVEK_MIB: usize = 64;

/// A régiós tesztek gyökéreleme a rövid névtér-előtagokkal.
fn regio_gyoker(tartalom: &str) -> String {
    format!(
        "<x xmlns:r='{NS_RDF}' xmlns:m='{NS_MWG}' xmlns:a='{NS_STAREA}' xmlns:p='{NS_MPRI}' \
         xmlns:q='{NS_MPREG}'>{tartalom}</x>"
    )
}

/// Régiós XML, amelynek névkeresése pontosan `latogatas` elemet látogat meg: az MWG-bejárás az
/// egész fát (N elem), a Microsoft-bejárás ismét N elemet, majd az egymásba ágyazott `Regions`
/// listák mindegyike a saját részfáját. A legkülső listába tett kitöltő elem 3, a gyökér alá tett
/// 2 látogatást jelent, így bármely elég nagy szám pontosan beállítható.
fn latogatasos_regio_xml(latogatas: usize) -> String {
    const LISTAK: usize = 100;
    const LEVELEK: usize = 78_000;
    let alap_elemek = 1 + LISTAK + LEVELEK + 1;
    let alap = 2 * alap_elemek + LISTAK * (LEVELEK + 1) + LISTAK * (LISTAK + 1) / 2;
    let tobblet = latogatas.saturating_sub(alap);
    let harmasok = tobblet % 2;
    let kettesek = tobblet.saturating_sub(3 * harmasok) / 2;
    regio_gyoker(&format!(
        "<p:Regions>{}{}{}<r:li q:PersonDisplayName='Mira' q:Rectangle='0,0,1,1'/>{}</p:Regions>{}",
        "<b/>".repeat(harmasok),
        "<p:Regions>".repeat(LISTAK - 1),
        "<b/>".repeat(LEVELEK),
        "</p:Regions>".repeat(LISTAK - 1),
        "<b/>".repeat(kettesek),
    ))
}

#[test]
fn a_nevkereses_keretkapuja_pontos_es_az_mwg_valamint_a_microsoft_bejaras_kozos() {
    let hataron = csomag_szemelynevek(latogatasos_regio_xml(LATOGATAS_KERET).as_bytes());
    assert_eq!(hataron, vec!["Mira"; 100]);
    let folotte = csomag_szemelynevek(latogatasos_regio_xml(LATOGATAS_KERET + 1).as_bytes());
    assert!(folotte.is_empty(), "{} név", folotte.len());
}

/// 64 egymásba ágyazott MWG-lista egyetlen 1 MiB-os névvel (a név 64-szer szerepel), a `tovabbi`
/// listák, végül egy Microsoft-régió.
fn nagy_nevu_xml(tovabbi: &str) -> String {
    regio_gyoker(&format!(
        "{}<r:li m:Name='{}' a:w='1' a:h='1'/>{}{tovabbi}\
         <p:Regions><r:li q:PersonDisplayName='Mira' q:Rectangle='0,0,1,1'/></p:Regions>",
        "<m:RegionList>".repeat(NEVEK_MIB),
        "n".repeat(MIB),
        "</m:RegionList>".repeat(NEVEK_MIB),
    ))
}

#[test]
fn a_nevek_meretkapuja_pontos_es_tullepesnel_a_teljes_lista_ures() {
    let hataron = csomag_szemelynevek(nagy_nevu_xml("").as_bytes());
    assert_eq!(hataron.len(), NEVEK_MIB);
    assert!(hataron.iter().all(|nev| nev.len() == MIB));
    drop(hataron);
    // egyetlen bájttal több: sem csonka lista, sem visszaesés a Microsoft-névre
    let egy_bajt = "<m:RegionList><r:li m:Name='x' a:w='1' a:h='1'/></m:RegionList>";
    let folotte = csomag_szemelynevek(nagy_nevu_xml(egy_bajt).as_bytes());
    assert!(folotte.is_empty(), "{} név", folotte.len());
}

/// Mesterséges fa pontosan `latogatas` látogatással: a gyökér sokszor ugyanarra a levélre mutat,
/// az utolsó gyereke egy `rdf:Description`. Elemzett XML-lel ez a keret nem érhető el, mert a fa
/// legfeljebb 400 ezer elemű, és az objektív keresése mindegyiket egyszer látogatja.
fn latogatasos_aux_fa(latogatas: usize) -> Fa {
    let nev = |uri: usize, helyi: &str| Nev {
        uri: Some(uri),
        helyi: helyi.to_owned(),
    };
    let elem = |nev: Nev, attributumok: Vec<(Nev, String)>, gyerekek: Vec<usize>| Elem {
        nev,
        attributumok,
        szoveg: None,
        gyerekek,
    };
    let mut gyerekek = vec![1; latogatas.saturating_sub(1)];
    if let Some(utolso) = gyerekek.last_mut() {
        *utolso = 2;
    }
    let lencse = vec![(nev(1, "Lens"), "EF 50mm".to_owned())];
    Fa {
        elemek: vec![
            elem(nev(0, "gyoker"), Vec::new(), gyerekek),
            elem(nev(0, "level"), Vec::new(), Vec::new()),
            elem(nev(0, "Description"), lencse, Vec::new()),
        ],
        uri_k: vec![NS_RDF.to_owned(), NS_AUX.to_owned()],
    }
}

#[test]
fn az_aux_objektiv_sajat_keretkapuja_pontos() {
    let objektiv = |latogatas: usize| super::aux_objektiv::objektiv(&latogatasos_aux_fa(latogatas));
    assert_eq!(objektiv(LATOGATAS_KERET).as_deref(), Some("EF 50mm"));
    assert_eq!(objektiv(LATOGATAS_KERET + 1), None);
}
