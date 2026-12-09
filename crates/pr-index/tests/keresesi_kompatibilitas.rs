// Elvárt táblát előállító önálló PicasaPy-parancs:
// PYTHONPATH="$PICASAPY_SRC" python3 crates/pr-index/tests/picasapy_keresesi_oracle.py
use std::fs;
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use pr_index::Index;
use pr_scan::{Foto, Mappa};

static KOVETKEZO: AtomicU64 = AtomicU64::new(0);

const FOLDERS: &[(&str, &[&str])] = &[
    (
        "Trips North",
        &[
            "River.Light_42-2.JPG",
            "river-lights_42.jpg",
            "Riverboat.jpg",
            "foo.bar_baz-qux 2026.jpg",
            "Árvíz Észak.jpeg",
            "árvíz noaccent.jpeg",
            "ÁÉŐŰ 2026.JPG",
            "aeou 2026.jpg",
            "Árvíz River.jpg",
            "arviz River.jpg",
            "Ångström.jpg",
            "angstrom.jpg",
            "Árvíz_%_TŰRŐ.jpg",
            "arviz-xx-turo.jpg",
            "Straße.jpg",
            "strasse.jpg",
            "café full.jpg",
            "cafe full.jpg",
            "UpperCASE007.jpg",
            "szín piros river.jpg",
            "szin piros river.jpg",
            "tag notes.jpg",
            "color red.jpg",
            "Quote\" mark.jpg",
            "apostrophe's.jpg",
            "percent% star*.jpg",
            "paren (test).jpg",
            "colon:name.jpg",
            "onlyminus-photo.jpg",
            "Echo-file.jpg",
        ],
    ),
    (
        "Trips North/Island nest",
        &["nested river view.jpg", "Echo-child.jpg"],
    ),
    ("Trips South", &["river south.jpg", "light south.jpg"]),
    ("Trips", &["river trip.jpg"]),
    ("North-Tripod", &["tripod river.jpg"]),
    ("Echo Test", &["echo-file.jpg", "unrelated.jpg"]),
    ("Echo Test/inner echo", &["child unrelated.jpg"]),
    ("Árvíz Észak", &["folder-match.jpg", "árokban.jpg"]),
    (
        "Árvíz River",
        &["accent-folder-one.jpg", "accent-folder-two.jpg"],
    ),
    (
        "arviz River",
        &["plain-folder-one.jpg", "plain-folder-two.jpg"],
    ),
    ("Cafe Full", &["folder-cafe.jpg", "unrelated-folder.jpg"]),
];

fn queries<'a>(long_query: &'a str, many_exclusions: &'a str) -> Vec<(&'static str, &'a str)> {
    vec![
        ("empty", ""),
        ("spaces", "   "),
        ("delimiters", " ,./\\ "),
        ("minus_only", "-"),
        ("one_word", "river"),
        ("one_prefix", "riv"),
        ("inside_nonprefix", "ver"),
        ("two_words", "river light"),
        ("two_words_reversed", "light river"),
        ("filename_word_split", "foo baz"),
        ("filename_middle_hyphen", "foo-bar"),
        ("extension_word", "jpg"),
        ("case_fold", "UPPERCASE"),
        ("digit_prefix", "202"),
        ("accent_positive_lower", "árvíz"),
        ("accent_positive_upper", "ÁRVÍZ"),
        ("accent_no_mark", "arviz"),
        ("accent_letters", "áéőű"),
        ("accent_letters_no_mark", "aeou"),
        ("accent_swedish", "angstrom"),
        ("accent_punctuation", "ARVIZ_%_"),
        ("sharp_s_plain", "strasse"),
        ("sharp_s_accent", "straße"),
        ("accent_excluded", "river -árvíz"),
        ("unaccent_excluded", "river -arviz"),
        ("filename_accent_only", "café"),
        ("filename_unaccent_only", "cafe"),
        ("folder_accent", "Észak"),
        ("folder_no_accent", "Eszak"),
        ("folder_excluded_accent", "trips -észak"),
        ("folder_excluded_no_accent", "trips -eszak"),
        ("excluded_only", "-river"),
        ("positive_and_excluded", "river -lights"),
        ("multiple_exclusions", "river -light -lights"),
        ("multiple_exclusions_reverse", "river -lights -light"),
        ("folder_multiple_exclusions", "river -south -north"),
        ("duplicate_positive", "river river"),
        ("duplicate_negative", "river -light -light"),
        ("excluded_everywhere", "river -river"),
        ("hyphen_middle", "north-trip"),
        ("folder_complete_name", "echo test"),
        ("folder_and_file", "echo"),
        ("nested_folder", "inner echo"),
        ("filename_quote", "quote\" mark"),
        ("query_quote", "river\" light"),
        ("filename_apostrophe", "apostrophe's"),
        ("filename_percent", "percent% star*"),
        ("query_underscore", "river_light"),
        ("filename_parenthesis", "paren (test)"),
        ("query_colon", "colon:name"),
        ("query_colon_prefix", "colon:na"),
        ("query_slashes", "/river.light/"),
        ("tag_prefix", "tag:echo"),
        ("tag_negative", "tag:-river"),
        ("cimke_prefix", "címke:echo"),
        ("color_prefix", "color:red"),
        ("color_prefix_and_text", "color:red river"),
        ("color_negative", "-color:red"),
        ("color_hungarian_prefix", "szín:piros"),
        ("color_hungarian_prefix_and_text", "szín:piros river"),
        ("color_ascii_prefix", "szin:piros"),
        ("color_ascii_prefix_and_text", "szin:piros river"),
        ("many_exclusions", many_exclusions),
        ("many_words", long_query),
    ]
}

struct TesztKonyvtar(PathBuf);

impl Deref for TesztKonyvtar {
    type Target = Path;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl TesztKonyvtar {
    fn uj() -> Result<Self, String> {
        let gyoker = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .ok_or_else(|| "nem talalhato a munkafa gyokere".to_string())?;
        let ido = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|hiba| hiba.to_string())?
            .as_nanos();
        let sorszam = KOVETKEZO.fetch_add(1, Ordering::Relaxed);
        let ut = gyoker.join(".tmp").join(format!(
            "pr-index-kereses-{}-{ido}-{sorszam}",
            std::process::id()
        ));
        fs::create_dir_all(&ut).map_err(|hiba| hiba.to_string())?;
        Ok(Self(ut))
    }
}

impl Drop for TesztKonyvtar {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn picasa_mappak(gyoker: &Path) -> Vec<Mappa> {
    FOLDERS
        .iter()
        .map(|(relative, fajlnevek)| {
            let ut = gyoker.join(relative);
            let nev = relative.rsplit('/').next().unwrap_or(relative).to_string();
            let fotok = fajlnevek
                .iter()
                .map(|nev| Foto {
                    ut: ut.join(nev),
                    meret: 0,
                    mtime_ns: 1,
                })
                .collect();
            Mappa { ut, nev, fotok }
        })
        .collect()
}

#[test]
fn a_picasapy_keresesi_tablaval_bajtra_egyezik() -> Result<(), String> {
    let teszt = TesztKonyvtar::uj()?;
    let gyoker = teszt.join("photos");
    let mut index = Index::megnyit(&teszt.join("index.sqlite")).map_err(|hiba| hiba.to_string())?;
    index
        .frissit(&picasa_mappak(&gyoker))
        .map_err(|hiba| hiba.to_string())?;

    let hossz = (0..80)
        .map(|szam| format!("term{szam}"))
        .collect::<Vec<_>>()
        .join(" ");
    let sok_kizaras = format!(
        "river {} -light",
        (0..499)
            .map(|szam| format!("-absent{szam}"))
            .collect::<Vec<_>>()
            .join(" ")
    );
    let mut eredmeny = String::new();
    for (azonosito, kereses) in queries(&hossz, &sok_kizaras) {
        let kepek = index.keres(kereses).map_err(|hiba| hiba.to_string())?;
        let utak = kepek
            .iter()
            .map(|kep| {
                kep.ut
                    .strip_prefix(&gyoker)
                    .map(|ut| ut.to_string_lossy().replace('\\', "/"))
                    .map_err(|hiba| hiba.to_string())
            })
            .collect::<Result<Vec<_>, _>>()?;
        eredmeny.push_str(azonosito);
        eredmeny.push('\t');
        eredmeny.push_str(&utak.join(";"));
        eredmeny.push('\n');
    }
    let vart_sorok = EXPECTED_OUTPUT.lines().collect::<Vec<_>>();
    let kapott_sorok = eredmeny.lines().collect::<Vec<_>>();
    if vart_sorok != kapott_sorok {
        let elteres = vart_sorok
            .iter()
            .zip(&kapott_sorok)
            .position(|(vart, kapott)| vart != kapott)
            .unwrap_or(vart_sorok.len().min(kapott_sorok.len()));
        let azonosito = vart_sorok
            .get(elteres)
            .or_else(|| kapott_sorok.get(elteres))
            .and_then(|sor| sor.split_once('\t').map(|(azonosito, _)| azonosito))
            .unwrap_or("sorhossz");
        return Err(format!(
            "a PicasaPy-táblától eltérő keresési sor: {azonosito}"
        ));
    }
    assert_eq!(eredmeny.as_bytes(), EXPECTED_OUTPUT.as_bytes());
    Ok(())
}

const EXPECTED_OUTPUT: &str = r##"empty	
spaces	
delimiters	
minus_only	
one_word	North-Tripod/tripod river.jpg;Trips/river trip.jpg;Trips North/River.Light_42-2.JPG;Trips North/Riverboat.jpg;Trips North/arviz River.jpg;Trips North/river-lights_42.jpg;Trips North/szin piros river.jpg;Trips North/szín piros river.jpg;Trips North/Árvíz River.jpg;Trips North/Island nest/nested river view.jpg;Trips South/river south.jpg;arviz River/plain-folder-one.jpg;arviz River/plain-folder-two.jpg;Árvíz River/accent-folder-one.jpg;Árvíz River/accent-folder-two.jpg
one_prefix	North-Tripod/tripod river.jpg;Trips/river trip.jpg;Trips North/River.Light_42-2.JPG;Trips North/Riverboat.jpg;Trips North/arviz River.jpg;Trips North/river-lights_42.jpg;Trips North/szin piros river.jpg;Trips North/szín piros river.jpg;Trips North/Árvíz River.jpg;Trips North/Island nest/nested river view.jpg;Trips South/river south.jpg;arviz River/plain-folder-one.jpg;arviz River/plain-folder-two.jpg;Árvíz River/accent-folder-one.jpg;Árvíz River/accent-folder-two.jpg
inside_nonprefix	
two_words	Trips North/River.Light_42-2.JPG;Trips North/river-lights_42.jpg
two_words_reversed	Trips North/River.Light_42-2.JPG;Trips North/river-lights_42.jpg
filename_word_split	Trips North/foo.bar_baz-qux 2026.jpg
filename_middle_hyphen	
extension_word	Cafe Full/folder-cafe.jpg;Cafe Full/unrelated-folder.jpg;Echo Test/echo-file.jpg;Echo Test/unrelated.jpg;Echo Test/inner echo/child unrelated.jpg;North-Tripod/tripod river.jpg;Trips/river trip.jpg;Trips North/Echo-file.jpg;Trips North/Quote" mark.jpg;Trips North/River.Light_42-2.JPG;Trips North/Riverboat.jpg;Trips North/Straße.jpg;Trips North/UpperCASE007.jpg;Trips North/aeou 2026.jpg;Trips North/angstrom.jpg;Trips North/apostrophe's.jpg;Trips North/arviz River.jpg;Trips North/arviz-xx-turo.jpg;Trips North/cafe full.jpg;Trips North/café full.jpg;Trips North/colon:name.jpg;Trips North/color red.jpg;Trips North/foo.bar_baz-qux 2026.jpg;Trips North/onlyminus-photo.jpg;Trips North/paren (test).jpg;Trips North/percent% star*.jpg;Trips North/river-lights_42.jpg;Trips North/strasse.jpg;Trips North/szin piros river.jpg;Trips North/szín piros river.jpg;Trips North/tag notes.jpg;Trips North/Árvíz River.jpg;Trips North/Árvíz_%_TŰRŐ.jpg;Trips North/ÁÉŐŰ 2026.JPG;Trips North/Ångström.jpg;Trips North/Island nest/Echo-child.jpg;Trips North/Island nest/nested river view.jpg;Trips South/light south.jpg;Trips South/river south.jpg;arviz River/plain-folder-one.jpg;arviz River/plain-folder-two.jpg;Árvíz River/accent-folder-one.jpg;Árvíz River/accent-folder-two.jpg;Árvíz Észak/folder-match.jpg;Árvíz Észak/árokban.jpg
case_fold	Trips North/UpperCASE007.jpg
digit_prefix	Trips North/aeou 2026.jpg;Trips North/foo.bar_baz-qux 2026.jpg;Trips North/ÁÉŐŰ 2026.JPG
accent_positive_lower	Trips North/arviz River.jpg;Trips North/arviz-xx-turo.jpg;Trips North/Árvíz River.jpg;Trips North/Árvíz Észak.jpeg;Trips North/Árvíz_%_TŰRŐ.jpg;Trips North/árvíz noaccent.jpeg;Árvíz River/accent-folder-one.jpg;Árvíz River/accent-folder-two.jpg;Árvíz Észak/folder-match.jpg;Árvíz Észak/árokban.jpg
accent_positive_upper	Trips North/arviz River.jpg;Trips North/arviz-xx-turo.jpg;Trips North/Árvíz River.jpg;Trips North/Árvíz Észak.jpeg;Trips North/Árvíz_%_TŰRŐ.jpg;Trips North/árvíz noaccent.jpeg;Árvíz River/accent-folder-one.jpg;Árvíz River/accent-folder-two.jpg;Árvíz Észak/folder-match.jpg;Árvíz Észak/árokban.jpg
accent_no_mark	Trips North/arviz River.jpg;Trips North/arviz-xx-turo.jpg;Trips North/Árvíz River.jpg;Trips North/Árvíz Észak.jpeg;Trips North/Árvíz_%_TŰRŐ.jpg;Trips North/árvíz noaccent.jpeg;arviz River/plain-folder-one.jpg;arviz River/plain-folder-two.jpg
accent_letters	Trips North/aeou 2026.jpg;Trips North/ÁÉŐŰ 2026.JPG
accent_letters_no_mark	Trips North/aeou 2026.jpg;Trips North/ÁÉŐŰ 2026.JPG
accent_swedish	Trips North/angstrom.jpg;Trips North/Ångström.jpg
accent_punctuation	Trips North/arviz River.jpg;Trips North/arviz-xx-turo.jpg;Trips North/Árvíz River.jpg;Trips North/Árvíz Észak.jpeg;Trips North/Árvíz_%_TŰRŐ.jpg;Trips North/árvíz noaccent.jpeg;arviz River/plain-folder-one.jpg;arviz River/plain-folder-two.jpg
sharp_s_plain	Trips North/strasse.jpg
sharp_s_accent	Trips North/Straße.jpg
accent_excluded	North-Tripod/tripod river.jpg;Trips/river trip.jpg;Trips North/River.Light_42-2.JPG;Trips North/Riverboat.jpg;Trips North/river-lights_42.jpg;Trips North/szin piros river.jpg;Trips North/szín piros river.jpg;Trips North/Island nest/nested river view.jpg;Trips South/river south.jpg;arviz River/plain-folder-one.jpg;arviz River/plain-folder-two.jpg
unaccent_excluded	North-Tripod/tripod river.jpg;Trips/river trip.jpg;Trips North/River.Light_42-2.JPG;Trips North/Riverboat.jpg;Trips North/river-lights_42.jpg;Trips North/szin piros river.jpg;Trips North/szín piros river.jpg;Trips North/Island nest/nested river view.jpg;Trips South/river south.jpg;Árvíz River/accent-folder-one.jpg;Árvíz River/accent-folder-two.jpg
filename_accent_only	Cafe Full/folder-cafe.jpg;Trips North/cafe full.jpg;Trips North/café full.jpg
filename_unaccent_only	Cafe Full/folder-cafe.jpg;Cafe Full/unrelated-folder.jpg;Trips North/cafe full.jpg;Trips North/café full.jpg
folder_accent	Trips North/Árvíz Észak.jpeg;Árvíz Észak/folder-match.jpg;Árvíz Észak/árokban.jpg
folder_no_accent	Trips North/Árvíz Észak.jpeg
folder_excluded_accent	Trips/river trip.jpg;Trips North/Echo-file.jpg;Trips North/Quote" mark.jpg;Trips North/River.Light_42-2.JPG;Trips North/Riverboat.jpg;Trips North/Straße.jpg;Trips North/UpperCASE007.jpg;Trips North/aeou 2026.jpg;Trips North/angstrom.jpg;Trips North/apostrophe's.jpg;Trips North/arviz River.jpg;Trips North/arviz-xx-turo.jpg;Trips North/cafe full.jpg;Trips North/café full.jpg;Trips North/colon:name.jpg;Trips North/color red.jpg;Trips North/foo.bar_baz-qux 2026.jpg;Trips North/onlyminus-photo.jpg;Trips North/paren (test).jpg;Trips North/percent% star*.jpg;Trips North/river-lights_42.jpg;Trips North/strasse.jpg;Trips North/szin piros river.jpg;Trips North/szín piros river.jpg;Trips North/tag notes.jpg;Trips North/Árvíz River.jpg;Trips North/Árvíz_%_TŰRŐ.jpg;Trips North/ÁÉŐŰ 2026.JPG;Trips North/Ångström.jpg;Trips North/árvíz noaccent.jpeg;Trips South/light south.jpg;Trips South/river south.jpg
folder_excluded_no_accent	Trips/river trip.jpg;Trips North/Echo-file.jpg;Trips North/Quote" mark.jpg;Trips North/River.Light_42-2.JPG;Trips North/Riverboat.jpg;Trips North/Straße.jpg;Trips North/UpperCASE007.jpg;Trips North/aeou 2026.jpg;Trips North/angstrom.jpg;Trips North/apostrophe's.jpg;Trips North/arviz River.jpg;Trips North/arviz-xx-turo.jpg;Trips North/cafe full.jpg;Trips North/café full.jpg;Trips North/colon:name.jpg;Trips North/color red.jpg;Trips North/foo.bar_baz-qux 2026.jpg;Trips North/onlyminus-photo.jpg;Trips North/paren (test).jpg;Trips North/percent% star*.jpg;Trips North/river-lights_42.jpg;Trips North/strasse.jpg;Trips North/szin piros river.jpg;Trips North/szín piros river.jpg;Trips North/tag notes.jpg;Trips North/Árvíz River.jpg;Trips North/Árvíz_%_TŰRŐ.jpg;Trips North/ÁÉŐŰ 2026.JPG;Trips North/Ångström.jpg;Trips North/árvíz noaccent.jpeg;Trips South/light south.jpg;Trips South/river south.jpg
excluded_only	Cafe Full/folder-cafe.jpg;Cafe Full/unrelated-folder.jpg;Echo Test/echo-file.jpg;Echo Test/unrelated.jpg;Echo Test/inner echo/child unrelated.jpg;Trips North/Echo-file.jpg;Trips North/Quote" mark.jpg;Trips North/Straße.jpg;Trips North/UpperCASE007.jpg;Trips North/aeou 2026.jpg;Trips North/angstrom.jpg;Trips North/apostrophe's.jpg;Trips North/arviz-xx-turo.jpg;Trips North/cafe full.jpg;Trips North/café full.jpg;Trips North/colon:name.jpg;Trips North/color red.jpg;Trips North/foo.bar_baz-qux 2026.jpg;Trips North/onlyminus-photo.jpg;Trips North/paren (test).jpg;Trips North/percent% star*.jpg;Trips North/strasse.jpg;Trips North/tag notes.jpg;Trips North/Árvíz Észak.jpeg;Trips North/Árvíz_%_TŰRŐ.jpg;Trips North/ÁÉŐŰ 2026.JPG;Trips North/Ångström.jpg;Trips North/árvíz noaccent.jpeg;Trips North/Island nest/Echo-child.jpg;Trips South/light south.jpg;Árvíz Észak/folder-match.jpg;Árvíz Észak/árokban.jpg
positive_and_excluded	North-Tripod/tripod river.jpg;Trips/river trip.jpg;Trips North/River.Light_42-2.JPG;Trips North/Riverboat.jpg;Trips North/arviz River.jpg;Trips North/szin piros river.jpg;Trips North/szín piros river.jpg;Trips North/Árvíz River.jpg;Trips North/Island nest/nested river view.jpg;Trips South/river south.jpg;arviz River/plain-folder-one.jpg;arviz River/plain-folder-two.jpg;Árvíz River/accent-folder-one.jpg;Árvíz River/accent-folder-two.jpg
multiple_exclusions	North-Tripod/tripod river.jpg;Trips/river trip.jpg;Trips North/Riverboat.jpg;Trips North/arviz River.jpg;Trips North/szin piros river.jpg;Trips North/szín piros river.jpg;Trips North/Árvíz River.jpg;Trips North/Island nest/nested river view.jpg;Trips South/river south.jpg;arviz River/plain-folder-one.jpg;arviz River/plain-folder-two.jpg;Árvíz River/accent-folder-one.jpg;Árvíz River/accent-folder-two.jpg
multiple_exclusions_reverse	North-Tripod/tripod river.jpg;Trips/river trip.jpg;Trips North/Riverboat.jpg;Trips North/arviz River.jpg;Trips North/szin piros river.jpg;Trips North/szín piros river.jpg;Trips North/Árvíz River.jpg;Trips North/Island nest/nested river view.jpg;Trips South/river south.jpg;arviz River/plain-folder-one.jpg;arviz River/plain-folder-two.jpg;Árvíz River/accent-folder-one.jpg;Árvíz River/accent-folder-two.jpg
folder_multiple_exclusions	Trips/river trip.jpg;Trips North/Island nest/nested river view.jpg;arviz River/plain-folder-one.jpg;arviz River/plain-folder-two.jpg;Árvíz River/accent-folder-one.jpg;Árvíz River/accent-folder-two.jpg
duplicate_positive	North-Tripod/tripod river.jpg;Trips/river trip.jpg;Trips North/River.Light_42-2.JPG;Trips North/Riverboat.jpg;Trips North/arviz River.jpg;Trips North/river-lights_42.jpg;Trips North/szin piros river.jpg;Trips North/szín piros river.jpg;Trips North/Árvíz River.jpg;Trips North/Island nest/nested river view.jpg;Trips South/river south.jpg;arviz River/plain-folder-one.jpg;arviz River/plain-folder-two.jpg;Árvíz River/accent-folder-one.jpg;Árvíz River/accent-folder-two.jpg
duplicate_negative	North-Tripod/tripod river.jpg;Trips/river trip.jpg;Trips North/Riverboat.jpg;Trips North/arviz River.jpg;Trips North/szin piros river.jpg;Trips North/szín piros river.jpg;Trips North/Árvíz River.jpg;Trips North/Island nest/nested river view.jpg;Trips South/river south.jpg;arviz River/plain-folder-one.jpg;arviz River/plain-folder-two.jpg;Árvíz River/accent-folder-one.jpg;Árvíz River/accent-folder-two.jpg
excluded_everywhere	
hyphen_middle	
folder_complete_name	Echo Test/echo-file.jpg;Echo Test/unrelated.jpg
folder_and_file	Echo Test/echo-file.jpg;Echo Test/unrelated.jpg;Echo Test/inner echo/child unrelated.jpg;Trips North/Echo-file.jpg;Trips North/Island nest/Echo-child.jpg
nested_folder	Echo Test/inner echo/child unrelated.jpg
filename_quote	Trips North/Quote" mark.jpg
query_quote	Trips North/River.Light_42-2.JPG;Trips North/river-lights_42.jpg
filename_apostrophe	Trips North/apostrophe's.jpg
filename_percent	Trips North/percent% star*.jpg
query_underscore	Trips North/River.Light_42-2.JPG;Trips North/river-lights_42.jpg
filename_parenthesis	Trips North/paren (test).jpg
query_colon	Trips North/colon:name.jpg
query_colon_prefix	Trips North/colon:name.jpg
query_slashes	Trips North/River.Light_42-2.JPG;Trips North/river-lights_42.jpg
tag_prefix	
tag_negative	Cafe Full/folder-cafe.jpg;Cafe Full/unrelated-folder.jpg;Echo Test/echo-file.jpg;Echo Test/unrelated.jpg;Echo Test/inner echo/child unrelated.jpg;North-Tripod/tripod river.jpg;Trips/river trip.jpg;Trips North/Echo-file.jpg;Trips North/Quote" mark.jpg;Trips North/River.Light_42-2.JPG;Trips North/Riverboat.jpg;Trips North/Straße.jpg;Trips North/UpperCASE007.jpg;Trips North/aeou 2026.jpg;Trips North/angstrom.jpg;Trips North/apostrophe's.jpg;Trips North/arviz River.jpg;Trips North/arviz-xx-turo.jpg;Trips North/cafe full.jpg;Trips North/café full.jpg;Trips North/colon:name.jpg;Trips North/color red.jpg;Trips North/foo.bar_baz-qux 2026.jpg;Trips North/onlyminus-photo.jpg;Trips North/paren (test).jpg;Trips North/percent% star*.jpg;Trips North/river-lights_42.jpg;Trips North/strasse.jpg;Trips North/szin piros river.jpg;Trips North/szín piros river.jpg;Trips North/tag notes.jpg;Trips North/Árvíz River.jpg;Trips North/Árvíz Észak.jpeg;Trips North/Árvíz_%_TŰRŐ.jpg;Trips North/ÁÉŐŰ 2026.JPG;Trips North/Ångström.jpg;Trips North/árvíz noaccent.jpeg;Trips North/Island nest/Echo-child.jpg;Trips North/Island nest/nested river view.jpg;Trips South/light south.jpg;Trips South/river south.jpg;arviz River/plain-folder-one.jpg;arviz River/plain-folder-two.jpg;Árvíz River/accent-folder-one.jpg;Árvíz River/accent-folder-two.jpg;Árvíz Észak/folder-match.jpg;Árvíz Észak/árokban.jpg
cimke_prefix	Echo Test/echo-file.jpg;Echo Test/unrelated.jpg;Echo Test/inner echo/child unrelated.jpg;Trips North/Echo-file.jpg;Trips North/Island nest/Echo-child.jpg
color_prefix	
color_prefix_and_text	
color_negative	Cafe Full/folder-cafe.jpg;Cafe Full/unrelated-folder.jpg;Echo Test/echo-file.jpg;Echo Test/unrelated.jpg;Echo Test/inner echo/child unrelated.jpg;North-Tripod/tripod river.jpg;Trips/river trip.jpg;Trips North/Echo-file.jpg;Trips North/Quote" mark.jpg;Trips North/River.Light_42-2.JPG;Trips North/Riverboat.jpg;Trips North/Straße.jpg;Trips North/UpperCASE007.jpg;Trips North/aeou 2026.jpg;Trips North/angstrom.jpg;Trips North/apostrophe's.jpg;Trips North/arviz River.jpg;Trips North/arviz-xx-turo.jpg;Trips North/cafe full.jpg;Trips North/café full.jpg;Trips North/colon:name.jpg;Trips North/foo.bar_baz-qux 2026.jpg;Trips North/onlyminus-photo.jpg;Trips North/paren (test).jpg;Trips North/percent% star*.jpg;Trips North/river-lights_42.jpg;Trips North/strasse.jpg;Trips North/szin piros river.jpg;Trips North/szín piros river.jpg;Trips North/tag notes.jpg;Trips North/Árvíz River.jpg;Trips North/Árvíz Észak.jpeg;Trips North/Árvíz_%_TŰRŐ.jpg;Trips North/ÁÉŐŰ 2026.JPG;Trips North/Ångström.jpg;Trips North/árvíz noaccent.jpeg;Trips North/Island nest/Echo-child.jpg;Trips North/Island nest/nested river view.jpg;Trips South/light south.jpg;Trips South/river south.jpg;arviz River/plain-folder-one.jpg;arviz River/plain-folder-two.jpg;Árvíz River/accent-folder-one.jpg;Árvíz River/accent-folder-two.jpg;Árvíz Észak/folder-match.jpg;Árvíz Észak/árokban.jpg
color_hungarian_prefix	
color_hungarian_prefix_and_text	
color_ascii_prefix	
color_ascii_prefix_and_text	
many_exclusions	North-Tripod/tripod river.jpg;Trips/river trip.jpg;Trips North/Riverboat.jpg;Trips North/arviz River.jpg;Trips North/szin piros river.jpg;Trips North/szín piros river.jpg;Trips North/Árvíz River.jpg;Trips North/Island nest/nested river view.jpg;Trips South/river south.jpg;arviz River/plain-folder-one.jpg;arviz River/plain-folder-two.jpg;Árvíz River/accent-folder-one.jpg;Árvíz River/accent-folder-two.jpg
many_words	
"##;
