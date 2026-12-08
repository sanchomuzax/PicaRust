use std::collections::BTreeMap;

use pr_index::kepsorrend::{
    coerce_reverse_flag, coerce_sort_mode, natural_name_key, new_places, sort_folder_blocks,
    sorted_album, szin_adat_hiany, IranyErtek, KepSorrendRekord, SzinAzonosito,
    ALBUM_RENDEZESI_MODOK, MAPPA_RENDEZESI_MODOK, ROMLOTT_DATUM_KULCS,
};

const EXPECTED: &str = r###"folder	date	0	photos/Árvíz/num1.jpg;photos/Árvíz/num4294967296.jpg;photos/Árvíz/a.jpg;photos/Árvíz/A.jpg;photos/Árvíz/kep0002.jpg;photos/Árvíz/kep02.jpg;photos/Árvíz/kep10.jpg;photos/Árvíz/kep2.jpg;photos/Árvíz/árvíz.jpg;photos/Árvíz/Árvíz.jpg;photos/Árvíz/num4294967297.jpg;photos/B/a.jpg;photos/B/kep10.jpg;photos/B/same.jpg;photos/Árvíz/first.jpg;photos/Árvíz/second.jpg
folder	date	1	photos/Árvíz/num4294967297.jpg;photos/Árvíz/árvíz.jpg;photos/Árvíz/Árvíz.jpg;photos/Árvíz/kep2.jpg;photos/Árvíz/kep10.jpg;photos/Árvíz/kep02.jpg;photos/Árvíz/kep0002.jpg;photos/Árvíz/a.jpg;photos/Árvíz/A.jpg;photos/Árvíz/num4294967296.jpg;photos/Árvíz/num1.jpg;photos/B/same.jpg;photos/B/kep10.jpg;photos/B/a.jpg;photos/Árvíz/second.jpg;photos/Árvíz/first.jpg
folder	name	0	photos/Árvíz/Árvíz.jpg;photos/Árvíz/árvíz.jpg;photos/Árvíz/a.jpg;photos/Árvíz/A.jpg;photos/Árvíz/kep2.jpg;photos/Árvíz/kep02.jpg;photos/Árvíz/kep0002.jpg;photos/Árvíz/kep10.jpg;photos/Árvíz/num4294967296.jpg;photos/Árvíz/num4294967297.jpg;photos/Árvíz/num1.jpg;photos/B/a.jpg;photos/B/kep10.jpg;photos/B/same.jpg;photos/Árvíz/first.jpg;photos/Árvíz/second.jpg
folder	name	1	photos/Árvíz/num4294967297.jpg;photos/Árvíz/num1.jpg;photos/Árvíz/num4294967296.jpg;photos/Árvíz/kep10.jpg;photos/Árvíz/kep2.jpg;photos/Árvíz/kep02.jpg;photos/Árvíz/kep0002.jpg;photos/Árvíz/a.jpg;photos/Árvíz/A.jpg;photos/Árvíz/árvíz.jpg;photos/Árvíz/Árvíz.jpg;photos/B/same.jpg;photos/B/kep10.jpg;photos/B/a.jpg;photos/Árvíz/second.jpg;photos/Árvíz/first.jpg
folder	size	0	photos/Árvíz/num1.jpg;photos/Árvíz/num4294967296.jpg;photos/Árvíz/num4294967297.jpg;photos/Árvíz/árvíz.jpg;photos/Árvíz/Árvíz.jpg;photos/Árvíz/a.jpg;photos/Árvíz/A.jpg;photos/Árvíz/kep02.jpg;photos/Árvíz/kep0002.jpg;photos/Árvíz/kep10.jpg;photos/Árvíz/kep2.jpg;photos/B/a.jpg;photos/B/kep10.jpg;photos/B/same.jpg;photos/Árvíz/first.jpg;photos/Árvíz/second.jpg
folder	size	1	photos/Árvíz/kep2.jpg;photos/Árvíz/kep10.jpg;photos/Árvíz/kep0002.jpg;photos/Árvíz/kep02.jpg;photos/Árvíz/a.jpg;photos/Árvíz/A.jpg;photos/Árvíz/árvíz.jpg;photos/Árvíz/Árvíz.jpg;photos/Árvíz/num4294967297.jpg;photos/Árvíz/num4294967296.jpg;photos/Árvíz/num1.jpg;photos/B/same.jpg;photos/B/kep10.jpg;photos/B/a.jpg;photos/Árvíz/second.jpg;photos/Árvíz/first.jpg
folder	color	0	photos/Árvíz/num1.jpg;photos/Árvíz/num4294967297.jpg;photos/Árvíz/árvíz.jpg;photos/Árvíz/Árvíz.jpg;photos/Árvíz/a.jpg;photos/Árvíz/A.jpg;photos/Árvíz/kep10.jpg;photos/Árvíz/kep2.jpg;photos/Árvíz/num4294967296.jpg;photos/Árvíz/kep0002.jpg;photos/Árvíz/kep02.jpg;photos/B/same.jpg;photos/B/kep10.jpg;photos/B/a.jpg;photos/Árvíz/first.jpg;photos/Árvíz/second.jpg
folder	color	1	photos/Árvíz/kep02.jpg;photos/Árvíz/kep0002.jpg;photos/Árvíz/num4294967296.jpg;photos/Árvíz/kep2.jpg;photos/Árvíz/kep10.jpg;photos/Árvíz/a.jpg;photos/Árvíz/A.jpg;photos/Árvíz/árvíz.jpg;photos/Árvíz/Árvíz.jpg;photos/Árvíz/num4294967297.jpg;photos/Árvíz/num1.jpg;photos/B/a.jpg;photos/B/kep10.jpg;photos/B/same.jpg;photos/Árvíz/second.jpg;photos/Árvíz/first.jpg
folder	priority	0	photos/Árvíz/kep0002.jpg;photos/Árvíz/árvíz.jpg;photos/Árvíz/Árvíz.jpg;photos/Árvíz/num4294967296.jpg;photos/Árvíz/kep10.jpg;photos/Árvíz/kep2.jpg;photos/Árvíz/a.jpg;photos/Árvíz/A.jpg;photos/Árvíz/kep02.jpg;photos/Árvíz/num1.jpg;photos/Árvíz/num4294967297.jpg;photos/B/a.jpg;photos/B/kep10.jpg;photos/B/same.jpg;photos/Árvíz/first.jpg;photos/Árvíz/second.jpg
folder	priority	1	photos/Árvíz/num4294967297.jpg;photos/Árvíz/num1.jpg;photos/Árvíz/kep02.jpg;photos/Árvíz/a.jpg;photos/Árvíz/A.jpg;photos/Árvíz/kep2.jpg;photos/Árvíz/kep10.jpg;photos/Árvíz/num4294967296.jpg;photos/Árvíz/árvíz.jpg;photos/Árvíz/Árvíz.jpg;photos/Árvíz/kep0002.jpg;photos/B/same.jpg;photos/B/kep10.jpg;photos/B/a.jpg;photos/Árvíz/second.jpg;photos/Árvíz/first.jpg
color-missing	1
color-missing-complete	0
folder-invalid	unknown	name	photos/Árvíz/Árvíz.jpg;photos/Árvíz/árvíz.jpg;photos/Árvíz/a.jpg;photos/Árvíz/A.jpg;photos/Árvíz/kep2.jpg;photos/Árvíz/kep02.jpg;photos/Árvíz/kep0002.jpg;photos/Árvíz/kep10.jpg;photos/Árvíz/num4294967296.jpg;photos/Árvíz/num4294967297.jpg;photos/Árvíz/num1.jpg;photos/B/a.jpg;photos/B/kep10.jpg;photos/B/same.jpg;photos/Árvíz/first.jpg;photos/Árvíz/second.jpg
folder-invalid	none	name	photos/Árvíz/Árvíz.jpg;photos/Árvíz/árvíz.jpg;photos/Árvíz/a.jpg;photos/Árvíz/A.jpg;photos/Árvíz/kep2.jpg;photos/Árvíz/kep02.jpg;photos/Árvíz/kep0002.jpg;photos/Árvíz/kep10.jpg;photos/Árvíz/num4294967296.jpg;photos/Árvíz/num4294967297.jpg;photos/Árvíz/num1.jpg;photos/B/a.jpg;photos/B/kep10.jpg;photos/B/same.jpg;photos/Árvíz/first.jpg;photos/Árvíz/second.jpg
folder-invalid	number	name	photos/Árvíz/Árvíz.jpg;photos/Árvíz/árvíz.jpg;photos/Árvíz/a.jpg;photos/Árvíz/A.jpg;photos/Árvíz/kep2.jpg;photos/Árvíz/kep02.jpg;photos/Árvíz/kep0002.jpg;photos/Árvíz/kep10.jpg;photos/Árvíz/num4294967296.jpg;photos/Árvíz/num4294967297.jpg;photos/Árvíz/num1.jpg;photos/B/a.jpg;photos/B/kep10.jpg;photos/B/same.jpg;photos/Árvíz/first.jpg;photos/Árvíz/second.jpg
reverse-flag	true	1
reverse-flag	false	0
reverse-flag	trimmed	1
reverse-flag	one-text	1
reverse-flag	yes	0
reverse-flag	empty	0
reverse-flag	none	0
reverse-flag	one-number	1
reverse-flag	zero-number	0
reverse-flag	two-number	0
reverse-flag	fraction-number	0
reverse-flag	negative-number	0
reverse-flag	nan-number	0
reverse-flag	list	0
album	date	0	photos/B/a.jpg;photos/Árvíz/first.jpg;photos/B/kep10.jpg;photos/Árvíz/num4294967296.jpg;photos/Árvíz/num1.jpg;photos/B/same.jpg;photos/Árvíz/second.jpg;photos/Árvíz/Árvíz.jpg;photos/Árvíz/árvíz.jpg;photos/Árvíz/A.jpg;photos/Árvíz/a.jpg;photos/Árvíz/kep0002.jpg;photos/Árvíz/kep02.jpg;photos/Árvíz/kep2.jpg;photos/Árvíz/kep10.jpg;photos/Árvíz/num4294967297.jpg
album	date	1	photos/Árvíz/num4294967297.jpg;photos/Árvíz/kep10.jpg;photos/Árvíz/kep2.jpg;photos/Árvíz/kep02.jpg;photos/Árvíz/kep0002.jpg;photos/Árvíz/a.jpg;photos/Árvíz/A.jpg;photos/Árvíz/árvíz.jpg;photos/Árvíz/Árvíz.jpg;photos/Árvíz/second.jpg;photos/B/same.jpg;photos/Árvíz/num1.jpg;photos/Árvíz/num4294967296.jpg;photos/B/kep10.jpg;photos/Árvíz/first.jpg;photos/B/a.jpg
album	name	0	photos/Árvíz/Árvíz.jpg;photos/Árvíz/árvíz.jpg;photos/B/a.jpg;photos/Árvíz/A.jpg;photos/Árvíz/a.jpg;photos/Árvíz/first.jpg;photos/Árvíz/kep0002.jpg;photos/Árvíz/kep02.jpg;photos/Árvíz/kep2.jpg;photos/B/kep10.jpg;photos/Árvíz/kep10.jpg;photos/Árvíz/num4294967296.jpg;photos/Árvíz/num1.jpg;photos/Árvíz/num4294967297.jpg;photos/B/same.jpg;photos/Árvíz/second.jpg
album	name	1	photos/Árvíz/second.jpg;photos/B/same.jpg;photos/Árvíz/num4294967297.jpg;photos/Árvíz/num1.jpg;photos/Árvíz/num4294967296.jpg;photos/Árvíz/kep10.jpg;photos/B/kep10.jpg;photos/Árvíz/kep2.jpg;photos/Árvíz/kep02.jpg;photos/Árvíz/kep0002.jpg;photos/Árvíz/first.jpg;photos/Árvíz/a.jpg;photos/Árvíz/A.jpg;photos/B/a.jpg;photos/Árvíz/árvíz.jpg;photos/Árvíz/Árvíz.jpg
album	size	0	photos/Árvíz/num1.jpg;photos/B/a.jpg;photos/B/kep10.jpg;photos/B/same.jpg;photos/Árvíz/first.jpg;photos/Árvíz/second.jpg;photos/Árvíz/num4294967296.jpg;photos/Árvíz/num4294967297.jpg;photos/Árvíz/Árvíz.jpg;photos/Árvíz/árvíz.jpg;photos/Árvíz/A.jpg;photos/Árvíz/a.jpg;photos/Árvíz/kep02.jpg;photos/Árvíz/kep0002.jpg;photos/Árvíz/kep10.jpg;photos/Árvíz/kep2.jpg
album	size	1	photos/Árvíz/kep2.jpg;photos/Árvíz/kep10.jpg;photos/Árvíz/kep0002.jpg;photos/Árvíz/kep02.jpg;photos/Árvíz/a.jpg;photos/Árvíz/A.jpg;photos/Árvíz/árvíz.jpg;photos/Árvíz/Árvíz.jpg;photos/Árvíz/num4294967297.jpg;photos/Árvíz/num4294967296.jpg;photos/Árvíz/second.jpg;photos/Árvíz/first.jpg;photos/B/same.jpg;photos/B/kep10.jpg;photos/B/a.jpg;photos/Árvíz/num1.jpg
album	reverse	0	photos/Árvíz/first.jpg;photos/Árvíz/second.jpg;photos/B/kep10.jpg;photos/B/a.jpg;photos/B/same.jpg;photos/Árvíz/A.jpg;photos/Árvíz/a.jpg;photos/Árvíz/Árvíz.jpg;photos/Árvíz/árvíz.jpg;photos/Árvíz/num1.jpg;photos/Árvíz/num4294967297.jpg;photos/Árvíz/num4294967296.jpg;photos/Árvíz/kep0002.jpg;photos/Árvíz/kep02.jpg;photos/Árvíz/kep2.jpg;photos/Árvíz/kep10.jpg
album	reverse	1	photos/Árvíz/first.jpg;photos/Árvíz/second.jpg;photos/B/kep10.jpg;photos/B/a.jpg;photos/B/same.jpg;photos/Árvíz/A.jpg;photos/Árvíz/a.jpg;photos/Árvíz/Árvíz.jpg;photos/Árvíz/árvíz.jpg;photos/Árvíz/num1.jpg;photos/Árvíz/num4294967297.jpg;photos/Árvíz/num4294967296.jpg;photos/Árvíz/kep0002.jpg;photos/Árvíz/kep02.jpg;photos/Árvíz/kep2.jpg;photos/Árvíz/kep10.jpg
album-invalid	missing	ValueError
album-invalid-empty	missing	
natural-key	kep2.jpg	4294967147,4294967141,4294967152,2,4294967086,4294967146,4294967152,4294967143
natural-key	kep10.jpg	4294967147,4294967141,4294967152,10,4294967086,4294967146,4294967152,4294967143
natural-key	kep02.jpg	4294967147,4294967141,4294967152,2,4294967086,4294967146,4294967152,4294967143
natural-key	kep0002.jpg	4294967147,4294967141,4294967152,2,4294967086,4294967146,4294967152,4294967143
natural-key	num4294967296.jpg	4294967150,4294967157,4294967149,0,4294967086,4294967146,4294967152,4294967143
natural-key	num4294967297.jpg	4294967150,4294967157,4294967149,1,4294967086,4294967146,4294967152,4294967143
natural-key	num1.jpg	4294967150,4294967157,4294967149,1,4294967086,4294967146,4294967152,4294967143
natural-key	Árvíz.jpg	4294966979,4294966913,4294967154,4294967158,4294966979,4294966957,4294967162,4294967086,4294967146,4294967152,4294967143
natural-key	árvíz.jpg	4294966979,4294966945,4294967154,4294967158,4294966979,4294966957,4294967162,4294967086,4294967146,4294967152,4294967143
natural-key	A.jpg	4294967137,4294967086,4294967146,4294967152,4294967143
natural-key	a.jpg	4294967137,4294967086,4294967146,4294967152,4294967143
edge-folder	empty	date	
edge-folder	empty	name	
edge-folder	empty	size	
edge-folder	empty	color	
edge-folder	empty	priority	
edge-album	empty	date	
edge-album	empty	name	
edge-album	empty	size	
edge-album	empty	reverse	
edge-folder	one	date	photos/Árvíz/kep10.jpg
edge-folder	one	name	photos/Árvíz/kep10.jpg
edge-folder	one	size	photos/Árvíz/kep10.jpg
edge-folder	one	color	photos/Árvíz/kep10.jpg
edge-folder	one	priority	photos/Árvíz/kep10.jpg
edge-album	one	date	photos/Árvíz/kep10.jpg
edge-album	one	name	photos/Árvíz/kep10.jpg
edge-album	one	size	photos/Árvíz/kep10.jpg
edge-album	one	reverse	photos/Árvíz/kep10.jpg
place	photos/B	a.jpg	1.0
place	photos/Árvíz	first.jpg	2.0
place	photos/B	kep10.jpg	3.0
place	photos/Árvíz	num4294967296.jpg	4.0
place	photos/Árvíz	num1.jpg	5.0
place	photos/B	same.jpg	6.0
place	photos/Árvíz	second.jpg	7.0
place	photos/Árvíz	Árvíz.jpg	8.0
place	photos/Árvíz	árvíz.jpg	9.0
place	photos/Árvíz	A.jpg	10.0
place	photos/Árvíz	a.jpg	11.0
place	photos/Árvíz	kep0002.jpg	12.0
place	photos/Árvíz	kep02.jpg	13.0
place	photos/Árvíz	kep2.jpg	14.0
place	photos/Árvíz	kep10.jpg	15.0
place	photos/Árvíz	num4294967297.jpg	16.0
casefold	date	photos/casefold/ﬁ.jpg;photos/casefold/fi.jpg;photos/casefold/ſ.jpg;photos/casefold/s.jpg;photos/casefold/ẞ.jpg;photos/casefold/ß.jpg;photos/casefold/sz.jpg;photos/casefold/μ.jpg;photos/casefold/µ.jpg;photos/casefold/σ.jpg;photos/casefold/ς.jpg
casefold	size	photos/casefold/ﬁ.jpg;photos/casefold/fi.jpg;photos/casefold/ſ.jpg;photos/casefold/s.jpg;photos/casefold/ẞ.jpg;photos/casefold/ß.jpg;photos/casefold/sz.jpg;photos/casefold/μ.jpg;photos/casefold/µ.jpg;photos/casefold/σ.jpg;photos/casefold/ς.jpg
casefold	color	photos/casefold/ﬁ.jpg;photos/casefold/fi.jpg;photos/casefold/ſ.jpg;photos/casefold/s.jpg;photos/casefold/ẞ.jpg;photos/casefold/ß.jpg;photos/casefold/sz.jpg;photos/casefold/μ.jpg;photos/casefold/µ.jpg;photos/casefold/σ.jpg;photos/casefold/ς.jpg
casefold	priority	photos/casefold/ﬁ.jpg;photos/casefold/fi.jpg;photos/casefold/ſ.jpg;photos/casefold/s.jpg;photos/casefold/ẞ.jpg;photos/casefold/ß.jpg;photos/casefold/sz.jpg;photos/casefold/μ.jpg;photos/casefold/µ.jpg;photos/casefold/σ.jpg;photos/casefold/ς.jpg
color-identity-mtime	photos/stale-mtime/middle.jpg;photos/stale-mtime/target.jpg
color-identity-size	photos/stale-size/middle.jpg;photos/stale-size/target.jpg
sentinel	~
"###;

fn rekord(
    mappa: &str,
    nev: &str,
    meret: u64,
    mtime_ns: i128,
    datum_kulcs: &str,
) -> KepSorrendRekord {
    KepSorrendRekord {
        mappa: mappa.to_string(),
        nev: nev.to_string(),
        meret,
        mtime_ns,
        datum_kulcs: datum_kulcs.to_string(),
    }
}

fn rekordok() -> Vec<KepSorrendRekord> {
    let mappa = "photos/Árvíz";
    vec![
        rekord(mappa, "kep10.jpg", 40, 20, "2020-01-02T00:00:00"),
        rekord(mappa, "kep2.jpg", 40, 21, "2020-01-02T00:00:00"),
        rekord(mappa, "kep02.jpg", 30, 22, "2020-01-02T00:00:00"),
        rekord(mappa, "kep0002.jpg", 40, 23, "2020-01-02T00:00:00"),
        rekord(
            mappa,
            "num4294967296.jpg",
            5,
            1_577_836_800_000_000_000,
            "2020-01-01T00:00:00",
        ),
        rekord(mappa, "num4294967297.jpg", 5, 24, "2020-01-03T00:00:00"),
        rekord(
            mappa,
            "num1.jpg",
            1,
            1_577_836_800_000_000_000,
            "2020-01-01T00:00:00",
        ),
        rekord(mappa, "árvíz.jpg", 7, 25, "2020-01-02T00:00:00"),
        rekord(mappa, "Árvíz.jpg", 7, 26, "2020-01-02T00:00:00"),
        rekord(mappa, "a.jpg", 9, 27, "2020-01-02T00:00:00"),
        rekord(mappa, "A.jpg", 9, 28, "2020-01-02T00:00:00"),
        rekord("photos/B", "same.jpg", 2, 31, "2020-01-01T00:00:00"),
        rekord("photos/B", "a.jpg", 2, 32, "2020-01-01T00:00:00"),
        rekord("photos/B", "kep10.jpg", 2, 33, "2020-01-01T00:00:00"),
        rekord(mappa, "second.jpg", 2, 34, "2020-01-01T00:00:00"),
        rekord(mappa, "first.jpg", 2, 35, "2020-01-01T00:00:00"),
    ]
}

fn szinek(rekordok: &[KepSorrendRekord]) -> BTreeMap<SzinAzonosito, Option<u8>> {
    let mut hues = BTreeMap::new();
    for kep in rekordok {
        let arnyalat = if kep.mappa.ends_with("/B") {
            match kep.nev.as_str() {
                "same.jpg" => Some(0),
                "a.jpg" => None,
                _ => Some(254),
            }
        } else {
            match kep.nev.as_str() {
                "kep10.jpg" | "kep2.jpg" => Some(80),
                "kep0002.jpg" => None,
                "num4294967296.jpg" => Some(254),
                "num4294967297.jpg" | "num1.jpg" => Some(0),
                "árvíz.jpg" | "Árvíz.jpg" => Some(7),
                "a.jpg" | "A.jpg" => Some(20),
                "second.jpg" | "first.jpg" => Some(1),
                _ => continue,
            }
        };
        hues.insert(
            (kep.mappa.clone(), kep.nev.clone(), kep.mtime_ns, kep.meret),
            arnyalat,
        );
    }
    hues
}

fn prioritasok(rekordok: &[KepSorrendRekord]) -> BTreeMap<(String, String), f64> {
    let mut helyek = BTreeMap::new();
    for kep in rekordok {
        let ertek = match kep.nev.as_str() {
            "kep10.jpg" if kep.mappa.ends_with("/B") => Some(9.0),
            "kep10.jpg" => Some(3.0),
            "kep2.jpg" => Some(3.0),
            "kep0002.jpg" => Some(1.0),
            "num4294967296.jpg" => Some(2.0),
            "árvíz.jpg" | "Árvíz.jpg" => Some(1.5),
            "a.jpg" | "A.jpg" => Some(4.0),
            "same.jpg" => Some(9.0),
            "second.jpg" | "first.jpg" => Some(1.0),
            _ => None,
        };
        if let Some(ertek) = ertek {
            helyek.insert((kep.mappa.clone(), kep.nev.clone()), ertek);
        }
    }
    helyek
}

fn utak<'a>(kepek: impl IntoIterator<Item = &'a KepSorrendRekord>) -> String {
    kepek
        .into_iter()
        .map(|kep| format!("{}/{}", kep.mappa, kep.nev))
        .collect::<Vec<_>>()
        .join(";")
}

fn oracle_tabla() -> String {
    let kepek = rekordok();
    let hues = szinek(&kepek);
    let helyek = prioritasok(&kepek);
    let mut sorok = Vec::new();

    for mod_ in MAPPA_RENDEZESI_MODOK {
        for visszafele in [false, true] {
            let rendezett = sort_folder_blocks(&kepek, Some(mod_), visszafele, &hues, &helyek);
            sorok.push(format!(
                "folder\t{mod_}\t{}\t{}",
                u8::from(visszafele),
                utak(rendezett)
            ));
        }
    }
    sorok.push(format!(
        "color-missing\t{}",
        u8::from(szin_adat_hiany(&kepek, &hues))
    ));
    let mut teljes_hues = hues.clone();
    teljes_hues.insert(
        ("photos/Árvíz".to_string(), "kep02.jpg".to_string(), 22, 30),
        Some(55),
    );
    sorok.push(format!(
        "color-missing-complete\t{}",
        u8::from(szin_adat_hiany(&kepek, &teljes_hues))
    ));
    for (cimke, mod_) in [
        ("unknown", Some("missing")),
        ("none", None),
        ("number", None),
    ] {
        let mod_ = coerce_sort_mode(mod_);
        let rendezett = sort_folder_blocks(&kepek, Some(mod_), false, &hues, &helyek);
        sorok.push(format!(
            "folder-invalid\t{cimke}\t{mod_}\t{}",
            utak(rendezett)
        ));
    }
    for (cimke, ertek) in [
        ("true", IranyErtek::Logikai(true)),
        ("false", IranyErtek::Logikai(false)),
        ("trimmed", IranyErtek::Szoveg(" TRUE ")),
        ("one-text", IranyErtek::Szoveg("1")),
        ("yes", IranyErtek::Szoveg("yes")),
        ("empty", IranyErtek::Szoveg("")),
        ("none", IranyErtek::Mas),
        ("one-number", IranyErtek::Szam(1.0)),
        ("zero-number", IranyErtek::Szam(0.0)),
        ("two-number", IranyErtek::Szam(2.0)),
        ("fraction-number", IranyErtek::Szam(1.5)),
        ("negative-number", IranyErtek::Szam(-1.0)),
        ("nan-number", IranyErtek::Szam(f64::NAN)),
        ("list", IranyErtek::Mas),
    ] {
        sorok.push(format!(
            "reverse-flag\t{cimke}\t{}",
            u8::from(coerce_reverse_flag(ertek))
        ));
    }

    for mod_ in ALBUM_RENDEZESI_MODOK {
        for csokkeno in [false, true] {
            let rendezett = sorted_album(&kepek, mod_, csokkeno).unwrap_or_default();
            sorok.push(format!(
                "album\t{mod_}\t{}\t{}",
                u8::from(csokkeno),
                utak(rendezett)
            ));
        }
    }
    sorok.push(if sorted_album(&kepek, "missing", false).is_err() {
        "album-invalid\tmissing\tValueError".to_string()
    } else {
        "album-invalid\tmissing\tno-error".to_string()
    });
    let ures_album: Vec<KepSorrendRekord> = Vec::new();
    sorok.push(format!(
        "album-invalid-empty\tmissing\t{}",
        sorted_album(&ures_album, "missing", false)
            .map(utak)
            .unwrap_or_else(|_| "ValueError".to_string())
    ));

    for nev in [
        "kep2.jpg",
        "kep10.jpg",
        "kep02.jpg",
        "kep0002.jpg",
        "num4294967296.jpg",
        "num4294967297.jpg",
        "num1.jpg",
        "Árvíz.jpg",
        "árvíz.jpg",
        "A.jpg",
        "a.jpg",
    ] {
        let kulcs = natural_name_key(nev)
            .into_iter()
            .map(|ertek| ertek.to_string())
            .collect::<Vec<_>>()
            .join(",");
        sorok.push(format!("natural-key\t{nev}\t{kulcs}"));
    }

    let ures: Vec<KepSorrendRekord> = Vec::new();
    for (cimke, minta) in [("empty", &ures[..]), ("one", &kepek[..1])] {
        for mod_ in MAPPA_RENDEZESI_MODOK {
            sorok.push(format!(
                "edge-folder\t{cimke}\t{mod_}\t{}",
                utak(sort_folder_blocks(minta, Some(mod_), false, &hues, &helyek))
            ));
        }
        for mod_ in ALBUM_RENDEZESI_MODOK {
            let rendezett = sorted_album(minta, mod_, false).unwrap_or_default();
            sorok.push(format!("edge-album\t{cimke}\t{mod_}\t{}", utak(rendezett)));
        }
    }

    let album = sorted_album(&kepek, "date", false).unwrap_or_default();
    let helyterkep = new_places(&album);
    for kep in album {
        let kulcs = (kep.mappa.clone(), kep.nev.clone());
        if let Some(hely) = helyterkep.get(&kulcs) {
            sorok.push(format!("place\t{}\t{}\t{hely:.1}", kulcs.0, kulcs.1));
        }
    }

    let casefold = casefold_rekordok();
    let casefold_hues = casefold_szinek(&casefold);
    let casefold_helyek = casefold_helyek(&casefold);
    for mod_ in ["date", "size", "color", "priority"] {
        let rendezett = sort_folder_blocks(
            &casefold,
            Some(mod_),
            false,
            &casefold_hues,
            &casefold_helyek,
        );
        sorok.push(format!("casefold\t{mod_}\t{}", utak(rendezett)));
    }
    sorok.extend(szin_azonosito_sorok());
    sorok.push(format!("sentinel\t{ROMLOTT_DATUM_KULCS}"));

    sorok.join("\n") + "\n"
}

fn casefold_rekordok() -> Vec<KepSorrendRekord> {
    [
        "sz.jpg", "ẞ.jpg", "ß.jpg", "μ.jpg", "µ.jpg", "σ.jpg", "ς.jpg", "ſ.jpg", "s.jpg", "ﬁ.jpg",
        "fi.jpg",
    ]
    .into_iter()
    .map(|nev| rekord("photos/casefold", nev, 10, 1, "2020-01-01T00:00:00"))
    .collect()
}

fn casefold_szinek(kepek: &[KepSorrendRekord]) -> BTreeMap<SzinAzonosito, Option<u8>> {
    kepek
        .iter()
        .map(|kep| {
            (
                (kep.mappa.clone(), kep.nev.clone(), kep.mtime_ns, kep.meret),
                Some(42),
            )
        })
        .collect()
}

fn casefold_helyek(kepek: &[KepSorrendRekord]) -> BTreeMap<(String, String), f64> {
    kepek
        .iter()
        .map(|kep| ((kep.mappa.clone(), kep.nev.clone()), 1.0))
        .collect()
}

fn szin_azonosito_sorok() -> Vec<String> {
    [("mtime", 10, 20, 10, 10), ("size", 20, 10, 10, 10)]
        .into_iter()
        .map(|(cimke, cel_meret, cel_mtime, regi_meret, regi_mtime)| {
            let mappa = format!("photos/stale-{cimke}");
            let kepek = vec![
                rekord(
                    &mappa,
                    "target.jpg",
                    cel_meret,
                    cel_mtime,
                    "2020-01-01T00:00:00",
                ),
                rekord(&mappa, "middle.jpg", 10, 30, "2020-01-01T00:00:00"),
            ];
            let hues = BTreeMap::from([
                (
                    (
                        mappa.clone(),
                        "target.jpg".to_string(),
                        regi_mtime,
                        regi_meret,
                    ),
                    Some(0),
                ),
                (
                    (
                        mappa.clone(),
                        "target.jpg".to_string(),
                        cel_mtime,
                        cel_meret,
                    ),
                    Some(200),
                ),
                ((mappa.clone(), "middle.jpg".to_string(), 30, 10), Some(100)),
            ]);
            let helyek = BTreeMap::new();
            let rendezett = sort_folder_blocks(&kepek, Some("color"), false, &hues, &helyek);
            format!("color-identity-{cimke}\t{}", utak(rendezett))
        })
        .collect()
}

#[test]
fn a_nev_masodlagos_kulcsa_picasapy_casefold_minden_erintett_modban() {
    let kepek = casefold_rekordok();
    let hues = casefold_szinek(&kepek);
    let helyek = casefold_helyek(&kepek);
    let elvart = [
        "photos/casefold/ﬁ.jpg",
        "photos/casefold/fi.jpg",
        "photos/casefold/ſ.jpg",
        "photos/casefold/s.jpg",
        "photos/casefold/ẞ.jpg",
        "photos/casefold/ß.jpg",
        "photos/casefold/sz.jpg",
        "photos/casefold/μ.jpg",
        "photos/casefold/µ.jpg",
        "photos/casefold/σ.jpg",
        "photos/casefold/ς.jpg",
    ];
    for mod_ in ["date", "size", "color", "priority"] {
        let rendezett = sort_folder_blocks(&kepek, Some(mod_), false, &hues, &helyek);
        let utak = rendezett
            .into_iter()
            .map(|kep| format!("{}/{}", kep.mappa, kep.nev))
            .collect::<Vec<_>>();
        assert_eq!(utak, elvart, "mód: {mod_}");
    }
}

#[test]
fn a_nan_kezi_hely_hianyzokent_a_100_pluszos_mappa_vegere_kerul() {
    let mut kepek = (0..128)
        .map(|index| {
            rekord(
                "photos/nan-large",
                &format!("k{index:03}.jpg"),
                1,
                1,
                "date",
            )
        })
        .collect::<Vec<_>>();
    kepek.push(rekord("photos/nan-large", "a-nan.jpg", 1, 1, "date"));
    let mut helyek = kepek
        .iter()
        .enumerate()
        .map(|(index, kep)| ((kep.mappa.clone(), kep.nev.clone()), (index + 1) as f64))
        .collect::<BTreeMap<_, _>>();
    helyek.insert(
        ("photos/nan-large".to_string(), "a-nan.jpg".to_string()),
        f64::NAN,
    );
    let rendezett = sort_folder_blocks(&kepek, Some("priority"), false, &BTreeMap::new(), &helyek);
    assert_eq!(rendezett.len(), 129);
    assert_eq!(
        rendezett.last().map(|kep| kep.nev.as_str()),
        Some("a-nan.jpg")
    );
}

#[test]
fn ures_album_ismeretlen_moddal_is_ures_listat_ad() {
    let kepek = Vec::new();
    assert!(matches!(
        sorted_album(&kepek, "missing", false),
        Ok(rendezett) if rendezett.is_empty()
    ));
}

#[test]
fn a_rendezesek_bajtra_egyeznek_a_picasapy_merettablaval() {
    assert_eq!(oracle_tabla().as_bytes(), EXPECTED.as_bytes());
}
