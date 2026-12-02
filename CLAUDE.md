# CLAUDE.md: VIctory-8050S working notes

Read this first. It is the hand-over between sessions: what this fork is, how
to build, run and measure it, everything found so far (with numbers), the
traps, and the plan. Keep it current: when something is found, measured or
decided, update the relevant section here **and** the README, then commit.

## 0000000000000000000000. RESUME HERE (2026-12-01 night): black flicker = OUR TEXTURE QUEUE

**Performance experiment (2026-12-02):** ported the opt-in dominated raw-SRV
load reuse pass from `lobomfz/VIctory-xmem` (`VICTORY_SHADER_OPT=191`); default
shader optimization remains 63. Unit tests pass. Muted `state-bench` intro
runs (`linux/bench-scene.sh ... 20`) were not a valid A/B: first run median
339 ms/frame while translating 4,306 shaders; repeated after termination,
median 48 ms and last-seven median 46 ms, with 4,639 translations now cached.
The historical default was 39-41 ms, but it is not a controlled comparison.
The user reported lighting initially broken, then improving as shaders warmed;
visual correctness is not verified. **No performance gain established. Keep
the pass opt-in; do not make it default.** Do not spend another run on this
without a fully warmed, controlled A/B and explicit run budget.

**Intro profile and page-mapping A/B (2026-12-02):** baseline
`run-1796215681` had a last-seven median of 41.0 ms; its timeline samples
averaged 42.4 ms at 75 s and 38.9 ms at 95 s. One 62.9 ms frame spent 16 ms
in the title's `CopyPageMappings` callback. Three alternating 20-line runs
per setting, all with `VICTORY_MAP_THREADS=1`, compared default mapping (A)
against the grouped path forced on one thread (B):
`A1/A2/A3 = 41.0/41.8/43.3 ms`,
`B1/B2/B3 = 45.1/44.6/44.4 ms` (last-seven medians). Median of those
medians: 41.8 ms A vs 44.6 ms B; each B run was slower than its paired A run.
The diagnostic's median 5-second p99s were 116/113/110 ms A and 303/138/179
ms B; machine memory pressure varied. The experimental `VICTORY_MAP_BATCH`
path was removed after this measured regression. Do not retry without a new
hypothesis.

**VirtualProtect hotspot profile and failed optimization (2026-12-02):**
added opt-in `VICTORY_PROTECT_TRACE=1` source counters. In
`run-1796247415`, 25 five-second intervals recorded 593k alias calls
(29.4 s accumulated call time), 763k unguard calls (37.3 s), 247k guard
calls (4.7 s), and 22.4 s of aggregate guard-lock wait. These are summed
thread times, not wall time. The run was memory-pressured (1.2 GiB minimum
available, game swap up to 2.0 GiB); treat this as a hotspot signal only.
Three state-bench A/B runs tested deduplicating repeated blocks before
unguarding: last-seven medians A = 42.1/40.5/41.3 ms and B =
42.2/40.9/41.8 ms (overall medians 41.3 vs 41.8 ms). Available RAM bottomed
at 2.1-3.2 GiB, with 1.9-2.1 GiB game swap. The candidate was removed; no
5 ms performance gain was established. Do not retain or pursue this
deduplication without a new hypothesis.

**Further frame-time experiments (2026-12-02 late):** on the isolated
`perf-experiments-20261202` branch, batching adjacent `VirtualProtect`
changes initially hit a read-only write (`run-1796251644`). A per-block
fallback allowed the A/B to complete, but last-seven medians were
A = 40.9/41.5/40.9 ms (overall 40.9) and B = 41.7/41.1/40.6 ms
(overall 41.1); p99s varied inconsistently and B's worst frame was 927 ms
vs A's 818 ms. The candidate was removed. `VICTORY_VIEW_GUARD=0` was also
rejected: comparison captures showed a detached head/neck in B
(`run-1796253114`) but not control (`run-1796252953`). No optimization is
retained; the experiment branch was restored to baseline. Do not disable
alias guards or batch protection changes without a new correctness argument.

**PLAN NOW (2026-12-02, after room1; code first, no run until reported;
the user hands code steps to Sonnet subagents):**
1. **Reserve re-arm implemented and verified in the updated build.** In
   `resource.rs`, after a settled reserve sees a >=64 MB target increase,
   keep the 256 MB margin plus growth since the last settled baseline, capped
   at the original remaining reserve. The reserve state is mutex-protected
   because room checks can run concurrently. `let_go_idle` still requires
   idle time and no list/slot references before releasing a host copy.
   **run-1796199677:** after settling at 1,163 MB host-written targets, growth
   to 1,240 MB re-armed the reserve from 256 to 333 MB (256 + 77), with
   `room=true`, 0 refusals and 0 evictions; it settled back to 256 MB at
   1,241 MB. The user reported seeing no more yellow parts in this
   debug-colored run; no F8 capture was made. Earlier run-1796199122 used the
   stale installed build and is not evidence for this fix. Next: do step 2's
   missing-colour attribution, then repeat the diagnostic capture in step 3.
2. Magenta source: F8 images show magenta on vehicle windows/bodies. The old
   counters were not comparable: stale counts are candidates found, not slots
   actually nulled; memory-away counts were timeout hits, not confirmed
   nulls. Added diagnostic colors/counters: orange = stale blanking, blue =
   unmapped-memory timeout, magenta = generic texture-view failure; queue
   lines now report actual nulled slots by cause. Do not change the nulling
   rule until a capture identifies the cause. No separate null-on-copy-eviction
   path was found: `let_go_idle` requires the host copy to have no other
   strong references, so a descriptor-held copy prevents eviction. The first
   updated-build run (`run-1796203210`) ended normally at the wrapper's
   7-minute limit; its only F8 pair (frames 4583-4584) shows no colored
   textures. The old run's 6,098 stale and 39 unmapped counts are null
   operations; its 20.1M generic count is repeated calls, not unique slots.
   The next diagnostics also count markers successfully installed vs. unable
   to color, so don't interpret the old generic count as visible failures.
   The later direct run is reviewed below; it still did not capture the
   affected vehicle windows in a diagnostic color.
3. If a vehicle window turns yellow or magenta again, press F8 while it is
   visible. The yellow stand-in means the texture slot has no host copy yet;
   it does not by itself distinguish unmapped memory from other upload waits.
   Keep the nulling rule unchanged until the affected window is tied to a
   cause-specific marker.
4. After the affected slot is attributed and fixed, verify in a normal
   session without colors that the black road/flicker is gone, then update
   README.
Budget: stop and report if a step does not give a measured improvement.

**Longstanding airborne-geometry issue; severity clarified (2026-12-02):**
the user confirms this has existed all along. Random triangles flicker
through the air, appear to connect unrelated objects in the world, and can
obstruct the entire frame. This is the previously untraced planes/geometry
corruption, not the road's missing-texture symptom. No captured frame or cause
yet. When visible, capture with F8 and trace the affected pixels per
operation; compare the responsible draw/dispatch and its vertex, index, mesh,
or indirect data before changing texture-queue policy.

**Graphics-copy fixes ported from `lobomfz/VIctory-xmem` (2026-12-02,
code-only; no game run):** uploads now track GPU-written texture
subresources, so a later title-memory refresh can still fill other mips
without replacing prior copy/resolve output. Partial `CopyTextureRegion`
operations conservatively protect their whole destination subresource;
resources with more than 64 subresources conservatively protect the whole
texture. Copy and resolve subresource indices are translated when the host
copy starts at a cropped mip. Compatible placed-view propagation is
available behind `VICTORY_PLACED_COPIED=1` (off by default); its temporary
copy buffer is kept through submission. `VICTORY_KEEP_GPU_WRITTEN=0` restores
the previous whole-texture upload behavior. The four edited Rust files pass
Windows-target `cargo check`; focused Windows-target tests compiled and the
mask/index tests passed under Proton. Runtime graphics behavior remains
unverified. Do not start a game for this until the user authorizes a run.

**Latest cause-color run (2026-12-02, `null-live`, `run-1796204773`):** the
direct, no-sound run captured F8 pairs 2078-2079, 5119-5120, 5625-5626, and
7154-7155. Frames 2078-2079 show a narrow bright-yellow line along the house
fascia and beside an upstairs window. It is consistent with the yellow
waiting-texture stand-in, but the pane itself is not yellow and the exact slot
is not identified; the nearby queue reported 2 waiting-for-memory slots.
Other captures show no clear diagnostic color on vehicle windows (the
windshields remain dark/ordinary). Their nearby waiting counts were 18, 98,
and 15, which do not imply a visible marker. Marker-operation totals are
cumulative, not per-slot or per-pixel evidence. No underlying nulling/upload
policy has been changed.

**room1 (2026-12-02, run-1796196491, user's drive with the room fix 66e21d0d,
VICTORY_MISSING_COLOR=1, 8 F8 presses):** much better. Refusals 76k in 10 min
(queue1: 592k in 4), "held back" 0 at nearly every queue line, title-filled
copies up to 4.2 GB (2.4 before). 7 of 8 shots: no yellow. BUT frame 13263
(07:36:43): the whole bridge road solid yellow. At that moment targets grew
(host-written 1,322 -> 1,373 MB) and `targets_room_kept` re-armed the FULL
reserve (256 -> 1,698 MB, targets_settled=false for ~30 s): +41k refusals,
title-filled 3.9 -> 2.3 GB in one burst (eviction + let-go of the road's
copies). Next fix: on target growth, keep only the growth plus a margin, not
3 GB minus alive. Magenta: every shot has some (player's rear window, later
whole cars/trucks 0.2-0.6% of pixels; queue1 shots 0%). The old stale count
is candidates detected, not confirmed nulls, so this run did not attribute
the magenta.

**Magenta capture review (2026-12-02):** `room1/frame-13061.png`,
`frame-13263.png`, `frame-13515.png`, `frame-14032.png`, and
`frame-15452.png` show magenta missing-texture regions on vehicles (rear
windows, bodies, trucks). The queue log near the corresponding captures
reported cumulative stale candidates of 121,239, 125,786, 129,471, and
145,313, versus 26, 28, 28, and 44 memory-away timeout hits. These are not
actual null counts, so the apparent difference does not identify the
pictured slots. The latest run (`run-1796199677`) has no F8 captures; the
next attribution must use the new colors on the updated build.

**First cause-color run (2026-12-02, `run-1796203210`):** completed normally
after 7 minutes; F8 at frames 4583-4584 captured a parked pickup with no
colored regions. The queue reported 6,098 stale null operations, 39
unmapped-timeout null operations, and 20,120,271 generic texture-null
operations. Generic operations can repeat and are not unique missing slots.
Added cumulative counts of debug markers installed or not colorable to the
next build. This run does not reproduce/attribute the vehicle magenta.

**CONFIRMED 2026-12-02 (run queue1, run-1796195818, user's highway drive,
VICTORY_MISSING_COLOR=1, F8 at frames 5396/5458/5616): yellow = slots HELD
for want of room on the card.** New queue line at each press: held 3,260 /
336 / 4,813 and the shots match (5616: overpasses, barriers, verges solid
yellow; 5458: little yellow). Real "waiting for their memory" only 13-146.
"no room for more" from 07:18:29 (1 min after load), 592k refusals by the
end. Card 6,974 of 8,406 MB in use, yet no room: room() counts a 3 GB
target reserve, so title-filled textures get ~2.4 GB (19.7k alive) against
40 GB of title textures without a host copy; 160k let go / 42k made again.
Next: the policy fix (room()/reserve on this unified-memory machine,
held slots first), then one session to verify.

**Fix 2026-12-02 (room policy, built, not run).** Rule found: resource.rs
`room()`: (in use - own free blocks) + card_room_kept + `targets_room_kept()`
< 90% of budget. The 3 GB target reserve is not double counted, but it never
shrinks: with only 1.4 GB of targets alive 1.7 GB stayed kept for good. Changes:
(1) once the targets' bytes have not grown by 64 MB for 20 s, the reserve
shrinks to 256 MB (`VICTORY_TARGETS_ROOM_SETTLE_S`=20, 0 = old rule;
`VICTORY_TARGETS_ROOM_SETTLED_MB`=256); (2) refusals now make the sweep
(`let_go_idle`) let go copies idle 1.5 s (not 3-5 s) while in use >= 86% of
the budget, down to 83% (`VICTORY_TEXTURE_EVICT_FOR_ROOM=0` = old);
(3) refused slots are held at most 48 frames, not up to 256
(`VICTORY_HOLD_FRAMES`, 0 = old). Budget percent unchanged (90), SPARE_RAM
untouched. New log line every 5 s: "texture room: the inputs of the card's room
test" (budget, in_use, reserve, settled, title_filled, host_written, room,
refusals, evicted_for_room). Next session: refusals should stop growing after
the load, targets_settled true, room true, queue line's held count near 0,
yellow gone; if in_use stays under budget but memory/freeze trouble returns,
raise SETTLE_S or SETTLED_MB.

**Update 2026-12-02 (plan step 1, read from run-1796159010, code only):**
- The old "waiting for their memory" count included slots uploaded whole and
  waiting for a recheck, so it was inflated. The queue line now counts them
  apart ("uploaded whole and waiting for a recheck"), plus "held back for want
  of room on the card" and refusals since the start (HEAP_TEXTURES_REFUSED).
  Diagnostics only, behaviour unchanged.
- YELLOW means a texture object slot with no host copy yet (host.rs `later` /
  descriptor.rs `waiting_texture`), not unmapped memory.
- Likeliest cause of the yellow/black road: the card is full of textures. In
  run-1796159010: "the card has no room for more" from 21:05:03, 1,206 passes
  refused, 139k textures without host copy; `heap_textures` holds refused
  slots up to 256 frames. Not yet proven per slot.
- Magenta candidate: Rule::Start stale blanking of tiny textures within 4 KiB
  (203k slots made stale).
- Next: one user session with the missingcolor setup, reading the new queue
  line (held/refused counts while the road is yellow); then a policy fix
  (room() / the 3 GB target reserve made aware of unified memory, or
  prioritise held slots).

**State:** `main` = latest commit, installed (diagnostics build). Tree clean.
`git stash@{0}` = the two no-benefit experiments (probe-light cap
VICTORY_AMBIENT_PROBE, RT resolves left out VICTORY_RT_RESOLVE); user has
not decided drop/keep. The user applied tune-memory.sh earlier.

**Cause of the black flicker (roads, barriers, ground), MEASURED in the
user's sessions (details in the subsections of the section below):**
1. dump1: black highway deck has albedo G-buffer EXACTLY 0 -> not lighting.
2. roadbox (per-draw albedo boxes): the only writer there is ONE draw,
   `MS_VS_TransformLit_a21df8c7` + `PS_TexturedDeferred_62941270` (pixel
   d4f7cbbbf181e452, ExecuteIndirect kind 10); it writes 0 in black frames
   and grey asphalt in good ones, same bindings: its material textures are
   picked by index (bindless).
3. missingcolor (`VICTORY_MISSING_COLOR=1`): road/verge stretches turn
   YELLOW = slots **waiting for their texture's memory** (never uploaded);
   the draw writes ~(229,227,0). Car rear windows, trees and other objects
   turn MAGENTA = slots **made null**. Queue line: ~20k slots, 5,800-8,300
   "waiting for their memory" at every line.
   Magenta has two possible sources in descriptor/host.rs: (a) stale
   blanking `unmake_stale` (Rule::Start, `VICTORY_STALE_TEXTURES`; >5,000
   "a slot made null as stale" in that run, the logged ones tiny 16x11 f10),
   (b) `texture_slot_gone` (memory unmapped 3 s -> null,
   VICTORY_TEXTURE_AWAY_MS). Both show magenta now.

**Plan agreed with the user (next session, code first, no run until
reported):**
1. Yellow: find why those slots think their memory is unmapped
   (descriptor/host.rs, draw.rs `heap_textures`, `texture_slots_remapped`;
   suspects: page-pool aliases from CopyPageMappings, tiled/streamed mips,
   the mapped-check itself). Fix -> upload them.
2. Magenta: give `texture_slot_gone` its own colour (e.g. blue) in
   `missing_colors` so one session tells (a) from (b); then fix the rule
   that nulls valid textures (if stale: Rule::Start too eager?).
3. Then one user session (missingcolor setup, below) to verify.

**How sessions run now (user's way, works):** the user asks, Claude starts
their save with sound: `DRIVE_AUDIO=1 <env> linux/drive.sh <label> 60` with
run_in_background (NOT `&`/nohup: no notification then); user presses F8
(VICTORY_CAPTURE_KEY) and closes the game. Setups used:
- texture colours + albedo boxes: `VICTORY_MISSING_COLOR=1
  VICTORY_TRACE_TARGET=1280x720 VICTORY_TRACE_FORMAT=27
  VICTORY_TRACE_BOX=780,640,64,16,880,470,64,16,280,600,64,16
  VICTORY_BIND_CACHE=0 VICTORY_CAPTURE_KEY_FRAMES=2`; analysis
  `linux/check/picture/boxchanges.py <dir> <frame> <x,y>` + the PNGs.
- end-of-frame dumps: `VICTORY_DUMP_TARGETS=1 VICTORY_DUMP_RAW=1
  VICTORY_CAPTURE_KEY_FRAMES=3` (~1 GB disk/frame). Albedo = first target of
  the 6-target G-buffer draws (f27), lit scene f10.
- DO NOT use `VICTORY_CAPTURE_BURST` (whole images per pass): does not fit
  in RAM beside the game (burst1 lost the GPU device and reset the desktop's
  GPU clients; burst3/4 cut every frame). Kept, with a memory budget.
Disk: ~52 GB free (logs/burst1,3,4 deleted 2026-12-02; burst2 kept: its perf dumps of the freeze).
Fixed today: capture read-back overrun (`mapped_rows`, crashed a dump).
The ops listing of the FIRST key frame is cut to 1 op (known, not fixed).

## 000000000000000000000. (2026-12-01): black flicker plan and the capture tools

**State:** `main` = 2c0a5f48 installed. Glass disco sparkles: DIRTY FIX on by
default (shader_cache.rs GLASS_DIRTY_FIX, `VICTORY_GLASS_DIRTY_FIX=0` off),
user: "borderline acceptable, keep it". Two experiments with no visible
benefit are in `git stash` (2026-12-01; ask the user: drop?): probe-light cap
`Role::Probe`/`VICTORY_AMBIENT_PROBE` (ambient.rs, draw.rs) and the foxhound
port leaving out `CS_RaytracingResolve_*` (`VICTORY_RT_RESOLVE`, pipeline.rs,
draw.rs, ambient.rs `is_rt_resolve`, plus a NaN guard on `found` in ambient's
light resolve). The user applied `sudo linux/tune-memory.sh` (2026-11-30).

**Black flicker (roads, walls, shirt; night and day): the plan, agreed with
the user.** Stop guessing; trace a frame where it shows.
- Ruled out (tested): texture slots (VICTORY_MISSING_COLOR), clear bits,
  bent cones, shadow-mask denoiser, CS_TraceShadowRays_Checkerboard, the
  upscaler (FSR4 too), NaN, all-zero new shadow maps (VICTORY_DEPTH_FIRST_CLEAR,
  committed fb4d5f04: the clear runs, flicker stays). Black is in-range dark,
  so a NaN/huge scrub does not catch it either (the glass scrub test showed
  the method misses in-range values).
- What the drives lack: images BETWEEN passes (F8 saves only the final
  picture + ops listing), a capture on the black frame itself (a patch lasts
  ~2 frames, the user's reaction 5-10), and the same view black and fine.
- Step 1 DONE (2026-12-01, type-checked + built, NOT yet run in game):
  **`VICTORY_CAPTURE_BURST=1`** (capture.rs `burst`): captured frames (F8 via
  VICTORY_CAPTURE_KEY, or VICTORY_CAPTURE_FRAMES, which now takes ranges
  `a-b`) are traced pass by pass: whole snapshots after every draw/dispatch
  of the 1280x720 f10 lit scene and f27 albedo (TRACE_TARGET/TRACE_FORMAT
  override; TRACE_FORMAT takes a list now); F8 captures 8 frames
  (`VICTORY_CAPTURE_KEY_FRAMES`). Bind cache is off in traced frames
  (`capture::tracing_now`). Each frame's snapshots are written at its
  present after a wait for the card (`trace_flush`; snapshots tagged for
  the next frame wait: before, consecutive frames could be written before
  they ran); a snapshot equal to the last of its texture is a line in
  `trace-<frame>-same.txt` instead of a file; log line "pass-by-pass
  snapshots written" (count, same, MB). TRACE_MAX (600, per pending set)
  still caps memory (~7.4 MB per f10 snapshot). Analysis:
  `linux/check/picture/burst.py <dir>` (pairs: newly dark/lit px),
  `<dir> <frame>` (snapshots in run order), `<dir> <bad> <good>` (first
  pass turning the black/fine mask dark, per texture; BOX=, DARK=, RES=).
  The experiments (probe cap, RT resolve) were put in `git stash` so
  the build is main + the tool; `git stash pop` brings them back.
  **First use FAILED (run burst1, user's save, store interior, 2026-12-01):**
  F8 at frame 2184; 2184 partial (10 snapshots), 2185 whole (581, 2.3 GB),
  2186 hit TRACE_MAX 600 (pass list cut) and then the card was lost:
  MemAvailable fell to 130 MB, kernel "Not enough memory for command
  submission", device removed; the desktop's GPU clients (Hyprland, browser,
  terminals) were reset too. No valid black/fine pair (2186 incomplete).
  **Do not use the burst as it is.** Before the next try: snapshot only
  after ops that bind the texture for writing (target/UAV; most of the 600
  are unchanged copies held in read-back memory), a byte budget per frame
  far below free RAM, 2-3 frames, and free each frame's buffers at once.
  **Fixed (2026-12-01, type-checked + built, not yet run):** after a draw
  only the list's current targets are copied (`targets_set` drops the old
  ones at each set_targets), after a dispatch only the list's UAV-bound
  textures (`trace_after(.., draw)`; bindless UAV writes are not seen);
  `budget`: per frame VICTORY_TRACE_MAX 600 / VICTORY_TRACE_MB 1024, and
  nothing while available memory < VICTORY_TRACE_FREE_MB 3072; a refused
  snapshot cuts the frame (log warning + `trace-<frame>-cut.txt`, burst.py
  warns). F8 burst = 3 frames. Next: one bench test (sound off, ask
  first), check memory.txt and the per-frame MB, then the user's session.
  Run burst2 (user's save, 2026-12-01 18:4x-18:55 local): game FROZE at
  17:55:05 UTC (log silent after it, memory sampler kept going, available
  ~1.6 GB, no amdgpu error); F8 was never pressed, so not the capture.
  User: stop for now. Freeze not analysed (perf dumps in logs/burst2/perf).
  Run burst3 (user, F8 at frame 4693): no crash (available >= 3.1 GB), but
  4694/4695 cut at 1 GB: the albedo (f27) was copied after each of the
  hundreds of G-buffer draws (291 snapshots in 4695, all f27, the lighting
  never reached). Fixed (built, not run): `VICTORY_TRACE_ONCE` (burst: 27)
  = such targets are copied once when a list stops drawing into them
  (set_targets or HostList::close, `capture::list_closing`).
  Run burst4 (user, 9 F8 presses): albedo fix works (27 f27 snapshots, not
  291), but frame 1290 still cut at 1 GB after 132 lit-scene (f10, 7.4 MB)
  snapshots, still in the middle of the passes; every later press got 0
  snapshots: available memory was 2.4-2.9 GB, under the 3 GB floor. **Whole
  per-pass images do not fit beside the game on this machine.** Proposed
  next: reduce each snapshot on the card to a coarse map (8x8 blocks:
  share of dark pixels + mean luma, 160x90, ~57 KB) with a compute shader
  of ours, so hundreds of passes cost tens of MB; full-res only for a few
  passes afterwards via VICTORY_TRACE_BOX.
  **Run dump1 (user, daytime elevated highway, F8 with VICTORY_DUMP_TARGETS=1
  VICTORY_DUMP_RAW=1 VICTORY_CAPTURE_KEY_FRAMES=3): BLACK CAUGHT, frames
  7432-7434 (road deck + concrete barriers black in sunlight, several
  frames).** Albedo G-buffer (0xc5e74c320, f27, the 6-target G-buffer
  draws' first target) is EXACTLY 0 (rgba 0,0,0,0) on the road (97% of the
  road area <= 2), lane markings/car/overpass fine; so the road's material
  draw reads an all-zero texture or writes 0: texture/material side, NOT
  lighting (for this case). Lit scene 0x72ca6810 (f10). 7432's ops listing
  is cut to 1 op (first key frame: known bug), 7433's is whole but its dump
  lacks most 1280x720 targets. Second press crashed the game: capture.rs
  read pitch*height of a read-back buffer whose last row is unpadded ->
  fixed (`mapped_rows`, also screenshots and tracers).
  Next: F8 with VICTORY_TRACE_TARGET=1280x720 VICTORY_TRACE_FORMAT=27
  VICTORY_TRACE_BOX=<a road box, e.g. 860,600,64,64> VICTORY_BIND_CACHE=0
  (small boxes after every draw: names the road's draw, its pixel shader
  and tables), then that draw's texture slots (VICTORY_LIST_SLOTS=<pixel
  hash>): null / waiting / uploaded-but-zero.
  **Run roadbox (user, 6 presses, boxes 780,640 / 880,470 / 280,600 64x16
  of the albedo after every draw): THE BLACK ROAD IS ONE DRAW.** Frames
  6876 and 6936 (black highway): in every box the only write is
  `MS_VS_TransformLit_a21df8c7` + `PS_TexturedDeferred_62941270` (mesh
  da22b2adfd4f76d3, pixel d4f7cbbbf181e452, ExecuteIndirect kind 10, ~80-135
  a frame), writing rgb 0, alpha 26. In frame 5761 (road fine) the SAME
  draw writes grey asphalt (~147,139,125, alpha 26) at the same boxes. Its
  bindings are the same shape in both (only per-frame constant addresses
  differ): its material textures are picked by index inside the shader
  (buffer s0+688 182 MB, heap), so the zero comes from the data: a bindless
  texture slot of the road's material that is null/waiting/unuploaded, or
  its material record. Tool: linux/check/picture/boxchanges.py.
  Next (one user session): VICTORY_MISSING_COLOR=1 (magenta = slot made
  null, yellow = waiting for memory, cyan = upload stand-in): if the black
  road turns a colour, it is our texture queue (descriptor/host.rs,
  draw.rs heap_textures); if it stays black, the texture holds zeros or the
  material index points wrong.
  **Run missingcolor (user, 9 presses, VICTORY_MISSING_COLOR=1): CAUSE
  FOUND.** Whole road/verge stretches turn YELLOW (= slot waiting for its
  texture's memory); the same draw (PS_TexturedDeferred_62941270) writes
  albedo ~(229,227,0) where it wrote 0 before. Car rear windows MAGENTA
  (slot made null). So the black road = our texture queue: slots of the
  road's material textures stay "waiting for their memory" (never
  uploaded), shown as black. Known since drive1: 2,900-6,500 slots waiting
  for memory at every memory line. Next (code, no run): why those slots
  think their memory is unmapped (descriptor/host.rs, draw.rs
  heap_textures, texture_slots_remapped; suspects: page-pool aliases
  (CopyPageMappings) and tiled/streamed mips the check does not see as
  mapped), then upload them.
- Step 2 (unattended first, no user time): bench-city.sh night spawn with
  BENCH_DRIVE=80-200:W reproduces the black blotches (runs cityblack,
  citytrace); trace a stretch of frames with a still-ish camera, find a
  frame pair black/fine at the same pixels, and list per snapshot the first
  pass whose output turns those pixels dark (albedo dark -> material/texture
  side; albedo fine and lit dark -> lighting/shadow pass). Order snapshots by
  their list's SUBMIT line, not seq. Delete trace-*.raw after (disk).
- Step 3: one city drive by the user with F8 burst (counts against the drive
  budget; announce, sound on per their rule for drives) only if step 2 does
  not reproduce the road/wall case.
- Budget: agree with the user first; stop and report if a step does not
  name the pass. Expectation: likely a pass fed by ray-traced inputs
  (rays_miss) -> then a narrow DIRTY FIX like the glass one, real fix = RT.

## (2026-12-01) DISCO SPARKLES ARE MADE IN b37565055f2f7d3b (user watched)

**Bisected (user watched, intro, 2026-12-01): ALL sparkles gone with
`b37565055f2f7d3b:572c=bf8201d0/38bc=7ebe0280/3e20=7ebe0280/6d48=7e7c0280,7e7a0280,7e780280`**
= reflection-probe loop skipped + spot (v95=0 at 0x38bc) and point (0x3e20)
lights zeroed + light-probe result v62/v61/v60 zeroed (0x6d48). Green ones were
the light-probe part (green sum v61 = v27*v4). NOT the causes: frozen probe
direction (6358), roughness floor 0.1 (15ac), area/second-shape lights.
Each remaining source reads ray-traced inputs (probe atlas, lamp shadows).

Rainbow flicker inside glass is GONE with VICTORY_SKIP_PIPELINES=b37565055f2f7d3b
(intro run-1796125502, 11-13 draws/frame dropped; user confirmed). Not fixed by:
probe-light cap (VICTORY_AMBIENT_PROBE), NaN/over-64 scrub of the lit scene
before bloom/TAA (reverted: it blackened real bright pixels, sparkles stayed,
so they are in-range values), leaving out CS_RaytracingResolve_* (foxhound
port, VICTORY_RT_RESOLVE). Next: bisect the shader's blocks with the ready
patches (user watches): reflection-probe loop `b37565055f2f7d3b:572c=<s_branch
to 0x5e70>` (sums zeroed before it, clean skip; quad lane pick by v_mbcnt +
quad average = per-pixel colour noise candidate), local light loop
`2a90=<s_branch 0x5328>`, sun block `1d1c=<s_branch 0x2654>`.

## 00000000000000000000. THREE CAUSES MEASURED FROM EXISTING CAPTURES (2026-11-30 night, no game run)

Supersedes the "next" items of the section below where they differ.

**1. The freezes are the kernel reclaiming memory inside our GPU-memory
allocations.** `linux/perf/stall-waits.py` (new) on drive 3's 4.1 s dump
(logs/drive3/perf/ring.data.2026113020142379): non-idle CPU samples fall from
~1,400 to ~85 per 250 ms for 4 s; every thread of ours sleeps on a futex,
except `victory-aside` and `victory-views`, which sit in `drm_ioctl` ->
page allocation -> `__alloc_pages_slowpath` -> (a) `try_to_free_pages` ->
`zswap_shrinker_scan` -> `swap_write_submit` -> `wbt_wait` (zswap writing to
the swap partition, throttled) and (b) `try_to_compact_pages` ->
`migrate_pages` (TLB flush IPIs). kswapd0/kcompactd0 busy beside them. Since
boot: allocstall_normal 1.4 M, compact_stall 761 k. System: zswap on
(shrinker on), swap = NVMe partition, vm.min_free_kbytes 67,584,
watermark_scale_factor 10, THP always/defrag madvise. So the "783 ms heap
buffer pass" is a victim (it makes buffers = allocations), not the cause;
the same explains "slow when VRAM is nearly full". Demand exceeds RAM:
game RSS 7-10 GB + GTT up to 15.7 GB + desktop (Chrome was running) in 30 GB.
- Mitigation, no code: `sudo linux/tune-memory.sh` (new; `undo` restores):
  min_free 512 MB, watermark scale 200, zswap shrinker off, wbt off. Close
  the browser while playing. Verify on one drive: `memory.txt` now has
  `allocstall`/`compactstall` per 2 s (drive.sh), and count stall dumps.
- Fix, code: (i) no GPU-memory allocation on a frame's path: host buffers
  and textures cut from heaps reserved at start and never given back (today
  the pool frees blocks when RAM is low and remakes them: 86k textures,
  7.6 GB in a city drive); a fixed cap of our card memory (~10-11 GB), our
  own LRU inside it. (ii) less memory: title buffers in place through
  udmabuf (step 5b: private title memory as sections), windows gone with it.

**2. Daytime sun shadows beyond the near range are ray traced by the title.**
`linux/check/picture/shadowpasses.py drive2/frame-10984-ops.txt` (new): the
frame runs `CS_RaytraceShadows_Mixed`, `CS_RTDistantShadowTrace32_Tiled`,
`..TemporalUpsample4X32`, `..LeakPlug32_Tiled`, `CS_RTDistantShadowCopyDepthHalfRes`,
`CS_IrradianceCache_ShadowTrace_WithFar`. `cascades.py` (new): the sun atlas
is 1280x5120 D16 (4 slots of 1280), and ALL four slots get draws in every
drive frame (drive2: 681/308/1145/147; drive3: 599/402/675/130): the
cascades are not empty and culling is not the cause. The atlas is read only
by forward `PS_Textured_Eight_*`, `CS_RaytracingResolve_*` and two unnamed
programs, never by `VS_TiledLighting`. With `rays_miss()` every ray misses,
so everything past what the Mixed pass takes from the map is unshadowed.
**Do not dump cascades (old task 2): it is the ray-tracing cluster**, with
the glass flares/probes, interiors, light through walls, glowing eyes.
Night uses another chain (`CS_GenerateShadowMasks_Checkerboard_NoHair`,
`_HairOnly`, `CS_TraceShadowRays_Checkerboard`, `CS_DenoiseShadowMaskLDSPacked`,
`CS_ShadowMaskPrunePrescalarizedLightMask` on the 7680x90 mask; 3,394 draws
into 768x768 and 787 into 256x256 D16 maps a frame): the night black flicker
is in there; f8dump's frame pairs (maps + mask, raw) are not analysed yet
(zero-run next step: diff 1418 vs 1419 per target).

**3. Upstream is no shortcut for ray tracing**: 479 commits ahead (138 in the
shader crate), its ray/shadow-named commits are about host copies, not the
structure builder.

**4. Night black flicker: all-zero shadow maps (C, from f8dump, no run).**
Local lights' maps are D16, cleared to 65535 (far). In every dumped night
frame 20-40% of them are ALL ZERO (3/16, 6/24, 4/10) = "everything in
shadow"; 0xc506ef7d0 is zero and untouched in 1418 and drawn (661 draws) in
1419. A new host texture is zeros; whether lights sample such a map before
its first draw is not proven (bindless reads are not in the listing). Change
(UNTESTED in game, type-checked): a depth texture's first use in a list
clears it to 1.0 (resource.rs FRESH_DEPTH, list.rs ensure_state; log "a
depth texture's first use"; `VICTORY_DEPTH_FIRST_CLEAR=0` = before). Verify
unattended: bench-city BENCH_DRIVE=80-200:W as run cityblack, A/B the switch.
Depth clears are not in the ops listing (only CLEAR RTV): add if needed.
A in code: NOT changed. The pool's rule (free empty blocks under 8 GB
available, pool.rs ram_to_spare) was itself a measured anti-swap change;
test `VICTORY_SPARE_RAM_GB=3` on a drive with the new allocstall counters
before touching it. The user applied tune-memory.sh (2026-11-30 night).

Plan proposed to the user (awaiting their choice): A memory/freezes (above),
B ray tracing made to work: offline validator of dumped structures (node
layout as RADV's radv_bvh.h; boxes contain children, no NaN, brute-force rays
agree) to tell builder from traversal, then speed (the builder's writes need
no copy-back: the CPU never reads them), C night flicker from f8dump, D
planes need the user's corridor capture (F8 ops listing was 1 op in drive3:
check the capture key's listing first). F8 listings of drive3 frame-2184/2185
are truncated to one op; 4945/5814/6316 are whole.

## 0000000000000000000. RESUME HERE (2026-11-30, end of day): facts, not guesses

**User feedback at the end (important):** the user is frustrated: days of
work, two weekly limits used, no visible fix; too much guessing (skip a
pass, look, repeat), heavy captures that missed, runs started without
asking. Next session: ONE problem at a time, the one with a MEASURED cause,
with a hard time/run budget agreed with the user; when the budget is spent
without a verified improvement, stop and report. Ask before every run the
user would see; announce each launch.

What is MEASURED (details in the sections below):
1. **City freezes (1-5 s):** in drive3 (run-1796065745) the 4.1 s stall at
   19:14:18.7-22.8 UTC coincides with "the pass over the heap's views per
   frame: 783.9 ms looking at slots" (normally ~8): the heap BUFFER pass
   (draw.rs ~930, `look` -> `mirror(index, handle, for_draw = true)` for
   every buffer slot, making host copies of title buffers on first use). In
   drive2's 4.8 s stall title-main spun in its fence poll (title+0x4fb0c03,
   title base 0x6fffed270000) with every other thread idle. **Recommended
   first task:** time that pass's parts (new buffer copies made: count,
   bytes, slowest; resource creation; copies) and spread or avoid the
   work; verify on a city bench run (logs show it without the user).
2. **Memory:** drive2 swapped out 6.4 GB in 10 min, ~4 GB available
   throughout (game RSS 7-10 GB + the card's memory in the same 30 GB).
3. **Black flicker is NOT texture slots** (VICTORY_MISSING_COLOR=1: patches
   stayed black). Not: clear bits, bent cones, shadow-mask denoiser,
   CS_TraceShadowRays, the upscaler (FSR4 too), NaN.
4. **Daytime: no sun shadows beyond ~5 m from the player** (user's recording
   logs/rec2min/jpg, every frame numbered; frame 1880: a near-black
   branch-shaped patch mid-road for one frame). Deterministic in every
   daytime frame -> the second task: dump the cascade shadow maps of a
   daytime frame, see which cascades are empty and why. Likely the same bug
   as the black flicker (shadow maps), unproven.
   The attempt with a copy of the user's save (runtime/state-bench-day,
   run dayshadow) never reached the world (no in-game lines): bench-city's
   Enter presses probably do not fit that save's menus; check before reuse.
5. **Glass flares:** the probe light (CS_Primary_* SH records, rays all
   miss), not the glass shader; needs working ray tracing. Paused.

User sessions: city drive budget 3, **1 used** (drive3); drive2 and the
2-min recording (rec2min) were separate sessions. City drives with sound
(DRIVE_AUDIO=1), everything else sound off. The intro corridor planes
(minutes 3-4) need the user to walk there; not looked at yet.
Capture folders kept (runtime/logs): drive2, drive3 (perf stall dumps, F8
shots), rec2min (+jpg), f8dump (3.8 GB raw target dumps of 4 night frame
pairs 1418/19, 1550/51, 1670/71, 1853: shadow maps of a night street scene
are in there), tbox (ops listings only). Disk ~64 GB free.

## 000000000000000000. (2026-11-30 late): glass PAUSED, textures / black flicker / frame drops / planes

**User (2026-11-30, after two days on the glass without a visible fix): stop
the disco/glass work for now.** Priorities now: (1) textures flickering black,
loading late, low quality; (2) everything flickering black at times; (3) big
frame drops while driving (down to ~1 fps); (4) "planes": large flat
surfaces in odd colours through the air (user shots: a red plane over the
road and player, a grey wall rising through the street, a dark see-through
wall with red windows in the sky). The user offered ONE 10-minute drive.

Glass, everything learned (details in the sections below):
- Fixed: 64-lane host pixel waves (pswave32, victory-sandbox 4dd3744): the
  NaN glass and most flares.
- Left: (a) flares on glass in daylight/indoors = the irradiance probes'
  light (CS_Primary_* -> SH records -> b375 0x5858-0x5f54, squared): far too
  bright because every probe ray misses without built ray-tracing
  structures; the glass shader computes it right. Fix lives in the probes'
  rays (structure builder or an honest indoor stand-in), not in b375.
  Unconfirmed: the BVH_BUILDER=1 comparison run was killed for low memory.
  (b) rare NaN sparkles (tens of px in some frames): light-probe green sum
  (v61/v4) and v49; not located further.
- Tools: flags.py taps (many registers per run), VICTORY_CODE_PATCH,
  VICTORY_TRACE_ONLY, VICTORY_WATCH_SLOTS; analysis scripts in linux/check/glass.

From the user's session run-1796061706 (19:01, city): frame lines median 55
ms, p90 95, max 1,407 ms. Dropped draws (panel DROP 120-1,200) are all stages
of the ray-tracing structure builder (off): not the planes. Texture queue:
~9,000-10,000 slots, 44-997 due (oldest up to 177 frames since written),
**2,900-6,500 "waiting for their memory"** (looked at, memory not mapped,
never uploaded) at every line.

**Planes repro (user, 2026-11-30): in the intro, walking through the corridor
after the opening scene (minutes 3-4), many surfaces glitch through the
scene.** NOT unattended: the player must walk there (user will do it about twice),
with sound off; F8 captures + a tracer on a frame with a plane.

Texture A/B (intro, lookdef vs VICTORY_TEXTURE_LOOK_MS=100): last look to
upload 1,000 -> 166 ms median (mean 5.2 -> 1.9 s), but written-to-shown for
slots that waited for memory stays ~8 s median (mean 12.6 vs 10.3 s): most of
the wait is before the memory counts as there. Next: is it really unmapped
that long, or does the check miss mappings (GPU page-copy aliases, levels
never streamed)?

**User drive 2 (run-1796063752, logs/drive2, 2026-11-30 19:36-19:46 local =
18:36-18:46 UTC in the log), highway, sound on:**
- Black flicker = **road asphalt goes black in whole mesh sections** (sharp
  edge across the road), for at least 2 frames in a row, many times a second
  in the city (user); lane-marking decals on it stay sunlit, so it is the
  asphalt's colour (albedo) reading 0: a null/zero texture, not lighting.
  F8 shots 11030/11079/11183/11258 black, 10983/11150/11225/11292 fine.
- Memory: 6.4 GB swapped OUT during the 10 min (1.64M pages), bursts of
  120-300 MB per 2 s; MemAvailable ~4 GB the whole time; game RSS 7-10 GB
  (+1.8 GB swapped) and the card's memory (GTT) lives in the same 30 GB.
- Stalls (12 dumps, 0.8-4.8 s): NOT reclaim on our threads. In the 4.8 s one
  (18:44:10.7-15.5 UTC, the log silent) the machine is idle; only title-main
  runs, spinning at title+0x4fb0c03 = its MONITORX fence poll (title base
  0x6fffed270000): **it waits for a fence of ours; our threads sleep**. So the
  card (a very long job or a GPU-side wait for a memory value) or a missing
  signal. No amdgpu error in dmesg. Next: log flights that take > 500 ms on
  the card (lists, shaders, waits in them) to see what the card did.
- Frame lines in drive 2: preparing 55.7 ms/frame on the submitting thread in
  busy stretches (copies 14.6 ms 60 MB, textures 5.9 ms), title GPU time 55-82
  ms/frame by its timestamps.

**City drive 1 of 3 (drive3, run-1796065745, VICTORY_STALE_TEXTURES=0):**
black roads/house walls still there -> stale blanking is NOT the cause.
Stall 4.1 s (19:14:18.7-22.8 UTC): "the pass over the heap's views: 783.9 ms
looking at slots, 772.6 ms waited for at the lists' close" (normally ~8):
the heap BUFFER pass (draw.rs ~930, `mirror(.., for_draw=true)` per buffer
slot, which makes host copies of title buffers on first use) took ~4 s in one
frame. Relay waits for the card and landings were all < 0.7 s. Next: time
the buffer-copy creations in that pass (count, bytes, slowest), spread/avoid.

**Black flicker reproduces UNATTENDED** (bench-city.sh + BENCH_DRIVE=80-200:W,
night, near spawn; run cityblack, screenshots every 3 s): the player's shirt
gets irregular black blotches (2391, 2736, 3265, 3495); 3204 a dark rectangle
on the road whose top/right edges meet the character (the street light's
light missing there). Not textures: a screen-space lighting/shadow step
(tiled light lists or a screen-space shadow marching through wrong/stale
depth). Probably also the black road sections / house walls of the drives.
Run citytrace: per-draw lit-image snapshots on frames 2300..3300 step 125.

**Black flicker hunt (2026-11-30 night), ruled out with the user watching the
bench walk:** texture slots (VICTORY_MISSING_COLOR=1: new switch, blanked
slots magenta, waiting yellow, placeholder cyan; the flicker stayed BLACK),
integer clear bits (VICTORY_CLEAR_UINT_BITS=1), skipping bent cones
(117143a2/3811b073), the shadow-mask denoiser (0ea6fac3: much noisier, so
the mask feeds it), CS_TraceShadowRays_Checkerboard (559d9f01; *_Mixed
0873f80d never runs), the upscaler (FSR4 too), NaN in the lit image (1 px).
**User's 2-min recording (logs/rec2min/jpg, every frame, numbered):
daytime: NO shadows beyond ~5 m from the player (trees, poles, houses cast
none; only the player's), and frame 1880 shows a near-black branch-shaped
patch mid-road for one frame.** So the far sun cascades are empty and
sometimes hold garbage for a frame; night: street lights' shadow maps the
same way. Next: dump the cascade shadow maps of daytime frames (run
dayshadow, copy of the user's save in runtime/state-bench-day) and find why
the far cascades get no casters (culling CS_BatchCull* / indirect counts /
the cascade draws MS_VS_CascadeShadows_*).

Drive tooling (new): `linux/drive.sh <label> [minutes]`: user's own save,
catch-stalls beside it, panel on, **F8 = capture key** (VICTORY_CAPTURE_KEY,
capture.rs key_poll: screenshot + ops listing of the next 2 frames into
logs/<label>, log line "the capture key was pressed"), game closed N minutes
after the world loads.

## 00000000000000000. GLASS FLARES FOUND (2026-11-30, evening 2): probe light, not the shader

New tool: `linux/check/glass/flags.py <at> <exec sN|-> <mask> <ch0> <ch1> <ch2> <ch3>`
writes a tail AT the tap point (the rest of the program is dead) that checks up to
11 registers per channel and packs one bit each into MRT0: class mask (`207`
NaN/inf, `3:` NaN, `204:` inf), `H30000:` value > 30000, `=vN` raw, `=u:sN`
int as float. `live.py <at>` lists registers read later; `flagdec.py <dir>
<frame> ${=R}` decodes (**zsh: `${=R}`, plain `$R` does not split**).
Patches + register lists: patches/flag[A-E].*. Tap with exec `-` after an exec
restore (a tap with s62 reads lanes outside the probe block: garbage).

Results (intro, glass b375):
- The visible flare is the green bottle on the table (base3 frame 1540: a
  quarter-screen green bloom star), huge finite values, not NaN.
- Tap E (0x6dd0, > 30000): v49/v47/v46 = the irradiance-probe colour
  (0x5858-0x5f54): SH records (half floats, 56 B each, buffer 0x1BB4E0000,
  229,376 B, table s0+224) evaluated for the normal, x s30, accumulated as
  sqrt, normalised and squared. Records are written by
  `CS_Primary_PrefilterAndIntegrateIrradianceSH` (5ed77e9e8f084dea) and
  `CS_Primary_ShadeCopy` (4a1a6cda9de2974b) from the 2304x576 R9G9B9E5 probe
  radiance (slots 819/889 really are R9G9B9E5 placed views, format 67, checked
  with VICTORY_WATCH_SLOTS). So the glass shader is right; the "Primary"
  probe light it reads is far too bright: its rays all miss without built
  structures (rays_miss), so indoor probes see the daylight sky.
- NaN: rare (tap A: 17 px with the light-probe green sum v61/v4 inf/NaN, 73 px
  v49; taps C/E: none). Second, smaller issue.
**Next:** confirm with ray tracing built (`VICTORY_BVH_BUILDER=1`) that the
bottle stops flaring (run shotbvh with VICTORY_CAPTURE_FRAMES 1400..1900 step
20 next to a default run; the first attempt was stopped by Claude Code for low
memory before the intro). If confirmed, the fix is in the Primary probes'
rays (a working structure builder, or an honest stand-in for indoor probe
visibility), not in b375.

## 0000000000000000. RESUME HERE (2026-11-30 night): how to continue

**User's instruction for this work: "Start with it all": work through the
whole plan without stopping and without asking (the user asked "why did you
stop?" when a turn ended after a commit). Order: (1) glass NaN/sparkles
(below), (2) phone screen in the intro (section 0000000000, "Phone, later":
PS a5d8f39892a63276 writes flat navy), (3) vanishing objects, (4) textures
late/black, (5) black planes, (6) interiors wrongly lit, (7) the wrong
texture on her hoodie (heap audit on such a frame). Runs on state-bench are
allowed (bench-scene/exp.sh do that), sound off, one run at a time, never
`&` from a foreground call; delete trace-*.raw after each analysis (disk
92% full, ~75 GB free). Commit + push (`git push personal HEAD:main`) after
each finding, update this file.**

State: `main` = 72b44010, installed in the runtime (VICTORY_BINDLESS_ALIAS
off by default). Tree clean.

### Glass: exact next step
NaN on glass is not in the light loop (exit 0x5330) nor the reflection
probes (exit 0x5e74). Remaining part of b375 to bisect, in order:
1. 0x6d54 (`s_mov exec_lo, s30`, 4 B): light-probe result v62, v61, v60
   (normalised, x v27 factor). Tap: export v62,v61,v60 + v28.
2. 0x6dcc (`s_mov exec_lo, s32`): after a second image_sample_lz (0x6db4,
   texture at s[8:9]+0x1340, scaled by s24) that REPLACES v62/v61/v60 for
   lanes with v11 == -1 (a fallback, e.g. sky/ambient).
3. 0x6e98: after the s52 material branch (0x6e40 skips a material-record
   lookup when s52; s52 = (s75 == 0xffff) ? exec : 0, restored from a
   VGPR-lane spill that unspill already turns into s_mov s52, s109).
4. 0x6ea0..0x6f50: v_log_f32 of (1 - v24) clamp, v_rcp_f32 of a constant
   s0 (rcp(0) = inf if the constant is 0!), fog-like math; then up to the
   colour sums at 0x7218 (earlier tap F found NaN there) and the final mix
   0x7514.
Judge against the unpatched baseline base3 (frames 1480/1520/1540: NaN
0/15/0 px, a green glass object ~800 px at 65,504 in 1540). NaN pixels are
few and shift by run: tap several frames, count NaN per channel.

### How to make a tap (recipe)
Python snippet as in linux/check/glass/patches/tap*.txt generation (see the
heredocs in git history of this session or copy tapW's logic):
```
T, END, AT = 0x7514, 0x7584, <tap offset>
mov = lambda d, s: 0x7E000200 | (d << 17) | s          # s: 256+n for vN, n for sN
cvt = lambda d, s: 0x7E000C00 | (d << 17) | s          # v_cvt_f32_u32
log = lambda d, s: 0x7E000000 | (d << 17) | (0x27 << 9) | s   # v_log_f32
w = [0xbefe033e, <4 moves into v11,v10,v9,v8 (MRT0 r,g,b,a)>]
w += [0x7E000000 | (d << 17) | (1 << 9) | 0x80 for d in (0, 31, 18, 17)]  # MRT1 = 0
w += [0xBF800000] * ((END - T) // 4 - len(w))
simm = ((T - (AT + 4)) // 4) & 0xFFFF
print('b37565055f2f7d3b:%x=' % T + ','.join('%08x' % x for x in w)
      + '/%x=%08x' % (AT, 0xBF820000 | simm) + ',bf800000' * (words_at_AT - 1)
      + '/7510=bf810000')
```
- `0xbefe033e` = s_mov exec_lo, s62 (exec before the light branch; needed
  when tapping inside a branch). `7510=bf810000` = s_endpgm before the tail
  (only tapped pixels export; else "a hardware SGPR input"). Pad the tapped
  instruction's extra dwords with s_nop (bf800000); instruction sizes from
  b375.s. Moves overwrite v8-v11: order them so no source is clobbered.
- SOP2 opcodes: s_mul_i32 0x26, s_bfe_u32 0x27 (literal 0xFF + (width<<16|off)).
- The translator refuses descriptor address/format reads; size reads work.
- Run: `VICTORY_TRACE_ONLY=b37565055f2f7d3b VICTORY_CODE_PATCH="$(cat
  linux/check/glass/patches/X.txt)" TRACE_MAX=2000 linux/check/glass/exp.sh
  <label> 1480,1520,1540 26` (~4 min, background). Check the run log for
  "shader does not translate" (then the patch is wrong) and
  "VICTORY_CODE_PATCH: ... words=N".
- Analysis: `python3 linux/check/glass/chans.py <logs>/<label> <frame>
  name1,name2,name3,name4` (NaN / >=1000 per channel per draw),
  `vals.py` (most common exported tuples), `maxs.py` (tapL texel maxima),
  `e5.py` (R32_UINT as RGB9E5), `r11.py` (R11G11B10 snapshots).
  Logs dir: ~/.local/share/victory-sandbox/runtime/logs.

### Facts learned this session (keep)
- trap3/trap8 latches (v_cndmask at 0x5308) were inverted; all "light
  index" conclusions from them are void.
- The probe texture the glass samples (bindless entry 819/889) is the
  R9G9B9E5 view of the 2304x576 R32_UINT written by CS_Primary_SpatialFilter
  (27eda70a) and copied by alias copies for table readers; its values (up to
  ~4,500, x s38 = 8) are the engine's own; IrradianceCache R11G11B10 atlas
  1280x2560 max 4,480. Large indoor probe light = no ray-traced visibility
  (suspect; test with VICTORY_BVH_BUILDER=1).
- Other R9G9B9E5-over-R32_UINT bindless views exist: 640x360, 2048x512,
  1280x320, 768x192 (log line "a texture picked by index lies in the memory
  of a texture the host renders to").
- f32 denormal MODE is not modelled; DXIL carries no fp32-denorm-mode
  (dxil-spirv would honour "fp32-denorm-mode"="ftz" on the entry function:
  bitcode.rs writes attribute groups 1-4 only). Not needed for the glass.

## 000000000000000. (2026-11-30 late) glass sparkles, bisected

Taps (VICTORY_CODE_PATCH, patches in linux/check/glass/patches, analysis
chans.py / vals.py / maxs.py / e5.py / r11.py) on b37565055f2f7d3b, intro
frames 1480/1520/1540. A tap that leaves from inside a branch needs
`s_mov exec_lo, s62` first in the tail and `7510=bf810000` (s_endpgm before
the tail), else "a hardware SGPR input" (the normal path reaches the tail
without the tapped SGPRs); SOP2 s_bfe_u32 is op 0x27 (0x26 = s_mul_i32);
descriptor address/format reads are refused by the translator.
- **Light loop clean**: at its exit (0x5330) all sums v33-v41 finite in every
  glass pixel (0 NaN, max ~1,900); loop range at entry (s68/s10/s70) sane.
  The trap3/trap8 latches were INVERTED (VOP2 v_cndmask = vcc ? src1 : src0)
  and a guard against empty light masks changed nothing: drop that theory.
- **Reflection-probe sums clean** at 0x5e74 (0 NaN; some 1,000-5,000).
- **Light-probe loop** (0x67c4-0x6c90) samples a bindless R9G9B9E5 view
  (heap entry 819 or 889 by run) of a 2304x576 R32_UINT texture the
  irradiance passes write (CS_Primary_SpatialFilter 27eda70a / ShadeCopy
  4a1a6cda); scaled by s38 (8 in most draws): sampled light up to ~6,600
  per texel, the source holds up to ~4,500 (32k texels >= 1,000, median 0):
  the engine's own HDR light, very likely too bright without ray-traced
  visibility (the irradiance cache's rays all miss). Weights (v12) normal,
  no denormals (f32 MODE is not modelled; DXIL declares no denorm mode).
- Bindless placed views over host-written targets are filled from title
  memory (draw.rs heap pass); new switch `VICTORY_BINDLESS_ALIAS=1` copies
  them from the target at the close of every list that used it. No
  measurable change (A/B 2+2 runs): title memory there is near-current
  (copy back). Kept off.
- Unpatched baseline (base3, same frames): NaN 0/15/0 px, a green glass
  object with ~800 px at 65,504 (1540). NaN is still not located: it is
  NOT in the light-loop or reflection-probe sums at their exits.
**Next:** tap between 0x6d54 and 0x7514 (light-probe result v62/v61/v60 at
0x6d54, the s52 material path 0x6e0c-0x6e98, fog/final mix) in the frames
where base3 had NaN; and compare the irradiance cache with RT on
(VICTORY_BVH_BUILDER=1, slow) to see if the huge probe light goes.

## 00000000000000. (2026-11-30 evening) glass, what is left

User's task: fix the lighting so glass does not glow by itself; for all
glass ("universal"), no workarounds. Keep going until fixed.

**State:** main cause fixed (section below: 32-lane pixel waves via
victory-sandbox 4dd3744 + translator v4 eba76a61; warm-up done for v4).
Recordings for comparison: runtime/logs/screenrec-20261130-0751.mp4 (before)
and screenrec-fixed-20261130-1345.mp4 (after). The sphere now reads as a
glass ball. **Remaining:** small coloured sparkles that change every frame
on some glass (the jar/glass on the diner counter, mesh 8678d3f4; a few dots
on the sphere), at night ~1:18-1:24 in the fixed recording. Measured at the
same frames (1480,1500,1520,1540,1740,1750,1760; run base2): NaN px 45/0/36/
4/12/11/14, huge (>=1000) px on small objects 0/10/178/21/19/0/0.

**Eliminations done with the fix in place (same frames):**
- all local lights skipped (patch 0x2a90 = s_branch 0x5328): NaN mostly gone
  (6 and 2 px), huge on the sphere still ~54 px -> the light loop still makes
  most remaining NaN.
- sun block skipped (0x1d1c = s_branch 0x2654): sphere huge 54 -> 0-2; BUT
  tap P (0x2658) shows the sun block writes nothing at the sphere (v55 = 0
  there), so this is probably a side effect of changed control flow, not the
  sun math. Unresolved.
- reflection-probe loop skipped (0x572c = s_branch 0x5e70): huge 228 -> 8 in
  total, NaN moved to the jar (64 px at 1540). Its sums are zeroed before the
  branch (0x56a8-0x5718), so not uninitialised quad reads.
- light-probe loop skipped (0x66f0): useless (its sums stay uninitialised).
- Light records (s0+480, 384 x 512 B) equal title memory; ambient map
  (CS_AmbientMap 98888f39, 128x128 RGBA16F) has no NaN.
- Recording trick "v_min_i32 v38, s89, v38" at 0x5310 is CONTAMINATED where
  the sun block runs (v38 holds its float); with "2648=7e4c0280,bf800000"
  (v38 = 0 after the sun block) it should be clean, but rec8 still showed
  positive huge values in pixels that cannot have them: not understood.
  In the GLSL (dxil-spirv of the translation) the accumulators are set in
  both branches of the sun if, so "uninitialised sums" is not the answer.

**Next (in order):**
1. NaN latch with clean start (trap3 + 2648 patch = linux/check/glass/patches/trap8.txt, was
   started, stopped by the user): tells whether NaN pixels are NaN from the
   first light (then: before the loop) or which light index precedes it.
2. Look at the remaining light-loop differences console vs host: helper
   lanes take their OWN value in first-lane reads (translator helper_own,
   GLSL `helperInvocationEXT() ? own : WaveReadFirstLane(...)`); on the
   console helpers get the wave's value. Try VICTORY_HELPER_OWN=0 (needs a
   warm-up: in the cache key) on base2 frames.
3. Reflection-probe loop 0x5858-0x5e6c (v_mbcnt lane bits pick a probe
   sample per quad lane; quad average 0x5e74): check v_mbcnt lowering
   (host lane index vs prefix count) for pixel waves.
Method: linux/check/glass/ (exp.sh = traced intro run with
VICTORY_TRACE_ONLY, tap.py/trap.py patch generators, tr2.py/ch.py/px.py/
idx.py/sumrun.sh analysis, b375.s = disassembly). Always judge against a
baseline at the same frames (shots shift by run); delete trace-*.raw after
(1.7 GB/frame). Never launch runs with `&` from a foreground call.
Unrelated, seen today: a blocky dotted pattern on her hoodie at frames
1560/1600 of one run (wrong texture, known open item).

## 0000000000000. GLASS FIX (2026-11-30 afternoon): pixel shaders in 32-lane waves

**Cause of the glass NaN found and fixed:** the console runs pixel shaders in
32-lane waves; RADV ran them in 64-lane waves (vkd3d-proton cannot ask a
size for fragment shaders). The glass's forward light loop (b375...) is a
scalarized loop over a wave-wide light range (subgroupMin/Max/Or, first
lane): two console waves in one host wave mixed their counters and masks,
iterations ran with garbage light indices, read records outside the 384
lights and lit glass with NaN/inf. victory-sandbox 4dd3744 adds
`RADV_PERFTEST=pswave32` (VICTORY_PS_WAVE64=1: RADV's choice). Sphere:
100-350 NaN px/frame -> 0; whole forward pass over 9 frames: 1 NaN px.
It must be set on the Linux side (victory.exe's env does not reach RADV).
Also (eba76a61, translator v4): reads of lanes the host does not run take
the reader's own value (VICTORY_ABSENT_LANES); not the cause on its own.
Tools used: in-place patch "v_min_i32 v38, s89, v38" at 0x5310 (+ v38 = 0 at
0x2648) records the least light index per pixel; garbage = negative.
**Still open:** huge (not NaN) values on some glass in daylight shots (a
green glass object flares over a quarter of the screen in clean1 frame
1500); suspect the sun specular block (0x1d18-0x2654: GGX with roughness
clamped at 0.001, sun shadow). Windows at 1,000-10,000 look like real
daylight.

## 000000000000. GLASS "DISCO" HUNT (2026-11-30 day): where the NaN comes from

User: all disco objects are glass (the "plasma globe" is an unlit glass
sphere on a red stand by the diner door); must be fixed for all glass.
Pixel shader b37565055f2f7d3b (PS_Textured_Eight_e0305669, ~59 draws a
frame: the forward glass/transmission pass) with mesh ba8d52f4/8678d3f4,
target the lit scene (f10) with DUAL-SOURCE blending (src 1, dst SRC1_COLOR;
alpha dst SRC1_ALPHA): out = MRT0 + dst*MRT1.
Tools (diagnostics; see shader_cache.rs / capture.rs):
- `VICTORY_CODE_PATCH=<hash>:<off>=<w>,<w>.../<off>=...` writes words over
  that pixel program's code before translation (not cached). Job-tmp
  `tap.py <at> r g b a` makes a patch: jump at <at> to a tail at 0x7514 that
  moves 4 registers into MRT0 (v11,v10,v9,v8) and ZEROES MRT1 (v0,v31,v18,
  v17; without that the dual-source blend adds garbage); pads 8-byte
  instructions with s_nop. In-place patches (v_add vD, vX, vD instead of an
  accumulating v_fmac) sum a per-light value over the whole light loop.
- `VICTORY_TRACE_ONLY=<hash>` (+ TRACE_AFTER, TARGET 1280x720, FORMAT 10):
  whole-texture snapshots only before/after that shader's draws (target put
  back to render-target state). Job-tmp `tr2.py <dir> <frame>` lists each
  draw's changed pixels/bbox/NaN; `ch.py <dir> <frame> <op>` per channel.
  The sphere is ~770 px, bbox ~50x40 near screen centre in frames
  1500-1540 (shifts by run); capture 7 frames 1480..1600; ~1.7 GB of raw
  snapshots per frame: delete after analysis (disk filled once).
- Mesh pipelines now print their blend state in the ops listing.
Findings (baseline: ~100-350 NaN + ~100 pixels >= 65504 of ~770 at the
sphere):
- Final mix (0x7514+) and the 3D fog-volume samples are fine (tap A).
- NaN/huge already in the lighting sums v19-21 (tap B), in the colour sums
  at 0x7218 (tap F), in the light-loop outputs (spec v36/37/39, diffuse
  v49 inf) right after the loops (tap G). The probe loop (0x67c0) and the
  2x2 quad averaging after it are NOT it (adds 0 at the sphere).
- Inside the main light loop (0x29b8-0x532c): per light, the geometric
  factor v95 and the light colour v98/v94 carry NaN/huge (taps H, I).
- Not it: FORCE_NOCONTRACT_MATH quirk (no change), zeroing v95 of the rect
  (0x49c0), point (0x3e20), second shape (0x41dc) or common spot path
  (0x38bc) branches (NaN stays): so the NaN also enters through the light
  colour. v_fma_mix clamp/inline constants, VOP3P decode, FMad (fused in
  dxil-spirv) checked: right.
- NEXT (was running when stopped for low memory, a stray game from a
  shell-`&` launch was the hog): patch 0x5058 = movs skipping the two
  per-light texture factors (image_sample_l at 0x4d14/0x4d20, light
  cookie/profile textures picked by index s87/s88 from the light record):
  `b37565055f2f7d3b:5058=7ec40365,7ec2035d,7ebc035c,7eca0365,7eba035d,7eb8035c`.
  If the NaN goes, those indexed textures are stale/wrong (heap slots), a
  port bug, not shader math. Never launch runs with `&` from a foreground
  call (it survives and eats memory).

## 00000000000. RESUME HERE (2026-11-30, after the night session)

Task: keep fixing the picture bugs for real (stand-ins only as such, and
called workarounds). Open, in the user's priority: objects vanish and fade
back in; textures late / flickering black / staying black; huge black
planes; disco lights; interiors wrongly lit; intro: phone screen blank,
black flickers on her glass, "everything else that looks off".

**User feedback after the night (2026-11-30):**
- **Correction (user, later 2026-11-30): disco lights are still pretty bad,
  and sometimes not just coloured pixels but huge bloom blobs** (so the
  flares are NOT gone; the NaN/65,504 pixels from the forward pass still
  reach bloom at times). A full-screen recording of a 3-min intro run is in
  runtime/logs/screenrec-20261130-0751.mp4 (run-1796021498.log; grim+x264,
  ~25 fps) to find such moments. At 1:07 (diner, waitress + protagonist):
  the plasma globe on the counter (behind her chin, screen ~1110-1200 x
  680-740) is a clump of saturated blue/white blobs with red, magenta and
  green specks, its pattern changing every frame, at times a magenta-white
  flare off its left side; ceiling lights top right a blown-out warm strip
  with a red fringe, a blue sliver next to it. Same lamp as the NaN-alpha
  pixels from b37565055f2f7d3b. The ceiling lights are fine (user, comparing
  with a console screenshot of the diner: crisp 4-tube panels in both); the
  smeared strip at 1:07 is just them out of focus/at an angle.
  **"Plasma globe" was a wrong guess (user: there is no plasma ball on the
  console).** cu0 frame-1580 (wider shot) shows the object: a glass ball on
  a red pedestal by the door, most likely a gumball machine (glass globe
  full of coloured balls). On our build it glows: the coloured balls come
  out as blue-white blobs with red/green/pink specks and flares. So an
  unlit object is rendered as a light source: b37565055f2f7d3b /
  PS_AlphaTransmission (glass) write huge/NaN values for it, it is not a
  lamp being too bright. Other spots in the same shots: a blue dot on the
  ceiling, green dots at a table (cu0 1550), a background man's white
  glowing eyes; check those against the console too. Every "plasma globe"
  below means this object.
- (Earlier report, superseded:) disco lights got better (no more screen-wide flares), but light sources
  and other reflective objects now show **a bunch of tiny coloured pixels
  inside them** ("still looks incredibly off"). Likely the same root as the
  NaN / 65,504 pixels the forward pass writes at lamps (see below): bloom no
  longer spreads them as much, but the pixels themselves are still wrong.
  Reflective objects too: check the glass pass (also writes NaN) and the
  reflection images.
- Black planes: not fixed, never caught in a capture. Ask the user for a
  time/place when they see one; possibly helped by the port-2 fix (stale
  slots read by index), unverified.

**State of the code** (`main`, installed = e10c0c25, diagnostics build):
defaults changed tonight: port 2's fallback scans every changed heap page
each frame; glossy light bounded after CS_SpatialFilter* (stand-in; eyes
and diner floor better). Shader cache warmed for the default and for
VICTORY_RDNA_FLOAT=13 and =0.

**Next steps, in order:**
1. Coloured pixels at lamps/reflective objects: find the instruction in
   `b37565055f2f7d3b` (forward emissive, PS_Textured_Eight_e0305669) that
   makes inf/NaN. Plan: replay that one draw alone (bufdump its buffers and
   constants, as the Formula replay did for a compute program) or a CPU
   emulator of its ISA (`shader-info --disasm`; linux/check/formula/emu.py
   is a compute-only starting point). Same for the glass pixel shaders
   139ebdf08050bc7c / f3d99ee2d6047d47 (black glass flickers).
2. Phone screen: the video target is right; the forward emissive draw over
   the screen (PS a5d8f39892a63276) writes one flat navy. Dump its material
   constants (Cbv s2+0, 512 B) and find which index/UV it uses.
3. Vanishing objects: still no repro in bench runs; needs a capture of an
   event (ask the user, or long still-camera city runs with
   VICTORY_CAPTURE_EVERY_MS and linux/check/picture/vanish.py).
4. Wrong texture on her hoodie seen once (cu0 run): run VICTORY_HEAP_AUDIT
   on such a frame.

Method that worked tonight: VICTORY_THIN=0 + VICTORY_TRACE_AFTER=1 +
VICTORY_TRACE_FORMAT + VICTORY_TRACE_MAX on one listed frame, order the
snapshots by SUBMIT lines; count NaN/huge per snapshot. Shots shift between
runs by tens of frames, so use whole-texture snapshots, not fixed boxes.
Judge every claim over 2+ runs with warmed caches (an unwarmed run shifts
the cutscene and misled once tonight).

## 0000000000. NIGHT SESSION (2026-11-30, unattended): what was found and done

User's list for this session: everything in 000000000 below, plus (added
during the night) the protagonist's phone screen in the intro, black
flickers on her glass, glassy heavily reflecting eyeballs, "everything else
that makes the intro look off".

Done (on `main`, defaults):
- **Renderer port 2's fallback looks at every changed heap page each frame**
  (port_descriptors.rs check_budget/check_every; was 16 pages every 8
  frames' asking). Full fallback found ~660 view records/frame the patched
  stores miss (city, run fb1), ~80-100 of them in no draw's table (slots
  shaders pick by index); 16 pages found ~200, the rest late or never.
  Cost ~5 ms/frame on helper threads, frame time unchanged (55 vs 54).
  The "writer" attribution in those log lines is the last guard fault on the
  64 KiB block, not the record's writer (it named ucrtbase sse2_memmove and
  the title's allocator free-list stores: data, not records). Texture-queue
  backlog in the city did not change measurably (due 400-600 either way).
- **Glossy light bounded after `CS_SpatialFilter*` too** (ambient.rs
  Role::Filter, same bound VICTORY_AMBIENT_GLOSS as after the resolve). The
  resolve's bound was undone by the filter (diner floor box: 3 after the
  resolve, 11 after the filter, peaks 40, light around 0.5). Result, same
  shot before/after: her eyes brown with a normal highlight instead of
  blue-white glassy; diner floor sheen weaker. STAND-IN: the cause is rays
  that all miss (no structures), so probes see the sky indoors.

Found, not fixed (details for the next session):
- **Phone screen (intro ~frames 1215-1400)**: the phone shows a Bink video:
  `PS_BinkNoAlpha` (3bfe730f7e24ee1a) draws Y/Cr/Cb planes (R8, CPU-filled)
  into a 736x1280 sRGB target every frame, and that target HAS the right
  picture (ph5: "Driver account suspended"). No draw in frames 1300-1370
  reads it (not by table, no placed view of its memory, its one SRV slot is
  made right: VICTORY_HEAP_AUDIT). So the draw of the phone's screen itself
  is missing or reads something else. Not the failed pipelines below (all
  at startup). Next: find the phone-screen draw (box tracer at the screen's
  pixel once the tracer is reliable, see tools), and what it samples.
- **Device methods 0x1c8 / 0x218 always fail**: ~16k+ and ~2k+ calls, all
  within 2 s at startup (log lines at powers of two, and now after a pause).
  Their descriptions hold console ISA (word 5: RDNA code ending in
  s_code_end), a register blob (word 1, 28 B; for 0x218 threads 8,8,1:
  compute), a 20 B id/stage blob and a metadata table (word 7). A
  precompiled-pipeline prewarm; the title then makes pipelines the normal
  way. Upstream and DexNom don't implement them either.
- **Disco lights**: the lit scene (RGBA16F) has NaN in ALPHA exactly at the
  small lights (plasma globe, blue ceiling dot, red table light) and colour
  values up to ~11,800; several float targets top out at exactly 10,000 (a
  clamp). The 10,000 at the blue dot sits in a 1280x720 RGBA16F texture not
  written in that frame (a history): a NaN weight in a temporal pass would
  stick there. Colour packing is fine (v_cvt_pkrtz rounds toward zero).
  Next: which pass writes NaN alpha (needs the reliable tracer).
  **Narrowed later (dl5, whole-texture snapshots after every draw,
  VICTORY_TRACE_AFTER=1):** the lit scene (RGBA16F) is clean after the
  tiled lighting and gets its NaN-alpha / 48,000-65,504 pixels from the
  forward pass: pixel shader `b37565055f2f7d3b` (PS_Textured_Eight_e0305669,
  mesh ba8d52f4ea1a1bac and 8678d3f43fd2b498; the lamps) and the glass
  `PS_AlphaTransmission_eb34a03f` (pixel 139ebdf08050bc7c, f3d99ee2d6047d47),
  which adds NaN pixels too (black glass flickers?). NOT the translator's
  RDNA float shortcuts: with warmed caches VICTORY_RDNA_FLOAT=13 (no legacy
  shortcut) and =0 (none) still give 300-2,100 NaN pixels in diner frames
  (a first, unwarmed run suggested otherwise: the cutscene had shifted).
  65,504 is the largest half: the shader's value was larger (inf?) before
  the toward-zero packing. Next: replay that draw alone (inputs from a
  bufdump) and step the shader, or emulate it (linux/check/formula/emu.py
  style) to find the operation that makes inf/NaN.
- **Glass black flickers**: in the phone shot her back glass has jagged black
  patches near its rim in some frames (gf1 1222-1223, not 1245). The glass
  shader (`PS_AlphaTransmission_dc8b9b7f`) reads a 480x272 R32F
  "far-distance depth" from `CS_DownsampleFarDistanceTargetDepth`
  (4e65e4280be47b4b) that is 57% NaN; the NaN regions are the indoor
  surfaces, the finite ones where you see far through window/door; stays
  with VICTORY_RDNA_FLOAT=0. Inputs before the pass looked clean. Not
  resolved whether NaN there is the title's intent.
- **Shadow mask clear**: the tiled-lighting shadow mask (7680x90 R32_UINT,
  written by CS_GenerateShadowMasks*/CS_TraceShadowRays, read by all
  VS_TiledLighting passes) is cleared with float +inf. vkd3d-proton converts
  as PC D3D12 (saturate: 0xFFFFFFFF); if the console keeps the float's bits
  (0x7F800000) the readers see something else. Untested.
  Tested (switch `VICTORY_CLEAR_UINT_BITS=1`, off): integer targets cleared
  with each float's bits. 5+5 intro runs (cu0*/cu1* in logs): no visible
  difference in the diner's lighting. One default run (cu0, the first after
  a build) had a blocky camo-like pattern on her hoodie at frames 1490-1580
  (looks like another material's texture: a wrong bindless texture), none of
  the other nine. Not tied to the switch; the wrong-texture case is worth a
  look (heap audit on such a frame).
- **Phone, later**: the screen's lit pixel comes from a forward emissive draw
  (PS_Textured_Eight a5d8f39892a63276, mesh f2f6c9ab8aea0f06, op ~7880 in
  ph9) writing a flat dark navy (the video's background colour), no logo or
  text: as if it samples one texel (UV transform zero/stale in its material
  constants at Cbv s2+0, 512 B?) or a level that is one colour. Its textures
  come by index (`Srv s3+0: Descriptor` root + material constants), so the
  listing can't show which. The G-buffer there is written by
  PS_DeferredTextured (op 317/2924) with a dark albedo.
- **Ray tracing on (user's shots-city5)**: big black blotches on walls, bed,
  the character. Lighting bugs (sky light/reflections indoors, lights through
  walls and door slits: CS_TraceShadowRays' rays all miss) need working RT;
  stand-ins only until then.

Tools added (diagnostics builds):
- `VICTORY_TRACE_BOX=x,y,w,h[,x,y,w,h...]` with VICTORY_TRACE_TARGET and
  VICTORY_CAPTURE_FRAMES (+ VICTORY_BIND_CACHE=0, best with VICTORY_THIN=0):
  a box of every traced texture after every draw/dispatch,
  `traceboxes-<frame>.bin` (records: seq, resource, list, x, y, w, h, pitch,
  format, rows), `TBOX <seq>` lines in the ops listing; VICTORY_TRACE_FORMAT
  limits to one format. Analysis: linux/check/picture/tbox.py (NAMES=<file
  of "hash name" lines>). Each traced frame has its own read-back buffer,
  written out four presents later (one shared buffer was overwritten under
  late lists: early results were garbage). Order snapshots by their list's
  SUBMIT line, not by seq (lists record in parallel).
- `VICTORY_TRACE_AFTER=1` (+ VICTORY_TRACE_TARGET, _FORMAT, `VICTORY_TRACE_MAX`
  (600)): whole-texture snapshots after every draw/dispatch of the lists
  that bound the texture themselves (`trace-<frame>-<seq>-<res>-...raw`,
  `TRACE <seq> of <res>` in the listing). This found the forward pass above.
- Shader names: `strings -n 8 logs/shaders/<hash>.<stage>.cdxil | grep -E
  '^(CS|PS|VS|MS)_'`; a names file of all saved ones is quick to build.
  Disassembly: `victory-sandbox exec proton run 'Z:\victory\victory.exe'
  shader-info --disasm 'Z:\victory\logs\shaders\<hash>.<stage>.cdxil'`.
- Ops listing: targets carry `mem <title address>`; clears listed as
  `CLEAR RTV <res> <w>x<h> f<fmt> color [...] bits [...]`.
- `VICTORY_HEAP_AUDIT=1` (+ `VICTORY_HEAP_AUDIT_DIM=<w>x<h>`): at listed
  frames, slots whose record views a texture the host draws and whose host
  slot is not made from it, and placed views in such textures' memory.
- `VICTORY_WATCH_DIM=<w>x<h>`: every slot made from a view of a texture of
  that size (8-bit colour formats for placed views).
- "a texture picked by index lies in the memory of a texture the host
  renders to" (texture pass): all seen are R9G9B9E5 views of R32_UINT
  targets (the alias copy handles those).
- Device 0x1c8/0x218: description pairs dumped for the first calls.

## 000000000. RESUME HERE (2026-11-30): fix the picture bugs

The user's current task: **fix the picture bugs below for real** (they
were all there before this session; workarounds that only clamp outputs do
not count). Details and numbers of everything tried are in section
00000000 just below; this section is the plan.

### The bugs (user's words, with what is known)
1. **Objects vanish and slowly fade back in** (a trash can, trees; things
   that should stay). Caught: every-frame capture `logs/shots-fsr`, porch,
   still camera: a tree gone frames ~1751-1940, then fades in (dither).
   NOT ray tracing (same with VICTORY_BVH_BUILDER=1, `logs/shots-rtall`),
   NOT dstorage speed, NOT refused memory, NOT XMemGetWorkingSetStatistics
   (never called). Suspects: our texture/heap queue, the title's
   visibility/culling reading GPU results we land late or never, LOD swaps.
2. **Textures take ages to load; textures flicker between black and
   textured; some stay black.** User session run-1795985692: 500-1,700
   texture slots due at every memory line ("oldest written" up to 1,114
   frames ago), thousands "waiting for their memory", yet only ~35 MB/frame
   of the 192 MB staging budget used and no room refusals. Suspects:
   `draw.rs heap_textures` passing due slots over (unmapped, tabled,
   rechecks, the 250 ms span), `descriptor/host.rs texture_slot_gone`
   (memory unmapped 3 s -> slot made null = black; VICTORY_TEXTURE_AWAY_MS).
3. **Huge black planes glitching through the world** (also in the intro;
   user screenshots: wedges converging on a far point = vertices with
   broken positions, w near 0). Not yet caught in our captures.
4. **Disco lights**: small lamps flare over the screen; rainbow dots on
   glass/reflective things.
5. **Interiors wrongly lit** (intro diner, store): floor/tables sheened
   blue-white, white dots and light through door frames/slits, a
   background man's eyes glow. Stays with VICTORY_AMBIENT_GLOSS=0.3 and
   VICTORY_AMBIENT_REFLECT=0.3, so not those images. Suspect: local lights
   without their ray-traced shadows (the plasma globe on the counter lights
   the floor through everything).
6. Noise/flicker in general: much better with the title's own upscaler
   (now default), not gone.

### Done this session (defaults, all env-overridable; see 00000000)
- VICTORY_UPSCALER=6 Linux default (FSR4 falls back "NewBE", combs and
  flickers 2-3% of still pixels; =7 brings it back).
- victory_shader `rays_miss()`: without VICTORY_BVH_BUILDER=1 every
  image_bvh_intersect_ray misses (VICTORY_RAYS_MISS=0: walk unbuilt
  structures as before). In the shader cache key: **a different switch
  value needs `victory-sandbox warm` (~4 min) or every shader translates
  on the spot.** Warmed now: default, RAYS_MISS=0, BVH_BUILDER=1.
- ambient stand-in compiles under Wine (it never ran before), Role::Reflect
  caps CS_RaytracingResolve_* and CS_DeferredFallbacks*_SkyProbe output at
  2x the light around (hooked after Dispatch AND ExecuteIndirect).
- Windows of title memory over committed stretches (VICTORY_WINDOW_RUNS).

### Tools (diagnostics build)
- `VICTORY_CAPTURE_EVERY_MS=<ms>` screenshots by time (1 = every frame).
- `VICTORY_DUMP_TARGETS=1 VICTORY_DUMP_RAW=1 VICTORY_CAPTURE_FRAMES=<n>`:
  every target of frame n as PNG + raw (16-byte header w,h,pitch,format),
  NaN/Inf/huge counts per float target in the log ("bad values"), and
  `frame-<n>-ops.txt` (every op with shader hashes and tables; join lines
  with awk on `^[0-9]+ list `).
- `VICTORY_TRACE_TARGET=<w>x<h>` (+ CAPTURE_FRAMES, VICTORY_BIND_CACHE=0):
  raw snapshots before draws/dispatches binding a texture of that size.
  Only hooks target binding and table UAVs: caught 7 snapshots of the
  diner frame. **Next step for it:** a hook after EVERY draw/dispatch
  (draw.rs: after `self.drew(..)` and after `buffers_written()`), copying a
  small box (e.g. 64x64 around the artifact, `VICTORY_TRACE_BOX`) so
  memory stays small; then the first op whose box changes to the artifact
  names the pass.
- Shader names: `VICTORY_SHADER_SAVE='Z:\victory\logs\shaders'` saves
  containers; `strings -n 8 logs/shaders/<hash>.<stage>.cdxil | grep -E
  '^(CS|PS|VS|MS)_'`. 8,452 saved already.
- Analysis scripts in linux/check/picture/:
  ff.py (fireflies in raw dumps), tn.py (frame-to-frame flicker of still
  pixels), planes.py, corr.py (frame time vs VRAM), ffmap.py.
- `linux/bench-city.sh` (city bench save; spawn varies: porch, kitchen,
  street; BENCH_DRIVE="80-300:W" walks), `linux/bench-scene.sh` (intro;
  diner ~frames 1300-2000, cell ~2400+; same shots every run, timing
  shifts by tens of frames). Night: copy of the user's save in
  runtime/state-bench-night (loads daytime on the porch too).
- `VICTORY_DSTORAGE_LOG` streaming log (R/S/P lines; analysis in 00000000).

### User's ray-tracing session (2026-11-30, run in logs/shots-city5)
User's own save, VICTORY_BVH_BUILDER=1 VICTORY_BVH_QUARANTINE=0, inside
the house: **the disco lights are still there with ray tracing on**, so they
do NOT come from the missing rays (nor from rays hitting garbage): look at
the light/bloom/lens-flare passes themselves (the per-op tracer on a frame
with a flare; suspects: exposure/luminance passes, the bloom chain, the
title's lens flare reading a bright-pixel buffer, and a translation error in
one of them). With RT on, "everything flickers black and textures glitch",
so door-gap light and white dots could not be judged; RT on is not usable
as it is (159 ms/frame, black faces, black flicker). Keep RT off for the
picture work.

### Plan, in order
1. Texture queue (bugs 2, maybe 1): log per heap_textures pass why due
   slots are passed over (counters: unmapped, tabled, recheck-unchanged,
   budget/span stop) and the delay from "runtime mapped the memory"
   (texture_slots_remapped) to upload; log every texture_slot_gone with
   how long the slot stays null. Fix what holds them.
2. Vanishing objects (bug 1): with the porch tree case (bench-city, every
   frame), find which draws draw the tree in a frame where it is there vs
   gone (ops listing diff); if its draws are absent, look at what decides
   (indirect args/counts written by culling compute: are they landed and
   current? VICTORY_LATE_WAIT=0 as an A/B); if present, its textures/
   vertex data.
3. Black planes (bug 3): every-frame capture until one shows (intro too),
   then the per-op tracer (box) on that frame; suspects: vertex/mesh data
   read from stale or unwritten window copies, skinning matrices.
4. Lights (bugs 4, 5): per-op tracer on the diner frame (intro frame
   ~1500): find the pass adding the floor sheen / flares / door dots.
   Disco lights are independent of ray tracing (user's RT session).
5. Judge every change by screenshots over 2+ runs, and ask the user to
   look; they see problems our metrics miss.

## 00000000. MEMORY (2026-11-29 evening): windows over committed stretches

- The card's own and the shared memory are ONE pool here: the GTT, 15.7 GB
  (mem_info_gtt_total; VRAM carve-out 512 MB). Drive 2 ended at 7.2 GB own +
  8.3 GB shared = full; the card's budget shrank by what the windows grew.
  Controlled for draws/frame, frames at >= 90% of the budget were 5-15 ms
  slower (most of the "VRAM full" slowness is denser scenes: frame time
  ~8-11 ms per 1,000 draws). City: 7,676 texture passes made nothing for lack
  of room, 86k textures let go and made again (7.6 GB).
- VICTORY_WINDOW_DUMP=<file> (diagnostics, new): the window table with a
  letter per 64 KiB page (copied / committed / not committed / asked).
- **VICTORY_WINDOW_RUNS (new, default on; =0 old)**: a window covers only the
  committed stretch around its ask within the cell; lookups take the oldest
  window holding the range (slots and their refresh agree). Intro: windows
  3,640-3,652 -> 1,699-1,757 MB, shared in use 5.9 -> 4.4 GB, card budget
  8.5 -> 9.8 GB (textures take the room: their use +1 GB). Frames same
  (intro: 41/41, A/B 48/45/46 on vs 46/49 off). No GPU faults. Pictures: 5
  captured runs (3 on, 2 off) alike. The user saw one run (runs1, no
  captures) with interior lighting gone while watching, the next right:
  not reproduced in the captured runs; if it shows again, try =0.

- **City drive 3 (run-1795976951, 7 min, night, VICTORY_CAPTURE_EVERY_MS=5000
  (new) into logs/shots-city3):** windows 5,276 -> 3,050 MB, pool in use 15.5
  -> 13.7 GB, card budget 7.3 -> 8.5 GB, texture passes without room 7,676 ->
  2,531. Frame time not better (median 63 vs 57; heavier downtown scenes, a
  capture stall every 5 s; per draw band about equal). Screenshots: no
  indirect light at all (only direct lamp cones, emissive signs light
  nothing, unlit parts pitch black) = ray tracing off + the indirect-light
  stand-in never running (its RAISE shader: E5005 InterlockedAdd on
  RWByteAddressBuffer under Wine's compiler); black blotches on car bodies.

- **Indirect-light stand-in runs for the first time (ambient.rs: stats as
  RWStructuredBuffer<uint>, Wine's compiler has no InterlockedAdd on
  RWByteAddressBuffer).** Log: "a stand-in for the indirect light" for
  Radiance and Resolve. Intro (shots-amba/ambb vs shots-ona): cell walls,
  diner and faces get bounce light instead of black; no blotches. Frames
  52/48 ms median (captured runs; 45-48 before): maybe 1-3 ms, check.
  The other own shaders with RWByteAddressBuffer (lightprobe.rs,
  indirect.rs) may fail the same way if they are used.

- **Picture hunt (2026-11-29 night).** User: noise everywhere, textures
  flicker, surfaces go black, tiny lights bloom over the whole screen
  ("disco lights"); always so, not from the window change. Kitchen of the
  city bench save (linux/bench-city.sh; it loads indoors or on the porch).
  VICTORY_DUMP_TARGETS now logs NaN/Inf/huge counts of every float target
  ("a float target's bad values"). Frame 2600: the scene colour (1280x720
  f10, largest 240) and the output have none; a 640x360 R16G16_FLOAT written
  by CS_RayBudgeting_Fill / CS_RayPrePass_Alpha / RayBinning /
  DeferredFallbacksAlpha_SkyProbe and read by CS_TemporalResolve1_Alpha
  holds Inf in blocks (bvh::MISS returns t = inf: maybe just misses).
  Shader names: `strings` on logs/shaders/<hash>.compute.dxil.
- **Ray-tracing test (user allowed, run-1795979975, the --rt switches;
  only VICTORY_BVH_BUILDER exists in this fork):** no hang, no GPU fault,
  builder runs (53 pipelines), but 113 ms/frame median (vs ~45) and the
  player's face turns black when facing the camera. Daylight porch looks
  alike with and without. Not a default.

- **Disco lights (2026-11-29 night).** Raw dumps (VICTORY_DUMP_RAW=1, new;
  analysis ff.py in the job tmp: isolated pixels > 20x their 5x5 median):
  the hot speckles are in the half-size R11G11B10 image the
  CS_RaytracingResolve_* passes write (one per material kind, its UAV at
  table (1,160..200)); values up to 277-1,700 against 3-26 around. Two
  changes: (1) victory_shader rays_miss(): without VICTORY_BVH_BUILDER=1
  every image_bvh_intersect_ray reports a miss (rays walked unbuilt
  structures; VICTORY_RAYS_MISS=0: as before; in the shader cache key, so a
  warm-up was redone); (2) ambient Role::Reflect: the resolve's output is
  bounded by 2x the light around (VICTORY_AMBIENT_REFLECT), hooked after
  direct AND indirect dispatches (the resolves are ExecuteIndirect; the
  stand-in only hooked Dispatch before). Result: that image's max 3.5
  instead of 300-1,700; scene p99.9 13.6. User still reports rainbow dots
  on glass, black noise on textures, shadows/textures flickering black or
  staying black: open. Every-frame captures (VICTORY_CAPTURE_EVERY_MS=1)
  with a still camera: a big tree absent for ~190 frames, then present
  (streaming/culling, not the upscaler); game's own upscaler
  (VICTORY_UPSCALER=6) showed 0% flicker vs 2.2-3% with FSR4 but in
  another spot: needs a same-spot A/B. One title crash (+0x2215c35 null
  write while loading, frame ~1002, every-frame captures), not again.

- **Upscaler (2026-11-29 night): VICTORY_UPSCALER=6 is a Linux default now**
  (=7: the console FSR4, which logs "DeserializeComputePipelineStateX FAILED
  ... falling back to NewBE" for every pass). Intro cell, same shot: FSR4
  jagged speckled glass/window edges ("comb"), the title's own clean;
  frame-to-frame change of still pixels 2.2-3% (FSR4) vs 0-0.3%; frames
  43 vs 44 ms. City walk with it (every frame captured): remaining
  black flips are thin wires/branches against the sky while moving; no
  texture turning black was caught (the user's "textures stay black"
  still needs a place to look). Glass rainbow dots: not looked at
  separately (expected from FSR4 on transparent surfaces; check).

- **Still broken after the upscaler/reflection work (user, 2026-11-29 late):**
  huge black planes through the world (also in the intro), objects vanish
  and fade back in slowly (a trash can; a tree absent ~190 frames in an
  every-frame capture), textures load late / flicker black, disco-light
  flares from small lamps, diner: floor and tables sheened blue-white,
  white dots and light through door slits, glowing eyes of a background
  man. The cap now also covers CS_DeferredFallbacks*_SkyProbe (they write
  the sky probe into the reflected light when rays miss); the diner's blue
  floor stayed, so it comes from another pass. Screen-level guessing does
  not find these: next is a per-pass tracer (snapshot the HDR target after
  every pass that writes it, one frame) to name the pass that adds each
  artifact; for the planes, a frame where one shows plus its ops listing.

- **Per-pass tracer (new, diagnostics): VICTORY_TRACE_TARGET=<w>x<h> +
  VICTORY_CAPTURE_FRAMES** (+ VICTORY_BIND_CACHE=0): raw snapshots of
  textures of that size before draws/dispatches that bind them as targets
  or UAVs, with "TRACE <seq>" lines in the ops listing. First try (intro
  frame 1500, diner) caught only 7: most writes to the lit scene do not pass
  those two hooks; needs a hook after every draw/dispatch (small box copies
  to keep memory low).
- Diner blue-white floor: stays with VICTORY_AMBIENT_GLOSS=0.3 and
  VICTORY_AMBIENT_REFLECT=0.3, so not those images. Likely local lights
  without their (ray-traced) shadows: the plasma globe on the counter lights
  the floor through everything; "light through door slits" the same. Also
  the waitress's skirt showed a white dot pattern in that run.
- Working hypothesis for most of the user's list: the renderer is built
  around ray tracing (shadows of local lights, reflections, a ray-traced
  visibility buffer "CS_RaytraceVBuffer_..._WithFar" for far objects);
  without it, rays either hit garbage (planes, noise, disco lights) or
  miss (no shadows: light leaks; far objects not drawn until they switch to
  raster LOD and fade in?). Test: vanishing objects with
  VICTORY_BVH_BUILDER=1. The RT test had 113 ms and black faces.

- **Vanishing objects, ruled out (2026-11-30 night):** ray tracing on
  (VICTORY_BVH_BUILDER=1, warm-up done for its cache key; 159 ms/frame, no
  hang) still shows the porch tree nearly gone, then fading in (dither) with
  a still camera: not the missing rays. dstorage is fast (204k requests:
  submit-to-done median 1 ms, p99 90 ms, max 196, none failed:
  VICTORY_DSTORAGE_LOG). XMemGetWorkingSetStatistics is never called by
  this title (its "used = whole process" answer is not the cause); no
  XMemAllocatePhysicalPages failure. In the user's last session the
  texture queue never lacked room (0 passes refused, card at ~82%), yet
  500-1,700 slots were due at every memory line ("oldest written" up to
  1,114 frames ago) and thousands waited for their memory. Per frame only
  ~35 MB of the 192 MB staging budget is used, so neither bytes nor room
  hold them: next, count per pass why due slots are passed over (unmapped,
  tabled, rechecks, budget) and time from "runtime mapped the memory" to
  "uploaded". Also suspect: texture_slot_gone (memory unmapped for 3 s
  makes the slot null: black) for textures the title moves.

## 0000000. RESULTS (2026-11-29 afternoon): intro 47.7-50.5 -> 39.6-41.8 ms a frame

New Linux defaults (apps/victory/src/main.rs, all env-overridable): VICTORY_THIN=1,
VICTORY_WIDE_THREADS=6, VICTORY_PLACED_ORDER=1, VICTORY_PLACED_CUT=1 (new),
VICTORY_LATE_WAIT_LISTS=512, VICTORY_RELAY_COPY=1. Defaults run: last-7 median
39.0, whole-run median 40.9 (morning defaults 47.7/50.5). Picture checked
(shots-rc: corridor, window, diner faces fine).
How it was found (method worth reusing):
- Timeline frame shape (busy list threads / submit thread / card per ms) and
  the chain. With THIN our list calls left the chain; the submit thread's
  waits for the card were 0.4 settles/frame x 20 ms ("title memory read by a
  fill": a fill behind a copy at its place; fixed by PLACED_CUT + PLACED_ORDER),
  then "title memory changed under shader writes" in unwatched memory (fixed:
  shadow.rs merge_under_writes compares unwatched ranges up to 32 MiB,
  VICTORY_UNWATCHED_MERGE=0 / VICTORY_UNWATCHED_MOST_KB).
- **The title polls our fences with MONITORX/MWAITX** (title +0x4fb0bd7,
  address = our fence's value field, fence.rs gpu_address; found with
  `perf record -a --intr-regs=di,si`). Fences are set after the relay landed
  the flight; the relay's fetch of card-copy pieces ran on the drawing queue
  behind the next frame's work. VICTORY_RELAY_COPY=1 (copy queue): -5 ms.
- Tried, no gain: VICTORY_THIN_SPLIT (new; big lists cut into pieces,
  translation was no longer the limit), VICTORY_SUBMIT_FRAMES=2, guard rest
  50000/200000, VICTORY_GUARD_HOT 50/200/1000, Wine patches 0003+0004 (0004 new:
  GetWriteWatch scans without virtual_mutex; in the -victory-test copy only).
- Uncontended under Wine: VirtualProtect 1.5 us, a guard fault 2.6 us; in the
  game 66 us median / 98 us (contention + TLB shootdowns), ~700 a frame.
  Raw `syscall` from PE code is caught by Proton (syscall user dispatch).
- Defaults re-measured (3 runs, whole-run medians): 40.9, 41.8, 39.6 ms.
- Card timing mode with these defaults: card's own work 29.5 ms/frame (title
  26.1, our compares 2.9, preludes 0.4); "busy" ~80% of a 41 ms frame. So 30
  fps needs the remaining ~8-11 ms of gaps closed almost entirely.
- Tried after the defaults, no gain: VICTORY_RELAY_COPY=2 (compute queue for
  the fetch, new), VICTORY_SPILL_SLOTS (new: compare copies differing pieces
  out in the same submission; every landing from the spill, but 41 -> 48 ms:
  it lengthens the drawing queue), VICTORY_CARD_REHASH_RUNS=1 (13k hash
  passes -> a few, frame same), VICTORY_THIN_SPLIT=64/128, VICTORY_THIN_THREADS=12,
  VICTORY_SUBMIT_FRAMES=2.
- Chain now (timeline tlrc): card running 9.5 ms, copy-queue fetch 4.5, landing
  ~3-5, then the title (fence polled). Some frames wait for a big list's
  translation tail. Submit thread has ~7 ms idle a frame; waits for helpers
  4 ms and the heaps' records 3 ms.
- **User's city drive with these defaults** (run-1795961861, 7 min, sound on,
  perf in perfcity at +5 min): frame-line median 63.5 ms (p90 73.5) against
  84.5 (run-1795905615) and 76.1 (run-1795898909); single frames over 100 ms
  6.0% (13.1%, 8.5%); over 500 ms 4 (10, 10), two of them while loading, one
  1.7 s stall 5 s before the close. No errors.
- **Unattended session after the drive (2026-11-29 evening)**, all on
  `main`: city profile (perfcity) showed the game CPU-bound (12.5 of 16
  hardware threads; translation 2.8 cores, title 5, its dstorage thread 0.9).
  Done: list-call timing only with VICTORY_CALL_TIMES/MARKS/timeline; marks
  only with the cargo feature `marks`; buffer lookups remembered per 16 MiB
  region (shadow.rs REGIONS); SipHash maps -> AddressHash; small heap blocks
  in 16 striped lists before Wine's heap (heap.rs, VICTORY_SMALL_CACHE=0;
  ntdll heap was 8-18% of submit/relay/records threads); the once-a-second
  sweep spread over submissions and the texture table scanned 8,192 at a time
  (resource::let_go_idle took 13 ms under the table's lock). Intro after:
  38.6-39.9 ms, CPU/frame 385-395 ms (397 before): small in the intro, meant
  for the city (not measurable without the user).
- Measured ceilings: VICTORY_LAND_SKIP_CARD=1 (diagnostics, new: card copies'
  writes never land) gives 35.5-36.0 ms: landing costs ~3.5-4 ms of the frame
  (the title polls fences set after landing). VICTORY_WINDOWS_BAR_MB=1024/2048:
  no change. Frame pacing is not quantized (VICTORY_TIMER_LOG bands spread
  28-70 ms). Wine priorities do nothing (RLIMIT_NICE): renicing the bulk
  threads would have to come from victory-sandbox (idea, not done).
- **Second city drive (run-1795972329, 8 min, everything captured in
  ~/.claude/jobs/9c46606a/tmp/city2 + logs/tlcity2):** median 57.0 ms (63.5 the
  drive before), frames over 100 ms 3.4% (6.0%), no errors. CPU-bound (12.9 of
  16 threads); CPU a frame ~735 ms (794). Timeline: a calm stretch at 32.7 ms a
  frame (30 fps), a streaming stretch at 91 ms: long list calls waiting on
  locks (the windows' LOOSE lock while a window's buffer was made under it:
  fixed, made outside now, VICTORY_LOOSE_MAKE_LOCKED=1 = old; and the heap's
  texture queue lock vs the heap pass), memory remaps, streaming.
  **User: fps and 1% lows drop when VRAM is nearly full. Confirmed:** by 5 s
  window, 80-89% of the budget: median 44-46 ms, p99 84-96; 90-94%: 59/150;
  95-99%: 62/216. The budget itself shrinks as RAM fills (card's own 10.1 ->
  7.3 GB); the PC-shared segment held 8.3 GB against a 5.4 GB budget (our
  CPU-side copies/windows/staging); MemAvailable 4.5-6 GB, ~2 GB of the game
  swapped. So memory is a cause: next, less of it (windows over uncommitted
  memory ~90% of their 4.5 GB, earlier census), and keeping use under ~85%.
- Next ideas: landing only what the title's CPU reads (read guards, big and
  risky; worth up to ~4 ms), card copies in GPU_UPLOAD memory read directly by
  the relay instead of fetching (WC reads: speed unknown), landing latency (fetch on the copy queue, landing jobs), our
  compares on the card (2.9 ms), the user's city session to confirm.

## 000000. ANALYSIS (2026-11-29 midday): where 10+ ms per frame can come from

Supersedes the 6 + 1 choice below (not started; the analysis showed it
misses the cost). From tl.95 (timeline at 95 s) and perfholes (01:30 perf):
- Shape of a steady frame (busy recording threads per ms): ~10 ms with 4-5
  threads in our list calls, ~10 ms with 2, ~12 ms with 1, then the GPU
  waits. The tail is the frame's **two big lists** (1,500-2,200 calls each,
  ~15-18 ms wall each, 96% of it inside our list calls; the title's own code
  in them < 1 ms). 25 lists a frame; median list 1.3 ms of calls.
- So the critical path is the serial translation of the big lists, not the
  total CPU. Per-call savings (caches, options 2/3/6/7) shorten it in
  proportion only: realistic 3-5 ms.
- Recording-side refreshes are already a deferred hash-set insert
  (`HostList::defer_refresh`); the per-view cost is scattered lookups
  (shadow::lookup + BTreeMap, view_at, buffer_copy, placed_texture, hosted,
  alias_of, SipHash maps ~30% of our samples on title threads) and
  diagnostics timing (~9%: Instant::now, fast_qpc, recorded_at; `mark`
  reads a TLS even with VICTORY_MARKS off).
- **Option 5 already exists: `VICTORY_THIN=1`** (list/thin.rs, upstream
  3a99ee61; list calls write words, 8 threads of ours translate, the line of
  submissions waits for them; upstream measured 75 -> 68 ms on Windows).
  Never measured in the world on this fork (only menu runs 11-26).
  It frees the title's threads and lets the title start the next frame while
  we translate (pipelining), but each list still translates on one thread.
- Plan to get >= 10 ms (agreed? ask): (1) measure THIN in the intro (2+2
  runs + timeline); (2) split big lists: THIN's stream cut into pieces
  translated in parallel into host lists of their own, state at each cut by
  `State::replay` (as `cut` at waits does), run in order as parts
  (`detach_parts`); barriers at piece starts; (3) per-call savings (view
  cache by record words + map generations, diagnostics off the hot path) to
  cut total CPU. Floor after that: the GPU, 25-31 ms (our share 3-4 ms).

## 00000. (SUPERSEDED, see 000000) cheaper command translation, options 6 + 1

User's goal: the intro at a stable 30 fps (it runs ~20 fps, ~50 ms/frame).
The GPU needs 25-35 ms; the rest is the CPU chain, and its critical path is
our list calls on the title's recording threads (16-22 ms of a steady
frame; VICTORY_TIMELINE). ExecuteIndirect: ~4,800 calls/frame x 16.5 us;
~87,500 views made readable per frame (~0.6 us each, ~65 ms over all
threads): `State::tables` -> `readable` (buffer views: refresh/writes;
textures: upload_from, twin_use, ensure_state). Diagnostics already there:
"tables met again in a list" and "lists' epochs moved" lines (draw.rs
TABLE_AGAIN, host.rs EPOCH_WHY), "list calls by place[, parts]"
(VICTORY_MARKS=1 for the parts), linux/bench-scene.sh for the self-running
intro (judge the median of the last 7 frame lines over >= 2 runs, plus
screenshots: VICTORY_CAPTURE_WORLD=1 VICTORY_CAPTURE_WORLD_ALSO=300
VICTORY_CAPTURE='Z:\victory\logs\<dir>'; create the dir first; cutscene
moments shift with frame rate, so compare stretches of frames).

The ten options considered (estimated gain on the ~16-22 ms critical path):
1. **Static resources** (CHOSEN, with 6): buffers/textures not written for a
   while skip refresh/upload checks until a write is seen (guards/write
   watch see writes). Medium (2-3 days), high (8-12 ms).
2. Readiness shared across readers with the same entries and kinds (27% of
   re-checks were "a reader new to it"). Low (hours), 2-4 ms.
3. Per-view cache within a list, beyond the SRV `listed.ready` path.
   Medium (1-2 days), 4-6 ms.
4. Deferred checks at list Close, deduplicated per list. High (4-6 days),
   8-15 ms, risk to the order of state changes.
5. Translation on our own worker threads (title's list calls return at
   once). High (1 week), ~10 ms in the intro, little in the city.
6. **Version counters per resource** (CHOSEN, first): a write counter per
   buffer/texture, bumped wherever writes are seen (guard faults, write
   watch, landings, uploads, title copies); "changed since?" is one compare.
   Foundation for 1, 3, 4. Medium (2-3 days).
7. Flat arrays instead of hash maps/locks for descriptor lookups, table
   hashing, heap mirror. Medium, 3-5 ms.
8. Less lock contention in list calls (per-thread caches). Medium, 3-6 ms.
9. Title memory in place (private memory as sections, 5b-2): no refresh for
   in-place buffers. High (1-2 weeks), risky, 5-10 ms, less memory.
10. GPU-side descriptors (translate the heap on the GPU; tables become
   offsets). Very high (weeks), shader translator changes, the biggest.
Plan agreed: 6 + 1 now, then 2 and 3; 5 and 10 later if needed. Already
tried and reverted (no gain): no epoch move on first use; per-texture
readiness (VICTORY_TABLE_TEXTURES); see 0000 below.

## 0000. LATEST (2026-11-29 early morning, unattended work on the intro)

Goal given: copy less, need less memory, intro at a stable 30 fps.
- **GPU is the wall for 30 fps in the intro**: GPU timing mode
  (VICTORY_GPU_TIMING=1 VICTORY_D3D12_DRED=1): title's own GPU work 22-31 ms a
  frame (light/heavy parts), ours ~3-4 ms (compares 3, preludes <1). Series
  S FSR4 is shipped for 1920x1080 output at fixed Quality only: any other
  VICTORY_OUTPUT or VICTORY_FFX_SCALE divides by zero (+0x28f03e8).
  VICTORY_UPSCALER=6 (title's own upscaler) works: 21-29 ms; with
  VICTORY_RENDER_SCALE=0.5: 19-26 ms (only -15% for 44% fewer pixels: most
  GPU work is not resolution-bound). Picture softer; not a default (user's
  call).
- CPU in the intro: no thread saturated any more (main 54%, submit ~60%);
  frame ~50 ms = waiting chains. Context switches (perf -e context-switches
  -c 1 -g, works without root): the title's main thread sleeps ~5,800/s in
  wineserver round trips, all from section view map/unmap (get_mapping_info
  + map_view per map, unmap_view per unmap: xmem's page pool, ~300 a frame);
  our submit thread slept ~11,700/s on futexes, mostly Wine's virtual_mutex
  under VirtualQuery (fixed below) and NtProtectVirtualMemory.
- Done: APU (Opus) decoding on a worker thread (VICTORY_APU_ASYNC, main
  thread 69% -> 54%); known holes under Wine (placeholders registered by
  xmem; VirtualQuery 240k/s -> 5k/s; Wine has no MemoryRegionInformationEx).
- Tried, no: skipping alias maps (no page ever showed its page already);
  smaller windows (VICTORY_WINDOW_KB=256/1024 + VICTORY_WINDOW_TAILS=1): window
  memory 3,800 -> 2,389 MB, frames same, but the diner's lighting turns
  blotchy/posterized in both (default 4 MiB clean in a run with the same
  defaults): copies of the same memory in several windows go stale. Window
  memory is 90% over holes or uncommitted memory (census): the right fix is
  windows that skip unmapped/uncommitted parts, not a finer grid.
- linux/wine/0003 (ntdll.so): map_view/unmap_view server requests sent
  without virtual_mutex held (view kept in the client list meanwhile; image
  and system views unchanged). Built from the prepared tree
  (`make dlls/ntdll/ntdll.so` in upstream-src/ge-proton/build-server, then
  strip) and installed ONLY in the test copy
  `GE-Proton11-14-x86_64-victory-test` (unmodified rebuilt ntdll.so ran the
  intro fine first). Intro on it: submit thread futex sleeps 10,621 -> 3,454/s
  (with the holes fix), main thread 2,226 -> 1,076/s; frame time unchanged
  (49 ms); no errors. Hypothesis: it removes whole-process freezes while
  driving (a slow server round trip under virtual_mutex blocks every thread's
  memory calls and faults). To use it for a run: set `proton = .../
  GE-Proton11-14-x86_64-victory-test` in ~/.config/victory-sandbox/settings
  (restore afterwards); check with linux/perf/catch-stalls.sh on a drive.
- Where the intro's ~50 ms go (VICTORY_TIMELINE, now usable under Wine;
  `linux/bench-scene.sh` with VICTORY_TIMELINE='75+95,4,Z:\victory\logs\tl\tl.json'):
  the critical path of steady frames is our list calls on the recording
  threads (16-22 ms of a 40 ms frame at 95 s); load moments add long stalls
  on one title thread (89 ms in another title module) and guards. Per frame
  over all recording threads: ExecuteIndirect 4,800 calls x 16.5 us = 80 ms
  (list.rs:1919), 87,500 views made readable (~0.6 us each: ~65 ms).
  Tables met again in a list: 13% reused, 54% redone (list epoch moved:
  texture state changes, first uses 77% of the moves), 27% new reader, 16%
  unordered views. Tried, no gain, reverted: no epoch move on first use;
  per-texture readiness (VICTORY_TABLE_TEXTURES; reuse 716k -> 752k, cost per
  indirect call unchanged). Longer guard rest (VICTORY_GUARD_REST=50000/
  200000): faults 303 -> 214/135 a frame, frame time unchanged. Lower
  resolution (own upscaler, 0.5): frame time unchanged (GPU not the limit
  while the CPU chain is ~50 ms).
- Next candidates: (0) the cost of making views readable (cache across
  lists/frames by descriptor record + resource version; readers sharing
  readiness when entries and kinds match); (1) fewer wineserver round trips for page-pool view
  maps (an ntdll.so patch: cache get_mapping_info per section handle, or
  map/unmap notifications without a reply; ntdll.so builds from the same
  prepared tree as wineserver); (2) windows over holes (see above); (3) GPU:
  our 3-4 ms of compares/preludes.

## 000. RESUME HERE (2026-11-29, ~01:00, end of the long performance session)

State: tree clean, pushed. Installed build = HEAD (diagnostics). Defaults now
include (Linux): early pipelines, pipeline book, texture pool by free RAM,
no resident wait, fast realloc, fast clock (fastclock.rs), and from
victory-sandbox (when /dev/udmabuf exists): VICTORY_UDMABUF=1 +
VICTORY_PORT_CONSTANTS=1 (port 1's 185 MB graphics heap as one udmabuf).
Wineserver in the -victory Proton copy carries patches 0001 + 0002.

Measured (intro, 2 runs, all in): first 9 in-world lines 62/71 ms (107-144
before), median of last 7 54 ms (63-70), longest frame 331-345 ms (800-1,360),
none over 500 ms (4-7). City (user's 7-min drive, run-1795905615): median 84
ms, 13% of frames > 100 ms, 10 frames > 500 ms (longest 2.3 s): the city did
NOT get visibly faster; the machine is throughput-bound there (71% of 16
hardware threads busy: title code 3.5 threads, ours 3.2, Wine/libc 2.2,
kernel 1.3). Submit thread no longer saturated (64%).

Open, by value:
1. Freezes while driving: the whole process goes silent 0.5-1.9 s (no thread
   logs). Not swap (swap-ins tiny then), not shaders. Tool ready:
   `linux/perf/catch-stalls.sh <dir>` beside the user's session (ring buffer
   of CPU samples + context switches with kernel stacks; dumps on a >400 ms
   frame). Tested on the intro (its 1.4 s load frame = waits on ntsync/timers,
   i.e. the title waiting for loading). Analysis snippets: see this session's
   approach (per-100 ms activity bins; wait reasons from context-switch
   stacks; anon_pipe_read = waiting for wineserver).
2. Data moved: refresh copies + landing merges (safe_copy/merge/compare,
   ~25% of our CPU) are memory-bandwidth bound: only less data helps
   (in-place: private memory as sections, 5b-2/G; not started).
3. Watching: 1,300-2,400 checks a frame, 60-150 ms CPU across threads; the
   kernel part is small (3-5 ms), the rest our per-check bookkeeping and
   ~1,400 protection changes + ~400 guard faults a frame (each an mprotect
   with a TLB shootdown). Structural.
4. Descriptor tables (State::tables 6.7%, heap pass, view_at, mirror: ~12%
   of ours): already tuned; needs a design change to go further.
5. Audio decoding ~2-3% of ours. Small.
Tried, no gain (kept off or dropped): skipping alias maps that show their page already (0 such pages in the intro: CopyPageMappings always changes the page), VICTORY_GUARD_HOT=200, lean build
without diagnostics (feature `bench` exists for such A/Bs), VICTORY_INPLACE_VIEWS=1.
Test-suite: watch tests holes_are_known_until_the_runtime_tells,
no_mapping_is_lost_between_askers, what_is_left_alone_is_no_known_hole fail
with and without tonight's changes (pre-existing).
User preference (2026-11-29): play sessions of 7 min max, game closes
itself; runs unattended otherwise are fine, long runs OK.

## 00. PERFORMANCE PLAN (2026-11-28 late; supersedes 0's "next" list)

User's goal: no 1 fps drops while driving, then as many fps as possible,
using the unified memory. **Launches cost the user play time: measure in the
user's own sessions** (logs carry everything); dedicated runs of ours only
when unavoidable, announced, counted. Plan agreed: steps 0-4 now, 5 later
(user allowed the wineserver patch + /dev/udmabuf in the sandbox for 5).

What the play logs showed (run-1795888212, -1795894342): frame time grows
with write tracking, not GPU: good 5 s windows (~60 ms) vs bad (~300 ms):
guard faults 300 -> 650-800/frame, guard + tracker lock waits ~12 -> 100-170
ms/frame, recording CPU 128 -> 285-370 ms; card idle waiting for the title.
Worst spikes (2.2 s) = 1,711 shaders translated on the spot after the
translator bump (book held only the intro). 6.4 GB swapped after play.

0. DONE: `linux/bench-city.sh` (save copy runtime/state-bench-city; 80-300:W
   drives a pickup), "single frames" 5 s line (p99, over 100/250/500 ms),
   memory sampler in bench-scene.sh. Bench runs vary: 84/66 ms medians.
1. DONE (5fd0152c and before): early pipeline list saved without a library
   (was never written: 0 started early; now ~2,400), VICTORY_PIPELINE_BOOK=1
   default, Mesa cache 8 GB (victory-sandbox b946290).
2. DONE: texture pool keeps empty blocks only with >= 8 GB MemAvailable
   (VICTORY_SPARE_RAM_GB): card memory in use 7.8-8.0 -> 6.9 GB. "Shared"
   7-7.9 GB is mostly our windows of title memory (4.5 GB): step 5's job.
   User session run-1795898909 (industrial area, 10 min): median 76 ms
   (80-85 before), p90 105 (117-144), worst window 169 (263-2,239), but 9%
   of frames > 100 ms, longest 956 ms. It ended in a title crash after 12
   min (title code +0x4e9b578 walks a list, object holds garbage pointer
   0x7f000008d70000; first in 40 logs; cause unknown, watch for it).
3. DONE: VICTORY_WAIT_RESIDENT=0 Linux default (in-run A/B, scripted run:
   mean 73.4 vs 78.4 ms, median 76.3 vs 77.3, no GPU fault). Was: VICTORY_WAIT_RESIDENT=0 (12.7 s of waits in 12 min, longest 176 ms;
   mapped() on recording threads per new texture). A/B inconclusive (runs
   closed). Risk: GPU faults. Needs one short run of ours, if the user agrees.
4. DONE (as far as it goes without step 5): profile of a city drive: the
   submitting thread (victory-submit) is the critical path, 85-91% busy:
   our copies/compares of title memory (by_vectors, safe_copy, ucrtbase
   memmove) ~35%, kernel ~17% (write-watch pagemap scans, mprotect, TLB
   shootdowns), RADV ~10% (vk_meta cache_key_equal per copy), QPC (our
   diagnostics timing) 2-3% (4% on recording threads). Fixed: Wine's
   ntdll memcpy is a byte loop, used by RtlReAllocateHeap: crate::heap
   grows in place or copies with ucrtbase's SSE2 memcpy (3,549 -> 11-23
   samples). VICTORY_GUARD_HOT=200 A/B in the user's session: no change
   (median 97.7 vs 95.6, p90 141 vs 145): not kept. Audio decoding (XMA/
   Opus) is ~11% of our CPU even with --no-audio. The rest is the copy
   machinery itself: step 5. Scripted bench-city runs need the user to walk
   the player outside (alone it stands in the kitchen): only in-run A/B
   is comparable there. Was: guards/tracker locks. Needs a perf profile while the user drives
   (`linux/perf/record-play.sh <dir>`, attach only; paranoid -1 was set by the
   user 2026-11-28, resets on reboot), then changes made A/B-able
   (VICTORY_AB) so one user session compares both.

### Step 5 probe (2026-11-28 night): udmabuf instead of userptr: WORKS
- wineserver patch linux/wine/0002 (section memfds MFD_ALLOW_SEALING +
  F_SEAL_SHRINK|F_SEAL_SEAL; built from the prepared tree in
  upstream-src/ge-proton/build-server with `make server/wineserver`,
  installed into the -victory copy; old one at /tmp/claude-1000/wineserver.prev
  until reboot). victory-sandbox binds /dev/udmabuf (0f7102c). The user has
  an ACL on /dev/udmabuf.
- shim: VICTORY_UDMABUF=1 (off) learns section memfds at mmap() (Wine's
  ntdll.so calls libc mmap: interposable), turns a registered userptr over
  one stretch of one section into a udmabuf -> DRM_IOCTL_PRIME_FD_TO_HANDLE.
  Dups of section fds are kept for the run (leak of freed sections: fine
  for a probe only).
- linux/userptr-shim/udmabuf_check.c (native, 1 GB, device addresses on):
  coherent both ways with no flush; per submission 0.023 ms (udmabuf) vs
  1.427 ms (userptr; 0.017 alone); after mprotect in range 19 ms vs 227 ms.
  This is why every userptr in-place attempt was slow (confirmed).
- In game (intro, VICTORY_UDMABUF=1 VICTORY_INPLACE_PROBE=1): runs normally
  on the new wineserver, the probe's section imports became udmabufs,
  VERDICT all true (GPU sees CPU writes with no call between, CPU sees GPU
  writes through other views, writes land under read-only/unmapped views).
- Census (intro): title buffers 761 MB = private 239 MB (anonymous: still a
  userptr; needs xmem to back private memory with sections under Wine),
  view one-run 139 MB (udmabuf-able; inplace.rs turns view memory down
  today; remaps must let go: title_memory_freeing), view scattered 382 MB
  (not contiguous). Textures need detiling: stay copies.
- Next (5b): (a) private title memory as sections under Wine (xmem), so
  INPLACE=2 gets udmabufs; (b) view one-run buffers in place with
  invalidation on remap; then measure INPLACE=2 (its doc: not with late
  wait; check what that costs now). Expected gain unknown until (a) runs.

### Step 5b results (2026-11-28 night)
- 5b-1 `VICTORY_INPLACE_VIEWS=1` (inplace.rs place_view: buffers that are one
  run of a section, placed over our whole view per 64 MB chunk): only 19 MB
  placed in the intro (5,455 turned down; the one-run ones are mostly the big
  card buffers), no steady gain. Kept, off.
- **Port 1 + udmabuf: the win.** VICTORY_PORT_CONSTANTS=1 VICTORY_UDMABUF=1:
  the 185 MB graphics heap (0x35540000+0xae00000 in the title, copied 15x a
  frame = 2.8 GB/frame while driving) is one udmabuf. Intro, mean of the last
  7 frame lines: 58, 54, 63 (defaults run) vs 72, 74 baseline; frames > 100
  ms 75-92 vs 149-171; no GPU fault, no post-load stall. victory-sandbox sets
  both by default when /dev/udmabuf exists (env wins). Shim keeps dups only
  of sections >= 16 MB.
- Noise: two identical baseline intro runs: medians 70/79; the first ~9
  in-world lines vary 100-300 ms. Judge by the last 7 lines, >= 2 runs.
- zsh trap: `env $E` with E="A=1 B=1" does not split in zsh: one variable
  named A with value "1 B=1". Write the variables out.
- Still to check: the user's city drive with port 1 + udmabuf (expected the
  bigger gain there: the region was the biggest copy).

## 0. RESUME HERE (updated 2026-11-28 night, after the face fix)

Read this section first; sections 6-7d hold the details and history.

**Next, in order:** (1) frame-time check of the face fix: 2-3 full runs of
`linux/bench-scene.sh <label> 40` (ask first; compare medians with the old
63-67 ms; if slower, the coherent loads of barrier programs are the
suspect: `VICTORY_GROUP_UAV_COHERENT=0` for an A/B, faces then break);
(2) glowing eyes (0.2); (3) controller (0.3); (4) frame rate (0.4).

**Hard rules from the user (current):**
- The user may be **playing right now** on `runtime/state` (their save, past
  the intro). **Never start a game run while they play; ask first.** Never
  touch `runtime/state`. Test runs use `runtime/state-bench` (copy of the
  morning backup, at the intro) via `VICTORY_DATA_DIR='Z:\victory\state-bench'`;
  `linux/bench-scene.sh` (and everything calling it) sets that by default.
  Verified 2026-11-28: `runtime/state` unchanged after a bench run (md5 of
  all files before/after).
- Sound off in every run we start (`--no-audio`; bench-scene does it).
- Commit small and often, push `git push personal HEAD:main`.
- Call stopgaps workarounds; ask before third-party build scripts or
  installing packages.
- "title suspended; ending the title" = the game was closed (by the user),
  not focus loss.

**State of the tree:** clean, builds, pushed (`3b241944`). The runtime build
(20:20) has the face fix; warm-up done for TRANSLATOR_VERSION 3 by the user.
Building is fine while the user plays, running is not. victory-sandbox
(local repo, no remote; `0db7a1a`, installed): `victory-sandbox warm` runs
`victory.exe warm` with the run cache; `exec` sets run's data/cache folders
unless the environment names others.

**What works now (this session):** heads (8698b5de), face skin no longer
black/green (b0962534, bake uploads past the card's line), faces of other
characters animate (16258208, `VICTORY_D16_TABLES=1` default), faces no
longer snap back (7ff9227a, `VICTORY_ASYNC_SUBMIT=1` default, frame time
63-65 ms), protagonist's face no longer warped (bd51087d, see 0.1).

### 0.1 Task 1: the protagonist's face (Formula 0aa79340): FIXED (bd51087d; user confirmed in game 2026-11-28)

Symptom was: her mouth wide open, face warped ("zombie"), some other
characters too. Skipping only `0aa7934094794dbf` gave a closed mouth.

**Cause (proven 2026-11-28 night):** RADV runs compute in WGP mode (each of
the two CUs of a group has its own L0 cache). With the Vulkan memory model
that vkd3d-proton uses, its texel-buffer loads get no `glc` and the barrier
gets no `buffer_gl0_inv` (checked in `RADV_DEBUG=shaders` ISA), even for
workgroup or device visibility (`MakeTexelVisible`, globallycoherent). So
a wave read a value another wave wrote before the barrier from a stale L0
line. This was deterministic (133/151 on every replay); results depended on
wave size (`RADV_PERFTEST=cswave32` changed them). Proof: a vkd3d SPIR-V
override (`VKD3D_SHADER_OVERRIDE=<dir>` with `<hash>.spv`, made from
`VKD3D_SHADER_DUMP_PATH` + spirv-dis/sed/spirv-as) adding `VolatileTexel` to
the reads gave out == emulator.

**Fix (bd51087d):**
- translator (`lower.rs` `handle`, `group_uavs`): typed UAVs of programs
  that write UAVs and have `s_barrier` are globally coherent (props
  0x4000), with one handle per descriptor (made at the loading block's
  tail). A handle that is only read becomes NonWritable in dxil-spirv,
  which lets the driver reorder it.
- `apps/victory/src/main.rs` `vkd3d_quirks`: under Wine, writes
  `vkd3d-quirks.txt` next to victory.exe and sets `VKD3D_SHADER_QUIRKS` to it
  (`0000000000000000-ffffffffffffffff LEGACY_MEMORY_MODEL_COHERENT_IMAGES`).
  Shaders that declare globally coherent images then get the GLSL450 model
  with `Coherent` images, i.e. coherent loads.
- Switch: `VICTORY_GROUP_UAV_COHERENT=0` restores the old behaviour (in the
  cache key). `TRANSLATOR_VERSION` is 3 now, so **the warm-up must be redone**
  (section 3, ~9 min).
- Replay result: scratch 1 (a +0/-0), out 0 halves off the emulator (was
  133/151). All `face_network_*` tests pass. Without `VICTORY_F16_NEAREST=1`
  there are 43/39 halves off by about 1 ulp (max 8e-4), invisible, so
  nearest stays off: it costs instructions in every f16 op.
- Test-suite failures `d16_x_loads_read_r16_uint_and_r16_float_views` (needs
  `VICTORY_D16_TABLES=1`) and `stub_pipeline_is_created` (vkd3d does not
  check DXIL hashes) predate this and are unrelated.

**Done:** build, warm-up, game run on state-bench (log shows the quirks file;
`runtime/state` unchanged). Still to measure: frame time over 3+ full runs
(the one test run was closed after 7 frame lines, median 112 ms, too short to
judge). Was: faces over 3+ runs on state-bench (diner close-up at
world+300..340, `linux/check/formula/shot.sh`). Check the log for "vkd3d-proton
shader quirks" and the frame time: coherent loads in barrier programs may
cost a little.

Tools (kept): replay folder `~/.local/share/victory-sandbox/runtime/logs/replay/`
(`blob12.bin` pristine; patch blob half 43 to run K steps), test
`face_network_formula_replay`, `linux/check/formula/try.sh` (passes the
quirks file `runtime/vkd3d-quirks.txt`), emulator `emu.py` (TRACE=,
TRACE_LOAD=). Lesson: **when a translation is "right" but the result differs,
check the driver's memory model (ISA cache bits) before suspecting the
translator**. The earlier sessions' coherent and one-handle tests failed only
because RADV dropped the coherence in the Vulkan memory model.

### 0.2 Task 2: glowing eyes (indoor close-ups: blue-white, no iris)

Cause: `CS_ScreenProbes_TemporalResolve` (34fb51b8) writes the glossy light
to table (1,192), R11G11B10, sky light indoors without rays. Fix exists in
`ambient.rs` (`clear_gloss`, `VICTORY_AMBIENT_GLOSS`, default 2) but **the
whole indirect-light stand-in never ran on this fork**: first a root
signature mismatch (fixed in a54f1589), now its `RAISE` shader fails to
compile under Wine's d3dcompiler (E_FAIL, no error text; log line "the
stand-in's shader did not compile part=RAISE"). Likely the
`RWByteAddressBuffer stats` with `InterlockedAdd` (Wine's compiler lacks
parts of RWByteAddressBuffer: section 4 traps) -> rewrite `stats` as
`RWStructuredBuffer<uint>` and InterlockedAdd on elements, or drop the
probe stats. Then check the log shows "a stand-in for the indirect light"
lines and no "no stand-in", compare interiors/eyes over 3 runs (the
stand-in coming alive changes all indoor lighting: watch for over-bright or
blotchy rooms; the user once called the stand-in "way better").

### 0.3 Task 3: 8BitDo controller not seen in game

Linux sees "8BitDo Ultimate 2C Wireless Controller" (js0/event19, udev
joystick tag, user in group input; hidraw nodes with ACL). The game logs only
device 4 (keyboard stand-in pad) and 5 (keyboard), even when connected
before launch. victory-sandbox binds joystick event nodes and hidraw
(`src/main.rs` ~681-707). Next: check inside the sandbox what Wine's winebus
sees (`WINEDEBUG=+hid,+input`... passes), whether /run/udev is enough for
SDL/udev enumeration, whether the sandbox needs `/sys/class/hidraw` or
netlink. Ask the user before long tests (they play).

### 0.4 Task 4: frame rate (15-16 fps -> 30 target), after faces/eyes

GPU work is only 25-33 ms; CPU side limits: the submitting thread
prepares ~48 ms a frame (refreshes via Wine write-watch, snapshots, card
compares), recording threads 30+ ms in list calls (`State::tables`). Ideas
in section 7b. Structural win = title memory in place (unified memory)
without userptr page-walk costs. Measure with `linux/bench-scene.sh` (now
on state-bench) and compare medians of 3+ runs.

### 0.5 Other open picture bugs (section 7c/7d)
Black noise on textures/floors, blinking black triangles/planes,
checkerboard/comb artifacts, odd lighting. Method that worked today: make
the bug reproducible in captures, compare G-buffer dumps good vs bad
(`VICTORY_DUMP_TARGETS=1`), find the stage, then the cause; judge only over
3-6 runs.

## 1. What this is

- A fork of VIctory (Marvisak/VIctory → Belobug/VIctory-Belobug-AMD), a
  compatibility layer that runs an Xbox Series title (GTA VI,
  `game_scarlett_master.exe`) on PC. Rust workspace, Windows target; we build
  it for `x86_64-pc-windows-gnu` and run it under GE-Proton on Linux.
- **This fork targets exactly one machine:** Framework Desktop, Ryzen AI Max
  385, Radeon 8050S (RDNA 3.5, 32 CU, unified memory), 32 GB RAM (512 MB BIOS
  carve-out; amdgpu GTT 15.7 GB; RADV reports vram_mb=10797), Arch Linux,
  kernel 7.3, Mesa 26.3 (RADV), GE-Proton 11-14 (wine-11.0 staging,
  vkd3d-proton cae8353e). Linux + Proton only; Windows does not matter here.
- **The idea:** the console has one memory shared by CPU and GPU; upstream
  VIctory, made for discrete GPUs, keeps copies of title memory on the card and
  watches/copies/compares every frame. The 8050S has unified memory too, so
  that work should mostly not be needed. Plus: fix what Wine/Proton make slow,
  in Wine itself where that is where the cost is. Measure everything.
- **Goal:** a playable, stable 30 fps (33 ms/frame), Series S profile, then
  the picture (textures, lighting, ray tracing).
- The user (GitHub `simon0302010`) owns the fork. Pronouns unknown: use
  they/them. They write in English; the system locale is German (tool output
  is German).

## 2. Repositories, paths, remotes

| What | Where |
|---|---|
| This repo (local checkout) | `/home/simon/Dokumente/Rust/victory/VIctory-Belobug-AMD`, branch `import-coolfox` |
| Published fork | `https://github.com/simon0302010/VIctory-8050S`, branch `main`. Remote name **`personal`**. Push with `git push personal HEAD:main`. |
| `origin` remote | Belobug/VIctory-Belobug-AMD: **deleted upstream**, do not fetch/push. |
| victory-sandbox (user's own tool, now a git repo) | `/home/simon/Dokumente/Rust/victory-sandbox` (`src/main.rs`); install with `cargo install --path .` → `~/.cargo/bin/victory-sandbox` |
| Sandbox settings | `~/.config/victory-sandbox/settings` (repo, game, proton, build_args) |
| Runtime, saves, caches, logs | `~/.local/share/victory-sandbox/runtime` (`logs/run-<epoch>.log`, `logs/latest.txt`, `cache/`, `state/`); inside the sandbox it is `Z:\victory\` / `/victory` |
| Game | `/run/media/simon/Daten/GTA VI/game_scarlett_master.exe` (read-only in sandbox) |
| Original GE-Proton (do not modify) | `~/.local/share/Steam/compatibilitytools.d/GE-Proton11-14-x86_64` |
| Our Proton copy (patched wineserver; hard-linked copy) | `~/.local/share/Steam/compatibilitytools.d/GE-Proton11-14-x86_64-victory` (Steam name `GE-Proton11-14-x86_64-victory`) |
| Upstream sources for reference/building | `/home/simon/Dokumente/Rust/victory/upstream-src/` : `vkd3d-proton` (at cae8353e), `proton-wine` (ValveSoftware proton_11.0, sparse), `ge-proton` (GE-Proton11-14 tag with `wine`, `wine-staging`, `wineopenxr` submodules; `build-server/` holds our wineserver build) |
| cool_fox (source of the 5 cherry-picked commits) | `https://github.com/DoubleGhosty/cool_fox` |

Linux defaults now include `VICTORY_PORT_CONSTANTS=0` (port 1 off), `VICTORY_CARD_STEPS=1`, `VICTORY_AMBIENT=1` (the four-shader skip is gone: heads fixed, see 7c). Compare runs by the median of the last 9 frame lines (streamed in); the first lines are loading.

Current sandbox settings: `repo` = this checkout, `proton` = the `-victory`
copy, `build_args = -p victory --features diagnostics` (needed for
`VICTORY_KEYS`, debug panel extras, copystat lines).

## 3. Build, run, measure

```sh
victory-sandbox build                 # builds working tree (uncommitted changes included) + userptr shim, installs into runtime
victory-sandbox run                   # plays; log in runtime/logs/run-<epoch>.log
VICTORY_PANEL=1 victory-sandbox run   # debug overlay (F3 toggles)
linux/bench-scene.sh <label> [lines]  # unattended intro 3D scene, prints mean/median ms/frame
VICTORY_X=1 linux/bench-scene.sh ...  # extra switches come from the environment (VICTORY_*, VKD3D_*, RADV_*, MESA_* pass into the sandbox)
```

- Type-check: `cargo check --target x86_64-pc-windows-gnu -p victory-gpu [--features diagnostics] [--tests]` (fast; it really checks).
- Tests needing Windows APIs: build `cargo test --release --target x86_64-pc-windows-gnu -p <crate> --lib --no-run`, copy the `.exe` from `target/x86_64-pc-windows-gnu/release/deps/` into `~/.local/share/victory-sandbox/runtime/`, run `cd ~; victory-sandbox exec proton run 'Z:\victory\<name>.exe' <filter> --ignored --nocapture --test-threads 1`.
  - `xmem` test `view_scaling` (victory-hle): Wine view map cost vs view count.
  - `panel` test `a_box_is_painted` with `VICTORY_PANEL_PPM='Z:\victory\logs\panel.ppm'` dumps the HUD; convert to PNG with a small python zlib script and view it.
- **Test runs use their own saves**: `runtime/state-bench` (a copy of
  `state-backup-2026-11-28`, at the intro), via `VICTORY_DATA_DIR='Z:\victory\state-bench'`
  (bench-scene.sh sets it by default; victory-sandbox lets an environment
  VICTORY_DATA_DIR win since its commit b6287d1). The user plays on
  `runtime/state` and has moved past the intro (2026-11-28): never run tests
  on it, never start runs while the user plays.
- **Sound off for every run we start** (user's request, 2026-11-27): `victory-sandbox run --no-audio`; `bench-scene.sh` does it.
- `bench-scene.sh` presses Enter every 5 s (`VICTORY_KEYS`), waits for N
  frame lines with ≥100 draws, kills the game, summarizes. The 3D scene
  starts ~35 s in. Runs vary a lot (streaming): **always do ≥2-3 runs** and
  compare medians; the mean is wrecked by load stalls.
- Frame-rate line every ~5 s: `INFO victory_gpu::host: X fps, Y ms/frame (P preparing: copies…, textures…; G on the GPU; B copying back…)`. Useful companions (diagnostics build): `the card's clock per frame` (idle split: while our submitting thread worked vs the title had not submitted; our waits for the card), `preparing per frame, the submitting thread`, `copystat: copies per frame` (watches, MB checked/unchanged, guard faults), `copystat: recording per frame` (snapshots, MB compared back), `asking about title memory per frame`, `texture refreshes per frame`, `the relay per frame`, `host copies in the card's memory`, `renderer port 1 (...)`, `title memory in place:`, `dropped N/frame without a host pipeline: <reason>`. Strip ANSI first: `sed 's/\x1b\[[0-9;]*m//g'`.
- `VICTORY_DSTORAGE_LOG='Z:\victory\logs\dstorage.log'`: streaming log; its `M` lines (1/s) = xmem map costs: cols after time: calls, pages, ms, longest, lock-wait, alias calls, alias ms, unmap n, ms, split n, ms, map n, ms, commit n, ms, **pages mapped, of them aliased** (our addition).
- `VICTORY_INPLACE_PROBE=1`: probe at start (+ census at 30/150 s): whether title memory can be the card's memory (private / sections), costs.
- Pipeline warm-up: run once with `VICTORY_PIPELINE_BOOK=1`, then `victory-sandbox warm` (since victory-sandbox 2026-11-28 it runs `victory.exe warm` with the run cache `Z:\victory\cache`; the data folder is not used by the warm-up) (~9 min for 83,556; `--used` does not work: it needs the pipeline library, which vkd3d-proton lacks). Done already for the current translator.
- Kernel log: `journalctl -k --since "30 min ago" | grep -i amdgpu`.
- `perf` is installed but cannot attach to wineserver/game (other user namespace, `perf_event_paranoid=2`). System-wide tracing needs the user to run `sudo sysctl kernel.perf_event_paranoid=-1`; ask first.
- CPU per thread without perf: sample `/proc/<pid>/task/*/stat` utime+stime twice.

## 4. Traps (learned the hard way)

- **Never `pkill -f 'victory.exe run'`**: it matches the calling shell's own command line and kills the tool call (exit 144). Use `pkill -f '[v]ictory.exe run'`.
- Same for `pgrep -f 'script.sh'` in a wait loop: it matches the loop's own shell, so the loop never ends (2026-11-28: every wait ran into its timeout). Use `pgrep -f '[s]cript.sh'`, or wait on the PID. `bench-scene.sh` now stops waiting when the game exits (window closed).
- Foreground `sleep` in tool calls is blocked; inside scripts it is fine.
- `title suspended; ending the title` at the end of a run log means the game was closed (often by the user). Runs do NOT end on focus loss (user, 2026-11-28).
- **`VICTORY_CARD_BUFFERS=0` froze the whole machine** (hard reset, journal lost its last 15 min; 2026-11-28, second run with it). Do not run it again.
- **`victory-sandbox run --rt` (ray tracing) crashed the user's window manager (Hyprland) on 2026-11-27. Do not run with ray tracing unless the user asks.**
- Long jobs (builds, warm-up): run in background and wait for the notification; do not poll.
- Running downloaded scripts (e.g. GE's prep script) was refused once by the auto-mode classifier; the user then explicitly allowed patching/building wineserver. Ask before running other third-party build scripts.
- `victory-sandbox` passes only `VICTORY_*, PROTON_*, VKD3D_*, DXVK_*, RADV_*, MESA_*, AMD_*, WINEDEBUG` into the sandbox (plus LD_PRELOAD for the shim).
- Wine's HLSL compiler (vkd3d-shader via D3DCompile): **embeds no root signature** (so `CreateRootSignature` from a blob fails E_FAIL → make it with `crate::rootsig::make`) and **has no `Load` on `RWByteAddressBuffer`** (E5005 → use `RWStructuredBuffer<uint>` word-indexed, same bytes). Compile our shaders with `crate::host::compile` (logs errors). Any of our own shaders still using the old pattern silently fails under Wine: grep `CreateRootSignature(0` and `RWByteAddressBuffer`.
- vkd3d-proton's `OpenExistingHeapFromFileMapping` maps a view, imports it, and **unmaps it at once**: with the shim the import follows the view → never use it; open sections through a whole view we keep (`OpenExistingHeapFromAddress1`).
- vkd3d-proton host import failure **falls back silently** to its own allocation and reports success ("Failed to import host memory" only with `VKD3D_DEBUG=warn`).
- `xmem::on_wine()` (hle) and `victory_gpu::wine::on()` (gpu; re-exported as `victory_hle::wine`) detect Wine.
- Edition 2024: `std::env::set_var` is unsafe; done once at the top of `main` (Linux defaults).
- The README had external edits between my reads twice; re-read before editing.
- Commit frequently (user's request), small commits, push to `personal HEAD:main`. Commit trailer:
  ```
  Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
  Claude-Session: https://claude.ai/code/session_01Ck4nRpWH6VV2Mnex5soPyy
  ```
  (use the session line the current system reminder gives, if different).

## 5. What has been done (commits on `main`, newest last)

1. Forked as standalone public repo (no "forked from"); `a-publier` pushed as `main`.
2. Cherry-picked the user's 5 cool_fox commits (`1ce5e6e`…`7426b19`): indirect clamps with Wine's compiler, one back edge per loop header, 256 MiB pipeline worker stack, compose/ambient/depth-plane/keep-awake root signatures in code (`rootsig.rs`).
3. `0a3c1d5` Series S by default (`--console series-x` for the other).
4. In-place probe fixes (`491672e`, `94ca540`, `c65aee0`).
5. `e0593f3` **userptr shim** (`linux/userptr-shim/userptr_shim.c`): LD_PRELOAD wrapper of `drmCommandWriteRead` that drops `AMDGPU_GEM_USERPTR_ANONONLY` (libdrm passes flags 0xe) for `DRM_AMDGPU_GEM_USERPTR` (0x11). Real function looked up via `dlopen("libdrm.so.2", RTLD_NOLOAD)` (RTLD_NEXT fails: the loader opens RADV RTLD_LOCAL; that bug made all GPU allocations fail once). victory-sandbox builds it into `runtime/linux/libvictory_userptr.so` and sets `LD_PRELOAD` (`VICTORY_USERPTR_SHIM=0` disables; `VICTORY_USERPTR_SHIM_LOG=1` logs). Result: page pool sections readable/writable by the card in place (probe VERDICT all true).
6. `b54093f` **wineserver patch** `linux/wine/0001-server-index-process-views-by-address.patch` (process views also in an rb-tree by base; `find_mapped_view`, `find_mapped_addr`, `is_valid_view_addr` use it) + `linux/wine/build-wineserver.sh` (clones GE tag, applies GE's Wine patch section 2 of `protonprep-valve-staging.sh`, our patches, `make_vulkan`, `make_specfiles`, configure without most deps, `make server/wineserver`, installs into `<proton>-victory` via `cp -al`, renames it in `compatibilitytool.vdf`). Built and in use. Also `xmem` `view_scaling` bench, alias counters, `linux/bench-scene.sh`.
7. `86e3e3f` **debug panel Linux rows** (`crates/victory-gpu/src/host/panel.rs`, canvas 540×434): IDLE (TITLE/OURS/BACK), PREP (CPY/TEX/REMAP), MAPS (/s and ms each; counters `victory_gpu::wine::TITLE_MAPS`, fed always by `xmem::counted`), TRACK (write-watch ms, guard faults, pipeline wait), LINUX (MB in place, WINE, SHIM). Orange when bad.
8. `75f184b`, `e2cdf4c` **Linux defaults** (`apps/victory/src/main.rs` `LINUX_DEFAULTS`, set before anything reads env, only under Wine, `VICTORY_LINUX_DEFAULTS=0` disables): `VICTORY_CARD_BUFFERS_MIN_MB=1`, `VICTORY_PORT_CONSTANTS/DESCRIPTORS/CBV/GUARD/JOURNAL=1`, `VICTORY_MAP_THREADS=1`, `VICTORY_TEXTURE_NO_WAIT=1`.
9. `564f728` `VICTORY_PORT_ALL=1` (port 1 for any stretch of a section, not only <4 GiB). Off.
10. `59865fa` `VICTORY_INPLACE_GROUP=1` (in-place buffers share 64 MiB-chunk heaps). Off (did not help).
11. `09db1f1` **card compare works under Wine** (`CARD_COMPARE` in `host.rs`: root signature via `rootsig` incl. new `Param::Srv`, structured buffers). Enables host copies in the card's memory.
12. README rewritten around the fork (idea, setup, measurement table, findings). CLAUDE.md (this file).

victory-sandbox repo: `e1626b1` original, `e26e367` builds/preloads the shim.

## 6. Measurements (intro 3D scene, bench-scene.sh, Series S, RT off)

| State | Median ms/frame |
|---|---|
| Start (upstream switches, debug log) | ~1,100 (GPU busy ~7%) |
| Ports 1,2,5,6,7 (+shim) | 943 |
| + MAP_THREADS=1, TEXTURE_NO_WAIT=1 | 289-435 |
| + patched wineserver | 94-103 (those two switches then irrelevant: 99-103 either way) |
| + card compare + CARD_BUFFERS_MIN_MB=1 | 76-122 (3 runs); 55-80 steady after streaming, up to 18 fps |
| + port 1 off, fast_local | 73-79 (5 runs), means 77-94, no post-load stall |
| + `VICTORY_CARD_STEPS=1` | **67-70** streamed-in median (78-80 without), 0 settles |

Micro: Wine view map with 1k/65k views: 25/210 µs before, 15/8.4 µs after patch; unmap+map at 65k: 506 → 9.9 µs. In game before: ~2,240 maps/s, ~1,100 unmaps/s at ~2.3/1.5 ms each; wineserver at 92% of a core.

Current breakdown of a ~55 ms frame: card busy ~63% (~35 ms, title rendering + our uploads/compare passes); card idle ~21 ms = ~16 ms our submitting thread preparing (refreshes ~14 ms) + ~5 ms title not submitting; submitting thread waits ~17 ms/frame for the card; relay (copy-back) ~20 ms on its own thread; ~2,550 dispatches/frame dropped (ray-tracing structure builder off). Most runs: one 3-6 s stall right after the world loads ("on the GPU" and "copying back" both ~5.7 s); no amdgpu fault in dmesg.

**Step 1 result (GPU timing, 2026-11-27, commit `271685b`):** with
`VICTORY_GPU_TIMING=1 VICTORY_D3D12_DRED=1` each group of lists runs alone
between two timestamp lists (`stamps::bracket`); copystat prints `the card's
time by list (timing run), per frame, between stamps around each`. Intro
scene: card's own work 25-33 ms/frame = title lists 21-29 ms, preludes <1 ms,
card compares ~3 ms. Title time is flat (1,500 command kinds, none >0.45
ms/frame; dispatch 8-10, indirect 7-11, alias copies 1.6, draws 1.5). The
minimum send+signal round trip per list under Wine is ~270 us (timing mode's
wall clock is thus ~75 ms/frame of overhead; its fps mean nothing). ⇒ The
GPU is not the limit; resolution/FSR (step 5) is not worth it now. Go to
step 2/3 (waits, CPU copying).

**Step 2 result (2026-11-27):** the ~16.5 ms/frame the submitting thread
stood waiting were ~3 settles/frame for "title memory read by a fill of
upload memory" (small constant-buffer fills, +0x220/+0xf0/+0x340, inside
ranges a flight's shader declares it writes). `VICTORY_FILL_TITLE=1` removes
them (waits 16.5 → 1-2 ms, settles 3 → 0.4/frame) but frames are **not
faster** (steady 54-86 ms); `=2` in an in-run A/B (`VICTORY_AB=10,VICTORY_FILL_TITLE`):
medians 57-63 vs 55-65, p90 a bit lower. Not made a default (mode 1 can read
a constant before a flight's write lands). Why no gain: **the CPU is
saturated** — the process uses 420-600 ms CPU per 55-85 ms frame (7-8.5 of 8
cores), and the title records on 5 threads that each spend 62-74 ms/frame
inside our list calls (8-10k calls each, ~7 us/call, 234-343 ms/frame
total). Frame time ≈ recording time per thread; the submitting thread is
mostly idle (between submissions 52 ms, 4 ms of it running). ⇒ Step 3 must
cut list-call CPU first. `VICTORY_CARD_STEPS=1/2` (the fills/copies done on
the card) not yet tried.

**Step 3 so far (2026-11-27): where list-call CPU goes.** Diagnostics
builds log `list calls by place` (`with_state` is `track_caller`) and `list
calls by place, parts` (`copystat::mark("label")` inside a call adds the
time since the previous mark to (place, label); marks in `bind`, `tables`,
`readable`, `execute_indirect`). Marks cost ~0.3 us each, which inflates
the parts. Unmarked: `execute_indirect` (list.rs ~1917) 24-30 us × 2.5-5k
calls = 74-122 ms/frame; `dispatch` ~9 us × 3-4k = 30-37 ms; `dispatch_mesh`
~35 us × ~360 = 12-14 ms. ~80% of it is `State::tables` (descriptor
tables): an indirect call makes ~18 views readable (86k/frame from indirect
alone) and most tables are new per draw (~6k new fresh tables/frame), so
the per-list `ready_once` fast path rarely applies. Per view ~1 us spread
over: descriptor lookup (`descriptor::view`, `record_at`/`make_listed`),
`readable` buffer part (deferred refresh + gpu_writes bookkeeping),
`readable` texture part (upload_from, twin_use, ensure_state). No single
hotspot at this granularity → needs a sampling profile (perf) to go
further.

**perf works** (user ran `sysctl kernel.perf_event_paranoid=-1`; resets on
reboot). Scripts: `linux/perf/record-scene.sh <dir>` (bench + 20 s `perf
record -a`; copy `runtime/victory.exe` into `<dir>` first), `python3
linux/perf/ours.py <dir> <dir>/victory.exe [n]` (our functions by samples),
`python3 linux/perf/bythread.py <dir> <exe> <base hex> <comm or tid>...` (one
thread's samples by function; base from `<dir>/maps.txt`). Recipe: start `linux/bench-scene.sh`, once in game `perf record -a
-F 1999 -- sleep 20`, then `perf script -F comm,tid,ip,dso`. victory.exe
is not at its preferred base (0x140000000) under Wine: take the base from
`/proc/<pid>/maps` (the mapping of victory.exe at file offset 0), RVA = ip −
base, names from `x86_64-w64-mingw32-nm -C` (or addr2line with line
tables); its code shows as anon (`perf-<pid>.map`), mixed with the title's
own code (outside victory.exe's range). Profile 1 (before fast_local), 20 s
all CPUs: title code ≈2.6 cores, ours ≈2.9, kernel ≈2. Ours: 13.7% std
`thread_local` `guard::enable` (fixed: `fast_local.rs`, commit `11e135d`),
then safe_copy/merge ~19%, `State::tables` ~5-7%, zlib+bcpack (streaming)
~6%, XMA/Opus audio decoding ~9% (runs even with `--no-audio`), SipHash
~2.5%. After fast_local: ours −11% samples; per-thread: 5 recorders ~31%
of a core each, title main thread 63%, **vkd3d_queue 38% (36% in kernel:
`hmm_vma_walk_pmd`/`vm_normal_page`, amdgpu re-validating userptr BOs on
every CS)** — no thread saturated any more: the frame is latency-bound.

**Step 4 (post-load stall) found (2026-11-27):** renderer port 1's region
is the only userptr BO (185 MB; `VICTORY_USERPTR_SHIM_LOG=1` lines land in
the run log). amdgpu `hmm_range_fault`s every userptr BO at every CS (RADV
puts all BOs in every submission) and its MMU notifier fires on any
mapping/protection change in the range. Port 1 on: 4/4 runs had 0.3-1.3 s
frame lines after loading (means 153-356); off: 4/4 runs none (means 77-94),
steady state equal (72-79). Linux default `VICTORY_PORT_CONSTANTS=0` now
(commit after `6cb8a6a`); bench-scene.sh no longer forces the port
switches. Consequence for in place (step 3 structural idea): any userptr
import pays per-CS page walks proportional to its size; in place needs
driver-allocated memory mapped into the title instead of imports.

Negative results (keep, do not retry blindly):
- Copy-mapping the page pool instead of Wine views: impossible, 96% of mapped pages are aliases (shown elsewhere already; the title maps pages into a pool view and the GPU's `CopyPageMappings` aliases them into tiled heaps).
- `VICTORY_INPLACE=1` alone: 356 MB in place, no fps change (most memory is page pool = view memory, which `inplace` refuses).
- `VICTORY_INPLACE=2` + `VICTORY_LATE_WAIT=0`: every submission waits for the card (539 ms, pre-wineserver-patch).
- `VICTORY_INPLACE=2` + `PORT_ALL` with late wait on (patched server): card 98-100% busy, 255-271 ms. Grouped heaps: 341-396 ms. Hypothesis (unconfirmed): under Wine, write-watch resets/guards are `mprotect`, which fires the userptr MMU notifier; amdgpu invalidates the import (and may wait for the GPU), then refaults the range at the next CS. Needs kernel tracing to confirm (amdgpu tracepoints / perf with paranoid -1).
- `PORT_ALL=1` alone: 95-108 ms (no gain; most refusals are private memory).

## 7. Key code map

- `crates/victory-hle/src/modules/xmem.rs`: title memory; page pool = sections (`CreateFileMappingW`, SEC_COMMIT under Wine) shown through 64 KiB views (`MapViewOfFile3` into placeholders); `change`/`map`/`unmap`/`map_alias`; `counted()` times calls; `ALIASING`, `note_shown`; `arrange` makes <4 GiB reservations one stretch for port 1; tests incl. `view_scaling`, `map_bench`.
- `crates/victory-gpu/src/shadow.rs`: host copies of title buffers (`Shadow`), in-place form `Shadow::placed`, card buffers (`cards()`, `VICTORY_CARD_BUFFERS_MIN_MB`).
- `crates/victory-gpu/src/inplace.rs`: probe, census, `place_for` (levels via `VICTORY_INPLACE`), `place_part`, grouping (`VICTORY_INPLACE_GROUP`), `bytes_in_place`.
- `crates/victory-gpu/src/port.rs`: renderer port 1 (regions = our own view of a section stretch, opened as heap); `all()` = `VICTORY_PORT_ALL`.
- `crates/victory-gpu/src/watch.rs`: write watching + guards (port 6 there too); `copystat.rs`: per-frame counters (`peek`).
- `crates/victory-gpu/src/texture.rs`: texture refreshes, `no_wait()`, `REFRESH_WAITS`.
- `crates/victory-gpu/src/host.rs`: frame line, card clock, preparing, late wait (`late_stage`, relay → stage 3 by default), card compare (`CARD_COMPARE`, `make_card_work`, `card_ready`), `compile()`.
- `crates/victory-gpu/src/rootsig.rs`: root signatures in code (`Param::{Constants, Uav, Srv, SrvTable, UavTable}`).
- `crates/victory-gpu/src/wine.rs`: `on()`, `shim()`, `TITLE_MAPS`, `note_map`.
- `crates/victory-gpu/src/host/panel.rs`: HUD.
- `apps/victory/src/main.rs`: CLI (`run`, `warm`, `--console`), `LINUX_DEFAULTS`.
- `apps/victory/src/fsr_4k.rs`, `crates/victory-hle/src/modules/fidelityfx.rs`: PC FSR 4.1.2 bridge (Series X 4K output; `VICTORY_FSR_4K`, needs AMD's signed `amd_fidelityfx_upscaler_dx12.dll`).
- `crates/victory-gpu/src/pipeline/known.rs` + `apps/victory/src/warm.rs`: pipeline book and warm-up.
- `crates/victory-hle/src/modules/gameinput.rs`: `VICTORY_KEYS` scripted input (diagnostics).

## 7b. State at the end of the 2026-11-27 session

Steady (streamed-in) frame ~65-70 ms (~15 fps), no post-load stall. The card
is not the limit (own work 25-33 ms) and no thread is saturated. The
critical path is now **the submitting thread**, busy ~48 ms a frame in
submissions (diag line `thread N submitted`): refreshes ~25 ms (flushed on the
`victory-wide-*` pool; write watch = Wine `NtGetWriteWatch` → `PAGEMAP_SCAN`
under the process-wide `virtual_mutex`, 1,255 asks/frame over 8.3 GB of which
8.2 GB unchanged, 103 ms CPU over all threads), snapshots ~9 ms, copies in the
card's memory ~6 ms, planning card steps ~3.5 ms, copies/fills ~5 ms. The
card idles ~29 ms a frame behind it. Recording threads ~30 ms/frame each.

Tried this session, kept: GPU timing stamps (`271685b`), list-call places
and marks (`VICTORY_MARKS=1`), fast_local (`11e135d`), port 1 off
(`300718f`), `VICTORY_CARD_STEPS=1` (`fb52a1b`), AVX2 `memcmp`
(`apps/victory/src/fastmem.rs`; Wine's ucrtbase memcmp is 8 B/step; no
measurable fps change, 69/77). Not kept: `VICTORY_FILL_TITLE=1/2` (card
steps does it correctly), `VICTORY_CARD_STEPS=2` (65-66 vs 67-70: maybe 2-3
ms, within noise; its doc names a stale-read risk), port 1 on.

Next ideas, by expected gain:
1. Make the submitting thread's refresh cheaper: fewer/smaller write-watch
   asks (most of 8.3 GB/frame is unchanged; ranges asked per copy span), or
   take `NtGetWriteWatch` out of `virtual_mutex` contention in Wine (we
   already build wineserver; ntdll.so would be the same recipe), or move
   the asking off the critical path (`VICTORY_ASK_EARLY`, `VICTORY_ASK_SPREAD`
   exist: measure).
2. Snapshots (9 ms) and card copies (6 ms) on the submitting thread: can they
   go to the pool / relay?
3. CPU elsewhere: audio decoding (XMA/Opus) ~9% of our CPU, zlib/bcpack
   streaming ~6%, SipHash maps ~2.5% (`RandomState` on hot `HashMap<usize,_>`),
   QPC/rdtscp from diagnostics timing ~1.3% of all samples.
4. Port 1 / in place done right: driver-allocated memory mapped into the
   title instead of userptr imports (any userptr costs a page walk per CS).

## 7c. Picture survey (2026-11-27, late)

Screenshots: `VICTORY_CAPTURE='Z:\victory\logs\<dir>' VICTORY_CAPTURE_WORLD=1
VICTORY_CAPTURE_WORLD_ALSO=200,400,...` (half-size PNGs + `-ops.txt` per
world-relative frame listing every draw and drop) in runtime/logs/shots-*.
Found and fixed:
- Interiors/faces black: the indirect-light stand-in `VICTORY_AMBIENT` was
  off; now a Linux default `1`.
- 6 compute pipelines skipped as "the driver's compiler crashed on it before"
  (in `cache/pipelines/warm-bad.txt`: "hung for 180 s" in an old warm-up);
  they build fine now (`VICTORY_WARM_BAD=0` run). File emptied, backup
  `warm-bad.txt.bak-2026-11-27`.
Still wrong (user confirms; existed before this session):
- ~~Heads missing~~ fixed 2026-11-28 (see below). Skin elsewhere green
  (arms/neck, frame 2836 of shots-warmbad): not rechecked since.
- **Black noise** on textures and floors; **black triangles/planes** blinking.
- Checkerboard/comb artifacts on some surfaces (shadow edges, windows).
Other forks (trustno1-coder/VIctory-NVIDIA, DexNom/VIctory, Marvisak/VIctory
upstream 479 commits past our base) look right on their hardware. A trial
merge of upstream/main: 72 files in conflict (host.rs 63 hunks, draw.rs 46,
descriptor/host.rs 30). Single DexNom fixes (921d8d3b sparse textures) don't
apply either. Integer-target blending (DexNom ddb73326) we already have.

### 7d. The 2026-11-28 sessions: heads fixed, what was learned

**Heads (FIXED, commit `8698b5de`).** In ~3 of 4 runs every character lacked
the skin of its head (hair, eyes, teeth floating) for the whole run; good
runs had all faces. Cause: the pipeline wait budget (`pipeline/make.rs`
`wait`, `VICTORY_PIPELINE_WAIT_MS` 500, shared across threads) was taken
whole by the first waiting thread; other recording threads meeting an
unmade pipeline meanwhile dropped their draw at once. At world entry 63-174
draws were dropped per run; bad runs always included compute
`7879df3c227ee5ad` (one-time, world's first frame). Fix: concurrent waiters
share one wall-clock deadline. Result: 0 drops, faces 6/6 runs; the
4-program `VICTORY_SKIP_PIPELINES` default removed (median 67-70 ms after).
Found by naming shaders in the "DROPPED being made: <hashes>" listing lines
and diffing good vs bad runs.
- **Lesson: a picture bug that is all-or-nothing per run → diff what loading
  dropped / did between good and bad runs. Judge only over 3-6 runs; single
  runs misled the whole day** (the 4-program skip, the "d583dc23
  regression", a TLS theory were all noise).
- **Still to check: facial expressions.** The four face-network programs
  (6a04b371, 164a8fa9, 13c8daa0, da2fdff4; 20 programs in the face list of
  frame-1152-ops) run again now. 164a8fa9/13c8daa0 are exact on RADV
  (test `face_network_elementwise_programs_compute_on_halves`); the others
  untested; nobody has looked at a talking close-up yet (diner waitress
  ~world+300). Next: capture a frame sequence of a dialogue and compare
  mouth shapes, or ask the user to watch.

**Black / green-speckled face skin (FIXED, 2026-11-28 evening).** Per run
(3 states seen in 3 runs: black, green specks, right; diner close-up
world+312..348, the shot shifts with frame rate, so capture several
offsets). Bad already in the albedo G-buffer (f27). Cause: the bake's
texture pass (`draw.rs` `early_textures` → `heap_textures`) refused new
textures once `resource::room` was false (card at its line, reached 5-15 s
after the first bake in every run); refused slots are also *held* ~4 s and
not even due. Fix: a bake pass over the line releases held slots and makes
textures past it, `VICTORY_BAKE_OVER_LINE_MB` (1024/pass; 0 = old); log
"textures a bake picks are made past the card's line". 6/6 runs right,
median 63-67 ms (unchanged). Expressions themselves animate (brows/mouth
change across inmate close-up frames); a talking close-up mouth check is
still open. Eyes look glowing white in diner close-ups (not looked at).
Scripts used: `shot.sh`/`dtg.sh` patterns = `linux/check/faces.sh` with
`VICTORY_CAPTURE_WORLD_ALSO=300,312,324,336,348` (create the capture dir
first, or nothing is written).

**Glowing eyes + the stand-in never ran (found 2026-11-28 late, fix
UNTESTED, uncommitted in the working tree).** Diner close-ups: eyes glow
blue-white, iris lost; the albedo G-buffer has the iris. The glow is in
`CS_ScreenProbes_TemporalResolve`'s (34fb51b8) UAV at table (1,192), a
1280x720 R11G11B10 glossy-light image: sky light indoors without rays.
Not the cause: the six EYE_RETROREFLECTION lighting shaders (skipped: still
glowing), `CS_ScreenProbe_RayMiss` b48d48f8 (skipped: still glowing).
And: **every run logs `no stand-in for the indirect light
error=E_INVALIDARG`**: `ambient.rs` root signature (from 7426b197) had 12
constants and no u3, the shader 15 and u3. So `VICTORY_AMBIENT=1` has done
nothing on this fork (also why `VICTORY_AMBIENT=0` changed nothing). Working
tree: root signature fixed (15 constants, Uav(3)) + new `clear_gloss` pass
bounding (1,192) by `VICTORY_AMBIENT_GLOSS` (2) x the light around. Next:
build, check the log has no "no stand-in", compare interiors/eyes over 3+
runs (the stand-in coming alive changes all indoor lighting: check for
over-bright or blotchy rooms), then commit. A test run was stopped by
Claude Code for low system memory (game + build); memory was fine after.

**Face animation (2026-11-28 evening).** The face rig is a small neural
network of the title's compute programs (`CS_*Operation_*`: ZeroOperation
6a04b371, VecMatMulAligned 7de0f9db, Silu a06ef094, GatherAligned 7a38ed7f,
AddBroadcast 5e5d98e4, SmallMatMul 0709e835, MatMulAligned f8425d3c,
SliceCopy 6b176df5, PlaceAdd d4bc6660, Mult 164a8fa9, Add 13c8daa0, Place
7dfd9a07, Concat e8820cb2, TransposeVecMatMul b22a16a1, Gather aaf7da7a,
VecMatMul 3d65925d, Clamp 21e30428, Formula 0aa79340 (an interpreter of a
bytecode, 7 UAVs); halves in R16G16B16A16_UINT/R16_UINT views, d16 accesses).
1. Zeros everywhere until `VICTORY_D16_TABLES=1` (commit 16258208, now a
   Linux default + host stride words for dynamic slots). User: other mouths
   move since.
2. Tests on RADV (stride_tests `face_network_*`, need
   `VICTORY_FACE_DIR='Z:\victory\logs\shaders'` + `VICTORY_D16_TABLES=1`,
   helper `run_face_program` passes the stride table as root SRV): Mult,
   Add, SiLU, Clamp, TransposeVecMatMul (wave64 DPP/permlanex16 reduction),
   VecMatMul (LDS tree, threads leaving before barriers), both mat-muls'
   second chunk: all exact. Not tested: Formula, the aligned mat-muls,
   gathers, concat, place/slice.
3. Stale controls (jitter, "some faces glitch"): the title writes the
   network's per-frame controls (triple-buffered, 13,720 B at 0x1a8939c00 /
   0x1a8936600 / 0x1a470a000, read by Formula) *after* the submission that
   reads them. `VICTORY_BUFDUMP` now also writes `-cpu.bin` (title memory at
   the dump): stale frames always had title memory newer than the host copy.
   Not the guards (VICTORY_PORT_GUARD=0 still stale), not missed writes
   (VICTORY_REFRESH_CHECK silent), waits honoured (no forced waits).
   `VICTORY_ASYNC_SUBMIT=1` (queue/behind.rs, our thread prepares
   submissions later): host copy == title memory in every dialogue frame.
   One run 73 ms/frame; checking perf + a red smear on the waitress's head.
   Made a Linux default (`VICTORY_ASYNC_SUBMIT=1`): 63-65 ms, no smear in 2 runs.
4. Still: protagonist's mouth wide open, distorting the face (user), with
   async too. **Skipping only Formula 0aa79340 (`VICTORY_SKIP_PIPELINES`) gives
   her a normal closed mouth** (run shot-noformula): the Formula translation
   computes wrong values. It translates under VICTORY_STRICT_JOINS (not the
   silent-zero join). Next: dump its output (which UAV is @0) for NaN/huge
   values, then instruction tests of its unusual forms (SDWA on integer ops:
   v_cmp_eq_u16 src0_sel:WORD_1, v_lshrrev_b32 src1_sel:WORD_0 with an SGPR
   shift, v_cvt_f32_u32 src0_sel:WORD_0; d16_x loads keeping the high half;
   v_cmpx_ne_u16; the exec juggling of its loops).
   Checked since: its inputs are right (bytecode/constants 75a16e000 equal
   title memory in 47/47 frames; controls fresh with async submit); its
   s_barrier is lowered with the UAV fence (mode 1|2|8); the SDWA decoder
   reads S0/S1 (bits 23/31), sel/sext/neg/abs right. Structure: phase 1
   copies controls into a work array (store via the R16G16B16A16 view at
   table @0), s_waitcnt_vscnt + s_barrier, phase 2 interprets bytecode
   (R16 view @48, d16_x loads, opcodes 0-14 by low byte) reading the work
   array through an R16 view (@24) of the same memory (c6dc../c6dd..) and
   writing @24/@40. Next: a replay test (all 7 UAVs from a bufdump + the
   CBV at @56, which bufdump does not capture yet: table CBVs skip
   `readable`, draw.rs:3623) on RADV vs WARP; if equal, a small CPU emulator
   of the ~60 instruction kinds it uses as the reference.
   **Done (commit after dc00be2c):** bufdump now logs "a table place" lines
   and writes `cb-<hash>-at<dword>-<addr>-<n>.bin` (hook in the fresh-table
   loop, draw.rs `bufdump_place`). Layout: @0 f12 and @24 f57 = the 24 MB
   scratch (c6ed30000), @8/@16 f12 and @48 f57 = the 7,856 B blob
   (758bce000), @32 f12 = controls, @40 f57 = 1 MB out (c6ec30000), @56 CBV
   32 B (`0,0,c2,0, 5,c5,0,0`, four setups a frame: c2 in 0x14/0x64/0x8c).
   Replay test `face_network_formula_replay` (`VICTORY_REPLAY_DIR`, files +
   slots.txt, test host `View::AliasUav` for views of one buffer): **RADV
   and WARP agree word for word** -> the translation, not the driver.
   Emulator `linux/check/formula/emu.py <.s> <replay dir>` (wave64, exec
   masks, SDWA, d16; numpy halves): differs from the translation in 190 of
   278 out halves and 229 scratch halves; translation writes inf, -pi/2,
   -pi, -3pi/2 where the emulator has ~0.1-0.27. Emulator variants
   (V_D16_ZERO, V_F16_KEEP) change nothing. TRACE=<at>,<element> prints the
   stores to one element: scratch half 236384 is written by wave 2 lane 1
   (opcode 10 max, 0) then wave 8 lane 2 (opcode 3 add, 0.2234): two
   threads, one slot -> either an emulator address bug (the thread's base
   comes from an approximate-float division at 0x74-0x120: check it), or
   the formula's threads depend on each other's writes in an order the
   console's timing gives (then the translation needs that order).
   Interpreter: per thread `s57` steps over its bytecode (@48, 8-byte
   aligned records, opcode = low byte, arity table 0-14), operands fetched
   in a per-lane loop with a scalar counter s32 (0x620-0x694, v_bfi into
   v18 halves), result stored at 0x6cc.. via @24 (s[12:15]); opcodes 3 add,
   4 sub, 5 mul, 6 div (rcp, mul), 7-10 min/max..., 11 sin, 12 cos (1/2pi
   inline consts, verified exact), s_setreg MODE round = harmless.
   **Narrowed (late 2026-11-28):** the step loop is an outer loop of 12
   (`s56`, count = blob half 43; barrier at 0x298 at its top). Patch blob
   half 43 to K (copy blob12.bin, struct.pack_into('<H', b, 86, K)) to run
   K steps; compare `emu.py` with the replay's result-*.bin. Findings:
   (a) default f16 rounding is toward zero (host f32tof16); the program
   sets MODE round = nearest: with `VICTORY_F16_NEAREST=1` K=1 is
   **bit-exact** (without: 1-ulp-low diffs). Make it a default after a game
   check. (b) emulator min/max fixed (-0 < +0). (c) At K=2 one diff: thread
   644 (wave 10 lane 4) reads scratch half 236308 at step 2 (pc 0x66c, the
   operand loop) and gets the slot's OLD value 0x111f; thread 0 (wave 0
   lane 0) wrote 0x382d there at step 1 (pc 0x6cc, opcode 3), before the
   barrier. RADV and WARP agree, so the DXIL itself reads stale: not a
   cache issue. The barrier has wait+UAV fence (writes_uavs true, mode
   1|2|8, group_sync 2, no_barrier mesh-only). Emulator without barriers
   (EMU_NOBARRIER=1) matches far worse, so steps are ordered in general.
   Next: why that one read is stale. Ideas: the operand index the
   translation computes (bytes assembled with SDWA from d16_x loads at
   0x634-0x668: `v_lshrrev_b32 v14, s55, v14 src1_sel:WORD_0`, `v_lshlrev_b32
   v13, 8, v13`, `v_and_or_b32`), i.e. it may read another slot that
   happens to hold 0x111f too (check: 0x111f elsewhere in scratch.bin?);
   the scalar loop counter s32 (per console wave) under the host's
   per-lane lowering when lanes leave the operand loop at different
   counts (v_bfi mask `s51 << (16*s32)` picks the half); a VICTORY_LOG=debug
   or an IR dump of the translation around 0x620-0x694. Tools:
   TRACE=<at>,<idx> (stores), TRACE_LOAD=<wave>,<lane> (loads), DIV=1.
   **Later (same evening), all tested on the replay, none changes the
   result (133 scratch / 151 out halves off the emulator, with
   VICTORY_F16_NEAREST=1):** translator switches WAVE_WIDE/DEEP_SKIPS/
   LOCAL/OWN_BITS/FIRSTLANE_OWN/STRICT_JOINS/CUT_WAITS/HOST_WAVE; marking
   every UAV of barrier programs globallycoherent (typed too; SPIR-V then
   uses the Vulkan memory model with MakeTexelVisible); one handle per typed
   UAV descriptor made in the entry block (dxil-spirv otherwise splits a
   UAV's loads and stores into a restrict NonWritable and a NonReadable
   variable, since it tracks typed UAVs per handle; with one handle scratch
   is one read-write variable `_27`); both together. RADV_DEBUG=llvm (likely
   no LLVM backend). Reverted (no gain). Also learned: vkd3d-proton's
   "WARP" device is very likely RADV itself, so RADV/WARP agreeing proves
   nothing. dxil-spirv is built at upstream-src/dxil-spirv-tool/build/
   (`dxil-spirv x.dxil --glsl --bindless`); the replay test writes
   `formula.dxil` into the replay dir. Probe that proved the stale read:
   set scratch half 236308 to 1.0 -> at K=2 half 237636 = -2.0 (reader
   saw the start value), at K=1 237636 untouched (the read is in step 2)
   and 236308 = 0x382d (written in step 1). Translated GLSL: barrier at the
   top of the 12-step for(;;), exit `step+1 == count` (or 4096), stores all
   inside it. Open: why the step-2 read misses a step-1 write. Next
   candidates: (1) check the emulator itself once more around that store
   (pc 0x6cc, thread 0, step 0) by re-deriving the operand/target address by
   hand from the blob; (2) run the replay with `VICTORY_LOG`/a
   `VICTORY_REPLAY_DUMP` of the GLSL and simulate the GLSL (spirv-cross is
   not installed; the GLSL from dxil-spirv is readable) for thread 0 and 644
   only; (3) try lavapipe (Mesa software Vulkan) as a second device:
   `VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.x86_64.json` for the
   replay, if installed, to tell driver from translation for real.
   `linux/check/formula/try.sh VAR=val` replays and counts the diff.
   Single-instruction tests of all its unusual forms pass (valu_tests
   `sdwa_f16_ops_on_the_halves_of_one_register`,
   `f16_inline_inverse_two_pi_and_the_formula_sine`). Wrong values, not stale: suspect Formula (her-only, once a
   frame) or an untested op at her sizes. Scripts in the job tmp:
   shot.sh (captures), stale.py/cmp.py (staleness from bufdumps).
- Ambient stand-in: E_FAIL after the root signature fix (working tree logs
  which part fails now: "the stand-in's ..." warnings). bufdump `-cpu.bin`
  change also uncommitted.

**Other things established that day (keep):**
- Translator cache: keyed by `victory_shader::TRANSLATOR_VERSION` (now 2);
  **bump it whenever the translator changes**, or old translations are
  served silently. `VICTORY_SHADER_KEY=source` = a separate cache set per
  build (used for tests). Warm-up redone for version 2 (83,556, 0 bad).
- d583dc23's host half removed; its table d16 lookup is `VICTORY_D16_TABLES=1`
  (off, in the cache key).
- `fast_local`: TLS index ≥64 read via `TlsGetValue` (harmless fix).
- The title's GPU timestamps say 65-130 ms/frame (written at submission
  end); `VICTORY_TITLE_GPU_MS=<ms>` fakes them. No effect on heads.
- Head-skin bake at load (d126bcae/fcee6129/c0a7fe77 into 2048² targets →
  95988cc1 BC-encodes into R32G32B32A32_UINT 32x32/1x1 scratch → copies into
  128x128 BC3): works, identical in good and bad runs.
- Ruled out as picture causes: late wait off, card copies off, card steps,
  barrier after every dispatch, bake upload budget, sound, dstorage (no
  request failures in any run), `VICTORY_INPLACE=1`.
- DexNom/VIctory (remote `dexnom`, fetched; merge base ffe310eb 11-24, 340
  commits theirs): their dstorage page-0 fix (d09f3aa8) does not apply (our
  retry path differs; no failures logged). Their GPU commits not in our tree
  are listed by `git log ffe310eb..dexnom/main -- crates/victory-gpu`;
  candidates for the remaining picture bugs: 921d8d3b (quad sampling, sparse
  textures), bc3cd4b0, cd94d353/940d32f6 (shader-written pages), 4051149c,
  0f637570/27c3dc9d (page table for raw addresses), 77053a0c (shader
  accuracy), 13bbd6fe. Most will not cherry-pick cleanly.

**Diagnostic tools added (diagnostics builds):**
- `VICTORY_CAPTURE='Z:\victory\logs\<dir>'` + `VICTORY_CAPTURE_WORLD=1`
  (+ `VICTORY_CAPTURE_WORLD_ALSO=30,300`) or `VICTORY_CAPTURE_FRAMES=a,b`:
  screenshots + `frame-N-ops.txt` (every op, drops with shader hashes;
  ops span several lines: join with awk on `^[0-9]+ list `).
- `VICTORY_DUMP_TARGETS=1`: every render target/copy destination of listed
  frames as PNG (G-buffer: 1280x720 f27 colour, f28 normals/material);
  unsupported formats log their non-zero byte count.
- `VICTORY_DUMP_BAKES=1`: lists the first 8 frames with a bake draw.
- `VICTORY_BUFDUMP=<hashes>`: buffers those programs bind, read back.
- `VICTORY_DISPATCH_BARRIER=1`, `VICTORY_SKIP_PIPELINES=<hashes>`.
- Logs: "the title's GPU time as its timestamp pairs say", "a texture the
  host writes and one filled from title memory overlap", "a block texture of
  the bake".
- Scripts `linux/check/faces.sh <label>` (screens at world+30/+300 into a
  contact sheet) and `linux/check/targets-at-world.sh <label>` (G-buffer
  dump at world+30); sheets go to `$CHECK_OUT` (default /tmp). Both use
  `VICTORY_SHADER_KEY=source`.

Still open in the picture: odd lighting, black noise on textures/floors,
black triangles/planes blinking, checkerboard/comb artifacts.

## 8. Plan (agreed direction: playable 30 fps first, then picture)

Next steps in order. **When resuming: the heads are fixed (7c); next the other picture bugs (lighting, black noise, blinking black geometry, checkerboard artifacts); frame rate after.**

1. ~~**Measure the GPU's ~35 ms.**~~ Done, see the step 1 result in section 6: 25-33 ms, title 21-29. Use the GPU timing mode (`VICTORY_GPU_TIMING`; note it forces late wait off, see `late_stage`) or a capture to split title rendering vs our own passes (uploads of card copies ~45 MB/frame, compare passes, texture uploads, ambient/compose). The 8050S has ~2.5× the Series S's compute at similar bandwidth, so the title's own rendering should fit well under 33 ms; if not, look at translated shader cost. This decides whether resolution scale / FSR is worth anything.
2. ~~**Overlap CPU and GPU.**~~ Measured, see step 2 result: the waits are removable but the CPU is saturated; recording is the critical path. Today preparing (~16 ms idle card), submitting and waiting (~17 ms) are serialized. Goal: frame ≈ max(GPU, CPU) ≈ 35-40 ms. Look at the late-wait/relay machinery (`host.rs` `late_stage`, flights, settles, "waits for every earlier shader write", "submissions sent ahead") for what forces the 17 ms of waits.
3. **Cut CPU copying** (in progress, see 7b): refreshes ~14 ms, relay ~20 ms, the 3.6 GB/frame "watches checked" (mostly unchanged). Structural fix: make in-place work under Wine without the GPU slowdown: confirm the mprotect/userptr-notifier hypothesis (ask the user for `sudo sysctl kernel.perf_event_paranoid=-1`, then `perf record -a -e 'amdgpu:*'` / count `mprotect` + `amdgpu_mn_*`), then keep in-place memory out of write watching/guards entirely (it needs neither), or patch Wine's write-watch to not re-protect such ranges.
4. ~~**The post-load stall**~~ Done: renderer port 1's userptr (see step 4 result). find what the card and relay wait 5.7 s for (log around it, `VKD3D_DEBUG=warn`, RADV_DEBUG hang detection off by default; check pipelines made at that moment, huge copies: one run showed 1.8 GB of copies in the first world frame).
5. **Then** resolution/upscaling if the GPU is still the limit: the Series S profile already upscales with the title's own console FidelityFX (`amd_fidelityfx_loader_xbox`, `crates/victory-loader/src/resolution.rs`, `VICTORY_FFX_SCALE`); lowering its internal scale is the cheap knob. The fork's PC FSR 4.1.2 bridge targets Series X 4K output (more GPU work) and FSR 4 needs RDNA 4 (8050S is RDNA 3.5: likely FSR 3.1 fallback). FSR 3 frame generation only as a last touch (latency).
6. **Picture:** ray tracing off drops ~2,550 dispatches/frame (lighting), textures waited up to 33 s for memory in early runs (should be better now), `a pipeline creation method that is not implemented` warnings (~10 kinds), `placed unordered texture view not mirrored` (writes lost), `indirect kind 2: prepare failed` (10/frame), 2 compute pipelines refused, 6 pipelines crash the driver compiler (`warm-bad.txt`). Try `victory-sandbox run --rt` once frame time allows.

Other notes:
- RAM is tight: 31 GB, the game + copies used ~20 GB and swapped 6 GB in the first runs. Fewer copies (in place) also fixes this.
- `VICTORY_PORT_CBV` etc. read env in other crates (victory-shader); that is why defaults are set as env vars in `main`.
- Upstream README sections below the fork's part describe Windows results; keep them, mark ours clearly.
- When a measured change helps: make it a Linux default (with a comment saying the measurement), add a row to the README table, commit, push.
