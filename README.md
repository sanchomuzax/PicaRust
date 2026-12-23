# PicaRust

A [PicasaPy](https://github.com/sanchomuzax/PicasaPy) fotókezelő teljes átírása Rustra.
A Picasa korábbi, Google-féle fotókezelő és képszerkesztő programjának újraalkotása,
GPL-3.0 licenc alatt.

## Állapot

**Korai fejlesztői változat, naponta új kiadással.** A cél a teljes funkciókészlet; addig a
használható, kiadott fotókezelő a [PicasaPy](https://github.com/sanchomuzax/PicasaPy).

A mostani program Windowson elindul, az első indításkor megkérdezi, hol keressen képeket,
mappánként bélyegképeket mutat,
és egy képet nagyban is megnyit. A képtárba nem ír. A háttérben már elkészült többek közt a 73 képeffektus,
a `.picasa.ini` olvasása, a metaadatok, a menük és a rendezés; ezek a felületen a következő
kiadásokban jelennek meg. A változások listája a `CHANGELOG.md`-ben van.

Parancssorban megadott, létező mappánál (`--gyoker <mappa>` vagy `--kepek <mappa>`) a program
nem kérdez, hanem csak azt a mappát nyitja meg (a mentett figyelt mappák nem olvasódnak
mellette), ahogy a PicasaPy sem kérdez a parancssorban kapott mappánál. A nem létező útvonalat a PicasaPy-hoz hasonlóan figyelmen kívül hagyja: a mentett
mappákkal indul, és ha nincs mentett mappa, és a kérdést sem kapcsolták ki, a kérdés megjelenik.
Ezért a próbákban (például a Windows füstpróbában) létező mappát kell megadni, ha a kérdés nem
jelenhet meg.

## Felépítés

- `crates/`: a munkaterület csomagjai (`pr-*`), egy csomag egy felelősség.
- `fuggesek.toml`: a csomagok közt engedett függések listája; a `pr-core` tesztje őrzi.
- `deny.toml`: licenc-, biztonsági, tiltási és forrásszabályok (`cargo-deny`).
- `changelog.d/`: a változásnapló töredékei (lásd `CONTRIBUTING.md`).

## Licenc

GPL-3.0-only, lásd a `LICENSE` fájlt.

A programba ágyazott Open Sans betű (Regular és Bold) a SIL Open Font License 1.1 alatt áll,
a teljes szöveg a `crates/pr-app/ui/fonts/OFL.txt` fájlban van (a Windowsos telepítő is
a `licencek` mappába teszi). Copyright 2020 The Open Sans Project Authors
(https://github.com/googlefonts/opensans).

Az eszköztippek beágyazott Liberation Sans betűje (Regular) szintén SIL OFL 1.1, a szövege a
`crates/pr-app/ui/fonts/OFL-Liberation.txt` fájlban van (a telepítő ezt is mellé teszi).
Copyright (c) 2010 Google Corporation, copyright (c) 2012 Red Hat, Inc.

A letölthető Windows-csomagban a program mellett van a YuNet arckereső modell (`yunet.onnx`, MIT,
Copyright (c) 2020 Shiqi Yu, forrás: `crates/pr-faces/modell/`) és az ONNX Runtime 1.22
(`onnxruntime.dll`, MIT, Copyright (c) Microsoft Corporation). A licencszövegek a csomag
`licencek` mappájában vannak.
