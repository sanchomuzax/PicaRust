# A program mellé csomagolt arckereső modell

`yunet.onnx`: az OpenCV Zoo YuNet arckeresője (2023mar), szabad méretű bemenettel. A kiadás a
telepítőbe és a zip-be is beteszi, a program a saját mappájában keresi.

## Forrás és licenc

- Forrás: <https://github.com/opencv/opencv_zoo/tree/main/models/face_detection_yunet>,
  `face_detection_yunet_2023mar.onnx`.
- Ugyanez a fájl van a PicasaPy-ban (`src/picasapy/faces/models/`), változatlanul.
- Licenc: MIT, Copyright (c) 2020 Shiqi Yu. A teljes szöveg a [LICENSE](LICENSE) fájlban van,
  az eredeti
  [LICENSE](https://github.com/opencv/opencv_zoo/blob/main/models/face_detection_yunet/LICENSE) szövege,
  a szerző e-mail-címe nélkül; a telepítő `licencek\YuNet-MIT.txt` néven teszi a program mellé.

## SHA-256 összegek

| fájl | bájt | SHA-256 |
|---|---|---|
| `face_detection_yunet_2023mar.onnx` (eredeti, 640x640) | 232589 | `8f2383e4dd3cfbb4553ea8718107fc0423210dc964f9f4280604804ed2552fa4` |
| `yunet.onnx` (szabad méretű) | 229668 | `dd43881986a2e5dc6974ad789fe588592ea3d7ae6e2c9de507156ee4398d19f0` |

## Újra előállítás

A [yunet_dinamikus.py](yunet_dinamikus.py) az eredetiből bájtra ezt a `yunet.onnx` fájlt adja, és
mindkét összeget ellenőrzi (mérve `onnx` 1.24.0 és `protobuf` 7.37.1 csomaggal):

```sh
python3 -m venv venv && venv/bin/pip install onnx==1.24.0
venv/bin/python yunet_dinamikus.py face_detection_yunet_2023mar.onnx yunet.onnx
```

A súlyok és a csomópontok bájtra az eredetiek, csak a tenzorok leírt alakja más. 640x640-es
bemeneten a két modell kimenete ONNX Runtime 1.22.0-val bitre azonos.
