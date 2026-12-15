# Developing Veloce

## Architecture

- `ui/window.rs` defines the Slint interface and references the SVG assets in `ui/`.
- `src/main.rs` maps UI events to player commands and updates the playhead. The 250 ms UI timer runs only during a Soloist session.
- `src/soloist.rs` owns the child process, discovers its loopback WebSocket port, parses playback events, and validates Spotify links. The worker keeps network waits off the UI thread.

## Tested environment

The Windows x64 alpha was built in PowerShell with Rust 1.100.1 (GNU), LLVM-MinGW 20261202 UCRT x64 and w64devkit 2.12.1 x64. Use the locked dependencies. The Windows GNU target uses Rust's self-contained runtime and the build script supplies LLD for the final link. The default GNU linker caused a startup crash in this environment.

To reproduce the project-local setup, place Rustup's home in `.tools/rustup`, Cargo's home in `.tools/cargo`, [LLVM-MinGW](https://github.com/mstorsjo/llvm-mingw/releases/tag/20261202) in `.tools/mingw` and [w64devkit](https://github.com/skeeto/w64devkit/releases/tag/v2.12.1) in `.tools/w64devkit`. Each compiler directory should contain its own `bin` subdirectory. These tools are build dependencies only.

Run `.\build.ps1` to build, run the four automated tests, and copy the interactive executable to the project root. In this setup, `.\build.ps1 -Smoke` produces a diagnostic executable in `target/release` that saves a setup screenshot to `.tools/setup.ppm` and exits after five seconds. Use a blank setup screen for captures. Never share screenshots with credentials.

## Resource comparison

Two release builds used the same Windows computer and 980 × 640 logical window size. The Spotify-only build also removes the source sidebar and stops polling when disconnected. These results compare the builds as a whole. They cannot isolate the audio decoder's memory cost.

| Measurement | With local files | Spotify only |
| --- | ---: | ---: |
| Executable | 18.09 MB | 14.82 MB |
| Idle working set, first three launches | 71.16, 67.46, 67.49 MB | 55.89, 56.03, 55.87 MB |
| Idle working set, alternating launches | 71.18, 57.18, 57.20 MB | 55.82, 55.80, 55.53 MB |
| Median private commit, alternating launches | 91.92 MB | 90.98 MB |

Samples were taken five seconds after launch with no Soloist process and no indexed library. Values are decimal MB. Working set includes shared resident pages. Private commit includes memory that may not be resident. The more consistent saving is the 3.27 MB smaller executable. Removing folder scans also avoids file I/O and retaining a library index.

**The combined working-set target of under 50 MB remains unmet.** Open one instance and run `.\measure.ps1 -Seconds 60` to sample Veloce and its Soloist child. Summing process working sets can count some shared pages twice. Record idle, paired and streaming results separately.

## Before a stable release

Test real Premium pairing, playback transfers, seek, stop, invalid keys, expired Soloist builds, and reconnect behavior. Measure long-running sessions and validate each supported OS before claiming compatibility. Keep keys and pairing data out of test fixtures and logs.
