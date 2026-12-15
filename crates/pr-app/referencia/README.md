# PicasaPy-referenciák

| készlet | tartalom | előállítás |
|---|---|---|
| `allapotsor-roviditett` | A 14 px-es kék állapotsor 1920, 960 és 680 px-es ablaknál. | `QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software PYTHONPATH=<PicasaPy>/src python3 crates/pr-app/tests/allapotsor_picasapy.py --picasapy <PicasaPy> --munka .tmp/allapotsor-picasapy --kimenet crates/pr-app/referencia/allapotsor-roviditett` |
| `picasapy-megnyitas-ezzel` | Linux, 1000x680, kép helyi menüje nyitott Társítás almenüvel; a gyökérmenü és az almenü külön kivágása | `QT_QPA_PLATFORM=offscreen PICASAPY_ROOT="$PICASAPY_ROOT" "$PICASAPY_ROOT/.venv/bin/python" crates/pr-app/tests/megnyitas_ezzel_kep_picasapy.py almenu .tmp/meres_munka crates/pr-app/referencia/picasapy-megnyitas-ezzel` |
| `picasapy-atvetel` | Korábban rögzített PicasaPy offscreen kimenet; a referenciák újragenerálásához külön képmentő még nincs. | A magyar PicasaPy felület induláskori átvételi ajánlata 1000x680-as főablakból, valamint a Picasa-adatmappa párbeszéd 620x410-es képe. A Rust-próba az ajánlat 480x420-as ablakrészét hasonlítja. |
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


A mérőteszt a repóban rögzített képeket kötelező referenciaként olvassa. Ha bármelyik hiányzik, a teszt hibával áll meg.
