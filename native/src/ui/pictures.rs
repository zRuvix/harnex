//! Pictures from the disk. They are read and unpacked beside the window, and shown when they are there.

use super::*;
use crate::engine::Link;
use rune::{El, Image, ImageCache, SurfaceFit, el};
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Default)]
pub struct Pictures { cache: Option<ImageCache>, all: HashMap<String, Option<Image>> }

impl Pictures {
    /// Gets one, once. `name` is what it is found by later.
    pub fn want(&mut self, link: Option<&Link>, name: &str, place: PathBuf) {
        let Some(link) = link.filter(|_| !self.all.contains_key(name)) else { return };
        self.all.insert(name.into(), None);
        let name = name.to_string();
        link.read_disk(move || std::fs::read(place), move |state, bytes, _| if let (Ok(bytes), Some(link)) = (bytes, state.link.clone()) { state.pictures.take(&link, &name, bytes) });
    }
    fn take(&mut self, link: &Link, name: &str, bytes: Vec<u8>) {
        let cache = self.cache.get_or_insert_with(|| ImageCache::new(link.waker()));
        self.all.insert(name.into(), Some(cache.load(bytes)));
    }
    /// It changed, so that it is read again.
    /// Everything of a project goes when another one is opened.
    pub fn clear(&mut self) { self.all.clear() }
    pub fn get(&self, name: &str) -> Option<&Image> { self.all.get(name)?.as_ref() }
    /// It was looked at, and it is none.
    pub fn broken(&self, name: &str) -> bool { self.get(name).is_some_and(|image| image.error().is_some()) }

    /// The picture in the width there is, and never larger than it is or higher than `most`.
    pub fn show(&self, name: &str, wide: f32, most: f32) -> El {
        let Some(image) = self.get(name) else { return el().w(wide).h(most.min(wide * 0.6)) };
        let [w, h] = image.intrinsic_size().unwrap_or([wide, most.min(wide * 0.6)]);
        let scale = (wide / w).min(most / h).min(1.0);
        el().size((w * scale).max(1.0), (h * scale).max(1.0)).pixels_fit(image.pixels(), SurfaceFit::Fit)
    }
    /// It fills a place and is cut where it does not fit.
    pub fn fill(&self, name: &str, size: f32) -> El {
        let all = el().size(size, size).radius(r(12.0)).continuous_corners().fill(hex(0));
        match self.get(name) { Some(image) => all.pixels_fit(image.pixels(), SurfaceFit::Fill), None => all }
    }
}
