"""A „Megnyitás ezzel” mérőjének (#332) bemenetei: típustábla, társítási jelenetek, `Exec=` sorok.

A `megnyitas_ezzel_meres.py` importálja; önmagában nem fut.

A társítási fájlok helyei elsőbbségi sorrendben:
`ks` (XDG_CONFIG_HOME), `kr1`, `kr2` (XDG_CONFIG_DIRS), `as` (XDG_DATA_HOME), `ar1`, `ar2`
(XDG_DATA_DIRS).
"""

from __future__ import annotations

from dataclasses import dataclass

KONFIG_HELYEK = ("ks", "kr1", "kr2")
ADAT_HELYEK = ("as", "ar1", "ar2")

#: A mért beépített típusok kiterjesztései: a `pr-scan` médialistái, néhány rokon, és a
#: tömörítő utótagok szabályának célpontjai (`svg`, `tar`) és utótagjai.
MEDIA_KITERJESZTESEK = (
    "jpg jpeg jpe tif tiff bmp gif psd png tga webp heic heif avif "
    "3fr arw cr2 crw dcr dng kdc mrw nef nrw orf pef raf raw rw2 sr2 srf x3f "
    "3g2 3gp asf avi divx m2t m2ts m2v m4v mkv mmv mod mp4 mpeg mpg mts ogg ogv tod tp ts ty "
    "wmv mov webm "
    "svg tar gz bz2 xz br"
).split()

#: A mérés rögzített rendszertáblája (a `mime.types` sorai): a gép saját táblája nem számít.
RENDSZERTABLA: tuple[tuple[str, tuple[str, ...]], ...] = (
    ("image/webp", ("webp",)),
    ("image/x-felulirt", ("gif",)),
    ("image/x-canon-cr2", ("cr2",)),
    ("video/x-matroska", ("mkv",)),
    ("image/x-picarust-minta", ("pmin", "PMIN2")),
    ("image/x-elso", ("ketszer",)),
    ("image/x-masodik", ("ketszer",)),
    # a Linuxos `mime.types` két sora: a tömörítő utótagok szabálya melletti táblasorok
    ("application/gzip", ("gz",)),
    ("image/svg+xml", ("svg", "svgz")),
)

#: A típusfelismerés mintaútjai.
TIPUS_UTAK = (
    "/k/kep.jpg",
    "/k/KEP.JPG",
    "/k/kep.Jpg",
    "/k/kep.jpeg",
    "/k/kep.jpe",
    "/k/.jpg",
    "/k/..jpg",
    "/k/.rejtett.jpg",
    "/k/a..jpg",
    "/k/kep.",
    "/k/kep",
    "/k/mappa.jpg/fajl",
    "/k/Nyári képek/tó parti kép.jpg",
    "/k/kep.tar.jpg",
    "/k/kep.jpg.ismeretlen",
    "/k/kep.webp",
    "/k/kep.gif",
    "/k/kep.cr2",
    "/k/kep.mkv",
    "/k/kep.pmin",
    "/k/kep.PMIN2",
    "/k/kep.pmin2",
    "/k/kep.ketszer",
    "/k/kep.xyz123",
    "/k/film.MOV",
    "/k/film.mp4",
    "/k/kep.heic",
    "/k/kep.jpg?x",
    "/k/kep.jpg#x",
)

#: A Python tömörítő utótagos szabályának (`suffix_map`, `encodings_map`) mintaútjai; a beépített
#: táblával magában és a rendszertáblával együtt is mérve.
TOMORITETT_UTAK = (
    "/k/kep.jpg.gz",
    "/k/kep.JPG.gz",
    "/k/kep.jpg.GZ",
    "/k/kep.jpg.bz2",
    "/k/kep.jpg.xz",
    "/k/kep.jpg.br",
    "/k/kep.jpg.Z",
    "/k/kep.jpg.z",
    "/k/rajz.svgz",
    "/k/rajz.SVGZ",
    "/k/csomag.tgz",
    "/k/csomag.TGZ",
    "/k/csomag.taz",
    "/k/csomag.tz",
    "/k/csomag.tbz2",
    "/k/csomag.txz",
    "/k/kep.gz",
    "/k/.jpg.gz",
    "/k/.svgz",
    "/k/..tgz",
    "/k/.rejtett.tgz",
    "/k/kep.jpg.gz.gz",
    "/k/kep.jpg.gz.bz2",
    "/k/rajz.svgz.gz",
    "/k/rajz.gz.svgz",
    "/k/kep.jpg.gz.ismeretlen",
    "/k/kep.tgz.jpg",
    "/k/mappa.gz/kep.jpg",
    "/k/mappa.jpg/fajl.gz",
)


def bejegyzes(nev: str | None, exec_sor: str | None, *tobbi: str, tipus: str | None = "Application") -> str:
    """Egy `.desktop` fájl tartalma."""
    sorok = ["[Desktop Entry]"]
    if tipus is not None:
        sorok.append(f"Type={tipus}")
    if nev is not None:
        sorok.append(f"Name={nev}")
    if exec_sor is not None:
        sorok.append(f"Exec={exec_sor}")
    return "".join(sor + "\n" for sor in (*sorok, *tobbi))


def alap(*sorok: str) -> str:
    return "".join(sor + "\n" for sor in ("[Default Applications]", *sorok))


def hozzaadott(*sorok: str) -> str:
    return "".join(sor + "\n" for sor in ("[Added Associations]", *sorok))


def eltavolitott(*sorok: str) -> str:
    return "".join(sor + "\n" for sor in ("[Removed Associations]", *sorok))


def gyorsitotar(*sorok: str) -> str:
    return "".join(sor + "\n" for sor in ("[MIME Cache]", *sorok))


@dataclass(frozen=True)
class Eset:
    """Egy jelenet: a megnyitandó kép és az XDG-fa tartalma."""

    nev: str
    fajl: str
    lang: str = "hu_HU.UTF-8"
    letezik: bool = True
    tarsitasok: tuple[tuple[str, str], ...] = ()
    gyorsitotarak: tuple[tuple[str, str], ...] = ()
    bejegyzesek: tuple[tuple[str, str, str], ...] = ()


_KEPNEZOK = (
    ("as", "eog.desktop", bejegyzes("Képnézegető", "eog %U")),
    ("as", "gimp.desktop", bejegyzes("GIMP", "gimp-2.10 %U")),
    ("ar1", "feh.desktop", bejegyzes("Feh", "feh --scale-down %f")),
    ("ar1", "ristretto.desktop", bejegyzes("Ristretto", "ristretto")),
    ("ar2", "darktable.desktop", bejegyzes("darktable", "darktable %F")),
    ("ar2", "shotwell.desktop", bejegyzes("Shotwell", "shotwell %U")),
)

ESETEK: tuple[Eset, ...] = (
    Eset(
        "alap_sorrend",
        "Kepek/kep.jpg",
        tarsitasok=(
            (
                "ks",
                alap("image/jpeg=eog.desktop;")
                + hozzaadott("image/jpeg=gimp.desktop;eog.desktop;"),
            ),
        ),
        bejegyzesek=_KEPNEZOK,
    ),
    Eset(
        "szokozos_ut",
        "Nyári képek/tó parti kép.jpg",
        tarsitasok=(("ks", hozzaadott("image/jpeg=nezo.desktop;eog.desktop;ristretto.desktop;")),),
        bejegyzesek=(
            (
                "as",
                "nezo.desktop",
                bejegyzes("Kép Néző", '"/opt/Kép Néző/nezo" --cim "Saját kép" %f'),
            ),
            *_KEPNEZOK,
        ),
    ),
    Eset(
        "idezojeles_fajlnev",
        "100% \"idézett\" 'kép' %f.jpg",
        tarsitasok=(("ks", alap("image/jpeg=eog.desktop;")),),
        bejegyzesek=_KEPNEZOK,
    ),
    Eset(
        "ismeretlen_tipus",
        "Kepek/valami.ismeretlen-kiterjesztes",
        tarsitasok=(("ks", alap("image/jpeg=eog.desktop;")),),
        bejegyzesek=_KEPNEZOK,
    ),
    Eset(
        "kiterjesztes_nelkul",
        "Kepek/fajl",
        tarsitasok=(("ks", alap("image/jpeg=eog.desktop;")),),
        bejegyzesek=_KEPNEZOK,
    ),
    Eset("ures_lista", "Kepek/kep.png", bejegyzesek=_KEPNEZOK),
    Eset(
        "hianyzo_bejegyzes",
        "Kepek/kep.jpg",
        tarsitasok=(("ks", alap("image/jpeg=nincs-ilyen.desktop;")),),
    ),
    Eset(
        "rejtett_es_hibas",
        "Kepek/kep.jpg",
        tarsitasok=(
            (
                "ks",
                hozzaadott(
                    "image/jpeg=rejtett.desktop;nem-latszik.desktop;hivatkozas.desktop;"
                    "exec-nelkul.desktop;ures-exec.desktop;tipus-nelkul.desktop;"
                    "szakasz-nelkul.desktop;olvashatatlan.desktop;nem-igaz.desktop;"
                    "latszik.desktop;"
                ),
            ),
        ),
        bejegyzesek=(
            ("as", "rejtett.desktop", bejegyzes("Rejtett", "rejtett %f", "Hidden=true")),
            ("as", "nem-latszik.desktop", bejegyzes("Belső", "belso %f", "NoDisplay=true")),
            ("as", "hivatkozas.desktop", bejegyzes("Hivatkozás", "hiv %f", tipus="Link")),
            ("as", "exec-nelkul.desktop", bejegyzes("Exec nélkül", None)),
            ("as", "ures-exec.desktop", bejegyzes("Üres Exec", "")),
            ("as", "tipus-nelkul.desktop", bejegyzes("Típus nélkül", "tn %f", tipus=None)),
            ("as", "szakasz-nelkul.desktop", "[Mas szakasz]\nType=Application\nExec=x\n"),
            ("as", "olvashatatlan.desktop", "szakasz nélküli sor\n"),
            # a későbbi könyvtár ép bejegyzése nem lép az olvashatatlan helyére
            ("ar1", "olvashatatlan.desktop", bejegyzes("Tartalék", "tartalek %f")),
            # csak a pontos `true` rejt
            (
                "as",
                "nem-igaz.desktop",
                bejegyzes("Nem igaz", "nemigaz %f", "Hidden=True", "NoDisplay=1"),
            ),
            ("as", "latszik.desktop", bejegyzes("Látszik", "latszik %f")),
        ),
    ),
    Eset(
        "elsobbseg_konyvtarak",
        "Kepek/kep.jpg",
        tarsitasok=(
            ("ks", hozzaadott("image/jpeg=gimp.desktop;")),
            ("kr1", alap("image/jpeg=eog.desktop;")),
            ("kr2", hozzaadott("image/jpeg=shotwell.desktop;")),
            ("as", hozzaadott("image/jpeg=darktable.desktop;")),
            ("ar1", alap("image/jpeg=feh.desktop;")),
        ),
        gyorsitotarak=(
            ("as", gyorsitotar("image/jpeg=ristretto.desktop;eog.desktop;")),
            ("ar2", gyorsitotar("image/jpeg=nezo.desktop;")),
        ),
        bejegyzesek=(*_KEPNEZOK, ("ar2", "nezo.desktop", bejegyzes("Néző", "nezo %f"))),
    ),
    Eset(
        "csak_gyorsitotar",
        "Kepek/kep.jpg",
        gyorsitotarak=(("ar1", gyorsitotar("image/jpeg=feh.desktop;eog.desktop;")),),
        bejegyzesek=_KEPNEZOK,
    ),
    Eset(
        "alapertelmezett_hianyzik",
        "Kepek/kep.jpg",
        tarsitasok=(
            (
                "ks",
                alap("image/jpeg=nincs-ilyen.desktop;")
                + hozzaadott("image/jpeg=feh.desktop;gimp.desktop;"),
            ),
        ),
        bejegyzesek=_KEPNEZOK,
    ),
    Eset(
        "felhasznaloi_elfedes",
        "Kepek/kep.jpg",
        tarsitasok=(("ks", hozzaadott("image/jpeg=eog.desktop;feh.desktop;")),),
        bejegyzesek=(
            ("as", "eog.desktop", bejegyzes("Képnézegető", "eog %U", "Hidden=true")),
            ("ar1", "eog.desktop", bejegyzes("Rendszer eog", "eog %U")),
            ("as", "feh.desktop", bejegyzes("Saját feh", "sajat-feh %f")),
            ("ar1", "feh.desktop", bejegyzes("Rendszer feh", "feh %f")),
        ),
    ),
    Eset(
        "eltavolitott",
        "Kepek/kep.jpg",
        tarsitasok=(("ks", eltavolitott("image/jpeg=eog.desktop;")),),
        gyorsitotarak=(("ar1", gyorsitotar("image/jpeg=eog.desktop;")),),
        bejegyzesek=_KEPNEZOK,
    ),
    Eset(
        "ures_tagok",
        "Kepek/kep.jpg",
        tarsitasok=(("ks", hozzaadott("image/jpeg= ; eog.desktop ;; gimp.desktop ")),),
        bejegyzesek=_KEPNEZOK,
    ),
    Eset(
        "nagybetus_kiterjesztes",
        "Kepek/KEP.JPG",
        tarsitasok=(("ks", alap("image/jpeg=eog.desktop;")),),
        bejegyzesek=_KEPNEZOK,
    ),
    Eset(
        "rendszertabla_felulirja",
        "Kepek/kep.gif",
        tarsitasok=(
            ("ks", hozzaadott("image/gif=eog.desktop;", "image/x-felulirt=gimp.desktop;")),
        ),
        bejegyzesek=_KEPNEZOK,
    ),
    Eset(
        "pontos_fajlnev",
        "Kepek/.jpg",
        tarsitasok=(("ks", alap("image/jpeg=eog.desktop;")),),
        bejegyzesek=_KEPNEZOK,
    ),
    Eset(
        "nyelv_hu",
        "Kepek/kep.jpg",
        tarsitasok=(("ks", hozzaadott("image/jpeg=a.desktop;b.desktop;c.desktop;d.desktop;")),),
        bejegyzesek=(
            (
                "as",
                "a.desktop",
                bejegyzes("A", "a %f", "Name[hu]=A rövid", "Name[hu_HU]=A teljes"),
            ),
            ("as", "b.desktop", bejegyzes("B", "b %f", "Name[hu]=B rövid", "Name[de]=B deutsch")),
            ("as", "c.desktop", bejegyzes("C alap", "c %f", "Name[hu]=")),
            ("as", "d.desktop", bejegyzes(None, "d %f")),
        ),
    ),
    Eset(
        "nyelv_valtozat",
        "Kepek/kep.jpg",
        lang="ca_ES.UTF-8@valencia",
        tarsitasok=(("ks", hozzaadott("image/jpeg=a.desktop;b.desktop;")),),
        bejegyzesek=(
            ("as", "a.desktop", bejegyzes("A", "a %f", "Name[ca@valencia]=nem", "Name[ca]=A ca")),
            ("as", "b.desktop", bejegyzes("B", "b %f", "Name[ca_ES]=B ca_ES", "Name[ca]=B ca")),
        ),
    ),
    Eset(
        "nyelv_nelkul",
        "Kepek/kep.jpg",
        lang="",
        tarsitasok=(("ks", hozzaadott("image/jpeg=a.desktop;b.desktop;")),),
        bejegyzesek=(
            ("as", "a.desktop", bejegyzes("A", "a %f", "Name[]=üres kulcs", "Name[hu]=A hu")),
            ("as", "b.desktop", bejegyzes(None, "b %f", "Name[hu]=B hu")),
        ),
    ),
    Eset(
        "nem_letezo_fajl",
        "Kepek/eltunt.jpg",
        letezik=False,
        tarsitasok=(("ks", alap("image/jpeg=eog.desktop;")),),
        bejegyzesek=_KEPNEZOK,
    ),
    Eset(
        "hibas_exec",
        "Kepek/kep.jpg",
        tarsitasok=(("ks", hozzaadott("image/jpeg=lezaratlan.desktop;eog.desktop;")),),
        bejegyzesek=(
            ("as", "lezaratlan.desktop", bejegyzes("Lezáratlan", 'nezo "lezaratlan %f')),
            *_KEPNEZOK,
        ),
    ),
    Eset(
        "csak_mezokod",
        "Kepek/kep.jpg",
        tarsitasok=(("ks", hozzaadott("image/jpeg=kodos.desktop;")),),
        bejegyzesek=(("as", "kodos.desktop", bejegyzes("Csak kód", "%f")),),
    ),
    # a tömörítő utótag a típus felismerése előtt lekerül: a tömörített kép a kép társításait kapja
    Eset(
        "tomoritett_kep",
        "Kepek/kep.jpg.gz",
        tarsitasok=(
            ("ks", alap("image/jpeg=eog.desktop;") + hozzaadott("application/gzip=feh.desktop;")),
        ),
        bejegyzesek=_KEPNEZOK,
    ),
    Eset(
        "tomoritett_rajz",
        "Kepek/rajz.svgz",
        tarsitasok=(
            ("ks", alap("image/svg+xml=gimp.desktop;") + hozzaadott("application/gzip=feh.desktop;")),
        ),
        bejegyzesek=_KEPNEZOK,
    ),
    # a tömörítő utótag betűre pontos: a `.GZ` maga a típus
    Eset(
        "nagybetus_tomorito",
        "Kepek/kep.jpg.GZ",
        tarsitasok=(
            ("ks", alap("image/jpeg=eog.desktop;") + hozzaadott("application/gzip=feh.desktop;")),
        ),
        bejegyzesek=_KEPNEZOK,
    ),
)

#: Az `Exec` sorok, amelyeknél a PicasaPy argumentumlistája magával a képpel kezdődik.
KEPET_INDITO_SOROK = ("%f", "%U --x", '"" %f', "%i", "%f nezo")

#: A választó mért kattintásai: jelenet -> a rákattintott sor sorszáma.
VALASZTASOK: tuple[tuple[str, int], ...] = (
    ("alap_sorrend", 1),
    ("szokozos_ut", 0),
    ("szokozos_ut", 2),
    ("elsobbseg_konyvtarak", 3),
)

_SZOKOZOS_KEP = "/k/Nyári képek/tó parti kép.jpg"
_TOVABBI_KEPEK = ("/k/kep.jpg", "/k/100% \"idézett\" 'kép' %f.jpg", "/k/a\\b;c|d&e $HOME *.jpg")
_TOBB_KEPPEL = ("gimp %U", '"/opt/Kép Néző/nezo" %f', "ristretto", "app --file=%f")

_EXEC_SOROK = (
    "gimp %U",
    "eog --new-instance %F",
    "feh --scale-down %f",
    "ristretto",
    "nezo %u",
    "app %c %i --title=100%% %u",
    'viewer "Kép neve" %f',
    '"/opt/Kép Néző/nezo" %f',
    "'/opt/Az én programom/futtat' --nyisd %F",
    r"/opt/Kep\ Nezo/nezo %u",
    r'nezo "a \"b\" c" %f',
    r'nezo "a\b" %f',
    r"nezo 'a\b' %f",
    r'nezo "a\\b" %f',
    r'nezo "\$HOME \`x\`" %f',
    "nezo  --egy\t--ketto \r\n %f",
    "nezo\u00a0egyben\u000bis %f",
    "app --file=%f",
    'nezo "%f"',
    'nezo "" %f',
    "nezo '' x''y %f",
    'nezo a"b c"d %f',
    "nezo %% %%f %%%f",
    "nezo 100% %1 %f %",
    "nezo %é %ű %f",
    "nezo %f %f",
    "nezo %i --icon %k %F",
    "nezo %d %D %n %N %v %m",
    "nezo x%dy %f",
    "env VAR=1 nezo %U",
    "nezo # nem megjegyzés %f",
    "sh -c 'nezo \"$1\"' sh %f",
    "%c nezo %f",
    "nezo \\",
    'nezo "lezaratlan %f',
    "nezo lezaratlan' %f",
    'nezo "vege\\',
    *KEPET_INDITO_SOROK,
)

EXEC_ESETEK: tuple[tuple[str, str], ...] = (
    *((sor, _SZOKOZOS_KEP) for sor in _EXEC_SOROK),
    *((sor, kep) for sor in _TOBB_KEPPEL for kep in _TOVABBI_KEPEK),
)

#: A rendszerek, amelyekre a héj-párbeszéd kérdése mérve van.
PLATFORMOK = ("win32", "linux", "darwin", "cygwin")

#: A héj-párbeszéd mintaútjai (a második windowsos alakú, fájlt nem érint).
NATIV_KEP = "Nyári képek/tó parti kép.jpg"
WINDOWS_UT = "C:\\Képek\\Nyári képek\\tó parti kép.jpg"
