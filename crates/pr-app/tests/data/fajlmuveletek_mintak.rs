// GENERÁLT FÁJL: a `tests/fajlmuveletek_meres.py` írja a PicasaPy futtatott
// értékeiből, kézzel ne szerkeszd.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeroTeendo {
    Masol,
    Athelyez,
    Kihagy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeroEredetiMappa {
    Originals,
    PicasaOriginals,
}

pub struct KotegMinta {
    pub nev: &'static str,
    pub muvelet: &'static str,
    pub hazirend: &'static str,
    pub forrasok: &'static [&'static str],
    pub cel_meglevo: &'static [&'static str],
    pub forras_extra: &'static [&'static str],
    pub cel_eredetik: &'static [&'static str],
    pub forras_kiserok: &'static [&'static [(MeroEredetiMappa, bool, Option<&'static str>)]],
    pub utkozok: &'static [&'static str],
    pub lepesek: &'static [(MeroTeendo, Option<&'static str>)],
    pub kesz_db: usize,
    pub kihagyott_db: usize,
    pub hibas_db: usize,
}

pub struct PasteMegerositesMinta {
    pub nev: &'static str,
    pub elindult: bool,
    pub kert_megerositest: bool,
    pub szurt_nevek: &'static [&'static str],
    pub kert_muvelet: &'static str,
}

pub struct UtkulcsMinta {
    pub nev: &'static str,
    pub bal: &'static str,
    pub jobb: &'static str,
    pub windows: bool,
    pub azonos: bool,
}

pub struct OsszegzesMinta {
    pub nev: &'static str,
    pub muvelet: &'static str,
    pub kesz_db: usize,
    pub kihagyott_db: usize,
    pub hibas_db: usize,
    pub hibaok: &'static str,
    pub megjelent: bool,
    pub angol_uzenet: &'static str,
    pub magyar_uzenet: &'static str,
}

#[rustfmt::skip]
pub const KOTEG_MINTAK: &[KotegMinta] = &[
    KotegMinta { nev: "masolas_utkozes_nelkul", muvelet: "copy", hazirend: "rename", forrasok: &["src/a.jpg", "src/b.png"], cel_meglevo: &["mas.jpg"], forras_extra: &[], cel_eredetik: &[], forras_kiserok: &[&[], &[]], utkozok: &[], lepesek: &[(MeroTeendo::Masol, Some("a.jpg")), (MeroTeendo::Masol, Some("b.png"))], kesz_db: 2, kihagyott_db: 0, hibas_db: 0 },
    KotegMinta { nev: "athelyezes_utkozes_nelkul", muvelet: "move", hazirend: "rename", forrasok: &["src/a.jpg", "src/b.png"], cel_meglevo: &["mas.jpg"], forras_extra: &[], cel_eredetik: &[], forras_kiserok: &[&[], &[]], utkozok: &[], lepesek: &[(MeroTeendo::Athelyez, Some("a.jpg")), (MeroTeendo::Athelyez, Some("b.png"))], kesz_db: 2, kihagyott_db: 0, hibas_db: 0 },
    KotegMinta { nev: "masolas_egy_utkozes_atnevez", muvelet: "copy", hazirend: "rename", forrasok: &["src/a.jpg", "src/b.jpg"], cel_meglevo: &["a.jpg"], forras_extra: &[], cel_eredetik: &[], forras_kiserok: &[&[], &[]], utkozok: &["a.jpg"], lepesek: &[(MeroTeendo::Masol, Some("a-1.jpg")), (MeroTeendo::Masol, Some("b.jpg"))], kesz_db: 2, kihagyott_db: 0, hibas_db: 0 },
    KotegMinta { nev: "athelyezes_egy_utkozes_atnevez", muvelet: "move", hazirend: "rename", forrasok: &["src/a.jpg", "src/b.jpg"], cel_meglevo: &["a.jpg"], forras_extra: &[], cel_eredetik: &[], forras_kiserok: &[&[], &[]], utkozok: &["a.jpg"], lepesek: &[(MeroTeendo::Athelyez, Some("a-1.jpg")), (MeroTeendo::Athelyez, Some("b.jpg"))], kesz_db: 2, kihagyott_db: 0, hibas_db: 0 },
    KotegMinta { nev: "masolas_tobb_utkozes_sorozat", muvelet: "copy", hazirend: "rename", forrasok: &["src1/a.jpg", "src2/a.jpg", "src3/a.jpg"], cel_meglevo: &["a.jpg", "a-1.jpg", "a-2.jpg"], forras_extra: &[], cel_eredetik: &[], forras_kiserok: &[&[], &[], &[]], utkozok: &["a.jpg", "a.jpg", "a.jpg"], lepesek: &[(MeroTeendo::Masol, Some("a-3.jpg")), (MeroTeendo::Masol, Some("a-4.jpg")), (MeroTeendo::Masol, Some("a-5.jpg"))], kesz_db: 3, kihagyott_db: 0, hibas_db: 0 },
    KotegMinta { nev: "athelyezes_tobb_utkozes_sorozat", muvelet: "move", hazirend: "rename", forrasok: &["src1/a.jpg", "src2/a.jpg"], cel_meglevo: &["a.jpg", "a-1.jpg"], forras_extra: &[], cel_eredetik: &[], forras_kiserok: &[&[], &[]], utkozok: &["a.jpg", "a.jpg"], lepesek: &[(MeroTeendo::Athelyez, Some("a-2.jpg")), (MeroTeendo::Athelyez, Some("a-3.jpg"))], kesz_db: 2, kihagyott_db: 0, hibas_db: 0 },
    KotegMinta { nev: "masolas_lyuk_az_atnevezesi_sorban", muvelet: "copy", hazirend: "rename", forrasok: &["src/a.jpg"], cel_meglevo: &["a.jpg", "a-2.jpg"], forras_extra: &[], cel_eredetik: &[], forras_kiserok: &[&[]], utkozok: &["a.jpg"], lepesek: &[(MeroTeendo::Masol, Some("a-1.jpg"))], kesz_db: 1, kihagyott_db: 0, hibas_db: 0 },
    KotegMinta { nev: "masolas_kotegen_beluli_utkozes_ures_cel", muvelet: "copy", hazirend: "rename", forrasok: &["src1/a.jpg", "src2/a.jpg"], cel_meglevo: &[], forras_extra: &[], cel_eredetik: &[], forras_kiserok: &[&[], &[]], utkozok: &[], lepesek: &[(MeroTeendo::Masol, Some("a.jpg")), (MeroTeendo::Masol, Some("a-1.jpg"))], kesz_db: 2, kihagyott_db: 0, hibas_db: 0 },
    KotegMinta { nev: "masolas_kotegen_beluli_utkozes_kihagy", muvelet: "copy", hazirend: "skip", forrasok: &["src1/a.jpg", "src2/a.jpg"], cel_meglevo: &[], forras_extra: &[], cel_eredetik: &[], forras_kiserok: &[&[], &[]], utkozok: &[], lepesek: &[(MeroTeendo::Masol, Some("a.jpg")), (MeroTeendo::Kihagy, None)], kesz_db: 1, kihagyott_db: 1, hibas_db: 0 },
    KotegMinta { nev: "athelyezes_forrasban_foglalt_potnev", muvelet: "move", hazirend: "rename", forrasok: &["src/a.jpg"], cel_meglevo: &["a.jpg"], forras_extra: &["src/a-1.jpg"], cel_eredetik: &[], forras_kiserok: &[&[]], utkozok: &["a.jpg"], lepesek: &[(MeroTeendo::Athelyez, Some("a-2.jpg"))], kesz_db: 1, kihagyott_db: 0, hibas_db: 0 },
    KotegMinta { nev: "athelyezes_kotegben_masik_forras_foglal", muvelet: "move", hazirend: "rename", forrasok: &["src/a.jpg", "src/a-1.jpg"], cel_meglevo: &["a.jpg"], forras_extra: &[], cel_eredetik: &[], forras_kiserok: &[&[], &[]], utkozok: &["a.jpg"], lepesek: &[(MeroTeendo::Athelyez, Some("a-2.jpg")), (MeroTeendo::Athelyez, Some("a-1.jpg"))], kesz_db: 2, kihagyott_db: 0, hibas_db: 0 },
    KotegMinta { nev: "athelyezes_forras_arva_eredeti_foglal_potnevet", muvelet: "move", hazirend: "rename", forrasok: &["src/a.jpg"], cel_meglevo: &["a.jpg"], forras_extra: &["src/.picasaoriginals/a.jpg", "src/.picasaoriginals/a-1.jpg"], cel_eredetik: &[], forras_kiserok: &[&[(MeroEredetiMappa::PicasaOriginals, false, None)]], utkozok: &["a.jpg"], lepesek: &[(MeroTeendo::Athelyez, Some("a-2.jpg"))], kesz_db: 1, kihagyott_db: 0, hibas_db: 0 },
    KotegMinta { nev: "masolas_forrasban_foglalt_potnev", muvelet: "copy", hazirend: "rename", forrasok: &["src/a.jpg"], cel_meglevo: &["a.jpg"], forras_extra: &["src/a-1.jpg"], cel_eredetik: &[], forras_kiserok: &[&[]], utkozok: &["a.jpg"], lepesek: &[(MeroTeendo::Masol, Some("a-1.jpg"))], kesz_db: 1, kihagyott_db: 0, hibas_db: 0 },
    KotegMinta { nev: "masolas_kiterjesztes_nelkul", muvelet: "copy", hazirend: "rename", forrasok: &["src1/kep", "src2/kep"], cel_meglevo: &["kep", "kep-1"], forras_extra: &[], cel_eredetik: &[], forras_kiserok: &[&[], &[]], utkozok: &["kep", "kep"], lepesek: &[(MeroTeendo::Masol, Some("kep-2")), (MeroTeendo::Masol, Some("kep-3"))], kesz_db: 2, kihagyott_db: 0, hibas_db: 0 },
    KotegMinta { nev: "athelyezes_kiterjesztes_nelkul_kihagy", muvelet: "move", hazirend: "skip", forrasok: &["src/kep", "src/uj"], cel_meglevo: &["kep"], forras_extra: &[], cel_eredetik: &[], forras_kiserok: &[&[], &[]], utkozok: &["kep"], lepesek: &[(MeroTeendo::Kihagy, None), (MeroTeendo::Athelyez, Some("uj"))], kesz_db: 1, kihagyott_db: 1, hibas_db: 0 },
    KotegMinta { nev: "masolas_tobb_pontos_rejtett_es_zaropont", muvelet: "copy", hazirend: "rename", forrasok: &["src/foto.edit.jpg", "src/.hidden", "src/nev.", "src/a..jpg"], cel_meglevo: &["foto.edit.jpg", ".hidden", "nev.", "a..jpg"], forras_extra: &[], cel_eredetik: &[], forras_kiserok: &[&[], &[], &[], &[]], utkozok: &["foto.edit.jpg", ".hidden", "nev.", "a..jpg"], lepesek: &[(MeroTeendo::Masol, Some("foto.edit-1.jpg")), (MeroTeendo::Masol, Some(".hidden-1")), (MeroTeendo::Masol, Some("nev.-1")), (MeroTeendo::Masol, Some("a.-1.jpg"))], kesz_db: 4, kihagyott_db: 0, hibas_db: 0 },
    KotegMinta { nev: "masolas_kis_nagybetu_eltero", muvelet: "copy", hazirend: "rename", forrasok: &["src/KEP.JPG"], cel_meglevo: &["kep.jpg"], forras_extra: &[], cel_eredetik: &[], forras_kiserok: &[&[]], utkozok: &[], lepesek: &[(MeroTeendo::Masol, Some("KEP.JPG"))], kesz_db: 1, kihagyott_db: 0, hibas_db: 0 },
    KotegMinta { nev: "masolas_kis_nagybetu_azonos", muvelet: "copy", hazirend: "rename", forrasok: &["src/KEP.JPG"], cel_meglevo: &["KEP.JPG"], forras_extra: &[], cel_eredetik: &[], forras_kiserok: &[&[]], utkozok: &["KEP.JPG"], lepesek: &[(MeroTeendo::Masol, Some("KEP-1.JPG"))], kesz_db: 1, kihagyott_db: 0, hibas_db: 0 },
    KotegMinta { nev: "masolas_kihagy_vegyes", muvelet: "copy", hazirend: "skip", forrasok: &["src1/a.jpg", "src1/a-1.jpg", "src1/uj.jpg"], cel_meglevo: &["a.jpg"], forras_extra: &[], cel_eredetik: &[], forras_kiserok: &[&[], &[], &[]], utkozok: &["a.jpg"], lepesek: &[(MeroTeendo::Kihagy, None), (MeroTeendo::Masol, Some("a-1.jpg")), (MeroTeendo::Masol, Some("uj.jpg"))], kesz_db: 2, kihagyott_db: 1, hibas_db: 0 },
    KotegMinta { nev: "masolas_lancolt_utkozes_atnevez", muvelet: "copy", hazirend: "rename", forrasok: &["src1/a.jpg", "src2/a-1.jpg", "src3/a.jpg"], cel_meglevo: &["a.jpg"], forras_extra: &[], cel_eredetik: &[], forras_kiserok: &[&[], &[], &[]], utkozok: &["a.jpg", "a.jpg"], lepesek: &[(MeroTeendo::Masol, Some("a-1.jpg")), (MeroTeendo::Masol, Some("a-1-1.jpg")), (MeroTeendo::Masol, Some("a-2.jpg"))], kesz_db: 3, kihagyott_db: 0, hibas_db: 0 },
    KotegMinta { nev: "masolas_celban_arva_eredeti", muvelet: "copy", hazirend: "rename", forrasok: &["src/a.jpg"], cel_meglevo: &[], forras_extra: &[], cel_eredetik: &[".picasaoriginals/a.jpg"], forras_kiserok: &[&[]], utkozok: &["a.jpg"], lepesek: &[(MeroTeendo::Masol, Some("a-1.jpg"))], kesz_db: 1, kihagyott_db: 0, hibas_db: 0 },
    KotegMinta { nev: "masolas_cel_gazdas_pillanatkep_kisero_nelkul", muvelet: "copy", hazirend: "rename", forrasok: &["src/a.jpg"], cel_meglevo: &["a.2.jpg"], forras_extra: &[], cel_eredetik: &["Originals/a.2.jpg"], forras_kiserok: &[&[]], utkozok: &[], lepesek: &[(MeroTeendo::Masol, Some("a.jpg"))], kesz_db: 1, kihagyott_db: 0, hibas_db: 0 },
    KotegMinta { nev: "masolas_cel_gazdas_pillanatkep_kiserovel", muvelet: "copy", hazirend: "rename", forrasok: &["src/a.jpg"], cel_meglevo: &["a.2.jpg"], forras_extra: &["src/.picasaoriginals/a.jpg"], cel_eredetik: &["Originals/a.2.jpg"], forras_kiserok: &[&[(MeroEredetiMappa::PicasaOriginals, false, None)]], utkozok: &["a.jpg"], lepesek: &[(MeroTeendo::Masol, Some("a-1.jpg"))], kesz_db: 1, kihagyott_db: 0, hibas_db: 0 },
    KotegMinta { nev: "masolas_cel_gazdas_pillanatkep_originals_kiserovel", muvelet: "copy", hazirend: "rename", forrasok: &["src/a.jpg"], cel_meglevo: &["a.2.jpg"], forras_extra: &["src/Originals/a.jpg"], cel_eredetik: &["Originals/a.2.jpg"], forras_kiserok: &[&[(MeroEredetiMappa::Originals, false, None)]], utkozok: &["a.jpg"], lepesek: &[(MeroTeendo::Masol, Some("a-1.jpg"))], kesz_db: 1, kihagyott_db: 0, hibas_db: 0 },
    KotegMinta { nev: "masolas_cel_gazdas_pillanatkep_sajat_pillanatkepevel", muvelet: "copy", hazirend: "rename", forrasok: &["src/a.jpg"], cel_meglevo: &["a.2.jpg"], forras_extra: &["src/.picasaoriginals/.picasapy-snapshots/a.1.jpg"], cel_eredetik: &["Originals/a.2.jpg"], forras_kiserok: &[&[(MeroEredetiMappa::PicasaOriginals, true, Some("1"))]], utkozok: &["a.jpg"], lepesek: &[(MeroTeendo::Masol, Some("a-1.jpg"))], kesz_db: 1, kihagyott_db: 0, hibas_db: 0 },
    KotegMinta { nev: "masolas_cel_arva_pillanatkep_kisero_nelkul", muvelet: "copy", hazirend: "rename", forrasok: &["src/a.jpg"], cel_meglevo: &[], forras_extra: &[], cel_eredetik: &[".picasaoriginals/a.2.jpg"], forras_kiserok: &[&[]], utkozok: &["a.jpg"], lepesek: &[(MeroTeendo::Masol, Some("a-1.jpg"))], kesz_db: 1, kihagyott_db: 0, hibas_db: 0 },
    KotegMinta { nev: "masolas_cel_uj_pillanatkep_gazdassal_kisero_nelkul", muvelet: "copy", hazirend: "rename", forrasok: &["src/a.jpg"], cel_meglevo: &["a.1.jpg"], forras_extra: &[], cel_eredetik: &[".picasaoriginals/.picasapy-snapshots/a.1.jpg"], forras_kiserok: &[&[]], utkozok: &["a.jpg"], lepesek: &[(MeroTeendo::Masol, Some("a-1.jpg"))], kesz_db: 1, kihagyott_db: 0, hibas_db: 0 },
    KotegMinta { nev: "masolas_kiserok_hatnak_kovetkezo_kepre", muvelet: "copy", hazirend: "rename", forrasok: &["src1/a.jpg", "src2/a.1.jpg"], cel_meglevo: &[], forras_extra: &["src1/.picasaoriginals/a.1.jpg"], cel_eredetik: &[], forras_kiserok: &[&[(MeroEredetiMappa::PicasaOriginals, false, Some("1"))], &[]], utkozok: &[], lepesek: &[(MeroTeendo::Masol, Some("a.jpg")), (MeroTeendo::Masol, Some("a.1-1.jpg"))], kesz_db: 2, kihagyott_db: 0, hibas_db: 0 },
    KotegMinta { nev: "athelyezes_kiserok_hatnak_kovetkezo_kepre", muvelet: "move", hazirend: "rename", forrasok: &["src1/a.jpg", "src2/a.1.jpg"], cel_meglevo: &[], forras_extra: &["src1/.picasaoriginals/a.1.jpg"], cel_eredetik: &[], forras_kiserok: &[&[(MeroEredetiMappa::PicasaOriginals, false, Some("1"))], &[]], utkozok: &[], lepesek: &[(MeroTeendo::Athelyez, Some("a.jpg")), (MeroTeendo::Athelyez, Some("a.1-1.jpg"))], kesz_db: 2, kihagyott_db: 0, hibas_db: 0 },
    KotegMinta { nev: "athelyezes_forras_gazdas_pillanatkep_kisero_nelkul", muvelet: "move", hazirend: "rename", forrasok: &["src/a.jpg"], cel_meglevo: &["a.jpg"], forras_extra: &["src/a-1.1.jpg", "src/.picasaoriginals/a-1.1.jpg"], cel_eredetik: &[], forras_kiserok: &[&[]], utkozok: &["a.jpg"], lepesek: &[(MeroTeendo::Athelyez, Some("a-1.jpg"))], kesz_db: 1, kihagyott_db: 0, hibas_db: 0 },
    KotegMinta { nev: "athelyezes_forras_gazdas_pillanatkep_kiserovel", muvelet: "move", hazirend: "rename", forrasok: &["src/a.jpg"], cel_meglevo: &["a.jpg"], forras_extra: &["src/.picasaoriginals/a.jpg", "src/a-1.1.jpg", "src/.picasaoriginals/a-1.1.jpg"], cel_eredetik: &[], forras_kiserok: &[&[(MeroEredetiMappa::PicasaOriginals, false, None)]], utkozok: &["a.jpg"], lepesek: &[(MeroTeendo::Athelyez, Some("a-2.jpg"))], kesz_db: 1, kihagyott_db: 0, hibas_db: 0 },
    KotegMinta { nev: "masolas_cel_pillanatkep_arab_indiai_sorszam", muvelet: "copy", hazirend: "rename", forrasok: &["src/a.jpg"], cel_meglevo: &[], forras_extra: &[], cel_eredetik: &[".picasaoriginals/a.٢.jpg"], forras_kiserok: &[&[]], utkozok: &["a.jpg"], lepesek: &[(MeroTeendo::Masol, Some("a-1.jpg"))], kesz_db: 1, kihagyott_db: 0, hibas_db: 0 },
    KotegMinta { nev: "masolas_cel_pillanatkep_teljes_szelessegu_es_devanagari_sorszam", muvelet: "copy", hazirend: "rename", forrasok: &["src/a.jpg", "src/b.jpg"], cel_meglevo: &[], forras_extra: &[], cel_eredetik: &["Originals/a.１.jpg", "Originals/.picasapy-snapshots/b.१.jpg"], forras_kiserok: &[&[], &[]], utkozok: &["a.jpg", "b.jpg"], lepesek: &[(MeroTeendo::Masol, Some("a-1.jpg")), (MeroTeendo::Masol, Some("b-1.jpg"))], kesz_db: 2, kihagyott_db: 0, hibas_db: 0 },
    KotegMinta { nev: "masolas_cel_felso_index_es_romai_szam_nem_sorszam", muvelet: "copy", hazirend: "rename", forrasok: &["src/a.jpg", "src/b.jpg"], cel_meglevo: &[], forras_extra: &[], cel_eredetik: &[".picasaoriginals/a.².jpg", ".picasaoriginals/b.Ⅳ.jpg"], forras_kiserok: &[&[], &[]], utkozok: &[], lepesek: &[(MeroTeendo::Masol, Some("a.jpg")), (MeroTeendo::Masol, Some("b.jpg"))], kesz_db: 2, kihagyott_db: 0, hibas_db: 0 },
    KotegMinta { nev: "masolas_arab_indiai_sorszamu_kisero_hat_a_kovetkezo_kepre", muvelet: "copy", hazirend: "rename", forrasok: &["src1/a.jpg", "src2/a.٢.jpg"], cel_meglevo: &[], forras_extra: &["src1/.picasaoriginals/a.٢.jpg"], cel_eredetik: &[], forras_kiserok: &[&[(MeroEredetiMappa::PicasaOriginals, false, Some("٢"))], &[]], utkozok: &[], lepesek: &[(MeroTeendo::Masol, Some("a.jpg")), (MeroTeendo::Masol, Some("a.٢-1.jpg"))], kesz_db: 2, kihagyott_db: 0, hibas_db: 0 },
];

#[rustfmt::skip]
pub const PASTE_MINTAK: &[PasteMegerositesMinta] = &[
    PasteMegerositesMinta { nev: "paste_copy_eltero_mappa", elindult: true, kert_megerositest: true, szurt_nevek: &["a.jpg"], kert_muvelet: "copy" },
    PasteMegerositesMinta { nev: "paste_cut_eltero_mappa", elindult: true, kert_megerositest: true, szurt_nevek: &["a.jpg"], kert_muvelet: "cut" },
    PasteMegerositesMinta { nev: "paste_azonos_mappa", elindult: false, kert_megerositest: false, szurt_nevek: &[], kert_muvelet: "" },
    PasteMegerositesMinta { nev: "paste_azonos_mappa_pont_perjel", elindult: false, kert_megerositest: false, szurt_nevek: &[], kert_muvelet: "" },
    PasteMegerositesMinta { nev: "paste_azonos_mappa_szulolepes", elindult: false, kert_megerositest: false, szurt_nevek: &[], kert_muvelet: "" },
    PasteMegerositesMinta { nev: "paste_eltero_kis_nagybetu_posix", elindult: true, kert_megerositest: true, szurt_nevek: &["c.jpg"], kert_muvelet: "copy" },
    PasteMegerositesMinta { nev: "paste_azonos_index_id", elindult: false, kert_megerositest: false, szurt_nevek: &[], kert_muvelet: "" },
    PasteMegerositesMinta { nev: "paste_vegyes_mappa", elindult: true, kert_megerositest: true, szurt_nevek: &["a.jpg"], kert_muvelet: "copy" },
    PasteMegerositesMinta { nev: "paste_nem_kozonseges_cel", elindult: true, kert_megerositest: false, szurt_nevek: &["a.jpg"], kert_muvelet: "" },
    PasteMegerositesMinta { nev: "paste_azonos_mappa_url_celkent", elindult: false, kert_megerositest: false, szurt_nevek: &[], kert_muvelet: "" },
];

#[rustfmt::skip]
pub const UTKULCS_MINTAK: &[UtkulcsMinta] = &[
    UtkulcsMinta { nev: "posix_pont_es_zaroperjel", bal: "/vagolap/m1/./", jobb: "/vagolap/m1", windows: false, azonos: true },
    UtkulcsMinta { nev: "posix_szulolepes", bal: "/vagolap/m2/../m1/", jobb: "/vagolap/m1", windows: false, azonos: true },
    UtkulcsMinta { nev: "posix_kis_nagybetu_eltero", bal: "/vagolap/M1", jobb: "/vagolap/m1", windows: false, azonos: false },
    UtkulcsMinta { nev: "posix_ket_kezdo_perjel", bal: "//szerver/megosztas/m1/", jobb: "//szerver/megosztas/m1", windows: false, azonos: true },
    UtkulcsMinta { nev: "posix_harom_kezdo_perjel", bal: "///vagolap/m1/", jobb: "/vagolap/m1", windows: false, azonos: true },
    UtkulcsMinta { nev: "win_kis_nagybetu_es_perjel", bal: "C:\\Fotos\\A\\..\\Nyár/", jobb: "c:/fotos/nyár", windows: true, azonos: true },
    UtkulcsMinta { nev: "win_unc_kis_nagybetu_es_perjel", bal: "\\\\Szerver\\Megosztas\\Mappa/.", jobb: "//szerver/megosztas/mappa/", windows: true, azonos: true },
    UtkulcsMinta { nev: "win_unc_eltero_mappa", bal: "\\\\Szerver\\Megosztas\\Masik", jobb: "\\\\szerver\\megosztas\\mappa", windows: true, azonos: false },
];

pub const PASTE_COPY_CIM_ANGOL: &str = "Confirm Copy";
pub const PASTE_COPY_CIM_MAGYAR: &str = "Másolás jóváhagyása";
pub const PASTE_COPY_UZENET_ANGOL: &str =
    "Are you sure you want to copy the file(s) to\n/cel/mappa ?";
pub const PASTE_COPY_UZENET_MAGYAR: &str =
    "Biztosan ide szeretné másolni a fájl(oka)t:\n/cel/mappa?";
pub const PASTE_COPY_GOMB_ANGOL: &str = "Copy Files";
pub const PASTE_COPY_GOMB_MAGYAR: &str = "Fájlok másolása";
pub const PASTE_MOVE_CIM_ANGOL: &str = "Confirm Move";
pub const PASTE_MOVE_CIM_MAGYAR: &str = "Áthelyezés jóváhagyása";
pub const PASTE_MOVE_UZENET_ANGOL: &str =
    "Are you sure you want to move the file(s) to\n/cel/mappa ?";
pub const PASTE_MOVE_UZENET_MAGYAR: &str = "Biztosan áthelyezi a fájl(oka)t ide:\n/cel/mappa?";
pub const PASTE_MOVE_GOMB_ANGOL: &str = "Move Files";
pub const PASTE_MOVE_GOMB_MAGYAR: &str = "Fájlok áthelyezése";
pub const MOVE_CONFIRM_CIM_ANGOL: &str = "Confirm Move";
pub const MOVE_CONFIRM_CIM_MAGYAR: &str = "Áthelyezés jóváhagyása";
pub const MOVE_CONFIRM_UZENET_ANGOL: &str =
    "Are you sure you want to move the file(s) to\nfile:///cel/mappa ?";
pub const MOVE_CONFIRM_UZENET_MAGYAR: &str =
    "Biztosan áthelyezi a fájl(oka)t ide:\nfile:///cel/mappa?";
pub const DUP_COPY_CIM_ANGOL: &str = "Confirm Copy";
pub const DUP_COPY_CIM_MAGYAR: &str = "Másolás jóváhagyása";
pub const DUP_MOVE_CIM_ANGOL: &str = "Confirm Move";
pub const DUP_MOVE_CIM_MAGYAR: &str = "Áthelyezés jóváhagyása";
pub const DUP_UZENET_ANGOL: &str = "This folder already contains files with the same name.\n\nWould you like to rename or skip these files?";
pub const DUP_UZENET_MAGYAR: &str =
    "Ez a mappa már tartalmaz azonos nevű fájlokat.\n\nÁtnevezi vagy átugorja ezeket?";
pub const DUP_RENAME_ANGOL: &str = "Rename Duplicates";
pub const DUP_RENAME_MAGYAR: &str = "Másodpéldányok átnevezése";
pub const DUP_SKIP_ANGOL: &str = "Skip Duplicates";
pub const DUP_SKIP_MAGYAR: &str = "Másodpéldányok kihagyása";
pub const CANCEL_ANGOL: &str = "Cancel";
pub const CANCEL_MAGYAR: &str = "Mégse";
pub const HIBA_CIM_ANGOL: &str = "File operation failed";
pub const HIBA_CIM_MAGYAR: &str = "A fájlművelet nem sikerült";
pub const OSSZEGZES_CIM_ANGOL: &str = "File operation finished";
pub const OSSZEGZES_CIM_MAGYAR: &str = "A fájlművelet befejeződött";

#[rustfmt::skip]
pub const OSSZEGZES_MINTAK: &[OsszegzesMinta] = &[
    OsszegzesMinta { nev: "mind_sikeres", muvelet: "move", kesz_db: 2, kihagyott_db: 0, hibas_db: 0, hibaok: "", megjelent: false, angol_uzenet: "", magyar_uzenet: "" },
    OsszegzesMinta { nev: "ures_mind_nulla", muvelet: "copy", kesz_db: 0, kihagyott_db: 0, hibas_db: 0, hibaok: "", megjelent: false, angol_uzenet: "", magyar_uzenet: "" },
    OsszegzesMinta { nev: "kihagyassal", muvelet: "copy", kesz_db: 2, kihagyott_db: 1, hibas_db: 0, hibaok: "", megjelent: true, angol_uzenet: "2 file(s) done.\n1 file(s) skipped (a file with the same name already exists).", magyar_uzenet: "2 fájl kész.\n1 fájl kimaradt (a célmappában már van ilyen nevű fájl)." },
    OsszegzesMinta { nev: "egyszeri_hiba", muvelet: "move", kesz_db: 1, kihagyott_db: 2, hibas_db: 1, hibaok: "rossz.jpg: Engedély megtagadva", megjelent: true, angol_uzenet: "1 file(s) done.\n2 file(s) skipped (a file with the same name already exists).\n1 file(s) could not be processed.\nrossz.jpg: Engedély megtagadva", magyar_uzenet: "1 fájl kész.\n2 fájl kimaradt (a célmappában már van ilyen nevű fájl).\n1 fájlt nem sikerült feldolgozni.\nrossz.jpg: Engedély megtagadva" },
    OsszegzesMinta { nev: "tiz_hiba", muvelet: "copy", kesz_db: 0, kihagyott_db: 0, hibas_db: 10, hibaok: "f1.jpg: oka 1\nf2.jpg: oka 2\nf3.jpg: oka 3\nf4.jpg: oka 4\nf5.jpg: oka 5\nf6.jpg: oka 6\nf7.jpg: oka 7\nf8.jpg: oka 8\nf9.jpg: oka 9\nf10.jpg: oka 10", megjelent: true, angol_uzenet: "0 file(s) done.\n10 file(s) could not be processed.\nf1.jpg: oka 1\nf2.jpg: oka 2\nf3.jpg: oka 3\nf4.jpg: oka 4\nf5.jpg: oka 5\nf6.jpg: oka 6\nf7.jpg: oka 7\nf8.jpg: oka 8\nf9.jpg: oka 9\nf10.jpg: oka 10", magyar_uzenet: "0 fájl kész.\n10 fájlt nem sikerült feldolgozni.\nf1.jpg: oka 1\nf2.jpg: oka 2\nf3.jpg: oka 3\nf4.jpg: oka 4\nf5.jpg: oka 5\nf6.jpg: oka 6\nf7.jpg: oka 7\nf8.jpg: oka 8\nf9.jpg: oka 9\nf10.jpg: oka 10" },
    OsszegzesMinta { nev: "tizenket_hiba", muvelet: "move", kesz_db: 0, kihagyott_db: 0, hibas_db: 12, hibaok: "f1.jpg: oka 1\nf2.jpg: oka 2\nf3.jpg: oka 3\nf4.jpg: oka 4\nf5.jpg: oka 5\nf6.jpg: oka 6\nf7.jpg: oka 7\nf8.jpg: oka 8\nf9.jpg: oka 9\nf10.jpg: oka 10\n… (+2)", megjelent: true, angol_uzenet: "0 file(s) done.\n12 file(s) could not be processed.\nf1.jpg: oka 1\nf2.jpg: oka 2\nf3.jpg: oka 3\nf4.jpg: oka 4\nf5.jpg: oka 5\nf6.jpg: oka 6\nf7.jpg: oka 7\nf8.jpg: oka 8\nf9.jpg: oka 9\nf10.jpg: oka 10\n… (+2)", magyar_uzenet: "0 fájl kész.\n12 fájlt nem sikerült feldolgozni.\nf1.jpg: oka 1\nf2.jpg: oka 2\nf3.jpg: oka 3\nf4.jpg: oka 4\nf5.jpg: oka 5\nf6.jpg: oka 6\nf7.jpg: oka 7\nf8.jpg: oka 8\nf9.jpg: oka 9\nf10.jpg: oka 10\n… (+2)" },
];

pub struct UrlHelyiMinta {
    pub nev: &'static str,
    pub bemenet: &'static str,
    pub windows: bool,
    pub helyi: &'static str,
}

pub struct MappaValasztoMinta {
    pub nev: &'static str,
    pub helyi: &'static str,
    pub windows: bool,
    pub url: &'static str,
    pub uzenet_angol: &'static str,
    pub uzenet_magyar: &'static str,
    pub feloldott: &'static str,
}

pub struct HibaNevMinta {
    pub nev: &'static str,
    pub ut: &'static str,
    pub windows: bool,
    pub hibaok: &'static str,
}

#[rustfmt::skip]
pub const URL_HELYI_MINTAK: &[UrlHelyiMinta] = &[
    UrlHelyiMinta { nev: "url_sima", bemenet: "file:///cel/mappa", windows: false, helyi: "/cel/mappa" },
    UrlHelyiMinta { nev: "url_szokoz_kodolt", bemenet: "file:///cel%20mappa", windows: false, helyi: "/cel mappa" },
    UrlHelyiMinta { nev: "url_szokoz_szo_szerint", bemenet: "file:///cel mappa", windows: false, helyi: "/cel mappa" },
    UrlHelyiMinta { nev: "url_kettoskereszt_kodolt", bemenet: "file:///cel%23mappa", windows: false, helyi: "/cel#mappa" },
    UrlHelyiMinta { nev: "url_kettoskereszt_toredek", bemenet: "file:///cel#mappa", windows: false, helyi: "/cel" },
    UrlHelyiMinta { nev: "url_szazalek_kodolt", bemenet: "file:///cel%25mappa", windows: false, helyi: "/cel%mappa" },
    UrlHelyiMinta { nev: "url_szazalek_csonka", bemenet: "file:///cel%mappa", windows: false, helyi: "/cel%mappa" },
    UrlHelyiMinta { nev: "url_szazalek_csonka_es_ervenyes", bemenet: "file:///a%20b%", windows: false, helyi: "/a%20b%" },
    UrlHelyiMinta { nev: "url_szazalek_ketszeres", bemenet: "file:///cel%2520mappa", windows: false, helyi: "/cel%20mappa" },
    UrlHelyiMinta { nev: "url_ekezetes_kodolt", bemenet: "file:///k%C3%A9pek/%c5%90sz", windows: false, helyi: "/képek/Ősz" },
    UrlHelyiMinta { nev: "url_ekezetes_szo_szerint", bemenet: "file:///képek/Ősz", windows: false, helyi: "/képek/Ősz" },
    UrlHelyiMinta { nev: "url_negybajtos", bemenet: "file:///a%F0%9F%98%80b", windows: false, helyi: "/a😀b" },
    UrlHelyiMinta { nev: "url_hibas_utf8", bemenet: "file:///a%FFb", windows: false, helyi: "/a�b" },
    UrlHelyiMinta { nev: "url_csonka_utf8", bemenet: "file:///a%E2%82x", windows: false, helyi: "/a��x" },
    UrlHelyiMinta { nev: "url_tulhosszu_utf8", bemenet: "file:///a%C0%AFb", windows: false, helyi: "/a��b" },
    UrlHelyiMinta { nev: "url_potpar_utf8", bemenet: "file:///a%ED%A0%80b", windows: false, helyi: "/a���b" },
    UrlHelyiMinta { nev: "url_nem_karakter", bemenet: "file:///a%EF%BF%BFb%EF%B7%90", windows: false, helyi: "/a���b���" },
    UrlHelyiMinta { nev: "url_vegyes_utf8", bemenet: "file:///%C3%C3%A9x%A9", windows: false, helyi: "/�éx�" },
    UrlHelyiMinta { nev: "url_kerdojel_lekerdezes", bemenet: "file:///cel?mappa", windows: false, helyi: "/cel" },
    UrlHelyiMinta { nev: "url_kerdojel_kodolt", bemenet: "file:///cel%3Fmappa", windows: false, helyi: "/cel?mappa" },
    UrlHelyiMinta { nev: "url_lekerdezes_hibas_szazalek", bemenet: "file:///a%20b?q=%", windows: false, helyi: "/a b" },
    UrlHelyiMinta { nev: "url_perjel_kodolt", bemenet: "file:///cel%2Fmappa", windows: false, helyi: "/cel/mappa" },
    UrlHelyiMinta { nev: "url_hatraperjel_kodolt", bemenet: "file:///cel%5Cmappa", windows: false, helyi: "/cel\\mappa" },
    UrlHelyiMinta { nev: "url_pontok_es_zaroperjel", bemenet: "file:///cel/./a/../b///", windows: false, helyi: "/cel/a/../b" },
    UrlHelyiMinta { nev: "url_gyoker", bemenet: "file:///", windows: false, helyi: "/" },
    UrlHelyiMinta { nev: "url_ures", bemenet: "file://", windows: false, helyi: "" },
    UrlHelyiMinta { nev: "url_egy_perjel", bemenet: "file:/cel/mappa", windows: false, helyi: "/cel/mappa" },
    UrlHelyiMinta { nev: "url_relativ", bemenet: "file:cel/mappa", windows: false, helyi: "cel/mappa" },
    UrlHelyiMinta { nev: "url_unc", bemenet: "file://szerver/megosztas", windows: false, helyi: "//szerver/megosztas" },
    UrlHelyiMinta { nev: "url_unc_nagybetus", bemenet: "file://Szerver/Megosztas%20A", windows: false, helyi: "//szerver/Megosztas A" },
    UrlHelyiMinta { nev: "url_unc_negy_perjel", bemenet: "file:////Szerver/Megosztas", windows: false, helyi: "//Szerver/Megosztas" },
    UrlHelyiMinta { nev: "url_unc_kapu_felhasznalo", bemenet: "file://u:p@Szerver:445/Meg", windows: false, helyi: "//szerver/Meg" },
    UrlHelyiMinta { nev: "url_unc_kodolt_nev", bemenet: "file://%73zerver/Meg", windows: false, helyi: "//szerver/Meg" },
    UrlHelyiMinta { nev: "url_unc_ervenytelen_nev", bemenet: "file://sze%20rver/megosztas", windows: false, helyi: "/megosztas" },
    UrlHelyiMinta { nev: "url_unc_kotojeles_cimke", bemenet: "file://a-.b/megosztas", windows: false, helyi: "/megosztas" },
    UrlHelyiMinta { nev: "url_kornyezo_szokoz", bemenet: "  file:///cel%20mappa  ", windows: false, helyi: "/cel mappa" },
    UrlHelyiMinta { nev: "nem_url_szazalek", bemenet: "/cel%20mappa", windows: false, helyi: "/cel%20mappa" },
    UrlHelyiMinta { nev: "nem_url_nagybetus_sema", bemenet: "FILE:///cel", windows: false, helyi: "FILE:/cel" },
    UrlHelyiMinta { nev: "helyi_zaroperjel", bemenet: "/cel/./mappa//", windows: false, helyi: "/cel/mappa" },
    UrlHelyiMinta { nev: "win_meghajto", bemenet: "file:///C:/cel/mappa", windows: true, helyi: "C:\\cel\\mappa" },
    UrlHelyiMinta { nev: "win_meghajto_gyoker", bemenet: "file:///C:/", windows: true, helyi: "C:\\" },
    UrlHelyiMinta { nev: "win_meghajto_magaban", bemenet: "file:///C:", windows: true, helyi: "C:" },
    UrlHelyiMinta { nev: "win_meghajto_kodolt", bemenet: "file:///c%3A/Fot%C3%B3k%20%231", windows: true, helyi: "c:\\Fotók #1" },
    UrlHelyiMinta { nev: "win_meghajto_kerdojel", bemenet: "file:///C:/a%3Fb", windows: true, helyi: "C:\\a?b" },
    UrlHelyiMinta { nev: "win_meghajto_nelkul", bemenet: "file:///cel/mappa", windows: true, helyi: "\\cel\\mappa" },
    UrlHelyiMinta { nev: "win_unc", bemenet: "file://szerver/megosztas", windows: true, helyi: "\\\\szerver\\megosztas\\" },
    UrlHelyiMinta { nev: "win_unc_mappa", bemenet: "file://Szerver/Megosztas/Almappa%20%C3%A9/", windows: true, helyi: "\\\\szerver\\Megosztas\\Almappa é" },
    UrlHelyiMinta { nev: "win_unc_negy_perjel", bemenet: "file:////wsl$/Ubuntu", windows: true, helyi: "\\\\wsl$\\Ubuntu\\" },
    UrlHelyiMinta { nev: "win_helyi", bemenet: "C:\\cel\\.\\mappa\\", windows: true, helyi: "C:\\cel\\mappa" },
    UrlHelyiMinta { nev: "win_helyi_perjeles", bemenet: "c:/cel//mappa", windows: true, helyi: "c:\\cel\\mappa" },
    UrlHelyiMinta { nev: "win_helyi_unc", bemenet: "\\\\Szerver\\Megosztas", windows: true, helyi: "\\\\Szerver\\Megosztas\\" },
    UrlHelyiMinta { nev: "win_helyi_meghajto_relativ", bemenet: ".\\C:\\x", windows: true, helyi: ".\\C:\\x" },
];

#[rustfmt::skip]
pub const MAPPA_VALASZTO_MINTAK: &[MappaValasztoMinta] = &[
    MappaValasztoMinta { nev: "mappa_sima", helyi: "/cel/mappa", windows: false, url: "file:///cel/mappa", uzenet_angol: "Are you sure you want to move the file(s) to\nfile:///cel/mappa ?", uzenet_magyar: "Biztosan áthelyezi a fájl(oka)t ide:\nfile:///cel/mappa?", feloldott: "/cel/mappa" },
    MappaValasztoMinta { nev: "mappa_szokoz", helyi: "/cel mappa", windows: false, url: "file:///cel mappa", uzenet_angol: "Are you sure you want to move the file(s) to\nfile:///cel mappa ?", uzenet_magyar: "Biztosan áthelyezi a fájl(oka)t ide:\nfile:///cel mappa?", feloldott: "/cel mappa" },
    MappaValasztoMinta { nev: "mappa_kettoskereszt", helyi: "/cel #1", windows: false, url: "file:///cel %231", uzenet_angol: "Are you sure you want to move the file(s) to\nfile:///cel %231 ?", uzenet_magyar: "Biztosan áthelyezi a fájl(oka)t ide:\nfile:///cel %231?", feloldott: "/cel #1" },
    MappaValasztoMinta { nev: "mappa_szazalek", helyi: "/100% kész", windows: false, url: "file:///100%25 kész", uzenet_angol: "Are you sure you want to move the file(s) to\nfile:///100%25 kész ?", uzenet_magyar: "Biztosan áthelyezi a fájl(oka)t ide:\nfile:///100%25 kész?", feloldott: "/100% kész" },
    MappaValasztoMinta { nev: "mappa_szazalek_hexa", helyi: "/cel%20mappa", windows: false, url: "file:///cel%2520mappa", uzenet_angol: "Are you sure you want to move the file(s) to\nfile:///cel%2520mappa ?", uzenet_magyar: "Biztosan áthelyezi a fájl(oka)t ide:\nfile:///cel%2520mappa?", feloldott: "/cel%20mappa" },
    MappaValasztoMinta { nev: "mappa_ekezetes", helyi: "/képek/Árvíztűrő tükörfúrógép", windows: false, url: "file:///képek/Árvíztűrő tükörfúrógép", uzenet_angol: "Are you sure you want to move the file(s) to\nfile:///képek/Árvíztűrő tükörfúrógép ?", uzenet_magyar: "Biztosan áthelyezi a fájl(oka)t ide:\nfile:///képek/Árvíztűrő tükörfúrógép?", feloldott: "/képek/Árvíztűrő tükörfúrógép" },
    MappaValasztoMinta { nev: "mappa_kodolt_jelek", helyi: "/a?b[c]{d}|e^f`g\"h<i>j\\k", windows: false, url: "file:///a%3Fb%5Bc%5D%7Bd%7D%7Ce%5Ef%60g%22h%3Ci%3Ej%5Ck", uzenet_angol: "Are you sure you want to move the file(s) to\nfile:///a%3Fb%5Bc%5D%7Bd%7D%7Ce%5Ef%60g%22h%3Ci%3Ej%5Ck ?", uzenet_magyar: "Biztosan áthelyezi a fájl(oka)t ide:\nfile:///a%3Fb%5Bc%5D%7Bd%7D%7Ce%5Ef%60g%22h%3Ci%3Ej%5Ck?", feloldott: "/a?b[c]{d}|e^f`g\"h<i>j\\k" },
    MappaValasztoMinta { nev: "mappa_szo_szerinti_jelek", helyi: "/a!$&'()*+,;=:@~-._b", windows: false, url: "file:///a!$&'()*+,;=:@~-._b", uzenet_angol: "Are you sure you want to move the file(s) to\nfile:///a!$&'()*+,;=:@~-._b ?", uzenet_magyar: "Biztosan áthelyezi a fájl(oka)t ide:\nfile:///a!$&'()*+,;=:@~-._b?", feloldott: "/a!$&'()*+,;=:@~-._b" },
    MappaValasztoMinta { nev: "mappa_vezerlo", helyi: "/a\tb\u{7f}c", windows: false, url: "file:///a%09b%7Fc", uzenet_angol: "Are you sure you want to move the file(s) to\nfile:///a%09b%7Fc ?", uzenet_magyar: "Biztosan áthelyezi a fájl(oka)t ide:\nfile:///a%09b%7Fc?", feloldott: "/a\tb\u{7f}c" },
    MappaValasztoMinta { nev: "mappa_zaroperjel", helyi: "/cel/", windows: false, url: "file:///cel/", uzenet_angol: "Are you sure you want to move the file(s) to\nfile:///cel/ ?", uzenet_magyar: "Biztosan áthelyezi a fájl(oka)t ide:\nfile:///cel/?", feloldott: "/cel" },
    MappaValasztoMinta { nev: "mappa_unc", helyi: "//Szerver/Megosztás A", windows: false, url: "file://szerver/Megosztás A", uzenet_angol: "Are you sure you want to move the file(s) to\nfile://szerver/Megosztás A ?", uzenet_magyar: "Biztosan áthelyezi a fájl(oka)t ide:\nfile://szerver/Megosztás A?", feloldott: "//szerver/Megosztás A" },
    MappaValasztoMinta { nev: "mappa_unc_gyoker", helyi: "//NAS", windows: false, url: "file://nas", uzenet_angol: "Are you sure you want to move the file(s) to\nfile://nas ?", uzenet_magyar: "Biztosan áthelyezi a fájl(oka)t ide:\nfile://nas?", feloldott: "//nas" },
    MappaValasztoMinta { nev: "mappa_unc_ervenytelen_nev", helyi: "//wsl$/Ubuntu #1", windows: false, url: "file:////wsl$/Ubuntu %231", uzenet_angol: "Are you sure you want to move the file(s) to\nfile:////wsl$/Ubuntu %231 ?", uzenet_magyar: "Biztosan áthelyezi a fájl(oka)t ide:\nfile:////wsl$/Ubuntu %231?", feloldott: "//wsl$/Ubuntu #1" },
    MappaValasztoMinta { nev: "mappa_unc_kotojeles_cimke", helyi: "//a-.b/Meg", windows: false, url: "file:////a-.b/Meg", uzenet_angol: "Are you sure you want to move the file(s) to\nfile:////a-.b/Meg ?", uzenet_magyar: "Biztosan áthelyezi a fájl(oka)t ide:\nfile:////a-.b/Meg?", feloldott: "//a-.b/Meg" },
    MappaValasztoMinta { nev: "win_mappa_meghajto", helyi: "C:\\Fotók\\Nyár #1", windows: true, url: "file:///C:/Fotók/Nyár %231", uzenet_angol: "Are you sure you want to move the file(s) to\nfile:///C:/Fotók/Nyár %231 ?", uzenet_magyar: "Biztosan áthelyezi a fájl(oka)t ide:\nfile:///C:/Fotók/Nyár %231?", feloldott: "C:\\Fotók\\Nyár #1" },
    MappaValasztoMinta { nev: "win_mappa_szazalek", helyi: "C:\\100% [kész]", windows: true, url: "file:///C:/100%25 %5Bkész%5D", uzenet_angol: "Are you sure you want to move the file(s) to\nfile:///C:/100%25 %5Bkész%5D ?", uzenet_magyar: "Biztosan áthelyezi a fájl(oka)t ide:\nfile:///C:/100%25 %5Bkész%5D?", feloldott: "C:\\100% [kész]" },
    MappaValasztoMinta { nev: "win_mappa_unc", helyi: "\\\\Szerver\\Megosztás\\A b", windows: true, url: "file://szerver/Megosztás/A b", uzenet_angol: "Are you sure you want to move the file(s) to\nfile://szerver/Megosztás/A b ?", uzenet_magyar: "Biztosan áthelyezi a fájl(oka)t ide:\nfile://szerver/Megosztás/A b?", feloldott: "\\\\szerver\\Megosztás\\A b" },
    MappaValasztoMinta { nev: "win_mappa_perjeles", helyi: "c:/cel/mappa", windows: true, url: "file:///c:/cel/mappa", uzenet_angol: "Are you sure you want to move the file(s) to\nfile:///c:/cel/mappa ?", uzenet_magyar: "Biztosan áthelyezi a fájl(oka)t ide:\nfile:///c:/cel/mappa?", feloldott: "c:\\cel\\mappa" },
];

#[rustfmt::skip]
pub const HIBA_NEV_MINTAK: &[HibaNevMinta] = &[
    HibaNevMinta { nev: "posix_sima", ut: "/a/rossz.jpg", windows: false, hibaok: "rossz.jpg: oka" },
    HibaNevMinta { nev: "posix_hatraperjel_a_nevben", ut: "/a/b\\c.jpg", windows: false, hibaok: "b\\c.jpg: oka" },
    HibaNevMinta { nev: "posix_windows_alaku", ut: "C:\\src\\kep.jpg", windows: false, hibaok: "C:\\src\\kep.jpg: oka" },
    HibaNevMinta { nev: "posix_zaroperjel_es_pont", ut: "/a/mappa/./", windows: false, hibaok: "mappa: oka" },
    HibaNevMinta { nev: "win_hatraperjel", ut: "C:\\src\\rossz.jpg", windows: true, hibaok: "rossz.jpg: oka" },
    HibaNevMinta { nev: "win_vegyes_elvalaszto", ut: "C:\\src/al\\kep.jpg", windows: true, hibaok: "kep.jpg: oka" },
    HibaNevMinta { nev: "win_unc", ut: "\\\\szerver\\megosztas\\unc.jpg", windows: true, hibaok: "unc.jpg: oka" },
    HibaNevMinta { nev: "win_meghajto_relativ", ut: "C:kep.jpg", windows: true, hibaok: "kep.jpg: oka" },
    HibaNevMinta { nev: "win_zaroperjel_es_pont", ut: "C:\\a\\mappa\\.\\", windows: true, hibaok: "mappa: oka" },
];

// A mérő Pythonjának Unicode-adatbázisa: 15.0.0.
#[rustfmt::skip]
pub const TIZEDES_TARTOMANYOK: &[(u32, u32)] = &[
    (0x0030, 0x0039),
    (0x0660, 0x0669),
    (0x06F0, 0x06F9),
    (0x07C0, 0x07C9),
    (0x0966, 0x096F),
    (0x09E6, 0x09EF),
    (0x0A66, 0x0A6F),
    (0x0AE6, 0x0AEF),
    (0x0B66, 0x0B6F),
    (0x0BE6, 0x0BEF),
    (0x0C66, 0x0C6F),
    (0x0CE6, 0x0CEF),
    (0x0D66, 0x0D6F),
    (0x0DE6, 0x0DEF),
    (0x0E50, 0x0E59),
    (0x0ED0, 0x0ED9),
    (0x0F20, 0x0F29),
    (0x1040, 0x1049),
    (0x1090, 0x1099),
    (0x17E0, 0x17E9),
    (0x1810, 0x1819),
    (0x1946, 0x194F),
    (0x19D0, 0x19D9),
    (0x1A80, 0x1A89),
    (0x1A90, 0x1A99),
    (0x1B50, 0x1B59),
    (0x1BB0, 0x1BB9),
    (0x1C40, 0x1C49),
    (0x1C50, 0x1C59),
    (0xA620, 0xA629),
    (0xA8D0, 0xA8D9),
    (0xA900, 0xA909),
    (0xA9D0, 0xA9D9),
    (0xA9F0, 0xA9F9),
    (0xAA50, 0xAA59),
    (0xABF0, 0xABF9),
    (0xFF10, 0xFF19),
    (0x104A0, 0x104A9),
    (0x10D30, 0x10D39),
    (0x11066, 0x1106F),
    (0x110F0, 0x110F9),
    (0x11136, 0x1113F),
    (0x111D0, 0x111D9),
    (0x112F0, 0x112F9),
    (0x11450, 0x11459),
    (0x114D0, 0x114D9),
    (0x11650, 0x11659),
    (0x116C0, 0x116C9),
    (0x11730, 0x11739),
    (0x118E0, 0x118E9),
    (0x11950, 0x11959),
    (0x11C50, 0x11C59),
    (0x11D50, 0x11D59),
    (0x11DA0, 0x11DA9),
    (0x11F50, 0x11F59),
    (0x16A60, 0x16A69),
    (0x16AC0, 0x16AC9),
    (0x16B50, 0x16B59),
    (0x1D7CE, 0x1D7FF),
    (0x1E140, 0x1E149),
    (0x1E2F0, 0x1E2F9),
    (0x1E4F0, 0x1E4F9),
    (0x1E950, 0x1E959),
    (0x1FBF0, 0x1FBF9),
];
