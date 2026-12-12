# Build & Test Log — Intel Arc A770 16 GB (first in-game run)

**Date:** 2026-12-10 / 2026-12-11 (local time, EST)
**Build:** `target\release\victory.exe` (`cargo build --release -p victory --features xess`), commit `8365214` (before the mesh-rest port)
**Launcher:** `launch_arc_a580.cmd` (VRAM-class detection), console profile Series S

The title is referred to only by its executable (`game_scarlett_master.exe`), following the repository's convention of
not naming it. No game data is included in this log.

---

## 1. Test machine

| Item | Value |
| :--- | :--- |
| GPU | Intel Arc A770 16 GB (`0x8086:0x56A0`), 16,258 MiB dedicated (DXGI), driver `32.0.101.9175` |
| Other GPU | AMD Radeon integrated (`0x1002:0x164E`), DXGI adapter 1. The A770 is adapter 0, the one `victory.exe` uses |
| OS | Windows 11 (build 26300) |
| System RAM | 23.2 GB visible (24 GB installed); commit limit 41.2 GB (RAM + page file) |
| Runtime | Agility SDK `D3D12Core.dll` 1.620.2 from `D:\D3D12` (SHA-256 `70a6d47d…aeaa0`) |
| Shader compiler | DXC 1.9.2609.5 (`dxil.dll` SHA-256 `64be2368…c2ac`, `dxcompiler.dll` `0689e2fe…fc59`), Microsoft-signed, in the repo root |
| XeSS | Off (`VICTORY_XESS=0`): `libxell.dll` was not available |

All three runtime hashes match the ones pinned by the MEOWPC A750 fork's `get-runtime.ps1`.

## 2. Capability probe (A770 vs A580)

Measured with a temporary unit test on this A770. Every value matches the A580:

| Capability | A770 result |
| :--- | :--- |
| `DoublePrecisionFloatShaderOps` | FALSE |
| `WaveLaneCountMin/Max` | 8 .. 32 |
| `AtomicInt64OnTypedResourceSupported` | FALSE |
| `BarycentricsSupported` | FALSE |
| Resource binding tier | 3 |
| Shader-visible CBV/SRV/UAV heap | 1,000,000 OK; 1,048,576 / 1,500,000 / 2,097,152 refused (`E_INVALIDARG`) |
| `igdext64.dll` | Loads; XMX on, async compute on, Get Cached Blob works (fingerprint `8086_56a0_…_32.0.101.9175`) |

## 3. Automated checks (repository checklist)

All passed on this A770, after the fixes in commits `b735ff0` (pool test) and `34df61a` (allocator test race):

- `cargo xtask policy`: pass
- `cargo clippy --workspace --all-targets --locked -- -D warnings`: pass
- `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`: pass
- `cargo test -p victory-shader --lib`: pass
- `cargo test -p victory-gpu --lib --features xess -- --test-threads=1`: pass
- `cargo test --workspace --locked`: pass (1,552 tests passed, 0 failed across the checklist)
- `cargo build --release -p victory --features xess`: pass

## 4. Shader pre-build (`--prebuild-fast`)

| Run | Settings | Result |
| :--- | :--- | :--- |
| 23:24 | Placeholder path `C:\Path\To\Game\shaders.rpf` | Nothing to build (0.4 s); the path did not exist |
| 23:50 | Real path, **environment variables not set** | Ran on Windows' built-in `D3D12Core.dll` and the Windows SDK's DXC 1.9.2602. Stopped by the user after about 3.5 min |
| 23:54:15 | `VICTORY_D3D12_SDK_PATH=D:\D3D12`, `VICTORY_XESS=0` | Completed in 1,613 s. Verified in the running workers: Agility 1.620.2 and DXC 1.9.2609.5 |
| 23:54:35 | Second copy started by hand in Terminal 1, at the same time | Completed in 1,616 s, sharing the same cache |

Pipeline counts (4 shards, 3 threads each, IGC watchdog 240 s):
- 28,164 pipelines in the pack, about 15,000 in the early set per shard; 12,149–13,453 already built when each shard started
- Per shard: about 1,900–2,400 made, about 850–1,100 found in the driver library
- About 186–193 per shard skipped with "the host refuses it": the known Xe-HPG capability limits (64-bit typed atomics, FP64, Wave64 LDS)
- 0 shaders quarantined to `warm-bad.txt`. One compile crash per shard in the second run, retried alone
- Pipeline cache afterwards: 1.1 GB in `%LOCALAPPDATA%\victory\cache\pipelines`

## 5. In-game run — `arc_a580_20261211_002408.log`

**Started:** 00:24:08 · **Stopped:** 00:33:58 (stopped deliberately by request, about 10 min) · **Errors:** 0 · **TDRs / device removed:** 0

### Startup (verified from the log)
- `host D3D12 adapter`: A770, `is_8gb_class=false`, residency soft / hard **14,307 / 14,957 MiB** (A580: about 6,600 / 7,000)
- Agility SDK 620 from `D:\D3D12`; DXC 1.9 from the repo root
- View heaps: 1,000,000 descriptors; render pass tier 2 (render passes off)
- VRAM class reported by the launcher: `large` (16,384 MiB)

### Timeline

| Time | Phase | fps | Draws/frame | Dropped | VRAM dedicated | Shared |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| 00:24–00:29 | Initial setup screens (2D) | 30.0 locked | 20 | 0 | 598 MiB | 89 MiB |
| 00:29:47 | Next setup screen | 30.0 | 50 | 0 | 611 MiB | 97 MiB |
| 00:30:48 | Entering the 3D world | 4.8 (avg 15.9, min 0.5) | 1,642 | 2,044 | 4,947 MiB | 3,527 MiB |
| 00:31:50 | 3D, loading | 4.2 (avg 6.3) | 2,712 | 1,692 | 6,738 MiB | 3,748 MiB |
| 00:32:51 | 3D, **black screen** reported | 3.5 (avg 3.8, min 1.9) | 2,520 | 1,290 | 7,816 MiB | 3,652 MiB |
| 00:33:52 | 3D | 6.7 (avg 2.1, min 0.2) | 223 | 1,067 | 8,862 MiB | 3,224 MiB |

In 3D: 1.9–7.9 fps, 127–533 ms per frame; GPU busy about 95–185 ms per frame; CPU preparation 32–335 ms per frame
(worst spike 312 ms of texture uploads).

### What went wrong: a black picture in 3D
The renderer kept producing frames (1,600–2,900 draws per frame), but the picture was black. Two starvations, both made
worse by system memory running out:

1. **Shader pipelines not ready.** About 1,000–1,190 pipelines were being compiled live; it fell only slowly (1,313, then
   1,188, then 1,014). Draws whose pipeline wasn't ready were dropped (`pso=` 1,100–1,900 per frame, plus 140–1,940
   `builder` drops). Missing lighting and compose passes produce a black frame.
2. **Textures not uploaded.** The texture backlog grew from about 24,500 to 28,300 deferred uploads, with only 20–50 small
   uploads (about 1 MB) per frame. The log states why: `host memory pressure: limiting texture prefetch and idle upload
   storage` (physical free 1,831 MiB at the time).

### System memory (measured with Windows counters during the run)

| Time | Game private memory | Commit free | RAM free |
| :--- | :--- | :--- | :--- |
| about 00:30:50 | 15.0 GB | 1.0 GB | 0.6 GB |
| about 00:31:50 | 16.5 GB | 0.6 GB | 0.2 GB |
| about 00:32:30 | 16.7–17.5 GB | 1.1–1.5 GB | 0.3–0.7 GB |
| after stopping the game | — | 20.7 GB | 11.1 GB |

The project guide asks for 32 GB of RAM, or a 32–48 GB page file. With about 24 GB of RAM and a 41 GB commit limit, the
game ran Windows out of commit within about 2 minutes of entering 3D.

### Warnings (182 total, 0 errors)

| Count | Warning | Meaning |
| :--- | :--- | :--- |
| 76 + 18 | `slow indirect compaction` (`batch_open` / `split`) | CPU-side indirect-draw compaction taking 6–28 ms; symptom of the starved CPU |
| 60 | `a texture picked by index changed after its upload with nothing to tell` | Bindless texture updated after upload; known streaming behaviour |
| 29 | `precompiled pipeline rejected` (`0x1c8`: 0 of 25,450 accepted; `0x218`: 9 of 2,718) | Built-in precompiled shaders don't match, so they are compiled instead. Worth checking against the A580 |
| 7 | `host mesh pipeline refused` / `host pipeline refused` (`0x80070057`) | Known Xe-HPG limits (roadmap Priority 2: 64-bit typed atomics), same as on the A580 |
| 7 | `buffer views off their copy's elements` | Refused buffer views read zeros |
| 2 | `method not implemented` (pipeline state `0x58`, command list `0x1a8`) | Unimplemented console API slots |
| 1 each | missing `libxell.dll`; blocked `amd_fidelityfx_upscaler_xbox.dll`; `host memory pressure`; heap capped at 1,000,000 | Expected with XeSS off; by design; RAM pressure; Intel heap limit |

## 6. Conclusions

1. **The A770 adaptation works as designed:** the card is detected as 16 GB, residency ceilings scale to about 14.3 GB, and
   the runtime and compiler are the tested versions. 2D screens run at a locked 30 fps.
2. **The 3D failure was memory starvation, not a GPU fault:** 0 errors, 0 TDRs, GPU about 6% busy in 2D. System commit ran
   out about 2 minutes after the world started loading.
3. **The large-card texture profile probably made it worse on this PC.** Without the A580's 3200 MB texture budget and
   mip drops, textures are up to 4–16 times larger to stage in system RAM. That suits a 16 GB card only when the PC has the
   RAM to match.
4. **The first world load is also shader-bound:** `--prebuild-fast` covers only the early set, so about 1,000+ pipelines
   compile live on the first visit.

## 7. Next steps

- [ ] Page file to 32,768 MB initial / 49,152 MB maximum, then restart Windows (the guide's fix for less than 32 GB RAM)
- [ ] A/B run with `VICTORY_VRAM_CLASS=8gb` (A580 texture profile) to isolate the large-card profile's effect
- [ ] Optionally `--prebuild-all` before playing, to compile the full set
- [x] Port the MEOWPC fork's mesh-rest fix, which stops `DXGI_ERROR_DEVICE_HUNG` about 2 minutes into the world on DG2 (commit `e445e8a`; not yet run in game)
- [x] Make the launcher choose the texture profile from system RAM as well as VRAM (commit `def7e49`: this PC now gets the 8 GB profile automatically, which also covers the A/B test above)
- [ ] Install XeSS 2.x (`libxess.dll` + `libxell.dll`) and retest with upscaling on

## 8. Second in-game run: picture working (`arc_a580_20261211_040958.log`)

**Started:** 04:09:58 local · **Ended:** 04:17:18 by closing the window (clean shutdown) · **Errors:** 0 · **TDRs / hangs:** 0
**Build:** commit `604ab18` with mesh rest (`VICTORY_MESH_REST=draw`), launched with `PLAY.cmd` after `SETUP.cmd` and `PREBUILD.cmd`

What changed since run 1:
- **Page file:** 24 GB on C: (SSD) plus 18 GB on D:. Commit limit 41.5 GB → **65.2 GB**.
- **Runtime:** `SETUP.cmd` installed Agility 1.620 in `D3D12\`, DXC 1.9 and XeSS 2.1.1. **XeSS-SR and XeLL are on.**
- **Texture profile:** the launcher picked the A580 8 GB profile automatically (16,384 MiB card, 23,722 MiB RAM, under the 30 GiB line).
- **Shader cache:** moved to `E:\victory\cache` (`VICTORY_CACHE_DIR`).

**Result: the 3D world renders.** The black-screen problem from run 1 is fixed.

| Minute (UTC) | Average fps | Draws/frame | Dropped |
| :--- | :--- | :--- | :--- |
| 09:10–09:11 | 30.0 (setup screens) | 10 | 0 |
| 09:12 | 14.5 | 1,616 | 181 |
| 09:13 | 7.7 | 3,494 | 483 |
| 09:14 | 5.1 | 3,199 | 260 |
| 09:15 | 9.7 | 1,198 | 157 |
| 09:16 | 9.1 | 2,776 | 197 |
| 09:17 | 5.8 | 998 | 315 |

- **VRAM:** about 7.1–8.0 GB of 15.5 GB dedicated, 3.4–3.7 GB shared.
- **Dropped draws** fell sharply from run 1 (about 160–480 per frame, versus 1,300–2,300), as did the texture backlog (about 10,000–12,800 deferred, versus 25,000–28,000).
- **Memory:** commit stayed safe (26 GB free at the peak), but **RAM was full**. The game reached 18.5 GB private (13.6 GB working set) with 0.4–0.6 GB of RAM free, and Windows paged in about 5,700 pages/s (about 22 MB/s). XeLL showed CPU render/submit time growing from 48 to 140 ms per frame. This paging is the main reason for the slowdown.
- **Warnings:** 335, mostly slow indirect compaction (a starved CPU) plus 6 refused mesh pipelines (the known Xe-HPG limit).

**Conclusion:** on this PC the A770 now renders the game at about 5–15 fps (9–10 in steadier minutes). The limit is system RAM (24 GB, against the guide's 32 GB), not the GPU, which ran about half full.

### Next steps after run 2
- [ ] More system RAM (32 GB) is the single biggest improvement available on this PC
- [ ] Close browsers, Discord and overlays before playing; set the power plan to High performance (the A750 fork measured 3–5 → 6–9 fps from that alone)
- [ ] A longer run (15+ min) to confirm no `DEVICE_HUNG`, which is what mesh rest prevents
- [ ] Measure with `tools/fps-session.py` once the session is steady

## Run 3 (2026-12-12, AmericasLauncher "arc" runner, build `10da374`)

Started by AmericasLauncher, which runs `victory.exe` directly: Series X mode, system D3D12, no XeSS, and none of the launcher's settings, so full-size textures.

| | |
|---|---|
| Card | A770 detected (`is_8gb_class=false`, residency soft 14,307 MiB) |
| Menus | 30 fps |
| World | 0.1–1.7 fps; the card about 4% busy |
| VRAM | 12.5 of 14.7 GB dedicated, plus 4.1 GB shared |
| Errors | 0 errors, 0 hangs, 144 minor warnings; closed normally |

- **No memory leak.** Private commit rose from 6 to 25.5 GB, but Windows charges a process's commit for its VRAM: a probe on this A770 showed 4 GiB of textures adds 4.1 GB of private commit and nothing to the working set. At the end: 12.5 GB VRAM + 4.1 GB shared + 7.1 GB title pages + about 1.5 GB the rest. The working set peaked near 10 GB. The `[HOST RAM]` report now splits the VRAM charge out (`fa3291e`).
- **Why it was slow:** with VRAM full, each GPU allocation took 50–75 ms (one frame spent 2.4 s getting scratch buffers and 1.2 s uploading 1.4 MB of textures).
- **Fix:** `victory.exe` now applies the launcher's settings itself when started without it, including the RAM-aware 8 GB texture profile and Series S, so AmericasLauncher runs match `PLAY.cmd` runs (4–6 fps in the world in run 2's steadier stretch). Not yet measured in game.

## Runs 4-9 (2026-12-12, PLAY.cmd, the release exe with XeSS)

Measured in the world with a virtual pad driving the menus. Medians of the 60-frame profiles after the first minute.

| Setup | World fps (median / 10th pct) | GPU ms (sampled) | CPU busy |
|---|---|---|---|
| XeSS Performance, Developer Mode off | 6.9 / 2.6 | 96 | 89% |
| XeSS Ultra Performance (639x359), Developer Mode off | 8.4 / 0.6 | 28 | 89% |
| XeSS Performance, **Developer Mode on** | **7.8 / 5.2** | 146 | 43% |
| XeSS Ultra Performance, Developer Mode on | 8.3 / 5.8 | 70 | 41% |

- **Black window:** a release exe built without `--features xess` refuses the title's upscaler (`intercepted=false`) and shows black; rebuilt with XeSS it renders again (`backend="xess-sr"`).
- **D3D12 background shader work:** `SetBackgroundProcessingMode` is refused unless Windows Developer Mode is on. With it off, six `D3D12Core.dll` threads used 4.3 of the Ryzen 5 7600X's 12 threads all through the world. With Developer Mode on they are gone and the CPU is 43% busy; the slow frames got much steadier (`c83bfc9` now warns when the call is refused).
- **GPU-shared memory (`f059353`):** 3.5 of 4.0 GB is the layer's copies of title buffers. `VICTORY_WINDOW_KB=1024` cut it only 5% and ran slower, so the 4 MiB default stays.
- **XeSS Frame Generation (`VICTORY_XESS_FG=1`):** crashed both times before the menu: after 33 s with a null write in the title (`victory-image+0x2215c35`), then after 2 s with an invalid read in the layer (`victory.exe+0x70f196`). Not usable as it stands; at about 8 real fps it would also add a lot of input lag (Intel advises 30+ real fps for frame generation).
- **In place, stage 1 (`VICTORY_INPLACE=1`, Developer Mode on):** 76 windows (364 MB) read straight from title memory with no copy; title-buffer copies 3,248 MiB against 3,551. World fps median 7.6, 10th percentile 6.9 (steadier than 5.2), no crash in the run. The census of the 774 windows (3,192 MB): 1,676 MB lie in view memory (the page pool's sections are made `SEC_RESERVE`, which `OpenExistingHeapFromFileMapping` refuses), 1,116 MB in private memory not committed whole or guarded, 364 MB private and committed whole (the part stage 1 takes).
- **In place, view memory (`VICTORY_POOL_COMMIT=1` + `VICTORY_INPLACE=1`, new):** pool sections made committed and opened as heaps; 66 windows placed in them with a correct picture and no crash, but the 3,977 MB section became resident whole: DXGI shared 3.9 -> 7.8 GB, 491 MB of RAM free, about 4,100 pages read in per second, world fps 7.7 (10th percentile 6.3). Net loss: both switches stay off by default.
- **What limits it now:** neither the CPU (busiest title thread 66%) nor the GPU alone; a frame is about 120 ms with the title's work and the card's work mostly taking turns rather than overlapping. 30 fps needs that overlap and a 3-4x cut in GPU time per frame.

## Log files

All under `%LOCALAPPDATA%\victory\logs\`:
- `arc_a580_20261211_002408.log`: in-game run (UTF-16)
- `%LOCALAPPDATA%\AmericasLauncher\logs\game.log`: run 3 (overwritten by the next AmericasLauncher run)
- `arc_a580_prebuild_20261210_235415_s0..s3.out.log` and `…_235435_s0..s3.out.log`: pre-builds
- `arc_a580_prebuild_20261210_235000_*`: stopped pre-build (wrong runtime)
