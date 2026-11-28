"""A PicasaPy teljes láncának Melegítés elvárásait állítja elő."""

from __future__ import annotations

import numpy as np

from picasapy.ini.filters import parse_filters
from picasapy.render.chain import apply_filters


def main() -> None:
    print("# PicasaPy 0740144f, parse_filters és apply_filters teljes lánca")
    print(
        "# Előállító parancs: PICASAPY_ROOT=<PicasaPy 0740144f munkafa> "
        'PYTHONPATH="$PICASAPY_ROOT/src" '
        '"$PICASAPY_ROOT/.venv/bin/python" '
        "crates/pr-render/tests/warm_elvaras_gen.py > "
        "crates/pr-render/tests/warm_elvaras.csv"
    )
    print("bemenet_r,bemenet_g,bemenet_b,kimenet_r,kimenet_g,kimenet_b")

    bemenet = np.asarray(
        [[[index, (index * 7) % 256, 255 - index] for index in range(256)]],
        dtype=np.uint8,
    )
    kimenet = apply_filters(bemenet.copy(), parse_filters("warm=1;")).image
    for bemeneti_sor, kimeneti_sor in zip(bemenet[0], kimenet[0], strict=True):
        print(",".join(str(int(ertek)) for ertek in (*bemeneti_sor, *kimeneti_sor)))


if __name__ == "__main__":
    main()
