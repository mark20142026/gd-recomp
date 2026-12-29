# Plan — Geometry Dash 2.2091 Static Recompilation to WASM

## Verified Binary Baseline
- Source: legal macOS universal binary (arm64 slice, 12 MB thin; original Steam app untouched)
- `__text`: **8.9 MB** (**2,228,698** instructions, **326** unique ARM64 mnemonics)
- `__unwind_info`: **15,543 exact functions**
- `__mod_init_func`: **429** global constructors
- `LC_MAIN`: `0x100019b8c`
- Imports: **576 total** across 15 libraries (478 mapped stubs, 258 ObjC stubs, 8 ObjC classes) — full list in [IMPORTS.md](IMPORTS.md)

## Verified Tools on This Mac
- `emcc` **7.0.5-git** | `wasm-ld` (LLD **23.1.7**) | `node` **v26.15.0**
- `rustc` **1.100.1** | Apple `clang` **21.0.0** | `python3` **3.15.0**
- `npx` (`npx wrangler@4` for Cloudflare deploy) | `cloudflared`
- Note: `wrangler` is not installed globally; `npx wrangler@4` matches `~/cadence/tools/deploy-web.sh`.

## Key Design Requirements (Locked)
1. **Performance on low-end hardware**
   - Flat guest memory arena using `(uint32_t)addr` fast path (works in standard 32-bit WASM across every browser — no `memory64` required).
   - Direct C function calls for `bl`, `goto` for intra-function branches, O(1) flat jump table for `blr`/`br`.
   - Sharded C output (~250 functions per `.c` file) for incremental `-O2` builds safe inside **8 GB RAM** (one heavy compile job at a time!).
   - Exact IEEE-754 `fma`/`fmaf`/`rint`/`trunc` matching ARM64 for bit-exact physics.
   - Zero-bloat WebGL2 shim (no fixed-function emulation needed — GD uses pure GL2 shader calls!) + WebGL2 state caching to avoid redundant calls/readbacks.
   - Snapped frame pacing in `requestAnimationFrame` (`CVDisplayLink` shim) to prevent 2/3/5/6-step jitter (lesson from `~/cadence/NOTES.md`).
2. **Smart Browser Asset Loading (Upfront vs Dynamic)**
   - `Resources/` total is **313.22 MB** across *all 3* tiers:
     - **Low tier:** 22.24 MB images + 14.99 MB plists + 1.71 MB levels (~39 MB + audio)
     - **HD tier (default):** 50.80 MB images + 11.65 MB plists + 1.71 MB levels (~64 MB + ~75 MB audio = **~140 MB**)
     - **UHD tier:** 115.83 MB images + 10.81 MB plists (~127 MB + audio)
   - **Fast network (default):** preload the chosen tier (core plists/sheets/icons/levels/SFX/MP3s) **upfront** into Cache API / OPFS so gameplay never stalls.
   - **Slow/bad network:** detect via `navigator.connection` (`effectiveType`/`downlink`/`saveData`) **and** measured first-chunk download speed (for Safari/Firefox) → auto-drop to low/medium tier, boot immediately on menu assets, and **fetch + cache dynamically on demand** as levels, songs, icons, and death effects are requested.
3. **Online Servers & Account Login**
   - Reuse the proven `~/cadence/relay/worker.js` pattern under `/relay/*` (CORS pass-through to `boomlings.com/database/`, account cloud-save hosts, and CDN songs/SFX — zero logging, `observability.enabled = false`).
   - Implement `libcurl` shim (8 functions) calling `/relay/*` from the browser.
   - Implement `CCCrypt` AES-256-ECB shim so GD's own save format (`CCGameManager.dat` / `CCLocalLevels.dat`) works natively (persisted in `IndexedDB`).
4. **Private Hosting (`gd.lomira.top`)**
   - **Server-side password gate + remember-device cookie** on the Cloudflare Worker (protects access for Mark, his brother, and trusted friends; no public exposure of game files).

## Milestones (once Mark says "go")
1. **Lifter:** Complete ARM64 → C lifter covering all 326 mnemonics in `docs/mnemonics.txt` + sharded emitter + O(1) indirect dispatch table.
2. **Bit-exact unit tests (`tests/`):** Lift & verify real GD functions (`getEasedValue`, `transformColor`, `HSVfromRGB`/`RGBfromHSV`, quaternion slerp, `updateMove`/`updateJump`) natively & in WASM against `~/cadence/NOTES.md`.
3. **Runtime shims (`runtime/`):** `libc`/`libc++` bridge (plus exception handling strategy for `__gcc_except_tab`), 8 ObjC classes / 258 selectors, `CoreGraphics`/`ImageIO`, `libz`, `libsqlite3`, `libsteam_api` stub, `CCCrypt`, `libfmod` → Web Audio, `libcurl` → `/relay`, `OpenGL` → WebGL2 (92 functions).
4. **Boot & compile:** Sharded full-binary build → native macOS smoke test → Emscripten WASM build (`emcc -O2`).
5. **Web shell & relay (`web/`, `relay/`):** Smart upfront/dynamic loader, password gate Worker + `/relay/*`, save persistence, touch/keyboard input, audio unlock.
6. **Verify in browser:** Title screen → Stereo Madness → online level search/download → account login → FPS/RAM check on throttled CPU & network profiles.

## Open Questions to Discuss Before Starting
- Default texture tier on fast desktop (`-hd` ~140 MB vs `-uhd` ~200+ MB) and mobile (`low` vs `-hd`).
- `libc++` exception handling: full light unwind table from `__gcc_except_tab` vs stubbing throw/catch paths initially.
- Single-threaded WASM vs optional Web Worker audio/asset prefetch (single-threaded main loop avoids `SharedArrayBuffer`/COOP/COEP complexity!).
