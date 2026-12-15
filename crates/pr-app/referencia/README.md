# PicasaPy-referenciák

A PicaRust felületi összevető tesztjeinek offscreen PicasaPy-referenciaképei (Open Sans betűvel, magyar felülettel).

| készlet | tartalom | előállítás |
|---|---|---|
| `allapotsor-roviditett` | A 14 px-es kék állapotsor 1920, 960 és 680 px-es ablaknál. | `QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software PYTHONPATH=<PicasaPy>/src python3 crates/pr-app/tests/allapotsor_picasapy.py --picasapy <PicasaPy> --munka .tmp/allapotsor-picasapy --kimenet crates/pr-app/referencia/allapotsor-roviditett` |
| `picasapy-racs-unread/` | 1000x680-as PicasaPy-kép, a `megse-mappa` olvasatlan, a `masik-mappa` kijelölt állapotával. | `racs_kep_picasapy.py --olvasatlan-mappa` |
| `picasapy-allapotsor` | `picasapy-kollazs-varakozas-sav.png` | `PICASAPY_ROOT=/ut/a/picasapy python3 crates/pr-app/tests/allapotsor_meres.py --kep-kimenet crates/pr-app/referencia/picasapy-allapotsor` |
| `mappakezelo-kizaras-utan-picasapy.png` | A főablak oldalsávja a Mappakezelőben kizárt mappa után (#488); egyetlen kép, külön mappa nélkül. | `crates/pr-app/tests/mappakezelo_kizaras_utan_picasapy.py`, a kapcsolók a szkript fejlécében |
| `picasapy-megnyitas-ezzel` | Linux, 1000x680, kép helyi menüje nyitott Társítás almenüvel; a gyökérmenü és az almenü külön kivágása | `QT_QPA_PLATFORM=offscreen PICASAPY_ROOT="$PICASAPY_ROOT" "$PICASAPY_ROOT/.venv/bin/python" crates/pr-app/tests/megnyitas_ezzel_kep_picasapy.py almenu .tmp/meres_munka crates/pr-app/referencia/picasapy-megnyitas-ezzel` |
| `megnyitas-ezzel-billentyu` | A Tab-bal fókuszba tett PicasaPy Mégse gomb, 57x29 px; a natív stílus nélküli gombon nincs látható fókuszkeret | `PICASAPY_ROOT=<PicasaPy> PYTEST_HELY=<pytest-csomag útvonala> QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software <PicasaPy>/.venv/bin/python crates/pr-app/tests/megnyitas_ezzel_billentyu_picasapy.py --munka .tmp/491-meres --kimenet crates/pr-app/referencia/megnyitas-ezzel-billentyu` |
| `picasapy-atvetel` | A magyar PicasaPy felület induláskori átvételi ajánlata 1000x680-as főablakból, valamint a Picasa-adatmappa párbeszéd 620x410-es képe. A Rust-próba az ajánlat 480x420-as ablakrészét hasonlítja. | A képek a #496 előtti PicasaPy offscreen mérésből valók; a képmentő szkript nem maradt meg, ezért ez a készlet jelenleg nem állítható elő újra. |
| `picasapy-diavetites` | Magyar felület, 1000x680; első dia szüneteltetve, fájlnév-felirat, valamint az utolsó dia szüneteltetve. Három szintetikus kép. | `crates/pr-app/tests/diavetites_kep_picasapy.py --munka .tmp/picasapy-diavetites --kimenet crates/pr-app/referencia/picasapy-diavetites` |
| `picasapy-diavetites-hibas` | Magyar felület, 1000x680; a második dia dekódolási hibája után megállított vetítés. Szintetikus, hibás második kép. | `crates/pr-app/tests/diavetites_kep_picasapy.py --hibas --munka .tmp/picasapy-diavetites-hibas --kimenet crates/pr-app/referencia/picasapy-diavetites-hibas` |
| `picasapy-elso-inditas` | Magyar felület és Open Sans, 1000x680; tiszta első indítás, széles keresési kör és korábbi telepítés migrálása. | `crates/pr-app/tests/elso_inditas_kep_picasapy.py .tmp/picasapy-elso-inditas crates/pr-app/referencia/picasapy-elso-inditas` |
| `picasapy-elvalaszto` | Magyar főablak, 1000x680; a bal hasáb elválasztója nyugalmi, rámutatott és lenyomott állapotban. A mért kivágás 6x511 képpont, a geometria külön szövegfájlban van. | `crates/pr-app/tests/racs_kep_picasapy.py --splitter-measure --munka .tmp/picasapy-elvalaszto` |
| `picasapy-fejlec` | Magyar főablak, 1000x680; a `none` feliratmód, nyári album leírással és csillagozott fotóval. A képtár a rácsmérő szintetikus mintája. | `crates/pr-app/tests/racs_fejlec_kep_picasapy.py --munka .tmp/picasapy-fejlec` |
| `picasapy-hibasav` | 1000x680 és 1280x680 teljes PicasaPy-kép a piros hibaállapotról, valamint geometriai mérés. A `geometria.txt` a borostyán tájékoztató és a piros hibaállapot dobozát méri; a PNG-kből a teszt csak a szöveg nélküli felső kitöltést veti össze. A hiba ugyanaz a `.picasa.ini` üzenet, amelyet a Rust-próba használ; a sáv 542x41 px. 65 szintetikus piros kép. | `crates/pr-app/tests/szinindex_sav_picasapy.py --hibasav --szelesseg 1000 --munka .tmp/picasapy-hibasav`, majd ismét `--szelesseg 1280` |
| `picasapy-keptalca-445` | Magyar főablak, 1200x680 és 670x680; üres és kijelölt kép, a tálca gombjai, menüje és eszköztippjei. A képtár a rácsmérő szintetikus mintája. | `crates/pr-app/tests/keptalca_muveletsor_picasapy.py --munka .tmp/picasapy-keptalca-445 --kimenet crates/pr-app/referencia/picasapy-keptalca-445` |
| `picasapy-keresesi-opciok` | Magyar főablak, 1000x680 és 1280x680; üres kereső, beírt `tenger` keresés, nyitott és zárt szűrőlista, arc- és duplikátumszűrő. Szintetikus képtár. | `crates/pr-app/tests/keresesi_opciok_picasapy.py --munka .tmp/picasapy-keresesi-opciok --kimenet crates/pr-app/referencia/picasapy-keresesi-opciok` |
| `picasapy-kizart` | Magyar főablak, 1000x680; ugyanaz a képtár kizárt mappa nélkül (`elotte`) és a kizárással (`kizart`). Szintetikus képek. | `crates/pr-app/tests/kizart_mappa_kep_picasapy.py --munka .tmp/picasapy-kizart` |
| `picasapy-mappakezelo` | Magyar Mappakezelő párbeszéd, 550x450; a fa sora, majd a figyelt mappák sora kijelölve. Szintetikus útvonalak és képtár. | `crates/pr-app/tests/mappakezelo_kep_picasapy.py --kimenet crates/pr-app/referencia/picasapy-mappakezelo` |
| `picasapy-menu460` | Magyar főablak, 1000x680; nyitott Fájl főmenü és Keresés almenü. A képtár a rácsmérő szintetikus mintája. | `crates/pr-app/tests/menusor_460_kep_picasapy.py --munka .tmp/picasapy-menu460` |
| `picasapy-racs` | Magyar főablak, 1000x680; mind az öt bélyegfelirat-mód (`none`, `filename`, `caption`, `tags`, `resolution`). A teljes ablak mellett a rács 770x565, belseje 722x459, a menüsor alatti terület 1000x651 (a kivágásokat a teszt a teljes képből készíti). Hét szintetikus fotó és a tesztnek fenntartott metaadatminták. | `crates/pr-app/tests/racs_kep_picasapy.py --munka .tmp/picasapy-racs` |
| `picasapy-szinindex` | Magyar főablak, 1000x680; 65 szintetikus piros képre indított `color:red` keresés. A hibasáv kivágása 651x63. | `crates/pr-app/tests/szinindex_sav_picasapy.py --munka .tmp/picasapy-szinindex` |
| `picasapy-talca` | Magyar főablak, 1000x680; 72, 144 és 256 képpontos bélyegméret, valamint lenyomott csúszkafogantyú. A csúszka viselkedése a `viselkedes.txt` fájlban is szerepel. | `crates/pr-app/tests/talca_csuszka_picasapy.py --munka .tmp/picasapy-talca --kimenet crates/pr-app/referencia/picasapy-talca` |
| `picasapy-toolbar` | Magyar főablak, 1000x680; lapos és fanézet. | `crates/pr-app/tests/mappalista_kep_picasapy.py fa .tmp/picasapy-toolbar` és `lapos .tmp/picasapy-toolbar` |
| `picasapy-racs` | `picasapy-allapotsor-racs`, `picasapy-allapotsor-nezo`, `picasapy-allapotsor-nezo-lapozott` (`.png` és `.txt`) | `QT_QPA_PLATFORM=offscreen "$HOME/Documents/PicasaPy/.venv/bin/python" -B crates/pr-app/tests/racs_kep_picasapy.py --picasapy .tmp/picasapy-copy --munka .tmp/meres_munka --kimenet .tmp/picasapy-racs` |

A `crates/pr-app/tests/` szkriptjei a PicasaPy virtuális környezetének Pythonjával, `QT_QPA_PLATFORM=offscreen` és `PICASAPY_ROOT=<PicasaPy>` beállítással futnak, a repó gyökeréből.
A szkript a tesztekben nem használt segédképeket is kiírhat; ezek nem kerülnek a repóba.

A mérőteszt a repóban rögzített képeket kötelező referenciaként olvassa. Ha bármelyik hiányzik, a teszt hibával áll meg.

A mérőpéldány read-only, ezért előbb másold a PicasaPy forrását a munkafa ideiglenes
mappájába: `cp -a "$HOME/.local/share/picarust-merce/picasapy" .tmp/picasapy-copy`.
Az így kapott offscreen képek közül az állapotsor `.png` és `.txt` fájljai kerülnek
ebbe a készletbe. A `racs_kepernyokep_tesztek::az_allapotsor_kepe_racsban_es_nezoben_a_picasapyval_egyezik`
teszt mind a három állapot referenciájának hiányát hibának veszi, és a teljes 14 px-es
sávot, a betűpixelekkel együtt hasonlítja össze.
