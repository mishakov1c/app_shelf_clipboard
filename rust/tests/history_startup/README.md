# CB-001: Windows history startup

The ordinary Windows workflow builds the **lab** host and UI. Its UI tests
prepare the profiles and exercise the real scroll/selection handlers. Then
MeasureIntegrated.ps1 -ManagerOnly runs the paired benchmark in the existing
WinForms STA stand after manager acceptance. This is not a release command.
There are no new production IPC methods, application settings, log files or
timers. The opt-in markers and this test are excluded from candidate builds.

* Each profile is created under RUNNER_TEMP on a GitHub-hosted Windows runner.
  The lab host checks that recording is off. No clipboard payload is requested.
* Five cases: 0 rows; 500 and 5000 text rows; and both sizes with 20 distinct
  1280×720 RGBA PNGs among the latest 100 rows (including the selected row).
  The remaining text is 1805 UTF-16 units per row. Profiling starts after
  setup, with no attempt to flush the OS file cache.
* Assert that the indicator's command is `open`, use its actual framed
  invoke, and check row and format counts, thumbnail count, selected preview
  (native pixel count for images), Iced acknowledgement and visible, responsive
  window belonging to the reported PID. Invoke again without closing and verify
  the same PID and HWND. Close only that window, verify its process exits, and
  repeat five times. First launch per profile is not a cold OS boot.
* The paired test uses separate byte-identical profiles on the same runner.
  It alternates the order of eager, viewport (1.0.0) and startup (first page
  plus selected PNG reuse) for the indicator,
  checks exact initial counts, and separately scrolls through every thumbnail
  and compares the pixels with eager decoding. decoded_count is a count;
  deferred is a flag for an early IPC reply during a slow launch.
* The same hosts then register Ctrl+Shift+H one at a time for viewport and
  startup. Each shortcut starts a fresh UI or reactivates the existing window.
  The first shortcut is measured after indicator tests on that host. For these
  samples the start is the test writer sending the chord. Compare window_ack_at
  and iced_ack_at. Selected PNG preparation can now happen during thumbnail
  setup, so consider thumbs and selected together.
* Filter the Windows manager log for CB001. first_us is the first launch;
  reopen_median5_us is the per-metric median of the five fresh UI processes
  for the same running host. reactivate is a separate invoke while already
  open. Times are microseconds from Windows QueryPerformanceCounter. No tight
  time budget is asserted on shared hosts.
* Fields ending in _at are offsets from starting the framed request. visible_at
  is first observation by the existing host activation loop (25 ms polling);
  the window need not be foreground. redraw_at is the first Iced redraw event
  after draw, not proof of compositor/display presentation. iced_ack_at is when
  the Iced update loop handles that event. window_ack_at additionally waits for
  host response, marker parsing and successful WM_NULL; it is an upper bound.
  page_at is completion of initial app-state preparation; view_at marks the
  first Iced view call. Other fields are intervals, not
  independent addends (e.g. spawn_call overlaps spawn_to_main); ipc_in and
  ipc_out include framing and scheduling. Local device latency, the AppShelf
  click before invoke, actual screen presentation and RDP remain unmeasured.
