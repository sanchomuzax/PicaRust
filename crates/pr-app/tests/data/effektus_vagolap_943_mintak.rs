// A futtatott PicasaPy kimenete (`tests/effektus_vagolap_943_picasapy.py ini`).
// Kézzel ne szerkeszd.

struct PicasaPyEset {
    nev: &'static str,
    elotte: &'static [u8],
    beillesztve: &'static [u8],
    visszavonva: &'static [u8],
}

const PICASAPY_ESETEK: &[PicasaPyEset] = &[
    PicasaPyEset {
        nev: "sima-effekt",
        elotte: b"[forras.jpg]\r\nfilters=bw=1;sepia=1;\r\n[cel-1.jpg]\r\nfilters=sepia=1;\r\nstar=yes\r\n",
        beillesztve: b"[forras.jpg]\r\nfilters=bw=1;sepia=1;\r\n[cel-1.jpg]\r\nfilters=bw=1;sepia=1;\r\nstar=yes\r\n[cel-2.jpg]\r\nfilters=bw=1;sepia=1;\r\n",
        visszavonva: b"[forras.jpg]\r\nfilters=bw=1;sepia=1;\r\n[cel-1.jpg]\r\nfilters=sepia=1;\r\nstar=yes\r\n",
    },
    PicasaPyEset {
        nev: "vagas",
        elotte: b"[forras.jpg]\r\nfilters=crop64=1,40004000c000c000;bw=1;\r\ncrop=rect64(40004000c000c000)\r\n[cel-1.jpg]\r\ncaption=\xc5\x90rs\xc3\xa9g \xc3\xa9s t\xc3\xbck\xc3\xb6r\r\n[cel-2.jpg]\r\nfilters=bw=1;\r\ncrop=rect64(1111111122222222)\r\n",
        beillesztve: b"[forras.jpg]\r\nfilters=crop64=1,40004000c000c000;bw=1;\r\ncrop=rect64(40004000c000c000)\r\n[cel-1.jpg]\r\ncaption=\xc5\x90rs\xc3\xa9g \xc3\xa9s t\xc3\xbck\xc3\xb6r\r\nfilters=crop64=1,40004000c000c000;bw=1;\r\ncrop=rect64(40004000c000c000)\r\n[cel-2.jpg]\r\nfilters=crop64=1,40004000c000c000;bw=1;\r\ncrop=rect64(40004000c000c000)\r\n",
        visszavonva: b"[forras.jpg]\r\nfilters=crop64=1,40004000c000c000;bw=1;\r\ncrop=rect64(40004000c000c000)\r\n[cel-1.jpg]\r\ncaption=\xc5\x90rs\xc3\xa9g \xc3\xa9s t\xc3\xbck\xc3\xb6r\r\n[cel-2.jpg]\r\nfilters=bw=1;\r\ncrop=rect64(1111111122222222)\r\n",
    },
    PicasaPyEset {
        nev: "vagas-rovid-es-nagybetus",
        elotte: b"[forras.jpg]\nfilters=crop64=1,40004000C000C000;crop64=1,8000ffffffff;\n[cel-1.jpg]\nfilters=enhance=1;\n",
        beillesztve: b"[forras.jpg]\nfilters=crop64=1,40004000C000C000;crop64=1,8000ffffffff;\n[cel-1.jpg]\nfilters=crop64=1,40004000C000C000;crop64=1,8000ffffffff;\ncrop=rect64(00008000ffffffff)\n[cel-2.jpg]\nfilters=crop64=1,40004000C000C000;crop64=1,8000ffffffff;\ncrop=rect64(00008000ffffffff)\n",
        visszavonva: b"[forras.jpg]\nfilters=crop64=1,40004000C000C000;crop64=1,8000ffffffff;\n[cel-1.jpg]\nfilters=enhance=1;\n",
    },
    PicasaPyEset {
        nev: "teruleti-javitas",
        elotte: b"[forras.jpg]\r\nfilters=retouch=1;redeye=1,rect64(3f84a1c04bd0b0e0);enhance=1;\r\n[cel-1.jpg]\r\nfilters=sepia=1;\r\ncrop=rect64(1111111122222222)\r\n[cel-2.jpg]\r\nrotate=rotate(1)\r\n",
        beillesztve: b"[forras.jpg]\r\nfilters=retouch=1;redeye=1,rect64(3f84a1c04bd0b0e0);enhance=1;\r\n[cel-1.jpg]\r\nfilters=retouch=1;redeye=1,rect64(3f84a1c04bd0b0e0);enhance=1;\r\n[cel-2.jpg]\r\nrotate=rotate(1)\r\nfilters=retouch=1;redeye=1,rect64(3f84a1c04bd0b0e0);enhance=1;\r\n",
        visszavonva: b"[forras.jpg]\r\nfilters=retouch=1;redeye=1,rect64(3f84a1c04bd0b0e0);enhance=1;\r\n[cel-1.jpg]\r\nfilters=sepia=1;\r\ncrop=rect64(1111111122222222)\r\n[cel-2.jpg]\r\nrotate=rotate(1)\r\n",
    },
    PicasaPyEset {
        nev: "ismeretlen-szuro",
        elotte: b"[Picasa]\r\nname=Ny\xc3\xa1r\r\nismeretlen_mappakulcs=1\r\n[forras.jpg]\r\nfilters=nincsilyen=1,0.500000,xyz;bw=1;\r\n[cel-1.jpg]\r\nfilters=finetune2=1,0.100000;\r\nismeretlen_kulcs=ertek\r\n[cel-2.jpg]\r\nkeywords=egy,ketto\r\n",
        beillesztve: b"[Picasa]\r\nname=Ny\xc3\xa1r\r\nismeretlen_mappakulcs=1\r\n[forras.jpg]\r\nfilters=nincsilyen=1,0.500000,xyz;bw=1;\r\n[cel-1.jpg]\r\nfilters=nincsilyen=1,0.500000,xyz;bw=1;\r\nismeretlen_kulcs=ertek\r\n[cel-2.jpg]\r\nkeywords=egy,ketto\r\nfilters=nincsilyen=1,0.500000,xyz;bw=1;\r\n",
        visszavonva: b"[Picasa]\r\nname=Ny\xc3\xa1r\r\nismeretlen_mappakulcs=1\r\n[forras.jpg]\r\nfilters=nincsilyen=1,0.500000,xyz;bw=1;\r\n[cel-1.jpg]\r\nfilters=finetune2=1,0.100000;\r\nismeretlen_kulcs=ertek\r\n[cel-2.jpg]\r\nkeywords=egy,ketto\r\n",
    },
    PicasaPyEset {
        nev: "vagas-nelkul",
        elotte: b"[forras.jpg]\r\nfilters=finetune2=1,0.000000,0.000000,0.000000,0.000000,0.000000;\r\n[cel-1.jpg]\r\nfilters=crop64=1,1111111122222222;\r\ncrop=rect64(1111111122222222)\r\nstar=yes\r\n[cel-2.jpg]\r\ncrop=rect64(1111111122222222)\r\n",
        beillesztve: b"[forras.jpg]\r\nfilters=finetune2=1,0.000000,0.000000,0.000000,0.000000,0.000000;\r\n[cel-1.jpg]\r\nfilters=finetune2=1,0.000000,0.000000,0.000000,0.000000,0.000000;\r\nstar=yes\r\n[cel-2.jpg]\r\nfilters=finetune2=1,0.000000,0.000000,0.000000,0.000000,0.000000;\r\n",
        visszavonva: b"[forras.jpg]\r\nfilters=finetune2=1,0.000000,0.000000,0.000000,0.000000,0.000000;\r\n[cel-1.jpg]\r\nfilters=crop64=1,1111111122222222;\r\nstar=yes\r\ncrop=rect64(1111111122222222)\r\n[cel-2.jpg]\r\ncrop=rect64(1111111122222222)\r\n",
    },
    PicasaPyEset {
        nev: "hibas-utolso-vagas",
        elotte: b"[forras.jpg]\r\nfilters=crop64=1,40004000c000c000;crop64=1,zzzz;\r\n[cel-1.jpg]\r\nfilters=bw=1;\r\ncrop=rect64(1111111122222222)\r\n",
        beillesztve: b"[forras.jpg]\r\nfilters=crop64=1,40004000c000c000;crop64=1,zzzz;\r\n[cel-1.jpg]\r\nfilters=crop64=1,40004000c000c000;crop64=1,zzzz;\r\n[cel-2.jpg]\r\nfilters=crop64=1,40004000c000c000;crop64=1,zzzz;\r\n",
        visszavonva: b"[forras.jpg]\r\nfilters=crop64=1,40004000c000c000;crop64=1,zzzz;\r\n[cel-1.jpg]\r\nfilters=bw=1;\r\ncrop=rect64(1111111122222222)\r\n",
    },
    PicasaPyEset {
        nev: "parameter-nelkuli-vagas",
        elotte: b"[forras.jpg]\r\nfilters=crop64=1,40004000c000c000;crop64=1;\r\n[cel-1.jpg]\r\ncrop=rect64(1111111122222222)\r\n",
        beillesztve: b"[forras.jpg]\r\nfilters=crop64=1,40004000c000c000;crop64=1;\r\n[cel-1.jpg]\r\ncrop=rect64(40004000c000c000)\r\nfilters=crop64=1,40004000c000c000;crop64=1;\r\n[cel-2.jpg]\r\nfilters=crop64=1,40004000c000c000;crop64=1;\r\ncrop=rect64(40004000c000c000)\r\n",
        visszavonva: b"[forras.jpg]\r\nfilters=crop64=1,40004000c000c000;crop64=1;\r\n[cel-1.jpg]\r\ncrop=rect64(1111111122222222)\r\n",
    },
    PicasaPyEset {
        nev: "regi-colorfix",
        elotte: b"[forras.jpg]\r\nfilters=colorfix=1,ff8040,0.500000;\r\n[cel-1.jpg]\r\nfilters=sepia=1;\r\n",
        beillesztve: b"[forras.jpg]\r\nfilters=colorfix=1,ff8040,0.500000;\r\n[cel-1.jpg]\r\nfilters=colorfix=1,0.500000,ff8040;\r\n[cel-2.jpg]\r\nfilters=colorfix=1,0.500000,ff8040;\r\n",
        visszavonva: b"[forras.jpg]\r\nfilters=colorfix=1,ff8040,0.500000;\r\n[cel-1.jpg]\r\nfilters=sepia=1;\r\n",
    },
    PicasaPyEset {
        nev: "ures-lanc",
        elotte: b"[forras.jpg]\r\nstar=yes\r\n[cel-1.jpg]\r\nfilters=bw=1;\r\ncrop=rect64(1111111122222222)\r\nstar=yes\r\n[cel-2.jpg]\r\nfilters=sepia=1;\r\n",
        beillesztve: b"[forras.jpg]\r\nstar=yes\r\n[cel-1.jpg]\r\nstar=yes\r\n",
        visszavonva: b"[forras.jpg]\r\nstar=yes\r\n[cel-1.jpg]\r\nstar=yes\r\nfilters=bw=1;\r\ncrop=rect64(1111111122222222)\r\n[cel-2.jpg]\r\nfilters=sepia=1;\r\n",
    },
];

/// Kétmappás beillesztés írásvédett mappával: a két ini tartalma utána.
#[cfg(unix)]
struct PicasaPyKetmappas {
    vedett: &'static str,
    ket_a: &'static [u8],
    ket_b: &'static [u8],
}

#[cfg(unix)]
const KETMAPPAS_ELOTTE: [(&str, &[u8]); 3] = [
    ("ket-forras", b"[forras.jpg]\r\nfilters=bw=1;crop64=1,40004000c000c000;\r\n"),
    ("ket-a", b"[cel-1.jpg]\r\nfilters=sepia=1;\r\ncrop=rect64(1111111122222222)\r\n"),
    ("ket-b", b"[cel-2.jpg]\r\nfilters=sepia=1;\r\n"),
];

#[cfg(unix)]
const PICASAPY_KETMAPPAS: &[PicasaPyKetmappas] = &[
    PicasaPyKetmappas {
        vedett: "ket-b",
        ket_a: b"[cel-1.jpg]\r\nfilters=bw=1;crop64=1,40004000c000c000;\r\ncrop=rect64(40004000c000c000)\r\n",
        ket_b: b"[cel-2.jpg]\r\nfilters=sepia=1;\r\n",
    },
    PicasaPyKetmappas {
        vedett: "ket-a",
        ket_a: b"[cel-1.jpg]\r\nfilters=sepia=1;\r\ncrop=rect64(1111111122222222)\r\n",
        ket_b: b"[cel-2.jpg]\r\nfilters=sepia=1;\r\n",
    },
];
