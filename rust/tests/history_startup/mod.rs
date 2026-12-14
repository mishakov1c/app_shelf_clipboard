//! End-to-end lab only. Runs under the existing Windows UI test command,
//! immediately after CI has built both release-mode lab executables.
mod fixtures;

use clipboard_integrated_lab::{lab_allowed, lab_startup::micros, storage::now_ms};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    io::{BufRead, BufReader, Read, Write},
    path::Path,
    process::{Child, Command, Stdio},
    sync::mpsc::{channel, Receiver},
    thread,
    time::{Duration, Instant},
};

const LIMIT: Duration = Duration::from_secs(15);
type Marks = BTreeMap<String, (u64, usize)>;
type Sample = BTreeMap<&'static str, u64>;

struct Host {
    child: Child,
    replies: Receiver<Value>,
    marks: Receiver<(String, u64, usize)>,
    sequence: u32,
}

impl Host {
    fn start(dir: &Path) -> Self {
        let exe = std::env::current_exe().unwrap();
        let host = exe
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .join("clipboard_integrated_host.exe");
        let mut child = Command::new(host)
            .env("APPSHELF_LAB_TIMING", "CB001")
            .env("APPSHELF_LAB_OWNER", std::process::id().to_string())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut pipe = child.stdout.take().unwrap();
        let (tx, replies) = channel();
        thread::spawn(move || {
            let mut size = [0; 4];
            while pipe.read_exact(&mut size).is_ok() {
                let bytes = u32::from_le_bytes(size) as usize;
                if !(1..=65536).contains(&bytes) {
                    break;
                }
                let mut payload = vec![0; bytes];
                if pipe.read_exact(&mut payload).is_err() {
                    break;
                }
                let Ok(reply) = serde_json::from_slice::<Value>(&payload) else {
                    break;
                };
                if tx.send(reply).is_err() {
                    break;
                }
            }
        });
        let log = BufReader::new(child.stderr.take().unwrap());
        let (tx, marks) = channel();
        thread::spawn(move || {
            for line in log.lines().map_while(Result::ok) {
                let Some(line) = line.strip_prefix("CB001 ") else {
                    continue;
                };
                let mut fields = line.split_ascii_whitespace();
                let Some(name) = fields.next() else {
                    continue;
                };
                let Some(at) = fields.next().and_then(|s| s.parse::<u64>().ok()) else {
                    continue;
                };
                let Some(n) = fields.next().and_then(|s| s.parse::<usize>().ok()) else {
                    continue;
                };
                if tx.send((name.to_owned(), at, n)).is_err() {
                    break;
                }
            }
        });
        let mut this = Host {
            child,
            replies,
            marks,
            sequence: 0,
        };
        this.call(
            json!({"method":"hello","pluginId":"mishakov1c.clipboard.icedlab",
            "pluginVersion":"0.0.1","locale":"en-US","dataDirectory":dir}),
        );
        this.call(json!({"method":"startBackground"}));
        // In the lab build startBackground does not enable recording. Never
        // ask it to register a clipboard listener, capture, or restore.
        assert_eq!(
            this.call(json!({"method":"labStatus"})).0["recording"],
            false
        );
        assert_eq!(
            this.call(json!({"method":"getWidgets"})).0["widgets"][0]["elements"][1]["commandId"],
            "open"
        );
        this
    }

    fn call(&mut self, mut req: Value) -> (Value, u64, u64) {
        self.sequence += 1;
        req["id"] = json!(self.sequence);
        req["apiVersion"] = json!(1);
        let payload = serde_json::to_vec(&req).unwrap();
        let pipe = self.child.stdin.as_mut().unwrap();
        let start = micros();
        pipe.write_all(&(payload.len() as u32).to_le_bytes())
            .unwrap();
        pipe.write_all(&payload).unwrap();
        pipe.flush().unwrap();
        let reply = self
            .replies
            .recv_timeout(LIMIT)
            .expect("host IPC timeout or closed");
        let end = micros();
        assert_eq!(reply["id"], self.sequence);
        assert_eq!(reply["apiVersion"], 1);
        assert_eq!(reply["ok"], true);
        (reply, start, end)
    }

    fn events(&self, required: &[&str]) -> Marks {
        let mut marks = Marks::new();
        let end = Instant::now() + LIMIT;
        while !required.iter().all(|s| marks.contains_key(*s)) {
            let Ok((name, at, n)) = self
                .marks
                .recv_timeout(end.saturating_duration_since(Instant::now()))
            else {
                panic!("startup markers incomplete; received: {:?}", marks.keys());
            };
            assert!(
                marks.insert(name, (at, n)).is_none(),
                "unexpected duplicate startup event"
            );
        }
        marks
    }

    fn open(&mut self, n: usize, mixed: bool) -> Sample {
        let (reply, start, reply_at) = self.call(json!({"method":"invoke","commandId":"open"}));
        let pid = reply["uiPid"].as_u64().unwrap() as u32;
        assert_ne!(pid, 0);
        let m = self.events(&["active", "interactive", "thumbs"]);
        let t = |stage: &str| m[stage].0;
        assert_eq!(m["rows"].1, n);
        assert_eq!(m["headers"].1, n.min(super::PAGE));
        assert_eq!(m["page"].1, n.min(super::PAGE));
        assert_eq!(m["thumbs"].1, if mixed { fixtures::IMAGES } else { 0 });
        assert_eq!(
            m["selected"].1,
            if mixed {
                (fixtures::SIZE.0 * fixtures::SIZE.1) as usize
            } else {
                usize::from(n != 0)
            }
        );
        assert_eq!(m["interactive"].1, 1);
        let window = responsive_window(pid, n);
        let confirmed = micros();

        let (again, begin, end) = self.call(json!({"method":"invoke","commandId":"open"}));
        assert_eq!(again["uiPid"], pid);
        let repeat = self.events(&["active"]);
        assert!(repeat.contains_key("visible"));
        assert!(!repeat.contains_key("spawn"));
        assert_eq!(responsive_window(pid, n), window);
        // Only target the visible window whose PID and synthetic title matched.
        assert_ne!(unsafe { PostMessageW(window, 0x10, 0, 0) }, 0);
        let closing = Instant::now();
        while self.call(json!({"method":"labStatus"})).0["historyPid"] != 0 {
            assert!(closing.elapsed() < LIMIT, "UI failed to exit on close");
            thread::sleep(Duration::from_millis(10));
        }
        Sample::from([
            ("ipc_in", t("dispatch") - start),
            ("ipc_out", reply_at - t("active")),
            ("spawn_call", t("spawned") - t("spawn")),
            ("spawn_to_main", t("main") - t("spawn")),
            ("before_iced", t("iced") - t("main")),
            ("iced_to_init", t("init") - t("iced")),
            ("sqlite_watch", t("watched") - t("watch")),
            ("list", t("rows") - t("watched")),
            ("headers", t("headers") - t("rows")),
            ("thumbs", t("thumbs") - t("headers")),
            ("selected", t("selected") - t("thumbs")),
            ("page_at", t("page") - start),
            ("page_to_redraw", t("redraw") - t("page")),
            ("redraw_at", t("redraw") - start),
            ("iced_ack_at", t("interactive") - start),
            ("visible_at", t("visible") - start),
            ("activation_at", t("active") - start),
            ("reply_at", reply_at - start),
            ("window_ack_at", confirmed - start),
            ("reactivate", end - begin),
        ])
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        drop(self.child.stdin.take());
        let end = Instant::now() + LIMIT;
        while Instant::now() < end {
            if let Ok(Some(_)) = self.child.try_wait() {
                return;
            }
            thread::sleep(Duration::from_millis(10));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[link(name = "user32")]
extern "system" {
    fn FindWindowW(class: *const u16, title: *const u16) -> isize;
    fn IsWindowVisible(h: isize) -> i32;
    fn IsIconic(h: isize) -> i32;
    fn GetWindowThreadProcessId(h: isize, pid: *mut u32) -> u32;
    fn SendMessageTimeoutW(
        h: isize,
        msg: u32,
        w: usize,
        l: isize,
        flags: u32,
        timeout: u32,
        result: *mut usize,
    ) -> isize;
    fn PostMessageW(h: isize, msg: u32, w: usize, l: isize) -> i32;
}

fn responsive_window(pid: u32, n: usize) -> isize {
    let title: Vec<u16> = format!("AppShelf — Clipboard ({n})")
        .encode_utf16()
        .chain(Some(0))
        .collect();
    unsafe {
        let hwnd = FindWindowW(std::ptr::null(), title.as_ptr());
        let mut owner = 0;
        assert_ne!(hwnd, 0);
        assert_ne!(GetWindowThreadProcessId(hwnd, &mut owner), 0);
        assert_eq!(owner, pid);
        assert_ne!(IsWindowVisible(hwnd), 0);
        assert_eq!(IsIconic(hwnd), 0);
        let mut answer = 0;
        assert_ne!(SendMessageTimeoutW(hwnd, 0, 0, 0, 3, 2000, &mut answer), 0);
        hwnd
    }
}

#[test]
fn history_opens_from_indicator_and_closes_between_samples() {
    assert!(lab_allowed(), "hosted Windows lab required");
    let temp = std::env::var_os("RUNNER_TEMP").unwrap();
    for (rows, mixed) in [
        (0, false),
        (500, false),
        (500, true),
        (5000, false),
        (5000, true),
    ] {
        let dir = Path::new(&temp).join(format!(
            "cb001-{}-{}-{rows}-{mixed}",
            std::process::id(),
            now_ms()
        ));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("lab-history.sqlite");
        assert!(clipboard_integrated_lab::lab_data_path(&path));
        fixtures::prepare(&path, rows, mixed);
        let mut host = Host::start(&dir);
        let first = host.open(rows, mixed);
        let images = if mixed { fixtures::IMAGES } else { 0 };
        println!("CB001 rows={rows} images={images} first_us {first:?}");
        let mut repeated: Vec<_> = (0..5).map(|_| host.open(rows, mixed)).collect();
        let median: Sample = first
            .keys()
            .map(|&name| {
                repeated.sort_by_key(|s| s[name]);
                (name, repeated[2][name])
            })
            .collect();
        println!("CB001 rows={rows} images={images} reopen_median5_us {median:?}");
        host.call(json!({"method":"shutdown"}));
        let end = Instant::now() + LIMIT;
        loop {
            if let Some(status) = host.child.try_wait().unwrap() {
                assert!(status.success());
                break;
            }
            assert!(Instant::now() < end, "host shutdown timeout");
            thread::sleep(Duration::from_millis(10));
        }
        drop(host);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
