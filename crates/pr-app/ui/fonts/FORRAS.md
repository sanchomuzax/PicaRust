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
