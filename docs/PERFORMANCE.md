# Performance Notes — Kordexa v0.1.0 (Historical Baseline)

All numbers below were measured from the final v0.1.0 artifacts in this checkout on
2026-12-21 and are retained as a historical baseline. They are real measurements from a single
Linux environment, not estimates or cross-platform benchmarks; v0.3.0 artifact sizes differ.
Windows runtime performance was not measured because no Windows environment was available.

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
- Terminal output is bounded and delivered as events without storing scrollback in React state;
  hidden tab panes stay mounted without re-rendering on output.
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
