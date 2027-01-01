"""Az effektek próbáinak várt értékeinek fájlja a PicasaPy futtatásából (#1114), a
mellette lévő effekt_proba_1114_elvaras.txt fájlba írva, a próba azt olvassa.
Parancs: PICASAPY_ROOT=<PicasaPy munkafa> PYTHONPATH="$PICASAPY_ROOT/src" "$PICASAPY_ROOT/.venv/bin/python" crates/pr-render/tests/effekt_proba_1114_gen.py"""
from __future__ import annotations
import json, os
from pathlib import Path
import numpy as np
from picasapy.ini.filters import parse_filters
from picasapy.render import glimmer_ops
from picasapy.render.chain import apply_filters
from picasapy.render.focal import zoom_blend_step, zoom_blur, zoom_offsets
from picasapy.render.glimmer_ops import adjust_curves, resize_image
from picasapy.render import glimmer_tone
from picasapy.render.nativ_noise import noise_layer, picasa_mt19937
SOROK: list[str] = []
def fnv(kimenet: np.ndarray) -> str:
    ertek = 0xCBF29CE484222325
    for bajt in kimenet.astype(np.uint8).tobytes():
        ertek = ((ertek ^ bajt) * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
    return f"{ertek:016x}"
def elso(bemenet: np.ndarray, kimenet: np.ndarray) -> str:
    helyek = np.argwhere(np.any(bemenet != kimenet, axis=2))
    y, x = (int(helyek[0][0]), int(helyek[0][1])) if len(helyek) else (0, 0)
    return " ".join([str(x), str(y)] + [str(int(v)) for v in kimenet[y, x]])
def lanc(kep: np.ndarray, szoveg: str) -> np.ndarray:
    return apply_filters(kep.copy(), parse_filters(szoveg)).image
def glimmer_es_hdr() -> None:
    rng = np.random.default_rng(4157)
    allapot = rng.bit_generator.state["state"]
    SOROK.append(f"allapot4157 {allapot['state']:032x} {allapot['inc']:032x}")
    for szelesseg in (50, 51):
        base = rng.integers(0, 256, size=(49, szelesseg, 3), dtype=np.uint8)
        top = rng.integers(0, 256, size=(49, szelesseg, 3), dtype=np.uint8)
        base[22, szelesseg - 1, 0] = 0
        top[22, szelesseg - 1, 0] = 147
        kevert = glimmer_ops.alpha_blend(base.astype(np.float32), top.astype(np.float32), 0.5)
        kevert = kevert.astype(np.uint8)
        pixel = " ".join(str(int(v)) for v in kevert[22, szelesseg - 1])
        SOROK.append(f"glimmer {szelesseg} {fnv(kevert)} {pixel}")
        if szelesseg == 51:
            hdr = lanc(base, "HDR=1,20,3,50;")
            SOROK.append(f"hdr51 {fnv(hdr)} {elso(base, hdr)}")
def quantize() -> None:
    rng = np.random.default_rng(4157)
    kep = rng.integers(0, 256, size=(120, 180, 3), dtype=np.uint8)
    for steps in ("8.9", "8"):
        kimenet = lanc(kep, f"QuantizePalette=1,{steps},80,0;")
        SOROK.append(f"quantize4157 {steps} {fnv(kimenet)} {elso(kep, kimenet)}")
def zoom4906() -> None:
    gyoker = Path(os.environ["PICASAPY_ROOT"])
    adatok = json.loads((gyoker / "tests/render/data/radialblur-4906-pairs.json") .read_text(encoding="utf-8"))
    bemenetek = adatok["inputs_bgra_hex_by_sha256"]
    meretek = {}
    for eset in adatok["cases"]:
        meretek[(eset["width"], eset["height"])] = bemenetek[eset["input_sha256"]]
    for (szelesseg, magassag), hexszoveg in sorted(meretek.items()):
        for kezdet in range(0, len(hexszoveg), 1000):
            SOROK.append(f"bemenet4906 {szelesseg} {magassag} " f"{hexszoveg[kezdet:kezdet + 1000]}")
    for eset in adatok["cases"]:
        SOROK.append(f"eset4906 {eset['case']} {eset['width']} {eset['height']} " f"{eset['x_px']!r} {eset['y_px']!r} {eset['amount']!r} "
                     f"{eset['native_sha256']}")

def mintakep(szelesseg: int, magassag: int) -> np.ndarray:
    y, x = np.indices((magassag, szelesseg), dtype=np.uint32)
    return np.stack(((x * 41 + y * 23 + 19) % 256, (x * 13 + y * 67 + 83) % 256,
                     (x * 97 + y * 31 + 7) % 256), axis=-1).astype(np.uint8)
def fokusz3884() -> None:
    SOROK.append("eltolas5 " + " ".join(str(v) for v in zoom_offsets(5, 250)))
    SOROK.append("eltolas6 " + " ".join(str(v) for v in zoom_offsets(6, 4)))
    akk = np.array([[[10], [200], [30], [40], [250], [60], [70], [80]]], dtype=np.uint8)
    minta = np.array([[[100], [0], [255], [5], [9], [128], [77], [3]]], dtype=np.uint8)
    ki = zoom_blend_step(akk, minta)
    SOROK.append("savhiba3884 " + " ".join(str(int(v)) for v in ki[0, :, 0]))
    for szelesseg, magassag, x, y, impact in ((13, 9, 0.5, 0.5, 50.0), (16, 6, 0.2, 0.9, 1.0), (13, 9, 0.4, 0.6, 30.0)):
        kep = mintakep(szelesseg, magassag)
        ki = zoom_blur(kep, x, y, impact)
        SOROK.append(f"mag3884 {szelesseg} {magassag} {x} {y} {impact} {fnv(ki)}")
def zaj3736() -> None:
    huzasok = picasa_mt19937(30, 6)
    SOROK.append("zaj3736 " + " ".join(str(int(v)) for v in huzasok))
    reteg = noise_layer(1, 6, 30, 0, 255, False)
    SOROK.append("zajcsatorna3736 " + " ".join(str(int(v)) for v in reteg.reshape(-1)))
    sok = picasa_mt19937(7, 700).astype("<u4").tobytes()
    ertek = 0xCBF29CE484222325
    for bajt in sok:
        ertek = ((ertek ^ bajt) * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
    SOROK.append(f"zaj700 {ertek:016x}")
def hatvanas3451() -> None:
    kep = mintakep(13, 9)
    ki = lanc(kep, "Sixties=1,20,00ffffff,0;")
    SOROK.append(f"hatvanas3451 {fnv(ki)} {elso(kep, ki)}")
    fekete = np.zeros((4, 4, 3), dtype=np.uint8)
    ki = lanc(fekete, "Sixties=1,20,00ffffff,0;")
    SOROK.append(f"fekete3451 {fnv(ki)} {elso(fekete, ki)}")
    gorbe = adjust_curves(fekete, master=glimmer_tone._SIXTIES_MASTER,
                          red=glimmer_tone._SIXTIES_RED, green=glimmer_tone._SIXTIES_GREEN,
                          blue=glimmer_tone._SIXTIES_BLUE)
    SOROK.append("feketeszint3451 " + " ".join(str(int(v)) for v in gorbe[0, 0]))
    kek = np.zeros((1, 4, 3), dtype=np.uint8); kek[0, :, 2] = [240, 245, 250, 255]
    gorbe = adjust_curves(kek, master=glimmer_tone._SIXTIES_MASTER, blue=glimmer_tone._SIXTIES_BLUE)
    SOROK.append("kek3451 " + " ".join(str(int(v)) for v in gorbe[0, :, 2]))
def keret3166() -> None:
    kep = mintakep(80, 60)
    lancok = ("Border=1,20,5,0,000000,ffffff,0", "MuseumMatte=1,25,40,1a0e03,f0eae4",
              "DropShadow=1,4,90,10,000000,ffffff,30", "Polaroid=1,5,e2e2e2",
              "Cinemascope=1", "RoundedEdges=1")
    for index, szoveg in enumerate(lancok):
        ki = lanc(kep, szoveg)
        SOROK.append(f"keret3166 {index} {ki.shape[1]} {ki.shape[0]} {fnv(ki)}")
def atmeret4188() -> None:
    for sw, sh, w, h in ((5, 3, 3, 2), (4, 2, 7, 5), (8, 6, 4, 3), (5, 3, 8, 6)):
        kep = np.arange(sh * sw * 3, dtype=np.uint8).reshape(sh, sw, 3)
        ki = resize_image(kep, w, h, smoothing=False)
        SOROK.append(f"atmeret4188 {sw} {sh} {w} {h} {fnv(ki)}")
def szin357() -> None:
    kep = mintakep(64, 48)
    lancok = ("tint=1,0.500000;", "ansel=1;", "dir_tint=1,0.500000,0.500000,0.500000,0.500000;",
              "tint=1,0.300000,ff8040;")
    for index, szoveg in enumerate(lancok):
        SOROK.append(f"szin357 {index} {fnv(lanc(kep, szoveg))}")
def tilt7415() -> None:
    y, x = np.indices((256, 1024), dtype=np.uint16)
    kep = np.stack((x % 256, y % 256, (x * 13 + y * 7) % 256), axis=-1).astype(np.uint8)
    lancok = ("tilt=1,0.391249,0.000000;crop64=1,418029009e3fcfff;",
              "tilt=1,0.391249,0.000000;crop64=1,6a402600c47fecff;",
              "crop64=1,418029009e3fcfff;tilt=1,0.391249,0.000000;")
    for index, szoveg in enumerate(lancok):
        ki = lanc(kep, szoveg)
        SOROK.append(f"tilt7415 {index} {ki.shape[1]} {ki.shape[0]} {fnv(ki)}")
if __name__ == "__main__":
    glimmer_es_hdr()
    quantize()
    zoom4906()
    fokusz3884()
    zaj3736()
    hatvanas3451()
    keret3166()
    atmeret4188()
    szin357()
    tilt7415()
    cel = Path(__file__).with_name("effekt_proba_1114_elvaras.txt")
    sorok, sor = [], ""
    for token in " ".join(SOROK).split():
        if sor and len(sor) + len(token) > 1000:
            sorok.append(sor); sor = token
        else:
            sor = f"{sor} {token}".strip()
    cel.write_text("\n".join(sorok + [sor]) + "\n", encoding="utf-8")
    print(f"{cel.name}: {len(sorok) + 1} sor")
