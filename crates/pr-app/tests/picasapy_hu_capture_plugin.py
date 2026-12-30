"""A print QML snapshot testhez a PicasaPy hivatalos magyar fordítása."""

import pytest
from PySide6.QtCore import QTranslator


@pytest.fixture(autouse=True)
def picasapy_hu_fordito(qt_app):
    import picasapy.app.application as application

    ford = QTranslator(qt_app)
    assert ford.load(str(application._APP_DIR / "i18n" / "picasapy_hu.qm"))
    qt_app.installTranslator(ford)
    yield
    qt_app.removeTranslator(ford)
