use super::casefold_table::CASEFOLD_DIFFERENCES;
use super::{CaseFold, Encoding, IniDocument, LineEnding};

#[derive(Clone, Copy)]
struct ExpectedLine {
    text: &'static str,
    ending: LineEnding,
}

struct ExpectedSection {
    name: &'static str,
    header: ExpectedLine,
    lines: &'static [ExpectedLine],
    items: &'static [(&'static str, &'static str)],
}

struct ExpectedQuery {
    section: &'static str,
    key: &'static str,
    value: Option<&'static str>,
}

struct ExpectedCase {
    name: &'static str,
    source: &'static str,
    hex: &'static str,
    output_hex: &'static str,
    encoding: Encoding,
    bom: bool,
    preamble: &'static [ExpectedLine],
    sections: &'static [ExpectedSection],
    queries: &'static [ExpectedQuery],
}

const fn line(text: &'static str, ending: LineEnding) -> ExpectedLine {
    ExpectedLine { text, ending }
}

include!("../tests/data/expected.rs");

fn decode_hex(input: &str) -> Result<Vec<u8>, &'static str> {
    let (pairs, remainder) = input.as_bytes().as_chunks::<2>();
    if !remainder.is_empty() {
        return Err("a hexadecimális bemenet páratlan hosszú");
    }
    let mut bytes = Vec::new();
    bytes
        .try_reserve(pairs.len())
        .map_err(|_| "nem foglalható le a tesztbemenet")?;
    for pair in pairs {
        let high = (pair[0] as char)
            .to_digit(16)
            .ok_or("hibás hexadecimális számjegy")?;
        let low = (pair[1] as char)
            .to_digit(16)
            .ok_or("hibás hexadecimális számjegy")?;
        bytes.push(((high << 4) | low) as u8);
    }
    Ok(bytes)
}

fn parse_case(name: &str) -> Result<(Vec<u8>, IniDocument), String> {
    let case = CASES
        .iter()
        .find(|case| case.name == name)
        .ok_or_else(|| format!("hiányzik a mért eset: {name}"))?;
    let input = decode_hex(case.hex).map_err(str::to_owned)?;
    let document = IniDocument::parse(&input).map_err(|error| error.to_string())?;
    Ok((input, document))
}

fn assert_lines<'a>(
    actual: impl Iterator<Item = super::IniLine<'a>>,
    expected: &[ExpectedLine],
    source: &str,
) {
    let actual: Vec<_> = actual.map(|line| (line.text(), line.ending())).collect();
    let expected: Vec<_> = expected
        .iter()
        .map(|line| (line.text, line.ending))
        .collect();
    assert_eq!(actual, expected, "PicasaPy mérési forrás: {source}");
}

#[test]
fn meresi_tabla_szerkezete_es_bajt_pontos_kore() -> Result<(), String> {
    for case in CASES {
        let input = decode_hex(case.hex).map_err(str::to_owned)?;
        let document = IniDocument::parse(&input).map_err(|error| error.to_string())?;
        let serialized = document.serialize().map_err(|error| error.to_string())?;
        let expected_output = decode_hex(case.output_hex).map_err(str::to_owned)?;
        assert_eq!(
            serialized, expected_output,
            "{}; forrás: {}",
            case.name, case.source
        );
        assert_eq!(
            expected_output, input,
            "PicasaPy módosítás nélküli kimenete: {}",
            case.name
        );
        assert_eq!(document.encoding(), case.encoding, "{}", case.name);
        assert_eq!(document.has_bom(), case.bom, "{}", case.name);
        assert_lines(document.preamble(), case.preamble, case.source);

        let actual_sections: Vec<_> = document.sections().collect();
        assert_eq!(actual_sections.len(), case.sections.len(), "{}", case.name);
        for (actual, expected) in actual_sections.iter().zip(case.sections) {
            assert_eq!(actual.name(), expected.name, "{}", case.name);
            assert_lines(
                std::iter::once(actual.header()),
                &[expected.header],
                case.source,
            );
            assert_lines(actual.lines(), expected.lines, case.source);
            let items: Vec<_> = actual.items().collect();
            assert_eq!(items, expected.items, "{}", case.name);
        }
        for query in case.queries {
            let value = document
                .section(query.section)
                .and_then(|section| section.get(query.key));
            assert_eq!(
                value, query.value,
                "{}: [{}] {}",
                case.name, query.section, query.key
            );
        }
    }
    Ok(())
}

#[test]
fn casefold_elteresek_minden_meresbeli_kodpontra_ervenyesek() {
    assert_eq!(CASEFOLD_DIFFERENCES, EXPECTED_CASEFOLD_DIFFERENCES);
    for &(character, lowercase, folded) in EXPECTED_CASEFOLD_DIFFERENCES {
        let actual_lowercase: String = character.to_lowercase().collect();
        assert_eq!(
            actual_lowercase, lowercase,
            "kisbetűsítés: U+{:04X}",
            character as u32
        );
        let input = character.to_string();
        let actual_folded: String = CaseFold::new(&input).collect();
        assert_eq!(
            actual_folded, folded,
            "casefold: U+{:04X}",
            character as u32
        );
    }
}

#[test]
fn szerializalo_a_tarolt_sorveget_hasznalja() -> Result<(), String> {
    let (_, mut document) = parse_case("crlf")?;
    document.lines[0].ending = LineEnding::Lf;
    assert_eq!(
        document.serialize().map_err(|error| error.to_string())?,
        b"[a.jpg]\nk=v\r\n"
    );
    Ok(())
}

#[test]
fn ismetlodo_kulcsnal_az_elso_kis_nagybetu_fuggetlen_ertek_ervenyes() -> Result<(), String> {
    let input =
        decode_hex("5b612e6a70675d0a6b3d656c736f0a4b3d6d61736f64696b0a").map_err(str::to_owned)?;
    let document = IniDocument::parse(&input).map_err(|error| error.to_string())?;
    let section = document
        .sections()
        .next()
        .ok_or_else(|| "hiányzik a mért szakasz".to_owned())?;
    assert_eq!(section.get("K"), Some("elso"));
    Ok(())
}

#[test]
fn sorvegek_crlf_lf_es_vegyes_sorrendben_megmaradnak() -> Result<(), String> {
    let (_, document) = parse_case("mixed")?;
    let section = document
        .sections()
        .next()
        .ok_or_else(|| "hiányzik a mért szakasz".to_owned())?;
    let endings: Vec<_> = std::iter::once(section.header().ending())
        .chain(section.lines().map(super::IniLine::ending))
        .collect();
    assert_eq!(
        endings,
        [
            LineEnding::CrLf,
            LineEnding::Lf,
            LineEnding::CrLf,
            LineEnding::Lf
        ]
    );
    Ok(())
}

#[test]
fn szokozok_a_fejlecben_kulcsban_es_ertekben_megmaradnak() -> Result<(), String> {
    let (_, document) = parse_case("header_whitespace")?;
    let section = document
        .section(" nev ")
        .ok_or_else(|| "hiányzik a szóközös nevű szakasz".to_owned())?;
    assert_eq!(section.header().text(), "  [ nev ]  ");
    assert_eq!(section.items().collect::<Vec<_>>(), [(" k", "v")]);
    Ok(())
}

#[test]
fn a_fejlecet_megtarto_torles_a_kiurulo_szakaszt_nem_veszi_ki() -> Result<(), String> {
    let bajtok = b"[a.jpg]\r\nstar=yes\r\n[b.jpg]\r\nstar=yes\r\nrotate=rotate(1)\r\n";
    let document = IniDocument::parse(bajtok).map_err(|hiba| hiba.to_string())?;
    let szoveg = |d: IniDocument| d.serialize().map_err(|hiba| hiba.to_string());
    let megtartva = document
        .kulcs_torolve_szakaszt_megtartva("a.jpg", "star")
        .map_err(|hiba| hiba.to_string())?;
    assert_eq!(
        szoveg(megtartva)?,
        b"[a.jpg]\r\n[b.jpg]\r\nstar=yes\r\nrotate=rotate(1)\r\n"
    );
    let torolve = document
        .kulcs_torolve("a.jpg", "star")
        .map_err(|hiba| hiba.to_string())?;
    assert_eq!(
        szoveg(torolve)?,
        b"[b.jpg]\r\nstar=yes\r\nrotate=rotate(1)\r\n"
    );
    Ok(())
}

#[test]
fn ures_szakasz_megmarad() -> Result<(), String> {
    let (_, document) = parse_case("empty_header")?;
    let section = document
        .sections()
        .next()
        .ok_or_else(|| "hiányzik az üres szakasz".to_owned())?;
    assert_eq!(section.name(), " ");
    assert_eq!(section.lines().count(), 0);
    Ok(())
}

#[test]
fn bom_es_bom_nelkuli_tartalom_visszairasa_bajtpontos() -> Result<(), String> {
    for name in ["utf8_bom", "utf8"] {
        let (input, document) = parse_case(name)?;
        assert_eq!(document.has_bom(), name == "utf8_bom");
        assert_eq!(
            document.serialize().map_err(|error| error.to_string())?,
            input
        );
    }
    Ok(())
}

#[test]
fn lezaratlan_utolso_sor_sorvege_nelkuli_marad() -> Result<(), String> {
    let (input, document) = parse_case("unterminated")?;
    let section = document
        .sections()
        .next()
        .ok_or_else(|| "hiányzik a mért szakasz".to_owned())?;
    let last = section
        .lines()
        .last()
        .ok_or_else(|| "hiányzik az utolsó sor".to_owned())?;
    assert_eq!(last.ending(), LineEnding::None);
    assert_eq!(
        document.serialize().map_err(|error| error.to_string())?,
        input
    );
    Ok(())
}

#[test]
fn szakaszkereses_pontos_talalatot_valaszt_a_casefold_visszaeses_elott() -> Result<(), String> {
    let input = decode_hex("5b612e6a70675d0a6b3d616c736f0a5b412e4a50475d0a6b3d6e6167790a")
        .map_err(str::to_owned)?;
    let document = IniDocument::parse(&input).map_err(|error| error.to_string())?;
    let exact = document
        .section("A.JPG")
        .ok_or_else(|| "hiányzik a pontos szakasztalálat".to_owned())?;
    let fallback = document
        .section("a.jPg")
        .ok_or_else(|| "hiányzik a casefold szakasztalálat".to_owned())?;
    assert_eq!(exact.get("k"), Some("nagy"));
    assert_eq!(fallback.get("k"), Some("also"));
    Ok(())
}

#[test]
fn hosszu_effektlanc_eseten_is_bajt_pontos_a_kor() -> Result<(), String> {
    let mut input = b"[a.jpg]\nfilters=".to_vec();
    for _ in 0..512 {
        input.extend_from_slice(b"bw=1;");
    }
    input.push(b'\n');
    let document = IniDocument::parse(&input).map_err(|error| error.to_string())?;
    let section = document
        .sections()
        .next()
        .ok_or_else(|| "hiányzik a mért szakasz".to_owned())?;
    let value = section
        .get("filters")
        .ok_or_else(|| "hiányzik a hosszú filters érték".to_owned())?;
    assert_eq!(value.len(), 512 * 5);
    assert!(value.starts_with("bw=1;"));
    assert!(value.ends_with("bw=1;"));
    assert_eq!(
        document.serialize().map_err(|error| error.to_string())?,
        input
    );
    Ok(())
}
