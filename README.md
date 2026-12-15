# Veloce

**v0.1.0-alpha.4 · Windows x64 pre-release**

A native Rust library browser and controller that runs Spotify Soloist on your computer. Veloce provides the interface and playback controls. Spotify's separate client handles pairing, streaming, and audio output.

[Download the Windows alpha](https://github.com/ak01a/Veloce/releases/tag/v0.1.0-alpha.4) · [Spotify Soloist documentation](https://developer.spotify.com/documentation/soloist)

![Veloce alpha setup screen](docs/setup.png)

## First play

1. Download `Veloce.exe` from the private release. The alpha is unsigned. Compare its SHA-256 with the hash in the release notes before running it.
2. With a Spotify Premium account, open [Spotify's Soloist page](https://developer.spotify.com/documentation/soloist), generate your personal Soloist API key, and download the Windows x64 build. Extract it first.
3. Open Veloce, choose the official `soloist.exe`, enter your key, and select **Start Soloist**. Veloce checks the filename only. Use the binary supplied by Spotify.
4. On the same network, play a song in Spotify and select **Veloce** from the Connect device list. Once paired, paste a Spotify track, album, playlist, or episode link into Veloce and press **Play**.

Veloce accepts Spotify URIs and standard `open.spotify.com` links, including localized links. The player offers play, pause, skip, seek, and volume controls. Available actions depend on Spotify's current playback state.

## Remember setup on Windows

Before starting a **new** session, check **Remember my key on this PC** to reuse your Soloist key, player path and choice of foreground or tray mode. This is off by default. Veloce saves the setup only after Soloist opens its local control connection. It does not import a key from an older running instance.

On the next launch, Veloce connects to a running receiver first. Otherwise it unlocks the saved setup for your Windows user, checks the executable against its original SHA-256 and starts the selected mode. Opening Veloce does not automatically start a song or register a Windows login task. After a Soloist update, choose the new official executable and re-enter your key.

Choose **Forget setup** on the Player screen to remove the encrypted record without interrupting playback. In tray mode, choose **Open Veloce** first. Run `Veloce.exe --setup` to skip automatic startup once. Forgetting does not revoke a key or clear Spotify's pairing data. Linux and macOS use session-only keys.

## Windows tray mode

For a fresh session, select the official player and enter your Soloist key. Choose **Start in tray** instead of **Start Soloist**. Once the local WebSocket is ready, the window closes and the tray icon remains. Click the icon for play/pause, previous, next, **Open Veloce**, or **Stop Soloist and exit**. The icon may be in the Windows notification overflow.

Reopening Veloce automatically attaches to the local receiver. **Disconnect** closes only that controller connection. The original owner still controls the receiver lifetime. A window started with **Start Soloist** must stay open while it owns playback. To switch from a window-owned session to tray ownership, stop it when convenient, then start a fresh session with **Start in tray**. This avoids silently restarting an active player.

You can also run `Veloce.exe --tray` to add controls to an existing receiver. This mode does not transfer ownership. A signed-in library session stays in the window process and ends when the window exits.

## Library, search and playlists

**Your library** is optional. It uses Spotify Web API authorization independently of the Soloist key. You can browse without starting playback.

1. In the [Spotify developer dashboard](https://developer.spotify.com/dashboard), create or select a Web API app. Register the exact redirect URI `http://127.0.0.1:43871/callback`.
2. Open **Your library**, paste the app's client ID (never its secret), then select **Sign in**. Approve read access in Spotify's browser page. Keep Veloce open until it finishes. Use **Cancel** to stop waiting and retry.
3. Choose **Liked**, **Albums** or **Playlists**. Select **Open** next to a playlist for its tracks. Use **Search** for tracks, albums and playlists. Select **Play** to send a result to the paired Soloist device.
4. Use **Sign out** to discard the in-memory Web API session. Soloist pairing remains separate.

The Web API worker uses [Authorization Code with PKCE](https://developer.spotify.com/documentation/web-api/tutorials/code-pkce-flow), a loopback callback, and the machine's curl executable for HTTPS. Tokens are passed via stdin and kept out of command-line arguments. The client requests `user-library-read`, `playlist-read-private` and `playlist-read-collaborative`. Only one page of search results or library metadata is retained. Playlist editing is outside this read-only release. Spotify may restrict specific playlists or apps. See [Get Playlist Items](https://developer.spotify.com/documentation/web-api/reference/get-playlists-items).

![Playlist browser preview with example data](docs/library.png)

## Checking lossless playback

In the Spotify desktop app, open **Connect → Veloce → Change quality settings**. Select **Lossless** for Veloce and wait for the next track. Reopen **Connect → Veloce** to see the current **File quality**. Automatic excluded lossless in the tested session. Availability depends on the account and recording. Lossless can use up to 1 GB per hour.

When Alpha 4 starts Soloist, it reads diagnostic output in memory and matches the stream to the current track URI. The player bar shows a codec and sample rate or bitrate during active playback. If you used **Start in tray**, open the tray menu to see the format. A second window attached to a running receiver has no access to its original diagnostic pipes. Missing or unrecognized information leaves the indicator blank. A blank indicator does not establish whether audio is lossy.

![Player with simulated FLAC data](docs/quality.png)

The preview uses example data. The indicator does not estimate bit depth, report your sound card's output format or guarantee bit-perfect playback.

## Alpha limits

- Windows x64 is the runtime-tested platform. Cross-target checks are separate from native playback testing.
- Live Spotify Connect playback was verified on Windows. Spotify displayed Lossless 16-bit FLAC at 44.1 kHz for the Veloce receiver. The [Soloist WebSocket API](https://developer.spotify.com/documentation/soloist/reference/websocket-api) does not expose that format. Veloce does not claim bit-perfect output.
- Sign-in, saved library data and search have automated coverage using fixtures. A successful Web API session requires a separate Spotify app registration.
- No local file player or streaming fallback. Spotify Soloist is downloaded separately. The combined 50 MB RAM target remains unmet.
- If pairing fails, check that both devices are on the same network and using the same account. Spotify's Soloist builds expire after 90 days. Replace expired builds with a fresh official download.

## Privacy and lifecycle

Windows uses current-user DPAPI to encrypt the optional setup record under the Veloce data directory. Software running as the same user may be able to decrypt it. Veloce does not write raw diagnostic output to disk. Attaching to an existing session requires no key. Veloce passes the key to Soloist via its command line, which may be visible to other local processes. Do not share your key, process listings, or pairing data. The control socket uses a dynamically assigned loopback port without authentication. Never expose or forward it.

**Stop Soloist** ends the managed player. Closing the window that started a foreground session also stops it. A tray-owned player continues until you stop it through its tray menu. Soloist may retain pairing data and a disk cache under the Veloce user data directory. The 100 MB cache setting limits disk use, not RAM. Stopping playback does not revoke pairing.

## Build and test

Use a current stable Rust toolchain with a native C linker. On Windows, the standard MSVC toolchain requires Visual Studio C++ Build Tools and the Windows SDK.

```powershell
cargo build --release --locked
cargo test --release --locked
```

Linux requires a desktop with Zenity or KDialog for file selection, xdg-open and curl. macOS uses osascript, open and curl. On Windows, use the system curl.exe.

For the original Windows GNU development environment, use `.\build.ps1`. It selects the project-local tools when installed and copies a successful build to `Veloce.exe`. The development tools are excluded from Git. See [development notes](DEVELOPMENT.md) for the tested versions and measurements.

Veloce is an independent project. It is not affiliated with or endorsed by Spotify.
