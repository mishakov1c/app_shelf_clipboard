//! Keep the existing per-page cache. Decode the manager's visible rows plus
//! one row on either side, without a worker, polling or any disk cache.
use clipboard_integrated_lab::{Row, Store, THUMB_HEIGHT, THUMB_WIDTH};
use iced::widget::image;
use std::{collections::HashMap, ops::Range, path::Path};

pub(super) const ROW_HEIGHT: f32 = 44.0;
pub(super) const GAP: f32 = 2.0;
const STRIDE: f32 = ROW_HEIGHT + GAP;

#[derive(Default)]
pub(super) struct Thumbnails {
    // Negative results are also scoped to this page. A malformed image must
    // not be re-read after every pixel of scrolling.
    page: HashMap<i64, Option<image::Handle>>,
    // Iced can keep the same scroll offset across a page change and then
    // suppress a redundant on_scroll. Retain the position, never the pixels.
    viewport: Option<(f32, f32, f32)>,
}

fn band(count: usize, top: f32, height: f32, content: f32) -> Range<usize> {
    let natural = (count as f32 * STRIDE - GAP).max(0.0);
    if natural <= height {
        return 0..count;
    }
    // An expanded row menu can push later entries down. The extra content
    // height bounds that shift, even when the menu straddles the viewport.
    let extra = (content - natural).max(0.0);
    let first = ((top - extra).max(0.0) / STRIDE).floor() as usize;
    let end = ((top + height) / STRIDE).ceil() as usize;
    first.saturating_sub(1).min(count)..end.saturating_add(1).min(count)
}

impl Thumbnails {
    pub(super) fn clear(&mut self) {
        self.page.clear();
    }
    pub(super) fn get(&self, id: &i64) -> Option<&image::Handle> {
        self.page.get(id).and_then(Option::as_ref)
    }

    #[cfg(any(test, not(feature = "candidate")))]
    pub(super) fn len(&self) -> usize {
        self.page.values().filter(|h| h.is_some()).count()
    }

    fn missing(&self, row: &Row) -> bool {
        row.formats & 8 != 0 && !self.page.contains_key(&row.id)
    }

    fn fill(&mut self, db: &Store, rows: &[Row]) {
        for r in rows {
            if !self.missing(r) {
                continue;
            }
            let handle = db
                .detail_key(&r.key)
                .ok()
                .and_then(|d| d.rgba)
                .map(|rgba| image::Handle::from_rgba(THUMB_WIDTH, THUMB_HEIGHT, rgba));
            self.page.insert(r.id, handle);
        }
    }

    pub(super) fn prime(&mut self, db: &Store, rows: &[Row], quick: bool, window_height: f32,
                        selected_png: Option<&image::Handle>) {
        // Quick access retains its own original loading and navigation policy.
        if quick {
            self.fill(db, rows);
            return;
        }
        #[cfg(not(feature = "candidate"))]
        if clipboard_integrated_lab::lab_startup::eager() {
            self.fill(db, rows);
            return;
        }
        // Before layout, the whole window height is a conservative upper bound.
        let (top, height, content) = self.viewport.unwrap_or((0.0, window_height, 0.0));
        let visible = band(rows.len(), top, height.max(window_height), content);
        // Only the first row can be preselected here. Do not change the
        // thumbnail format choice for multi-format entries or offscreen rows.
        if visible.contains(&0) {
            if let Some(image::Handle::Rgba { width, height, pixels, .. }) = selected_png {
                if let Some(rgba) = clipboard_integrated_lab::preview::rgba_thumb(*width, *height, pixels.as_ref()) {
                    self.page.insert(rows[0].id, Some(image::Handle::from_rgba(THUMB_WIDTH, THUMB_HEIGHT, rgba)));
                }
            }
        }
        self.fill(db, &rows[visible]);
    }

    pub(super) fn resized(&mut self, path: &Path, rows: &[Row], height: f32) {
        // Iced sends no viewport event once all rows fit. Cover that transition
        // too, without reading SQLite while resizing an already populated page.
        let content = (rows.len() as f32 * STRIDE - GAP).max(0.0);
        if content <= height {
            self.observe(path, rows, 0.0, height, content);
        }
    }

    pub(super) fn observe(
        &mut self,
        path: &Path,
        rows: &[Row],
        top: f32,
        height: f32,
        content: f32,
    ) {
        self.viewport = Some((top, height, content));
        let wanted = &rows[band(rows.len(), top, height, content)];
        if wanted.iter().any(|r| self.missing(r)) {
            if let Ok(Some(db)) = Store::readonly(path) {
                self.fill(&db, wanted);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_visible_row_is_covered_even_with_a_menu() {
        for count in [0, 1, 7, 17, 99, 100] {
            for height in [60., 290., 450., 600., 1600.] {
                for (after, extra) in [(0, 0.), (1, 247.), (7, 302.), (62, 280.)] {
                    let content = (count as f32 * STRIDE - GAP).max(0.) + extra;
                    for top in (0..=content as usize).step_by(19) {
                        let top = (top as f32).min((content - height).max(0.));
                        let span = band(count, top, height, content);
                        assert!(span.start <= span.end && span.end <= count);
                        for i in 0..count {
                            let y = i as f32 * STRIDE + if i >= after { extra } else { 0. };
                            if y + ROW_HEIGHT > top && y < top + height {
                                assert!(span.contains(&i));
                            }
                        }
                    }
                }
            }
        }
        assert_eq!(STRIDE, 46.);
        assert_eq!(band(100, 0., 600., 0.), 0..15);
        assert_eq!(band(100, 4138., 460., 4598.), 88..100);
    }
}
