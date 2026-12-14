//! Deterministic synthetic profiles, independent of clipboard, user files and locale.
use clipboard_integrated_lab::storage::{digest, encode, now_ms, Limits, Part, Snapshot, Store};
use std::path::Path;

pub const SIZE: (u32, u32) = (1280, 720);
pub const IMAGES: usize = 20;

fn png(seed: u8) -> Vec<u8> {
    let (w, h) = SIZE;
    let mut data = vec![0; (w * h * 4) as usize];
    for (i, p) in data.chunks_exact_mut(4).enumerate() {
        let x = i % w as usize;
        let y = i / w as usize;
        p.copy_from_slice(&[x as u8, y as u8, seed, 255]);
    }
    let mut out = Vec::new();
    {
        let mut e = png::Encoder::new(&mut out, w, h);
        e.set_color(png::ColorType::Rgba);
        e.set_depth(png::BitDepth::Eight);
        e.set_compression(png::Compression::Fast);
        let mut writer = e.write_header().unwrap();
        writer.write_image_data(&data).unwrap();
    }
    out
}

pub fn prepare(path: &Path, rows: usize, mixed: bool) {
    assert!(!path.exists());
    assert!(matches!(rows, 0 | 500 | 5000) && (!mixed || rows > 0));
    // Let the real store create the schema. Batch older text inserts outside
    // the timed region (the ordinary writer commits each item separately).
    let mut store = Store::open(path, Limits::default()).unwrap();
    let old = rows.saturating_sub(100);
    let start = now_ms() - rows as i64;
    let text = |i| {
        let s = format!("{i:04} {}", "x".repeat(1800));
        let raw = s.encode_utf16().flat_map(u16::to_le_bytes).collect();
        (
            Snapshot {
                source: "synthetic.exe".into(),
                parts: vec![Part::new("unicode", raw)],
            },
            s,
        )
    };
    if old > 0 {
        let mut conn = rusqlite::Connection::open(path).unwrap();
        let tx = conn.transaction().unwrap();
        {
            let mut add = tx
                .prepare(
                    "INSERT INTO history(digest,source,captured,payload,bytes,summary,formats)
                 VALUES(?1,?2,?3,?4,?5,?6,1)",
                )
                .unwrap();
            for i in 0..old {
                let (clip, s) = text(i);
                let payload = encode(&clip).unwrap();
                add.execute(rusqlite::params![
                    &digest(&payload)[..],
                    clip.source,
                    start + i as i64,
                    &payload,
                    payload.len() as i64,
                    &s[..512]
                ])
                .unwrap();
            }
        }
        tx.commit().unwrap();
    }
    // Use normal saves for the entire visible page. Every fifth entry on a
    // mixed page is a distinct image, including the selected newest item.
    for i in old..rows {
        let rank = rows - i - 1;
        let clip = if mixed && rank % 5 == 0 {
            Snapshot {
                source: "synthetic.exe".into(),
                parts: vec![Part::new("png", png(rank as u8))],
            }
        } else {
            text(i).0
        };
        assert!(store.save(&clip, start + i as i64).unwrap());
    }
    assert_eq!(store.count().unwrap(), rows as i64);
}
