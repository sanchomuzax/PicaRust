// GENERÁLT FÁJL, kézzel ne szerkeszd: tests/megnyitas_ezzel_lemez_meres.py

pub(super) type Parok = &'static [(&'static str, &'static str)];
pub(super) type IniEset = (
    &'static str,
    &'static [u8],
    Option<&'static [(&'static str, Parok)]>,
);
pub(super) type TipusEset = (&'static str, &'static str, Parok);
pub(super) type FaEset = (
    &'static str,
    &'static [(&'static str, &'static str, &'static str)],
);

/// (név, a fájl bájtjai, a PicasaPy olvasata: szakaszok és párok; `None`: kimarad)
pub(super) const INI_ESETEK: &[IniEset] = &[
    ("alap", b"[Default Applications]\nimage/jpeg=a.desktop;b.desktop;\n", Some(&[("Default Applications", &[("image/jpeg", "a.desktop;b.desktop;")])])),
    ("kettospont_es_terkozok", b"[S]\n  Kulcs : v  \nk2   =   v2   \n", Some(&[("S", &[("Kulcs", "v"), ("k2", "v2")])])),
    ("megjegyzesek", b"# c\n; c2\n[S]\nk=v # nem megjegyzes\n  # behuzott\nk2=v2 ; ez is ertek\n", Some(&[("S", &[("k", "v # nem megjegyzes"), ("k2", "v2 ; ez is ertek")])])),
    ("szakasz_elotti_sor", b"k=v\n[S]\nk=v\n", None),
    ("elvalaszto_nelkuli_sor", b"[S]\nk=v\nszoveg\n", None),
    ("ures_kulcs", b"[S]\n=v\n", None),
    ("ismetelt_szakasz_es_kulcs", b"[S]\nk=1\n[T]\nx=1\n[S]\nk=2\ny=3\n", Some(&[("S", &[("k", "2"), ("y", "3")]), ("T", &[("x", "1")])])),
    ("folytatosor", b"[S]\nk=a\n b\n\n c\nk2=d\n", Some(&[("S", &[("k", "a\nb\n\nc"), ("k2", "d")])])),
    ("zaro_ures_sorok", b"[S]\nk=a\n\n\n", Some(&[("S", &[("k", "a")])])),
    ("megjegyzes_a_folytatasban", b"[S]\nk=a\n # c\n b\n", Some(&[("S", &[("k", "a\nb")])])),
    ("behuzott_fejlec_folytatas", b"[S]\nk=v\n  [T]\nx=y\n", Some(&[("S", &[("k", "v\n[T]"), ("x", "y")])])),
    ("behuzott_elso_kulcs", b"[S]\n    k=v\n    l=w\n", Some(&[("S", &[("k", "v"), ("l", "w")])])),
    ("alap_szakasz", b"[DEFAULT]\nx=1\ny=0\n[S]\ny=2\n", Some(&[("S", &[("x", "1"), ("y", "2")])])),
    ("fejlec_utani_szoveg", b"[S] ez meg\nk=v\n", Some(&[("S", &[("k", "v")])])),
    ("szogletes_a_nevben", b"[a]b]\nk=v\n", Some(&[("a]b", &[("k", "v")])])),
    ("ures_fejlec", b"[S]\n[]\n", None),
    ("ures_ertek_es_egyenlosegjel", b"[S]\nk=\nl=a=b\nm:n=o\n", Some(&[("S", &[("k", ""), ("l", "a=b"), ("m", "n=o")])])),
    ("kis_es_nagybetu", b"[s]\nKulcs=1\nkulcs=2\n[S]\nKulcs=3\n", Some(&[("S", &[("Kulcs", "3")]), ("s", &[("Kulcs", "1"), ("kulcs", "2")])])),
    ("sorvegek", b"[S]\r\nk=v\r\nl=w\rm=x\n", Some(&[("S", &[("k", "v"), ("l", "w"), ("m", "x")])])),
    ("bom", b"\xef\xbb\xbf[S]\nk=v\n", None),
    ("nem_utf8", b"[S]\nk=\xff\n", None),
    ("ures_fajl", b"", Some(&[])),
    ("csak_ekezetes", b"[Szakasz n\xc3\xa9v]\nkulcs \xc5\x91=\xc3\xa9rt\xc3\xa9k \xc5\xb1\n", Some(&[("Szakasz név", &[("kulcs ő", "érték ű")])])),
];

/// (név, a `mime.types` tartalma, a felvett (kiterjesztés, típus) párok)
pub(super) const TIPUSTABLA_ESETEK: &[TipusEset] = &[
    ("alap", "image/x-egy egy ketto\n", &[("egy", "image/x-egy"), ("ketto", "image/x-egy")]),
    ("megjegyzes", "# image/x-nem nem\nimage/x-egy egy # nem kell ide\nimage/x-k fo#o #bar baz\n", &[("egy", "image/x-egy"), ("fo#o", "image/x-k")]),
    ("tipus_kiterjesztes_nelkul", "image/x-ures\n\n   \n", &[]),
    ("tabulator_es_ismetles", "\timage/x-a\ttab\r\nimage/x-b tab\n", &[("tab", "image/x-b")]),
];

/// A próba XDG-fája; a `/` végű bejegyzés mappa.
pub(super) const FA_FAJLOK: &[(&str, &str)] = &[
    ("ks/mimeapps.list", "[Default Applications]\nimage/jpeg=eog.desktop;\n"),
    ("kr1/mimeapps.list", "image/jpeg=rossz.desktop\n[Added Associations]\n"),
    ("kr2/mimeapps.list", "[Added Associations]\nimage/jpeg= kr2.desktop ;eog.desktop;\n"),
    ("as/applications/mimeapps.list", "[Default Applications]\nimage/x-proba=adat.desktop\nimage/jpeg=adat.desktop\n"),
    ("ar1/applications/mimeinfo.cache", "[MIME Cache]\nimage/jpeg=cache1.desktop;eog.desktop;\n"),
    ("ar2/applications/mimeinfo.cache", "[MIME Cache]\nimage/jpeg=cache2.desktop;hianyzik.desktop;arnyek.desktop;mappa.desktop;al/mely.desktop;rejtett.desktop\n"),
    ("ar2/applications/eog.desktop", "[Desktop Entry]\nType=Application\nName=Nézegető\nExec=eog %U\n"),
    ("ar1/applications/kr2.desktop", "[Desktop Entry]\nType=Application\nName=Kr kettő\nName[hu]=Magyar név\nExec=kr2 %f\n"),
    ("as/applications/adat.desktop", "[Desktop Entry]\nType=Application\nName=Adat\nExec=adat\n"),
    ("ar1/applications/cache1.desktop", "[Desktop Entry]\nType=Application\nName=Egy\nExec=egy\n"),
    ("as/applications/cache2.desktop", "[Desktop Entry]\nType=Application\nName=Kettő\nExec=ketto\n"),
    ("ar2/applications/cache2.desktop", "[Desktop Entry]\nType=Application\nName=Nem ez\nExec=nem\n"),
    ("as/applications/arnyek.desktop", "nincs fejléc\n"),
    ("ar1/applications/arnyek.desktop", "[Desktop Entry]\nType=Application\nName=Elfedve\nExec=elfedve\n"),
    ("as/applications/mappa.desktop/", ""),
    ("ar1/applications/mappa.desktop", "[Desktop Entry]\nType=Application\nName=Mappa mögött\nExec=mogott\n"),
    ("ar1/applications/al/mely.desktop", "[Desktop Entry]\nType=Application\nName=Mélyen\nExec=mely\n"),
    ("ar1/applications/rejtett.desktop", "[Desktop Entry]\nType=Application\nName=Rejtett\nExec=r\nNoDisplay=true\n"),
    ("ar1/applications/rossz.desktop", "[Desktop Entry]\nType=Application\nName=Rossz\nExec=rossz\n"),
    ("mime.types", "image/x-proba prb\n"),
];

pub(super) const FA_NYELV: &str = "hu_HU.UTF-8";

/// (kép, a PicasaPy `apps_for_file` listája: azonosító, név, `Exec`)
pub(super) const FA_EREDMENYEK: &[FaEset] = &[
    ("kep.jpg", &[("eog.desktop", "Nézegető", "eog %U"), ("kr2.desktop", "Magyar név", "kr2 %f"), ("adat.desktop", "Adat", "adat"), ("cache1.desktop", "Egy", "egy"), ("cache2.desktop", "Kettő", "ketto"), ("mappa.desktop", "Mappa mögött", "mogott"), ("al/mely.desktop", "Mélyen", "mely")]),
    ("KEP.JPG", &[("eog.desktop", "Nézegető", "eog %U"), ("kr2.desktop", "Magyar név", "kr2 %f"), ("adat.desktop", "Adat", "adat"), ("cache1.desktop", "Egy", "egy"), ("cache2.desktop", "Kettő", "ketto"), ("mappa.desktop", "Mappa mögött", "mogott"), ("al/mely.desktop", "Mélyen", "mely")]),
    ("kep.prb", &[("adat.desktop", "Adat", "adat")]),
    ("kep.png", &[]),
    ("kep.ismeretlen", &[]),
    ("kep", &[]),
];
