# Developing Veloce

## Architecture

- `ui/window.rs` defines the Slint interface and references the SVG assets in `ui/`.
- `src/main.rs` maps UI events to player commands and updates the playhead. The 250 ms UI timer runs only during a Soloist session.
- `src/soloist.rs` owns the child process, discovers its loopback WebSocket port, parses playback events, and validates Spotify links. The worker keeps network waits off the UI thread.
- `src/tray.rs` hosts a Windows notification icon without initializing Slint. The foreground and tray modes share the same WebSocket client. Only the process that starts Soloist can stop it.
- `src/library.rs` handles Web API sign-in, token refresh, paged queries and parsing. `src/browser.rs` dispatches requests off the UI thread and publishes results on Slint's event loop.
- `ui/veloce.png` is the supplied original. Run `.\icons.ps1` on Windows to regenerate the checked-in 128 px app icon and multi-resolution ICO. Slint embeds the window icon. The Windows build script uses windres or rc.exe to embed the executable icon.

## Tested environment

The Windows x64 alpha was built in PowerShell with Rust 1.100.1 (GNU), LLVM-MinGW 20261202 UCRT x64 and w64devkit 2.12.1 x64. Use the locked dependencies. The Windows GNU target uses Rust's self-contained runtime and the build script supplies LLD for the final link. The default GNU linker caused a startup crash in this environment.

To reproduce the project-local setup, place Rustup's home in `.tools/rustup`, Cargo's home in `.tools/cargo`, [LLVM-MinGW](https://github.com/mstorsjo/llvm-mingw/releases/tag/20261202) in `.tools/mingw` and [w64devkit](https://github.com/skeeto/w64devkit/releases/tag/v2.12.1) in `.tools/w64devkit`. Each compiler directory should contain its own `bin` subdirectory. These tools are build dependencies only.

Run `.\build.ps1` to build, run the offline tests, and copy the interactive executable to the project root. In this setup, `.\build.ps1 -Smoke` produces a diagnostic executable in `target/release` that saves a setup screenshot to `.tools/setup.ppm` and exits after five seconds. Use a blank setup screen for captures. Never share screenshots with credentials.

## Alpha 1 resource comparison

Two release builds used the same Windows computer and 980 × 640 logical window size. The Spotify-only build also removes the source sidebar and stops polling when disconnected. These results compare the builds as a whole. They cannot isolate the audio decoder's memory cost.

| Measurement | With local files | Spotify only |
| --- | ---: | ---: |
| Executable | 18.09 MB | 14.82 MB |
| Idle working set, first three launches | 71.16, 67.46, 67.49 MB | 55.89, 56.03, 55.87 MB |
| Idle working set, alternating launches | 71.18, 57.18, 57.20 MB | 55.82, 55.80, 55.53 MB |
| Median private commit, alternating launches | 91.92 MB | 90.98 MB |

Samples were taken five seconds after launch with no Soloist process and no indexed library. Values are decimal MB. Working set includes shared resident pages. Private commit includes memory that may not be resident. The more consistent saving is the 3.27 MB smaller executable. Removing folder scans also avoids file I/O and retaining a library index.

**The combined working-set target of under 50 MB remains unmet.** Open one instance and run `.\measure.ps1 -Seconds 60` to sample Veloce and all its descendant processes. Summing process working sets can count some shared pages twice. Record idle, paired and streaming results separately.

## Alpha 2 verification

The Windows player was paired with Spotify Soloist 2.0.0. The Spotify desktop client initially showed High (160 kbps). After changing the **Veloce** device preference and waiting for a track change, Spotify reported **Lossless 16-bit FLAC, 44.1 kHz**. An opt-in Rust test verified authenticated, active playback using the running receiver's actual local WebSocket. No account details or song metadata are written by the test.

The live session used the preceding Windows launcher, so this measurement is a baseline, not an Alpha 2 playback benchmark. The revised meter observed **218.14 MB combined** across four processes in a short sample. The two Soloist processes alone used **98.53 MB**. The controller cannot enforce a combined 50 MB ceiling when the external receiver exceeds it by itself. Alpha 2 isolates the Windows file chooser in a temporary process to release shell extensions, uses a smaller window, and only keeps the current results page. Library requests temporarily start curl. No forced working-set trimming is used.

## Alpha 3 verification

The Windows x64 release connected to an already paired receiver through `Veloce-alpha3.exe --tray-check`. This eight-second diagnostic registers a tray icon, requires a logged-in WebSocket session and exits without sending playback commands. The same two Soloist processes remained running after both checks. A separate test checked that the background worker rejects malformed input through its anonymous pipe.

| Sample | Tray controller | Soloist processes | Console host | Combined working set |
| --- | ---: | ---: | ---: | ---: |
| First connection | 31.15 MB | 89.78 MB | ~8 MB | 128.96 MB |
| Repeat connection | 15.11 MB | 92.73 MB | ~8 MB | 115.86 MB |

These are short connection checks, not sustained streaming measurements. To reproduce them, start the diagnostic with `$p = Start-Process .\Veloce-alpha3.exe -ArgumentList '--tray-check' -PassThru` and immediately run `.\measure.ps1 -Seconds 5 -PlayerId $p.Id`. The selected process, the receiver recorded in Soloist's PID file and their descendants are counted. The separate foreground controller that originally launched the receiver is excluded. Omit `-PlayerId` to include every running Veloce instance.

Linux x86-64 and macOS Apple silicon passed local Rust cross-target checks with all targets and the smoke feature. Native runs, live Web API access and a fresh tray-owned session with a real key still need verification.

## Checks

- `cargo test --locked` covers PKCE, callback state, token refresh, paging, library parsing, playlist validation, playback state and a simulated WebSocket. The 13 default tests do not require a Spotify account.
- With an active paired device, run `cargo test --locked live_playback -- --ignored` on a compatible toolchain. This only observes playback. In the project-local GNU setup, use the test executable generated by `.\build.ps1` with `--ignored live_playback`.
- Run `cargo check --locked --target x86_64-unknown-linux-gnu --all-targets` and `cargo check --locked --target aarch64-apple-darwin --all-targets` after installing the targets. These checks compile Rust code and catch platform API and type errors. Native linking, system dialogs and playback still need tests on the respective operating systems.
- Run the diagnostic executable with `login` or `library` for additional screenshots using example data. Do not treat those screenshots as proof of a real Web API login.

## Before a stable release

Verify the Web API sign-in flow with a registered app, long listening sessions, transfers, seek, stop, expired builds and reconnection. Keep account data out of fixtures and logs.
