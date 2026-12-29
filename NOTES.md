# gd-recomp — NOTES

Static recompilation of Geometry Dash 2.2091 (Mark's own Steam copy, arm64 slice) into a Mac app and a browser version. Wishes and
rules: [IDEA.md](IDEA.md). Started 2026-12-27. Older remake with physics facts and recorded runs: `~/cadence`.

## How it works
- `src/` (Rust, `gd-lifter`): `work/dis.txt` (llvm-objdump text) + `work/gd_arm64` -> `build/gen/*.c|cpp` (generated, never edited).
  `insn.rs` one instruction -> C; `lift.rs` functions, calls, jump tables, exceptions; `macho.rs` file format.
- Registers are C locals. Arguments/results go through `struct C` (`runtime/rt.h`, mirrored in `app/src/ctx.rs`); which registers a callee
  reads is computed for the whole program, so calls store only those.
- Exceptions of the game = host exception `GuestThrow`; `rt_land` (app/src/eh.rs) reads the game's own tables.
- `app/` (Rust, `gdr`): Mac runtime. Game memory = process memory, so system libraries are used directly. Function starts in the image are
  replaced by jumps to `hostenter`, so libraries can call the game.
- Hand-written code is Rust (Mark's rule); exceptions: `runtime/native_asm.S`, `runtime/eh_shim.cpp`.

## Commands
- Convert: `cargo build --release && ./target/release/gd-lifter` (3 s). Disassembly: `llvm-objdump -d --no-print-imm-hex --section=__text work/gd_arm64 > work/dis.txt`.
- Libraries: `tools/modules` (needs Homebrew llvm and `work/zlib`, `work/fmod`).
- Mac: `tools/build-mac` (all: ~2 min, then only changed files; `OPT=-O2` possible), `SECS=10 tools/run-mac [--test]`. `GDR_TRACE=1` logs exceptions.
- Instruction test: `./target/release/insntest 4`, compile `build/insntest.c` with `clang -O1 -ffp-contract=off -fwrapv -fno-strict-aliasing -w`, run.

## Safety
- `tools/run-mac` uses its own home (`build/home`) and a cloned app (`build/GDR.app`). Never write to the Steam folder or `~/Library/Application Support/GeometryDash`.
- `work/`, `build/` hold game files or code made from them: never in git, never public.

## Tests must not disturb Mark (2026-12-27)
- With `GDR_SPEC` the game is silent, invisible, has its own clock (works with the screen locked) and new memory is zero. **One at a time, `nice`d.** Five at once
  with sound was a mistake: loud and slow for him. Compile with at most 4 jobs while he uses the Mac.
- `tools/pair x.spec` = every value of player and level after every step, original against converted; `tools/all-levels [seeds] [levels]` = whole levels.
  `GDR_ORIGINAL=1` runs the game's own machine code in the same runtime.

## State (2026-12-27, 18:45)
- **Mac version plays.** `build/GDR.app` can be opened by hand; saves go to `~/Library/Application Support/GD Recomp` (never the Steam saves).
- 3,885 instruction tests (all three programs) equal to the M2 (sabotage check fails 97; found a wrong 32-bit rbit). 144,114 pointer fix-ups, 1,822 links equal to LLVM's list.
- `tools/all-levels`: all 27 main levels identical to the original's own code after every physics step (~750,000 steps, random clicks, cannot die).
  Levels 22 and 5001-5004 ran the 60,000 step limit without reaching the end. Not comparable, the original differs from itself: 2 random effect values of
  the player, 1 uptime value, unused bytes of two empty strings.
- `tools/pictures`: 8 of 9 pictures (levels 1, 14, 22, 5001) pixel-identical; level 22 step 1503 differs 0.2 %, the original differs from itself there too.
- One game uses ~900 MB (the original as well): too much for a weak computer, the browser version needs the lower texture tier.
- Proof that the converted code runs (operator new: only since the evening of 2026-12-27): the loader erases all 8.9 MB of original instructions; levels 1, 20, 5001 still equal the original after every step.

## Stutter (2026-12-28; Mark, M2 Air, Chromium browser: "constant stutter")
FPS alone hides it (it was 60 all along). Measure evenness: `JS="$(cat tools/even.js)"` with `tools/web-weak.mjs` (CALM=1 asks nothing while playing, SOUND=1 with sound), `jsf tools/even.js` in web-safari.
- Cause 1: browsers tell the time of day in whole ms, so the game's steps wobbled 4-12 %, up to 15 ms. Now `beat()` in game.rs gives the display's own beat to `CCTime::gettimeofdayCocos2d` (hook).
  `calculateDeltaTime` is built into `drawScene`: hooking it does nothing. Result: 0 % in Chromium, 1 % in Safari (its frame times are whole ms).
- Cause 2: `mallinfo` once a second for the memory display walked through the whole memory: one picture lost per second, on every level. Only `gdw_in_use()` does it now, for tests.
- Test trap: with the Mac's screen LOCKED WebKit calls the page "hidden" and gives even an empty page 5 FPS. `tools/safari/main.swift` now switches the occlusion check off; `even.js` prints PAGE HIDDEN.
  After that, locked screen, Safari, Dash: 0 of 898 pictures lost, step off by 2 % at worst.
- The slow-core test (`web-weak.mjs` without FAST) means nothing while something else compiles (load 20-105 gave pauses of seconds). Last good value: about 9 ms per picture, before the stutter fixes.
- A connection that breaks off while the program loads is tried again up to 5 times (`program` in app.js; tested with a server that cut it twice).
- Mac app: rebuilt 2026-12-28 for the "restart took" trace line only; `all-levels` not repeated since W64 and the new hooks.
- Not ours: a restart in Dash takes the original 13-16 ms as well (here about 20-35): one or two pictures at the jump back to the start.

## Picture size (2026-12-28; Mark: "super blurry")
- Cause: every device was limited to 720 lines and medium textures (1260x720 stretched over 2940x1680). Now by class in `web/site/app.js`: `full` (computers, Macs always) = all dots of the screen
  and the game's own choice of textures, `phone` = 1080 lines, medium, `light` (memory <= 4 GB or <= 4 cores) = 720 lines, medium. Try with `?device=light|phone|full`.
- Too slow for a minute -> fewer lines from the next start, kept for a week (`localStorage.slower`); about 30 FPS is ignored (browsers save power that way).
- A screen of the game keeps the shape it was built with: `reshape` in game.rs shows it whole with bars, the hook on `CCScene::create` takes the new size for the next screen.
- `full` costs memory: the Safari page uses about 1.0-1.2 GB instead of 0.6.
- The "round 4: 0 levels" of 2026-12-27 was only the load of 66: on a quiet Mac the same round does 30 levels.

## Safari (2026-12-27 evening): the crash Mark found
- Safari 27's optimiser (JavaScriptCore OMG, only with inlining) uses wrong values when 8 bytes are stored and a function it builds in reads only the lower 4 of them back. Our
  code did that everywhere (64-bit registers, 32-bit addresses): random `Out of bounds memory access` or a page crash in every big level (Mark: Dash, towers). Chromium and Node: never.
- Proof on the real case (level loader `f_72024` + `CCObject::CCObject`): register read as 8 bytes, or a fence before the call, or no inlining -> clean; everything else (no SIMD, no `try`,
  calls through one place, tiny functions built in) -> still broken. A small stand-alone example does NOT show it, so the exact condition inside Safari is not known.
- **Fix: `W64` in `runtime/rt.h`**: registers and 8-byte memory are always read whole. Never remove it; Rust side: `A::x/f/d` read volatile.
- Tools: `tools/web-safari` (WebKit of this Mac, invisible), spec `tour:3;speed:4;seed:N` (all 27 levels in one page). JSC switches via `__XPC_JSC_<option>=..`; the best one is
  `__XPC_JSC_wasmFunctionIndexRangeToCompile=a:b` (function numbers WITHOUT the 120 imports): halving it finds the wrongly compiled function in minutes.
- **Test every change in Safari, Chromium and Node before giving it to Mark.** Always check that the file under test is the new one (three wrong conclusions came from old builds).
- The memory has its full size from the start (768 MB reserved, about 80-190 used). `--features guard` = watchdog for memory errors (found none).

## Browser version (2026-12-27, runs: menu, levels, online, sound, touch, saves)
**Not published. Mark decides when** (`tools/site publish`, then he types the password himself: `cd site; npx wrangler secret put PASSWORD`).
- Devices: Android phone, Chromebook, weak ones. Medium textures pinned (hooks setupScreenScale / updateContentScale: "automatic" -> medium; "High" in the options still works).
- `web/` (Rust, wasm32-unknown-emscripten, std rebuilt with atomics: `RUSTC_BOOTSTRAP=1`, build-std) + `web/site/` (thin JS: page, input, IndexedDB, audio worklet).
  **Real threads** (shared memory, needs the COOP/COEP headers): the game runs in a worker that owns the canvas; FMOD's mixer, network and loading threads are the game's own.
  Anything only the page can do goes through `service.rs` -> `service.js` (caller sleeps until the answer is there).
- `lib.rs` loads the image to 0x10000, links by name; where a game function began lies the number of its wasm function, system functions are 2^33 + number.
  `clib` C library, `threads`, `files` (site files on demand, saves in IndexedDB), `objc` (mini Objective-C + the Mac classes used), `mac` (CCCrypt, dispatch, no Steam), `gl` (WebGL 2,
  filters repeated calls, hands over client arrays), `audio` (plays a CoreAudio card, ring to the worklet; the ring grows after a gap), `net` (curl -> /relay), `pictures` (PNG), `text` (device fonts), `game` (frames, input, hooks).
- Touch: the Mac game contains the phone buttons but never shows them; hooks on UILayer do (arrows, pause; game variable 0024). Keys hide them again.
- Saves: when the page is hidden (pause + save), after each level, and on quit.
- `site/` (Rust Cloudflare Worker): password before anything, signed cookie 180 days, 6 tries a minute, relay only to the game's hosts, no logs. Big files packed with brotli (program 58 -> 7.2 MB, image 26 -> 0.6 MB).
- `src/hooks.rs`: adding a hook means lifter + both builds.

### Browser commands
- `tools/build-web` (`LINK=-O1` quick, `--code` only the game's code; -O3 brings nothing: 250 s for 3 %), `tools/web-serve` (http://localhost:8765, with relay), `tools/site make|dev|publish`.
- Page options: `?stats`, `?silent`, `?lines=540`, `?spec=level:22;stay;noclip`, `?spec=scene:search Bloodbath` (creator, garage, levels, find, gauntlets, secret).
- Tests: `tools/web-node.mjs` (no pictures), `tools/web-try`, `tools/web-compare x.spec` (every value against the original), `tools/web-pictures`, `tools/web-bench`,
  `tools/web-weak.mjs` (invisible Chromium; slow cores by default, FAST=1, TOUCH=1, STEPS="tap x y; type ..; hide; shot f.png"). `tools/dis`, `tools/func`: read a function with names.

### Measured
- Physics: 27 main levels x 5,000 steps against the original's own code (`tools/web-compare`, spec with `big`): positions, speeds, every spike touch equal; only the last digit of rotation and of some
  camera values differs (Apple's sin/atan2/pow round differently). **Spec needs `big`** (the Mac window is retina and takes -uhd): the game derives some object positions from picture sizes, so medium textures move a few
  spikes by 1/8 point. That is the game's own behaviour. qsort orders ties like Apple's (`web/src/sort.rs`, 60,000 lists equal).
- Sound: 99.98 % equal to the menu song, no gaps. Pictures: equal except random sparks and pulses.
- M2: 0.4 ms game logic per picture (as fast as the original), 1-2 ms with drawing. On the slow cores in background mode about 9 ms (60 FPS allows 16.7). The FPS shown there mean nothing: an empty page gets 7-17.
- wasm memory 128-190 MB. NOT measured: total memory with textures on a phone, a real Android phone or Chromebook, the relay from Cloudflare (servers may refuse it; then relay from the Mac), Safari.
- The game's own terms boxes (menu, song download) were not accepted by Claude: Mark and his brother tap them. So everything behind them (song download, account sign-in, menus by hand) is untested.

## Next
1. Mark tries it here (http://localhost:8765 while `tools/web-serve` runs), then says whether to publish. After publishing: one search through Cloudflare, then the brother's phone.
2. If the phone is slow: textures as ETC2/ASTC, fewer dots (`?lines=540`; happens by itself after a minute below 48 FPS), smaller C calls.
3. WebGPU (Mark's wish) is not done: WebGL 2 runs everywhere and drawing is not the bottleneck.

## Lessons
- libc++ keeps `operator new` in a section of its own (`__lcxx_override`): it was never converted and ran as original code on the Mac until 2026-12-27; `tools/modules` now merges it into `__text`.
- OpenGL ignores deleting array/buffer 0; so must we (it wiped the state of vertex array 0).
- A hidden page gets no pictures: a timer has to deliver "pause and save".
- `.gitignore` had `site/`, which hid `web/site`.
- The old plan's 15,543 functions was too few (unwind info skips small ones): 21,130 from LC_FUNCTION_STARTS.
- Weak symbols (game templates) have the game's own version already in the slot: keep it if no library has one.
- Do not codesign the binary inside the bundle (steam_appid.txt breaks it); the linker's signature is enough.
- Cadence's recorded runs are gone (never in git); original mode replaces them.
- Jump table sizes come from the compare before them; the index may be halved first (`lsr`).
- Function lists of libraries can miss functions that only exist as a pointer (FMOD: 6): the converter also collects every stored code address.
