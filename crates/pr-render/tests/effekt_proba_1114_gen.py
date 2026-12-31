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
if __name__ == "__main__":
    glimmer_es_hdr()
    quantize()
    zoom4906()
    cel = Path(__file__).with_name("effekt_proba_1114_elvaras.txt")
    sorok, sor = [], ""
    for token in " ".join(SOROK).split():
        if sor and len(sor) + len(token) > 1000:
            sorok.append(sor); sor = token
        else:
            sor = f"{sor} {token}".strip()
    cel.write_text("\n".join(sorok + [sor]) + "\n", encoding="utf-8")
    print(f"{cel.name}: {len(sorok) + 1} sor")
