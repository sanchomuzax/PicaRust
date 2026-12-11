"""A #439 folyamatszintű elvárásainak mérése a futtatott PicasaPy-val.

A valódi `PicasaImportController` fut (valódi db3-olvasóval és ini-átvétellel), a jelét a valódi
`HiddenFoldersMixin.adoptHiddenPasswordHash` kapja, valódi `QSettings` INI-fájllal; csak a
telepítések felismerése helyettesített. A kimenet a Rust próbák elvárt értéke.

Futtatás (a PicasaPy forrása a `PICASAPY_SRC` környezeti változóból vagy a `PYTHONPATH`-ból jön):

    PICASAPY_SRC=<merce>/picasapy/src <venv>/bin/python \
        crates/pr-app/tests/pmp_439_picasapy_folyamat_meres.py
"""

from __future__ import annotations

import logging
import os
import struct
import sys
import tempfile
from pathlib import Path
from types import SimpleNamespace

os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")

if os.environ.get("PICASAPY_SRC"):
    sys.path.insert(0, os.environ["PICASAPY_SRC"])

from PySide6.QtCore import QCoreApplication, QObject, QSettings, Qt, Signal

from picasapy.app.controller_hidden_folders_mixin import HiddenFoldersMixin
from picasapy.app.picasa_import_controller import PicasaImportController

JELSZO_1 = "0123456789ABCDEF0123456789abcdef"
JELSZO_2 = "fedcba9876543210fedcba9876543210"
MEGLEVO = "picasapy-pbkdf2-sha256$1$QUJD$QUJD"
HIBAS_XML = '<contacts><contact id="a" name="Törött"/></contacts><tail>'

# (név, tárolt jelszó előtte, rejtett kapcsoló előtte, mappák: (jelszó, contacts.xml, hiányzik))
ESETEK = (
    ("masodik_mappa_hibaja", None, True, ((JELSZO_1, HIBAS_XML, False), (None, None, True))),
    ("uj_jelszo_zarolja_a_rejtetteket", None, True, ((JELSZO_1, None, False),)),
    ("uj_jelszo_kikapcsolt_kapcsoloval", None, False, ((JELSZO_1, None, False),)),
    ("meglevo_jelszo_db3_nelkul", MEGLEVO, True, ((None, None, False),)),
    ("meglevo_jelszo_db3_jelszoval", MEGLEVO, True, ((JELSZO_1, None, False),)),
    ("nincs_jelszo_sehol", None, True, ((None, None, False),)),
    ("csak_a_masodik_mappaban", None, True, ((None, None, False), (JELSZO_2, None, False))),
    ("mindket_mappaban_az_elso_dont", None, True, ((JELSZO_1, None, False), (JELSZO_2, None, False))),
    ("hibas_xml_a_masodik_mappaban", None, False, ((None, None, False), (None, HIBAS_XML, False))),
)


def _column(field_type: int, records: list[bytes]) -> bytes:
    header = struct.pack(
        "<IHHIHHI", 0x3FCCCCCD, field_type, 0x1332, 2, field_type, 0x1332, len(records)
    )
    return header + b"".join(record + b"\0" for record in records)


def _thumbindex(fotogyoker: Path) -> bytes:
    windows_gyoker = "Z:\\" + str(fotogyoker).lstrip("/").replace("/", "\\")
    bejegyzesek = ((windows_gyoker, 0xFFFFFFFF, 1), ("a.jpg", 0, 2))
    adat = bytearray(struct.pack("<II", 0x40466666, len(bejegyzesek)))
    for nev, szulo, fajta in bejegyzesek:
        adat.extend(nev.encode() + b"\0")
        adat.extend(struct.pack("<QQIIBBI", 132_537_600_000_000_000, 132_537_700_000_000_000,
                                0, fajta, 0, 1, szulo))
    return bytes(adat)


def _db3(gyoker: Path, nev: str, jelszo: str | None, contacts: str | None) -> Path:
    db3 = gyoker / nev
    fotok = gyoker / f"{nev}-fotok"
    db3.mkdir()
    fotok.mkdir()
    (fotok / "a.jpg").write_bytes(b"jpg")
    (db3 / "thumbindex.db").write_bytes(_thumbindex(fotok))
    (db3 / "imagedata_tags.pmp").write_bytes(_column(0x06, [b"", b"nyaralas"]))
    if jelszo is not None:
        (db3 / "catdata_name.pmp").write_bytes(_column(0, [b"Egyeb", b"  hidden folders  "]))
        (db3 / "catdata_info.pmp").write_bytes(_column(0, [b"x", jelszo.encode()]))
    if contacts is not None:
        (db3 / "contacts").mkdir()
        (db3 / "contacts" / "contacts.xml").write_text(contacts, encoding="utf-8")
    return db3


class _Beallito(HiddenFoldersMixin, QObject):
    """A mixin gazdája: csak a beállítások és a nézetfrissítés helyettesített."""

    statusChanged = Signal()

    def __init__(self, settings: QSettings) -> None:
        super().__init__()
        self._settings = settings

    def _get_settings(self) -> QSettings:
        return self._settings

    def _rejtett_lathatosag_valtozott(self, **_kwargs) -> None:
        pass

    def _rejtett_lathatosag_kozlese(self) -> None:
        pass

    def _gyujtemenyek_ujrarajzolasa(self) -> None:
        pass


class _Gyujto(logging.Handler):
    def __init__(self) -> None:
        super().__init__(logging.WARNING)
        self.sorok: list[str] = []

    def emit(self, record: logging.LogRecord) -> None:
        # a PicasaPy sora `... nem vehető át: %s`; az elvárt rész a hely nélküli szöveg
        self.sorok.append(str(record.msg).split(":")[0])


def _merd(app: QCoreApplication, gyoker: Path, eset) -> dict:
    nev, tarolt, rejtett_kapcsolo, mappak = eset
    gyoker = gyoker / nev
    gyoker.mkdir()
    konyvtarak = [
        gyoker / "nincs-ilyen-mappa" if hianyzik else _db3(gyoker, f"db3-{i}", jelszo, contacts)
        for i, (jelszo, contacts, hianyzik) in enumerate(mappak)
    ]
    settings = QSettings(str(gyoker / "beallitas.ini"), QSettings.Format.IniFormat)
    if tarolt is not None:
        settings.setValue("view/hiddenPasswordHash", tarolt)
    settings.setValue("view/showHidden", rejtett_kapcsolo)
    settings.sync()

    beallito = _Beallito(settings)
    gyujto = _Gyujto()
    naplo = logging.getLogger("picasapy.app.picasa_import_controller")
    naplo.addHandler(gyujto)
    importalo = PicasaImportController(
        index_path=gyoker / "index.db",
        felderito=lambda: [SimpleNamespace(picasa2_dir=str(k)) for k in konyvtarak],
    )
    importalo.hiddenPasswordFound.connect(
        beallito.adoptHiddenPasswordHash, Qt.ConnectionType.QueuedConnection
    )
    vegek: list[str] = []
    importalo.importFinished.connect(lambda *_: vegek.append("kesz"))
    importalo.importFailed.connect(lambda _uzenet: vegek.append("hiba"))
    try:
        importalo.startImport()
        assert importalo.waitForBackgroundWorkers(60), "az átvétel nem fejeződött be"
        for _ in range(20):
            app.processEvents()
    finally:
        naplo.removeHandler(gyujto)
    settings.sync()
    assert len(vegek) == 1, (nev, vegek)
    return {
        "nev": nev,
        "tarolt_elotte": tarolt,
        "kapcsolo_elotte": rejtett_kapcsolo,
        "mappak": mappak,
        "tarolt_utana": beallito.hiddenPasswordHash or None,
        "kapcsolo_utana": beallito._show_hidden_setting(),
        "figyelmeztetesek": gyujto.sorok,
        "hibaval_zarult": vegek == ["hiba"],
    }


def _rust_str(value: str) -> str:
    return '"' + value.replace("\\", "\\\\").replace('"', '\\"').replace("\n", "\\n") + '"'


def _rust_opt(value: str | None) -> str:
    return "None" if value is None else f"Some({_rust_str(value)})"


def _rust_eset(eredmeny: dict) -> list[str]:
    sorok = [
        "    FolyamatEset {",
        f"        nev: {_rust_str(eredmeny['nev'])},",
        f"        tarolt_elotte: {_rust_opt(eredmeny['tarolt_elotte'])},",
        f"        kapcsolo_elotte: {str(eredmeny['kapcsolo_elotte']).lower()},",
        "        mappak: &[",
    ]
    for jelszo, contacts, hianyzik in eredmeny["mappak"]:
        sorok.append(
            f"            FolyamatMappa {{ jelszo: {_rust_opt(jelszo)}, "
            f"contacts: {_rust_opt(contacts)}, hianyzik: {str(hianyzik).lower()} }},"
        )
    sorok += [
        "        ],",
        f"        tarolt_utana: {_rust_opt(eredmeny['tarolt_utana'])},",
        f"        kapcsolo_utana: {str(eredmeny['kapcsolo_utana']).lower()},",
        "        figyelmeztetesek: &["
        + ", ".join(_rust_str(s) for s in eredmeny["figyelmeztetesek"])
        + "],",
        f"        hibaval_zarult: {str(eredmeny['hibaval_zarult']).lower()},",
        "    },",
    ]
    return sorok


def main() -> None:
    tmp_root = Path(__file__).resolve().parents[3] / ".tmp"
    tmp_root.mkdir(exist_ok=True)
    app = QCoreApplication.instance() or QCoreApplication([])
    with tempfile.TemporaryDirectory(prefix="pmp-439-folyamat-", dir=tmp_root) as tmp:
        eredmenyek = [_merd(app, Path(tmp), eset) for eset in ESETEK]

    sorok = [
        "// Generált fájl: a futtatott PicasaPy átvétele (`pmp_439_picasapy_folyamat_meres.py`).",
        "struct FolyamatMappa {",
        "    jelszo: Option<&'static str>,",
        "    contacts: Option<&'static str>,",
        "    hianyzik: bool,",
        "}",
        "",
        "struct FolyamatEset {",
        "    nev: &'static str,",
        "    tarolt_elotte: Option<&'static str>,",
        "    kapcsolo_elotte: bool,",
        "    mappak: &'static [FolyamatMappa],",
        "    tarolt_utana: Option<&'static str>,",
        "    kapcsolo_utana: bool,",
        "    figyelmeztetesek: &'static [&'static str],",
        "    hibaval_zarult: bool,",
        "}",
        "",
        "const PICASAPY_FOLYAMAT_ESETEK: &[FolyamatEset] = &[",
    ]
    for eredmeny in eredmenyek:
        sorok += _rust_eset(eredmeny)
    sorok += ["];", ""]
    kimenet = Path(__file__).resolve().parent / "data" / "pmp_439_picasapy_folyamat_meres.rs"
    kimenet.write_text("\n".join(sorok), encoding="utf-8")
    print(f"Wrote {kimenet}")


if __name__ == "__main__":
    main()
