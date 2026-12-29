# gd-recomp

Geometry Dash 2.2091 (Mark's own copy) recompiled from its machine code: a Mac app and a private browser version.
- Mac: open `build/GDR.app`, or build it with `tools/build-mac`. It never touches the Steam version's saves.
- Browser on macOS: `tools/build-web`, then `tools/web-serve` and http://localhost:8765. The private site uses `tools/site`.
- Linux: build and run the local WebAssembly edition below. Linux does not use or produce `GDR.app`.

## Local Linux edition

You need Python 3, zsh, Ninja, Rust with `rust-src`, and an activated Emscripten SDK. Use a current Firefox or Chromium with WebGL 2 and shared WebAssembly memory. The initial ARM64 input preparation (`tools/modules`) still needs the Mac checkout; it prepares the Mach-O support libraries. The Rust lifter itself and the WebAssembly build run on Linux. Keep `work/geode/GeometryDash.bro` and `work/geode/Cocos2d.bro` alongside the prepared inputs so the runtime can resolve named functions. If the disassembly is supplied compressed, unpack `work/dis.txt.gz` to `work/dis.txt` before running the lifter.

1. From your own working Mac checkout, privately copy `build/gen/` and your game’s `Resources/` to your own Linux machine. Alternatively, copy the already-prepared `work/` input files and run `cargo run --release --locked --bin gd-lifter` on Linux to regenerate `build/gen/`. Do not commit generated code, original game files, or resources. For the original visuals, keep all default-size, `@2x`, and medium textures from the working asset bundle. A reduced bundle falls back to simple generated effects for three known missing textures and to available default icon atlases for missing cosmetics; it never substitutes a level or music.
2. In your Linux checkout, run:

   ```sh
   rustup component add rust-src
   source /path/to/emsdk/emsdk_env.sh
   GD_RESOURCES=/absolute/path/to/Resources tools/run-linux --build
   ```

3. Open http://127.0.0.1:8765 in Firefox or Chromium. The launcher binds to your own computer only and serves the headers needed for WebAssembly threads. Later runs can use `tools/run-linux` without rebuilding.

For a compiler and packaging check without any game files, run `tools/test-linux-build` with the same build tools plus Node.js. It compiles the browser runtime against a small synthetic program; it does not measure gameplay.

### Play in the browser

Open **Settings** at the upper left to choose Fast (240p), Balanced, Sharp, Auto, or Native. The panel shows the current render target. Auto starts at 480p on low-power devices and 720p on phones, and can remember a lower cap for the next launch if graphics are consistently slow. Graphics and volume settings apply live and persist in this browser without changing saved game data. Opening the panel releases held inputs and pauses the game. Use **Enter fullscreen** if supported; automatic fullscreen on touch is opt-in. Keyboard, mouse click, and touch controls still work in-game.

The loader distinguishes downloading and starting the game. If startup fails, the **Reload game** action is explicit; random input doesn't reload the page. Startup reads can overlap when a network round trip to the host is slow, with the larger game data deferred until the Wasm transfer completes. Data-saving connections skip this. Use `?prefetch` and `?noprefetch` for like-for-like comparisons.

### Firefox and Chromium checks

With Node.js, install Playwright locally (`npm install --no-save --package-lock=false playwright`) and its browser builds (`npx playwright install chromium firefox`). Then run:

```sh
# Browser integration only. No game files needed.
GD_LOOPS=8 node tools/web-cross-browser.mjs --fixture

# In a second terminal while your real local build is running:
GD_DEVICE=light GD_LOOPS=12 GD_SECONDS=60 GD_WARMUP=8 GD_INTERACT=1 node tools/web-cross-browser.mjs

# Warm-loop scene transitions across all 27 built-in level files:
GD_BROWSERS=chromium GD_SPECS='tour:3;seed:1' GD_LOOPS=1 GD_SECONDS=125 \
  GD_LINES=240 GD_MIN_TOUR_LEVELS=27 node tools/web-cross-browser.mjs
```

If the headless machine has no audio device, add `GD_OFFLINE_AUDIO=1` to the fixture command to check the worklet with offline stereo samples.

The game run is offline by default and reports startup time, cadence, and frame gaps. On Linux, to check Firefox with a real or virtual display instead of headless mode, use `GD_BROWSERS=firefox GD_FIREFOX_HEADED=1` with that display configured. For diagnostic software graphics, set `GD_LINES=320`; it changes only the test resolution. Headless results catch regressions but don't prove smooth gameplay on another device. To diagnose a restricted local bundle, build with `FEATURES=--features=asset-trace` and run the test with `GD_ASSET_LOG=1`. For performance sign-off, use Firefox and Chromium on the intended device with a real display, and check input, audio, relaunch/save, and heavy levels.

Everything else: NOTES.md.
