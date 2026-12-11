# Roadmap & Known Issues — Intel Arc A580 8 GB & A770 16 GB (Windows + Agility SDK)

**Last updated:** 2026-12-10 (Arc A770 16 GB adaptation, see [below](#arc-a770-16-gb--what-differs-from-the-a580)); Arc A580 results from 2026-12-03 (`75aa418` / `arc_a580_20261203_175331.log`). Every fps, ms and VRAM figure in this document was measured on the A580.  
**Full engineering log:** [docs/ARC_A580_PORT_LOG.md](ARC_A580_PORT_LOG.md) · **Shader recovery details:** [docs/ARC_A580_SHADER_PLAN.md](ARC_A580_SHADER_PLAN.md)

---

## Completed & Verified (Passing on Intel Arc A580 8 GB, Win10 19045)

- [x] **Windows 10 Agility SDK 1.620 + DXC 1.8/1.9 + Intel XeSS 2 SDK:** Explicit `ID3D12SDKConfiguration1::CreateDeviceFactory`, title + host SM 6.6 root-signature serialization via `ID3D12DeviceConfiguration`, modern DXC version gate, dynamic `igdext64.dll` / `libxess.dll` / `libxell.dll` loading.
- [x] **1M Descriptor Heap & 2048 Sampler Heap:** Clamped CBV/SRV/UAV heap (`1,000,000`), synchronized `strides` (`STRIDE_CBV = u32::MAX`, `VIEW_INTEGER | VIEW_SIGNED`, `SLOT_TABLE_STRIDES = 252`), 2048-slot sampler heap matching `umin(index, 2047)`.
- [x] **Intel IGC Shader Correctness:** Constant-folding `dot4AddPacked` scalar workaround, bitwise `v_med3` NaN guard, `BarycentricsSupported=false` fallback, `WaveLaneCountMin/Max` (`8..32`) probing & SIMD16/8 unlock, 64-bit `EXEC` / `lane_bit` audit, `helper_own()` reduction identity, quad swizzle intrinsics (`quadReadLaneAt`/`quadOp`), strict post-dominance loop barriers, LDS OOB bounds checks, latch loop exit without `abort_block` barrier deadlock, shared nested pixel loop budget (`VICTORY_PIXEL_LOOP_BUDGET=256`).
- [x] **Zero-TDR 3D Rendering:** Eliminated all startup/3D-entry crashes and TDRs (`PresentX` 72 B retail plane, `CopyResource` plane-mismatch guard, `CopyTextureRegion` cross-format routing, unfilled `0xFFFFFFFF` indirect rejection, `CS_AliasRead` workaround for Intel Xe-HPG `1024x1024 R32_UINT` blitter hang, `world_single_submit` anti-TDR state machine, `LiveBreadcrumb` `WriteBufferImmediate` + DRED).
- [x] **3D Visual Coherence & Stability:**
  - Safe bindless texture eviction + requeue (active scene textures no longer permanently drop to null).
  - `shadow::exact` + `view_home` (`VICTORY_VIEW_BYTES=1`) restoring walls, ceilings, floors, and static room geometry.
  - `VICTORY_HEAP_SYNC=1` + `slot_tabled()` + `copied_tabled()` skip (raw-copied descriptor heap sync without regression).
  - `VICTORY_VIEW_GUARD=1` cross-view physical-page write guards (streamed props and character clothing stay intact).
  - `d16` integer typed buffer support (`STRIDE_ABI_VERSION=3`, eliminating spiking/jumping triangles and mesh deformation).
  - Wave32 `resource.rs` `lanes.guards` fix recovering `CS_AlphTransmissionPrefilterMip` (`#2da4beb386509b77`).
- [x] **Live Upscaling & Sharded Pre-build:** Working Intel **XeSS-SR (XMX) + XeLL** (`--features xess`), per-PSO atomic `.pso` cache (`Get Cached Blob`), 4-shard `--prebuild` / `--prebuild-fast` with 90 s IGC watchdog (`warm-bad.txt`), and opt-in pre-world Bink intro skip (`VICTORY_SKIP_INTRO=1`).
- [x] **Automated Test Suite & Asset Policy:** On `75aa418` (`perf/neon-draw-encode-memo-and-dyn`), Clippy (`--locked --all-targets -- -D warnings`, default & `xess,diagnostics`) passed with 0 warnings; `victory-shader --lib` passed (`258+`), `victory-gpu --lib` passed `360/361` (1 ignored, 1 pre-existing `igdext` host-memory assertion), release `--features xess` builds cleanly, and `cargo xtask policy` enforces Rule #1 zero-asset hygiene.
- [x] **DONE — Priority 1 (CPU/GPU Host Hot-Path & Visual Coherence):** Completed `host/aside` R2 descriptor sweep, `VICTORY_TABLE_MEMO=1` + `host/place` + `host/card_steps` + `host/send` optimizations, `buffer_barriers` coalescing (`~24.4k -> ~315` emitted/f), `reaper` background offloading, `GetWriteWatch` guard fast-paths (`0` failed calls), `VICTORY_RENDER_PASS=0` watchdog fix, `VICTORY_EMPTY_CONSTANTS=null` black-terrain-tile fix, and `Batch E-2` compute passes (cutscenes reached **12.0–13.6 fps**, heavy outdoor/boat scene reached stable **6.5–6.9 fps** at `0` TDRs in `175331.log`).
- [x] **DONE — Priority 2 (8 GB VRAM Streaming, Tiled Mips, UAVs & Precompiled PSOs):** Implemented `tiles.rs` levels-on-demand (`VICTORY_LEVELS_MIN_KB=256`), physical VRAM R1 drain (`pool.rs`/`residency.rs`), `texture/ahead` COPY-queue first uploads + `VICTORY_TEXTURE_BUDGET_MB=3200` starvation fix (eliminated cutscene texture blinking; `DXGI Dedicated 6.3–6.6 / ~7.0 GiB`, `Shared 3.5–3.9 GiB`), placed 2D/3D texture UAV mirroring (`PR #2`), and `0x1c8`/`0x218` precompiled PSOs (`75aa418`, matching warm visuals & `0` pending).
- [x] **DONE — Priority 3 (`igdext64.dll` Triage):** `_INTC_D3D12_GetCachedBlob` works cleanly ON by default; `Auto` breadcrumbs guarded (`BreadcrumbsMode::Auto => false`); `VICTORY_CPU_VISIBLE_VRAM_MB=128` live-tested (`155216.log`: inflated `Shared` `3.85->4.58 GiB` and corrupted streamed textures) -> **abandoned (`=0` permanent)**; `VICTORY_INTEL_THROTTLE=0` kept off.

---

## Arc A770 16 GB — What Differs from the A580

Probed on an **Intel Arc A770 16 GB** (`0x8086:0x56A0`, 16,384 MiB dedicated, driver `32.0.101.9175`, Windows 11) alongside an AMD iGPU; the A770 is DXGI adapter 0, which is the adapter `victory.exe` uses.

**Same as the A580 (generic Alchemist / Xe-HPG, nothing to change):** `DoublePrecisionFloatShaderOps == FALSE`, `WaveLaneCountMin/Max = 8..32`, `AtomicInt64OnTypedResourceSupported == FALSE`, `BarycentricsSupported == FALSE`, resource binding tier 3, and shader-visible view heaps refused above `1,000,000` descriptors (`E_INVALIDARG` at 1,048,576 / 1,500,000 / 2,097,152). So every Priority 2 shader and pipeline item below applies to the A770 unchanged, and so does the same Intel IGC compiler behind `warm-bad.txt`.

**Different (handled):**
- [x] **16 GB VRAM:** `victory.exe` already switches to its large-card path above 8.5 GiB (`residency::is_8gb_class()`): residency soft/hard ceilings at 88% / 92% of VRAM minus the XeSS reserve, clamped to the DXGI budget minus 256 MiB, no default top-mip drop, larger card buffers and texture floors. `launch_arc_a580.cmd` used to override that with A580 values. It now detects VRAM and system RAM, and applies the 8 GB texture profile (`VICTORY_TEXTURE_BUDGET_MB=3200`, mip drops, `VICTORY_TEXTURE_MAX_DIM=1024`, stencil demotion) on cards up to 8.5 GiB **and** on larger cards in PCs with under 30 GiB of RAM. The large-card defaults stage full-resolution textures in system memory, and a 24 GB PC ran out of commit with them ([build_test_log.md](../build_test_log.md)). `VICTORY_VRAM_CLASS=8gb|large` overrides the detection.
- [x] **Merged from the MEOWPC A750 fork** (an older snapshot of this project plus fixes): the **mesh-rest** hang fix (`VICTORY_MESH_REST`, launcher default `draw`; stops `DXGI_ERROR_DEVICE_HUNG` about 2 minutes into the world on DG2), `VICTORY_LEAVE_OUT`, and `SETUP.cmd` / `PREBUILD.cmd` / `PLAY.cmd` with SHA-256-checked runtime downloads. Their older base was not merged: it lacks about 17,000 lines of this fork's Phase 1–6 work.
- [x] **Device ID:** the 1M view-heap cap was tied to `0x56A2` (A580) only; it now applies to every Intel adapter (`Host::caps_view_heaps`).
- [x] **Test suite on a 16 GB card:** `pool::tests::spares_respects_8gb_cap_and_pressure` failed on GPUs over 8.5 GB (it read the live adapter's VRAM), and `host::allocators` raced `frame::tests` in parallel runs. Both are fixed. All workspace tests, `victory-gpu --lib --features xess -- --test-threads=1`, both Clippy configurations and `cargo xtask policy` pass on the A770. The `igdext` concurrent-query failure listed for `75aa418` does not reproduce here.
- [x] **Xe-core count (32 vs 24) and L2 (16 MB vs 8 MB):** not used for tuning anywhere in the code; `igdext` only logs the Xe-core count and puts the device ID into the per-PSO cache fingerprint, so the A770 builds its own `.pso` cache.

**Still open on the A770 (needs the game running):**
- [ ] **First in-game baseline:** cutscene / port / open-world fps, `[60F]` GPU timings, `DXGI Dedicated` / `Shared` and TDR count with `tools/fps-session.py`. First attempt (2026-12-11, [build_test_log.md](../build_test_log.md)): 30 fps locked in 2D setup screens, then a black picture in 3D at 2–8 fps, with shader pipelines and texture uploads starved as system commit ran out (24 GB RAM, large-card profile, `--prebuild-fast` only). 0 errors, 0 TDRs. **Second run (same day, RAM-aware profile + mesh rest + XeSS + 65 GB commit): the 3D world renders**, at about 5–15 fps (9–10 in steadier minutes), with VRAM about 8 / 15.5 GB, 0 errors and 0 hangs over 7 minutes. It is limited by system RAM: 18.5 GB private on a 24 GB PC causes heavy paging.
- [ ] **Large-card texture path in game:** with no `VICTORY_TEXTURE_BUDGET_MB` cap, watch for the cutscene texture blinking that the 3200 MB budget fixed on the A580 (`let_go_idle` starving `room()`), and for `Shared` growth. If it appears, try an explicit, larger budget (for example `VICTORY_TEXTURE_BUDGET_MB=6400`, untested) before falling back to `VICTORY_VRAM_CLASS=8gb`.
- [ ] **Re-rank the Priority 1 compute hotspots** on 32 Xe-cores / 16 MB L2: the A580's water compute `5dc3b259` and the other kernels below may cost differently.
- [ ] **Prebuild and IGC quarantine:** run `launch_arc_a580.cmd --prebuild-fast` once on the A770. `warm-bad.txt` lives per machine under `%LOCALAPPDATA%\victory\cache\pipelines`, so a fresh install starts empty and the watchdog re-records any hangs.

---

## Open Issues & Priority Work (Contributions / PRs Welcome!)

### Priority 1 — Further Frame Rate Optimization (Outdoor/Boat Scene & Host CPU)

Current live Series S on the **Arc A580** (`launch_arc_a580.cmd` + XeSS Performance, `arc_a580_20261203_175331.log`; A770 not measured yet): **12.0–13.6 fps** (`73–84 ms/frame`) in cutscenes and **6.5–6.9 fps** (`145–154 ms/frame`, `3.5k–3.9k` draws) in the heavy outdoor/boat scene (`0` TDRs). Remaining hotspots to push outdoor >10 fps:

- [ ] **Optimize remaining heavy compute kernels on DG2:**
  - `5dc3b25986622949` (water compute: up to **`38.5–40.6 ms`** in the heavy boat scene `F#3540`), `915ed81ea580a276` (`6.4–8.3 ms`), `87df99711607dd60` (`6.9 ms`), and `0a5ecfee6b79e13b` (`6.0–20.0 ms`).
- [ ] **Remaining host CPU & dynamic slot tuning:**
  - Further trim `draw_encode(thr)` / `submit_prep` per-frame work and monitor `dynamic descriptor slots` headroom under 1M-capped heaps (`145k/262k` free in `175331.log`).

### Priority 2 — Remaining Refused Pipelines (`0x80070057`) & Quarantined Shaders (`warm-bad.txt`)
See [docs/ARC_A580_SHADER_PLAN.md](ARC_A580_SHADER_PLAN.md) for exact hashes and root causes:
- [ ] **25 pipelines requiring `AtomicInt64OnTypedResourceSupported`** (24 `PS_*AlphaPrepass*`/`PS_WindshieldWiperMask` mesh pairs + `CS_VisHair` `#b6df66af105d8b2d`): evaluate raw-buffer / 32-bit split emulation on Xe-HPG.
- [ ] **4 Wave64 LDS compute shaders & 2 FP64 water compute shaders**: safe Wave32 lowering without `VICTORY_WAVE_WIDE` + paired-FP32 emulation for hardware without FP64.
- [ ] **5 `warm-bad.txt` compute shaders + `CS_ShadowRenderTiled`**: DXIL size/`phi` reduction and SIMD16/8 unlocking so Intel IGC compiles them in `< 5 s`.

### Priority 3 — Multi-GPU Testing & Ray Tracing / BVH (Future)
- [ ] **Community Hardware Matrix:** Collect reports on Intel Arc A380 / A750 / A770 (A770 16 GB: build, tests and capability probe done, in-game pending), Battlemage B570 / B580 (where FP64 / SER / OMM / cache sizes differ), Intel Arc iGPUs (Meteor Lake / Lunar Lake), NVIDIA, and AMD on Windows 10 & 11.
- [ ] **Ray Tracing / BVH (`VICTORY_BVH_BUILDER=1`):** Re-enable incrementally only after VRAM headroom (`<= 7.2 GB`) and baseline FPS targets are met, maintaining strict Xe-HPG RTU/SLM L1 isolation (no `groupshared` in `RayQuery` kernels, `MaxRecursionDepth = 1`).

---

## Mandatory Verification Checklist for Pull Requests

```powershell
cargo xtask policy
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test -p victory-shader --lib
cargo test -p victory-gpu --lib --features xess -- --test-threads=1
cargo test --workspace --locked
cargo build --release -p victory --features xess
```
