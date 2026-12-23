//! MD5 (RFC 1321), SHA-256 (FIPS 180-4), PBKDF2-HMAC-SHA256 (RFC 8018), hexa és base64 a
//! jelszólenyomatokhoz, külső csomag nélkül. A helyességet a PicasaPy-n mért táblák igazolják.

/// Mindkét kivonatoló blokkmérete bájtban.
const BLOKK: usize = 64;

const MD5_KEZDET: [u32; 4] = [0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476];

/// A négy kör forgatásai, körönként négy.
const MD5_FORGATASOK: [u32; 16] = [7, 12, 17, 22, 5, 9, 14, 20, 4, 11, 16, 23, 6, 10, 15, 21];

const MD5_ALLANDOK: [u32; 64] = [
    0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613, 0xfd469501,
    0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193, 0xa679438e, 0x49b40821,
    0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d, 0x02441453, 0xd8a1e681, 0xe7d3fbc8,
    0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed, 0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a,
    0xfffa3942, 0x8771f681, 0x6d9d6122, 0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70,
    0x289b7ec6, 0xeaa127fa, 0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665,
    0xf4292244, 0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
    0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb, 0xeb86d391,
];

const SHA_KEZDET: [u32; 8] = [
    0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
];

const SHA_ALLANDOK: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Az üzenet a lezáró kitöltéssel: 0x80, nullák, végül a bithossz nyolc bájtja.
fn kitoltve(adat: &[u8], bithossz: [u8; 8]) -> Vec<u8> {
    let teljes = (adat.len() + 9).next_multiple_of(BLOKK);
    let mut ki = adat.to_vec();
    ki.push(0x80);
    ki.resize(teljes - bithossz.len(), 0);
    ki.extend_from_slice(&bithossz);
    ki
}

/// A bithossz a már feldolgozott és a hátralévő bájtokból.
fn bitek(bajtok: usize) -> u64 {
    (bajtok as u64).wrapping_mul(8)
}

fn md5_tomorit(allapot: [u32; 4], blokk: &[u8; BLOKK]) -> [u32; 4] {
    let mut m = [0u32; 16];
    for (cel, szo) in m.iter_mut().zip(blokk.as_chunks::<4>().0) {
        *cel = u32::from_le_bytes(*szo);
    }
    let [mut a, mut b, mut c, mut d] = allapot;
    for (i, &allando) in MD5_ALLANDOK.iter().enumerate() {
        let (f, g) = match i / 16 {
            0 => ((b & c) | (!b & d), i),
            1 => ((d & b) | (!d & c), 5 * i + 1),
            2 => (b ^ c ^ d, 3 * i + 5),
            _ => (c ^ (b | !d), 7 * i),
        };
        let forgatas = MD5_FORGATASOK[i / 16 * 4 + i % 4];
        let osszeg = f
            .wrapping_add(a)
            .wrapping_add(allando)
            .wrapping_add(m[g % 16]);
        (a, d, c) = (d, c, b);
        b = b.wrapping_add(osszeg.rotate_left(forgatas));
    }
    let mut ki = allapot;
    for (cel, ertek) in ki.iter_mut().zip([a, b, c, d]) {
        *cel = cel.wrapping_add(ertek);
    }
    ki
}

pub(super) fn md5(adat: &[u8]) -> [u8; 16] {
    let allapot = kitoltve(adat, bitek(adat.len()).to_le_bytes())
        .as_chunks::<BLOKK>()
        .0
        .iter()
        .fold(MD5_KEZDET, md5_tomorit);
    let mut ki = [0u8; 16];
    for (cel, szo) in ki.as_chunks_mut::<4>().0.iter_mut().zip(allapot) {
        *cel = szo.to_le_bytes();
    }
    ki
}

/// A SHA-256 tömörítője tizenhat szón. A számlálós ciklusok szándékosak: a PBKDF2 ezt több
/// százezerszer hívja, és a bejárók a hibakereső fordításban sokszorosára lassítanák.
fn sha_tomorit(allapot: [u32; 8], uzenet: [u32; 16]) -> [u32; 8] {
    let mut w = [0u32; 64];
    w[..uzenet.len()].copy_from_slice(&uzenet);
    let mut i = uzenet.len();
    while i < w.len() {
        let (x, y) = (w[i - 15], w[i - 2]);
        let s0 = x.rotate_right(7) ^ x.rotate_right(18) ^ (x >> 3);
        let s1 = y.rotate_right(17) ^ y.rotate_right(19) ^ (y >> 10);
        w[i] = w[i - 16]
            .wrapping_add(s0)
            .wrapping_add(w[i - 7])
            .wrapping_add(s1);
        i += 1;
    }
    let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = allapot;
    let mut i = 0;
    while i < w.len() {
        let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
        let valaszt = (e & f) ^ (!e & g);
        let t1 = h
            .wrapping_add(s1)
            .wrapping_add(valaszt)
            .wrapping_add(SHA_ALLANDOK[i])
            .wrapping_add(w[i]);
        let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
        let tobbseg = (a & b) ^ (a & c) ^ (b & c);
        (h, g, f, e) = (g, f, e, d.wrapping_add(t1));
        (d, c, b, a) = (c, b, a, t1.wrapping_add(s0).wrapping_add(tobbseg));
        i += 1;
    }
    let [a0, b0, c0, d0, e0, f0, g0, h0] = allapot;
    [
        a0.wrapping_add(a),
        b0.wrapping_add(b),
        c0.wrapping_add(c),
        d0.wrapping_add(d),
        e0.wrapping_add(e),
        f0.wrapping_add(f),
        g0.wrapping_add(g),
        h0.wrapping_add(h),
    ]
}

/// A blokk bájtjai nagy végű szavakként.
fn sha_szavak(blokk: &[u8; BLOKK]) -> [u32; 16] {
    let mut ki = [0u32; 16];
    for (cel, szo) in ki.iter_mut().zip(blokk.as_chunks::<4>().0) {
        *cel = u32::from_be_bytes(*szo);
    }
    ki
}

fn sha_bajtok(allapot: [u32; 8]) -> [u8; 32] {
    let mut ki = [0u8; 32];
    for (cel, szo) in ki.as_chunks_mut::<4>().0.iter_mut().zip(allapot) {
        *cel = szo.to_be_bytes();
    }
    ki
}

/// SHA-256 kivonat egyetlen bájtszeletből.
pub(super) fn sha256(adat: &[u8]) -> [u8; 32] {
    sha_bajtok(sha_befejez(SHA_KEZDET, adat, 0))
}

/// SHA-256 egy olyan állapotból folytatva, amely már `elotte` bájtot (64 többszörösét) kapott.
fn sha_befejez(allapot: [u32; 8], adat: &[u8], elotte: usize) -> [u32; 8] {
    kitoltve(adat, bitek(elotte + adat.len()).to_be_bytes())
        .as_chunks::<BLOKK>()
        .0
        .iter()
        .fold(allapot, |allapot, blokk| {
            sha_tomorit(allapot, sha_szavak(blokk))
        })
}

/// A HMAC kulcsblokkja a megadott párnával; a blokknál hosszabb kulcs kivonata áll benne.
fn kulcsblokk(kulcs: &[u8], parna: u8) -> [u32; 16] {
    let mut blokk = [0u8; BLOKK];
    if kulcs.len() > BLOKK {
        blokk[..32].copy_from_slice(&sha_bajtok(sha_befejez(SHA_KEZDET, kulcs, 0)));
    } else {
        blokk[..kulcs.len()].copy_from_slice(kulcs);
    }
    sha_szavak(&blokk.map(|bajt| bajt ^ parna))
}

/// A kulcsblokk után álló 32 bájtos üzenet egyetlen, kitöltött blokkja: az üzenet, a 0x80 jel
/// és a 96 bájt (768 bit) hossza.
fn rovid_blokk([a, b, c, d, e, f, g, h]: [u32; 8]) -> [u32; 16] {
    [a, b, c, d, e, f, g, h, 0x80000000, 0, 0, 0, 0, 0, 0, 768]
}

/// PBKDF2-HMAC-SHA256 egyetlen, 32 bájtos kimeneti blokkal.
pub(super) fn pbkdf2_sha256(jelszo: &[u8], so: &[u8], korok: u32) -> [u8; 32] {
    let belso = sha_tomorit(SHA_KEZDET, kulcsblokk(jelszo, 0x36));
    let kulso = sha_tomorit(SHA_KEZDET, kulcsblokk(jelszo, 0x5c));
    let uzenet = [so, &1u32.to_be_bytes()].concat();
    let mut u = sha_tomorit(kulso, rovid_blokk(sha_befejez(belso, &uzenet, BLOKK)));
    let mut osszeg = u;
    let mut kor = 1;
    while kor < korok {
        u = sha_tomorit(kulso, rovid_blokk(sha_tomorit(belso, rovid_blokk(u))));
        let mut i = 0;
        while i < osszeg.len() {
            osszeg[i] ^= u[i];
            i += 1;
        }
        kor += 1;
    }
    sha_bajtok(osszeg)
}

pub(super) fn hexa(adat: &[u8]) -> String {
    adat.iter().map(|bajt| format!("{bajt:02x}")).collect()
}

/// Darabokban érkező adat SHA-256 kivonata. Itt csak bájtok vannak: a fájlt a hívó olvassa.
#[derive(Debug, Clone)]
pub(crate) struct Sha256Folyam {
    allapot: [u32; 8],
    /// A már tömörített teljes blokkok hossza bájtban.
    elotte: usize,
    /// A még be nem telt blokk eleje.
    maradek: Vec<u8>,
}

impl Sha256Folyam {
    pub(crate) fn uj() -> Self {
        Self {
            allapot: SHA_KEZDET,
            elotte: 0,
            maradek: Vec::with_capacity(BLOKK),
        }
    }

    /// Az eddigi adat az `adat` bájtjaival folytatva.
    #[must_use]
    pub(crate) fn bovitve(self, adat: &[u8]) -> Self {
        let Self {
            mut allapot,
            mut elotte,
            mut maradek,
        } = self;
        let mut szelet = adat;
        if !maradek.is_empty() {
            let atvesz = (BLOKK - maradek.len()).min(szelet.len());
            maradek.extend_from_slice(&szelet[..atvesz]);
            szelet = &szelet[atvesz..];
            if let Ok(blokk) = <&[u8; BLOKK]>::try_from(maradek.as_slice()) {
                allapot = sha_tomorit(allapot, sha_szavak(blokk));
                elotte += BLOKK;
                maradek.clear();
            }
        }
        let (blokkok, vege) = szelet.as_chunks::<BLOKK>();
        for blokk in blokkok {
            allapot = sha_tomorit(allapot, sha_szavak(blokk));
            elotte += BLOKK;
        }
        maradek.extend_from_slice(vege);
        Self {
            allapot,
            elotte,
            maradek,
        }
    }

    /// A kivonat kisbetűs hexa alakban.
    pub(crate) fn hexa(self) -> String {
        hexa(&sha_bajtok(sha_befejez(
            self.allapot,
            &self.maradek,
            self.elotte,
        )))
    }
}

pub(super) fn base64(adat: &[u8]) -> String {
    let mut ki = String::with_capacity(adat.len().div_ceil(3) * 4);
    for harmas in adat.chunks(3) {
        let mut szo = [0u8; 4];
        szo[1..=harmas.len()].copy_from_slice(harmas);
        let ertek = u32::from_be_bytes(szo);
        for (hely, eltolas) in [18, 12, 6, 0].into_iter().enumerate() {
            if hely <= harmas.len() {
                ki.push(char::from(B64[(ertek >> eltolas) as usize % B64.len()]));
            } else {
                ki.push('=');
            }
        }
    }
    ki
}

/// Szigorú base64 a Python `b64decode(validate=True)` szerint: négyes csoportok, legfeljebb két
/// `=` a végén, csak az ábécé jelei; a fel nem használt záró bitek nem számítanak.
pub(super) fn base64_vissza(szoveg: &str) -> Option<Vec<u8>> {
    let bajtok = szoveg.as_bytes();
    let kitoltes = bajtok.iter().rev().take_while(|b| **b == b'=').count();
    if !bajtok.len().is_multiple_of(4) || kitoltes > 2 {
        return None;
    }
    let jelek = &bajtok[..bajtok.len() - kitoltes];
    let mut ki = Vec::with_capacity(jelek.len() * 3 / 4);
    let mut gyujto = 0u32;
    let mut darab = 0u32;
    for jel in jelek {
        let ertek = u32::try_from(B64.iter().position(|b| b == jel)?).ok()?;
        gyujto = (gyujto << 6) | ertek;
        darab += 6;
        if darab >= 8 {
            darab -= 8;
            ki.push(u8::try_from(gyujto >> darab).ok()?);
            gyujto &= (1 << darab) - 1;
        }
    }
    Some(ki)
}
