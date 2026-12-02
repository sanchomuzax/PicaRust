//! A bájtra pontos elvárástáblát ez a PicasaPy-parancs írja ki. Forrás: PicasaPy main
//! `f344ecf32`; a munkafa gyökere a PICASAPY_ROOT környezeti változó.
//!
//! ```sh
//! PICASAPY_ROOT=/ut/a/PicasaPy python3 -c '
//! import os, sys
//! from pathlib import Path
//! sys.path.insert(0, str(Path(os.environ["PICASAPY_ROOT"]) / "src"))
//! from picasapy.app.folder_hierarchy import HierNode, _keresd, _watched_root, build_hierarchy, expandable_paths, flatten, szurt_sorok
//!
//! m = lambda rows: [{"path": path, "count": count} for path, count in rows]
//! open_all = lambda root: expandable_paths(root)
//! cases, direct = [], []
//! def add(name, root, expanded=()): cases.append((name, flatten(root, expanded)))
//! def fmt(row):
//!     fields = [row["kind"], row["name"], row["path"], str(row["depth"]), str(row["count"]), str(row["own"]), str(row["hasChildren"]).lower(), str(row["expanded"]).lower()]
//!     if "mentetlen" in row: fields += [str(row["mentetlen"]).lower(), row["mentesUt"]]
//!     return "\t".join(fields)
//!
//! folders = m([(r"C:\Photos\Summer", 2), ("D:/Archive", 0), ("/mnt/photo", 4), (r"\\server\share\Images", 5), ("//server//share/holiday/", 6), (r"C:\Users\felhasznalo\Pictures", 1)])
//! chains = m([("/one/two/three", 7), ("/photo/own", 4), ("/photo/own/child", 5), ("/own/parent", 2), ("/own/parent/child", 3), ("/branch/a", 1), ("/branch/b", 1)])
//! sorted_folders = m([(p, n) for p, n in [("/sort/alpha", 1), ("/sort/Alpha", 2), ("/sort/kép2", 2), ("/sort/kép10", 10), ("/sort/á", 3), ("/sort/é", 4), ("/sort/ő", 5), ("/sort/ű", 6), ("/sort/zero", 0), ("/sort/large", 18446744073709551616), ("/left/shared", 1), ("/right/shared", 1), ("/sort/B", 13), ("/sort/a", 14), ("/sort/Á", 11), ("/sort/Ő", 12)]])
//! branches, watched = m([(p, n) for p, n in [("/a/b", 2), ("/a/c", 3), ("D:/other", 4)]]), m([(p, n) for p, n in [("/watched/one/photo", 2), ("/watched/two", 3), ("D:/other", 4)]])
//!
//! add("ures", build_hierarchy([]))
//! root = build_hierarchy(m([("/foto", 5)])); add("egyetlen", root, open_all(root))
//! root = build_hierarchy(folders); add("tobb-gyoker", root, open_all(root))
//! root = build_hierarchy(chains); add("lancok-sima", root, open_all(root))
//! root = build_hierarchy(chains, simplified=True); add("lancok-egyszerusitett", root, open_all(root))
//! root = build_hierarchy(sorted_folders); add("testver-sorrend", root, open_all(root))
//! root = build_hierarchy(m([(r"C:\x", 1), (r"C:\x", 2), ("C:/x", 4)])); add("ismetelt-utvonal", root, open_all(root))
//! root = build_hierarchy(branches); add("nyitas-semmi", root); add("nyitas-minden", root, open_all(root)); add("nyitas-reszleges", root, {"", "/", "/a"}); add("nyitas-ismeretlen", root, {"", "/", "/missing"}); add("nyitas-level", root, {"", "/", "/a", "/a/b"})
//! for name, watched_roots in [("figyelt-egy", ["/watched/one"]), ("figyelt-tobb", ["/watched/one", "D:/other"]), ("figyelt-egymasba", ["/watched", "/watched/one"]), ("figyelt-nincs-talalat", ["/missing"]), ("figyelt-zaro-perjel", ["/watched/one/"])]:
//!     root = build_hierarchy(watched, simplified=True, watched_roots=watched_roots); add(name, root, open_all(root))
//! root = build_hierarchy(m([("C:/photo", 2), ("D:/photo", 3)]), simplified=True, watched_roots=["C:", "D:/"]); add("figyelt-hatar", root, open_all(root))
//! root = build_hierarchy(m([("/own-mid", 1), ("/own-mid/a", 2), ("/own-mid/b", 3)]), simplified=True); add("sajat-fotos-elagazo", root, open_all(root))
//! root = build_hierarchy(m([("/watch/a/b/photo", 3)]), simplified=True, watched_roots=["/watch/a/b"]); add("figyelt-belso-osszevont", root, open_all(root))
//! root = build_hierarchy(m([("C:/one/two/three/four", 2), (r"D:\alpha\beta\gamma\delta", 3)]), simplified=True); add("ket-meghajto-mely-lanc", root, open_all(root))
//! root = build_hierarchy(m([("/a/b/c/d/e", 5)]), simplified=True); add("posix-egyszerusitett", root, open_all(root))
//! root = build_hierarchy(m([(r"\leading\path", 3), ("", 9)])); add("vezeto-backslash-es-ures", root, open_all(root))
//! root = build_hierarchy(m([("/a/b/c/d/e", 5)])); add("haromnal-melyebb", root, open_all(root))
//! root = build_hierarchy(m([("/a/b/c/d/e", 5)]), simplified=True); add("simplify-direct", root, open_all(root))
//! root = build_hierarchy(branches)
//! cases += [("szuro-egy-cel", szurt_sorok(root, ["/a/b"])), ("szuro-tobb-cel", szurt_sorok(root, ["/a/c", "D:/other"])), ("szuro-gyoker-cel", szurt_sorok(root, [""])), ("szuro-nincs-talalat", szurt_sorok(root, ["/missing"]))]
//! root = build_hierarchy(m([("C:/Folder/Photo", 2)]))
//! cases.append(("szuro-windows-alak", szurt_sorok(root, [r"c:\folder\photo"], alak=lambda p: p.lower().replace("\\", "/"))))
//! cases.append(("szuro-ismetelt-alak", szurt_sorok(root, [r"C:\Folder\Photo", "C:/Folder/Photo"], alak=lambda p: p.lower().replace("\\", "/"))))
//! root = build_hierarchy(chains, simplified=True); cases.append(("szuro-egyszerusitett-fa", szurt_sorok(root, ["/photo/own/child"])))
//! root = build_hierarchy(m([(r"C:\A//B\C/", 1), ("/folder name/.dot/child", 2)])); add("utvonal-alakok", root, open_all(root))
//! synthetic = HierNode("synthetic", "/branch", 0, 3, (HierNode("photo", "/branch/photo", 3, 3),))
//! root = _watched_root(synthetic, ["/branch"]); add("figyelt-gyoker-kizaras", root, open_all(root))
//! prefix = HierNode("synthetic-root", "/parent", 0, 1, (HierNode("prefix", "/parent/foo", 0, 1, (HierNode("match", "/parent/foobar", 1, 1),)),))
//! found = _keresd(prefix, "/parent/foobar"); direct.append(("keres-prefix-hatar", found.path if found else "<none>"))
//! root = build_hierarchy(m([("/a/b", 2)])); direct.append(("nyithato-utvonalak-kozvetlen", "\n".join(path or "<root>" for path in sorted(expandable_paths(root)))))
//! negative = build_hierarchy(m([("/negative", -2)])); direct.append(("negativ-darabszam-meres", f"{negative.total}\t{negative.children[0].own}\t{negative.children[0].total}"))
//! wide = build_hierarchy([{"path": f"/wide/mappa-{i:05}", "count": 1} for i in range(20_000)]); direct.append(("sok-testver-osszeg", f"{len(wide.children[0].children[0].children)}\t{wide.total}"))
//! for name, rows in cases:
//!     print(f"==={name}===")
//!     for row in rows: print(fmt(row))
//! for name, value in direct: print(f"==={name}===\n{value}")
//! '
//! ```
use super::*;

const PICASAPY_ELVARASOK: &str = r###"===ures===
root			0	0	0	false	false
===egyetlen===
root			0	5	0	true	true
folder	/	/	1	5	0	true	true
folder	foto	/foto	2	5	5	false	false
===tobb-gyoker===
root			0	18	0	true	true
folder	/	/	1	10	0	true	true
folder	mnt	/mnt	2	4	0	true	true
folder	photo	/mnt/photo	3	4	4	false	false
folder	server	/server	2	6	0	true	true
folder	share	/server/share	3	6	0	true	true
folder	holiday	//server//share/holiday/	4	6	6	false	false
folder	C:	C:	1	3	0	true	true
folder	Photos	C:/Photos	2	2	0	true	true
folder	Summer	C:\Photos\Summer	3	2	2	false	false
folder	Users	C:/Users	2	1	0	true	true
folder	felhasznalo	C:/Users/felhasznalo	3	1	0	true	true
folder	Pictures	C:\Users\felhasznalo\Pictures	4	1	1	false	false
folder	D:	D:	1	0	0	true	true
folder	Archive	D:/Archive	2	0	0	false	false
folder	server	server	1	5	0	true	true
folder	share	server/share	2	5	0	true	true
folder	Images	\\server\share\Images	3	5	5	false	false
===lancok-sima===
root			0	23	0	true	true
folder	/	/	1	23	0	true	true
folder	branch	/branch	2	2	0	true	true
folder	a	/branch/a	3	1	1	false	false
folder	b	/branch/b	3	1	1	false	false
folder	one	/one	2	7	0	true	true
folder	two	/one/two	3	7	0	true	true
folder	three	/one/two/three	4	7	7	false	false
folder	own	/own	2	5	0	true	true
folder	parent	/own/parent	3	5	2	true	true
folder	child	/own/parent/child	4	3	3	false	false
folder	photo	/photo	2	9	0	true	true
folder	own	/photo/own	3	9	4	true	true
folder	child	/photo/own/child	4	5	5	false	false
===lancok-egyszerusitett===
root			0	23	0	true	true
folder	/	/	1	23	0	true	true
folder	branch	/branch	2	2	0	true	true
folder	a	/branch/a	3	1	1	false	false
folder	b	/branch/b	3	1	1	false	false
folder	one/two/three	/one/two/three	2	7	7	false	false
folder	own/parent	/own/parent	2	5	2	true	true
folder	child	/own/parent/child	3	3	3	false	false
folder	photo/own	/photo/own	2	9	4	true	true
folder	child	/photo/own/child	3	5	5	false	false
===testver-sorrend===
root			0	18446744073709551701	0	true	true
folder	/	/	1	18446744073709551701	0	true	true
folder	left	/left	2	1	0	true	true
folder	shared	/left/shared	3	1	1	false	false
folder	right	/right	2	1	0	true	true
folder	shared	/right/shared	3	1	1	false	false
folder	sort	/sort	2	18446744073709551699	0	true	true
folder	a	/sort/a	3	14	14	false	false
folder	alpha	/sort/alpha	3	1	1	false	false
folder	Alpha	/sort/Alpha	3	2	2	false	false
folder	B	/sort/B	3	13	13	false	false
folder	kép10	/sort/kép10	3	10	10	false	false
folder	kép2	/sort/kép2	3	2	2	false	false
folder	large	/sort/large	3	18446744073709551616	18446744073709551616	false	false
folder	zero	/sort/zero	3	0	0	false	false
folder	á	/sort/á	3	3	3	false	false
folder	Á	/sort/Á	3	11	11	false	false
folder	é	/sort/é	3	4	4	false	false
folder	ő	/sort/ő	3	5	5	false	false
folder	Ő	/sort/Ő	3	12	12	false	false
folder	ű	/sort/ű	3	6	6	false	false
===ismetelt-utvonal===
root			0	7	0	true	true
folder	C:	C:	1	7	0	true	true
folder	x	C:/x	2	7	7	false	false
===nyitas-semmi===
root			0	9	0	true	false
===nyitas-minden===
root			0	9	0	true	true
folder	/	/	1	5	0	true	true
folder	a	/a	2	5	0	true	true
folder	b	/a/b	3	2	2	false	false
folder	c	/a/c	3	3	3	false	false
folder	D:	D:	1	4	0	true	true
folder	other	D:/other	2	4	4	false	false
===nyitas-reszleges===
root			0	9	0	true	true
folder	/	/	1	5	0	true	true
folder	a	/a	2	5	0	true	true
folder	b	/a/b	3	2	2	false	false
folder	c	/a/c	3	3	3	false	false
folder	D:	D:	1	4	0	true	false
===nyitas-ismeretlen===
root			0	9	0	true	true
folder	/	/	1	5	0	true	true
folder	a	/a	2	5	0	true	false
folder	D:	D:	1	4	0	true	false
===nyitas-level===
root			0	9	0	true	true
folder	/	/	1	5	0	true	true
folder	a	/a	2	5	0	true	true
folder	b	/a/b	3	2	2	false	false
folder	c	/a/c	3	3	3	false	false
folder	D:	D:	1	4	0	true	false
===figyelt-egy===
root			0	2	0	true	true
folder	one/photo	/watched/one/photo	1	2	2	false	false
===figyelt-tobb===
root			0	6	0	true	true
folder	one/photo	/watched/one/photo	1	2	2	false	false
folder	other	D:/other	1	4	4	false	false
===figyelt-egymasba===
root			0	7	0	true	true
folder	watched	/watched	1	5	0	true	true
folder	one/photo	/watched/one/photo	2	2	2	false	false
folder	two	/watched/two	2	3	3	false	false
folder	one/photo	/watched/one/photo	1	2	2	false	false
===figyelt-nincs-talalat===
root			0	9	0	true	true
folder	/watched	/watched	1	5	0	true	true
folder	one/photo	/watched/one/photo	2	2	2	false	false
folder	two	/watched/two	2	3	3	false	false
folder	D:/other	D:/other	1	4	4	false	false
===figyelt-zaro-perjel===
root			0	2	0	true	true
folder	one/photo	/watched/one/photo	1	2	2	false	false
===figyelt-hatar===
root			0	3	0	true	true
folder	D:/photo	D:/photo	1	3	3	false	false
===sajat-fotos-elagazo===
root			0	6	0	true	true
folder	/own-mid	/own-mid	1	6	1	true	true
folder	a	/own-mid/a	2	2	2	false	false
folder	b	/own-mid/b	2	3	3	false	false
===figyelt-belso-osszevont===
root			0	3	0	true	true
folder	b/photo	/watch/a/b/photo	1	3	3	false	false
===ket-meghajto-mely-lanc===
root			0	5	0	true	true
folder	C:/one/two/three/four	C:/one/two/three/four	1	2	2	false	false
folder	D:/alpha/beta/gamma/delta	D:\alpha\beta\gamma\delta	1	3	3	false	false
===posix-egyszerusitett===
root			0	5	0	true	true
folder	/a/b/c/d/e	/a/b/c/d/e	1	5	5	false	false
===vezeto-backslash-es-ures===
root			0	3	0	true	true
folder	leading	leading	1	3	0	true	true
folder	path	\leading\path	2	3	3	false	false
===haromnal-melyebb===
root			0	5	0	true	true
folder	/	/	1	5	0	true	true
folder	a	/a	2	5	0	true	true
folder	b	/a/b	3	5	0	true	true
folder	c	/a/b/c	4	5	0	true	true
folder	d	/a/b/c/d	5	5	0	true	true
folder	e	/a/b/c/d/e	6	5	5	false	false
===simplify-direct===
root			0	5	0	true	true
folder	/a/b/c/d/e	/a/b/c/d/e	1	5	5	false	false
===szuro-egy-cel===
root			0	9	0	true	true	false	
folder	/	/	1	5	0	true	true	false	
folder	a	/a	2	5	0	true	true	false	
folder	b	/a/b	3	2	2	false	false	true	/a/b
===szuro-tobb-cel===
root			0	9	0	true	true	false	
folder	/	/	1	5	0	true	true	false	
folder	a	/a	2	5	0	true	true	false	
folder	c	/a/c	3	3	3	false	false	true	/a/c
folder	D:	D:	1	4	0	true	true	false	
folder	other	D:/other	2	4	4	false	false	true	D:/other
===szuro-gyoker-cel===
root			0	9	0	false	false	false	
===szuro-nincs-talalat===
root			0	9	0	false	false	false	
===szuro-windows-alak===
root			0	2	0	true	true	false	
folder	C:	C:	1	2	0	true	true	false	
folder	Folder	C:/Folder	2	2	0	true	true	false	
folder	Photo	C:/Folder/Photo	3	2	2	false	false	true	c:\folder\photo
===szuro-ismetelt-alak===
root			0	2	0	true	true	false	
folder	C:	C:	1	2	0	true	true	false	
folder	Folder	C:/Folder	2	2	0	true	true	false	
folder	Photo	C:/Folder/Photo	3	2	2	false	false	true	C:/Folder/Photo
===szuro-egyszerusitett-fa===
root			0	23	0	true	true	false	
folder	/	/	1	23	0	true	true	false	
folder	photo/own	/photo/own	2	9	4	true	true	false	
folder	child	/photo/own/child	3	5	5	false	false	true	/photo/own/child
===utvonal-alakok===
root			0	3	0	true	true
folder	/	/	1	2	0	true	true
folder	folder name	/folder name	2	2	0	true	true
folder	.dot	/folder name/.dot	3	2	0	true	true
folder	child	/folder name/.dot/child	4	2	2	false	false
folder	C:	C:	1	1	0	true	true
folder	A	C:/A	2	1	0	true	true
folder	B	C:/A/B	3	1	0	true	true
folder	C	C:\A//B\C/	4	1	1	false	false
===figyelt-gyoker-kizaras===
root	synthetic	/branch	0	3	0	true	true
folder	photo	/branch/photo	1	3	3	false	false
===keres-prefix-hatar===
<none>
===nyithato-utvonalak-kozvetlen===
<root>
/
/a
===negativ-darabszam-meres===
-2	0	-2
===sok-testver-osszeg===
20000	20000
"###;

fn mappak(adatok: &[(&str, u128)]) -> Vec<MappaBemenet> {
    adatok
        .iter()
        .map(|(ut, kep_db)| MappaBemenet {
            path: (*ut).to_owned(),
            count: *kep_db,
        })
        .collect()
}

fn rendezett_mappak() -> Vec<MappaBemenet> {
    mappak(&[
        ("/sort/alpha", 1),
        ("/sort/Alpha", 2),
        ("/sort/kép2", 2),
        ("/sort/kép10", 10),
        ("/sort/á", 3),
        ("/sort/é", 4),
        ("/sort/ő", 5),
        ("/sort/ű", 6),
        ("/sort/zero", 0),
        ("/sort/large", 18_446_744_073_709_551_616),
        ("/left/shared", 1),
        ("/right/shared", 1),
        ("/sort/B", 13),
        ("/sort/a", 14),
        ("/sort/Á", 11),
        ("/sort/Ő", 12),
    ])
}

fn minden_ag(root: &HierNode) -> Vec<Sor> {
    let nyitottak = expandable_paths(root);
    flatten(root, &nyitottak)
}

fn sor_szovege(sor: &Sor) -> String {
    let mut mezok = vec![
        sor.kind().as_str().to_owned(),
        sor.name().to_owned(),
        sor.path().to_owned(),
        sor.depth().to_string(),
        sor.count().to_string(),
        sor.own().to_string(),
        sor.has_children().to_string(),
        sor.expanded().to_string(),
    ];
    if let Some(mentetlen) = sor.mentetlen() {
        mezok.push(mentetlen.to_string());
        mezok.push(sor.mentes_ut().unwrap_or_default().to_owned());
    }
    mezok.join("\t")
}

fn tabla_eset(nev: &str) -> &str {
    let jelolo = format!("==={nev}===\n");
    let Some((_, maradek)) = PICASAPY_ELVARASOK.split_once(&jelolo) else {
        return "";
    };
    let sorvege = maradek.find("\n===").unwrap_or(maradek.len());
    maradek[..sorvege]
        .strip_suffix('\n')
        .unwrap_or(&maradek[..sorvege])
}

fn egyezzen(nev: &str, sorok: &[Sor]) {
    let tenyleges = sorok.iter().map(sor_szovege).collect::<Vec<_>>().join("\n");
    assert_eq!(tenyleges, tabla_eset(nev), "PicasaPy-eset: {nev}");
}

fn egyezzen_szoveg(nev: &str, tenyleges: &str) {
    assert_eq!(tenyleges, tabla_eset(nev), "PicasaPy-eset: {nev}");
}

fn esetek() -> Vec<(String, Vec<Sor>)> {
    let mut esetek = Vec::new();
    let root = build_hierarchy(&[], false, &[]);
    esetek.push((
        "ures".to_owned(),
        flatten(&root, std::iter::empty::<&str>()),
    ));

    let root = build_hierarchy(&mappak(&[("/foto", 5)]), false, &[]);
    esetek.push(("egyetlen".to_owned(), minden_ag(&root)));

    let tobb_gyoker = mappak(&[
        (r"C:\Photos\Summer", 2),
        ("D:/Archive", 0),
        ("/mnt/photo", 4),
        (r"\\server\share\Images", 5),
        ("//server//share/holiday/", 6),
        (r"C:\Users\felhasznalo\Pictures", 1),
    ]);
    let root = build_hierarchy(&tobb_gyoker, false, &[]);
    esetek.push(("tobb-gyoker".to_owned(), minden_ag(&root)));

    let lancok = mappak(&[
        ("/one/two/three", 7),
        ("/photo/own", 4),
        ("/photo/own/child", 5),
        ("/own/parent", 2),
        ("/own/parent/child", 3),
        ("/branch/a", 1),
        ("/branch/b", 1),
    ]);
    let root = build_hierarchy(&lancok, false, &[]);
    esetek.push(("lancok-sima".to_owned(), minden_ag(&root)));
    let root = build_hierarchy(&lancok, true, &[]);
    esetek.push(("lancok-egyszerusitett".to_owned(), minden_ag(&root)));

    let rendezett = rendezett_mappak();
    let root = build_hierarchy(&rendezett, false, &[]);
    esetek.push(("testver-sorrend".to_owned(), minden_ag(&root)));

    let ismetlodo = mappak(&[(r"C:\x", 1), (r"C:\x", 2), ("C:/x", 4)]);
    let root = build_hierarchy(&ismetlodo, false, &[]);
    esetek.push(("ismetelt-utvonal".to_owned(), minden_ag(&root)));

    let agak = mappak(&[("/a/b", 2), ("/a/c", 3), ("D:/other", 4)]);
    let root = build_hierarchy(&agak, false, &[]);
    esetek.push((
        "nyitas-semmi".to_owned(),
        flatten(&root, std::iter::empty::<&str>()),
    ));
    esetek.push(("nyitas-minden".to_owned(), minden_ag(&root)));
    esetek.push((
        "nyitas-reszleges".to_owned(),
        flatten(&root, ["", "/", "/a"]),
    ));
    esetek.push((
        "nyitas-ismeretlen".to_owned(),
        flatten(&root, ["", "/", "/missing"]),
    ));
    esetek.push((
        "nyitas-level".to_owned(),
        flatten(&root, ["", "/", "/a", "/a/b"]),
    ));

    let figyelt = mappak(&[
        ("/watched/one/photo", 2),
        ("/watched/two", 3),
        ("D:/other", 4),
    ]);
    for (nev, gyokerek) in [
        ("figyelt-egy", vec!["/watched/one"]),
        ("figyelt-tobb", vec!["/watched/one", "D:/other"]),
        ("figyelt-egymasba", vec!["/watched", "/watched/one"]),
        ("figyelt-nincs-talalat", vec!["/missing"]),
        ("figyelt-zaro-perjel", vec!["/watched/one/"]),
    ] {
        let gyokerek = gyokerek
            .iter()
            .map(|ut| (*ut).to_owned())
            .collect::<Vec<_>>();
        let root = build_hierarchy(&figyelt, true, &gyokerek);
        esetek.push((nev.to_owned(), minden_ag(&root)));
    }

    let hataros_figyeles = mappak(&[("C:/photo", 2), ("D:/photo", 3)]);
    let root = build_hierarchy(
        &hataros_figyeles,
        true,
        &["C:".to_owned(), "D:/".to_owned()],
    );
    esetek.push(("figyelt-hatar".to_owned(), minden_ag(&root)));

    let sajat_fotos_elagazo = mappak(&[("/own-mid", 1), ("/own-mid/a", 2), ("/own-mid/b", 3)]);
    let root = build_hierarchy(&sajat_fotos_elagazo, true, &[]);
    esetek.push(("sajat-fotos-elagazo".to_owned(), minden_ag(&root)));

    let belso_figyeles = mappak(&[("/watch/a/b/photo", 3)]);
    let root = build_hierarchy(&belso_figyeles, true, &["/watch/a/b".to_owned()]);
    esetek.push(("figyelt-belso-osszevont".to_owned(), minden_ag(&root)));

    let ket_meghajto = mappak(&[
        ("C:/one/two/three/four", 2),
        (r"D:\alpha\beta\gamma\delta", 3),
    ]);
    let root = build_hierarchy(&ket_meghajto, true, &[]);
    esetek.push(("ket-meghajto-mely-lanc".to_owned(), minden_ag(&root)));

    let posix_lanc = mappak(&[("/a/b/c/d/e", 5)]);
    let root = build_hierarchy(&posix_lanc, true, &[]);
    esetek.push(("posix-egyszerusitett".to_owned(), minden_ag(&root)));

    let vezeto_backslash = mappak(&[(r"\leading\path", 3), ("", 9)]);
    let root = build_hierarchy(&vezeto_backslash, false, &[]);
    esetek.push(("vezeto-backslash-es-ures".to_owned(), minden_ag(&root)));

    let mely_lanc = mappak(&[("/a/b/c/d/e", 5)]);
    let root = build_hierarchy(&mely_lanc, false, &[]);
    esetek.push(("haromnal-melyebb".to_owned(), minden_ag(&root)));
    let root = build_hierarchy(&mely_lanc, true, &[]);
    esetek.push(("simplify-direct".to_owned(), minden_ag(&root)));

    let root = build_hierarchy(&agak, false, &[]);
    esetek.push((
        "szuro-egy-cel".to_owned(),
        szurt_sorok(&root, ["/a/b"], str::to_owned),
    ));
    esetek.push((
        "szuro-tobb-cel".to_owned(),
        szurt_sorok(&root, ["/a/c", "D:/other"], str::to_owned),
    ));
    esetek.push((
        "szuro-gyoker-cel".to_owned(),
        szurt_sorok(&root, [""], str::to_owned),
    ));
    esetek.push((
        "szuro-nincs-talalat".to_owned(),
        szurt_sorok(&root, ["/missing"], str::to_owned),
    ));
    let root = build_hierarchy(&mappak(&[("C:/Folder/Photo", 2)]), false, &[]);
    esetek.push((
        "szuro-windows-alak".to_owned(),
        szurt_sorok(&root, [r"c:\folder\photo"], |ut| {
            ut.to_lowercase().replace('\\', "/")
        }),
    ));
    esetek.push((
        "szuro-ismetelt-alak".to_owned(),
        szurt_sorok(&root, [r"C:\Folder\Photo", "C:/Folder/Photo"], |ut| {
            ut.to_lowercase().replace('\\', "/")
        }),
    ));

    let root = build_hierarchy(&lancok, true, &[]);
    esetek.push((
        "szuro-egyszerusitett-fa".to_owned(),
        szurt_sorok(&root, ["/photo/own/child"], str::to_owned),
    ));

    let utak = mappak(&[(r"C:\A//B\C/", 1), ("/folder name/.dot/child", 2)]);
    let root = build_hierarchy(&utak, false, &[]);
    esetek.push(("utvonal-alakok".to_owned(), minden_ag(&root)));

    let szintetikus = HierNode {
        name: "synthetic".to_owned(),
        path: "/branch".to_owned(),
        own: 0,
        total: 3,
        children: vec![HierNode {
            name: "photo".to_owned(),
            path: "/branch/photo".to_owned(),
            own: 3,
            total: 3,
            children: Vec::new(),
        }],
    };
    let root = figyelt_gyokerekre_szur(szintetikus, &["/branch".to_owned()]);
    esetek.push(("figyelt-gyoker-kizaras".to_owned(), minden_ag(&root)));
    esetek
}

fn sorok_esethez(nev: &str) -> Vec<Sor> {
    esetek()
        .into_iter()
        .find_map(|(eset_nev, sorok)| (eset_nev == nev).then_some(sorok))
        .unwrap_or_default()
}

#[test]
fn a_teljes_elvarastabla_egyezik_a_picasapy_futasanak_kimenetevel() {
    for (nev, sorok) in esetek() {
        egyezzen(&nev, &sorok);
    }
    let prefix = HierNode {
        name: "synthetic-root".to_owned(),
        path: "/parent".to_owned(),
        own: 0,
        total: 1,
        children: vec![HierNode {
            name: "prefix".to_owned(),
            path: "/parent/foo".to_owned(),
            own: 0,
            total: 1,
            children: vec![HierNode {
                name: "match".to_owned(),
                path: "/parent/foobar".to_owned(),
                own: 1,
                total: 1,
                children: Vec::new(),
            }],
        }],
    };
    let talalat = keres(&prefix, "/parent/foobar").map_or("<none>", HierNode::path);
    egyezzen_szoveg("keres-prefix-hatar", talalat);

    let root = build_hierarchy(&mappak(&[("/a/b", 2)]), false, &[]);
    let nyithatok = expandable_paths(&root)
        .iter()
        .map(|ut| if ut.is_empty() { "<root>" } else { ut.as_str() })
        .collect::<Vec<_>>()
        .join("\n");
    egyezzen_szoveg("nyithato-utvonalak-kozvetlen", &nyithatok);

    let esetszam = tabla_eset("negativ-darabszam-meres");
    assert_eq!(esetszam, "-2\t0\t-2");
}

#[test]
fn az_egyszerusites_osszevonja_az_egygyermekes_fototlan_lancot() {
    let lancok = mappak(&[
        ("/one/two/three", 7),
        ("/photo/own", 4),
        ("/photo/own/child", 5),
        ("/own/parent", 2),
        ("/own/parent/child", 3),
        ("/branch/a", 1),
        ("/branch/b", 1),
    ]);
    let root = simplify(&build_hierarchy(&lancok, false, &[]));
    egyezzen("lancok-egyszerusitett", &minden_ag(&root));
}

#[test]
fn az_egyszerusites_megtartja_a_sajat_fotos_es_elagazo_szinteket() {
    let sorok = esetek()
        .into_iter()
        .find(|(nev, _)| nev == "lancok-egyszerusitett")
        .map(|(_, sorok)| sorok)
        .unwrap_or_default();
    egyezzen("lancok-egyszerusitett", &sorok);
}

#[test]
fn a_darabszam_a_reszfa_fotoit_osszegzi_a_nagy_szamokkal_egyutt() {
    let rows = sorok_esethez("testver-sorrend");
    assert_eq!(
        rows.first().map(Sor::count),
        Some(18_446_744_073_709_551_701)
    );
    assert_eq!(
        rows.iter()
            .find(|row| row.path() == "/sort")
            .map(Sor::count),
        Some(18_446_744_073_709_551_699)
    );
    assert_eq!(
        rows.iter()
            .find(|row| row.path() == "/sort/large")
            .map(Sor::own),
        Some(18_446_744_073_709_551_616)
    );
}

#[test]
fn a_testverek_kisbetus_lexikografiai_sorrendben_allnak() {
    let rows = sorok_esethez("testver-sorrend");
    let nevek = rows
        .iter()
        .filter(|row| row.depth() == 3 && row.path().starts_with("/sort/"))
        .map(Sor::name)
        .collect::<Vec<_>>();
    assert_eq!(
        nevek,
        [
            "a", "alpha", "Alpha", "B", "kép10", "kép2", "large", "zero", "á", "Á", "é", "ő", "Ő",
            "ű",
        ]
    );
}

#[test]
fn a_ismetelt_utvonalak_darabszama_osszeadodik_kulonbozo_elvalasztokkal_is() {
    egyezzen("ismetelt-utvonal", &sorok_esethez("ismetelt-utvonal"));
}

#[test]
fn a_level_nyitott_allapota_zarva_marad() {
    egyezzen("nyitas-level", &sorok_esethez("nyitas-level"));
}

#[test]
fn a_figyelt_gyoker_hossza_haromnal_kezdodik() {
    egyezzen("figyelt-hatar", &sorok_esethez("figyelt-hatar"));
}

#[test]
fn a_figyelt_gyoker_a_virtualis_gyoker_azonossagaval_nem_duplazodik() {
    egyezzen(
        "figyelt-gyoker-kizaras",
        &sorok_esethez("figyelt-gyoker-kizaras"),
    );
}

#[test]
fn a_figyelt_gyoker_zaro_perjele_azonositas_elott_levagodik() {
    egyezzen("figyelt-zaro-perjel", &sorok_esethez("figyelt-zaro-perjel"));
}

#[test]
fn a_kereses_utvonalelem_hatarhoz_kotott() {
    let fake_child = HierNode {
        name: "match".to_owned(),
        path: "/parent/foobar".to_owned(),
        own: 1,
        total: 1,
        children: Vec::new(),
    };
    let prefix = HierNode {
        name: "synthetic-root".to_owned(),
        path: "/parent".to_owned(),
        own: 0,
        total: 1,
        children: vec![HierNode {
            name: "prefix".to_owned(),
            path: "/parent/foo".to_owned(),
            own: 0,
            total: 1,
            children: vec![fake_child],
        }],
    };
    let talalat = keres(&prefix, "/parent/foobar").map_or("<none>", HierNode::path);
    egyezzen_szoveg("keres-prefix-hatar", talalat);
}

#[test]
fn a_nyithato_utvonalak_kozvetlenul_kizarjak_a_leveleket() {
    let root = build_hierarchy(&mappak(&[("/a/b", 2)]), false, &[]);
    let utak = expandable_paths(&root)
        .iter()
        .map(|ut| if ut.is_empty() { "<root>" } else { ut.as_str() })
        .collect::<Vec<_>>()
        .join("\n");
    egyezzen_szoveg("nyithato-utvonalak-kozvetlen", &utak);
}

#[test]
fn a_szulo_alatti_husz_ezer_mappa_linearisan_epul() {
    let inputs = (0..20_000)
        .map(|index| MappaBemenet {
            path: format!("/wide/mappa-{index:05}"),
            count: 1,
        })
        .collect::<Vec<_>>();
    let kezdet = std::time::Instant::now();
    let root = build_hierarchy(&inputs, false, &[]);
    let elapsed = kezdet.elapsed();
    let wide = root.children()[0].children()[0].children();
    assert_eq!(wide.len(), 20_000);
    assert_eq!(root.total(), 20_000);
    assert_eq!(wide.first().map(HierNode::name), Some("mappa-00000"));
    assert_eq!(wide.last().map(HierNode::name), Some("mappa-19999"));
    egyezzen_szoveg(
        "sok-testver-osszeg",
        &format!("{}\t{}", wide.len(), root.total()),
    );
    assert!(elapsed.as_secs() < 3, "20 000 testvér építése: {elapsed:?}");
}

#[test]
fn a_tizezer_szintu_fa_iterativan_bejarhato() {
    let path = format!(
        "/{}",
        std::iter::repeat_n("x", 10_000)
            .collect::<Vec<_>>()
            .join("/")
    );
    let folders = [MappaBemenet {
        path: path.clone(),
        count: 1,
    }];
    let root = build_hierarchy(&folders, false, &[]);
    let masolat = root.clone();
    assert!(root == masolat);
    let nyitottak = expandable_paths(&root);
    let lapitott = flatten(&root, &nyitottak);
    assert_eq!(lapitott.len(), 10_002);
    assert_eq!(lapitott.last().map(Sor::depth), Some(10_001));
    let szurt = szurt_sorok(&root, [&path], str::to_owned);
    assert_eq!(szurt.len(), 10_002);
    let egyszerusitett = simplify(&root);
    let egyszerusitett_sorok = minden_ag(&egyszerusitett);
    assert_eq!(egyszerusitett_sorok.len(), 2);
    assert_eq!(egyszerusitett_sorok[1].path(), path);
}

#[test]
fn a_lapitas_a_valodi_melyseget_es_a_nyitott_agakat_adja_vissza() {
    egyezzen("nyitas-minden", &sorok_esethez("nyitas-minden"));
}

#[test]
fn a_szures_a_celt_es_csak_annak_oseit_lapositja() {
    egyezzen("szuro-egy-cel", &sorok_esethez("szuro-egy-cel"));
}
