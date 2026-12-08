// A `megnyitas_ezzel_meres.py` futtatott PicasaPy-kimenete; kézzel nem szerkeszthető.
// A mezőket `|`, a listaelemeket (a mező végén is) `~` zárja, a különleges jelek `{uXXXX}`
// alakúak. A `@K` a mintaképek mappája.
const PICASAPY_BEEPITETT: &str = r###"jpg|image/jpeg
jpeg|image/jpeg
jpe|image/jpeg
tif|image/tiff
tiff|image/tiff
bmp|image/bmp
gif|image/gif
psd|
png|image/png
tga|
webp|
heic|image/heic
heif|image/heif
avif|image/avif
3fr|
arw|
cr2|
crw|
dcr|
dng|
kdc|
mrw|
nef|
nrw|
orf|
pef|
raf|
raw|
rw2|
sr2|
srf|
x3f|
3g2|audio/3gpp2
3gp|audio/3gpp
asf|
avi|video/x-msvideo
divx|
m2t|
m2ts|
m2v|
m4v|
mkv|
mmv|
mod|
mp4|video/mp4
mpeg|video/mpeg
mpg|video/mpeg
mts|
ogg|
ogv|
tod|
tp|
ts|
ty|
wmv|
mov|video/quicktime
webm|video/webm
svg|image/svg+xml
tar|application/x-tar
gz|
bz2|
xz|
br|
"###;
const PICASAPY_BEEPITETT_UTAK: &str = r###"/k/kep.jpg.gz|image/jpeg
/k/kep.JPG.gz|image/jpeg
/k/kep.jpg.GZ|
/k/kep.jpg.bz2|image/jpeg
/k/kep.jpg.xz|image/jpeg
/k/kep.jpg.br|image/jpeg
/k/kep.jpg.Z|image/jpeg
/k/kep.jpg.z|
/k/rajz.svgz|image/svg+xml
/k/rajz.SVGZ|image/svg+xml
/k/csomag.tgz|application/x-tar
/k/csomag.TGZ|application/x-tar
/k/csomag.taz|application/x-tar
/k/csomag.tz|application/x-tar
/k/csomag.tbz2|application/x-tar
/k/csomag.txz|application/x-tar
/k/kep.gz|
/k/.jpg.gz|
/k/.svgz|
/k/..tgz|
/k/.rejtett.tgz|application/x-tar
/k/kep.jpg.gz.gz|
/k/kep.jpg.gz.bz2|
/k/rajz.svgz.gz|
/k/rajz.gz.svgz|image/svg+xml
/k/kep.jpg.gz.ismeretlen|
/k/kep.tgz.jpg|image/jpeg
/k/mappa.gz/kep.jpg|image/jpeg
/k/mappa.jpg/fajl.gz|
"###;
const PICASAPY_RENDSZERTABLA: &str = r###"webp|image/webp
gif|image/x-felulirt
cr2|image/x-canon-cr2
mkv|video/x-matroska
pmin|image/x-picarust-minta
PMIN2|image/x-picarust-minta
ketszer|image/x-elso
ketszer|image/x-masodik
gz|application/gzip
svg|image/svg+xml
svgz|image/svg+xml
"###;
const PICASAPY_TIPUSOK: &str = r###"/k/kep.jpg|image/jpeg
/k/KEP.JPG|image/jpeg
/k/kep.Jpg|image/jpeg
/k/kep.jpeg|image/jpeg
/k/kep.jpe|image/jpeg
/k/.jpg|
/k/..jpg|
/k/.rejtett.jpg|image/jpeg
/k/a..jpg|image/jpeg
/k/kep.|
/k/kep|
/k/mappa.jpg/fajl|
/k/Nyári képek/tó parti kép.jpg|image/jpeg
/k/kep.tar.jpg|image/jpeg
/k/kep.jpg.ismeretlen|
/k/kep.webp|image/webp
/k/kep.gif|image/x-felulirt
/k/kep.cr2|image/x-canon-cr2
/k/kep.mkv|video/x-matroska
/k/kep.pmin|image/x-picarust-minta
/k/kep.PMIN2|
/k/kep.pmin2|
/k/kep.ketszer|image/x-masodik
/k/kep.xyz123|
/k/film.MOV|video/quicktime
/k/film.mp4|video/mp4
/k/kep.heic|image/heic
/k/kep.jpg?x|
/k/kep.jpg#x|
/k/kep.jpg.gz|image/jpeg
/k/kep.JPG.gz|image/jpeg
/k/kep.jpg.GZ|application/gzip
/k/kep.jpg.bz2|image/jpeg
/k/kep.jpg.xz|image/jpeg
/k/kep.jpg.br|image/jpeg
/k/kep.jpg.Z|image/jpeg
/k/kep.jpg.z|
/k/rajz.svgz|image/svg+xml
/k/rajz.SVGZ|image/svg+xml
/k/csomag.tgz|application/x-tar
/k/csomag.TGZ|application/x-tar
/k/csomag.taz|application/x-tar
/k/csomag.tz|application/x-tar
/k/csomag.tbz2|application/x-tar
/k/csomag.txz|application/x-tar
/k/kep.gz|
/k/.jpg.gz|
/k/.svgz|
/k/..tgz|
/k/.rejtett.tgz|application/x-tar
/k/kep.jpg.gz.gz|application/gzip
/k/kep.jpg.gz.bz2|application/gzip
/k/rajz.svgz.gz|image/svg+xml
/k/rajz.gz.svgz|image/svg+xml
/k/kep.jpg.gz.ismeretlen|
/k/kep.tgz.jpg|image/jpeg
/k/mappa.gz/kep.jpg|image/jpeg
/k/mappa.jpg/fajl.gz|
"###;
const PICASAPY_ESETEK: &str = r###"alap_sorrend|@K/Kepek/kep.jpg|hu_HU.UTF-8|1
szokozos_ut|@K/Nyári képek/tó parti kép.jpg|hu_HU.UTF-8|1
idezojeles_fajlnev|@K/100% {u0022}idézett{u0022} 'kép' %f.jpg|hu_HU.UTF-8|1
ismeretlen_tipus|@K/Kepek/valami.ismeretlen-kiterjesztes|hu_HU.UTF-8|1
kiterjesztes_nelkul|@K/Kepek/fajl|hu_HU.UTF-8|1
ures_lista|@K/Kepek/kep.png|hu_HU.UTF-8|1
hianyzo_bejegyzes|@K/Kepek/kep.jpg|hu_HU.UTF-8|1
rejtett_es_hibas|@K/Kepek/kep.jpg|hu_HU.UTF-8|1
elsobbseg_konyvtarak|@K/Kepek/kep.jpg|hu_HU.UTF-8|1
csak_gyorsitotar|@K/Kepek/kep.jpg|hu_HU.UTF-8|1
alapertelmezett_hianyzik|@K/Kepek/kep.jpg|hu_HU.UTF-8|1
felhasznaloi_elfedes|@K/Kepek/kep.jpg|hu_HU.UTF-8|1
eltavolitott|@K/Kepek/kep.jpg|hu_HU.UTF-8|1
ures_tagok|@K/Kepek/kep.jpg|hu_HU.UTF-8|1
nagybetus_kiterjesztes|@K/Kepek/KEP.JPG|hu_HU.UTF-8|1
rendszertabla_felulirja|@K/Kepek/kep.gif|hu_HU.UTF-8|1
pontos_fajlnev|@K/Kepek/.jpg|hu_HU.UTF-8|1
nyelv_hu|@K/Kepek/kep.jpg|hu_HU.UTF-8|1
nyelv_valtozat|@K/Kepek/kep.jpg|ca_ES.UTF-8@valencia|1
nyelv_nelkul|@K/Kepek/kep.jpg||1
nem_letezo_fajl|@K/Kepek/eltunt.jpg|hu_HU.UTF-8|0
hibas_exec|@K/Kepek/kep.jpg|hu_HU.UTF-8|1
csak_mezokod|@K/Kepek/kep.jpg|hu_HU.UTF-8|1
tomoritett_kep|@K/Kepek/kep.jpg.gz|hu_HU.UTF-8|1
tomoritett_rajz|@K/Kepek/rajz.svgz|hu_HU.UTF-8|1
nagybetus_tomorito|@K/Kepek/kep.jpg.GZ|hu_HU.UTF-8|1
"###;
const PICASAPY_TARSITASOK: &str = r###"alap_sorrend|0|alap|image/jpeg|eog.desktop{u003b}
alap_sorrend|0|hozzaadott|image/jpeg|gimp.desktop{u003b}eog.desktop{u003b}
szokozos_ut|0|hozzaadott|image/jpeg|nezo.desktop{u003b}eog.desktop{u003b}ristretto.desktop{u003b}
idezojeles_fajlnev|0|alap|image/jpeg|eog.desktop{u003b}
ismeretlen_tipus|0|alap|image/jpeg|eog.desktop{u003b}
kiterjesztes_nelkul|0|alap|image/jpeg|eog.desktop{u003b}
hianyzo_bejegyzes|0|alap|image/jpeg|nincs-ilyen.desktop{u003b}
rejtett_es_hibas|0|hozzaadott|image/jpeg|rejtett.desktop{u003b}nem-latszik.desktop{u003b}hivatkozas.desktop{u003b}exec-nelkul.desktop{u003b}ures-exec.desktop{u003b}tipus-nelkul.desktop{u003b}szakasz-nelkul.desktop{u003b}olvashatatlan.desktop{u003b}nem-igaz.desktop{u003b}latszik.desktop{u003b}
elsobbseg_konyvtarak|0|hozzaadott|image/jpeg|gimp.desktop{u003b}
elsobbseg_konyvtarak|1|alap|image/jpeg|eog.desktop{u003b}
elsobbseg_konyvtarak|2|hozzaadott|image/jpeg|shotwell.desktop{u003b}
elsobbseg_konyvtarak|3|hozzaadott|image/jpeg|darktable.desktop{u003b}
elsobbseg_konyvtarak|4|alap|image/jpeg|feh.desktop{u003b}
elsobbseg_konyvtarak|0|gyorsitotar|image/jpeg|ristretto.desktop{u003b}eog.desktop{u003b}
elsobbseg_konyvtarak|1|gyorsitotar|image/jpeg|nezo.desktop{u003b}
csak_gyorsitotar|0|gyorsitotar|image/jpeg|feh.desktop{u003b}eog.desktop{u003b}
alapertelmezett_hianyzik|0|alap|image/jpeg|nincs-ilyen.desktop{u003b}
alapertelmezett_hianyzik|0|hozzaadott|image/jpeg|feh.desktop{u003b}gimp.desktop{u003b}
felhasznaloi_elfedes|0|hozzaadott|image/jpeg|eog.desktop{u003b}feh.desktop{u003b}
eltavolitott|0|gyorsitotar|image/jpeg|eog.desktop{u003b}
ures_tagok|0|hozzaadott|image/jpeg|{u003b} eog.desktop {u003b}{u003b} gimp.desktop
nagybetus_kiterjesztes|0|alap|image/jpeg|eog.desktop{u003b}
rendszertabla_felulirja|0|hozzaadott|image/gif|eog.desktop{u003b}
rendszertabla_felulirja|0|hozzaadott|image/x-felulirt|gimp.desktop{u003b}
pontos_fajlnev|0|alap|image/jpeg|eog.desktop{u003b}
nyelv_hu|0|hozzaadott|image/jpeg|a.desktop{u003b}b.desktop{u003b}c.desktop{u003b}d.desktop{u003b}
nyelv_valtozat|0|hozzaadott|image/jpeg|a.desktop{u003b}b.desktop{u003b}
nyelv_nelkul|0|hozzaadott|image/jpeg|a.desktop{u003b}b.desktop{u003b}
nem_letezo_fajl|0|alap|image/jpeg|eog.desktop{u003b}
hibas_exec|0|hozzaadott|image/jpeg|lezaratlan.desktop{u003b}eog.desktop{u003b}
csak_mezokod|0|hozzaadott|image/jpeg|kodos.desktop{u003b}
tomoritett_kep|0|alap|image/jpeg|eog.desktop{u003b}
tomoritett_kep|0|hozzaadott|application/gzip|feh.desktop{u003b}
tomoritett_rajz|0|alap|image/svg+xml|gimp.desktop{u003b}
tomoritett_rajz|0|hozzaadott|application/gzip|feh.desktop{u003b}
nagybetus_tomorito|0|alap|image/jpeg|eog.desktop{u003b}
nagybetus_tomorito|0|hozzaadott|application/gzip|feh.desktop{u003b}
"###;
const PICASAPY_BEJEGYZESEK: &str = r###"alap_sorrend|eog.desktop|Type~Application~Name~Képnézegető~Exec~eog %U~
alap_sorrend|gimp.desktop|Type~Application~Name~GIMP~Exec~gimp-2.10 %U~
alap_sorrend|feh.desktop|Type~Application~Name~Feh~Exec~feh --scale-down %f~
alap_sorrend|ristretto.desktop|Type~Application~Name~Ristretto~Exec~ristretto~
alap_sorrend|darktable.desktop|Type~Application~Name~darktable~Exec~darktable %F~
alap_sorrend|shotwell.desktop|Type~Application~Name~Shotwell~Exec~shotwell %U~
szokozos_ut|eog.desktop|Type~Application~Name~Képnézegető~Exec~eog %U~
szokozos_ut|gimp.desktop|Type~Application~Name~GIMP~Exec~gimp-2.10 %U~
szokozos_ut|nezo.desktop|Type~Application~Name~Kép Néző~Exec~{u0022}/opt/Kép Néző/nezo{u0022} --cim {u0022}Saját kép{u0022} %f~
szokozos_ut|feh.desktop|Type~Application~Name~Feh~Exec~feh --scale-down %f~
szokozos_ut|ristretto.desktop|Type~Application~Name~Ristretto~Exec~ristretto~
szokozos_ut|darktable.desktop|Type~Application~Name~darktable~Exec~darktable %F~
szokozos_ut|shotwell.desktop|Type~Application~Name~Shotwell~Exec~shotwell %U~
idezojeles_fajlnev|eog.desktop|Type~Application~Name~Képnézegető~Exec~eog %U~
idezojeles_fajlnev|gimp.desktop|Type~Application~Name~GIMP~Exec~gimp-2.10 %U~
idezojeles_fajlnev|feh.desktop|Type~Application~Name~Feh~Exec~feh --scale-down %f~
idezojeles_fajlnev|ristretto.desktop|Type~Application~Name~Ristretto~Exec~ristretto~
idezojeles_fajlnev|darktable.desktop|Type~Application~Name~darktable~Exec~darktable %F~
idezojeles_fajlnev|shotwell.desktop|Type~Application~Name~Shotwell~Exec~shotwell %U~
ismeretlen_tipus|eog.desktop|Type~Application~Name~Képnézegető~Exec~eog %U~
ismeretlen_tipus|gimp.desktop|Type~Application~Name~GIMP~Exec~gimp-2.10 %U~
ismeretlen_tipus|feh.desktop|Type~Application~Name~Feh~Exec~feh --scale-down %f~
ismeretlen_tipus|ristretto.desktop|Type~Application~Name~Ristretto~Exec~ristretto~
ismeretlen_tipus|darktable.desktop|Type~Application~Name~darktable~Exec~darktable %F~
ismeretlen_tipus|shotwell.desktop|Type~Application~Name~Shotwell~Exec~shotwell %U~
kiterjesztes_nelkul|eog.desktop|Type~Application~Name~Képnézegető~Exec~eog %U~
kiterjesztes_nelkul|gimp.desktop|Type~Application~Name~GIMP~Exec~gimp-2.10 %U~
kiterjesztes_nelkul|feh.desktop|Type~Application~Name~Feh~Exec~feh --scale-down %f~
kiterjesztes_nelkul|ristretto.desktop|Type~Application~Name~Ristretto~Exec~ristretto~
kiterjesztes_nelkul|darktable.desktop|Type~Application~Name~darktable~Exec~darktable %F~
kiterjesztes_nelkul|shotwell.desktop|Type~Application~Name~Shotwell~Exec~shotwell %U~
ures_lista|eog.desktop|Type~Application~Name~Képnézegető~Exec~eog %U~
ures_lista|gimp.desktop|Type~Application~Name~GIMP~Exec~gimp-2.10 %U~
ures_lista|feh.desktop|Type~Application~Name~Feh~Exec~feh --scale-down %f~
ures_lista|ristretto.desktop|Type~Application~Name~Ristretto~Exec~ristretto~
ures_lista|darktable.desktop|Type~Application~Name~darktable~Exec~darktable %F~
ures_lista|shotwell.desktop|Type~Application~Name~Shotwell~Exec~shotwell %U~
rejtett_es_hibas|exec-nelkul.desktop|Type~Application~Name~Exec nélkül~
rejtett_es_hibas|hivatkozas.desktop|Type~Link~Name~Hivatkozás~Exec~hiv %f~
rejtett_es_hibas|latszik.desktop|Type~Application~Name~Látszik~Exec~latszik %f~
rejtett_es_hibas|nem-igaz.desktop|Type~Application~Name~Nem igaz~Exec~nemigaz %f~Hidden~True~NoDisplay~1~
rejtett_es_hibas|nem-latszik.desktop|Type~Application~Name~Belső~Exec~belso %f~NoDisplay~true~
rejtett_es_hibas|olvashatatlan.desktop|
rejtett_es_hibas|rejtett.desktop|Type~Application~Name~Rejtett~Exec~rejtett %f~Hidden~true~
rejtett_es_hibas|szakasz-nelkul.desktop|
rejtett_es_hibas|tipus-nelkul.desktop|Name~Típus nélkül~Exec~tn %f~
rejtett_es_hibas|ures-exec.desktop|Type~Application~Name~Üres Exec~Exec~~
rejtett_es_hibas|olvashatatlan.desktop|Type~Application~Name~Tartalék~Exec~tartalek %f~
elsobbseg_konyvtarak|eog.desktop|Type~Application~Name~Képnézegető~Exec~eog %U~
elsobbseg_konyvtarak|gimp.desktop|Type~Application~Name~GIMP~Exec~gimp-2.10 %U~
elsobbseg_konyvtarak|feh.desktop|Type~Application~Name~Feh~Exec~feh --scale-down %f~
elsobbseg_konyvtarak|ristretto.desktop|Type~Application~Name~Ristretto~Exec~ristretto~
elsobbseg_konyvtarak|darktable.desktop|Type~Application~Name~darktable~Exec~darktable %F~
elsobbseg_konyvtarak|nezo.desktop|Type~Application~Name~Néző~Exec~nezo %f~
elsobbseg_konyvtarak|shotwell.desktop|Type~Application~Name~Shotwell~Exec~shotwell %U~
csak_gyorsitotar|eog.desktop|Type~Application~Name~Képnézegető~Exec~eog %U~
csak_gyorsitotar|gimp.desktop|Type~Application~Name~GIMP~Exec~gimp-2.10 %U~
csak_gyorsitotar|feh.desktop|Type~Application~Name~Feh~Exec~feh --scale-down %f~
csak_gyorsitotar|ristretto.desktop|Type~Application~Name~Ristretto~Exec~ristretto~
csak_gyorsitotar|darktable.desktop|Type~Application~Name~darktable~Exec~darktable %F~
csak_gyorsitotar|shotwell.desktop|Type~Application~Name~Shotwell~Exec~shotwell %U~
alapertelmezett_hianyzik|eog.desktop|Type~Application~Name~Képnézegető~Exec~eog %U~
alapertelmezett_hianyzik|gimp.desktop|Type~Application~Name~GIMP~Exec~gimp-2.10 %U~
alapertelmezett_hianyzik|feh.desktop|Type~Application~Name~Feh~Exec~feh --scale-down %f~
alapertelmezett_hianyzik|ristretto.desktop|Type~Application~Name~Ristretto~Exec~ristretto~
alapertelmezett_hianyzik|darktable.desktop|Type~Application~Name~darktable~Exec~darktable %F~
alapertelmezett_hianyzik|shotwell.desktop|Type~Application~Name~Shotwell~Exec~shotwell %U~
felhasznaloi_elfedes|eog.desktop|Type~Application~Name~Képnézegető~Exec~eog %U~Hidden~true~
felhasznaloi_elfedes|feh.desktop|Type~Application~Name~Saját feh~Exec~sajat-feh %f~
felhasznaloi_elfedes|eog.desktop|Type~Application~Name~Rendszer eog~Exec~eog %U~
felhasznaloi_elfedes|feh.desktop|Type~Application~Name~Rendszer feh~Exec~feh %f~
eltavolitott|eog.desktop|Type~Application~Name~Képnézegető~Exec~eog %U~
eltavolitott|gimp.desktop|Type~Application~Name~GIMP~Exec~gimp-2.10 %U~
eltavolitott|feh.desktop|Type~Application~Name~Feh~Exec~feh --scale-down %f~
eltavolitott|ristretto.desktop|Type~Application~Name~Ristretto~Exec~ristretto~
eltavolitott|darktable.desktop|Type~Application~Name~darktable~Exec~darktable %F~
eltavolitott|shotwell.desktop|Type~Application~Name~Shotwell~Exec~shotwell %U~
ures_tagok|eog.desktop|Type~Application~Name~Képnézegető~Exec~eog %U~
ures_tagok|gimp.desktop|Type~Application~Name~GIMP~Exec~gimp-2.10 %U~
ures_tagok|feh.desktop|Type~Application~Name~Feh~Exec~feh --scale-down %f~
ures_tagok|ristretto.desktop|Type~Application~Name~Ristretto~Exec~ristretto~
ures_tagok|darktable.desktop|Type~Application~Name~darktable~Exec~darktable %F~
ures_tagok|shotwell.desktop|Type~Application~Name~Shotwell~Exec~shotwell %U~
nagybetus_kiterjesztes|eog.desktop|Type~Application~Name~Képnézegető~Exec~eog %U~
nagybetus_kiterjesztes|gimp.desktop|Type~Application~Name~GIMP~Exec~gimp-2.10 %U~
nagybetus_kiterjesztes|feh.desktop|Type~Application~Name~Feh~Exec~feh --scale-down %f~
nagybetus_kiterjesztes|ristretto.desktop|Type~Application~Name~Ristretto~Exec~ristretto~
nagybetus_kiterjesztes|darktable.desktop|Type~Application~Name~darktable~Exec~darktable %F~
nagybetus_kiterjesztes|shotwell.desktop|Type~Application~Name~Shotwell~Exec~shotwell %U~
rendszertabla_felulirja|eog.desktop|Type~Application~Name~Képnézegető~Exec~eog %U~
rendszertabla_felulirja|gimp.desktop|Type~Application~Name~GIMP~Exec~gimp-2.10 %U~
rendszertabla_felulirja|feh.desktop|Type~Application~Name~Feh~Exec~feh --scale-down %f~
rendszertabla_felulirja|ristretto.desktop|Type~Application~Name~Ristretto~Exec~ristretto~
rendszertabla_felulirja|darktable.desktop|Type~Application~Name~darktable~Exec~darktable %F~
rendszertabla_felulirja|shotwell.desktop|Type~Application~Name~Shotwell~Exec~shotwell %U~
pontos_fajlnev|eog.desktop|Type~Application~Name~Képnézegető~Exec~eog %U~
pontos_fajlnev|gimp.desktop|Type~Application~Name~GIMP~Exec~gimp-2.10 %U~
pontos_fajlnev|feh.desktop|Type~Application~Name~Feh~Exec~feh --scale-down %f~
pontos_fajlnev|ristretto.desktop|Type~Application~Name~Ristretto~Exec~ristretto~
pontos_fajlnev|darktable.desktop|Type~Application~Name~darktable~Exec~darktable %F~
pontos_fajlnev|shotwell.desktop|Type~Application~Name~Shotwell~Exec~shotwell %U~
nyelv_hu|a.desktop|Type~Application~Name~A~Exec~a %f~Name[hu]~A rövid~Name[hu_HU]~A teljes~
nyelv_hu|b.desktop|Type~Application~Name~B~Exec~b %f~Name[hu]~B rövid~Name[de]~B deutsch~
nyelv_hu|c.desktop|Type~Application~Name~C alap~Exec~c %f~Name[hu]~~
nyelv_hu|d.desktop|Type~Application~Exec~d %f~
nyelv_valtozat|a.desktop|Type~Application~Name~A~Exec~a %f~Name[ca@valencia]~nem~Name[ca]~A ca~
nyelv_valtozat|b.desktop|Type~Application~Name~B~Exec~b %f~Name[ca_ES]~B ca_ES~Name[ca]~B ca~
nyelv_nelkul|a.desktop|Type~Application~Name~A~Exec~a %f~Name[]~üres kulcs~Name[hu]~A hu~
nyelv_nelkul|b.desktop|Type~Application~Exec~b %f~Name[hu]~B hu~
nem_letezo_fajl|eog.desktop|Type~Application~Name~Képnézegető~Exec~eog %U~
nem_letezo_fajl|gimp.desktop|Type~Application~Name~GIMP~Exec~gimp-2.10 %U~
nem_letezo_fajl|feh.desktop|Type~Application~Name~Feh~Exec~feh --scale-down %f~
nem_letezo_fajl|ristretto.desktop|Type~Application~Name~Ristretto~Exec~ristretto~
nem_letezo_fajl|darktable.desktop|Type~Application~Name~darktable~Exec~darktable %F~
nem_letezo_fajl|shotwell.desktop|Type~Application~Name~Shotwell~Exec~shotwell %U~
hibas_exec|eog.desktop|Type~Application~Name~Képnézegető~Exec~eog %U~
hibas_exec|gimp.desktop|Type~Application~Name~GIMP~Exec~gimp-2.10 %U~
hibas_exec|lezaratlan.desktop|Type~Application~Name~Lezáratlan~Exec~nezo {u0022}lezaratlan %f~
hibas_exec|feh.desktop|Type~Application~Name~Feh~Exec~feh --scale-down %f~
hibas_exec|ristretto.desktop|Type~Application~Name~Ristretto~Exec~ristretto~
hibas_exec|darktable.desktop|Type~Application~Name~darktable~Exec~darktable %F~
hibas_exec|shotwell.desktop|Type~Application~Name~Shotwell~Exec~shotwell %U~
csak_mezokod|kodos.desktop|Type~Application~Name~Csak kód~Exec~%f~
tomoritett_kep|eog.desktop|Type~Application~Name~Képnézegető~Exec~eog %U~
tomoritett_kep|gimp.desktop|Type~Application~Name~GIMP~Exec~gimp-2.10 %U~
tomoritett_kep|feh.desktop|Type~Application~Name~Feh~Exec~feh --scale-down %f~
tomoritett_kep|ristretto.desktop|Type~Application~Name~Ristretto~Exec~ristretto~
tomoritett_kep|darktable.desktop|Type~Application~Name~darktable~Exec~darktable %F~
tomoritett_kep|shotwell.desktop|Type~Application~Name~Shotwell~Exec~shotwell %U~
tomoritett_rajz|eog.desktop|Type~Application~Name~Képnézegető~Exec~eog %U~
tomoritett_rajz|gimp.desktop|Type~Application~Name~GIMP~Exec~gimp-2.10 %U~
tomoritett_rajz|feh.desktop|Type~Application~Name~Feh~Exec~feh --scale-down %f~
tomoritett_rajz|ristretto.desktop|Type~Application~Name~Ristretto~Exec~ristretto~
tomoritett_rajz|darktable.desktop|Type~Application~Name~darktable~Exec~darktable %F~
tomoritett_rajz|shotwell.desktop|Type~Application~Name~Shotwell~Exec~shotwell %U~
nagybetus_tomorito|eog.desktop|Type~Application~Name~Képnézegető~Exec~eog %U~
nagybetus_tomorito|gimp.desktop|Type~Application~Name~GIMP~Exec~gimp-2.10 %U~
nagybetus_tomorito|feh.desktop|Type~Application~Name~Feh~Exec~feh --scale-down %f~
nagybetus_tomorito|ristretto.desktop|Type~Application~Name~Ristretto~Exec~ristretto~
nagybetus_tomorito|darktable.desktop|Type~Application~Name~darktable~Exec~darktable %F~
nagybetus_tomorito|shotwell.desktop|Type~Application~Name~Shotwell~Exec~shotwell %U~
"###;
const PICASAPY_LISTAK: &str = r###"alap_sorrend|eog.desktop|Képnézegető|eog %U
alap_sorrend|gimp.desktop|GIMP|gimp-2.10 %U
szokozos_ut|nezo.desktop|Kép Néző|{u0022}/opt/Kép Néző/nezo{u0022} --cim {u0022}Saját kép{u0022} %f
szokozos_ut|eog.desktop|Képnézegető|eog %U
szokozos_ut|ristretto.desktop|Ristretto|ristretto
idezojeles_fajlnev|eog.desktop|Képnézegető|eog %U
rejtett_es_hibas|nem-igaz.desktop|Nem igaz|nemigaz %f
rejtett_es_hibas|latszik.desktop|Látszik|latszik %f
elsobbseg_konyvtarak|gimp.desktop|GIMP|gimp-2.10 %U
elsobbseg_konyvtarak|eog.desktop|Képnézegető|eog %U
elsobbseg_konyvtarak|shotwell.desktop|Shotwell|shotwell %U
elsobbseg_konyvtarak|darktable.desktop|darktable|darktable %F
elsobbseg_konyvtarak|feh.desktop|Feh|feh --scale-down %f
elsobbseg_konyvtarak|ristretto.desktop|Ristretto|ristretto
elsobbseg_konyvtarak|nezo.desktop|Néző|nezo %f
csak_gyorsitotar|feh.desktop|Feh|feh --scale-down %f
csak_gyorsitotar|eog.desktop|Képnézegető|eog %U
alapertelmezett_hianyzik|feh.desktop|Feh|feh --scale-down %f
alapertelmezett_hianyzik|gimp.desktop|GIMP|gimp-2.10 %U
felhasznaloi_elfedes|feh.desktop|Saját feh|sajat-feh %f
eltavolitott|eog.desktop|Képnézegető|eog %U
ures_tagok|eog.desktop|Képnézegető|eog %U
ures_tagok|gimp.desktop|GIMP|gimp-2.10 %U
nagybetus_kiterjesztes|eog.desktop|Képnézegető|eog %U
rendszertabla_felulirja|gimp.desktop|GIMP|gimp-2.10 %U
nyelv_hu|a.desktop|A teljes|a %f
nyelv_hu|b.desktop|B rövid|b %f
nyelv_hu|c.desktop|C alap|c %f
nyelv_hu|d.desktop|d.desktop|d %f
nyelv_valtozat|a.desktop|A ca|a %f
nyelv_valtozat|b.desktop|B ca_ES|b %f
nyelv_nelkul|a.desktop|A|a %f
nyelv_nelkul|b.desktop|b.desktop|b %f
hibas_exec|lezaratlan.desktop|Lezáratlan|nezo {u0022}lezaratlan %f
hibas_exec|eog.desktop|Képnézegető|eog %U
csak_mezokod|kodos.desktop|Csak kód|%f
tomoritett_kep|eog.desktop|Képnézegető|eog %U
tomoritett_rajz|gimp.desktop|GIMP|gimp-2.10 %U
nagybetus_tomorito|feh.desktop|Feh|feh --scale-down %f
"###;
const PICASAPY_VALASZTO: &str = r###"alap_sorrend|0|1|0|1|Képnézegető~GIMP~
szokozos_ut|0|1|0|1|Kép Néző~Képnézegető~Ristretto~
idezojeles_fajlnev|0|1|0|1|Képnézegető~
ismeretlen_tipus|-1|0|1|0|
kiterjesztes_nelkul|-1|0|1|0|
ures_lista|-1|0|1|0|
hianyzo_bejegyzes|-1|0|1|0|
rejtett_es_hibas|0|1|0|1|Nem igaz~Látszik~
elsobbseg_konyvtarak|0|1|0|1|GIMP~Képnézegető~Shotwell~darktable~Feh~Ristretto~Néző~
csak_gyorsitotar|0|1|0|1|Feh~Képnézegető~
alapertelmezett_hianyzik|0|1|0|1|Feh~GIMP~
felhasznaloi_elfedes|0|1|0|1|Saját feh~
eltavolitott|0|1|0|1|Képnézegető~
ures_tagok|0|1|0|1|Képnézegető~GIMP~
nagybetus_kiterjesztes|0|1|0|1|Képnézegető~
rendszertabla_felulirja|0|1|0|1|GIMP~
pontos_fajlnev|-1|0|1|0|
nyelv_hu|0|1|0|1|A teljes~B rövid~C alap~d.desktop~
nyelv_valtozat|0|1|0|1|A ca~B ca_ES~
nyelv_nelkul|0|1|0|1|A~b.desktop~
nem_letezo_fajl|-1|0|1|0|
hibas_exec|0|1|0|1|Lezáratlan~Képnézegető~
csak_mezokod|0|1|0|1|Csak kód~
tomoritett_kep|0|1|0|1|Képnézegető~
tomoritett_rajz|0|1|0|1|GIMP~
nagybetus_tomorito|0|1|0|1|Feh~
"###;
const PICASAPY_INDITASOK: &str = r###"alap_sorrend|eog.desktop|ok|eog~@K/Kepek/kep.jpg~|1
alap_sorrend|gimp.desktop|ok|gimp-2.10~@K/Kepek/kep.jpg~|1
alap_sorrend|nincs-a-listan.desktop|hiba|Unable to open application~|0
szokozos_ut|nezo.desktop|ok|/opt/Kép Néző/nezo~--cim~Saját kép~@K/Nyári képek/tó parti kép.jpg~|1
szokozos_ut|eog.desktop|ok|eog~@K/Nyári képek/tó parti kép.jpg~|1
szokozos_ut|ristretto.desktop|ok|ristretto~@K/Nyári képek/tó parti kép.jpg~|1
szokozos_ut|nincs-a-listan.desktop|hiba|Unable to open application~|0
idezojeles_fajlnev|eog.desktop|ok|eog~@K/100% {u0022}idézett{u0022} 'kép' %f.jpg~|1
idezojeles_fajlnev|nincs-a-listan.desktop|hiba|Unable to open application~|0
ismeretlen_tipus|nincs-a-listan.desktop|hiba|Unable to open application~|0
kiterjesztes_nelkul|nincs-a-listan.desktop|hiba|Unable to open application~|0
ures_lista|nincs-a-listan.desktop|hiba|Unable to open application~|0
hianyzo_bejegyzes|nincs-a-listan.desktop|hiba|Unable to open application~|0
rejtett_es_hibas|nem-igaz.desktop|ok|nemigaz~@K/Kepek/kep.jpg~|1
rejtett_es_hibas|latszik.desktop|ok|latszik~@K/Kepek/kep.jpg~|1
rejtett_es_hibas|nincs-a-listan.desktop|hiba|Unable to open application~|0
elsobbseg_konyvtarak|gimp.desktop|ok|gimp-2.10~@K/Kepek/kep.jpg~|1
elsobbseg_konyvtarak|eog.desktop|ok|eog~@K/Kepek/kep.jpg~|1
elsobbseg_konyvtarak|shotwell.desktop|ok|shotwell~@K/Kepek/kep.jpg~|1
elsobbseg_konyvtarak|darktable.desktop|ok|darktable~@K/Kepek/kep.jpg~|1
elsobbseg_konyvtarak|feh.desktop|ok|feh~--scale-down~@K/Kepek/kep.jpg~|1
elsobbseg_konyvtarak|ristretto.desktop|ok|ristretto~@K/Kepek/kep.jpg~|1
elsobbseg_konyvtarak|nezo.desktop|ok|nezo~@K/Kepek/kep.jpg~|1
elsobbseg_konyvtarak|nincs-a-listan.desktop|hiba|Unable to open application~|0
csak_gyorsitotar|feh.desktop|ok|feh~--scale-down~@K/Kepek/kep.jpg~|1
csak_gyorsitotar|eog.desktop|ok|eog~@K/Kepek/kep.jpg~|1
csak_gyorsitotar|nincs-a-listan.desktop|hiba|Unable to open application~|0
alapertelmezett_hianyzik|feh.desktop|ok|feh~--scale-down~@K/Kepek/kep.jpg~|1
alapertelmezett_hianyzik|gimp.desktop|ok|gimp-2.10~@K/Kepek/kep.jpg~|1
alapertelmezett_hianyzik|nincs-a-listan.desktop|hiba|Unable to open application~|0
felhasznaloi_elfedes|feh.desktop|ok|sajat-feh~@K/Kepek/kep.jpg~|1
felhasznaloi_elfedes|nincs-a-listan.desktop|hiba|Unable to open application~|0
eltavolitott|eog.desktop|ok|eog~@K/Kepek/kep.jpg~|1
eltavolitott|nincs-a-listan.desktop|hiba|Unable to open application~|0
ures_tagok|eog.desktop|ok|eog~@K/Kepek/kep.jpg~|1
ures_tagok|gimp.desktop|ok|gimp-2.10~@K/Kepek/kep.jpg~|1
ures_tagok|nincs-a-listan.desktop|hiba|Unable to open application~|0
nagybetus_kiterjesztes|eog.desktop|ok|eog~@K/Kepek/KEP.JPG~|1
nagybetus_kiterjesztes|nincs-a-listan.desktop|hiba|Unable to open application~|0
rendszertabla_felulirja|gimp.desktop|ok|gimp-2.10~@K/Kepek/kep.gif~|1
rendszertabla_felulirja|nincs-a-listan.desktop|hiba|Unable to open application~|0
pontos_fajlnev|nincs-a-listan.desktop|hiba|Unable to open application~|0
nyelv_hu|a.desktop|ok|a~@K/Kepek/kep.jpg~|1
nyelv_hu|b.desktop|ok|b~@K/Kepek/kep.jpg~|1
nyelv_hu|c.desktop|ok|c~@K/Kepek/kep.jpg~|1
nyelv_hu|d.desktop|ok|d~@K/Kepek/kep.jpg~|1
nyelv_hu|nincs-a-listan.desktop|hiba|Unable to open application~|0
nyelv_valtozat|a.desktop|ok|a~@K/Kepek/kep.jpg~|1
nyelv_valtozat|b.desktop|ok|b~@K/Kepek/kep.jpg~|1
nyelv_valtozat|nincs-a-listan.desktop|hiba|Unable to open application~|0
nyelv_nelkul|a.desktop|ok|a~@K/Kepek/kep.jpg~|1
nyelv_nelkul|b.desktop|ok|b~@K/Kepek/kep.jpg~|1
nyelv_nelkul|nincs-a-listan.desktop|hiba|Unable to open application~|0
nem_letezo_fajl|nincs-a-listan.desktop|hiba|nincs ilyen fájl: @K/Kepek/eltunt.jpg~|0
hibas_exec|lezaratlan.desktop|kivetel|ValueError~|0
hibas_exec|eog.desktop|ok|eog~@K/Kepek/kep.jpg~|1
hibas_exec|nincs-a-listan.desktop|hiba|Unable to open application~|0
csak_mezokod|kodos.desktop|ok|@K/Kepek/kep.jpg~|1
csak_mezokod|nincs-a-listan.desktop|hiba|Unable to open application~|0
tomoritett_kep|eog.desktop|ok|eog~@K/Kepek/kep.jpg.gz~|1
tomoritett_kep|nincs-a-listan.desktop|hiba|Unable to open application~|0
tomoritett_rajz|gimp.desktop|ok|gimp-2.10~@K/Kepek/rajz.svgz~|1
tomoritett_rajz|nincs-a-listan.desktop|hiba|Unable to open application~|0
nagybetus_tomorito|feh.desktop|ok|feh~--scale-down~@K/Kepek/kep.jpg.GZ~|1
nagybetus_tomorito|nincs-a-listan.desktop|hiba|Unable to open application~|0
"###;
const PICASAPY_MENU: &str = r###"alap_sorrend|0|contextMenuOpenWith:Open With~|contextMenuOpenWithApp_eog.desktop:Képnézegető~contextMenuOpenWithApp_gimp.desktop:GIMP~elvalaszto~contextMenuOpenWithChoose:Open With...~
szokozos_ut|0|contextMenuOpenWith:Open With~|contextMenuOpenWithApp_nezo.desktop:Kép Néző~contextMenuOpenWithApp_eog.desktop:Képnézegető~contextMenuOpenWithApp_ristretto.desktop:Ristretto~elvalaszto~contextMenuOpenWithChoose:Open With...~
idezojeles_fajlnev|0|contextMenuOpenWith:Open With~|contextMenuOpenWithApp_eog.desktop:Képnézegető~elvalaszto~contextMenuOpenWithChoose:Open With...~
ismeretlen_tipus|0|contextMenuOpenWith:Open With~|contextMenuOpenWithChoose:Open With...~
kiterjesztes_nelkul|0|contextMenuOpenWith:Open With~|contextMenuOpenWithChoose:Open With...~
ures_lista|0|contextMenuOpenWith:Open With~|contextMenuOpenWithChoose:Open With...~
hianyzo_bejegyzes|0|contextMenuOpenWith:Open With~|contextMenuOpenWithChoose:Open With...~
rejtett_es_hibas|0|contextMenuOpenWith:Open With~|contextMenuOpenWithApp_nem-igaz.desktop:Nem igaz~contextMenuOpenWithApp_latszik.desktop:Látszik~elvalaszto~contextMenuOpenWithChoose:Open With...~
elsobbseg_konyvtarak|0|contextMenuOpenWith:Open With~|contextMenuOpenWithApp_gimp.desktop:GIMP~contextMenuOpenWithApp_eog.desktop:Képnézegető~contextMenuOpenWithApp_shotwell.desktop:Shotwell~contextMenuOpenWithApp_darktable.desktop:darktable~contextMenuOpenWithApp_feh.desktop:Feh~contextMenuOpenWithApp_ristretto.desktop:Ristretto~contextMenuOpenWithApp_nezo.desktop:Néző~elvalaszto~contextMenuOpenWithChoose:Open With...~
csak_gyorsitotar|0|contextMenuOpenWith:Open With~|contextMenuOpenWithApp_feh.desktop:Feh~contextMenuOpenWithApp_eog.desktop:Képnézegető~elvalaszto~contextMenuOpenWithChoose:Open With...~
alapertelmezett_hianyzik|0|contextMenuOpenWith:Open With~|contextMenuOpenWithApp_feh.desktop:Feh~contextMenuOpenWithApp_gimp.desktop:GIMP~elvalaszto~contextMenuOpenWithChoose:Open With...~
felhasznaloi_elfedes|0|contextMenuOpenWith:Open With~|contextMenuOpenWithApp_feh.desktop:Saját feh~elvalaszto~contextMenuOpenWithChoose:Open With...~
eltavolitott|0|contextMenuOpenWith:Open With~|contextMenuOpenWithApp_eog.desktop:Képnézegető~elvalaszto~contextMenuOpenWithChoose:Open With...~
ures_tagok|0|contextMenuOpenWith:Open With~|contextMenuOpenWithApp_eog.desktop:Képnézegető~contextMenuOpenWithApp_gimp.desktop:GIMP~elvalaszto~contextMenuOpenWithChoose:Open With...~
nagybetus_kiterjesztes|0|contextMenuOpenWith:Open With~|contextMenuOpenWithApp_eog.desktop:Képnézegető~elvalaszto~contextMenuOpenWithChoose:Open With...~
rendszertabla_felulirja|0|contextMenuOpenWith:Open With~|contextMenuOpenWithApp_gimp.desktop:GIMP~elvalaszto~contextMenuOpenWithChoose:Open With...~
pontos_fajlnev|0|contextMenuOpenWith:Open With~|contextMenuOpenWithChoose:Open With...~
nyelv_hu|0|contextMenuOpenWith:Open With~|contextMenuOpenWithApp_a.desktop:A teljes~contextMenuOpenWithApp_b.desktop:B rövid~contextMenuOpenWithApp_c.desktop:C alap~contextMenuOpenWithApp_d.desktop:d.desktop~elvalaszto~contextMenuOpenWithChoose:Open With...~
nyelv_valtozat|0|contextMenuOpenWith:Open With~|contextMenuOpenWithApp_a.desktop:A ca~contextMenuOpenWithApp_b.desktop:B ca_ES~elvalaszto~contextMenuOpenWithChoose:Open With...~
nyelv_nelkul|0|contextMenuOpenWith:Open With~|contextMenuOpenWithApp_a.desktop:A~contextMenuOpenWithApp_b.desktop:b.desktop~elvalaszto~contextMenuOpenWithChoose:Open With...~
nem_letezo_fajl|0|contextMenuOpenWith:Open With~|contextMenuOpenWithChoose:Open With...~
hibas_exec|0|contextMenuOpenWith:Open With~|contextMenuOpenWithApp_lezaratlan.desktop:Lezáratlan~contextMenuOpenWithApp_eog.desktop:Képnézegető~elvalaszto~contextMenuOpenWithChoose:Open With...~
csak_mezokod|0|contextMenuOpenWith:Open With~|contextMenuOpenWithApp_kodos.desktop:Csak kód~elvalaszto~contextMenuOpenWithChoose:Open With...~
tomoritett_kep|0|contextMenuOpenWith:Open With~|contextMenuOpenWithApp_eog.desktop:Képnézegető~elvalaszto~contextMenuOpenWithChoose:Open With...~
tomoritett_rajz|0|contextMenuOpenWith:Open With~|contextMenuOpenWithApp_gimp.desktop:GIMP~elvalaszto~contextMenuOpenWithChoose:Open With...~
nagybetus_tomorito|0|contextMenuOpenWith:Open With~|contextMenuOpenWithApp_feh.desktop:Feh~elvalaszto~contextMenuOpenWithChoose:Open With...~
|1|contextMenuOpenWithNative:Open With~|
"###;
const PICASAPY_VALASZTASOK: &str = r###"alap_sorrend|1|1|ok|gimp-2.10~@K/Kepek/kep.jpg~|1|0|1
szokozos_ut|0|0|ok|/opt/Kép Néző/nezo~--cim~Saját kép~@K/Nyári képek/tó parti kép.jpg~|1|0|1
szokozos_ut|2|2|ok|ristretto~@K/Nyári képek/tó parti kép.jpg~|1|0|1
elsobbseg_konyvtarak|3|3|ok|darktable~@K/Kepek/kep.jpg~|1|0|1
"###;
const PICASAPY_EXEC: &str = r###"gimp %U|/k/Nyári képek/tó parti kép.jpg|ok|gimp~/k/Nyári képek/tó parti kép.jpg~
eog --new-instance %F|/k/Nyári képek/tó parti kép.jpg|ok|eog~--new-instance~/k/Nyári képek/tó parti kép.jpg~
feh --scale-down %f|/k/Nyári képek/tó parti kép.jpg|ok|feh~--scale-down~/k/Nyári képek/tó parti kép.jpg~
ristretto|/k/Nyári képek/tó parti kép.jpg|ok|ristretto~/k/Nyári képek/tó parti kép.jpg~
nezo %u|/k/Nyári képek/tó parti kép.jpg|ok|nezo~/k/Nyári képek/tó parti kép.jpg~
app %c %i --title=100%% %u|/k/Nyári képek/tó parti kép.jpg|ok|app~--title=100%~/k/Nyári képek/tó parti kép.jpg~
viewer {u0022}Kép neve{u0022} %f|/k/Nyári képek/tó parti kép.jpg|ok|viewer~Kép neve~/k/Nyári képek/tó parti kép.jpg~
{u0022}/opt/Kép Néző/nezo{u0022} %f|/k/Nyári képek/tó parti kép.jpg|ok|/opt/Kép Néző/nezo~/k/Nyári képek/tó parti kép.jpg~
'/opt/Az én programom/futtat' --nyisd %F|/k/Nyári képek/tó parti kép.jpg|ok|/opt/Az én programom/futtat~--nyisd~/k/Nyári képek/tó parti kép.jpg~
/opt/Kep\ Nezo/nezo %u|/k/Nyári képek/tó parti kép.jpg|ok|/opt/Kep Nezo/nezo~/k/Nyári képek/tó parti kép.jpg~
nezo {u0022}a \{u0022}b\{u0022} c{u0022} %f|/k/Nyári képek/tó parti kép.jpg|ok|nezo~a {u0022}b{u0022} c~/k/Nyári képek/tó parti kép.jpg~
nezo {u0022}a\b{u0022} %f|/k/Nyári képek/tó parti kép.jpg|ok|nezo~a\b~/k/Nyári képek/tó parti kép.jpg~
nezo 'a\b' %f|/k/Nyári képek/tó parti kép.jpg|ok|nezo~a\b~/k/Nyári képek/tó parti kép.jpg~
nezo {u0022}a\\b{u0022} %f|/k/Nyári képek/tó parti kép.jpg|ok|nezo~a\b~/k/Nyári képek/tó parti kép.jpg~
nezo {u0022}\$HOME \`x\`{u0022} %f|/k/Nyári képek/tó parti kép.jpg|ok|nezo~\$HOME \`x\`~/k/Nyári képek/tó parti kép.jpg~
nezo  --egy{u0009}--ketto {u000d}{u000a} %f|/k/Nyári képek/tó parti kép.jpg|ok|nezo~--egy~--ketto~/k/Nyári képek/tó parti kép.jpg~
nezo{u00a0}egyben{u000b}is %f|/k/Nyári képek/tó parti kép.jpg|ok|nezo{u00a0}egyben{u000b}is~/k/Nyári képek/tó parti kép.jpg~
app --file=%f|/k/Nyári képek/tó parti kép.jpg|ok|app~--file=~/k/Nyári képek/tó parti kép.jpg~
nezo {u0022}%f{u0022}|/k/Nyári képek/tó parti kép.jpg|ok|nezo~/k/Nyári képek/tó parti kép.jpg~
nezo {u0022}{u0022} %f|/k/Nyári képek/tó parti kép.jpg|ok|nezo~/k/Nyári képek/tó parti kép.jpg~
nezo '' x''y %f|/k/Nyári képek/tó parti kép.jpg|ok|nezo~xy~/k/Nyári képek/tó parti kép.jpg~
nezo a{u0022}b c{u0022}d %f|/k/Nyári képek/tó parti kép.jpg|ok|nezo~ab cd~/k/Nyári képek/tó parti kép.jpg~
nezo %% %%f %%%f|/k/Nyári képek/tó parti kép.jpg|ok|nezo~%~%f~%~/k/Nyári képek/tó parti kép.jpg~
nezo 100% %1 %f %|/k/Nyári képek/tó parti kép.jpg|ok|nezo~100%~%1~/k/Nyári képek/tó parti kép.jpg~%~
nezo %é %ű %f|/k/Nyári képek/tó parti kép.jpg|ok|nezo~%é~%ű~/k/Nyári képek/tó parti kép.jpg~
nezo %f %f|/k/Nyári képek/tó parti kép.jpg|ok|nezo~/k/Nyári képek/tó parti kép.jpg~/k/Nyári képek/tó parti kép.jpg~
nezo %i --icon %k %F|/k/Nyári képek/tó parti kép.jpg|ok|nezo~--icon~/k/Nyári képek/tó parti kép.jpg~
nezo %d %D %n %N %v %m|/k/Nyári képek/tó parti kép.jpg|ok|nezo~/k/Nyári képek/tó parti kép.jpg~
nezo x%dy %f|/k/Nyári képek/tó parti kép.jpg|ok|nezo~xy~/k/Nyári képek/tó parti kép.jpg~
env VAR=1 nezo %U|/k/Nyári képek/tó parti kép.jpg|ok|env~VAR=1~nezo~/k/Nyári képek/tó parti kép.jpg~
nezo # nem megjegyzés %f|/k/Nyári képek/tó parti kép.jpg|ok|nezo~#~nem~megjegyzés~/k/Nyári képek/tó parti kép.jpg~
sh -c 'nezo {u0022}$1{u0022}' sh %f|/k/Nyári képek/tó parti kép.jpg|ok|sh~-c~nezo {u0022}$1{u0022}~sh~/k/Nyári képek/tó parti kép.jpg~
%c nezo %f|/k/Nyári képek/tó parti kép.jpg|ok|nezo~/k/Nyári képek/tó parti kép.jpg~
nezo \|/k/Nyári képek/tó parti kép.jpg|kivetel|No escaped character~
nezo {u0022}lezaratlan %f|/k/Nyári képek/tó parti kép.jpg|kivetel|No closing quotation~
nezo lezaratlan' %f|/k/Nyári képek/tó parti kép.jpg|kivetel|No closing quotation~
nezo {u0022}vege\|/k/Nyári képek/tó parti kép.jpg|kivetel|No escaped character~
%f|/k/Nyári képek/tó parti kép.jpg|ok|/k/Nyári képek/tó parti kép.jpg~
%U --x|/k/Nyári képek/tó parti kép.jpg|ok|/k/Nyári képek/tó parti kép.jpg~--x~
{u0022}{u0022} %f|/k/Nyári képek/tó parti kép.jpg|ok|/k/Nyári képek/tó parti kép.jpg~
%i|/k/Nyári képek/tó parti kép.jpg|ok|/k/Nyári képek/tó parti kép.jpg~
%f nezo|/k/Nyári képek/tó parti kép.jpg|ok|/k/Nyári képek/tó parti kép.jpg~nezo~
gimp %U|/k/kep.jpg|ok|gimp~/k/kep.jpg~
gimp %U|/k/100% {u0022}idézett{u0022} 'kép' %f.jpg|ok|gimp~/k/100% {u0022}idézett{u0022} 'kép' %f.jpg~
gimp %U|/k/a\b{u003b}c{u007c}d&e $HOME *.jpg|ok|gimp~/k/a\b{u003b}c{u007c}d&e $HOME *.jpg~
{u0022}/opt/Kép Néző/nezo{u0022} %f|/k/kep.jpg|ok|/opt/Kép Néző/nezo~/k/kep.jpg~
{u0022}/opt/Kép Néző/nezo{u0022} %f|/k/100% {u0022}idézett{u0022} 'kép' %f.jpg|ok|/opt/Kép Néző/nezo~/k/100% {u0022}idézett{u0022} 'kép' %f.jpg~
{u0022}/opt/Kép Néző/nezo{u0022} %f|/k/a\b{u003b}c{u007c}d&e $HOME *.jpg|ok|/opt/Kép Néző/nezo~/k/a\b{u003b}c{u007c}d&e $HOME *.jpg~
ristretto|/k/kep.jpg|ok|ristretto~/k/kep.jpg~
ristretto|/k/100% {u0022}idézett{u0022} 'kép' %f.jpg|ok|ristretto~/k/100% {u0022}idézett{u0022} 'kép' %f.jpg~
ristretto|/k/a\b{u003b}c{u007c}d&e $HOME *.jpg|ok|ristretto~/k/a\b{u003b}c{u007c}d&e $HOME *.jpg~
app --file=%f|/k/kep.jpg|ok|app~--file=~/k/kep.jpg~
app --file=%f|/k/100% {u0022}idézett{u0022} 'kép' %f.jpg|ok|app~--file=~/k/100% {u0022}idézett{u0022} 'kép' %f.jpg~
app --file=%f|/k/a\b{u003b}c{u007c}d&e $HOME *.jpg|ok|app~--file=~/k/a\b{u003b}c{u007c}d&e $HOME *.jpg~
"###;
const PICASAPY_KEPINDITAS: &str = r###"%f|0|hiba|Unable to open application~
%f|1|elindult|@K/Kepek/kep.jpg~
%U --x|0|hiba|Unable to open application~
%U --x|1|elindult|@K/Kepek/kep.jpg~--x~
{u0022}{u0022} %f|0|hiba|Unable to open application~
{u0022}{u0022} %f|1|elindult|@K/Kepek/kep.jpg~
%i|0|hiba|Unable to open application~
%i|1|elindult|@K/Kepek/kep.jpg~
%f nezo|0|hiba|Unable to open application~
%f nezo|1|elindult|@K/Kepek/kep.jpg~nezo~
"###;
const PICASAPY_RENDSZEREK: &str = r###"win32|1
linux|0
darwin|0
cygwin|0
"###;
const PICASAPY_NATIV: &str = r###"letezo|@K/Nyári képek/tó parti kép.jpg|ok|rundll32.exe~shell32.dll,OpenAs_RunDLL~@K/Nyári képek/tó parti kép.jpg~|0
nem_letezo|@K/eltunt.jpg|hiba|nincs ilyen fájl: @K/eltunt.jpg~|0
inditasi_hiba|@K/Nyári képek/tó parti kép.jpg|hiba|Unable to open application~|0
windows_ut|C:\Képek\Nyári képek\tó parti kép.jpg|ok|rundll32.exe~shell32.dll,OpenAs_RunDLL~C:\Képek\Nyári képek\tó parti kép.jpg~|0
"###;
const PICASAPY_NATIV_KISERLET: &str = r###"inditasi_hiba|rundll32.exe~shell32.dll,OpenAs_RunDLL~@K/Nyári képek/tó parti kép.jpg~|0
"###;
const PICASAPY_SZOVEGEK: &str = r###"valaszto_cim|Open With...|Társítás...
megnyitas|Open|Megnyitás
megse|Cancel|Mégse
ures_lista|No application is associated with this file type.|Ehhez a fájltípushoz nincs társított alkalmazás.
menu_cim|Open With|Társítás
menu_valaszto|Open With...|Társítás...
menu_nativ|Open With|Társítás
inditasi_hiba|Unable to open application|Nem lehet megnyitni az alkalmazást
nincs_fajl|nincs ilyen fájl: @K/Kepek/kep.png.nincs|nincs ilyen fájl: @K/Kepek/kep.png.nincs
"###;
