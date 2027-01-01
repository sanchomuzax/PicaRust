"""Az Open Sans döntött (szintetikus dőlt) változatának előállítása (#1021).

A Slint szoftveres rajzolója nem dönt betűt, a PicasaPy lecsatolt mappasora viszont dőlt (a Qt
szintetikus dőltje). Ezért a döntött körvonalakat külön betűként ágyazzuk be, saját néven.

Futtatás ebben a mappában (fontTools 4.62.1): python3 dolt_keszit.py
"""

from pathlib import Path

from fontTools.pens.recordingPen import DecomposingRecordingPen
from fontTools.pens.transformPen import TransformPen
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib import TTFont

# a FreeType FT_GlyphSlot_Oblique ferdítése (0x0366A / 0x10000, nagyjából 12 fok)
FERDITES = 0x0366A / 0x10000
CSALAD = "PicaRust Dolt"
# a döntött körvonalra a tippelés és az aláírás nem érvényes
FELESLEGES = ("fpgm", "prep", "cvt ", "hdmx", "LTSH", "VDMX", "DSIG")


def dontott(forras: Path, cel: Path, stilus: str) -> None:
    betu = TTFont(forras, recalcTimestamp=False)
    jelkeszlet = betu.getGlyphSet()
    jelek = {}
    for nev in betu.getGlyphOrder():
        felvetel = DecomposingRecordingPen(jelkeszlet)
        jelkeszlet[nev].draw(felvetel)
        toll = TTGlyphPen(None)
        felvetel.replay(TransformPen(toll, (1, 0, FERDITES, 1, 0, 0)))
        jelek[nev] = toll.glyph()

    glyf, hmtx = betu["glyf"], betu["hmtx"]
    for nev, jel in jelek.items():
        glyf[nev] = jel
        jel.recalcBounds(glyf)
        szelesseg, _ = hmtx[nev]
        hmtx[nev] = (szelesseg, getattr(jel, "xMin", 0))

    for tabla in FELESLEGES:
        if tabla in betu:
            del betu[tabla]

    nevek = {
        1: CSALAD,
        2: stilus,
        3: f"{CSALAD} {stilus}",
        4: f"{CSALAD} {stilus}",
        6: f"PicaRustDolt-{stilus}",
        16: CSALAD,
        17: stilus,
    }
    for rekord in betu["name"].names:
        if rekord.nameID in nevek:
            rekord.string = nevek[rekord.nameID]
    betu.save(cel)


if __name__ == "__main__":
    mappa = Path(__file__).resolve().parent
    for stilus in ("Regular", "Bold"):
        dontott(mappa / f"OpenSans-{stilus}.ttf", mappa / f"PicaRustDolt-{stilus}.ttf", stilus)
