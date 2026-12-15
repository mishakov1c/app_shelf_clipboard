//! Prepare byte-identical profiles in the lab test. The actual launch runs
//! from the WinForms STA manager stand (tests/history_startup/Run.ps1).
mod fixtures;

use clipboard_integrated_lab::{lab_allowed, storage::now_ms};
use std::path::Path;

#[test]
fn prepare_history_startup_cases() {
    assert!(lab_allowed(), "hosted Windows lab required");
    let id = |name| std::env::var(name).unwrap().parse::<u64>().unwrap();
    let root = Path::new(&std::env::var_os("RUNNER_TEMP").unwrap()).join(format!(
        "cb001-{}-{}",
        id("GITHUB_RUN_ID"),
        id("GITHUB_RUN_ATTEMPT")
    ));
    std::fs::create_dir(&root).unwrap();
    for (rows, images) in [
        (0, 0),
        (500, 0),
        (500, fixtures::IMAGES),
        (5000, 0),
        (5000, fixtures::IMAGES),
    ] {
        let dir = root.join(format!("{rows}-{images}"));
        std::fs::create_dir(&dir).unwrap();
        let db = |strategy: &str| {
            let folder = dir.join(strategy);
            std::fs::create_dir(&folder).unwrap();
            let path = folder.join("lab-history.sqlite");
            assert!(clipboard_integrated_lab::lab_data_path(&path));
            path
        };
        let eager = db("eager");
        let viewport = db("viewport");
        fixtures::prepare(&eager, rows, images > 0);
        std::fs::copy(&eager, &viewport).unwrap();
        for path in [&eager, &viewport] {
            let store = clipboard_integrated_lab::Store::readonly(path)
                .unwrap()
                .unwrap();
            assert_eq!(store.count().unwrap(), rows as i64);
        }
    }
}

#[test]
fn scroll_preserves_selection_pixels_and_full_page_access() {
    use super::{App, Message, PAGE};
    use clipboard_integrated_lab::{preview, Store};
    use iced::widget::image::Handle;

    assert!(lab_allowed());
    let dir = Path::new(&std::env::var_os("RUNNER_TEMP").unwrap()).join(format!(
        "cb001-scroll-{}-{}",
        std::process::id(),
        now_ms()
    ));
    std::fs::create_dir(&dir).unwrap();
    let path = dir.join("lab-history.sqlite");
    assert!(clipboard_integrated_lab::lab_data_path(&path));
    fixtures::prepare(&path, 500, true);
    {
        let mut app = App::with_path(path.clone(), true, false, false);
        assert!(app.error.is_empty());
        assert_eq!(app.rows.len(), 500);
        assert_eq!(app.thumbs.len(), 3);
        assert!(app.rows[..PAGE].iter().all(|r| !r.format_names.is_empty()));
        let initial = app.selected_key().unwrap();
        let db = Store::readonly(&path).unwrap().unwrap();
        let original = db.parts(&initial).unwrap();
        let (w, h, full) = preview::png_rgba(&original[0].data).unwrap();
        let Some(Handle::Rgba {
            width,
            height,
            pixels,
            ..
        }) = &app.preview
        else {
            panic!("missing selected preview")
        };
        assert_eq!((*width, *height), (w, h));
        assert!(pixels.as_ref() == full.as_slice());

        let first = app.thumbs.get(&app.rows[0].id).unwrap().id();
        let stride = super::history_thumbnails::ROW_HEIGHT + super::history_thumbnails::GAP;
        let extent = PAGE as f32 * stride - super::history_thumbnails::GAP;
        for top in (0..100).step_by(5) {
            drop(app.update(Message::HistoryViewport(
                (top as f32 * stride).min(extent - 460.),
                460.,
                extent,
            )));
        }
        assert_eq!(app.thumbs.len(), fixtures::IMAGES);
        assert_eq!(app.thumbs.get(&app.rows[0].id).unwrap().id(), first);
        assert_eq!(app.selected_key(), Some(initial));
        for row in app.rows[..PAGE].iter().filter(|r| r.formats & 8 != 0) {
            let expected = db.detail_key(&row.key).unwrap().rgba.unwrap();
            let Some(Handle::Rgba { pixels, .. }) = app.thumbs.get(&row.id) else {
                panic!("missing row image")
            };
            assert!(pixels.as_ref() == expected.as_slice());
        }
        drop(app.update(Message::Page(1)));
        assert_eq!(app.thumbs.len(), 0);
        assert_eq!(app.page, 1);
        drop(app.update(Message::Page(-1)));
        assert!(app.thumbs.get(&app.rows[95].id).is_some());
        assert_eq!(app.selected_key(), Some(initial));
        drop(app.update(Message::TogglePreview));
        assert_eq!(app.thumbs.len(), 0);
        drop(app.update(Message::Filter(2)));
        drop(app.update(Message::TogglePreview));
        assert_eq!(app.rows.len(), fixtures::IMAGES);
        assert!(app.thumbs.len() < fixtures::IMAGES);
        drop(app.update(Message::Resized(iced::Size::new(900., 1500.))));
        assert_eq!(app.thumbs.len(), fixtures::IMAGES);
        drop(app.update(Message::Move(19)));
        assert_eq!(
            app.detail.as_ref().unwrap().image_size,
            Some(fixtures::SIZE)
        );
        assert!(app.error.is_empty());
        let quick = App::with_path(path.clone(), true, false, true);
        assert_eq!(quick.thumbs.len(), fixtures::IMAGES);
        assert_eq!(db.count().unwrap(), 500);
        assert!(db.parts(&initial).unwrap() == original);
    }
    std::fs::remove_dir_all(dir).unwrap();
}
