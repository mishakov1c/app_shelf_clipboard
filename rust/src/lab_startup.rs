//! CB-001. Compiled out of the shipped host and UI; opt in only on hosted
//! Windows. Only fixed event names, timestamps and counts, never payloads.
use std::{io::Write, sync::OnceLock};

pub fn enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| {
        crate::lab_allowed() && std::env::var("APPSHELF_LAB_TIMING").as_deref() == Ok("CB001")
    })
}

// Common monotonic clock for the harness, host and UI on one machine.
pub fn micros() -> u64 {
    #[link(name = "kernel32")]
    extern "system" {
        fn QueryPerformanceCounter(ticks: *mut i64) -> i32;
        fn QueryPerformanceFrequency(hz: *mut i64) -> i32;
    }
    static HZ: OnceLock<i64> = OnceLock::new();
    let hz = HZ.get_or_init(|| {
        let mut hz = 0;
        assert_ne!(unsafe { QueryPerformanceFrequency(&mut hz) }, 0);
        hz
    });
    let mut ticks = 0;
    assert_ne!(unsafe { QueryPerformanceCounter(&mut ticks) }, 0);
    (ticks as u128 * 1_000_000 / *hz as u128) as u64
}

pub fn mark(stage: &'static str, count: usize) {
    if enabled() {
        let line = format!("CB001 {stage} {} {count}\n", micros());
        let _ = std::io::stderr().write_all(line.as_bytes());
    }
}

// Reproduce the old eager strategy in the lab only for a paired comparison
// on the same runner. The production binary never consults this variable.
pub fn eager() -> bool {
    enabled() && std::env::var("APPSHELF_LAB_TIMING_EAGER").as_deref() == Ok("1")
}

// Old all-rows startup for the paired lab comparison only.
pub fn legacy_list() -> bool {
    enabled() && std::env::var("APPSHELF_LAB_ALL_ROWS").as_deref() == Ok("1")
}
