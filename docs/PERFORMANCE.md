# Performance Notes — Kordexa v0.1.0 (Historical Baseline)

All numbers below were measured from the final v0.1.0 artifacts in this checkout on
2026-12-21 and are retained as a historical baseline. They are real measurements from a single
Linux environment, not estimates or cross-platform benchmarks; v0.4.0 artifact sizes above differ.
Windows runtime performance was not measured because no Windows environment was available.

## v0.4.0 bounded-work and size update (2026-12-24)

Measured in the same Debian 13 environment from the v0.4.0 build outputs:

| Item | v0.4.0 measured value |
| --- | ---: |
| Release binary (`src-tauri/target/release/kordexa`) | 26,984,920 bytes (~25.7 MiB) |
| Signed Linux `.deb` (`Kordexa_0.4.0_amd64.deb`) | 8,728,302 bytes (~8.32 MiB) |
| Signed Linux `.rpm` (`Kordexa-0.4.0-1.x86_64.rpm`) | 8,733,119 bytes (~8.33 MiB) |
| Updater signatures (`.deb.sig` / `.rpm.sig`) | 432 / 436 bytes |
| Frontend production `dist/` total | 936,811 bytes (~915 KiB, including branding assets) |
| Frontend JS bundle | 820,289 bytes (~801 KiB raw; Vite still warns it exceeds 500 kB) |
| Frontend CSS bundle | 63,579 bytes (~62 KiB raw) |
| Headless smoke check | `.deb` payload binary launched under Xvfb with fresh XDG directories; top-level `Kordexa` window appeared, process produced 0 stdout/stderr bytes and created `kordexa.db` (4,096 bytes + WAL 226,632 bytes + SHM 32,768 bytes) |

Runtime timing/RSS was not re-benchmarked across three runs for v0.4.0; the v0.1.0 startup/RSS
table below remains a historical baseline and must not be quoted as a v0.4.0 regression result.
Windows native runtime measurements remain unavailable.

Bounded-work limits implemented and covered by Rust tests in v0.4.0:

- Per-terminal command queue: 256 queued commands (`try_send`; full queue returns a conflict
  error instead of blocking or unbounded growth).
- Pending terminal write backpressure: when `pending_write` reaches 2 MiB the connection stops
  draining the command queue until the socket drains; the bounded 256-command queue then returns
  explicit conflict errors. A single accepted input is capped at 1 MiB, so pending writes can
  exceed the 2 MiB drain threshold by at most that one already-accepted command.
- Output event batching: at most 8 KiB per emitted output batch, with a 20 ms timer flush and
  manual threshold flush so small chunks are not lost or emitted one-byte-per-event.
- Retained terminal output: 1 MiB circular/bounded buffer per session; native search inspects
  this buffer only, query capped at 256 characters and results capped at 200 (caller may request
  fewer), with no full-history transfer.
- Semantic highlighting: viewport-only decorations capped at 600 per refresh, with markers and
  decorations disposed on refresh/theme/font changes/unmount; no terminal buffer mutation.
- Updater: release notes capped at 16,000 characters, progress events emitted at most every 128 KiB
  of downloaded data (plus completion), 25 s check timeout and 600 s download timeout.

## Measurement environment

| Item | Value |
| --- | --- |
| OS | Debian GNU/Linux 13 (trixie), kernel `6.12.122+deb13-amd64` |
| CPU / RAM | 11th Gen Intel Core i5-11300H (8 logical CPUs), 15 GiB RAM |
| Toolchain | Node 26.15.1 / npm 11.21.3, Rust 1.100.1 / Cargo 1.100.1 |
| Display for runtime checks | Xvfb 1280×800×24 under `xvfb-run`, `GDK_BACKEND=x11`, `WEBKIT_DISABLE_COMPOSITING_MODE=1`, `WEBKIT_DISABLE_DMABUF_RENDERER=1` |
| Binary tested | `/usr/bin/kordexa` extracted from `Kordexa_0.1.0_amd64.deb` |
| Data directory | Fresh isolated `XDG_DATA_HOME` per run |

Hardware/GPU acceleration, Wayland and a real desktop compositor were not exercised; WebKitGTK
memory/startup on a normal desktop may differ.

## Artifact and bundle sizes

| Artifact | Size |
| --- | ---: |
| Linux release executable (`target/release/kordexa`) | 19,570,368 bytes (~18.7 MiB) |
| Bundled `/usr/bin/kordexa` | 19,570,368 bytes |
| Linux `.deb` (`artifacts/Kordexa_0.1.0_amd64.deb`) | 6,249,868 bytes (~5.96 MiB) |
| Windows release executable (`kordexa.exe`, cross-built) | 13,295,616 bytes (~12.7 MiB) |
| Windows NSIS installer (`artifacts/Kordexa-Setup-x64.exe`, cross-built) | 3,669,319 bytes (~3.50 MiB) |
| Frontend `dist/` total | 846,434 bytes (~827 KiB) |
| Frontend JS / CSS bundles | 745,908 bytes / 47,583 bytes |
| Tauri asset helper `libgsttauriasset.so` | 194,696 bytes |
| Icons set (`src-tauri/icons`) | 100,157 bytes (~98 KiB) |

The installer sizes are dominated by compressed application binaries and WebKit/NSIS helper
payloads, not media assets. The frontend bundle is a single chunk; Vite notes it exceeds 500 kB
(minified), which is acceptable for a locally bundled xterm.js/React desktop app but could be
code-split later.

## Linux startup, idle resource use and first-run database

Measured on the bundled `.deb` binary with three fresh isolated data directories. Startup time
is wall-clock time from process spawn until the `Kordexa` top-level window appears in
`xwininfo -root -tree` (20 ms poll interval, headless Xvfb).

| Run | Window visible (ms) | RSS after 3 s | Threads | Output |
| --- | ---: | ---: | ---: | --- |
| 1 | 100 | 177,088 KiB (~173 MiB) | 23 | stdout 0 bytes, stderr 0 bytes |
| 2 | 98 | 176,928 KiB (~173 MiB) | 23 | stdout 0 bytes, stderr 0 bytes |
| 3 | 99 | 177,132 KiB (~173 MiB) | 23 | stdout 0 bytes, stderr 0 bytes |

- Over a 3-second idle sampling window after launch, CPU usage measured 0.00% of one core in
  two runs and 0.33% in one run (a single scheduler tick; process utime+stime delta via
  `/proc/<pid>/stat`).
- A fresh launch created `org.kordexa.desktop/kordexa.db` (4,096 bytes base file plus
  226,632-byte WAL and 32,768-byte shared-memory file) in the isolated app-data directory;
  `PRAGMA integrity_check` returned `ok` with 12 tables and 4 applied migrations.
- RSS is dominated by WebKitGTK/GTK and their headless Mesa software-rendering buffers under
  Xvfb; the Rust backend, React UI and SQLite schema are small in comparison. This is not a
  claim that the desktop process uses only a few megabytes.

## Windows measurements

**Not measured.** The NSIS installer and `kordexa.exe` were cross-built and structurally
inspected (`file`, `7z`) on Linux, but no Windows host/Wine runtime was available to launch the
application, measure startup/RSS or verify the installed footprint. Re-measure on Windows before
quoting Windows performance numbers.

## Low-resource design choices preserved

- Single native window, no additional bundled browser runtime beyond the OS webview: Windows uses the system WebView2 runtime; Linux uses the distribution's WebKitGTK 4.1; Tauri/Rust keeps the shell lightweight.
- No background daemon, telemetry or network polling at idle.
- SQLite runs in-process with one mutex-guarded connection, WAL mode and a 5 s busy timeout;
  there is no external database service.
- Terminal output is bounded and delivered in batches as events without storing scrollback in
  React state; input queues/writes are bounded with backpressure; hidden tab panes stay mounted
  without re-rendering on output. v0.4.0 adds native bounded search and bounded viewport semantic
  decorations.
- xterm.js and its addons plus React are the only runtime frontend libraries; frontend
  dependencies are locked and minimal.
- Release profile is optimized; `.deb` and NSIS use standard compression (gzip 6 default / LZMA
  for NSIS).
- Credential lookup is on-demand through the OS keyring; no secrets are cached in SQLite or
  browser storage.

## Reproducing Linux measurements

```bash
# 1. Install the built package into an isolated root (or a test VM) and launch with fresh XDG dirs.
# 2. Time window visibility under Xvfb, e.g. with GDK_BACKEND=x11:
xvfb-run -a -s "-screen 0 1280x800x24" bash -c '
  export GDK_BACKEND=x11 WEBKIT_DISABLE_COMPOSITING_MODE=1 WEBKIT_DISABLE_DMABUF_RENDERER=1
  export XDG_DATA_HOME=/tmp/kordexa-perf-data
  start=$(date +%s%N)
  /usr/bin/kordexa & pid=$!
  until xwininfo -root -tree 2>/dev/null | grep -q "\"Kordexa\""; do sleep 0.02; done
  echo $(( ($(date +%s%N) - start) / 1000000 )) ms
  ps -o rss=,nlwp= -p "$pid"
  kill "$pid"
'
```

Measurements should be repeated on real Wayland/X11 desktops and on Windows before making
platform-specific performance claims.
