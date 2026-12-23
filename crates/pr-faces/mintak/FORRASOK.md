# Az arckereső mintaképei

A képek az `elvarasok/egyeb/arcok_6386/` készletből valók, eredetük a Wikimedia Commons.

| fájl | a készletben | licenc | Commons-forrás |
|---|---|---|---|
| `minta-1.jpg` | `portre-1-kivagas.jpg` | CC0 | `Alok_Chandrakar_close_up_face_portrait.jpg` |
| `minta-2.jpg` | `portre-5-280-poszter-szemuveg.jpg` | közkincs | `Madam_C._J._Walker_by_Addison_N._Scurlock.jpg` |
| `minta-3.jpg` | `portre-4-280-poszter-szemuveg.jpg` | közkincs | `1968_"Grazie_zia"_-_Lisa_Gastoni,_close-up.jpg` |
| `minta-4.jpg` | nincs | saját, mesterséges színátmenet | nincs |

A 2. és a 3. kép mesterséges tesztváltozat, kevesebb színnel és sötét szemüveglencsével.

## A próba modellje

A próba a `crates/pr-faces/modell/yunet.onnx` fájlt használja.

- A fájl innen van:
  <https://github.com/opencv/opencv_zoo/tree/main/models/face_detection_yunet>,
  `face_detection_yunet_2023mar.onnx`. Ugyanez a fájl van a
  PicasaPy-ban is.
- MIT, Copyright (c) 2020 Shiqi Yu. A teljes szöveg a
  `crates/pr-faces/modell/LICENSE` fájlban van.
- SHA-256: az első fájl (232589 bájt)
  `8f2383e4dd3cfbb4553ea8718107fc0423210dc964f9f4280604804ed2552fa4`,
  a második fájl (229668 bájt)
  `dd43881986a2e5dc6974ad789fe588592ea3d7ae6e2c9de507156ee4398d19f0`.
- A második fájlt a `yunet_dinamikus.py` adja az első fájlból. A parancs a
  modell mappa leírásában van.
