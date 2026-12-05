"""A `valtozas_meres.py` mintatípusa, a be nem járható és a másik fájlrendszeren ülő mappa
mintái, és a részleges képadat-hiba mérése (#316)."""

from __future__ import annotations

import errno
import os
import shutil
import sys
import tempfile
from contextlib import contextmanager
from pathlib import Path
from typing import NamedTuple


class _Minta(NamedTuple):
    """Egy ürülő gyökér minta: az `album/kep.jpg` törlése utáni állapot.

    Minden útvonal a képtár gyökeréhez képest értendő, a `../` kezdetű a képtáron kívül van.
    """

    nev: str
    #: Az első indexelés előtt létrehozott további képek.
    kepek: tuple[str, ...] = ()
    #: Az album törlése után létrehozott üres mappák és fájlok.
    mappak: tuple[str, ...] = ()
    fajlok: tuple[str, ...] = ()
    #: Az olvashatatlanná (mode 0) tett mappa.
    zart: str | None = None
    #: A listázható, de be nem járható (mode 0444, `r--`) mappa; a `.` maga a gyökér.
    bejarhatatlan: str | None = None
    #: Az első indexelés előtt, illetve a törlések után létrehozott szimbolikus linkek:
    #: (link, cél).
    kezdo_linkek: tuple[tuple[str, str], ...] = ()
    linkek: tuple[tuple[str, str], ...] = ()
    #: Az albummal együtt törölt további mappák és linkek.
    torlendo: tuple[str, ...] = ()


#: Egy képtáron kívüli, képet tartalmazó mappa, és a rá mutató link.
_KULSO_KEP = ("../kulso/kulso.jpg",)
_KULSO_LINK = (("link", "../kulso"),)

_TESTVER = "testver/testver.jpg"
_ZART_KEP = "zart/zart.jpg"

#: A listázható, de be nem járható mappa (#316). Csak unixon mérhetők.
_BEJARHATATLAN_MINTAK = (
    _Minta(
        "bejarhatatlan_almappa_kepes_testverrel",
        kepek=(_TESTVER, _ZART_KEP),
        bejarhatatlan="zart",
    ),
    _Minta(
        "bejarhatatlan_almappa_sajat_almappaval",
        kepek=(_TESTVER, _ZART_KEP, "zart/al/al.jpg"),
        bejarhatatlan="zart",
    ),
    _Minta(
        "bejarhatatlan_almappaban_torolt_mappa",
        kepek=(_TESTVER, _ZART_KEP, "zart/al/al.jpg"),
        torlendo=("zart/al",),
        bejarhatatlan="zart",
    ),
    _Minta(
        "bejarhatatlan_almappa_inivel",
        kepek=(_TESTVER, _ZART_KEP),
        fajlok=("zart/.picasa.ini",),
        bejarhatatlan="zart",
    ),
    _Minta(
        "gyoker_ini_es_bejarhatatlan_almappa",
        kepek=(_ZART_KEP,),
        fajlok=(".picasa.ini",),
        bejarhatatlan="zart",
    ),
    _Minta(
        "nevszurt_es_bejarhatatlan_almappa",
        kepek=(_ZART_KEP,),
        mappak=("temp",),
        bejarhatatlan="zart",
    ),
    _Minta("gyoker_bejarhatatlan_kepes_almappaval", kepek=(_ZART_KEP,), bejarhatatlan="zart"),
    _Minta(
        "gyoker_bejarhatatlan_csak_inis_almappaval",
        fajlok=("zart/.picasa.ini",),
        bejarhatatlan="zart",
    ),
    _Minta(
        "linkelt_bejarhatatlan_celmappa",
        kepek=(_TESTVER, *_KULSO_KEP),
        kezdo_linkek=_KULSO_LINK,
        bejarhatatlan="../kulso",
    ),
    _Minta(
        "bejarhatatlan_almappaban_linkelt_mappa",
        kepek=(_TESTVER, _ZART_KEP, *_KULSO_KEP),
        kezdo_linkek=(("zart/link", "../kulso"),),
        bejarhatatlan="zart",
    ),
    _Minta("bejarhatatlan_gyoker", kepek=("gyoker.jpg", _TESTVER), bejarhatatlan="."),
    _Minta(
        "bejarhatatlan_gyoker_nevszurt_mappaval",
        kepek=("gyoker.jpg", _TESTVER),
        mappak=("temp",),
        bejarhatatlan=".",
    ),
)

#: Link célja a mintákban: egy másik fájlrendszeren ülő, üres mappa.
_IDEGEN = "<idegen>"
#: A mérő a munkamappán kívül nem hoz létre semmit: egy már meglévő üres mappát keres.
_IDEGEN_JELOLTEK = ("/dev/mqueue", "/dev/hugepages", "/dev/shm", "/run/lock", "/run")


def _idegenre_all(nev: str, **mezok) -> _Minta:
    """A korábban linkelt képes mappa linkje a másik fájlrendszer üres mappájára áll át."""
    alap = _Minta(
        nev,
        kepek=(_TESTVER, *_KULSO_KEP),
        kezdo_linkek=_KULSO_LINK,
        torlendo=("link",),
        linkek=(("link", _IDEGEN),),
    )
    return alap._replace(**mezok)


#: Az üressé vált mappa a szülőjétől eltérő eszközön (#316). A link célja a másik fájlrendszer,
#: ezért a PicasaPy `_csatolasi_hataron_ul` eszközösszevetése root nélkül is mérhető.
_IDEGEN_ESZKOZ_MINTAK = (
    _idegenre_all("ures_mappa_masik_fajlrendszeren"),
    _idegenre_all(
        "ures_mappa_azonos_fajlrendszeren", mappak=("../ures",), linkek=(("link", "../ures"),)
    ),
    _idegenre_all(
        "masik_fajlrendszeren_csak_maga_a_mappa_marad",
        kepek=(_TESTVER, *_KULSO_KEP, "../kulso/al/al.jpg"),
    ),
    _idegenre_all(
        "ket_link_ugyanarra_az_ures_idegen_mappara",
        kepek=(_TESTVER, *_KULSO_KEP, "../masik/masik.jpg"),
        kezdo_linkek=(*_KULSO_LINK, ("link2", "../masik")),
        torlendo=("link", "link2"),
        linkek=(("link", _IDEGEN), ("link2", _IDEGEN)),
    ),
    _idegenre_all("gyoker_ures_idegen_mappaval", kepek=_KULSO_KEP),
    _idegenre_all("gyoker_ini_es_ures_idegen_mappa", kepek=_KULSO_KEP, fajlok=(".picasa.ini",)),
)


def _idegen_ures_mappa(helyi: Path) -> Path:
    """Egy meglévő, üres mappa a `helyi` mappától eltérő fájlrendszeren."""
    sajat = os.stat(helyi).st_dev
    for jelolt in map(Path, _IDEGEN_JELOLTEK):
        try:
            if os.stat(jelolt).st_dev == sajat:
                continue
            with os.scandir(jelolt) as bejegyzesek:
                if next(bejegyzesek, None) is None:
                    return jelolt
        except OSError:
            continue
    raise RuntimeError(
        f"Nincs üres mappa másik fájlrendszeren ({', '.join(_IDEGEN_JELOLTEK)}), "
        "a másik fájlrendszeres sorok nem mérhetők."
    )


def _fajlt_ir(ut: Path, tartalom: bytes) -> None:
    ut.parent.mkdir(parents=True, exist_ok=True)
    ut.write_bytes(tartalom)


class _HibasBejegyzes:
    """Egy `os.DirEntry`, amelynek a `stat` hívása a megnevezett fájloknál I/O-hibát ad."""

    def __init__(self, bejegyzes: os.DirEntry, hibas: frozenset[str]) -> None:
        self._bejegyzes = bejegyzes
        self._hibas = hibas

    def __getattr__(self, nev: str):
        return getattr(self._bejegyzes, nev)

    def stat(self, *, follow_symlinks: bool = True) -> os.stat_result:
        if self._bejegyzes.name in self._hibas:
            raise OSError(errno.EIO, "injektált hiba", self._bejegyzes.path)
        return self._bejegyzes.stat(follow_symlinks=follow_symlinks)


class _HibasOs:
    """A PicasaPy bejárójának `os` modulja, injektált fájlonkénti `stat` hibával."""

    def __init__(self, hibas: frozenset[str]) -> None:
        self._hibas = hibas

    def __getattr__(self, nev: str):
        return getattr(os, nev)

    @contextmanager
    def scandir(self, ut):
        with os.scandir(ut) as bejegyzesek:
            yield iter([_HibasBejegyzes(b, self._hibas) for b in bejegyzesek])


@contextmanager
def _stat_hibaval(hibas: frozenset[str]):
    from picasapy.scanner import walker

    eredeti = walker.os
    walker.os = _HibasOs(hibas)
    try:
        yield
    finally:
        walker.os = eredeti


class _Reszleges(NamedTuple):
    """Csak egyes képek adata olvashatatlan (#316). Minden útvonal a képtár gyökeréhez képest
    értendő; az alapfa `_ALAPFA`."""

    nev: str
    hibas: tuple[str, ...] = ("album/b.jpg",)
    elozo_szinkron: bool = True
    #: Az első szinkron előtt létrehozott további képek.
    kepek: tuple[str, ...] = ()
    #: Az első szinkron után létrehozott, hosszabbra átírt, illetve törölt útvonalak.
    uj: tuple[str, ...] = ()
    atirt: tuple[str, ...] = ()
    torolt: tuple[str, ...] = ()


_ALAPFA = ("album/a.jpg", "album/b.jpg", "album/c.jpg", "testver/t.jpg")
_MINDEN_ALBUMKEP = ("album/a.jpg", "album/b.jpg", "album/c.jpg")
_ALKEP = "album/al/al.jpg"

_RESZLEGES_MINTAK = (
    _Reszleges("friss_index_reszleges_hiba", elozo_szinkron=False),
    _Reszleges("reszleges_hiba"),
    _Reszleges("reszleges_hiba_uj_testverkep", uj=("album/d.jpg",)),
    _Reszleges("reszleges_hiba_atirt_testverkep", atirt=("album/a.jpg",)),
    _Reszleges("reszleges_hiba_torolt_testverkep", torolt=("album/c.jpg",)),
    _Reszleges("reszleges_hiba_atirt_hibas_kep", atirt=("album/b.jpg",)),
    _Reszleges("reszleges_hiba_uj_hibas_kep", hibas=("album/d.jpg",), uj=("album/d.jpg",)),
    _Reszleges("reszleges_hiba_uj_almappakep", uj=(_ALKEP,)),
    _Reszleges("reszleges_hiba_torolt_almappa", kepek=(_ALKEP,), torolt=("album/al",)),
    _Reszleges("teljes_hiba", hibas=_MINDEN_ALBUMKEP),
    _Reszleges("teljes_hiba_almappaval", hibas=_MINDEN_ALBUMKEP, kepek=(_ALKEP,)),
)

#: A hiba előállítása: injektált `stat` hiba rendes fájlon, törött fájllink, illetve be nem
#: járható célmappára mutató fájllink. A két linkes mód valódi fájlrendszeres hiba, csak unixon.
_INJEKTALT = "injektalt"
_TOROTT_LINK = "torott_link"
_ZART_CEL = "zart_cel"


def _kepet_ir(lib_dir: Path, nev: str, minta: _Reszleges, mod: str) -> None:
    """Linkes módban a hibásnak szánt kép a képtáron kívüli célra mutató fájllink."""
    ut = lib_dir / nev
    if mod == _INJEKTALT or nev not in minta.hibas:
        _fajlt_ir(ut, b"kep")
        return
    cel = lib_dir.parent / "kulso" / ut.name
    _fajlt_ir(cel, b"kep")
    ut.parent.mkdir(parents=True, exist_ok=True)
    ut.symlink_to(cel)


def _fat_modosit(lib_dir: Path, minta: _Reszleges, mod: str) -> None:
    for nev in minta.uj:
        _kepet_ir(lib_dir, nev, minta, mod)
    for nev in minta.atirt:
        (lib_dir / nev).write_bytes(b"hosszabb kep")
    for nev in minta.torolt:
        ut = lib_dir / nev
        shutil.rmtree(ut) if ut.is_dir() else ut.unlink()


@contextmanager
def _hibaval(lib_dir: Path, minta: _Reszleges, mod: str):
    """A minta hibás képeinek adata a blokkban olvashatatlan."""
    kulso = lib_dir.parent / "kulso"
    if mod == _INJEKTALT:
        with _stat_hibaval(frozenset(Path(nev).name for nev in minta.hibas)):
            yield
    elif mod == _TOROTT_LINK:
        for nev in minta.hibas:
            (kulso / Path(nev).name).unlink()
        yield
    else:
        kulso.chmod(0)
        try:
            if os.access(kulso, os.X_OK):
                raise RuntimeError("A mode-0 célmappa bejárható maradt (root?), nem mérhető.")
            yield
        finally:
            kulso.chmod(0o700)


def _reszleges_sor(tmp_dir: Path, minta: _Reszleges, mod: str) -> str:
    from picasapy.index import all_photos, open_index, sync_tree

    lib_dir = (tmp_dir / mod / minta.nev / "keptar").resolve()
    for nev in (*_ALAPFA, *minta.kepek):
        _kepet_ir(lib_dir, nev, minta, mod)
    with open_index(lib_dir.parent / "index.db") as conn:
        if minta.elozo_szinkron:
            sync_tree(conn, lib_dir, incremental=False)
        elotte = len(tuple(all_photos(conn)))
        _fat_modosit(lib_dir, minta, mod)
        with _hibaval(lib_dir, minta, mod):
            sync_tree(conn, lib_dir, incremental=False)
        utana = sorted(
            f"{(Path(f.folder_path) / f.name).relative_to(lib_dir).as_posix()}:{f.size}"
            for f in all_photos(conn)
        )
    return f"{minta.nev}|{elotte}|{len(utana)}|{','.join(utana)}"


def _reszleges_measure(root: Path) -> list[str]:
    """A részleges adathiba sorai. Unixon mindhárom előállítási módnak ugyanazt kell adnia."""
    src = str(root / "src")
    if src not in sys.path:
        sys.path.insert(0, src)
    modok = (_INJEKTALT, _TOROTT_LINK, _ZART_CEL) if os.name == "posix" else (_INJEKTALT,)
    with tempfile.TemporaryDirectory(prefix="picasapy-reszleges-meres-") as tmp:
        tablak = {
            mod: [_reszleges_sor(Path(tmp), minta, mod) for minta in _RESZLEGES_MINTAK]
            for mod in modok
        }
    for mod, tabla in tablak.items():
        if tabla != tablak[_INJEKTALT]:
            raise RuntimeError(f"A(z) {mod} mód eltér az injektált hibától: {tabla}")
    return tablak[_INJEKTALT]
