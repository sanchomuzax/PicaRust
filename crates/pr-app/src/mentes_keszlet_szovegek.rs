//! A mentés-készlet, a sáv és a visszaállítás szövegei (#310).
//!
//! Forrás a futó PicasaPy angol szövege és magyar szótára; a [`TORLES_CIM`], a
//! [`HIBA_ATNEVEZES`] és a [`TORLES_UZENET`] magyar alakja a `docs/specs/biztonsagi-mentes.md`
//! 10.2 szövege. A `%1` és `%2` helyőrző.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Nyelv {
    Angol,
    Magyar,
}

/// Egy felirat mindkét nyelven.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Szoveg {
    pub angol: &'static str,
    pub magyar: &'static str,
}

impl Szoveg {
    pub fn nyelven(self, nyelv: Nyelv) -> &'static str {
        match nyelv {
            Nyelv::Angol => self.angol,
            Nyelv::Magyar => self.magyar,
        }
    }
}

const fn sz(angol: &'static str, magyar: &'static str) -> Szoveg {
    Szoveg { angol, magyar }
}

// Közös gombok
pub const MEGSE: Szoveg = sz("Cancel", "Mégse");
pub const KIVALASZTAS: Szoveg = sz("Choose...", "Kiválasztás...");
pub const IGEN: Szoveg = sz("Yes", "Igen");
pub const NEM: Szoveg = sz("No", "Nem");

// Az Új és a Módosítás űrlap
pub const URLAP_CIM_UJ: Szoveg = sz("New Backup Set", "Új mentési készlet");
pub const URLAP_CIM_SZERKESZTES: Szoveg = sz("Edit Backup Set", "Mentési készlet szerkesztése");
pub const URLAP_GOMB_UJ: Szoveg = sz("Create", "Létrehozás");
pub const URLAP_GOMB_SZERKESZTES: Szoveg = sz("Change", "Módosítás");
pub const NEV_FELIRAT: Szoveg = sz("Name:", "Név:");
pub const TIPUS_FELIRAT: Szoveg = sz("Backup type:", "Mentés típusa:");
pub const TIPUS_CDDVD: Szoveg = sz("CD or DVD backup", "Mentés CD-re vagy DVD-re");
pub const TIPUS_LEMEZ: Szoveg = sz(
    "Disk-to-disk backup (for external and network drives)",
    "Lemezről lemezre mentés (külső és hálózati meghajtókhoz)",
);
pub const CEL_FELIRAT: Szoveg = sz("Save to:", "Mentés ide:");
pub const FAJLOK_FELIRAT: Szoveg = sz("Files:", "Fájlok:");
pub const SZURO_MINDEN: Szoveg = sz("All file types", "Minden fájltípus");
pub const SZURO_KEPEK: Szoveg = sz("All pictures (no movies)", "Minden kép (videók nélkül)");
pub const SZURO_FENYKEPEZOGEP: Szoveg = sz(
    "Only JPEGs with camera data",
    "Csak JPEG-ek fényképezőgép-adatokkal",
);
pub const VALASZTO_CEL: Szoveg = sz("Choose the backup location", "Válaszd ki a mentés helyét");

// Nevek és mappák
pub const ALAP_KESZLETNEV: Szoveg = sz("My Backup Set", "Saját mentési készlet");
pub const MENTES_MAPPA: Szoveg = sz("Picasa Backup", "Picasa biztonsági másolat");
pub const ISO_MAPPA: Szoveg = sz("ISOs", "ISO-k");

// Hibák
pub const HIBA_NINCS_NEV: Szoveg = sz(
    "Give the backup set a name.",
    "Adj nevet a mentés-készletnek.",
);
pub const HIBA_NINCS_CEL: Szoveg = sz(
    "Choose where to save the backup.",
    "Válaszd ki, hova mentsünk.",
);
pub const HIBA_NEV_FOGLALT: Szoveg = sz(
    "A backup set with this name already exists.",
    "Ilyen nevű mentés-készlet már van.",
);
pub const HIBA_MODOSITAS: Szoveg = sz(
    "The backup set could not be changed.",
    "A mentés-készletet nem sikerült módosítani.",
);
pub const HIBA_ATNEVEZES: Szoveg = sz(
    "Unable to rename Backup Set",
    "A mentési készletet nem lehet átnevezni",
);

// A törlés megerősítése
pub const TORLES_CIM: Szoveg = sz("Backup Set", "Mentési készlet");
pub const TORLES_UZENET: Szoveg = sz(
    "Are you sure you want to delete the backup set \"%1\"?",
    "Biztosan törli a(z) »%1« mentési készletet?",
);
pub const NE_KERDEZZE: Szoveg = sz("Do not ask again", "Ne kérdezze meg újra");

// A sáv
pub const SAV_CIM_KIVALASZTVA: Szoveg = sz(
    "Create a Set or use an existing one",
    "Készlet létrehozása vagy egy meglévő használata",
);
pub const SAV_CIM_URES: Szoveg = sz(
    "Create a Backup CD",
    "Biztonsági másolat létrehozása CD-re/DVD-re",
);
pub const SAV_MEHET_KIVALASZTVA: Szoveg = sz("Backup", "Biztonsági mentés");
pub const SAV_MEHET_URES: Szoveg = sz("Burn", "Írás");
pub const SAV_KESZLET: Szoveg = sz("Backup Set", "Mentési készlet");
pub const SAV_UJ: Szoveg = sz("New Set...", "Új készlet…");
pub const SAV_SZERKESZTES: Szoveg = sz("Edit Set...", "Készlet szerkesztése");
pub const SAV_TORLES: Szoveg = sz("Delete Set", "Készlet törlése");
pub const SAV_MINDET: Szoveg = sz("Select All", "Az összes kijelölése");
pub const SAV_EGYIKET_SEM: Szoveg = sz("Select None", "Az összes kijelölés megszüntetése");
pub const SAV_KIMENET_CD: Szoveg = sz("To CD image (ISO)", "CD-lemezképbe (ISO)");
pub const SAV_KIMENET_DVD: Szoveg = sz("To DVD image (ISO)", "DVD-lemezképbe (ISO)");
pub const SAV_VISSZAALLITAS: Szoveg = sz("Restore...", "Visszaállítás...");
pub const SAV_MEGSZAKITAS: Szoveg = sz("Stop", "Megszakítás");

// A visszaállítás
pub const VISSZA_CIM: Szoveg = sz("Restore Backup", "Mentés visszaállítása");
pub const VISSZA_FORRAS_FELIRAT: Szoveg = sz(
    "Choose a backup folder or the first disc image:",
    "Válasszon mentési mappát vagy az első lemezképet:",
);
pub const VISSZA_MAPPA_GOMB: Szoveg = sz("Folder...", "Mappa...");
pub const VISSZA_LEMEZKEP_GOMB: Szoveg = sz("Disc image...", "Lemezkép...");
pub const VISSZA_CEL_FELIRAT: Szoveg = sz("Restore to:", "Visszaállítás ide:");
pub const VISSZA_GOMB: Szoveg = sz("Restore", "Visszaállítás");
pub const VISSZA_HIANYZIK: Szoveg = sz(
    "Select both a backup source and a restore folder.",
    "Válassza ki a mentés forrását és a visszaállítási mappát.",
);
pub const VISSZA_SIKER: Szoveg = sz(
    "Restored %1 file(s); skipped %2 existing file(s).",
    "Visszaállított fájlok: %1; már létező fájlok kihagyva: %2.",
);
pub const VISSZA_HIBA: Szoveg = sz(
    "The backup could not be restored: %1",
    "A mentés nem állítható vissza: %1",
);
pub const VALASZTO_FORRAS: Szoveg = sz("Choose backup folder", "Válassza ki a mentési mappát");
pub const VALASZTO_VISSZA: Szoveg = sz(
    "Choose restore folder",
    "Válassza ki a visszaállítási mappát",
);
pub const VALASZTO_LEMEZKEP: Szoveg = sz(
    "Choose the first disc image",
    "Válassza ki az első lemezképet",
);
pub const VALASZTO_SZURO_ISO: Szoveg = sz("ISO disc images (*.iso)", "ISO-lemezképek (*.iso)");
pub const VALASZTO_SZURO_MINDEN: Szoveg = sz("All files (*)", "Minden fájl (*)");
