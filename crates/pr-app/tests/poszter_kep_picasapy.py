"""A #929 Poszter készítése PicasaPy-oldali mércéi: képek, billentyűk, lapok.

A futtatott PicasaPy-t mérjük (nem a QML szövegét): a magyar párbeszéd képe és
elemeinek helye, a két lenyíló lista, az eredmény-párbeszéd, a billentyűk
hatása (`billentyuk.txt`), és a lapok nevei, méretei és képpontjai (`esetek/`).

Használat (a repó gyökeréből):

    QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software \
        <PicasaPy>/.venv/bin/python -B crates/pr-app/tests/poszter_kep_picasapy.py \
        --picasapy <PicasaPy> --munka .tmp/picasapy-poszter
"""

from __future__ import annotations

import argparse
import shutil
import sys
from pathlib import Path

import athelyezes_kep_picasapy as ath

REPO = Path(__file__).resolve().parents[1]

# (eset, fajlnev, meret, nagyitas, atfedes, ini-szakasz)
ESETEK = (
    ("paratlan", "kep.png", (101, 51), 200, True, None),
    ("negyzet", "kep.png", (90, 90), 300, False, None),
    ("kicsi_racs", "kep.png", (64, 48), 400, True, None),
    (
        "szerkesztett",
        "kep.png",
        (96, 64),
        200,
        True,
        "rotate=rotate(1)\nflipped=flipped(1)\ncrop=rect64(1000100080008000)\nfilters=crop64=1,1000100080008000;bw=1;\n",
    ),
    ("tajolt", "kep.jpg", (64, 40), 200, False, None),
)


def minta_kep(szel: int, mag: int):
    """Determinisztikus, csatornánként eltérő átmenet, hogy a vágás helye látszódjon."""
    from PIL import Image

    kep = Image.new("RGB", (szel, mag))
    kep.putdata(
        [
            ((x * 255) // max(1, szel - 1), (y * 255) // max(1, mag - 1), ((x // 8 + y // 8) % 2) * 160 + 40)
            for y in range(mag)
            for x in range(szel)
        ]
    )
    return kep


def esetek_elkeszitese(picasapy: Path, kimenet: Path, munka: Path) -> None:
    sys.path.insert(0, str(ath.racs._picasapy_src(picasapy)))
    from PIL import Image
    from picasapy.printing.poster import make_poster_tiles

    gyoker = kimenet / "esetek"
    shutil.rmtree(gyoker, ignore_errors=True)
    for eset, nev, (szel, mag), nagyitas, atfedes, ini in ESETEK:
        mappa = munka / "esetek" / eset
        shutil.rmtree(mappa, ignore_errors=True)
        mappa.mkdir(parents=True)
        forras = mappa / nev
        kep = minta_kep(szel, mag)
        if nev.endswith(".jpg"):
            exif = Image.Exif()
            exif[0x0112] = 6
            kep.save(forras, "JPEG", quality=92, exif=exif)
        else:
            kep.save(forras)
        if ini:
            (mappa / ".picasa.ini").write_text(f"[{nev}]\n{ini}", encoding="utf-8")
        lapok = make_poster_tiles(forras, nagyitas, "10x15", atfedes)
        cel = gyoker / eset
        (cel / "lapok").mkdir(parents=True)
        shutil.copy(forras, cel / nev)
        if ini:
            (cel / "ini.txt").write_text(f"[{nev}]\n{ini}", encoding="utf-8")
        sorok = [f"forras={nev}", f"nagyitas={nagyitas}", f"atfedes={int(atfedes)}"]
        for lap in lapok:
            shutil.copy(lap, cel / "lapok" / lap.name)
            with Image.open(lap) as kepe:
                sorok.append(f"lap={lap.name} {kepe.width} {kepe.height}")
        (cel / "eset.txt").write_text("\n".join(sorok) + "\n", encoding="utf-8")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--picasapy",
        type=Path,
        default=Path.home() / ".local" / "share" / "picarust-merce" / "picasapy",
    )
    parser.add_argument("--munka", required=True, type=Path)
    parser.add_argument("--kimenet", type=Path, default=REPO / "referencia" / "picasapy-poszter")
    parser.add_argument("--csak-esetek", action="store_true")
    args = parser.parse_args()
    picasapy = args.picasapy.expanduser().resolve()
    munka = args.munka.resolve()
    args.kimenet.mkdir(parents=True, exist_ok=True)
    if not args.csak_esetek:
        # a felület mérése előbb: az esetek a PicasaPy-t a gép saját környezetében töltenék be
        felulet_meres(picasapy, args.kimenet, munka)
    esetek_elkeszitese(picasapy, args.kimenet, munka)


def felulet_meres(picasapy: Path, kimenet: Path, munka: Path) -> None:
    qt_app, state, ablak, keptar = ath._indit(picasapy, munka)

    from PySide6.QtCore import QEvent, QObject, QPoint, QPointF, Qt
    from PySide6.QtQml import QQmlExpression, qmlContext
    from PySide6.QtTest import QTest

    geometria: list[str] = []
    naplo: list[str] = []
    bal = Qt.MouseButton.LeftButton
    nincs = Qt.KeyboardModifier.NoModifier

    def var(db: int = 20) -> None:
        ath._var(qt_app, db)

    def kifejezes(targy, szoveg: str):
        e = QQmlExpression(qmlContext(targy), targy, szoveg)
        ertek = e.evaluate()
        if e.hasError():
            raise RuntimeError(e.error().toString())
        return ertek[0] if isinstance(ertek, tuple) else ertek

    def keres(gyoker: QObject, nev: str):
        targy = gyoker.findChild(QObject, nev)
        if targy is None:
            raise RuntimeError(f"nincs ilyen elem: {nev}")
        return targy

    def hely(nev: str, elem) -> None:
        pont = elem.mapToScene(QPointF(0, 0))
        geometria.append(f"{nev} {pont.x():.0f} {pont.y():.0f} {elem.width():.0f} {elem.height():.0f}")

    # a kész lapok megnyitása a nézőben ne zavarja a következő mérést: a megnyitó kikapcsolva
    megnyito = keres(ablak, "posterResultOpener")
    megnyito.setProperty("waitMs", 3_600_000)
    megnyito.setProperty("hostWindow", None)
    # az első bélyegkép kijelölése valódi kattintással
    utak: list[str] = []
    for _ in range(60):
        var(25)
        QTest.mouseClick(ablak, bal, nincs, QPoint(*ath.KEP_PONT))
        var()
        utak = str(kifejezes(ablak, "photoActionPaths().join('\\n')")).splitlines()
        if utak:
            break
    naplo.append(f"kijelolt_utak={len(utak)}")
    if not utak:
        ablak.grabWindow().save(str(munka / "hiba.png"))
        raise RuntimeError("nem sikerült kijelölni képet")
    forras = Path(utak[0])

    def nyit() -> QObject:
        # a valódi menüpont, mint a felhasználónak
        tetel = keres(ablak, "menuCreatePoster")
        if not any(sor.startswith("menupont_engedelyezett") for sor in naplo):
            naplo.append(f"menupont_engedelyezett={bool(tetel.property('enabled'))}")
        kifejezes(tetel, "triggered()")
        var(30)
        return keres(ablak, "posterDialog")

    dialog = nyit()
    if not dialog.property("visible"):
        raise RuntimeError("a PosterCreateDialog nem nyilt meg")
    elso = ablak.activeFocusItem()
    naplo.append(f"elso nyitas utan fokusz={'nincs' if elso is None else elso.objectName() or elso.metaObject().className()}")

    def doboz() -> tuple[float, float, float, float]:
        keret = "contentItem.parent"
        x = kifejezes(dialog, f"{keret}.mapToItem(null, 0, 0).x")
        y = kifejezes(dialog, f"{keret}.mapToItem(null, 0, 0).y")
        return x, y, dialog.property("width"), dialog.property("height")

    x, y, sz, m = doboz()
    geometria.append(f"posterDialog {x:.0f} {y:.0f} {sz:.0f} {m:.0f}")

    def kivagas(nev: str, tx=None, ty=None, tsz=None, tm=None) -> None:
        kep = ablak.grabWindow()
        if tx is not None:
            kep = kep.copy(int(tx), int(ty), int(tsz), int(tm))
        if not kep.save(str(kimenet / f"{nev}.png")):
            raise RuntimeError(f"nem menthető: {nev}")

    kivagas("parbeszed", x, y, sz, m)

    nevek = ("posterTip", "posterSizeLabel", "posterSizeBox", "posterPaperLabel", "posterPaperBox",
             "posterOverlapCheck", "posterAcceptButton", "posterCancelButton")
    elemek = {}
    for nev in nevek:
        elem = keres(dialog, nev)
        elemek[nev] = elem
        hely(nev, elem)
        naplo.append(f"szoveg {nev}={elem.property('text')!r} current={elem.property('displayText')!r}")
    cim = kifejezes(dialog, "title")
    naplo.append(f"cim={cim!r}")

    def kozepe(elem) -> QPoint:
        pont = elem.mapToScene(QPointF(elem.width() / 2, elem.height() / 2))
        return QPoint(int(pont.x()), int(pont.y()))

    # a két lenyíló lista nyitva, valódi kattintással
    for nev, lista_kep in (("posterSizeBox", "lista-meret"), ("posterPaperBox", "lista-papir")):
        box = elemek[nev]
        QTest.mouseClick(ablak, bal, nincs, kozepe(box))
        var(30)
        px = kifejezes(box, "popup.contentItem.parent.mapToItem(null, 0, 0).x")
        py = kifejezes(box, "popup.contentItem.parent.mapToItem(null, 0, 0).y")
        psz = kifejezes(box, "popup.width")
        pm = kifejezes(box, "popup.height")
        geometria.append(f"{lista_kep} {px:.0f} {py:.0f} {psz:.0f} {pm:.0f}")
        naplo.append(f"{lista_kep} sorok={box.property('count')} lathato_magassag={pm:.0f}")
        kivagas(lista_kep, px, py, psz, pm)
        # kívülre kattintás: a lista zárul, a párbeszéd marad
        QTest.mouseClick(ablak, bal, nincs, QPoint(int(x) + 20, int(y) + 12))
        var()
        naplo.append(f"{lista_kep} kivulre_kattintas_utan lista_nyitva={bool(kifejezes(box, 'popup.visible'))} "
                     f"parbeszed_nyitva={bool(dialog.property('visible'))}")
        QTest.mouseClick(ablak, bal, nincs, kozepe(box))
        var()
        QTest.keyClick(ablak, Qt.Key.Key_Escape)
        var()
        naplo.append(f"{lista_kep} Esc_utan lista_nyitva={bool(kifejezes(box, 'popup.visible'))} "
                     f"parbeszed_nyitva={bool(dialog.property('visible'))}")
        if not dialog.property("visible"):
            dialog = nyit()

    def fokusz() -> str:
        elem = ablak.activeFocusItem()
        if elem is None:
            return "nincs"
        ancestor = elem
        while ancestor is not None:
            nev = ancestor.objectName()
            if nev.startswith("poster"):
                return nev
            ancestor = ancestor.parentItem()
        return f"{elem.metaObject().className()}:{elem.objectName()}"

    def lapok() -> int:
        return len(list(forras.parent.glob(f"*-*-{forras.stem}.jpg")))

    def nyitva() -> bool:
        return bool(dialog.property("visible"))

    def takarit_es_nyit() -> None:
        nonlocal dialog
        for lap in forras.parent.glob(f"*-*-{forras.stem}.jpg"):
            lap.unlink()
        if nyitva():
            # a nyitott lista vagy a kikerült fókusz miatt az Esc nem mindig zár
            kifejezes(dialog, "close()")
            var()
        dialog = nyit()

    VEZERLOK = ("posterSizeBox", "posterPaperBox", "posterOverlapCheck",
                "posterAcceptButton", "posterCancelButton")

    def fokusz_ra(cel: str) -> None:
        """Tab-bal a megadott vezérlőre lép; a Qt megőrzi a fókuszt nyitások között."""
        for _ in range(8):
            if fokusz() == cel:
                return
            QTest.keyClick(ablak, Qt.Key.Key_Tab)
            var(3)
        raise RuntimeError(f"nem érhető el Tab-bal: {cel}, most {fokusz()}")

    takarit_es_nyit()
    naplo.append(f"ujranyitas utan fokusz={fokusz()}")
    for irany in ("Tab", "Shift+Tab"):
        takarit_es_nyit()
        fokusz_ra("posterSizeBox")
        sor = [fokusz()]
        for _ in range(6):
            if irany == "Tab":
                QTest.keyClick(ablak, Qt.Key.Key_Tab)
            else:
                QTest.keyClick(ablak, Qt.Key.Key_Backtab, Qt.KeyboardModifier.ShiftModifier)
            var(4)
            sor.append(fokusz())
        naplo.append(f"{irany} sorrend: {' > '.join(sor)}")

    for billentyu, nev in ((Qt.Key.Key_Return, "Enter"), (Qt.Key.Key_Space, "Space")):
        for vezerlo in VEZERLOK:
            takarit_es_nyit()
            fokusz_ra(vezerlo)
            elotte = elemek_allapot(dialog, keres)
            QTest.keyClick(ablak, billentyu)
            var(20)
            # a lapok háttérben íródnak: kivárjuk, hogy ne a következő esetnél számoljuk
            for _ in range(200):
                if nyitva() or lapok() == 4:
                    break
                var(3)
            var(60)
            lista = ""
            if vezerlo in ("posterSizeBox", "posterPaperBox"):
                lista = f" lista_nyitva={bool(kifejezes(elemek[vezerlo], 'popup.visible'))}"
            naplo.append(f"{nev} fokusz={vezerlo} parbeszed_nyitva={nyitva()} lapok={lapok()} "
                         f"elotte={elotte} utana={elemek_allapot(dialog, keres)}{lista}")
            if lista.endswith("True"):
                QTest.keyClick(ablak, Qt.Key.Key_Escape)
                var()

    # a nyitott lista billentyűi: Le, Enter választ, Esc csukja
    takarit_es_nyit()
    fokusz_ra("posterSizeBox")
    QTest.keyClick(ablak, Qt.Key.Key_Space)
    var()
    QTest.keyClick(ablak, Qt.Key.Key_Down)
    QTest.keyClick(ablak, Qt.Key.Key_Down)
    var()
    QTest.keyClick(ablak, Qt.Key.Key_Return)
    var()
    naplo.append(f"nyitott lista Le Le Enter: {elemek_allapot(dialog, keres)} "
                 f"lista_nyitva={bool(kifejezes(elemek['posterSizeBox'], 'popup.visible'))} parbeszed_nyitva={nyitva()}")
    takarit_es_nyit()
    for vezerlo, gombok in (("posterSizeBox", ("Down", "Down", "Up")), ("posterPaperBox", ("Down", "Down"))):
        fokusz_ra(vezerlo)
        for g in gombok:
            QTest.keyClick(ablak, getattr(Qt.Key, f"Key_{g}"))
            var(3)
        naplo.append(f"zart lista {vezerlo} {'+'.join(gombok)}: {elemek_allapot(dialog, keres)} "
                     f"parbeszed_nyitva={nyitva()}")
    takarit_es_nyit()
    QTest.keyClick(ablak, Qt.Key.Key_Escape)
    var()
    naplo.append(f"Esc parbeszed_nyitva={nyitva()} lapok={lapok()}")
    # Delete nem juthat a rácsra
    takarit_es_nyit()
    QTest.keyClick(ablak, Qt.Key.Key_Delete)
    var(30)
    naplo.append(f"Delete parbeszed_nyitva={nyitva()} forras_letezik={forras.exists()} "
                 f"kijelolt={kifejezes(ablak, 'photoActionPaths().length')}")

    # látszik-e a fókusz: vezérlőnként kép a fókuszban, és kép fókusz nélkül
    takarit_es_nyit()
    QTest.keyClick(ablak, Qt.Key.Key_Escape)
    var()
    for i, vezerlo in enumerate(VEZERLOK):
        takarit_es_nyit()
        fokusz_ra(vezerlo)
        var(10)
        kivagas(f"fokusz-{i}", x, y, sz + 80, m)

    # kattintás a kereten kívül, illetve a kereten kívülre lógó vezérlőkön
    for nev, pont in (("Megse kereten kivuli resz", QPoint(771, 402)),
                      ("OK gomb kozepe", QPoint(716, 402)),
                      ("meret lista jobb vege", QPoint(780, 291)),
                      ("papir lista jobb vege", QPoint(780, 324)),
                      ("ures hely a hatterben", QPoint(950, 120))):
        takarit_es_nyit()
        QTest.mouseClick(ablak, bal, nincs, pont)
        var(20)
        for _ in range(100):
            if nyitva() or lapok() == 4:
                break
            var(3)
        var(40)
        lista_nyitva = bool(kifejezes(elemek['posterSizeBox'], 'popup.visible')) or bool(
            kifejezes(elemek['posterPaperBox'], 'popup.visible'))
        naplo.append(f"kattintas {nev} {pont.x()},{pont.y()}: parbeszed_nyitva={nyitva()} lapok={lapok()} "
                     f"lista_nyitva={lista_nyitva}")
        if lista_nyitva:
            QTest.keyClick(ablak, Qt.Key.Key_Escape)
            var()

    # nyitott lista mellett a kereten kívülre kattintás
    takarit_es_nyit()
    fokusz_ra("posterSizeBox")
    QTest.keyClick(ablak, Qt.Key.Key_Space)
    var()
    QTest.mouseClick(ablak, bal, nincs, QPoint(950, 120))
    var(30)
    naplo.append(f"nyitott lista mellett kattintas kivul: parbeszed_nyitva={nyitva()} "
                 f"lista_nyitva={bool(kifejezes(elemek['posterSizeBox'], 'popup.visible'))}")

    # nyitott lista: Space, majd Tab (utolsó: a fókusz kikerülhet a párbeszédből)
    for billentyu, nev in ((Qt.Key.Key_Space, "Space"), (Qt.Key.Key_Tab, "Tab")):
        takarit_es_nyit()
        fokusz_ra("posterSizeBox")
        QTest.keyClick(ablak, Qt.Key.Key_Space)
        var()
        QTest.keyClick(ablak, Qt.Key.Key_Down)
        var()
        QTest.keyClick(ablak, billentyu)
        var()
        naplo.append(f"nyitott lista {nev}: {elemek_allapot(dialog, keres)} fokusz={fokusz()} "
                     f"lista_nyitva={bool(kifejezes(elemek['posterSizeBox'], 'popup.visible'))} "
                     f"parbeszed_nyitva={nyitva()}")

    # az eredmény-párbeszéd (20 mp-es tartalék, illetve hiba)
    takarit_es_nyit()
    QTest.keyClick(ablak, Qt.Key.Key_Escape)
    var()
    gazda = keres(ablak, "createDialogs")
    for nev, hivas in (
        ("eredmeny-siker", "item.jelezdAPoszterSikert(['/kepek/2024-nyar/0-0-kep-0.jpg', "
                           "'/kepek/2024-nyar/1-0-kep-0.jpg'])"),
        ("eredmeny-hiba", "item.jelezdAPoszterHibajat('A kép nem olvasható: kep-0.jpg')"),
    ):
        kifejezes(gazda, hivas)
        var(30)
        eredmeny = keres(ablak, "createResultDialog")
        keret = "contentItem.parent"
        ex = kifejezes(eredmeny, f"{keret}.mapToItem(null, 0, 0).x")
        ey = kifejezes(eredmeny, f"{keret}.mapToItem(null, 0, 0).y")
        esz, em = eredmeny.property("width"), eredmeny.property("height")
        geometria.append(f"{nev} {ex:.0f} {ey:.0f} {esz:.0f} {em:.0f}")
        naplo.append(f"{nev} cim={kifejezes(eredmeny, 'title')!r} szoveg={eredmeny.property('message')!r}")
        kivagas(nev, ex, ey, esz, em)
        QTest.keyClick(ablak, Qt.Key.Key_Escape)
        var()
        naplo.append(f"{nev} Esc_utan_nyitva={bool(eredmeny.property('visible'))}")
        for billentyu, jel in ((Qt.Key.Key_Return, "Enter"), (Qt.Key.Key_Space, "Space")):
            kifejezes(gazda, hivas)
            var(30)
            QTest.keyClick(ablak, billentyu)
            var()
            naplo.append(f"{nev} {jel}_utan_nyitva={bool(eredmeny.property('visible'))}")
            if eredmeny.property("visible"):
                kifejezes(eredmeny, "close()")
                var()

    (kimenet / "geometria.txt").write_text("\n".join(geometria) + "\n", encoding="utf-8")
    (kimenet / "billentyuk.txt").write_text("\n".join(naplo) + "\n", encoding="utf-8")
    print("\n".join(naplo))
    print("\n".join(geometria))


def elemek_allapot(dialog, keres) -> str:
    meret = keres(dialog, "posterSizeBox")
    papir = keres(dialog, "posterPaperBox")
    atfedes = keres(dialog, "posterOverlapCheck")
    return (f"meret={meret.property('currentIndex')} papir={papir.property('currentIndex')} "
            f"atfedes={bool(atfedes.property('checked'))}")


if __name__ == "__main__":
    main()
