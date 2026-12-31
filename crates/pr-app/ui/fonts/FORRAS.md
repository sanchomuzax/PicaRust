# A beágyazott Open Sans betűk forrása

A PicaRust felülete a PicasaPy-hoz hasonlóan az Open Sans betűcsaládot használja (#419). A két
fájlt az `ui/app.slint` ágyazza a programba, a Slint pedig a futtatható állományba teszi, ezért
a program a rendszer betűitől függetlenül ugyanazzal a betűvel rajzol Windowson, Linuxon és a
képernyőképes mérőkörnyezetben.

## Honnan

A fájlok a PicasaPy csomagolt betűi, bájtra változatlanul átmásolva:

- repó: a PicasaPy fejlesztői checkoutja, `src/picasapy/app/assets/fonts/`
- a betűk utolsó módosítása a PicasaPy-ban: 2026-08-12 (#526)
- a betű eredete: https://github.com/googlefonts/opensans (a betűk névtáblájában: `Version 3.003`,
  `3.003;GOOG;OpenSans-Regular` és `3.003;GOOG;OpenSans-Bold`)
- a betűk nem módosított statikus példányok (nem változtatható súlyú betű), a súly 400 és 700

## Fájlok

| fájl | méret (bájt) | SHA-256 |
|---|---|---|
| `OpenSans-Regular.ttf` | 122116 | `47ed1cfaa7ffca04a04ab850b2938fd52c09d1b44cfa3e2980878e166b0cbd87` |
| `OpenSans-Bold.ttf` | 122132 | `75367e6da7d914eaed87883ba51b2a2b5816b5cdbb39f96ec5c81a5b032bfd5a` |
| `OFL.txt` | 4390 | `9f0a8899914f5f8644db2d02ef80690bfd391080d9ea7f9de5c0d869bf867934` |

Az ellenőrzés: `sha256sum OpenSans-Regular.ttf OpenSans-Bold.ttf OFL.txt` ebben a mappában.

## Licenc

A betűk a SIL Open Font License 1.1 alatt állnak, a teljes, kitöltött szöveg az `OFL.txt`
(`Copyright 2020 The Open Sans Project Authors (https://github.com/googlefonts/opensans)`). Az
Open Sans-nak nincs fenntartott betűneve. A licenc megengedi a betű programba ágyazását és
terjesztését, amíg a licencszöveg a csomagban marad; a PicaRust kódja ettől függetlenül
GPL-3.0-only alatt áll. A betűt önmagában eladni nem szabad, módosított változata nem
használhatja az "Open Sans" nevet.

Az `OFL.txt` a PicasaPy-ban lévő, kitöltetlen sablonból készült: a sablon első öt sora (a
tulajdonosi nyilatkozat helye) egyetlen, kitöltött sorra cserélődött, a licenc szövege betűre
azonos.

# A döntött változat: `PicaRust Dolt`

A Slint szoftveres rajzolója nem dönt betűt, a PicasaPy lecsatolt mappasora viszont dőlt (a Qt
szintetikus dőltje, #1021). A két fájl az Open Sans két fájljából készül: a körvonalak a FreeType
ferdítésével (0,2126) dőlnek, a szélességek nem változnak, a tippelő táblák kimaradnak. A család
neve `PicaRust Dolt`, a licenc a fenti `OFL.txt`.

Előállítás ebben a mappában (fontTools 4.62.1): `python3 dolt_keszit.py`. A kimenet bájtra
ismételhető.

| fájl | méret (bájt) | SHA-256 |
|---|---|---|
| `PicaRustDolt-Regular.ttf` | 163692 | `666eda2aaf85f4552d797d65061cd3634e76c00e905be77cda4b3d75bf5f3387` |
| `PicaRustDolt-Bold.ttf` | 164188 | `748590ae578fb305351f45cf9948e1f130ce090f64f43b24520d114698351df9` |

# A beágyazott Liberation Sans forrása

Az eszköztipp (`ui/eszkoztipp.slint`, #445) betűje. A PicasaPy `PicasaStyle/ToolTip.qml` az
eredeti Picasából mért Arialt kéri; ahol az nincs telepítve, a Qt a metrikusan azonos
Liberation Sansszal rajzol. A Slint hiányzó családnál nem helyettesít rokonnal, ezért a
PicaRust ezt a betűt a programba ágyazza.

A félkövér, a dőlt és a félkövér dőlt változat a képre írt felirat (`text=`) rajzolásához kell (#724).

## Honnan

A Debian `fonts-liberation` 1:2.1.5-3 csomagjából, bájtra változatlanul átmásolva
(`/usr/share/fonts/truetype/liberation/`). A betű eredete:
https://github.com/liberationfonts (a névtáblában: `Version 2.1.5`).

| fájl | méret (bájt) | SHA-256 |
|---|---|---|
| `LiberationSans-Regular.ttf` | 410820 | `bade59d822652f76e6941aa87b40a87c13d1cc70db98ededb5011127efafd1d3` |
| `LiberationSans-Bold.ttf` | 414568 | `1b5f2da6f4cadce4c05b9ecebe3a6fcd374eb95ae443605e799f4c3287978939` |
| `LiberationSans-Italic.ttf` | 415920 | `93ff5260834141b6f9d8f2b846d427f3a5dc492dbdce8ebdad406e38a38f34bb` |
| `LiberationSans-BoldItalic.ttf` | 409108 | `352e9dc2be89f210dbd3c0fd5dfaf97135de70e0beb5f22378601861462493a7` |
| `OFL-Liberation.txt` | 4470 | `a0fd5cfba3c229577764b17de12f845663ee13021a138027218ebd905d2338f1` |

## Licenc

SIL Open Font License 1.1, a kitöltött szöveg az `OFL-Liberation.txt`. Fenntartott betűnév
(Arimo, Tinos, Cousine, Liberation): módosított változat ezeket nem viselheti, ezért a fájlt
nem szabad átalakítani (például karakterkészletre szűkíteni) átnevezés nélkül.
