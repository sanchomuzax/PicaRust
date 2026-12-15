# PicasaPy-referenciaképek

A mappák a PicasaPy felületéről, `QT_QPA_PLATFORM=offscreen` módban mentett képeket
tartalmaznak. A Python 3.12-es mérőkörnyezethez a PicasaPy `src` könyvtára kerüljön a
`PYTHONPATH`-ra. Új referencia a `crates/pr-app/referencia/<készlet>/` alá kerüljön;
ne a gitből kizárt `.meres/` vagy `.tmp/` mappába. A minta-fotókat
a mérőszkriptek állítják elő, vagy a már verziózott PicaRust mintaképtárból másolják;
eredeti Picasa-grafika és eredeti fotó nincs a referenciák között.

| Készlet | Előállító | PicasaPy-állapot és méret |
| --- | --- | --- |
| `picasapy-atvetel` | Korábban rögzített PicasaPy offscreen kimenet; a referenciák újragenerálásához külön képmentő még nincs. | A magyar PicasaPy felület induláskori átvételi ajánlata 1000x680-as főablakból, valamint a Picasa-adatmappa párbeszéd 620x410-es képe. A Rust-próba az ajánlat 480x420-as ablakrészét hasonlítja. |
| `395` | `tests/megnyitas_ezzel_kep_picasapy.py almenu .tmp/megnyitas-ezzel` | Magyar felület, 1000x680; kép helyi menüje és nyitott Társítás almenüje. A gyökérmenü és az almenü külön kivágásai 280x583 és 202x121. Szintetikus képtár és három XDG-társítás. |
| `picasapy-diavetites` | `tests/diavetites_kep_picasapy.py` | Magyar felület, 1000x680; első dia szüneteltetve, fájlnév-felirat, valamint az utolsó dia szüneteltetve. Három szintetikus kép. |
| `picasapy-diavetites-hibas` | `tests/diavetites_kep_picasapy.py --hibas` | Magyar felület, 1000x680; a második dia dekódolási hibája után megállított vetítés. Szintetikus, hibás második kép. |
| `picasapy-elso-inditas` | `tests/elso_inditas_kep_picasapy.py` | Magyar felület és Open Sans, 1000x680; tiszta első indítás, széles keresési kör és korábbi telepítés migrálása. |
| `picasapy-elvalaszto` | `tests/racs_kep_picasapy.py --splitter-measure --munka .tmp/picasapy-elvalaszto` | Magyar főablak, 1000x680; a bal hasáb elválasztója nyugalmi, rámutatott és lenyomott állapotban. A mért kivágás 6x511 képpont, a geometria külön szövegfájlban van. |
| `picasapy-fejlec` | `tests/racs_fejlec_kep_picasapy.py --munka .tmp/picasapy-fejlec` | Magyar főablak, 1000x680; a `none` feliratmód, nyári album leírással és csillagozott fotóval. A képtár a rácsmérő szintetikus mintája. |
| `picasapy-hibasav` | `tests/szinindex_sav_picasapy.py --hibasav --szelesseg 1000 --munka .tmp/picasapy-hibasav`, majd ismét `--szelesseg 1280` | 1000x680 és 1280x680 teljes PicasaPy-kép a piros hibaállapotról, valamint geometriai mérés. A `geometria.txt` a borostyán tájékoztató és a piros hibaállapot dobozát méri; a PNG-kből a teszt csak a szöveg nélküli felső kitöltést veti össze. A hiba ugyanaz a `.picasa.ini` üzenet, amelyet a Rust-próba használ; a sáv 542x41 px. 65 szintetikus piros kép. |
| `picasapy-keptalca-445` | `tests/keptalca_muveletsor_picasapy.py` | Magyar főablak, 1200x680 és 670x680; üres és kijelölt kép, a tálca gombjai, menüje és eszköztippjei. A képtár a rácsmérő szintetikus mintája. |
| `picasapy-keresesi-opciok` | `tests/keresesi_opciok_picasapy.py` | Magyar főablak, 1000x680 és 1280x680; üres kereső, beírt `tenger` keresés, nyitott és zárt szűrőlista, arc- és duplikátumszűrő. Szintetikus képtár. |
| `picasapy-kizart` | `tests/kizart_mappa_kep_picasapy.py --munka .tmp/picasapy-kizart` | Magyar főablak, 1000x680; ugyanaz a képtár kizárt mappa nélkül (`elotte`) és a kizárással (`kizart`). Szintetikus képek. A leltár `kizart` neve erre a készletre utal, nem külön készletre. |
| `picasapy-mappakezelo` | `tests/mappakezelo_kep_picasapy.py` | Magyar Mappakezelő párbeszéd, 550x450; a fa sora, majd a figyelt mappák sora kijelölve. Szintetikus útvonalak és képtár. |
| `picasapy-menu460` | `tests/menusor_460_kep_picasapy.py --munka .tmp/picasapy-menu460` | Magyar főablak, 1000x680; nyitott Fájl főmenü és Keresés almenü. A képtár a rácsmérő szintetikus mintája. |
| `picasapy-racs` | `tests/racs_kep_picasapy.py --munka .tmp/picasapy-racs` | Magyar főablak, 1000x680; mind az öt bélyegfelirat-mód (`none`, `filename`, `caption`, `tags`, `resolution`). A teljes ablak mellett a rács 770x565, belseje 722x459, az alsó sáv alatti terület 1000x651. Hét szintetikus fotó és a tesztnek fenntartott metaadatminták. |
| `picasapy-szinindex` | `tests/szinindex_sav_picasapy.py --munka .tmp/picasapy-szinindex` | Magyar főablak, 1000x680; 65 szintetikus piros képre indított `color:red` keresés. A hibasáv kivágása 651x63. |
| `picasapy-talca` | `tests/talca_csuszka_picasapy.py` | Magyar főablak, 1000x680; 72, 144 és 256 képpontos bélyegméret, valamint lenyomott csúszkafogantyú. A csúszka viselkedése a `viselkedes.txt` fájlban is szerepel. |
| `picasapy-toolbar` | `tests/mappalista_kep_picasapy.py fa .tmp/picasapy-toolbar` és `lapos .tmp/picasapy-toolbar` | Magyar főablak, 1000x680; lapos és fanézet. A teljes ablak mellett a bal hasáb 230x511 képpontos, a mappák területe 230x383 képpontos kivágás. |

A képernyőképek mellett tárolt geometria- és viselkedésfájlok a PicasaPy mérők
kimenetei, nem Rust-oldali képek. A mérőszkriptek alapértelmezett kimenete a táblázat
szerinti verziózott készlet; egyedi kimenetet is a `crates/pr-app/referencia/` alá írj.
