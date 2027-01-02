# Változásnapló

A PicaRust a PicasaPy teljes átírása Rustra. A munka a teljes funkciókészletig folytatódik;
közben naponta jön kiadás. A változások töredékfájlokban gyűlnek a `changelog.d/` mappában
(lásd az ottani `README.md`-t), és kiadáskor kerülnek ide.

## [Nem kiadott]

## [0.182.0] - 2027-01-02

- Az infósáv fénycsíkja az induló beolvasást, a mentést, az exportot, a weboldal készítését és az importot is jelzi, a kereső fókuszában az Escape pedig a húzást szakítja meg (#967).

## [0.181.0] - 2027-01-02

- A rejtett, éppen lecsatolt mappa megjelenítése tájékoztató üzenetet ad, a mappa rejtett marad. (#1083)

## [0.180.0] - 2027-01-02

- Új próbák védik a beolvasás szélső eseteit: az új mappába mentett másolat és az átmásolt mappa magától megjelenik, a festett vonások bájtra megmaradnak, a 270 fokkal forgatott kép 1:1 mérete helyes (#1116).

## [0.179.0] - 2027-01-01

- E-mail küldéskor megnyílik a levelező-választó: a gép levelezőjével küld, és megjegyezheti a választást. (#983)
- A Beállítások új E-mail lapján állítható a levelezőprogram, a képek mérete, az egyedülálló kép és a mozgófilm küldése. (#983)
- Windowson is működik az E-mail küldés, a csatolt képekkel nyíló levélszerkesztővel. (#983)
- A befejezetlen kollázs nem küldhető el, erről üzenet jön. (#983)
- A frissen forgatott vagy szerkesztett kép a módosítással együtt kerül a levélbe. (#983)
- Ha a levelező megnyitása nem sikerül, a program jelzi. (#983)
- A főablak helye és mérete a Fájl menü Kilépés pontjával is mentődik, a kijelzők késői válasza után is érvénybe lép a mentett hely és nagyra nyitott állapot (#1014).

## [0.178.0] - 2027-01-01

- A Beállítások Fájltípusok füle a kikapcsolt fájltípusokat a nézetekben elrejti, az index sorai megmaradnak; a fül és a RAW formátumok ablaka a PicasaPy elrendezését követi (#1003).
- Az effektek belső átméretezése nagyításkor is ugyanazt a simítást használja, mint a PicasaPy; négy effekt további esetei képpontra igazoltak (#1114).

## [0.177.0] - 2027-01-01

- Háttérmunka közben (például beolvasás, bélyegképek készítése, arckeresés) az állapotsor kék sávján fénycsík halad végig, ahogy a PicasaPy-ban; exportálásnál és importálásnál még nem (#967).
- Húzás közben az Escape megszakítja a húzást: a célhely kiemelése eltűnik, és a kép nem kerül sehová (#967).
- Több kép és linkelt kép gyorsnézőben lapozható, a nem UTF-8 fájlnévvel indítás is működik (#932).
- Linuxon a fájlkezelő a képekhez felkínálja a PicaRustot, és a kiválasztott képek gyorsnézőben nyílnak meg (#932).
- A gyorsnéző teljes képernyős indulása a `beallitasok.ini` `ViewerFullscreenStartup=0` sorával kikapcsolható (#932).
- A linuxos ellenőrzés a próbák után is kiírja a szabad memóriát és lemezt, a lefedettségmérés pedig jelzi, ha részleges (#1304).

## [0.176.0] - 2027-01-01

- Ha a rács elég széles (1024 képpontnál szélesebb), a Ctrl és az Alt együttes lenyomva tartása felugró előnézetben mutatja a kijelölt képet; elengedéskor eltűnik (#1015).
- Ha egy videó bélyegképe időtúllépés miatt nem készül el, a program a videót a sérült fájlokra figyelmeztető párbeszédben is megnevezi (#1116).
- A hibás Picasa-adatbázisfájl (PMP) hibaüzenete megnevezi a hibás fájlt (#1116).

## [0.175.0] - 2027-01-01

- Kibővültek a Tulajdonságok-panel formázásának PicasaPy-mércéjű Rust-próbái (#905).
- A kétképes nézetben a pipettával mintát véve a másik képre kattintás nem váltja át a kijelölt képet, lapozáskor pedig a semleges pipetta kikapcsol (#955).
- A lefedettség mérése éjjel fut, nem minden beolvadásnál, így a fő ág ellenőrzése hamarabb végez (#1304).

## [0.174.0] - 2027-01-01

- A beágyazott előnézet nélküli, tömörítetlen RAW kép (például DNG) is megnyílik a rácsban, a nézőben és a szerkesztőben, a PicasaPy színeivel. A tömörített RAW fájlokból továbbra is csak az előnézet látszik (#1025).
- Az Eszközök menü Geocímke almenüjében a Geocímkék törlése megerősítés után leveszi a helyadatot a kijelölt képekről; a futó Picasa is észreveszi a változást (#992).
- Kilépéskor a program rákérdez, ha exportálás, mappaáthelyezés vagy csoportos írás fut: a Folytatás tovább engedi a munkát, a Kilépés most az exportot biztonságos ponton állítja meg, a mappaáthelyezés és a csoportos írás pedig befejeződik a kilépés előtt. (#1007)
- Két próba külön ideiglenes mappát kapott: eddig az egyik törölhette a másik fájlját, és ez időnként megállította a kiadás ellenőrzését (#1304).
- A linuxos ellenőrzés három külön folyamatban futtatja a próbákat, így nem fogy el a gép szálkerete (#1304).

## [0.173.0] - 2027-01-01

- A kép helyi menüjében a Mappa felosztása itt a kijelölt képtől a mappa végéig a képeket új testvérmappába teszi, a tulajdonságok ablakával, ahogy a PicasaPy; a helyi Mentés a jobb gombbal választott kép szerkesztése szerint él (#1000).
- A nem elérhető mappa üzenete az induláskor visszaállított mappánál és a Nézet menü gyorsmappáinál is megjelenik; a mappasor súgója görgetés közben eltűnik (#1091).
- A mappatörlés windowsos próbái kivárják, amíg a háttérben futó bejárás elengedi a mappát (#942).
- A Kép menü Csoportos szerkesztés almenüjének Automatikus vörösszem-eltávolítás pontja a PicasaPy szerint kapcsolja a kijelölt képek vörösszem-jelölését: bekapcsolva csak a jelölést írja be, a képet még nem változtatja meg, kikapcsolva a kézi javítást is leveszi, amit a Visszavonás visszahoz; a videókat kihagyja és szól róla (#944).

## [0.172.0] - 2027-01-01

- Az áthelyezés közben sorba állított szülőmappa-törlés az áthelyezés után lefut. (#1056)
- A lapos mappalista minden mappasorának súgója megmutatja a mappa elérési útját, a nem elérhető mappáé a tájékoztató mondattal együtt. Az eltűnt figyelt gyökér piros hibasávot kap a gyökér nevével. (#1261)

## [0.171.0] - 2027-01-01

- A bélyegképek élesebbek: a kicsinyítésük a Picasa saját magján készül, ahogy a PicasaPy-ban. A régi bélyegképek maguktól újra készülnek. (#1109)
- Az Import a Picasából ablak kimondja a nem található képek mappáinak számát, későbbi adatbázis hibájánál a már átvett képek számát, a figyelt lista kimaradt sorainak számát, hosszú útvonalnál pedig a hiba oka is sorokra törve látszik (#1206).
- A háttérkép beállítása új próbákat kapott: a PowerShell hívás valódi folyamattal is próbálva van, és sikertelen beállítás után a menüpont újra él. (#930)
- A zbus csomag 5.19.3-as, javított kiadása: lezárja a RUSTSEC-2026-0752 biztonsági figyelmeztetést (#1041).

## [0.170.0] - 2027-01-01

- Keresés közben a mappára kattintás a mappa találataira szűkít, a keresés megmarad, és a rács fölött zöld sáv mutatja a látható mappák és képek számát, visszalépő gombbal (#1115).
- A kijelzők későn érkező adata nem írja felül a felhasználó közbeni új méretét; ha a kijelzők listája üres marad, a mentett nagyra nyitott állapot a várakozás végén is érvénybe lép (#1014).
- Új próbák: Fókusznagyítás, zaj, hatvanas évek, keretek, átméretezés, szín, tilt és vágás. (#1114)
- A főmenü frissítése megtartja a megnyitott mappa bélyegképeit, a függő elrejtés pedig ütemezetten újrapróbálkozik. (#1083).

## [0.169.0] - 2026-12-31

- Az alsó sáv nagyítója bekapcsolva a rács képein húzva a kurzor alatti részletet teljes felbontásban mutatja, a kép megnyitása nélkül, ahogy a PicasaPy. (#1015)
- A bélyegképek gyorstára akkor is a megengedett méretre csökken, ha csak a nagy bélyegképek szaporodtak benne (#1027).

## [0.168.0] - 2026-12-31

- A Mentés a kép és a néző helyi menüjéből is indítható, ha van el nem mentett szerkesztés (#1000).
- A Kép menü Megjelenítés és szerkesztés és a Nézet menü Szerkesztési nézet pontja a kijelölt képet nyitja meg a nézőben, a Ctrl+3 billentyűvel együtt (#1000).

## [0.167.0] - 2026-12-31

- Az Albumok szakasz üres részének új album súgója a szűrőgombok mellett is látszik, és a húzott képek új albumot hoznak létre, ahogy a PicasaPy-ban; csak a szöveges keresés rejti el. (#971)
- A gyorsnézőből felvett nagy mappa darabolva töltődik be, és az indexfrissítés utáni teljes mappadátum-lekérdezés elmarad (#1112).

## [0.166.0] - 2026-12-31

- A mappa és az album weboldalként exportálható HTML- vagy XML-sablonokkal. A meglévő célmappában lévő, nem a PicaRust által készített fájlt az export nem írja felül (#991).
- Linuxon az elkészült weboldal FTP-n közzétehető; a jelszó csak a rendszer kulcstárába kerül, ehhez a `secret-tool` kell. Windowson a menüpont egyelőre szürke (#991).
- A főablak mentett helye akkor is visszaáll, ha a mérete nincs mentve; a címsor két kijelző közti résben sem marad foghatatlan; Linuxon, X11 alatt az ablak a panel nélküli területre kerül (#1014).
- Több kijelölt kép a kijelölés sorrendjében nyílik meg a társított programban (#1000).
- A Fájl menüből indított megnyitás egyetlen hibás fájlnál is összegző üzenetet ad, a kép és a néző helyi menüjéből indítva a konkrét hiba látszik (#1000).

## [0.165.0] - 2026-12-31

- Az album rendezésekor a Shift lenyomása mellett választott dátum, név vagy méret szerinti rendezés csökkenő sorrendet ad, ahogy a PicasaPy-ban. (#971)
- Az Összes szerkesztés visszavonása működik a kép és a néző helyi menüjében és a Kép menüben, megerősítő kérdéssel, vörösszem esetén figyelmeztet. (#1000)

## [0.164.0] - 2026-12-31

- A mappafa helyi menüjéből az összes ág kibontása és összecsukása, a mappalistán gépelt betű a keresőbe kerül, a Ctrl+F9 a nézőben az utolsó képig léptet. (#1001)
- A főablak mentett helye eltérő nagyítású kijelzők mellett is ugyanarra a kijelzőre áll vissza, Windowson a tálca nélküli területhez igazodva, a hely új kulcson íródik. (#1014)
- Az Import a Picasából ablak kimondja, hány kép adata jött át, a figyelt mappák hiányzó, üres és olvashatatlan listáját külön jelzi, a mentés indítási hibája a mappák sorában is látszik, adatbázis nélkül pedig a megadott mappát nevezi meg (#1206).
- A Poszterbeállítások ablak mérete, gombsora és legördülői követik az eredeti Picasa mért elrendezését, a magyar feliratokhoz igazítva. (#1222)

## [0.163.0] - 2026-12-31

- A lecsatolt meghajtó mappái és képei megmaradnak a mappalistán és az indexben. A soruk dőlt és halvány, fölé állva súgó mondja meg, hogy a mappa jelenleg nem elérhető, megnyitáskor pedig tájékoztató üzenet jelenik meg, amíg a meghajtó vissza nem tér. (#1021)
- Ha egy figyelt mappát átneveznek a lemezen, a program követi: a mappa az új néven marad a listán, a leírásai, albumtagságai és képbeállításai is vele mennek. (#1021)
- Új próbák védik a Fókusznagyítás és más effektek eseteit. (#1114)

## [0.162.0] - 2026-12-31

- A keresés találatai albumként menthetők az Eszközök menü Kísérleti almenüjéből; 1000 találat felett a program előbb rákérdez. (#1002)
- Ha egy mappa épp mozgatás vagy átnevezés alatt áll, a közben kért szerkesztés, beillesztett effekt és képaláírás nem vész el, hanem a mappa új helyére kerül. (#1135)
- A fekete-fehér (Ctrl+Shift+B) és a „Jó napom van” (Ctrl+Shift+E) billentyűje kijelölés nélkül megmondja, hogy előbb képet kell kijelölni; a nézőben a megnyitott lap a helyén marad, és ismételt leütésre sem kerül rá kétszer ugyanaz az effekt. (#944)

## [0.161.0] - 2026-12-31

- Linuxon, X11 alatt a PicaRustból kimásolt vagy kivágott képeket más programok (levelező, böngésző, más fájlkezelők) is át tudják venni a vágólapról (#1197).

## [0.160.0] - 2026-12-31

- Saját gyűjtemények a képtáron kívüli, exportált mappákon: rejtett mappa új gyűjteménybe sem helyezhető át, a gyűjtemény átnevezése és törlése ezekre is hat, sikertelen megjelenítésnél érthető üzenet jön, és egy nem válaszoló hálózati mappa nem akasztja meg a többit. (#904)
- Ha az áthelyezett főmappa régi helyén közben újra létrejön egy mappa, a képtár listája a helyén marad, nem ürül ki; almappa áthelyezésekor a kizárt mappák az új helyen is kizárva maradnak. (#937)
- A mappa helyi menüjének „Névcímkék hozzáadása” pontja a teljes mappa még nem vizsgált képein keres arcot, betöltés közben is; a talált arcok megjelenítése külön készül. (#986)
- Ugyanaz a mappa záró perjellel vagy fájlhivatkozásként megadva sem kerül kétszer a figyelt mappák közé. (#1116)
- Keresés közben a találati rács az aljáig kitöltődik, és a saját albumok a találati sor alatt láthatók maradnak. Mappaborító videóból nem készül, sérült kép helyett a következő kerül a helyére. A Mappakezelő a hálózati meghajtók ékezetes nevét is kezeli. (#1115)

## [0.159.0] - 2026-12-31

- Előkészület az éles, nagy bélyegképekhez: a mappa áthelyezése és a visszavonás már ezeket is kezeli; a rácsban még nem jelennek meg. (#1027)
- A program ikonja Linuxon az első indításkor is látszik, a gyorstár hibája után a következő indítás újra megpróbálja a frissítést (#1147).

## [0.158.0] - 2026-12-30

- Saját gyűjtemények: átnevezés után a gyűjtemény nyitva marad, bezáráskor a program csak akkor kérdez, ha minden látható kép eltűnne, és a képtáron kívülre exportált mappák menüje a valódi gyűjteményüket pipálja. (#904)
- A dátum beállítása után a képek eredeti fájlidői a mappa újraolvasása és hiba után is megmaradnak; ezt új próbák védik. (#1018)

## [0.157.0] - 2026-12-30

- A Print Screen a képernyő képét a Képernyőfelvételek mappába menti, amely a Projektek között azonnal megjelenik; Ctrl mellett az elöl lévő, Alt mellett az egérmutató alatti ablakot. A beállításokban kikapcsolható. (#1017)
- Linuxon a program ikonja már az első indításkor is látszik. (#1147)
- A kép és a néző helyi menüjében működik a Fájl megnyitása (Ctrl+Shift+O billentyűvel is), a Keresés a lemezen, megőrzött eredeti esetén a Keresés almenü Fájl a lemezen és Eredeti a lemezen pontja, valamint albumban a Keresés a Picasában pont, amely a kép valódi mappájára ugrik. (#1000)

## [0.156.0] - 2026-12-30

- A Poszter eredményablakában a hosszú hibaüzenet tördelődik, a hosszú laplista görgethető, az OK gomb látható marad (#929).
- A másolás kilenc PicasaPy-próbája megfeleltetve, a hiányzó három eset próbát kapott. (#988)
- Próba védi, hogy a keretes kép bélyegképén a keret arányos a mentett képpel, és a vörösszem kézi régiói a PicasaPy értékeivel olvashatók vissza. (#1116)

## [0.155.0] - 2026-12-30

- A mappa áthelyezésének védelme és az utolsó cél megjegyzése új próbákat kapott a PicasaPy próbái alapján. (#937)
- A dátumablak videós esetei is próbákkal védettek: a videó dátuma az indexben marad, a csak videót tartalmazó mappa dátuma frissül, a régi kézi dátum sikeres írás után törlődik. (#1018)
- Próba védi, hogy a figyelt mappák és az arcfelismerésből kizárt mappák listája a Mappakezelő mentése után bájtra pontosan visszaolvasható. (#1116)

## [0.154.0] - 2026-12-30

- Linuxon a program ikonja az asztali fájlból és a kész képekből kerül a helyére induláskor, így Wayland alatt is a PicaRust jele látszik. (#1147)
- Windowson a tálcáról visszaállított ablak azonnal teljesen kirajzolódik, nem látszik át rajta a mögötte lévő ablak. (#1215)

## [0.153.0] - 2026-12-30

- **Import a Picasából:** az ablak a program többi részével azonos betűvel és elrendezéssel jelenik meg, a hosszú útvonal nem lóg ki a mezőből. (#1206)
- Az átvétel a Picasa figyelt mappáit is felveszi a bal oldali listába, és kiírja, hány mappa került be. (#1206)
- A program magától megtalálja a Picasa adatbázisát a `Picasa2\db3` mappában. (#1206)
- Windowson a mappatallózó mellett nem nyílik fekete ablak, és a mai mappaválasztó jelenik meg a régi, fás helyett. (#1206)
- Ha a vágólap ürítése sikertelen, a következő beillesztés nem használja újra a korábban kivágott fájlokat. (#988)
- Az Eszközök menü Kísérleti almenüjében él az Adatbázis tömörítése pont: ablak nyílik magyarázó szöveggel és haladás jelzővel, a munka háttérszálon fut, Mégse gombbal megszakítható, az adatbázis ilyenkor változatlan marad. (#994)

## [0.152.0] - 2026-12-30

- **Visszatérnek az eltűnt mappák:** a 0.142 óta egy korábban már eltávolított, majd újra felvett mappa az almappáival együtt eltűnhetett a bal oldali listából. Most magától újra látszik, a beállításaidhoz nem kell nyúlnod. (#1205)
- Egy eltávolított mappa alá felvett almappa is megjelenik, és a Picasából átvett mappa akkor is, ha korábban rejtett volt. (#1205)
- A tálca E-mail gombja, a Fájl menü E-mail pontja és a Ctrl+E levelet nyit a tálcán lévő (kijelölt és megtartott) képekkel. A mellékletek a szerkesztésekkel és legfeljebb 480 képpontra kicsinyítve készülnek, az eredeti fájlok nem változnak; 20-nál több képnél a program előbb rákérdez. A nézőben a látott kép mindig benne van a levélben. Windowson a küldés még nem érhető el. (#983)

## [0.151.0] - 2026-12-30

- A csoportos szerkesztésnél a Mégse gombbal megállított várakozó effekt után az előző köteg továbbra is visszavonható, a nem szabályos alakú meglévő szűrőlánc pedig a PicasaPy kimenete szerint íródik. (#944)
- A dátum ablak gombjai szóköz felengedéskor hatnak, tartáskor a rendszer ismétlése szerint lépnek, Windowson a tartás egyetlen lépés. (#1018)
- Egy beragadt videó a bélyegképek készítését összesen legfeljebb öt másodpercig tartja fel, utána a sor továbbhalad. (#1116)

## [0.150.0] - 2026-12-30

- Ha egy mappa dátuma a Mappa tulajdonságok ablakában vagy a fényképezés idejének átírásakor változik, a rács is azonnal az új sorrendbe áll, és a látott mappa a helyén marad. (#1112)
- A keret 15 mért natív esete és az előnézeti vastagsága próbával védett. (#1114)

## [0.149.0] - 2026-12-30

- Windowson a más programban másolt vagy kivágott, nem UTF-8 nevű fájl is beilleszthető; ha a másolandó fájl nem érhető el, a beillesztés nem a korábban kivágott fájlokat mozgatja. (#988)
- A nyitott nézőből kért effekt a mappa áthelyezése alatt is sorba áll, és az áthelyezés után az új helyen íródik be, ahogy a csillag is (#1135).
- A mappa áthelyezése vagy átnevezése közben a nézőben végzett szerkesztés (beállítópanel, vágás, szöveg, A/A nézet) nem a régi mappába íródik, hanem a mozgatás végén az új helyre; kilépéskor sem vész el (#1135).
- Linuxon a program ikonja és asztali fájlja a `packaging/linux/telepites.sh` paranccsal telepíthető. (#1147)
- A windowsos ellenőrzés próbái és a csomag készítése egy időben fut, így a kész munkák hamarabb kerülnek kiadásba. (#1186)

## [0.148.0] - 2026-12-30

- A több képnél megjelenő tájékoztató ablakot a mellé kattintás és a szóköz is bezárja, az Enter nem; a szerkesztések és a beillesztések a kattintások sorrendjében kerülnek a lemezre, így mindig a később kért marad meg. (#943)
- A főablak helye is visszaáll a kijelzők közös területéhez igazítva, a mentett méret az asztalra vágódik, és nyitott importpanelnél a legkisebb ablakmagasság a panel magasságával is számol (#1014).
- A keresésből kilépve a keresés előtti mappa és kijelölés áll vissza, ahogy a PicasaPy-ban. (#1039)
- Kukázás és végleges törlés közben az eredeti képek ini-fájlja mellé is .bak másolat készül, ahogy a PicasaPy teszi, a kísérők ini szakaszainak törlésekor. (#1116)
- A régi nevű Picasa.ini érintetlen marad, írni csak a .picasa.ini-be szabad; csak régi fájl mellett új készül a tartalmából, a kísérő szakasza nélkül. (#1116)
- A képregény hatás, az elmosás és a kockásítás további esetei próbával védettek. (#1114)

## [0.147.0] - 2026-12-30

- A Ctrl+F és az F3 a keresőmezőbe ugrik, kijelöli a szöveget és megnyitja a keresési beállításokat; aktív keresésnél törli a mezőt és kilép a keresésből (a mezőben állva a Ctrl+F, a rácsról az F3 is). Nyitott keresési beállítások mellett egyik sem csinál semmit. Az F11 a teljes képernyőt kapcsolja: a könyvtárnézetben ilyenkor a menüsor eltűnik, a nézőben megmarad, nyitott szerkesztőeszköz mellett is hat, és a nagyra nyitott ablak nagyra nyitva jön vissza. A Ctrl+0 a jobb oldali Tulajdonságok lapot nyitja és zárja (Címkék lap még nincs). Az F5 újraolvassa a megnyitott mappát; a lenyomva tartott F5 nem indít egymás mellett több olvasást.
- A kizárt almappa alatti, külön felvett mappa tartalma a szülőmappa frissítésekor is frissül; ha a meghajtója lecsatlakozott, a képei a listán maradnak. (#1105)

## [0.146.0] - 2026-12-30

- Az összes effektus másolása, beillesztése és visszavonása kattintási sorrendben fut, a visszavonás mindig a legutóbbi beillesztést vonja vissza, kilépéskor a sorban álló kérések is lefutnak, az írási hiba üzenete pedig megnevezi a hibás mappa fájlját (#943).
- Az albumsor jobb kattintásra a saját menüjét nyitja a bal oldalsávban: a kijelölési parancsok, a rendezés, az albumleírás szerkesztése, a névcímkék hozzáadása és az indexképek frissítése működik, az album pedig megerősítő kérdés után törölhető. A még hiányzó pontok (Google Fotók, HTML-export) szürkék. (#971)
- A Legutóbb frissítve sor is a saját menüjét nyitja, benne a kijelölési parancsok és az indexképek frissítése működik. (#971)
- A görgetősáv album-ugró gombjai nyomva tartva ismétlik a lépést, és buboréksúgót mutatnak. (#971)
- Parancssorban megadott képtárnál a már figyelt, képtáron kívüli mappa ablakra húzása újra frissíti a mappát a lemez szerint. (#1020)
- A bélyegképek gyorstára takarítása csak a program saját bélyegképeit törli, más fájlt nem érint. (#1027)
- A képregény hatás és az elmosás további esetei próbával védettek. (#1114)
- A kétképes nézetben a „Kijelölve” jelvény képváltáskor, amíg az új kép mérete ismeretlen, és olvashatatlan képnél is a kép határra vágott eltolása szerint kerül a helyére. (#1162)

## [0.145.0] - 2026-12-30

- A program, a parancsikonjai, az ablak, a tálca és a telepítő a PicaRust saját logóját mutatja. (#1147)
- A kétképes nézetben a kijelölt kép az egész képterületről nagyítható Ctrl+görgővel és húzással mozgatható, a másik kép közben a helyén marad, a másik félre váltva pedig a nagyítás és az eltolás is megmarad, ahogy a PicasaPy-ban. (#1037)
- A dátum és idő beállítása hiányzó képfájlnál megáll, és egyetlen üzenetben megnevezi a fájlt; a program saját indexének hibája csak a naplóba kerül, ahogy a PicasaPy-ban. (#1018)
- Kívülről átnevezett kép a nézőben nagyítva akkor is látszik tovább, ha az átnevezés után szerkesztik. (#1070)
- Biztonsági frissítés: a Linuxon a világos és sötét mód figyeléséhez használt rendszerbusz-könyvtár javított kiadása (RUSTSEC-2026-0740, RUSTSEC-2026-0741). (#1041)

## [0.144.0] - 2026-12-29

- Ha a mentés állapotfájlja sérült vagy régi alakú, a Visszaállítás akkor is visszaadja a ráégetett feliratot. (#928)
- A Visszaállítás a PicaRust által ráégetett feliratot a képmappa ini-jébe teszi vissza, a Picasa által az eredetik mellé írt feliratot nem teszi láthatóvá. (#928)
- Ha írásvédett mappában a mentés régi adatait nem lehet elfelejteni, a Visszaállítás hibát jelez, és semmit nem változtat meg. (#928)
- Ha a mentés nem tudta az állapotfájlt megírni, a program a mentés utáni külső módosításra akkor is rákérdez. (#928)
- A finomhangolás előnézetének a néző nagyítása körüli sorrendjeit próbák őrzik. A párhuzamosan futó próbák nem írják többé át egymás dekódolási célméretét, ami beragadást okozhatott; a program működése nem változott. (#951)
- macOS-en a másolt és kivágott fájlok nevében a szóköz és a sortörés is megmarad, és a kivágás a PicasaPy és a PicaRust között is kivágás marad. (#988)
- A Szerkesztés menü gyors újranyitásakor a Beillesztés mindig az éppen megnyitott mappa szerint szürke vagy választható. (#988)
- A törölt mappa a mappalistán akkor is kijelölt marad, ha a mappafigyelő csak a törlés után jelzi az eltűnését. (#1105)
- A nagyított fotón megjelenik az áttekintő ablak: a keretének húzása mozgatja a képet, alatta a nagyítás mértéke látszik, a sarkában bezáró gomb van. A kiegyenesítés csúszkája a nagyítással együtt nő (#1071).

## [0.143.0] - 2026-12-29

- Beállítás háttérképként: futás közben a menüpont szürke, a szerkesztett kép BMP-másolata pedig a PicasaPy kimenetével egyezik (#930).
- A megerősítő ablak (benne a „Nem” gomb helye), a siker üzenetsávja és a Létrehozás menü feliratai a PicasaPy képéhez igazodnak; mért képösszevetés őrzi őket (#930).
- Az Album menü az album tulajdonságait kezeli, a mezőit az érintett mappák `.picasa.ini` fájljaiba menti (a többsoros leírás egy sorba kerül), az írási hibát a hibasáv mutatja; mappa nélkül és a Csillagozott albumnál a tétel szürke, ahogy a PicasaPyban (#1038).

## [0.142.0] - 2026-12-29

- Ha a nézőben nyitott utolsó képet törlik, a kép és a nyitott Retusálás, döntés vagy Szöveg eszköz látszik tovább, ahogy a PicasaPy; a félbehagyott művelet elvész. A törölt kép félbehagyott felirata nem kerül másik képre. (#922)
- Mappa áthelyezése közben a több képre kért forgatás, tükrözés és effekt is sorba áll, és nem vész el. Amíg egy megerősítő ablak nyitva van, a sor nem indul el, és a program közben is használható marad. (#1104)
- Ha egy törölt mappa újra létrejön, majd más program törli, a listáról is eltűnik. Az elrejtett mappa rögtön utána is megjeleníthető, ahogy a PicasaPy-ban. (#1105)
- Ha a mappára vagy képre kattintás pillanatában a háttérben átrendeződik a lista, a program a kattintott mappát és képet választja, nem azt, amelyik a helyére került. (#1105)
- Az elrejtett mappa akkor sem jelenik meg újra egy pillanatra, ha az elrejtés közben a háttérben éppen a képtár olvasása fut. (#1105)
- A képtálcán két új gomb forgatja balra vagy jobbra a kijelölt képeket, kijelölés nélkül a fókuszban lévőt, ahogy a PicasaPy; nagy kijelölésnél a tálca gyorsabban frissül (#967).
- A Mappakezelőből, a helyi menüből és a menüsorból eltávolított mappa a külön figyelt almappáival együtt eltűnik, és frissítés vagy újraindítás után sem jön vissza; újra felvéve vagy behúzva ismét látszik, ahogy a PicasaPy (#1083).
- A lecsatolt meghajtó mappájának elrejtése hibaüzenet nélkül működik, és a mappa visszatértekor íródik be, ahogy a PicasaPy (#1083).
- A bélyegképek gyorstára induláskor háttérszálon takarítódik az 512 MiB-os korlátig, a legrégebben használt fájlok törlésével, ahogy a PicasaPy. (#1027)
- A végleges törlés, a metaadat-szinkron, a backuphash képlete, a videó bélyegkép határa és az azonos nevű mappasorok próbái a PicasaPy szélső eseteire. (#1116)
- Az effektek további próbái a PicasaPy eseteit is ellenőrzik. (#1114)
- A fájlok másodpéldányainak megjelenítése az Eszközök, Kísérleti almenüből és a Ctrl+F6 billentyűvel is elérhető, ugyanaz a keresési mód, mint a keresési beállításoknál. (#995)

## [0.141.0] - 2026-12-29

- Mappaáthelyezés közben a kép helyi menüjének új album, csillag és album művelete, valamint a háttérkép beállítása is sorba áll, ahogy a PicasaPy (#1090).
- A Beállítások ablakban választott, linkelt importálási célmappa az OK után a mutatott mappa alakjában mentődik, ahogy a PicasaPyban. (#1100)
- A Képregény és a Vetett árnyék hatás próbái a PicasaPy több esetét is ellenőrzik. (#1114)
- Próba védi, hogy a törölt kép után felvett azonos nevű kép nem kapja meg a régi eredetijét, és hogy a másolatok sorszáma legfeljebb 4095. (#1116)

## [0.140.0] - 2026-12-29

- Bekapcsolt egykattintásos kilépésnél a Szöveg eszköz melletti sáv és a kép kattintása közös első-kattintás pontot és a rendszer dupla kattintási távolságát követi, ahogy a PicasaPy (#1098).
- A képrács már induláskor is a mappalista rendezése szerint mutatja a mappákat, és ezt törlés, új mappa felvétele vagy betöltés közben is tartja. (#1112)

## [0.139.0] - 2026-12-29

- A képnézőben az egérgörgő lapoz: lefelé a következő, felfelé az előző képre, nyitott eszköznél és nagyított képnél is, mint a PicasaPy-ban; a Ctrl+görgő továbbra is nagyít (#964).
- Saját albumban a beillesztés másolás és kérdés nélkül az albumhoz adja a képeket, keresésben és szűrt nézetben a kiválasztott mappába kérdés nélkül illeszt be, a Beillesztés pedig akkor is szürke, ha a célmappa ugyanaz a mappa más írásmóddal vagy linken át. (#988)
- A mappasoron kívüli helyi menük és almenüik szövege ugyanott áll, ahol a PicasaPy-ban (#1086).

## [0.138.0] - 2026-12-29

- A videó dupla kattintása kilép a nézőből, ha a második kattintás nem messzebb esik, mint a rendszer távolsága, ahogy a PicasaPy (#1099).
- A mappa zenéjének, a felirat betűméretének és stílusának mentett értékeit a PicasaPy próbáival egyező próbák védik. (#1116)

## [0.137.0] - 2026-12-29

- A szerkesztő figyelmeztető ablakának bezárása után a billentyűzet oda tér vissza, ahol előtte volt: a gépelés ugyanabban a mezőben folytatódik, a csúszka továbbra is a + és a - billentyűre mozdul. (#931)
- A folyamatosan írt `.picasa.ini` mellett is legkésőbb 30 másodperc után kiderül, ha egy másik program felülírta a szerkesztést; mappaváltáskor a még íródó fájl nem nyit téves figyelmeztetést. (#931)
- A lemezhiba ablaka a rendszer hibáját a PicasaPy-hoz hasonlóan írja ki (hibaszám, ok és a `.picasa.ini` útja), az egysoros mentési hibaablak pedig a PicasaPy helyén, egy képponttal lejjebb áll. (#931)
- Albumot nézve a nézőben megnyitott kép a helyi menü Eltávolítás az albumból pontjával és a Ctrl+Delete billentyűvel is kikerül az albumból, a fájl a helyén marad; a megerősítő kérdés kívülre kattintva is bezárul. (#990)
- A Mappa menü Rendezés almenüjének Legutóbbi változtatások pontja működik: a legutóbb módosított mappák kerülnek előre, a pipa mutatja az állapotot, és újraindítás után is megmarad. (#1066)
- A mappalista rendezése (név, dátum, méret, legutóbbi, fordított) a képrács mappáit is átrendezi. (#1066)

## [0.136.0] - 2026-12-28

- A képtálca felső csillaggombja a fókuszban lévő, a nézőben a látott kép csillagát mutatja és váltja, a kék infósáv a tálca képeiről ír, és az üres albumlista súgójára ejtett képekből új album készül (#967).
- A mappa áthelyezése közben kért mappaáthelyezés, átnevezés, export, új mappa, törlés, import, mappatörlés, eltávolítás, beillesztés, tálcás húzás és tálcás új album sorba áll, és az áthelyezés után indul, ahogy a PicasaPy. (#1056)

## [0.135.0] - 2026-12-28

- A ki nem írt `.picasa.ini` miatt függőben rejtett mappa újraindítás után a rács mappafejlécének menüjében is megjeleníthető (#942)
- Több figyelt mappánál a lecsatolt meghajtó mappáinak képei megmaradnak a listán az újraolvasáskor, és egy üres fő mappa nem akadályozza a többi mappa újraolvasását (#942)
- Sikertelen törlés után a kizárt almappa alatt külön felvett mappa nem tűnik el a listáról (#942)
- A teljes frissítés csak a hiányzó, olvashatatlan vagy üres figyelt mappa régi képeit tartja meg; a képek nélkül maradt mappa eltűnt almappái lekerülnek a listáról (#942)
- A programból törölt mappa a listán kijelölve marad akkor is, ha a mappafigyelő a törlés vége előtt észreveszi az eltűnését (#942)
- A diavetítés csillag- és forgatásgombjai lemezre írnak, és a változás a rácsban is látszik; ha egy kép sérült, a program ablakban ajánlja fel az elrejtését. (#987)
- Ha mappát vagy képet húzol az ablakra, a mappa bekerül a képtárba, a program pedig odaugrik; a nem támogatott fájlról rövid üzenet szól. Waylanden a húzás még nem működik. (#1020)
- A nagyított néző a sorszám eltolódása és dekódolási hiba után is a kép mostani tartalmát mutatja. (#1070)

## [0.134.0] - 2026-12-28

- Bekapcsolt egykattintásos kilépésnél a Szöveg eszköz mellett a kép melletti sávra kattintás is bezárja a nézőt, a videó dupla kattintása a rendszer beállított idejét követi, és linkelt importcélnál a valódi mappa mentődik, ahogy a PicasaPy (#874).

## [0.133.0] - 2026-12-28

- A más program által felülírt szerkesztés figyelmeztető ablaka gyorsabban megjelenik. (#931)
- A mappa frissítése megőrzi a lecsatolt könyvtár képeit és tiszteletben tartja a kizárásokat; a mappa elrejtése írási hibánál is azonnal hat, és újraindítás után is megmarad (#942).

## [0.132.0] - 2026-12-28

- A képek és videók másolása, kivágása és beillesztése, valamint a képen tárolt szöveg másolása és beillesztése a PicaRustban a menüből és billentyűvel is működik; a néző Másolása a megjelenített képet teszi a vágólapra, videónál a fájlt (#988).
- A kép a helyi menüből, a rácsban és a nézőben is, albumhoz adható vagy új albumba tehető, album-nézetben pedig kivehető belőle; a kivétel előtti kérdés kikapcsolható. (#990)

## [0.131.0] - 2026-12-28

- A képszerkesztő előnézetének hibája és a szerkesztések olvasási hibája ablakban szól, a megtelt lemez nem írásvédett mappaként jelenik meg. (#931)
- A rács képei húzással kézi sorrendbe rakhatók, mappában és albumban is, és a sorrend újraindítás után is megmarad. (#970)
- A főablak mérete és nagyra nyitott állapota újraindítás után is megmarad, az ablak helyét az ablakkezelő adja. Az ablak legkisebb mérete a PicasaPyé. (#1014)
- A mappalistán a görgő csak a fő mappák között lépked, a saját gyűjtemények sorai fölött a listát görgeti. (#1019)
- A könyvtárban az Escape már nem törli a kijelölést, a keretes kijelölés közben sem; keresés közben a keresésből lép ki, ahogy a PicasaPy. (#1039)
- A kereső a kép szerzőjének nevét, a szerzői jogát és a teljes felvételi dátumát is megtalálja; a WebP képek felvételi dátuma és mérete is bekerül az indexbe. (#1061)

## [0.130.0] - 2026-12-28

- A mappa áthelyezése és átnevezése Windowson kivárja a nyitott képfájl zárolását, fél másodpercenként újrapróbálja, legfeljebb öt másodpercig, másik meghajtóra áthelyezéskor a kész másolat végleges nevének adása közben és a visszagörgetés közben is. Írásvédett mappánál Linuxon a hiba azonnal megjelenik. (#937)
- A képnézőben és a szerkesztőben a kép gombokkal, csúszkával és Ctrl+görgővel nagyítható, nagyítva az egérrel húzható. (#965)
- A rácsban a nyilak, a Home és az End mozgatják a kijelölést a mappán belül, Shift mellett bővítik, a lapozó billentyűk pedig görgetik a rácsot, ahogy a PicasaPy. (#1023)

## [0.129.0] - 2026-12-28

- A mapparendezés a `PICASAPY_TOUCH_PHOTO_MTIME=0` beállításnál nem frissíti a képfájlok módosítási idejét, ahogy a PicasaPy. (#935)

## [0.128.0] - 2026-12-28

- A kereső a képfeliratban, a címkékben, az albumok nevében és a felvétel dátumában is talál, ahogy a PicasaPy. A `tag:` előtag csak a címkékre szűkít, a mentett felirat pedig azonnal kereshető. (#1024)

## [0.127.0] - 2026-12-28

- Nyitott szerkesztőeszköz mellett is hat a forgatás, a tükrözés és a csillag billentyűje; képaláírás és felirat gépelése közben viszont egyik sem forgatja vagy tükrözi a képet. (#987)
- A szerkesztőben a Régi effektek fülén zöld pont jelzi, ha a kép láncában régi effekt van. (#1008)
- A görgő a rácsban soronként, a mappalistán mappánként lép, a Tulajdonságok panel dátumsora jobb kattintásra a dátum beállítását kínálja. (#972, #1019)

## [0.126.0] - 2026-12-27

- A képaláírás mentése közben a programban átnevezett kép felirata az új néven marad meg újraolvasás után is: JPEG-nél a képben, egyébként az új név .picasa.ini szakaszában. Más program átnevezésekor az ini nem íródik át (#922).
- A képtálca mutatja a kijelölt és a megtartott képeket, egérrel kijelölhető, kiüríthető, a képei albumra és mappára húzhatók, a Ctrl+H megtartja a kijelölést, és az Exportálás a tálca tartalmával dolgozik (#967).
- A forgatás, tükrözés és csillagozás billentyűről és menüből működik a rácsban és a nézőben; a több kijelölt képre ható műveletek a nézőt és a rácsot azonnal frissítik, az írási hibák jelzése a PicasaPy-t követi. (#987)

## [0.125.0] - 2026-12-27

- A változatlan képaláírás mentése nem írja újra a képfájlt és a .picasa.ini fájlt. A csillag levétele után a kép szakasza üresen megmarad, ahogy az eredeti Picasa hagyja. Windowson a pillanatra zárolt .picasa.ini írása újrapróbálkozik. (#1026)

## [0.124.0] - 2026-12-27

- A Tulajdonságok panelen a fájl helye Hely, a kulcsszavak Címkék néven látszik, ahogy az eredeti Picasában. Kijelölt kép nélkül a panel szövege a PicasaPy szerinti magasságban áll. (#905)
- A mappa képei a menüből választható rendezési szemponttal rendezhetők, és a sorrend újraindítás után is megmarad (#935).
- A mappák képei kézi sorrend nélkül kis- és nagybetűtől független névsorban állnak, ahogy a PicasaPy-ban; a keresés találatait a rendezés nem keveri át (#935).
- A mappa rendezése után a megváltozott helyű képfájlok módosítási ideje frissül, hogy a párhuzamosan futó Picasa észrevegye a változást (#935).
- A képnéző A/B és A/A gombja két képet mutat egymás mellett. A félbehagyott szerkesztésnél és az eltérő A/A feleknél a program rákérdez, melyik maradjon, sikertelen mentésnél pedig egyik fél sem vész el. (#955)
- A mappafejléc Lejátszás gombja a mappa első képétől vetíti a rács képeit, a fejléc és a rács üres területének jobb gombja pedig a mappa menüjét nyitja, csukott mappalistánál is. (#972)

## [0.123.0] - 2026-12-27

- A Mappa tulajdonságai ablak megnyílik a mappasorra dupla kattintva, a mappa helyi menüjéből és a Mappa menü Leírás szerkesztése pontjából; a név, a dátum, a zene, a helyszín és a leírás menthető, a mappafejléc és a mappalista azonnal az új adatokat mutatja. (#968)

## [0.122.0] - 2026-12-27

- A mappa a Lomtárba helyezhető, eltávolítható a programból és újraolvasható; a Mappa menü elrejtése és megjelenítése is működik (#942).
- Az üres területről húzott gumikerettel több kép is kijelölhető, Shifttel és Ctrllal a meglévő kijelöléshez igazodva, a kép rámutatáskor keretet kap, és üres területre kattintva a kijelölés törlődik (#966).

## [0.121.0] - 2026-12-27

- A dátummódosító párbeszéd billentyűkezelése és léptetőnyila a PicasaPy viselkedéséhez igazodik; ha az index nem nyitható meg, egyetlen hibaüzenet jön, és egy kép sem íródik át (#912).
- A képfájllal indítva a PicaRust gyorsnézője nyílik meg saját eszköztárral; a képtár csak a gyorsnézőből kilépve töltődik be (#932).
- A gyorsnéző nagyított nézete a teljes felbontású képből rajzol, a kép húzással mozgatható, Ctrl+görgővel nagyítható, sima görgővel lapozható (#932).

## [0.120.0] - 2026-12-27

- A lemezről talált gyűjtemény neve a fejléc becsukása után sem marad meg üresen, ha az utolsó mappája kikerül belőle, és az Exportált képek sorának menüje a mappa tényleges gyűjteményét pipálja, ahonnan a mappa a Mappákba is tehető. (#904)
- A Szerkesztés menü Az összes effektus másolása pontja egy kép teljes szerkesztési láncát másolja, több kijelölt képnél tájékoztató ablakot mutat. Az összes effektus beillesztése a láncot a kijelölt képekre teszi a vágással együtt, és a beillesztés egy lépésben visszavonható, ahogy a PicasaPy-ban. (#943)
- A Kép menü Csoportos szerkesztés almenüjének pontjai egyszerre hatnak a kijelölt képekre: forgatás, egykattintásos effektek és a szöveg megjelenítése vagy elrejtése, folyamatpanellel és megszakítással; a Szerkesztés menüben a csoportos szerkesztés egy lépésben visszavonható. (#944)

## [0.119.0] - 2026-12-27

- Az ezután mentett képeknél a Visszaállítás a mentéskor a képre égetett feliratot szerkeszthető feliratként adja vissza, akkor is, ha azóta feliratot nem érintő mentés is volt. A rejtett vagy törölt feliratot nem hozza vissza, a mentés óta beírtat nem írja felül. (#928)
- A Visszaállítás utáni Mentés visszavonása nem teszi kétszer a képre a feliratot. (#928)
- Ha a mentés mellé az állapotfájl nem írható ki, és van megőrzendő adat (forgatás, tükrözés, felirat vagy egy korábbi mentés ilyen adata), a mentés hibával megáll, a kép és a szerkesztés pedig a régi marad. (#928)
- A mentés állapota a pillanatkép tartalmához kötött, nem a fájlidőhöz: rosszul beállított fényképezőgép-óra mellett sem vész el, más tartalommal újraírt pillanatképnél pedig a régi adat nem kerül elő. (#928)
- Hiányzó vagy sérült állapotfájlnál a Mentés visszavonása a PicasaPy szerint csak a mentés könyvelését veszi ki az eredetik mappájának ini-jéből, a forgatás és a tükrözés sorai maradnak. (#928)
- A sikertelen visszaállítás vagy visszavonás részletezése a ténylegesen hibázó fájl útját írja ki; a Windows hibakódját nem nevezi Errno-nak. (#928)
- A mappa áthelyezése közben kért újabb fájlművelet üzenetet kap, a jelképes linken választott célmappa a valódi helyén jelenik meg, a rendszerhibák oka magyarul olvasható, az áthelyezett képek külső szerkesztése azonnal látszik, a helyi menü feliratai pedig a PicasaPy helyén állnak. (#937)
- Ha a mappa egyik képét a program vagy a víruskereső éppen olvassa, az áthelyezés legfeljebb egy másodpercig vár, és csak utána jelez hibát. (#937)

## [0.118.0] - 2026-12-27

- A Létrehozás menü Poszter készítése pontja a rácsban kijelölt képből lapokat vág a saját mappájába 200-1000% nagyítással, választható papírmérettel és átfedéssel, ahogy a PicasaPy; a készítés az alsó állapotsávban látszik, siker után az utolsó lap nyílik meg a nézőben, hiba után pedig nem marad félkész lap (#929). Ha a programot készítés közben zárják be, a lapok a háttérben még elkészülnek.
- A nézőben a finomhangolás előnézete az ablak nagyítása után is mindig megjelenik, nem ragad be. (#951)

## [0.117.0] - 2026-12-26

- A Létrehozás menü Beállítás háttérképként pontja megerősítés után a kijelölt képet az asztal hátterévé teszi, középre illesztve; a sikerről és a kudarcról is üzenet jön. (#930)

## [0.116.0] - 2026-12-26

- A képszerkesztő a PicasaPy-hoz hasonlóan ablakban szól, ha a kép mappája írásvédett, ha a mentés lemezhibába ütközik, ha a mentendő lépéssort az eredeti Picasa nem tudná feldolgozni, és ha egy másik program felülírta az itt készített szerkesztéseket (ezek egy gombbal visszaállíthatók). Az egyéni képarány törlésének kérdése billentyűzettel is használható. A félbehagyott szerkesztés kérdése, amely a PicasaPy-ban a kétképes nézetben jelenik meg, a kétképes nézettel együtt érkezik (#931).

## [0.115.0] - 2026-12-26

- A mappa a képekkel együtt áthelyezhető: a Mappa menü Áthelyezés pontja, a mappasor és a mappafa helyi menüje bekéri a célmappát, és oda viszi a mappát a `.picasa.ini`-vel és a kísérőfájlokkal együtt. A csillagok, a feliratok, a szerkesztések és az albumtagság megmaradnak. Hiba esetén a mappa a régi helyén marad. (#937)

## [0.114.0] - 2026-12-26

- A gyűjtemények javításai: a mappákban talált gyűjteménynév úgy marad meg vagy tűnik el, ahogy a PicasaPy-ban, a rejtett mappa menüje, a beépített nevek és a fejléc dupla kattintása a PicasaPyt követi, a késve beolvasott adat pedig nem állítja vissza a mappa régi gyűjteményét. A hasáb mappasorai és a névkérő mezője képpontra a helyükre kerültek. (#904)
- A nézőben a Retusálás, a döntés és a Szöveg nyitva marad, ha a nézett kép a háttérben eltűnik, a félbehagyott állapot elvész. (#922)

## [0.113.0] - 2026-12-26

- A kijelölt kép fájl- és felvételi adatai megjelennek a rács és a néző Tulajdonságok paneljén. (#905)
- A mappafejléc „Szinkronizálás az internettel” felirata a kapcsolója mellé került, és keskeny rácsnál sem ér a mappanévre. (#905)

## [0.112.0] - 2026-12-26

- A Beállítások ablakban a Tallózással választott mappa akkor sem vész el, ha közben OK-t nyomtál és újranyitottad az ablakot; a célmezőbe kattintva a fókusz és a keret is odakerül, a Shift+F1 pedig részletes súgót ad. A nézőben az egykattintásos kilépés a rendszer dupla kattintási idejét várja ki, videón pedig már a lenyomásra visszalép. (#874)
- Ha a nézőben megnyitott kép a háttérben eltűnik, a Retusálás, a Kiegyenesítés és a Szöveg eszköz a lapozáshoz hasonlóan viselkedik, az átnevezett kép és videó adatai pedig megmaradnak az új néven (#922).
- A Mentés visszavonása külső képmódosítás után is visszaadja a kép forgatását és megőrzi a korábbi feliratot, az eredeti visszaállítása pedig a PicasaPy szerint nem aktiválja újra az eredetik mappájában maradt feliratot (#928).

## [0.111.0] - 2026-12-26

- A nézőben a Fájl menü Áthelyezés új mappába pontja a bélyegképsor közepén álló képet viszi át, nem a rács kijelölését. Mentés közben átnevezett képnél a szerkesztés és a képaláírás az új néven is megmarad, rejtett képnél pedig a képaláírás a bélyegképsor közepén álló képé, ahogy a PicasaPy-ban. Ha a sor utolsó képe a lemezről törlődik, a nagy kép látszik tovább. (#718)
- A Dátum és idő beállítása ablak naptára billentyűzettel is lapozható, a léptetőnyíl nyomva tartva ismétel, és a nyitott ablak alatt a Delete nem törölhet a könyvtárból. A még be nem olvasott vagy sérült kép új dátuma sem vész el jelzés nélkül. (#912)

## [0.110.0] - 2026-12-26

- A mappák saját gyűjteményekbe rendezhetők: a mappa menüjéből új gyűjtemény hozható létre, a mappa áthelyezhető, a gyűjtemény a fejlécéről átnevezhető, eltávolítható és összecsukható, a neve melletti jelzővel pedig bezárható (a képei ilyenkor nem látszanak a rácsban). A besorolás a mappa `.picasa.ini` fájljába kerül, ugyanúgy, ahogy a PicasaPy és az eredeti Picasa írja. A „Projektek”, az „Egyebek” és a „Rejtett mappák” célpont is működik: a mappa a megfelelő szakaszban jelenik meg, és onnan vissza is helyezhető. (#904)
- A Visszaállítás pontja (Fájl menü, a rács és a néző helyi menüje) a mentett kép eredetijét hozza vissza, a Mentés visszavonása pedig az utolsó mentés előtti állapotot; a mentés óta a programon kívül módosított képnél a PicaRust külön rákérdez. A kérdés gombjai billentyűzettel is használhatók (#873).

## [0.109.0] - 2026-12-26

- Az Eszközök menü Dátum és idő beállítása pontja átírja a kijelölt képek felvételi idejét: mind ugyanannyival eltolható, vagy egy közös időpontra állítható. JPEG képnél az új idő a fájlba kerül, a fájl saját ideje nem változik; más formátumnál a program jegyzi meg. (#912)
- Egy képfájl módosulása után a bal oldali mappalista évcsoportjai a helyükön maradnak, nem állnak vissza a fájlok dátumára. (#912)
- Az Átnevezés után a rács kijelölése, a kurzor és a horgony megmarad, akkor is, ha közben mást jelölsz ki vagy elhagyod a nézőt. A névbe írt dátum hónapneve ragozott, a napszak nagybetűs, ahogy a PicasaPy írja. (#915)

## [0.108.0] - 2026-12-26

- A Beállítások ablakban bekapcsolt egykattintásos kilépés már egérkattintással is bezárja a nézőt. Az ablak teljesen kezelhető billentyűzettel, a tallózás hibája és a bezárás kérdése az ablak fölött jelenik meg, és az OK után megérkező mappaválasztás sem vész el. Hálózati importálási cél nem kerül a figyelt mappák közé. (#874)

## [0.107.0] - 2026-12-26

- Az Átnevezés dátuma Windowson a hónapok és a napok nevét tartalmazó rövid dátumformát is követi. A nézőből indított átnevezés után a rács korábbi kijelölése megmarad. (#702)
- Ha a nézőben megnyitott képet közben elrejted vagy törlöd, a képre ható parancsok a bélyegképsor közepén álló képre hatnak, és átnevezés közben a félbehagyott szerkesztés megmarad. A nézőből indított átnevezés után a rács kijelölése akkor is az új névre vált, ha a nézőt közben bezárod vagy továbblapozol. (#718)

## [0.106.0] - 2026-12-25

- A Mentés és a Másolat mentése a BMP, a TIFF, a WebP és a GIF képet is a saját formátumában írja, az ismeretlen lépés utáni effekteket is megtartja, és mentés után a rács bélyegképe azonnal az új képet mutatja. A Fájl menü Mentés pontja és a Ctrl+S csak effektet tartalmazó képnél él, ahogy a PicasaPy-ban. (#872)
- Új az Eszközök menü Beállítások ablaka: az Általános fül elmenti a beállításokat, és újraindítás után is alkalmazza a felületre, az importálásra, a gyorsítótárra és a törlési megerősítésre. Még nem hat a nyelv, a frissítések önműködő keresése és az albumból kivétel megerősítésének kapcsolója; az egykattintásos kilépés egyelőre csak Enterrel működik. (#874)

## [0.105.0] - 2026-12-25

- A képnézőben a Retusálás és a Szöveg eszköz mellett az Escape a nézőt zárja be, gépelés közben pedig nem dobja el a feliratot. A Szöveg eszköz lapozás után is nyitva marad, és amíg nincs elhelyezett felirat, az Enter is lapoz. Videón a Vágás, a Retusálás és a Szöveg nem használható, a nyilak és az Enter lapoznak (#715).
- A képre írt azonos feliratok mozgatása külső módosítás után is a saját példányán marad, és az üresre törölt felirat a környékére kattintva is kijelölve marad (#725).

## [0.104.0] - 2026-12-25

- A végleges törlés kérdésében a Shift+Tab is vált a gombok között, a gyors Tab és Enter után a fókusz a választott gombon marad, és amíg jóváhagyott törlés fut, új törlés nem kérhető. (#722)
- A Fájl menü Mentés pontja, a Ctrl+S és a mappafejléc lemez gombja a szerkesztett képet az eredeti fájlba menti, előtte biztonsági másolatot készít róla a .picasaoriginals mappába, és a PicasaPy kérdését, figyelmeztetését és hibaüzeneteit mutatja. (#872)
- Elforgatott és vágott képről a Másolat mentése és a Mentés másként ugyanazt a vágott részletet és feliratot menti, mint amit a néző és az exportálás mutat. (#886)

## [0.103.0] - 2026-12-25

- Az Átnevezés a Windows egyéni rövid dátum- és időformáját, a régi nyelvkódokat és a PicasaPy szerinti felvételi időket használja, az ablaka pedig ugyanott, ugyanakkora betűkkel nyílik, mint a PicasaPy-ban. (#702)
- Windowson a csak kis- és nagybetűt változtató Átnevezés is végbemegy, a beállítások és a megőrzött eredeti neve követi (#884).

## [0.102.0] - 2026-12-25

- A képre írt felirat egérrel pontosabban kezelhető: egymást fedő feliratoknál a később felvett van felül, két teljesen azonos felirat nem veszi át egymás helyét, a képen kívülről induló húzás ugyanazzal a mozdulattal visszavihető, és az üresre törölt felirat is forgatható (#725).
- A Szöveg eszközben a felirat betűköze a modern betűtípusoknál is pontos, és Alkalmaz után ugyanakkora marad; a módosított, de még nem alkalmazott felirat is húzható, az átlátszóság csúszkája pedig feliratváltáskor a PicasaPy-hoz hasonlóan megtartja az állását (#751).
- A Másolat mentése és a Mentés másként is ráégeti a mentett feliratot a mentett képre (a `.picasa.ini` érintetlen marad, így a felirat nem látszik kétszer), az export pedig több, félig átlátszó és tükrözött felirattal, valamint vízjellel együtt is helyesen rajzol (#814).

## [0.101.0] - 2026-12-25

- Az olvasatlan jelölés függő mentése megőrzi a hiányzó vagy üres figyelt gyökér (például lecsatolt meghajtó) sorait, a szülőjével együtt törölt vagy kizárt mappa sorát pedig eltávolítja (#719).
- A Lomtár nélküli meghajtón végzett törlés képenként külön rákérdez a végleges törlésre, a Másodpéldányok ablakából indítva is; a kérdés mindig a Mégse gombról indul (#722).
- Az Exportálás a képaláírást és a kulcsszót is átviszi a célmappába, kevés szabad helynél vagy hiányzó forrásnál előre szól, az üresre törölt mappanév a választott helyre exportál, a Projektek fejléce pedig üresen is látszik, és az exportált mappák sorainak jobb gombos menüje is van (#738).
- A képre írt felirat ott jelenik meg, ahol az eredeti Picasa mutatja: a mentett pont a felirat dobozának bal felső sarka, ezért az igazítás váltása és a forgatás nem mozdítja el, a többsoros felirat sorai nem csúsznak össze, az elforgatott képre írt új felirat pedig állva látszik. A korábban középre, jobbra igazítva vagy elforgatva mentett feliratok emiatt az eredeti Picasa szerinti helyükre kerülnek (#843).
- A vágott export keretes és kiegyenesített képeknél, IFD2 tábláknál, kiterjesztett és alapértelmezett névterű XMP-nél, tömör ISO-dátumnál és záró időzónaszabálynál sem hagy régi bélyegképet (#862).
- A diavetítés nem mutatja a rács régi bélyegképét, amíg a dia képe készül (így a törölt vagy átírt felirat sem villan fel), hanem a PicasaPy-hoz hasonlóan üres marad (#870).

## [0.100.0] - 2026-12-25

- Az Átnevezés dátum utótagja minden nyelven és országban a területi beállítás szokásos rövid dátum- és időformáját adja, ahogy a PicasaPy. (#702)
- A Vörösszem eszköznél az Esc a nézőt zárja be, a videó képkockája nem szerkeszthető, és a filmszalag koppintása törlés után sem nyit meg a lenyomottól eltérő képet (#715).
- Ha a nézőben megnyitott képet elrejtik vagy kiszűrik, a nagy kép a helyén marad, a bélyegképsor és a nyilak pedig a környező képekkel tovább használhatók; a nyomva tartott lapozó nyíl elengedés után mindig megáll, a Lejátszás gomb lenyomása pedig úgy mozdul, mint a PicasaPy-ban (#718).

## [0.99.0] - 2026-12-25

- Mentés alatt haladásjelző látszik, a mentett JPEG a PicasaPy-vel egyező (4:2:0) színmintavételű, és ha a másolat egy most létrehozott mappába került, az értesítőre kattintva a rács odagörget, amint a mappa megjelenik (#760).

## [0.98.0] - 2026-12-25

- A hisztogram a széthúzásból kimaradó értékeknél nem rajzol vonalat, a kamera adatai között pedig a több értéket tartalmazó mező nem jelenik meg, ahogy a PicasaPy-ban sem. (#726)
- A Szöveg eszközben a képre írt betűk húzással és dupla kattintással is kijelölhetők, a megcsúszó kattintás sem vész el, az átvett felirat végén áll a kurzor, a betűlista pedig a látott sorrend szerint választ. (#751)
- Az Importálás panel Windowson `ffmpeg` nélkül is a rendszer saját dekódolójával készít videó-bélyegképet, és kilépéskor a futó importált fájl végéig (legfeljebb 30 másodpercig) várakozik (#777).
- A vágott export a további EXIF- és kiterjesztett XMP-bélyegképeket is eltávolítja, a sérült metaadat pedig nem őrzi meg a kivágott képrész bájtjait (#787).
- A képre írt, mentett felirat a képnézőben, a diavetítésben, a bélyegképen és az exportált képen is a saját betűtípusával jelenik meg, az elforgatott képpel együtt fordul, és elforgatott képen is a kattintott helyre kerül a szövegkurzor. (#815)

## [0.97.0] - 2026-12-25

- Figyelt mappa eltávolítása után a rács és az oldalsáv is a visszaállított mappához görget, album- vagy keresőnézetből kikapcsolt szűrővel visszatér mappanézetbe (a keresőmező szövege megmarad), a Mappakezelő OK gombja üres kijelölésnél is visszaállítja az utoljára nyitott mappát, és kizárt aktív mappán a másodpéldány-keresés üres eredményt ad hiba helyett. (#735)
- Megnyílt az Exportálás mappába (Ctrl+Shift+S): rácsból és nyitott nézőből is exportálhat átméretezve és vízjellel, videóból az első képkockát vagy a teljes filmet, a célmappa pedig az oldalsáv Projektek ▸ Exportált képek sorai között jelenik meg (#738).
- Az előnézet nélküli RAW fájlok a hasonló képek kereséséből hibaüzenet nélkül, a naplóban jelezve maradnak ki (#774).
- A Másodpéldányok áthelyezése megőrzi a nem UTF-8 fájlneveket, és félig sikerült áthelyezés után is frissíti a listát (#779).

## [0.96.0] - 2026-12-24

- A mentés értesítője a PicasaPy-hoz igazodik: minden mentés külön cellát kap egymás alatt, a cellák be- és kicsúsznak, rájuk kattintva albumból és keresésből is a mentett kép mappája nyílik meg (képet nem jelöl ki), az értesítőn nem megy át sem a kattintás, sem a görgő, sok gyors mentésnél is látszik a legfrissebb, és vegyes kijelölésnél a fókuszban lévő tételről készül a másolat (videónál formátumhiba jelenik meg). (#760)
- A képre írt felirat a rács bélyegképén is látszik, ahogy az eredeti Picasában: a felirat módosítása, törlése vagy elrejtése után a bélyegkép frissül (#813).
- Az exportált képre mostantól rákerül a szerkesztőben elmentett felirat (forgatott, vágott és átméretezett képen is), és a Szöveg eszköz csempéje bekapcsolt a szerkesztőben. (#814)

## [0.95.0] - 2026-12-24

- Ha egy kép nem kerülhet a Lomtárba (például hálózati vagy cserélhető meghajtón), a program a törlés előtt rákérdez a végleges törlésre, a kérdés a hibaablak bezárása után jelenik meg, és amíg kép vár rá, a törlés nem indítható újra (#722)

## [0.94.0] - 2026-12-24

- A képre írt felirat egérrel forgatható a PicasaPy fogantyújával, az elforgatott feliratra kattintva is kijelölve marad, és az Alkalmaz a helyét és a szögét is elmenti. (#725)
- Figyelt mappa eltávolítása után a legutóbb megnyitott mappa marad kiválasztva, ha még látszik, különben a lista első mappája. (#735)

## [0.93.0] - 2026-12-24

- Előkészület az Exportáláshoz (a párbeszéd még nem nyitható meg): megőrzi a beállításait, a név mezője fókuszban nyílik, és nem fogad tiltott jelet. (#738)
- A Retusálás nagy ecsetének és képszéli foltjainak PicasaPy-egyezését mostantól valódi fotón, a teljes foltterületen mért próba őrzi. (#740)
- Az importálás panelen a videók és a RAW fájlok is bélyegképet kapnak (a videókhoz `ffmpeg` kell a gépen), az átméretezett JPEG megőrzi az RGB színprofilt, a forgatás és a görgetősáv-ugrás azonnali. Bezárás előtt a program rákérdez a még nem importált képekre, a megszakított import pedig nem töröl a forrásról. (#777)
- Az exportálás a nem frissíthető XMP-ből és a hibás Photoshop-blokkból is eltávolítja a forráskép régi bélyegképét, ha az biztonságosan kivágható; a nem vágható (UTF-16-os vagy csonka) XMP a kulcsszavakkal együtt változatlan marad. Az importált másolat XMP és Photoshop adatai változatlanok. (#787)
- A hisztogramdoboz alatt álló csempék és a Vörösszem panel gombjai a dobozon át is kattinthatók, a Vörösszem panel az ablak aljáig ér. (#800)

## [0.92.0] - 2026-12-24

- A képre írt, mentett felirat a diavetítésben is látszik, a vágás és a képjavítások után is a helyén. (#724)
- A program induláskor visszaállítja a legutóbb megnyitott mappát, és a kiürült mappát is megtartja. (#735)
- A Retusálás nagy ecsettel (300 és 600 képpont) is a PicasaPy eredményét adja, a feltűnő színeltérés megszűnt, és a hármas és négyes ecset is egyezik vele. (#740)
- A Szöveg eszközben működik a körvonal, a színkerék, a rendszer betűtípusai és a mentett feliratok kijelölése, látszik a szövegkurzor és a PicasaPy szerinti keret, a kép szélén túllógó szöveg levágódik, és az Alkalmaz nem ír felül másik feliratot (#751).
- Az Időrendben az albumkártya akkor is a saját dátumánál marad, ha a képtár indexét egyszer nem sikerül megnyitni: a program röviden újrapróbálja, tartós hibánál pedig az utoljára beolvasott dátumokat tartja meg. (#772)
- Az exportált képek filmszemcséje a PicasaPy közös exportfolyamát követi, így az egy kötegben exportált képek nem kapnak azonos zajmintát (#788).

## [0.91.0] - 2026-12-24

- A szerkesztett kép hisztogramja az ablak méretétől függetlenül ugyanaz, és a kép megjelenése nem vár rá. (#716)
- Az exportálás Automatikus minősége a forrás egyedi kvantálási tábláit és színmintavételezését (4:4:4, 4:2:2, 4:2:0) is változatlanul viszi tovább, a Normál, Minimális és Egyéni fokozat 4:2:0-val exportál. (#786)
- Az exportált képek metaadatai a PicasaPy szerint frissülnek, beleértve az XMP létrehozását és szűrését, a 300 képpont fölötti bélyegképet és a felhasználó által állított dátum átvitelét (#787).

## [0.90.0] - 2026-12-24

- A Vörösszem eszköz lapozás után nyitva marad, videón nem takarja a képet, fájlváltozáskor eltűnnek a régi kijelölések, és a lenyomás közben elcsúszó filmszalag nem nyit meg másik képet (#715).
- Az exportált képre a vízjel a PicasaPy szerinti helyen, méretben és színnel kerül fel. (#785)

## [0.89.0] - 2026-12-24

- Alacsony ablakban a Finomhangolás és a Retusálás vezérlői nem csúsznak a hisztogramdoboz alá, a Retusálás gombjai az egérkerékkel érhetők el. (#691)
- Ha a képnézőben nyitott kép eltűnik a szűrés vagy az elrejtés miatt, a néző a helyére lépő képet mutatja, és a felső bélyegképsor nem ürül ki. Diavetítés alatt a nyomva tartott nyíl nem lapoz tovább. (#718)
- Lomtár nélküli meghajtón a törlés képenként kérdez rá a végleges törlésre, Mégse esetén a kép megmarad. (#722)

## [0.88.1] - 2026-12-24

- Az importálás nagy előnézete akkor sem tűnik el forgatáskor, ha a nagy kép még nem készült el. (#685)
- Előkészület a szövegíráshoz: a képre írt felirat kattintással kijelölhető és a keretéről húzva mozgatható. Az eszköz a kiadásban még zárva van. (#725)

## [0.88.0] - 2026-12-24

- Az olvasatlan jelölés kilépési mentése lassú beállítás mentésekor sem vész el, és a megnyitás után érkezett kép jelölése megmarad. (#719)
- A mentés értesítője minden új mentésnél újra a teljes ideig látszik, és a rákattintás nem jut át az alatta lévő képre (#760).

## [0.87.0] - 2026-12-24

- A másodpéldányok lomtárba helyezése hiba esetén visszaállítja a kísérőket, és a megmaradt fájlokról egyértelmű üzenetet ad (#679).
- A hasonló képek ujjlenyomata TIFF-tárolós RAW fájlnál a legnagyobb beágyazott előnézetből készül (#681).
- Az importálás a videókhoz és az előnézet nélküli RAW fájlokhoz is mutat helyet a bélyegrácsban, és forgatáskor sem tűnik el a kép (#685).
- Az Importálás gomb újbóli megnyomása megtartja a nyitott panelen beállított választásokat (#685).
- Futó importálás közben az ablak bezárása és a Fájl menü Kilépés parancsa előbb rákérdez (#685).
- A második forgatásnál a bélyegkép nem villan vissza az eredeti állásba, és a nyitott panel Importálás gombja az újonnan bedugott kártyát is megmutatja (#685).
- A Feltöltés, az Opciók és a lapozógombok buboréksúgót kaptak, a bélyegrácsnak látható görgetősávja van, a felső leírás keskeny ablakban tördelődik (#685).
- A célmappa-választó az alapértelmezett célmappából indul, a Windows fájlválasztója pedig minden támogatott kép- és videoformátumot mutat (#685).
- A felvételi adat nélküli képek dátummappája a kép idejének megfelelő nyári vagy téli időszámítást használja (#685).
- Parancssorban megadott mappával indítva az importálás utáni újraolvasás is csak azt a mappát tölti be (#685).
- A Másodpéldányok keresésében a megtartandó kép kiválasztása nem ugratja vissza a görgetett sort, és hiba után csak az igazoltan átkerült kép kerül ki a listából (#690).
- Az Átnevezés a már nem létező képek visszamaradt bejegyzéseit is kiveszi a `.picasa.ini`-ből (#702).
- A Retusálás a kép szélénél nagy ecsettel is a PicasaPy eredményét adja.

## [0.86.0] - 2026-12-24

- Előkészület a Szöveg eszközhöz: a panelje elkészült, a gombja akkor kapcsol be, amikor a felirat az exportált képen is megjelenik (#597).
- A képnéző hisztogramja a kép megnyitásakor nem függ az ablak méretétől. (#716)
- A Mentés másként és a Másolat mentése a fókuszban lévő fotót menti, videóknál inaktív, és a sikeres mentést kattintható értesítő jelzi (#601).
- A Mappakezelő a figyelt mappa egyszer beolvasott almappáját figyeltként mutatja (#747).
- Az új mappa és az album ablakában a dátum a hónap nevével is megadható, hibás dátumnál az OK gomb letiltott. (#687)
- Előkészület az Exportáláshoz: a háttérben futó rész már beégeti a szerkesztéseket (vágás, forgatás, tükrözés, effektek); a párbeszéd még készül (#737).

## [0.85.0] - 2026-12-24

- Az Exportálás az EXIF mezőit frissíti, a hiányzó EXIF létrejön (#603).
- A Retusálás a kép szélénél és kis ecsettel is a PicasaPy eredményét közelíti, látható ugrás nélkül. (#615)
- A vágott kép a képnézőben és a szerkesztőben éles marad: a program a vágáshoz nagyobb forrásképet tölt be. (#627)
- A duplikátumkereső hatókörlistája Esc-re és bárhová kattintva bezárul, a kinézete a PicasaPy listájáé. A „mappa” hatókör a legutóbb megnyitott mappát vizsgálja; az elrejtett vagy eltávolított mappa már nem számít annak, az átnevezett az új helyén igen (#660).
- A Derítőfény csúszkát 0-ra visszahúzva és felengedve a hisztogram a tényleges (szerkesztetlen) kép görbéjére frissül (#672).
- A hisztogramdoboz kiürül a néző bezárásakor, és a diavetítésből másik képre kilépve sem marad kint az előző kép görbéje (#673).
- Képtörléskor a kísérőket a rendszer lomtárának helyreállítási lehetőségéhez igazodó sorrendben kezeli, a hibás fájlt megnevezi, a sikertelen visszaállításnál pedig megadja a lomtárbeli helyet és a teendőt. A visszaállítás külső meghajtón és memóriakártyán (FAT, exFAT) is működik, és megtartja a fájl idejét (#679).
- A Másodpéldányok kezelése a találatokat azonnal kiírja, a bélyegképek utána töltődnek be; a kijelölt képek száma a nyitott ablakban is követi a kijelölést. (#690)
- Méretarány-váltáskor a nyitott effektpanel előnézete az új képterületre készül. (#694)
- A Mappakezelő az egyszer beolvasott mappa almappáit is a képtárnak megfelelő ikonnal mutatja, és a külső egyszeri mappák képei a figyelő változásai után is megmaradnak (#695).
- Átnevezéskor a dátum utótagja Windowson is a rendszer területi beállítását követi, a kihagyott képekről a felső sáv szól, és ezek kijelölve maradnak. (#702)
- A Vörösszem eszköz lapozás után is nyitva marad, a bélyegképsor kattintása nem vész el, és olvashatatlan képen vagy videón az Esc ilyenkor is bezárja az eszközt. (#715)
A hisztogram görbéje a kameraadat szövege fölött rajzolódik a két képpontos átfedésben is, ahogy a PicasaPy.

## [0.84.0] - 2026-12-23

- Windowson is elérhető a Törlés lemezről: a kép a rendszer Lomtárba kerül, ahonnan visszaállítható. (#600)
- A saját menüsor-tételek kék feliratot és PicaRust súgóbuborékot kapnak (#680).

## [0.83.0] - 2026-12-23

- Az Átnevezés (F2) párbeszéde egyszerre több képet is átnevez, kérésre a dátummal és a képmérettel a névben (#599).
- A Mentés másként és a Másolat mentése saját EXIF- és XMP-aláírást ír a másolatba, a forrás felvételi idejével, és a kép tájolása beleég a másolatba (#601).
- A képnéző felső sávjában megjelenik a Lejátszás, a lapozás és a nézetváltás, a bélyegképsor pedig követi a látható képeket (#609).
- A szerkesztő bal paneljén a szerkesztett kép RGB-hisztogramja és a fényképezőgép adatai jelennek meg (#611).

## [0.82.0] - 2026-12-23

- A bezárás teljes mappára törli a régi olvasatlan mentést, és megőrzi az utána érkező új képet (#664).
- Az üres album a mappa átnevezése után is megmarad a bal hasábban, és sérült index cseréjekor is átkerül az új indexbe. (#687)

## [0.81.1] - 2026-12-23

- Az elforgatott kép a képnézőben és a diavetítésben is elforgatva jelenik meg, a vágás, a retusálás, a vörösszem és a pipetta pedig a látott helyen dolgozik (#683).
- A letölthető Windows-csomag (telepítő és zip) már tartalmazza az arckeresőt, így a telepített programban is működik a háttérben futó arckeresés és a Vörösszem eszköz Automatikus gombja. (#704)

## [0.81.0] - 2026-12-23

- Az eszköztár és a Fájl menü Importálás parancsa megnyitja az importálás panelt: forrás- és célválasztás, előnézet bélyegképekkel, és a képek bemásolása a célmappába. (#629)
- Sikertelen másolásnál az importálás a forrásból semmit nem töröl, a szűrő által kihagyott filmeket a kártyaürítés sem viszi el, a másolat megtartja az eredeti módosítási idejét. (#629)
- Sikertelen másolás után az importálás nem hagy csonka fájlt a célmappában és meglévő fájlt nem ír felül; ha nincs elég szabad hely, a másolás el sem indul. (#629)
- A Mappakezelőben „Keresés egyszer” állapotra tett mappa képei a háttérfrissítés után is megmaradnak, átnevezés után is, akkor is, ha a mappán belül vagy fölött figyelt mappa van. A törölt képek és mappák eltűnnek. Windowson a mappák állapota az eredeti Picasa listájából átvett mappáknál is helyes. (#662)
- A képnéző ablaknagyítás után háttérszálon nagyobb felbontásban dekódolja újra a fotót, így éles marad a kép (#676).
- A csúszkás effektelőnézet most a tényleges képterület fizikai méretében készül (#677).
- Az alkalmazás alsó állapotsora és képtálcája külön Slint komponensbe került (#678).

## [0.80.0] - 2026-12-23

- A Fájl > Új album üres albumot hoz létre, és a PicaRust saját indexébe menti; a mappa `.picasa.ini` fájlja változatlan marad, ahogy a PicasaPy-ban (#602).
- Az Új album a legutóbb megnyitott mappához menti az albumot, albumnézetből indítva is; ha még nem volt megnyitott mappa, a kijelölt kép mappájához (#602).
- Az Új album sor mappa nélkül is él: a párbeszéd megnyílik, és az OK után a PicasaPy üzenete jelenik meg: "Albumot csak indexelt képmappába lehet menteni." (#602).
- Nyitott "Áthelyezés új mappába" ablak mellett az Új album parancs nem alakítja át az ablakot (#602).
- A bal hasáb albumsorára kattintás törli a keresést, így az album teljes tartalma látszik (#602).
- Az Eszközök menü Duplikátum-keresője azonos és hasonló képeket keres, áthelyezés vagy törlés után frissíti a rácsot, és megőrzi a csoport utolsó példányát; a csoportok feloldása nem szakítja meg a futó keresést, az eltűnt fájl hibát ad, a hosszú fájlnév pedig középen rövidül (#630).

## [0.79.0] - 2026-12-23

- Sok egymásra rakott szerkesztés után is rákerül a képre minden effekt, és a szerkesztő nem akad meg: egy új effekt már csak a saját lépését számolja, nem az egész láncot, a Visszavonás és az Újra pedig azonnal a kész képet adja (#658)
- Ha közben újabb effektre kattintasz, a régi, feleslegessé vált számolás leáll, és a legutóbbi kérés képe készül el (#658)
- Ha egy effekt, egy hibás vagy üres vágás, vagy a kiegyenesítés nem tud a képre kerülni, a program megnevezi, melyik maradt ki és miért, a kép pedig a többi lépéssel elkészül; az üzenet a következő hibátlan kép után eltűnik. Egy hibás lépés többé nem állítja le az előnézetet, az effektcsempéket, a pipettát, a mentést, a vörösszem-keresést és a vágási javaslatokat (#658)
- Amíg az előnézet számolása tart, az állapotsor kiírja: "Szerkesztési előnézet készítése" (#658)

## [0.78.0] - 2026-12-23

- A diavetítés a lista végi nagyításkor és a skálázó átmenetekben (`circleout`, `rect`, `kenburns`) is simítva rajzol (#666).

## [0.77.0] - 2026-12-22

- A figyelt mappák képei akkor is látszanak a bal sávban és a rácsban, ha a szülőmappájuk el van távolítva a Mappakezelőben: mindig a mappához legközelebbi beállítás érvényes, induláskor, mentés után és a háttérfigyelésnél is; a korábban emiatt üresnek látszó képtár magától helyreáll (#662)
- Windowson a Képek, a Dokumentumok és az Asztal a rendszer valódi, például a OneDrive-ra átirányított mappája, az első indítás keresésében is (#662)
- A Mappakezelő fája Asztal, Képek és Dokumentumok néven, saját ikonnal mutatja a rendszermappákat, a meghajtókat meghajtóikonnal; az állapotjelek az eredeti Picasa szerintiek: zöld pipa a Keresés egyszer, piros X az Eltávolítás, kék környíl a Keresés mindig (#662)
- A Figyelt mappák listája rövid utat mutat az ismert mappák alatt, a mappa neve mindig látszik, a teljes út buborékban olvasható, a már nem elérhető mappa jelzést kap; a Mappakezelő a címsoránál fogva mozgatható, a jobb alsó sarkánál átméretezhető, a fa és a lista vele együtt nő (#662)
- A Mappakezelőben újra engedélyezett, korábban eltávolított figyelt mappa és képei mentés után, újraindítás nélkül megjelennek; a Windows-útvonalak kisbetűje, perjele és feloldott alakja sem akadályozza a visszatérést (#662).

## [0.76.0] - 2026-12-22

- Az indexfrissítés előtt megnyitott mappa olvasatlan jelölése kilépéskor megőrződik, tartós indexhiba esetén pedig ritkul az újrapróbálás (#538).
- A diavetítés képe simítva, a képernyő valódi felbontásában rajzolódik, nem recésen, átúsztatás közben is; a kép képpontra ott áll, ahol a PicasaPy vetítőjében (#638)

## [0.75.0] - 2026-12-22

- A képaláírás mezőjében az Enter a mentés után visszavisz a rácshoz, a felirat a PicasaPy helyén jelenik meg, a mentés zárolt fájlnál újrapróbálkozik (#610)

## [0.74.0] - 2026-12-22

- A vörösszem-panel és az első indítás ablakán a program neve PicaRustként jelenik meg (#625).

## [0.73.0] - 2026-12-22

- A képnéző és a szerkesztő nagy képe éles, nem recés: a kép simítva, pontosan akkorára készül, amekkora helyen a képernyőn megjelenik, és ablakátméretezés után is újra elkészül (#627).

## [0.72.0] - 2026-12-22

- A Törlés lemezről megerősítés után a lomtárba teszi a kijelölt képet, a Delete vagy a Ctrl+Delete billentyűvel és a menükből is; ha egy meghajtón nincs lomtár, a program külön rákérdez a végleges törlésre. Windowson a törlés egyelőre nem választható (#600).
- A képnéző alján ott a képaláírás sávja: kattintásra szerkeszthető, a felirat a PicasaPy-val azonos helyre mentődik (JPEG-nél a képbe, egyébként a .picasa.ini-be), a ✕ megerősítés után törli, a bal szélső gomb elrejti és visszahozza. (#610)

## [0.71.0] - 2026-12-22

- A Fájl menü Mentés másként és Másolat mentése sora új fájlba menti a szerkesztett képet, az eredeti változatlan marad. A másolatba a fényképezési adatok egyelőre nem kerülnek át (#601).
- Az új album azonnal megjelenik a bal oldali listában, és meg is nyílik (#602).
- Az arckeresés a kis és nehezen felismerhető arcokat is keresi: ha elsőre nem talál arcot a képen, még két, érzékenyebb menettel próbálja, ahogy a PicasaPy (#617).

## [0.70.0] - 2026-12-22

- Előkészület az Exportáláshoz (a menüpont még nem választható): az exportált kép megőrzi a forrás EXIF, XMP és IPTC adatait, javított tájolással (#603).
- A Retusálás ecsetköre vágott képen is akkora, mint a ténylegesen javított folt (#615).

## [0.69.0] - 2026-12-21

- A képnéző háttere középszürke lett, a kép körül margó van, ahogy a PicasaPy-ban, és a fájl elérési útja már nem takarja a fotót (#608).
- A Retusálás a kép szélénél nem ismétli a szélső képpontot, és a legkisebb ecset kicsinyített képen is a látott kör méretét javítja. (#615)

## [0.68.0] - 2026-12-21

- A képnéző és a szerkesztő nagy képe a képterület fizikai méretében jelenik meg, nagy ablakban és Windows-méretezésnél sem pixeles (#627)

## [0.67.0] - 2026-12-20

- A szerkesztő Vörösszem gombja megnyitja a vörösszem-eszközt: automatikus és kézi kijelöléses javítás, Előnézet, Alaphelyzet, Alkalmaz és Mégse. (#598)
- A Fájl menü Új album… sora megnyitja az Album tulajdonságai ablakot, és a megadott névvel, dátummal, hellyel és leírással új, üres albumot hoz létre. Jóváhagyás után az album még nem nyílik meg magától. (#602)
- Az Exportálás első, nem látható szelete: a célmappába író motor beállításokkal, fájlnevekkel, bájthű másolással, területátlagolásos átméretezéssel és minőségfokozatokkal (#603).

## [0.66.0] - 2026-12-20

- A Szöveg eszköz első, nem látható szelete: a `text=` felirat adatmodellje, hibás érték megőrzésével és a PicasaPy szerinti blokkhosszal (#597).
- A Mentés másként és a Másolat mentése első, nem látható szelete: a szerkesztett kép új fájlba mentésének magja a PicasaPy szerinti névvel és JPEG-minőséggel (#601).

## [0.65.0] - 2026-12-19

- A képnéző Enter billentyűje nyitott szerkesztőeszközöknél lapoz, a vágás Entere pedig elfogadja a kijelölést (#584).
- A szerkesztő Retusálás gombja megnyitja a foltjavító eszközt: ecsetméret-csúszkával, két kattintással kijelölhető folttal és forrással, a folt visszavonásával, újraalkalmazásával és alaphelyzetével; az Alkalmaz a javítást a szűrőláncba menti, így a rácsban és újranyitás után is látszik (#596).

## [0.64.0] - 2026-12-19

- A bélyegképek csúszkával vagy menüből beállított mérete újraindítás után is megmarad. (#542)
- A Mappakezelőben mentett mappakizárás után nem tűnnek el a közben beolvasott mappák és az újonnan érkezett képek (például ha ugyanazzal az OK-val egy mappát kizár, egy másikat pedig egyszer beolvastat), és a kizárt mappa képeit egy még futó beolvasás sem hozza vissza a rácsba (#535).

## [0.63.0] - 2026-12-19

- A szerkesztő Vágás eszköze megjegyzi a képarányt, a nyilakkal nyitott eszköz mellett is lapozhatsz, és a fogantyúk tartják a választott arányt (#580).

## [0.62.0] - 2026-12-19

- A beállítható effektek csempéjére csúszkás panel nyílik, ugyanazokkal a beállításokkal, mint a PicasaPy-ban: húzás közben a nagy kép mutatja a hatást, az Alkalmaz rögzíti, a Mégse visszaállítja az előző állapotot (#550).

## [0.61.0] - 2026-12-18

- A szerkesztőben működik a Vágás és a Kiegyenesítés: képarány-lista saját arányokkal, javasolt vágások, húzható keret és szögcsúszka, mentéssel és visszavonással (#552).
- A párhuzamos próbák megbízhatóbban futnak, mert a próbafolyamat háttérszálai megtartják prioritásukat (#578).
- Belső: a kép áthúzásának próbája megvárja a `.picasa.ini` végleges tartalmát, így nem állítja meg véletlenszerűen a kiadást. (#589)

## [0.60.0] - 2026-12-18

- Az Enter a beállítás szerint bezárja a képnézőt vagy a következő képre lép (#533).

## [0.59.0] - 2026-12-17

- A különböző indexadatbázisok műveletei nem várakoztatják egymást, így a bezáráskori mentés próbája a terhelt gépen sem bukik el véletlenszerűen (#572).

## [0.58.0] - 2026-12-17

- Működik a szerkesztő Finomhangolás füle: a négy csúszka (Derítőfény, Kiemelések, Árnyékok, Színhőmérséklet) élőben követi a nagy képet, a két egygombos javítás és a pipetta is alkalmazható, a változtatások mentődnek és visszavonhatók (#551).

## [0.57.0] - 2026-12-17

- Működik a szerkesztő négy effektfüle: a csempék a nyitott fotón mutatják az effektet, kattintásra az effekt azonnal a képre kerül, visszavonható és mentődik, Shifttel a másodlagos változat (#547).

## [0.56.0] - 2026-12-17

- A Rejtett mappák jelszava a csoport fejlécének helyi menüjéből beállítható, valamint feloldás után módosítható és törölhető (#526).
- A képnézőben megjelent a szerkesztőpanel: a Gyakori javítások között elérhető a Jó napom van, az Automatikus kontraszt, az Automatikus szín és a Derítőfény, a változtatások pedig visszavonhatók és újra alkalmazhatók (#546).
- Az „Áthelyezés új mappába” ablakban a zene bekapcsolása után a „Tallózás…” gomb megnyitja a rendszer fájlválasztóját, és a bekapcsolt jelölőnégyzetben látszik a pipa (#562)

## [0.55.0] - 2026-12-17

- Bekapcsolt Rejtett képek mellett a rejtett mappák képei az albumokban, az Időrendben és a gyűjtemények diavetítésében is megjelennek, és az induláskor a kapcsoló nem kapcsol be a jelszó kérése előtt (#539)

## [0.54.0] - 2026-12-16

- A kijelölt képek a Fájl menü és a kép helyi menüjének „Áthelyezés új mappába” tételével új mappába tehetők: a program bekéri a mappa nevét, dátumát, helyét, leírását és zenéjét, majd odaviszi a képeket (#548)
- Az új mappa dátuma a mező naptárjelére nyíló naptárból is kiválasztható (#548)
- Az áthelyezés haladásablaka csak akkor jelenik meg, ha van mire várni, és a sebességet is mutatja (#548)
- Áthelyezéskor a rövid ideig zárolt fájlt a program még egyszer megpróbálja; ha a beállítások nem mentek át teljesen, a hibaüzenet megmondja, hol van a kép és hol maradtak a beállításai (#548)
- A nem olvasható eredetik-mappa mellől a kép nem kerül át észrevétlenül az eredetije nélkül, a félbemaradt átvitel pedig nem hagy kettőzött bejegyzést (#548)

## [0.53.0] - 2026-12-16

- A rács bélyegképei a .picasa.ini szerinti elforgatással és tükrözéssel jelennek meg, és a szerkesztett képeken látszik a jobb felső kék sarokjel (#559).

## [0.52.0] - 2026-12-16

- A rács bélyegképei a képek meglévő szerkesztéseit (vágás, effektek) is mutatják, és a `.picasa.ini` változása után maguktól frissülnek. (#549)

## [0.51.0] - 2026-12-16

- A rácsban kijelölt képek egérrel a mappapanel egy mappájára húzhatók: a program rákérdez, majd a csillaggal, a felirattal és a megőrzött eredetivel együtt átviszi őket, felülírás nélkül (#548)

## [0.50.0] - 2026-12-16

- A Nézet menüben kapcsolhatók a rejtett képek és mappák, a gyűjteményjelszó védelmével (#461).

## [0.49.0] - 2026-12-16

- A Nézet menü Kis indexképek és Normál indexképek tétele már működik (Ctrl+1, Ctrl+2), a pipa a rács tényleges méretét mutatja, a csúszkával beállítottat is, és a menük pipája a PicasaPy-éval egyező alakú lett (#528).
- A szövegmezők jobb gombos menüjében a Visszavonás újra szürke lesz, miután minden szerkesztést visszavontak (#530).

## [0.48.0] - 2026-12-16

- Az új kép megnyitása után az olvasatlan jelölés akkor sem tér vissza, ha a megnyitás közvetlenül az indexfrissítés vagy a kilépés előtt történik (#521).
- Működik a Keresés a lemezen (Ctrl+Enter): a Fájl és a Mappa menüből, a kép és a mappa helyi menüjéből a rendszer fájlkezelője nyílik meg a kijelölt képpel (Linuxon a mappájával), illetve a mappával (#527).

## [0.47.0] - 2026-12-16

- Nyitott képnézőnél az állapotsor a nézett kép adatait írja ki (mappa és név, dátum, képméret, fájlméret, sorszám, címkék), a bal és a jobb nyíl pedig a mappán belül lapoz; a fontosabb üzenetek közben is látszanak, és a néző a képtár frissülésekor ugyanazt a képet mutatja tovább (#391).

## [0.46.0] - 2026-12-16

- A keresőmezőn és a Picasa-átvétel mappamezőjén jobb kattintásra megnyílik a szövegmenü (Visszavonás, Kivágás, Másolás, Beillesztés, Törlés, Az összes kijelölése), a PicasaPy-hoz hasonlóan (#516).

## [0.45.0] - 2026-12-15

- A Társítás hibaablaka ("A fájlművelet nem sikerült") a PicasaPy kinézetét követi, és billentyűzettel is zárható: a Szóköz és az Esc bezárja, a Tab, a Shift+Tab és az Enter nem tesz semmit; a választóban a Ctrl+Tab a Mégse gombra lép (#519).

## [0.44.0] - 2026-12-15

- Az olvasatlan mappa félkövér marad a program újraindítása után is, amíg meg nem nyitod (#502).

## [0.43.0] - 2026-12-15

- A Társítás-választóban a Tab és a Shift+Tab a Mégse és a Megnyitás gomb között lépteti a fókuszt (nyitás után az első a Mégse), a Szóköz pedig a fókuszált gombot nyomja meg, mint a PicasaPyban; az Enter és a nyilak nem tesznek semmit (#491).
- Az oldalsáv félkövérrel szedi azt a mappát, amelybe új kép érkezett, amíg meg nem nyitod, ahogy a PicasaPy is. (#499)

## [0.42.0] - 2026-12-15

- Az állapotsor előkészült a néző rövid szövegére és a kollázs készítése közbeni várakozó szövegre; a szerkesztőpanel és a kollázskészítés bekötéséig ezek a felhasználónak még nem látszanak, a mostani kijelzés változatlan (#501).
- A mappák újratöltésének tesztje nem bukik el többé véletlenszerűen: minden teszt saját ideiglenes mappát kap (#513).

## [0.41.0] - 2026-12-15

- A felülethűségi tesztek most a repóban tárolt PicasaPy-referenciaképekkel futnak (#496).
- A hibasáv-mérések most külön kezelik a színindexelési tájékoztatást és a hibaüzenetet (#497).
- A Keresés almenü elrendezése és megnyitáskori kijelölése a PicasaPy-hoz igazodik (#498).

## [0.40.0] - 2026-12-15

- A szimbolikus linkkel kizárt mappa az indulás után és a Mappakezelő megnyitása után sem jelenik meg az oldalsávban (#488).
- A kép helyi menüje ugyanolyan széles, mint a PicasaPy-ban, ezért a Társítás almenü ugyanott nyílik, és az almenü első sora a PicasaPy kékjével emelődik ki. (#490)

## [0.39.0] - 2026-12-15

- Az állapotsor a képfájlba írt IPTC-kulcsszavakat is kiírja a `Címkék:` szakaszban, a rácsban és a képnézőben is, nem csak a `.picasa.ini` címkéit. (#500)

## [0.38.0] - 2026-12-15

- A hosszú állapotsori felirat a PicasaPy kétlépcsős rövidítésével követi az ablakméretet (#477).

## [0.37.0] - 2026-12-12

- Windowson a kép helyi menüjének Társítás almenüje a fájltípushoz társított programokat mutatja, és a választott program a képpel indul; az almenü végén a rendszer saját Társítás párbeszédét nyitó pont áll. (#395)

## [0.36.0] - 2026-12-12

- A Mappakezelőben kizárt mappa és alfái képei eltűnnek a rácsból, az oldalsávból és a keresésből, parancssori gyökérrel indított programban, szimbolikus linkes gyökérnél és az egyszer keresett mappánál is; album nézetben mentett kizárás után az albumon kívüli mappák sem tűnnek el; ha a kizárás után egyetlen kép sem maradna, a PicasaPy szerint a korábbi állapot marad (#373).

## [0.35.0] - 2026-12-12

- A nézetváltó most két ikongombként jelenik meg az eszköztár bal oldalán. (#478).

## [0.34.0] - 2026-12-12

- A hibasáv most a menüsor alatt, a PicasaPy-mért helyen jelenik meg (#472).

## [0.33.1] - 2026-12-12

- A Picasa-átvételi és elválasztó felületi próbák terhelés alatt is megvárják a háttéreredményeket. (#464).

## [0.33.0] - 2026-12-12

- A menük a PicasaPy kinézetét követik: az almenükben egyszerre csak egy sor kiemelt, és a kijelölést az egér viszi tovább, a gyorsbillentyű és a menü jobb széle közt pedig a PicasaPy-val azonos hely van. (#460)

## [0.32.0] - 2026-12-11

- A színes keresés az első alkalommal sem akasztja meg a programot: a képek színe a háttérben készül el, a tájékoztató sáv mutatja, hány képnél tart, a Leállítás gombbal megszakítható, a végén pedig a találati lista magától kiegészül (#455).

## [0.31.0] - 2026-12-11

- A keresőmező a PicasaPy szerinti méretben és helyen áll az eszköztár jobb szélén, és a keresési beállítások legördülője is a mező jobb széléhez igazodva nyílik (#462).

## [0.30.0] - 2026-12-11

- A Picasa-adatátvétel a rejtett mappák jelszavát mappánként azonnal átveszi és elmenti (akkor is, ha egy későbbi lépés hibázik), a meglévő saját jelszót nem írja felül, és a hibás névjegy-XML-ről naplóbejegyzést ír (#439).

## [0.29.0] - 2026-12-11

- A Picasa-adatbázis átvétele pontosabban követi a PicasaPy viselkedését (útvonal-leképezés, üres mappanév, wordhash-sorrend, névjegyek, hibaszövegek): a nem szabványos kódolású mappanevek nem mosódnak össze, a lógó linkek és a hálózati meghajtók útjai helyesen egyeznek, és a lassú meghajtólekérdezés nem akasztja meg az adatbázist. (#450)

## [0.28.0] - 2026-12-11

- A keresőmezőben megjelent a PicasaPy `⌄` gombja a két kapcsolóval (csak arcos fotók, csak másodpéldányok), a csillag melletti arcgomb pedig mostantól működik. (#443)

## [0.27.0] - 2026-12-11

- A szín szerinti menüpontok és a color: keresés most szűrik a képeket (JPEG, PNG, TIFF, BMP, GIF, WebP, és beágyazott előnézet alapján a nyers képek is), a pillanatnyilag olvashatatlan képet a következő színkeresés újra megpróbálja, és a TIFF, BMP, GIF és WebP képek bélyegképe is látszik a képrácsban. (#444)

## [0.26.0] - 2026-12-11

- A képrács ékezetes feliratokat is helyesen olvas, a TIFF-fájlokból pedig csak a szükséges metaadatot tölti be, és a ritkább szerkezetű fájlok (BigTIFF, csonka vagy al-képes TIFF) dátuma, felirata és helye is úgy jelenik meg, mint a PicasaPy-ban (#430).

## [0.25.0] - 2026-12-11

- A Picasa-adatátvétel a régi Picasában még meg nem nevezett arcokat is átveszi a program indexébe, és a mappák újraolvasása után is megtartja őket. (#442)

## [0.24.0] - 2026-12-10

- A képtálcán megjelentek a kimeneti gombok a PicasaPy helyén, eszköztippel: Nyomtatás, E-mail, Exportálás, Megosztás, Kollázs, Mozgófilm, és széles ablakban a megszűnt szolgáltatások (papírkép-rendelés, Blogger) gombjai. Ami még nem működik, tiltva látszik; keskeny ablakban a „További lehetőségek...” gomb menüje mutatja a ki nem férő gombokat (#445).

## [0.23.0] - 2026-12-10

- A régi Picasa kulcsszavai, helyei, arcnevei és kézi sorrendjei a fotók melletti `.picasa.ini` fájlokba kerülnek; a módosított videódátumok az indexbe íródnak. (#408).
- Ha egy kép sérült, a Diavetítés fekete diát mutat, nem próbálja újra meg újra beolvasni, és a beállított idő után a szokott módon lép tovább, ahogy a PicasaPy is. (#441)

## [0.22.0] - 2026-12-10

- Ha a bal oldalsáv elválasztóját még a mentett beállítások betöltése előtt elhúzod, a húzott szélesség marad meg és mentődik. (#432)

## [0.21.0] - 2026-12-10

- Teljes képernyős diavetítés (Ctrl+4) kezelősávval és átmenetekkel, valamint a lejátszás indítása az Időrendből (#403).

## [0.20.0] - 2026-12-10

- Első indításkor a program megkérdezi, hol keressen képeket (a Dokumentumok, a Képek és az Asztal mappái, vagy a teljes számítógép), és csak a Folytatás után kezdi a beolvasást. Korábbi telepítés frissítésekor a meglévő képtár frissítését vagy az újrakeresést kínálja fel, a frissítés után pedig a régi Picasa adatainak átvételét (#410).
- Mappa megadása nélkül indítva a program a mentett figyelt mappákat olvassa be, parancssori mappával csak azt (#410).
- A régi Picasa adatainak átvételi ajánlata akkor is megjelenik, ha induláskor épp nyitva van a Picasa-adatok ablak, és a Windows- és Wine-útvonalak szélső esetei a PicasaPy szerint alakulnak át (#428).

## [0.19.0] - 2026-12-10

- Átvehetők a régi Picasa adatai: induláskor a program megkeresi a régi Picasa-telepítést, és felajánlja a figyelt mappák átvételét (jelölőnégyzetes lista, kézi tallózás, "Most nem"); az Eszközök menüből megnyitható a Picasa-adatok ablak. Az adatbázis tényleges beolvasása a következő kiadások egyikében jön (#333).
- A képrács Felirat, Címkék és Felbontás módja a PicasaPy szerint mutatja a kép beágyazott feliratát és címkéit (ha nincsenek, a Picasa-mappában tároltakat), illetve a kép felbontását (#398).
- A bal oldalsáv és a képrács közti elválasztó egérrel húzható, és a beállított szélesség újraindítás után is megmarad (#413).

## [0.18.0] - 2026-12-10

- A felület feliratait (a Georgia betűs mappafejléc kivételével) a programba ágyazott Open Sans betű rajzolja, mint a PicasaPy-ban, ezért a szöveg szélessége és kinézete a rendszer betűitől függetlenül ugyanaz Windowson és Linuxon (#419).

## [0.17.0] - 2026-12-09

- Az Eszközök ▸ Mappakezelő menüpont és az Alt+E, majd M gyorsbillentyű megnyitja a Mappakezelőt PicasaPy-val egyező Open Sans betűtípussal; a fa soronként nyílik, a figyelt mappák listájából választott mappáig magától kinyílik és odagörget, a képtáron kívüli figyelt mappák újraindítás után is beolvasódnak és figyeltek maradnak, a kizárt mappa eltűnik az oldalsávból, a sikertelen mentést a párbeszéd jelzi, az arcadatot tartalmazó, képtáron kívüli figyelt mappa arckizárása is megerősítést kér, és az Alt+gyorsbetű minden főmenüt megnyit, nyitott menünél a másik főmenüre vált, a tételt pedig a sima gyorsbetű váltja ki, ahogy a PicasaPy-ban (#360).
- A képrács alatti sávban a bélyegméret-csúszka a PicasaPy szerinti vájattal, fogantyúval és helyen áll, mellette a képtálca doboza látszik, és kattintásra vagy húzásra a fogantyú a kurzor alá ugrik (#415).

## [0.16.0] - 2026-12-09

- Az Időrend albumkártyáinak dátuma az első tagságkor rögzül, a névrendezés pedig a PicasaPy Unicode casefold szabályát követi (#404).
- A képrács mappafejléce a mappa `.picasa.ini`-jében tárolt leírást mutatja és menti (a sikertelen mentést piros hibasáv jelzi), a ☆ gomb a PicasaPy szerint a kijelölés vagy a mostani mappa csillagozott képeit jelöli ki, a még nem működő fejlécgombok pedig halványan, tiltva látszanak (#414).

## [0.15.0] - 2026-12-09

- A ritka TIFF/WEBP tájolás- és tömörítés-típusok (FLOAT, RATIONAL), a nem szöveges, nem üres 0x9003 dátumcímke megállító hatása és a GPS-mérés a régi program `read_file_metadata` viselkedését követi (#249).
- Működik a kép jobb gombos menüjének Társítás (Megnyitás ezzel) pontja: az almenü a kép típusához a rendszerben társított programokat mutatja, és a kiválasztott program megnyitja a képet (#332).
- A Társítás... pont saját választóablakot nyit a programok listájával, Megnyitás és Mégse gombbal; a Mégse, az Esc és az ablakon kívüli kattintás indítás nélkül zárja be (#332).
- A választóban elfogadott programot a PicaRust képtípusonként megjegyzi, és legközelebb, újraindítás után is, azt jelöli ki (#332).
- Windowson az almenü helyett egyetlen Társítás pont van, amely a rendszer saját „Megnyitás ezzel” párbeszédét nyitja meg (#332).
- Ha a program nem indítható el, vagy a kép közben eltűnt, hibaablak mondja meg; ha egy társítás magát a képet indítaná programként, a PicaRust biztonsági okból nem futtatja (#332).
- Az alsó állapotsor a PicasaPy-t követi. Egy kijelölt képnél a nevét, dátumát, felbontását és méretét írja; több kijelölt képnél, kijelölés nélkül pedig a teljes látható nézetre a darabszámot, a dátumot vagy dátumtartományt, a lemezméretet és a címkéket. Háttérmunka közben a munka neve látszik (mappák betöltése, módosult mappák szinkronizálása, bélyegképek készítése, arcok keresése). A sáv kék, középre zárt, félkövér fehér felirattal, a mappák száma pedig a mappalista fejlécébe került. (#377)
- A Legutóbb frissítve album több mappából érkező képeit a katalógussorrend fordítottjában jeleníti meg (#378).
- Az Időrend a mappák mellett a nem üres albumokat és a „Legutóbb frissítve” albumot is kártyaként mutatja; albumkártyáról kilépve az album nyílik meg, az első képét kijelölve. (#380)
- Az Időrend mappakártyájának dátuma a látható képek legkorábbi ideje (a mappa kézi dátuma és a rejtett képek nem számítanak), a dátumsáv két vége pedig a legrégebbi és a legújabb dátum. (#380)
- Az Időrend dátumsávját húzva a fogantyú az egeret követi, és csak a felirat mutatja a kiválasztandó kártyát; a kártyák a gomb felengedésekor indulnak el oda. (#380)
- Az Időrend mappakártyájának képkötegében a rejtett képek nem jelennek meg. (#380)
- Az Időrend nem ugrik a kártyára: nyílra, lapozógombra és görgőre 2 másodperc, kártyakattintásra és a dátumsáv elengedésére 4 másodperc alatt siklik oda, a kijelölés a megálláskor vált, a háttér és a felirat pedig átúszik. (#380)
- Az üres képtár Időrend-üzenete a PicasaPy-hoz hasonló borostyán sávban jelenik meg, Bezárás gombbal, és 8 másodperc után tűnik el. (#380)
- A képtár csillagjelvénye külső változtatás után újraindítás nélkül frissül. (#384).
- A bélyegkép csillagjelvénye méretben, színben és helyben a PicasaPy-t követi: fekvő és álló képnél is a kép fehér keretének jobb alsó sarkában áll, körvonal nélkül. (#384).
- Az albumban a kép helyi menüje az „Eltávolítás az albumból” tételt a Picasa mérésének megfelelően a „Keresés a Picasában” után mutatja. (#387)
- A képrács és az öt bélyegfelirat-mód képernyőképes PicasaPy-összevető tesztje és mintakészítője elkészült (#389).
- A képrács bélyegképe a fénykép EXIF-tájolása szerint, forgatva és tükrözve jelenik meg: az álló képek állva látszanak. A korábban elkészült bélyegképek egyszer újra elkészülnek (#399).
- A képrács eszköztára, kártyakerete, fejléce, alsó tálcája és cellaszélessége a PicasaPy méreteit követi; a mappafejlécen ikon, név, dátum és gombsor látszik, a rács jobb szélén 10 px-es görgetősáv áll album-ugró gombokkal (#400).
- A TIFF-metaadat-olvasó a síkonként tárolt szélső képeknél is a PicasaPy értékeit adja, és a JPEG/PNG képek 8 bájtos tájolásértékét is felismeri (#401).
- A síkonként tárolt TIFF fordított bitsorrenddel (FillOrder 2) és a ritka mintaelrendezésekkel (ExtraSamples levágása, SampleFormat, LONG8 mutatók) is a PicasaPy értékeit adja (#407).

## [0.14.0] - 2026-12-08

- A Nézet menü bélyegfelirat-pontjai (nincs, fájlnév, felirat, felbontás, címkék) átállítják a képrács feliratát; a kiválasztott pont pipát kap, és a beállítás újraindítás után is megmarad.
- Üres mappában az Összes kijelölése szürke.
- Shift-kijelölésnél a horgonymappa marad aktív, az explicit képernyőkép-feliratmód felülírja a tárolt beállítást, és a Nézet menü pipája a választott módot jelzi (#359).
- A teljes mappafában a rendszermappák már nem szerepelnek kétszer a meghajtó fáján belül (#368).
- Album-nézetben a kép jobb gombos helyi menüje a PicasaPy szerinti album-nézetbeli tételeket mutatja (megjelenik az Eltávolítás az albumból és a Keresés a PicaRustban, a Mappa felosztása itt... és a Törlés a lemezről elmarad) (#371).
- A csillagos képek rácsbeli bélyegképein megjelenik a PicasaPy méretű jelvény. (#376).

## [0.13.0] - 2026-12-08

- Működik az Időrend nézet: a Nézet menü Időrend pontjáról vagy a Ctrl+5 billentyűvel nyílik teljes képernyőn, a mappák dátum szerinti kártyakötegekben látszanak. Lapozni a nyílbillentyűkkel, a görgővel, a lapozógombokkal, a dátumsávon vagy egy kártyára kattintva lehet; Esc vagy a kilépés gomb a kiválasztott mappánál tér vissza a könyvtárba. A diavetítés indítása még nem érhető el. (#375)

## [0.12.0] - 2026-12-08

- A bal oldalsáv tetején megjelent az Albumok szakasz (Legutóbb frissítve, Csillagozott képek és a felhasználói albumok); az albumra kattintás az album képeit mutatja a rácsban, a mappára kattintás visszatér a teljes képtárhoz. A darabszámok és a nyitott album futás közben is követik az új, törölt, csillagozott és albumba tett képeket; sok albumnál a szakasz görgethető (#362).

## [0.11.0] - 2026-12-08

- A menük a PicaRust nevet használják, a mappa menüje kezeli a kijelölést. (#365).

## [0.10.0] - 2026-12-08

- A teljes mappafa elején a gép rendszermappái állnak rögzített sorrendben (Képek, Zene, Videók, Dokumentumok, Asztal), a kép nélküliek is; az oldalsáv borítói előre betöltődnek, és kilépéskor a program legfeljebb 2 másodpercig megvárja a nézetbeállítások mentését (#352).

## [0.9.0] - 2026-12-08

- Jobb kattintásra megnyílik a bélyegkép helyi menüje a rácsban és a mappa helyi menüje a bal oldalsávban; a menüt az Esc és a mellé kattintás bezárja. Ha a kép nem volt kijelölve, a jobb kattintás azt jelöli ki, a kijelölt képen pedig a kijelölés megmarad. Ma a „Megjelenítés és szerkesztés” működik, a még el nem készült pontok szürkék. (#357)

## [0.8.0] - 2026-12-08

- Működik a keresés: a felső sáv keresőmezőjébe gépelve a rács a név (fájl vagy mappa) szerinti találatokra szűkül, a mezőt kiürítve, a × gombbal vagy Esc-kel visszaáll a teljes képtár. A csillagos és a videós szűrőgomb is használható, egyszerre legfeljebb egy; az arcos gomb még nem aktív. (#355)
- Keresés közben a kijelölés (kattintás, Shift, Ctrl+A) csak a látszó képekre vonatkozik. A keresőmezőn kívül az Esc előbb a kijelölést szünteti meg, a következő lenyomás törli a keresést. (#355)

## [0.7.0] - 2026-12-07

- A rács képkijelölést és bélyegképméret-csúszkát kapott, az üres képtár pedig megjeleníti az üres állapotot; az Összes kijelölése menüből és Ctrl+A-val is működik (#346).

## [0.6.0] - 2026-12-07

- A főablakban megjelent a menüsor a nyolc főmenüvel (Fájl, Szerkesztés, Nézet, Mappa, Kép, Létrehozás, Eszközök, Súgó). Ami mögött még nincs funkció, az szürke. Ma működik a Fájl ▸ Kilépés, a nézőből a Nézet ▸ Könyvtárnézet (és az Esc), a Nézet ▸ Mappanézet tételei, valamint a Ctrl+Home és a Ctrl+End, amely a rácsot a könyvtár elejére, illetve az utolsó mappához görgeti (#350).
- Az ablak tetején lévő különálló Nézet gomb helyét a menüsor vette át; a mappalista nézetmenüje a hasáb fejlécének gombjáról nyílik (#350).
- A `picarust --kepernyokep` új `--menu` kapcsolója egy megnevezett menüt lenyitva rajzol (például `--menu menuView`) (#350).

## [0.5.0] - 2026-12-07

- A gyorsbillentyű-modell a Ctrl+3 Kép-menürekordját a könyvtári rácshoz köti, albumokban is engedélyezi a Ctrl+Shift+P-t, lefedi a Home, End és projektlap-billentyűket, dokumentálja a PicasaPy-eltéréseket, és elhagyja a Shift+Delete többletkötést (#320).
- A mappapanel törlési, eltávolítási, gyűjtemény- és személyalbum-műveleteihez megerősítési modell készült (#325).
- A modell memóriában kezeli az adatbázis következő indításra szánt helyét, és elutasítja az adatgyökér vagy gyorsítótár alatti célokat (#327).
- A gyűjtemény jelszavának modellje: jelszóbekérés, elfogadás és elutasítás, jelszó megadása, cseréje és törlése, a rejtett mappáknál erősebb védelem, és a tárolandó lenyomat. A mappa elrejtése után, ha a rejtett mappáknak még nincs jelszava, a modell felajánlja a jelszó megadását; az ajánlat a „Ne kérdezzen újra.” jelölővel elnémítható. A felületbe még nincs bekötve (#329).
- Elkészült a Mappakezelő figyelmeztetéseinek és megerősítéseinek modellje: a teljes meghajtó figyelésének figyelmeztetése, a figyelt mappa eltávolításának és az arcokat törlő arcfelismerés-kizárásnak a megerősítése, az elutasított választás üzenete, valamint az OK, a Mégse, a Súgó és az Esc viselkedése. A mappa állapotát a legközelebbi saját bejegyzés adja, ezért a külön figyelt vagy az arcfelismerésből külön kizárt almappa a szülőre vonatkozó döntés után is megmarad. A modell lemezre nem ír; a felületre még nincs bekötve (#335).
- A `picarust` parancs `--kepernyokep` (valamint `--meret`, `--kepek`, `--aktiv-mappa`, `--allapot`, `--nezo`) kapcsolóval megjelenítő nélkül, a Slint szoftveres megjelenítőjével PNG-képernyőképet készít a főablakról, és a két PNG-t küszöbbel összevető segéd is elkészült (#341).
- A bal oldali mappalista és a Nézet ▸ Mappanézet menü működik: egyszerű és fanézet, egyszerűsített fanézet a figyelt mappákkal és a rendszermappákkal, összecsukható ágak, képszám, rendezés (dátum, legutóbbi változtatások, méret, név, fordítva), gyorsmappák a célsor felfedésével, 13 menütétel pipákkal és tiltásokkal; a nézetbeállítás a következő induláskor is megmarad (#342).

## [0.4.0] - 2026-12-07

- Elkészült a rács bélyegkép-feliratának modellje: a nincs, fájlnév, felirat, címkék és felbontás mód szövege, a feliratsáv magassága és a választás tárolása a PicasaPy szerint; a felületre még nincs bekötve (#305).
- Elkészült a biztonsági mentés párbeszédeinek modellje: az új és a szerkesztett mentési készlet űrlapja (név, mentés típusa, célhely, fájlszűrő), a készlet törlésének megerősítése, a mentés sávjának gombállapotai és a mentés visszaállításának párbeszéde. A modell lemezre nem ír; a készletek mentése, a másolás és a felület még nem készült el (#310).
- Elkészült a Címkék panel felület nélküli modellje, az Autofill kihagyja a csak szóközös gyorscímke-jelöltet, és a mentett címkék belső szóközei megmaradnak (#311).
- A mappafigyelő a PicasaPy szerint kezeli a listázható, de be nem járható (`r--`) mappát: a képei eltűnnek a rácsból, az almappáinak képei megmaradnak. (#316)
- A kiürült, de a szülőjétől eltérő fájlrendszeren ülő mappa (élő, üres csatolási pont vagy oda mutató link) képei megmaradnak a rácsban, mert a program leválasztottnak tekinti. Windowson ezt az eltérő meghajtóbetű vagy hálózati megosztás alapján ismeri fel, a mappába csatolt kötetnél nem. (#316)
- Ha egy mappában csak egyes képek adata nem olvasható (például törött fájllink), a mappafigyelő a PicasaPy szerint ezeknek a korábbi adatait tartja meg a rácsban, a mappa többi képe és az almappái pedig tovább frissülnek. A korábban nem látott hibás kép nem jelenik meg. Ha a mappa egyetlen képe sem olvasható, a mappa kimarad a rácsból, az olvasható almappái megmaradnak. (#316)
- A gyorsbillentyűk modellje a képtálca helyi menüjének billentyűit is ismeri: a `Ctrl+R`, a `Ctrl+Shift+R`, a `Ctrl+Enter` és az `Alt+Enter` a tálcán kijelölt képekre hat (#318).
- Elkészült a mappalista nézetmenüjének modellje: a lapos és fanézet, az egyszerűsített fanézet, a gyökérválasztás (Desktop, My Documents, My Pictures, My Computer), a rendezések, a fordított sorrend és a bélyegkép-kapcsoló állapota, menüpipái, engedélyezése és tárolása a spec és a PicasaPy szerint; a felületre még nincs bekötve (#324).
- Elkészült a gyorscímkék beállításának és a Címkék párbeszédnek a felület nélküli modellje: tíz gyorscímke-hely, a két legfelső hely fenntartása a legutóbbi címkéknek, egyszeri automatikus kitöltés az üres helyekre a gombnyomáskor lekérdezett címkékből, valamint címke hozzáadása és levétele a kijelölt képeken. A legutóbbi címkék jelölőnégyzete az eredeti Picasa szerint a kattintáskor mentődik, a Mégse csak a beírt mezőket veti el. A képernyőn még nem jelenik meg. (#331)
- Elkészült a geotagok törlésének és a hely módosításának megerősítő párbeszédmodellje (a menübeli és a panelbeli törlés, a helybeállítás küszöbszabályai, a térképre ejtés párbeszéde, valamint a választás utáni teendők); a lemezre írás és a felületi bekötés külön feladat (#334).

## [0.3.0] - 2026-12-05

- A mappalista rendezéséhez az indexből előállnak a PicasaPy szerinti dátum-, darabszám-, méret- és változássorok (#223).
- A Picasában rejtettként megjelölt mappa (`P2category=Hidden Folders` a mappa ini-fájljában) az index frissítésekor rejtetté válik (#223).
- Az 1970 előtti módosítási idejű képek a valódi idejükkel kerülnek az indexbe; korábban mind 1970. január 1-jeinek számítottak, és két ilyen időpont közötti módosítás észrevétlen maradt (#223).
- Az index frissítése a többi képet is menti, ha egy fájl a bejárás után változik, a változott képet pedig a következő körben olvassa újra (#247).
- Az első indítás mappalistája Windowson a hiányzó vagy üres USERNAME és a záró perjeles USERPROFILE esetén is az ntpath.expanduser szerint oldja fel a ~név utakat, Linuxon pedig csak a közvetlen csatolási gyerekeket veszi fel (#252).
- A mappafigyelő megtartja a rácsot akkor is, ha a gyökérben csak nem kép fájl vagy üres mappa marad, és a néző követi a kiesett sorszám újbóli feltöltését (#254).
- Ha a betöltés befejezése után a rácsban egyetlen kép sincs, a közepén megjelenik az „A program nem talált fotókat” felirat. (#255)
- A JPEG és PNG EXIF-olvasása követi a kiterjesztett TIFF-fejlécek és a nulla IFD-eltolás Pillow-viselkedését (#260).
- A JPEG GPS-olvasó a 0xC8 és 0xF0-0xFD jelölőket hossz nélkül, a következő jelölőig pásztázva kezeli (#262).
- A WebP és a TIFF képek XMP-adataiból a személyneveket és az objektívnevet a PicaRust a PicasaPyval egyezően olvassa (#263).
- A keresősáv csillagos, arcos és videós szűrése, a keresőszöveggel együtt is, kiszámolható; az arcszűrő minden bejelölt arcot számol, a névjegy nélküli mappákban is; a gombok a keresősávban később jelennek meg (#268).
- A kiadások mellé felkerül a letölthető Windows-program (picarust.exe, tömörítve) (#271).
- A Windows-program telepítővel is letölthető (PicaRust-Setup), amely a Programok mappába telepít, így ott is elindul, ahol a gép a letöltött exe-t tiltja (#274).
- Elkészült a főablak gyorsbillentyűinek felület- és állapotfüggő modellje, a menüsor kiírt kötéseinek gépi összevetésével (#276).
- Az Időrend kártyalistája, dátumsávja és kezelése önálló modellel működik (#277).
- Elkészült a képtálca memóriabeli adatmodellje a megtartott és kijelölt elemekkel, a törlési átmenetekkel és a vezérlők engedélyezésével (#278).
- Elkészült a mappa tulajdonságai párbeszéd (név, dátum, leírás, helyszín, zene) viselkedése a PicasaPy-jal egyezően; a programban még nem nyitható meg, és semmit nem ír a képtárba (#279).
- Elkészült a mappalista albumainak listáját, sorrendjét és tagságát előállító modell. (#280).
- Ha a képtárból az utolsó kép is eltűnik, de valamelyik bejárt mappában megmarad a `.picasa.ini` vagy a `Picasa.ini`, a rács a PicasaPy szerint kiürül. (#282)
- A Windows-útkezelés illeszkedik a mért UNC, meghajtóváltási és felhasználónév-feloldási esetekhez (#284).
- A Windows-útkezelés ritka határesetei (záró elválasztós hálózati út, üres név, `\:x` alak, nem ASCII meghajtóbetű) is a PicasaPy szerint működnek (#291)
- A számított mappadátum figyelembe veszi a kézi képdátumot és az első látáskori fájlidőt (4-es sémaverzió), a sémavizsgálat pedig az aktuális verzión is ellenőrzi a méret- és időoszlop típusát (#297).
- Elkészült a képek mappába áthelyezésének és másolásának felület nélküli modellje a megerősítő és névütközési párbeszédekkel, az átnevezési/kihagyási tervvel és a kötegösszegzővel (#302).
- Elkészült a képek dátumát és idejét módosító párbeszéd modellje: a kiválasztott képek idejéből előnézetet és képenként új időt számol eltolással vagy azonos időre állítással, az érvénytelen dátumot és a tartományon kívüli eredményt elutasítja; a párbeszéd felülete még nem készült el (#304).
- A mappafigyelő ugyanazokkal a szabályokkal járja be a képtárat, mint az induló beolvasás és a PicasaPy: követi a szimbolikus linkes almappákat, a rejtett és a gyári névszűrővel kizárt almappák (például `temp`, `Originals`, `thumbs`) képei nem jelennek meg, és ha az utolsó kép eltűnése után csak ilyen kizárt almappa marad, a rács kiürül. (#306)
- Elkészült az importálás paneljének modellje: a forrásból, a kijelölt képekből és a célmappa nevéből előállítja a tippsort, a gombok állapotát, az előnézetet (lapozás, csillag, forgatás, kizárás, a másodpéldányok kizárása) és a forrás törlése előtti figyelmeztetést; a panel felülete és maga a másolás még nem készült el (#309).
- Az Időrend bemenetének előállítása a mappa- és albummodellből az eredeti `+0x148` sorrendben, az üres és `root` nevű sorok kiszűrésével (#313).

## [0.2.0] - 2026-12-03

- A képek IPTC-képaláírása és kulcsszavai, valamint az EXIF szerzője és szerzői joga a régi programmal egyezően kiolvasható; a képtárba és a felületre kötés külön feladat (#209).
- A képtár indexe a képek dátumát, tájolását, méretét, csillagát, rejtettségét, feliratát és GPS-helyét is megőrzi; a GIF, BMP, TIFF és WEBP képeknél ezek a mezők még üresek (#225).
- Az első indítás mappalistája a PicasaPy méréseit követi, és a fel nem oldható XDG-tilde esetén hibával tér vissza (#226).
- Az idő-csúszka korhatára és felirata a régi programmal egyezően kiszámolható; a csúszka a keresősávban később jelenik meg (#235).
- A Mappakezelő mentésének sorrendje és az arcfelismerésből kizárt mappák változásainak nyilvántartása a régi programmal egyezően le van írva; a felületre kötés külön feladat (#236).
- A rács követi a lemezen törölt, átnevezett, új és módosított képeket (#237).
- A képtár bejárása kihagyja a rejtett almappákat, követi a szimbolikus linkeket körök nélkül, alkalmazza a PicasaPy névszűrőit és a csak ini-t tartalmazó mappák kapcsolóját, miközben megtartja a kikapcsolt fájltípus-csoportok kezelését (#238).
- A GIF, BMP, TIFF és WEBP képek mérete, valamint a TIFF és WEBP képek tájolása, készítési dátuma és GPS-koordinátái is beolvasódnak (#240).
- A JPEG és PNG képekben tárolt XMP-személynevek és az XMP-ben megadott objektívnév a régi programmal egyezően kiolvashatók (#244).
- A sérült JPEG-ek IPTC- és EXIF-szövegei a PicasaPy viselkedéséhez igazodnak (#245).
- A Mappakezelő mentésének ellenőrzése három további, a régi programmal mért esetre is kiterjed: a kizárt mappa ki- és visszakapcsolására, valamint a hibás karakterkódolású kizárási és beolvasási listára (#250).
- Az almappák útvonalszűrését és célazonosság szerinti kettőzésvédelmét PicasaPy-mért tesztek védik (#256).
- A JPEG metaadat-olvasás hossz nélkül pásztázza a C8 és F0-FD jelölőket, ahogy a PicasaPy teszi. (#264).

## [0.1.0] - 2026-12-02

Az első kiadás: a fejlesztés eddigi állapota.

- A PicaRustnak napi kiadásai lehetnek: a kiadási őr a verziószámos címkét is engedi, és a változásnapló ezzel a kiadással indul (#242).
- Felállt a Rust-munkaterület és az automatikus ellenőrzés (formázás, fordítás, tesztek, licenc- és titokellenőrzés, Windows-csomag); program még nincs (#1).
- Átvette a PicaRust formátumleírásait, és rögzítette a teljes átírás alapelveit (#2).
- Előkészítette a képtárnéző alkalmazáscsomag átvételét (#8).
- A belső függőség- és CI-ellenőrzések most a tényleges csomag- és munkaneveket vizsgálják (#9).
- A mappafa és az arcnapló háttérszálon töltődik be, az ablak pedig azonnal megjelenik (#11).
- A bélyegképkészítés és az arckeresés a felülettől független csomagokba került. (#12).
- A hibás modell- és DLL-útvonalak, valamint a csonka JPEG hibakezelését célzó tesztek most a tényleges hibautakat ellenőrzik. (#15).
- Javult a képtár betöltés utáni állapotsora és a nagy mappák megjelenítése, az arckeresés pedig nem dolgozza fel újra a kész képeket. (#19)
- A folytatott mappabetöltés az előző ütem utolsó sorának változását is jelzi (#24).
- Képpontos effektlánc-feldolgozás és az Invert, Boost alap támogatása bekerült (#26).
- A képtár bejárását a független pr-scan csomag végzi (#29).
- A képtár két bejárása közötti változások észlelése a pr-scan csomagban (#33).
- A pr-index csomag SQLite-alapú, helyreállítható képtárindexet és ékezetfüggetlen fájlkeresést kapott (#34).
- A kanonikus, még meg nem írt effekt kihagyása után a renderlánc folytatódik (#36).
- A pr-index felismeri és újraépíti a hiányos vagy sérült SQLite-indexet, versenybiztos frissítést végez, a sérülésteszt pedig a program útvonal-kódolását használja (#39).
- Az index megőrzi a későbbi sémát, korlátozza a félretett változatokat, és jelzi a helyreállítás hibáit (#40).
- Az ismétlődő képútvonalaknál az utolsó bejegyzés számít, az eredmény pedig útvonal szerint rendezett (#41).
- A Sepia effekt most már a PicasaPy-val egyező szépia tónusra alakítja a képeket. (#45).
- A fekete-fehér effekt mostantól képpontra egyező kimenetet ad (#46).
- A Telítettség effekt most a PicasaPy szerint módosítja a képek színeit. (#49).
- A Színezés effekt a kép tónusát és színét a PicasaPy szerinti módon módosítja (#50).
- A pr-render most már a PicasaPy Kontraszt effektjét is feldolgozza, képpontra egyező kimenettel (#51).
- A rögzített effekt-elvárások 41 esetének lánca kiegészült a hiányzó szín- és kapcsolómezőkkel, így a valódi olvasó egyiket sem vágja el (#53).
- A gamma effekt a PicasaPy szerinti gammakorrekciót alkalmazza és a szint határait kezeli. (#55).
- A Szűrt fekete-fehér (`ansel`) effekt most feldolgozza a PicasaPy képszerkesztési láncának színszűrőjét. (#58).
- A Fehérpont effekt mostantól alkalmazza a kiválasztott szín alapján számított korrekciót. (#59).
- A régi desat szűrő most a PicasaPy-val egyező súlyozott fekete-fehéret renderel (#62).
- A Színhőmérséklet effekt mostantól a hideg-meleg és fehérváltás beállításait alkalmazza (#63).
- Az index helyreállítása újrapróbálja a Windowsos átnevezési ütközést, és sikeresen nyit akkor is, ha a régi indexek közül néhányat nem lehet törölni (#66).
- A Melegítés effekt mostantól a PicasaPy kimenetével egyező színtónust alkalmazza (#68).
- A Hőtérkép effekt most a PicasaPy-val egyező képet ad. (#70).
- Az Infravörös film (IR) effekt most a PicasaPy Fade-paraméterével egyezően renderel (#72).
- A Kéttónusú effekt mostantól a beállított két szín közötti tónusátmenetet alkalmazza (#74).
- A Vignetta effekt a PicasaPy szerint sötétíti a kép széleit; mind a négy rögzített esete képpontra egyezik (#76).
- A pr-render mostantól alkalmazza a 60-as évek effektet. (#77).
- A Sugaras telítettség effekt (`radsat`) mostantól működik a képfeldolgozó láncban (#79).
- A PicaRust képfeldolgozója támogatja a Sugaras színezés (`radtint`) effektet (#81).
- Az effektek üres képbemeneten is hiba nélkül adnak üres kimenetet. (#83).
- A Szélesvásznú effekt levágja és tónusozza a képet, majd mozivászon-sávokat ad hozzá (#85).
- A Keret effekt most már keretet rajzol a képekre. (#87).
- Az effekt-elfogadási teszt a kimeneti referencia saját méretét használja, és továbbra is elutasítja az eltérő kimeneti méretet. (#90).
- Az Orton-hatás most már a PicasaPy renderláncának paramétereivel jelenik meg a képeken. (#91).
- A Vetett árnyék effekt a PicasaPy-val egyező vászonra és képpontokkal jelenik meg (#95).
- Hozzáadta a Polaroid képhatást a renderelési lánchoz. (#96).
- Hozzáadta a Múzeumi paszpartu képhatást a renderelési lánchoz. (#100).
- Hozzáadta az Éjjellátó képhatást a renderelési lánchoz. (#102).
- Az Áttűnés (Cross Process) effekt képpontra a PicasaPy szerint működik (#103).
- A Neon effekt mostantól a PicasaPy kimenetével egyezik, a sarok- és színhatárokra is kiterjesztett ellenőrzéssel (#105).
- Hozzáadja a PicasaPy-val egyező Lomo-szerű képeffektet és paraméterkezelését (#107).
- Implementálja a Holga-szerű effektet a PicaRust renderelőjében (#109).
- A Ragyogás effekt képpontra a PicasaPy szerint működik (#110).
- Hozzáadta a Képpontnagyítás effektet a renderelési lánchoz (#111).
- A Ceruzarajz effekt feldolgozása bekerült a pr-renderbe (#114).
- Hozzáadta a Lágyítás effektet a renderelési lánchoz (#115).
- Hozzáadja a Ragyogás második változatának képpontonkénti feldolgozását. (#118).
- A HDR-szerű képeffekt mostantól a mentett effektek láncában is érvényesül (#120).
- Az Élesítés effekt feldolgozása bekerült a pr-renderbe (#121).
- Elkészült a Lágy fókusz (`radblur`) képpontos renderelése (#124).
- A `fill` Derítőfény effekt teljes képpontos feldolgozást és a PicasaPy-val egyező paraméterkezelést kapott (#125).
- Az Élesítés új változata (`unsharp2`) mostantól működik a renderelőben (#127).
- Az Elhomályosítás effekt a küszöbérték szerint simítja a képeket. (#130).
- A Képregény effekt feldolgozza a PicasaPy láncot (#132).
- A Helyi kontraszt effekt mostantól a PicasaPy paramétereivel módosítja a képet (#134).
- A Fókusznagyítás most már lefut a képeffekt-láncban. (#135).
- Hozzáadta a Matte képhatást a renderelési lánchoz. (#138).
- A Kerekített élek effekt mostantól a PicasaPy-vel egyező, kerekített sarkokat rajzol (#139).
- A pr-render mostantól feldolgozza a dir_tint Színátmenet effektet (#141).
- A pr-render most már feldolgozza a PicnikTint színezést a PicasaPy szabályai szerint. (#143).
- Hozzáadja a Poszterizálás képpontos feldolgozását a pr-renderhez (#145).
- Hozzáadtuk az Árnyék és kiemelés effektust a renderelési lánchoz. (#146).
- Hozzáadta a Szivárvány effektet a renderelési lánchoz (#147).
- Hozzáadta a PicasaPy-val egyező Irányított fényesség effektet (#151).
- Elkészült a Lineáris homályosítás effekt, a PicasaPy képpontjaival egyező megjelenítéssel (#153).
- A Finomhangolás effekt teljes lánca már a PicasaPy-val egyező képpontokat ad. (#156).
- Hozzáadta a PicasaPy-val egyező Irányított telítettség effektet (#158).
- Működik az automatikus fényerőhúzás és kontrasztkorrekció effektje (`autolight`) (#159).
- Hozzáadja a Háttérfényjavítás (backlight) effektet a képfeldolgozóhoz (#162).
- Elkészült az irányított élesítés effektje, amely a PicasaPy mért képpontjaival egyezik (#164).
- Az Automatikus szín effekt mostantól a PicasaPy lánca szerint javítja a kép színeit. (#165).
- A Színjavítások effekt a PicasaPy láncának megfelelően módosítja a képet. (#166).
- Az Automatikus kontraszt effekt mostantól feldolgozza az `autocontrast` lánclépést. (#169).
- Hozzáadta a Jó napom van képhatást a renderelési lánchoz. (#170).
- Hozzáadtuk a Finomhangolás második lépését a Picasa viselkedéséhez igazított színhőmérséklettel. (#172).
- Az automatikus derítőfény effekt mostantól feldolgozza az `autobacklight` lánclépést. (#173).
- A Filmszemcse (grain2) effekt képpontra egyezik a PicasaPy-jal, egymás után több szemcselépésnél is (#179).
- A Megvilágítási javítások (v1) (triple) effekt képpontra egyezik a PicasaPy-jal: a fényerő, a kontraszt és a derítőfény csúszkáját is alkalmazza (#181).
- A Szemcse (grain) effekt mostantól képpontra egyezik a PicasaPy kimenetével (#183).
- A Megvilágítási javítások (v2) (triple2) effekt képpontra egyezik a PicasaPy-jal: a derítőfény, a feketepont és a fehérpont csúszkáját is alkalmazza (#185).
- A Megvilágítási javítások (v3) (triple3) effekt képpontra egyezik a PicasaPy-jal: a derítőfény, a kiemelés és az árnyék csúszkáját is alkalmazza (#187).
- A Filmszemcse (Picnik-változat, picnikgrain) effekt képpontra egyezik a PicasaPy-jal, akkor is, ha előtte elhomályosítás vagy hasonló effekt fut (#188).
- A Polaroid, a Vetett árnyék és a Múzeumi paszpartu effekt elhomályosítás vagy hasonló alfaíró effekt után is képpontra egyezik a PicasaPy-jal (#190).
- A Képpontnövelés (picnikfocalpixelate) effekt képpontra egyezik a PicasaPy-jal (#192).
- A Ghoul Eye (reanimatedeyecolor) lépést a lánc a PicasaPy-jal egyezően kezeli; kijelölt szem nélkül a képet nem változtatja (#194).
- A Kiegyenesítés (tilt) effekt képpontra egyezik a PicasaPy-jal (#195).
- A képek készítési dátuma, tájolása és mérete kiolvasható JPEG- és PNG-fájlokból (#197).
- A mappalista fa-modellje elkészült: összecsukható ágak, részfánkénti képszám, egyszerűsített fanézet; a felület bekötése külön feladat (#200).
- A keresés több szóra, szó eleji egyezésre, kizárásra és mappanévre is működik, a PicasaPy szabályai szerint (#202).
- A `.picasa.ini` fájlok beolvashatók szerkezetbe, és módosítás nélkül bájtra ugyanúgy visszaírhatók (#204).
- A figyelt és a kizárt mappák listája, valamint a beolvasási lista beolvasható és visszaírható, a régi programmal azonos formában (#206).
- A mappalista a régi programmal egyező sorrendbe rendezhető név, dátum, méret és utolsó változás szerint, mindkét irányban; a mappák adatainak kiszámítása és a felületre kötés külön feladat (#208).
- A pr-meta kiolvassa az EXIF GPS-helyet, és kezeli a Picasa geotag-értékeit. (#210).
- A `.picasa.ini` képszakaszainak csillag-, rejtettség-, felirat-, forgatás-, tükrözés-, effekt- és albummezői a régi programmal egyezően kiolvashatók; a képtárba és a felületre kötés külön feladat (#212).
- A program menüsorának teljes tartalma (a nyolc főmenü tételei, feliratai és gyorsbillentyűi) a régi programmal egyezően le van írva; a menük a felületen egy későbbi lépésben jelennek meg (#213).
- A rács képsorrendje (dátum, név, méret, szín, kézi sorrend, albumsorrend) a régi programmal egyezően kiszámolható; a felületre kötés külön feladat (#214).
- A képtár bejárása a régi programmal egyezően ismeri fel a fényképeket, a RAW-fájlokat és a videókat, nem csak a JPEG- és PNG-képeket (#216).
- Az MP4 és MOV videók formátuma, képkockasebessége és hossza a régi programmal egyezően kiolvasható; a képtárba és a felületre kötés külön feladat (#217).
- A rács kijelölési szabályai (kattintás, Ctrl, Shift, keret, horgony) a régi programmal egyezően kiszámolhatók; a felületre kötés külön feladat (#219).
- A Canon és Nikon gépek objektív-azonosítója a régi programmal egyezően névre oldható; a képekből kiolvasás és a tulajdonságoknál megjelenítés külön feladat (#220).
- A jobb gombbal előhívható helyi menük teljes tartalma (a tételek, feliratok és gyorsbillentyűk) a régi programmal egyezően le van írva; a menük a felületen egy későbbi lépésben jelennek meg (#228).
- Ha egy fájltípus-csoport ki van kapcsolva, a képtár bejárása a régi programmal egyezően kezeli az ilyen fájlokat tartalmazó mappákat; a beállítás a felületen később jelenik meg (#230).
