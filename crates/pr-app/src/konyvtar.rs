//! A pr-scan bejáró felületének kompatibilitási újraexportja.

pub use pr_scan::almappak;
/// A kizárás nélküli bejárás csak a tesztekben kell: az éles beolvasás a scanlist kizárásait is
/// megkapja (`pr_scan::fa_beolvas_kizarasokkal`).
#[cfg(test)]
pub use pr_scan::fa_beolvas;
