//! Ícones embutidos no executável.
use gpui::{AssetSource, Result, SharedString};
use std::borrow::Cow;

pub struct Assets;
macro_rules! icons {
    ($($n:literal),*) => { &[$(($n, include_bytes!(concat!("../../assets/icons/ui/", $n, ".svg")) as &[u8])),*] };
}
const ICONS: &[(&str, &[u8])] = icons!("play", "pause", "skip", "reset", "chart", "gear", "pin", "small", "big", "moon");

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        Ok(ICONS.iter().find(|(n, _)| *n == path).map(|(_, b)| Cow::Borrowed(*b)))
    }
    fn list(&self, _: &str) -> Result<Vec<SharedString>> {
        Ok(ICONS.iter().map(|(n, _)| (*n).into()).collect())
    }
}
