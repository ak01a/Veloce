# Veloce

**v0.1.0-alpha.1 · Windows x64 pre-release**

A native Rust controller that runs Spotify Soloist on your computer. Veloce provides the interface and playback controls. Spotify's separate client handles pairing, streaming, and audio output.

[Download the Windows alpha](https://github.com/ak01a/Veloce/releases/tag/v0.1.0-alpha.1) · [Spotify Soloist documentation](https://developer.spotify.com/documentation/soloist)

![Veloce alpha setup screen](docs/setup.png)

## First play

1. Download `Veloce.exe` from the private release. The alpha is unsigned. Compare its SHA-256 with the hash in the release notes before running it.
2. With a Spotify Premium account, open [Spotify's Soloist page](https://developer.spotify.com/documentation/soloist), generate your personal Soloist API key, and download the Windows x64 build. Extract it first.
3. Open Veloce, choose the official `soloist.exe`, enter your key, and select **Start Soloist**. Veloce checks the filename only. Use the binary supplied by Spotify.
4. On the same network, play a song in Spotify and select **Veloce** from the Connect device list. Once paired, paste a Spotify track, album, playlist, or episode link into Veloce and press **Play**.

Veloce accepts Spotify URIs and standard `open.spotify.com` links, including localized links. The player offers play, pause, skip, seek, and volume controls. Available actions depend on Spotify's current playback state.

## Alpha limits

- Only Windows x64 has been built and smoke-tested. Linux and macOS remain unverified.
- Automated tests cover link parsing, playback state, and a simulated local WebSocket session. Real Premium pairing and delivered audio quality have not been verified.
- The [Soloist API](https://developer.spotify.com/documentation/soloist/reference/websocket-api) does not expose the delivered codec. Veloce does not force or certify lossless playback.
- No Spotify library browser, local file player, or built-in streaming fallback. Soloist is required for playback and is downloaded separately.
- If pairing fails, check that both devices are on the same network and using the same account. Spotify's Soloist builds expire after 90 days. Replace expired builds with a fresh official download.

## Privacy and lifecycle

The key is entered for each launch. Veloce passes it to Soloist via its command line, which may be visible to other local processes. Do not share your key, process listings, or pairing data. The control socket uses a dynamically assigned loopback port without authentication. Never expose or forward it.

**Stop Soloist** ends the managed player. Closing Veloce normally also stops it. Soloist may retain pairing data and a disk cache under the Veloce user data directory. The 100 MB cache setting limits disk use, not RAM. Stopping playback does not revoke pairing.

## Build and test

Use a current stable Rust toolchain with a native C linker. On Windows, the standard MSVC toolchain requires Visual Studio C++ Build Tools and the Windows SDK.

```powershell
cargo build --release --locked
cargo test --release --locked
```

For the original Windows GNU development environment, use `.\build.ps1`. It selects the project-local tools when installed and copies a successful build to `Veloce.exe`. The development tools are excluded from Git. See [development notes](DEVELOPMENT.md) for the tested versions and measurements.

Veloce is an independent project. It is not affiliated with or endorsed by Spotify.
