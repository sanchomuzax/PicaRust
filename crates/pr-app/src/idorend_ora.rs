//! Az Időrend mozgásának órája másodpercben. Tesztben a szál saját órája áll, amíg a teszt
//! nem lépteti, így a mozgás bármelyik pillanata megismételhetően vizsgálható.

#[cfg(not(test))]
pub(crate) fn most() -> f64 {
    static KEZDET: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    KEZDET
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_secs_f64()
}

#[cfg(test)]
thread_local!(static MOST: std::cell::Cell<f64> = const { std::cell::Cell::new(0.0) });

#[cfg(test)]
pub(crate) fn most() -> f64 {
    MOST.with(std::cell::Cell::get)
}

#[cfg(test)]
pub(crate) fn leptet(mp: f64) {
    MOST.with(|most| most.set(most.get() + mp));
}
