//! Presented frames written to PNG files, to see what reaches the screen:
//! with `VICTORY_CAPTURE=<folder>`, every frame whose number is a power of
//! two (the frames the log reports) is saved as `frame-<n>.png`, at half
//! size. Only in builds with diagnostics.

use std::path::PathBuf;

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;

/// The folder frames go to, if capturing.
pub(crate) fn folder() -> Option<&'static PathBuf> {
    static FOLDER: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    FOLDER
        .get_or_init(|| std::env::var_os("VICTORY_CAPTURE").map(PathBuf::from))
        .as_ref()
}

/// Frames listed in `VICTORY_CAPTURE_FRAMES` (comma-separated; `a-b` is
/// every frame from a to b): saved too, and their draws traced at debug
/// level.
pub(crate) fn listed(n: u64) -> bool {
    static LIST: std::sync::OnceLock<Vec<(u64, u64)>> = std::sync::OnceLock::new();
    let named = LIST
        .get_or_init(|| {
            let list = std::env::var("VICTORY_CAPTURE_FRAMES").unwrap_or_default();
            list.split(',')
                .filter_map(|f| match f.trim().split_once('-') {
                    Some((a, b)) => Some((a.trim().parse().ok()?, b.trim().parse().ok()?)),
                    None => f.trim().parse().ok().map(|n| (n, n)),
                })
                .collect()
        })
        .iter()
        .any(|&(a, b)| (a..=b).contains(&n));
    // `VICTORY_CAPTURE_WORLD`: also the 2nd and the 6th frame after the first
    // one that ran 500 draws or more (a title's first 3D frames: their
    // numbers depend on how long the menus were shown), and the 30th and
    // the 80th (the title opens with a cutscene made in the
    // engine: later shots of it, in case the first is dark by design).
    //
    // `VICTORY_CAPTURE_WORLD_ALSO` (comma-separated): more frames counted
    // from that first one (the title's blue patches show from
    // about the 118th frame on, when the window's model has arrived and
    // the reflections hold values: none of the four above has them).
    static ALSO: std::sync::OnceLock<Vec<u64>> = std::sync::OnceLock::new();
    let also = ALSO.get_or_init(|| {
        let list = std::env::var("VICTORY_CAPTURE_WORLD_ALSO").unwrap_or_default();
        list.split(',')
            .filter_map(|f| f.trim().parse().ok())
            .collect()
    });
    let first = WORLD.load(std::sync::atomic::Ordering::Relaxed);
    let after = n.wrapping_sub(first);
    let key = KEY_AT.load(std::sync::atomic::Ordering::Relaxed);
    named
        || first != u64::MAX && ([2, 6, 30, 80].contains(&after) || also.contains(&after))
        || bake_frame(n)
        || (key..key.saturating_add(key_frames())).contains(&n)
}

/// First frame of the capture the key asked for ([`key_poll`]): none yet.
static KEY_AT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(u64::MAX);

/// Frames one press captures: `VICTORY_CAPTURE_KEY_FRAMES`, else 8 with
/// [`burst`] and 2 without.
fn key_frames() -> u64 {
    static N: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *N.get_or_init(|| {
        std::env::var("VICTORY_CAPTURE_KEY_FRAMES")
            .ok()
            .and_then(|v| v.trim().parse().ok())
            .filter(|&n| n > 0)
            .unwrap_or(if burst() { 3 } else { 2 })
    })
}

/// `VICTORY_CAPTURE_BURST=1`: the captured frames (the capture key's, and
/// `VICTORY_CAPTURE_FRAMES`) are traced pass by pass: whole snapshots after
/// every draw and dispatch ([`after_mode`]) of the 1280x720 lit scene
/// (RGBA16F, format 10) and the albedo G-buffer (format 27), unless
/// `VICTORY_TRACE_TARGET` / `VICTORY_TRACE_FORMAT` name others; the key
/// captures 3 frames in a row. Snapshots after a draw are of its targets
/// (the albedo once per stretch of a list drawing into it,
/// [`once_formats`]), after a dispatch of the list's unordered views,
/// within a budget ([`budget`]). Each frame's snapshots are written at its
/// present after the card ran them, a snapshot equal to the one before it
/// of the same texture only as a line in `trace-<frame>-same.txt`. For a
/// glitch that lasts a frame or two (the black flicker): the pass that
/// makes it, in the frame that has it.
#[cfg(feature = "diagnostics")]
pub(crate) fn burst() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_CAPTURE_BURST").is_some_and(|v| v == "1"))
}

#[cfg(not(feature = "diagnostics"))]
fn burst() -> bool {
    false
}

/// A frame whose passes are traced is being recorded: targets are bound at
/// every draw (a snapshot leaves a target a copy's source, so the bind
/// cache must not skip moving it back).
#[cfg(feature = "diagnostics")]
pub(crate) fn tracing_now() -> bool {
    trace_size().is_some() && trace_box().is_none() && listed(crate::queue::presented() + 1)
}

/// `VICTORY_CAPTURE_KEY=<virtual key code>` (decimal or 0x hex; 0x77 = F8)
/// with a capture folder: a press, with the game's window in front, lists
/// the next frames that start recording ([`KEY_FRAMES`] of them), so a
/// player who sees a glitch keeps that frame (screenshot, every op), and the
/// log says so. Called once a present, `presented` = frames presented.
pub(crate) fn key_poll(presented: u64) {
    use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
    static KEY: std::sync::OnceLock<Option<i32>> = std::sync::OnceLock::new();
    let Some(key) = *KEY.get_or_init(|| {
        let v = std::env::var("VICTORY_CAPTURE_KEY").ok()?;
        let v = v.trim();
        let code = match v.strip_prefix("0x") {
            Some(h) => i32::from_str_radix(h, 16).ok()?,
            None => v.parse().ok()?,
        };
        folder().is_some().then_some(code)
    }) else {
        return;
    };
    static DOWN: AtomicBool = AtomicBool::new(false);
    // SAFETY: plain queries.
    let down = unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(key) } < 0;
    if DOWN.swap(down, Relaxed) || !down {
        return;
    }
    let mut process = 0;
    // SAFETY: plain queries; room for the answer.
    unsafe {
        windows_sys::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(
            windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow(),
            &mut process,
        )
    };
    if process != std::process::id() {
        return;
    }
    // Frames already recording are part-listed: from the second after on.
    let at = presented + 3;
    let was = KEY_AT.load(Relaxed);
    if was != u64::MAX && at < was.saturating_add(key_frames()) + 30 {
        return; // one capture at a time, and not more often than every 30 frames
    }
    KEY_AT.store(at, Relaxed);
    tracing::warn!(from = at, frames = key_frames(), "the capture key was pressed: these frames are captured");
}

/// `VICTORY_DUMP_BAKES=1`: the first 8 frames with a draw of the title's
/// bake are listed too (from that draw on), whichever they are.
static BAKE_FRAMES: std::sync::Mutex<Vec<u64>> = std::sync::Mutex::new(Vec::new());

fn bake_frame(n: u64) -> bool {
    BAKE_FRAMES.lock().unwrap_or_else(|e| e.into_inner()).contains(&n)
}

/// A draw of the title's bake is being recorded.
pub(crate) fn bake_drawn() {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if !*ON.get_or_init(|| std::env::var_os("VICTORY_DUMP_BAKES").is_some_and(|v| v == "1")) {
        return;
    }
    let frame = crate::queue::presented() + 1;
    let mut frames = BAKE_FRAMES.lock().unwrap_or_else(|e| e.into_inner());
    if frames.len() < 8 && !frames.contains(&frame) {
        frames.push(frame);
    }
}

/// With a capture folder, for the frames [`listed`]: `what` is added to
/// the frame's `frame-<n>-ops.txt`, one line per draw, dispatch, copy or
/// drop in the order recorded (the title records on several threads, so
/// lines of different lists interleave; each names its list). The file
/// says which pass writes which target, to find the pass whose output
/// stays empty.
#[cfg(feature = "diagnostics")]
pub(crate) fn op(list: usize, what: impl FnOnce() -> String) {
    use std::io::Write;
    let frame = crate::queue::presented() + 1;
    if !listed(frame) {
        // Before the world: the last lines are kept, and written out when
        // it starts (`before-world-ops.txt`): what the title drew just
        // before (the title shows a title card there, whose text
        // did not show).
        if world_on() && WORLD.load(std::sync::atomic::Ordering::Relaxed) == u64::MAX {
            // At most 300 lines of a frame: the world's first frame alone
            // (thousands of operations, recorded before it is known to be
            // the world's) pushed everything before it out.
            static IN_FRAME: std::sync::Mutex<(u64, u32)> = std::sync::Mutex::new((0, 0));
            {
                let mut in_frame = IN_FRAME.lock().unwrap_or_else(|e| e.into_inner());
                if in_frame.0 != frame {
                    *in_frame = (frame, 0);
                }
                in_frame.1 += 1;
                if in_frame.1 > 300 {
                    return;
                }
            }
            let what = what();
            let mut ring = RING.lock().unwrap_or_else(|e| e.into_inner());
            if ring.len() >= RING_LINES {
                ring.pop_front();
            }
            ring.push_back(format!("frame {frame} list {list:#x} {what}"));
        }
        return;
    }
    let Some(folder) = folder() else {
        return;
    };
    static FILE: std::sync::Mutex<Option<(u64, u64, std::fs::File)>> = std::sync::Mutex::new(None);
    let what = what();
    let mut file = FILE.lock().unwrap_or_else(|e| e.into_inner());
    if file.as_ref().is_none_or(|f| f.0 != frame) {
        let Ok(made) = std::fs::File::create(folder.join(format!("frame-{frame}-ops.txt"))) else {
            return;
        };
        *file = Some((frame, 0, made));
    }
    if let Some((_, n, f)) = file.as_mut() {
        *n += 1;
        let _ = writeln!(f, "{n} list {list:#x} {what}");
    }
}

/// The last lines of [`op`] before the world.
#[cfg(feature = "diagnostics")]
static RING: std::sync::Mutex<std::collections::VecDeque<String>> =
    std::sync::Mutex::new(std::collections::VecDeque::new());
#[cfg(feature = "diagnostics")]
const RING_LINES: usize = 6000;

/// Whether `VICTORY_CAPTURE_WORLD` is set.
fn world_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_CAPTURE_WORLD").is_some())
}

/// The first frame that ran 500 draws or more (`VICTORY_CAPTURE_WORLD`).
static WORLD: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(u64::MAX);

/// At the present of `frame`: the draws run on the host so far.
pub(crate) fn frame_drew(frame: u64, drawn: u64) {
    use std::sync::atomic::Ordering::Relaxed;
    static LAST: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let before = LAST.swap(drawn, Relaxed);
    if world_on()
        && drawn.saturating_sub(before) >= 500
        && WORLD.compare_exchange(u64::MAX, frame, Relaxed, Relaxed).is_ok()
    {
        tracing::info!(frame, "the first frame of 500 draws or more: frames {} and {} are captured", frame + 2, frame + 6);
        #[cfg(feature = "diagnostics")]
        if let Some(folder) = folder() {
            let lines: Vec<String> = std::mem::take(&mut *RING.lock().unwrap_or_else(|e| e.into_inner())).into();
            let _ = std::fs::write(folder.join("before-world-ops.txt"), lines.join("
"));
        }
    }
}

/// Whether frame `n` is saved.
pub(crate) fn wanted(n: u64) -> bool {
    // Before the world, with `VICTORY_CAPTURE_WORLD`: every 16th frame too
    // (small pictures of menus, loading screens and title cards).
    let before_world = world_on() && n.is_multiple_of(16) && WORLD.load(std::sync::atomic::Ordering::Relaxed) == u64::MAX;
    // In the world: every 8th frame's picture, a timeline of the opening
    // cutscene (its shots do not fall on the same frame numbers from run to
    // run, so single frames cannot be compared between runs).
    let first = WORLD.load(std::sync::atomic::Ordering::Relaxed);
    let in_world = world_on() && first != u64::MAX && n > first && (n - first).is_multiple_of(8);
    folder().is_some() && (n.is_power_of_two() || listed(n) || before_world || in_world || timed(n))
}

/// `VICTORY_CAPTURE_EVERY_MS=<ms>`: a frame every so many milliseconds too
/// (for a played session: what the screen showed, through all of it).
fn timed(n: u64) -> bool {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
    static MS: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    static FRAME: AtomicU64 = AtomicU64::new(u64::MAX);
    static AT: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);
    let ms = *MS.get_or_init(|| std::env::var("VICTORY_CAPTURE_EVERY_MS").ok().and_then(|v| v.trim().parse().ok()).unwrap_or(0));
    if ms == 0 {
        return false;
    }
    if FRAME.load(Relaxed) == n {
        return true;
    }
    let mut at = AT.lock().unwrap_or_else(|e| e.into_inner());
    if at.is_some_and(|t| t.elapsed().as_millis() < u128::from(ms)) {
        return false;
    }
    *at = Some(std::time::Instant::now());
    FRAME.store(n, Relaxed);
    true
}

/// Saves 8-bit RGBA or BGRA rows (`pitch` bytes apart) as frame `n`.
pub(crate) fn save(n: u64, width: u32, height: u32, pitch: usize, bgra: bool, rows: &[u8]) {
    save_as(&format!("frame-{n}"), width, height, pitch, bgra, rows);
}

/// Saves 8-bit RGBA or BGRA rows as `<name>.png`, at half size.
fn save_as(name: &str, width: u32, height: u32, pitch: usize, bgra: bool, rows: &[u8]) {
    let Some(folder) = folder() else { return };
    let (w, h) = ((width / 2).max(1), (height / 2).max(1));
    // Filter byte 0 per row, then RGB of every other pixel of every other row.
    let mut raw = Vec::with_capacity((w as usize * 3 + 1) * h as usize);
    for y in 0..h as usize {
        raw.push(0);
        let row = &rows[(2 * y).min(height as usize - 1) * pitch..];
        for x in 0..w as usize {
            let p = &row[(2 * x).min(width as usize - 1) * 4..][..3];
            if bgra {
                raw.extend([p[2], p[1], p[0]]);
            } else {
                raw.extend_from_slice(p);
            }
        }
    }
    let png = encode(w, h, &raw);
    let path = folder.join(format!("{name}.png"));
    match std::fs::write(&path, png) {
        Ok(()) => tracing::info!(path = %path.display(), "frame saved"),
        Err(e) => tracing::warn!(error = %e, path = %path.display(), "frame not saved"),
    }
}

/// A PNG of `width * height` pixels of 8-bit RGB.
pub(crate) fn png(width: u32, height: u32, rgb: &[u8]) -> Vec<u8> {
    let row = width as usize * 3;
    let mut raw = Vec::with_capacity((row + 1) * height as usize);
    for line in rgb.chunks_exact(row.max(1)) {
        raw.push(0);
        raw.extend_from_slice(line);
    }
    encode(width, height, &raw)
}

/// A PNG of rows of RGB, each behind its filter byte.
fn encode(w: u32, h: u32, raw: &[u8]) -> Vec<u8> {
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut header = Vec::new();
    header.extend(w.to_be_bytes());
    header.extend(h.to_be_bytes());
    header.extend([8, 2, 0, 0, 0]); // 8-bit RGB
    chunk(&mut png, b"IHDR", &header);
    let mut compressed = vec![0u8; zlib_rs::compress_bound(raw.len())];
    let (idat, rc) = zlib_rs::compress_slice(&mut compressed, raw, zlib_rs::DeflateConfig::new(3));
    debug_assert_eq!(rc, zlib_rs::ReturnCode::Ok);
    chunk(&mut png, b"IDAT", idat);
    chunk(&mut png, b"IEND", &[]);
    png
}

fn chunk(png: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    png.extend((data.len() as u32).to_be_bytes());
    let start = png.len();
    png.extend(kind);
    png.extend(data);
    let crc = crc32(&png[start..]);
    png.extend(crc.to_be_bytes());
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb8_8320 & (crc & 1).wrapping_neg());
        }
    }
    !crc
}

/// Records a copy of `texture` (in the copy-source state) into a
/// readback buffer.
pub(crate) fn read_back(
    device: &ID3D12Device,
    list: &ID3D12GraphicsCommandList,
    texture: &ID3D12Resource,
) -> Option<(ID3D12Resource, D3D12_PLACED_SUBRESOURCE_FOOTPRINT)> {
    read_back_of(device, list, texture, 0)
}

/// As [`read_back`], of subresource `sub` (the stencil plane of a
/// one-level, one-slice depth-stencil texture is subresource 1).
fn read_back_of(
    device: &ID3D12Device,
    list: &ID3D12GraphicsCommandList,
    texture: &ID3D12Resource,
    sub: u32,
) -> Option<(ID3D12Resource, D3D12_PLACED_SUBRESOURCE_FOOTPRINT)> {
    let mut footprint = D3D12_PLACED_SUBRESOURCE_FOOTPRINT::default();
    let mut total = 0;
    // SAFETY: a live texture; outputs for one subresource.
    unsafe {
        let desc = texture.GetDesc();
        device.GetCopyableFootprints(
            &desc,
            sub,
            1,
            0,
            Some(&mut footprint),
            None,
            None,
            Some(&mut total),
        );
    }
    let heap = D3D12_HEAP_PROPERTIES {
        Type: D3D12_HEAP_TYPE_READBACK,
        ..Default::default()
    };
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
        Width: total,
        Height: 1,
        DepthOrArraySize: 1,
        MipLevels: 1,
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
        ..Default::default()
    };
    let mut buffer: Option<ID3D12Resource> = None;
    // SAFETY: plain creation; an open list; locations naming live resources.
    unsafe {
        device
            .CreateCommittedResource(
                &heap,
                D3D12_HEAP_FLAG_NONE,
                &desc,
                D3D12_RESOURCE_STATE_COPY_DEST,
                None,
                &mut buffer,
            )
            .ok()?;
        let buffer = buffer?;
        let to = D3D12_TEXTURE_COPY_LOCATION {
            pResource: std::mem::transmute_copy(&buffer),
            Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                PlacedFootprint: footprint,
            },
        };
        let from = D3D12_TEXTURE_COPY_LOCATION {
            pResource: std::mem::transmute_copy(texture),
            Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                SubresourceIndex: sub,
            },
        };
        list.CopyTextureRegion(&to, 0, 0, 0, &from, None);
        Some((buffer, footprint))
    }
}

/// Saves a frame read back by [`read_back`] (8-bit color only).
pub(crate) fn save_read_back(
    frame: u64,
    buffer: &ID3D12Resource,
    footprint: &D3D12_PLACED_SUBRESOURCE_FOOTPRINT,
) {
    let f = footprint.Footprint;
    let bgra = match f.Format {
        DXGI_FORMAT_R8G8B8A8_UNORM | DXGI_FORMAT_R8G8B8A8_UNORM_SRGB => false,
        DXGI_FORMAT_B8G8R8A8_UNORM | DXGI_FORMAT_B8G8R8A8_UNORM_SRGB => true,
        other => {
            tracing::warn!(format = other.0, "frame not saved: not 8-bit color");
            return;
        }
    };
    let mut data = std::ptr::null_mut();
    // SAFETY: the copy finished (every submission is waited for); the
    // mapping spans the footprint's rows.
    unsafe {
        if buffer.Map(0, None, Some(&mut data)).is_err() {
            return;
        }
        let len = f.RowPitch as usize * f.Height as usize;
        let rows = &mapped_rows(data.cast(), 0, &buffer, len)[..];
        save(frame, f.Width, f.Height, f.RowPitch as usize, bgra, rows);
        buffer.Unmap(0, None);
    }
}

/// With `VICTORY_DUMP_TARGETS` set: title textures the frames listed in
/// `VICTORY_CAPTURE_FRAMES` render to or write, in first-use order, saved
/// at that frame's present as `frame-<n>-<i>-<resource>-<w>x<h>-f<format>.png`
/// (what each holds at the end of the frame; formats normalized to show
/// structure: floats scaled by their largest value, depth by its range).
/// The host copies are held: the title may release a target before the
/// frame is presented.
static TARGETS: std::sync::Mutex<Vec<(usize, std::sync::Arc<crate::resource::HostTexture>)>> =
    std::sync::Mutex::new(Vec::new());

fn dump_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| folder().is_some() && crate::switch::on("VICTORY_DUMP_TARGETS"))
}

/// Notes a title texture the frame being built renders to or writes.
pub(crate) fn note_target(resource: crate::object::This) {
    if resource.is_null() || !dump_on() || !listed(crate::queue::presented() + 1) {
        return;
    }
    let mut targets = TARGETS.lock().unwrap_or_else(|e| e.into_inner());
    if !targets.iter().any(|&(r, _)| r == resource as usize)
        && let Some(copy) = crate::resource::host_copy(resource)
    {
        targets.push((resource as usize, copy));
    }
}

/// At the present of frame `frame`: saves the noted targets.
pub(crate) fn dump_targets(frame: u64) {
    use std::sync::atomic::Ordering::Relaxed;
    let targets = std::mem::take(&mut *TARGETS.lock().unwrap_or_else(|e| e.into_inner()));
    let Some(host) = crate::host::host() else { return };
    for (i, (resource, copy)) in targets.iter().enumerate() {
        let texture = &copy.texture;
        // SAFETY: a live resource.
        let d = unsafe { texture.GetDesc() };
        if d.SampleDesc.Count > 1 || d.Dimension != D3D12_RESOURCE_DIMENSION_TEXTURE2D {
            continue;
        }
        // Every submission has run; the dump's list moves it there and back.
        let state = copy.state.load(Relaxed);
        dump_one(host, texture, state, frame, i, *resource as crate::object::This, &d);
    }
}

/// `want` bytes of a mapped read-back buffer from `offset`, as rows of the
/// footprint's pitch: the copy leaves the last row unpadded, so the buffer
/// can end up to a pitch's padding before `pitch * height` (reading there
/// crashed a dump when the mapping ended at a page boundary); the rest is
/// zeros.
///
/// # Safety
/// `data` is `buffer` mapped.
unsafe fn mapped_rows(data: *const u8, offset: u64, buffer: &ID3D12Resource, want: usize) -> Vec<u8> {
    // SAFETY: a live resource; plain query.
    let size = unsafe { buffer.GetDesc() }.Width;
    let have = size.saturating_sub(offset) as usize;
    // SAFETY: the mapping spans the buffer's bytes.
    let mut v = unsafe { std::slice::from_raw_parts(data.add(offset as usize), want.min(have)) }.to_vec();
    v.resize(want, 0);
    v
}

fn dump_one(
    host: &crate::host::Host,
    texture: &ID3D12Resource,
    state: u32,
    frame: u64,
    i: usize,
    resource: crate::object::This,
    d: &D3D12_RESOURCE_DESC,
) {
    let Ok(list) = host.new_list() else { return };
    let state = D3D12_RESOURCE_STATES(crate::host::legal_state(texture, state) as i32);
    let copy = D3D12_RESOURCE_STATE_COPY_SOURCE;
    // SAFETY: an open list of ours and a live texture.
    let read = unsafe {
        if state != copy {
            list.list
                .ResourceBarrier(&[crate::host::transition(texture, state, copy)]);
        }
        let read = read_back(&host.device, &list.list, texture);
        // The stencil plane of a depth-stencil target, which the title's
        // lighting reads (material class in the low bits; 0x08 "inside a
        // room", which the lamps of a room are multiplied by): the plane
        // after the depth plane of a one-level, one-slice texture.
        let stencil = (matches!(d.Format.0, 19..=22 | 44..=47)
            && d.MipLevels == 1
            && d.DepthOrArraySize == 1)
            .then(|| read_back_of(&host.device, &list.list, texture, 1))
            .flatten();
        if state != copy {
            list.list
                .ResourceBarrier(&[crate::host::transition(texture, copy, state)]);
        }
        (read, stencil)
    };
    let (read, stencil) = read;
    list.close();
    host.execute(&[&list]);
    if let Some((buffer, footprint)) = stencil {
        stencil_values(&buffer, &footprint, frame, resource);
    }
    let Some((buffer, footprint)) = read else { return };
    let f = footprint.Footprint;
    let mut data = std::ptr::null_mut();
    // SAFETY: the copy finished; the mapping spans the footprint's rows.
    unsafe {
        if buffer.Map(0, None, Some(&mut data)).is_err() {
            return;
        }
        let pitch = f.RowPitch as usize;
        let rows = &mapped_rows(data.cast(), 0, &buffer, pitch * f.Height as usize)[..];
        // A 24-bit depth plane comes back as 32-bit words: which depth values
        // (low 24 bits) and which top bytes it holds, the most common first.
        if matches!(d.Format.0, 44..=47) {
            let mut depths = std::collections::HashMap::<u32, u32>::new();
            let mut tops = std::collections::HashMap::<u32, u32>::new();
            for y in 0..f.Height as usize {
                for x in 0..f.Width as usize {
                    let at = y * pitch + x * 4;
                    let w = u32::from_le_bytes(rows[at..at + 4].try_into().unwrap_or([0; 4]));
                    *depths.entry(w & 0xff_ffff).or_default() += 1;
                    *tops.entry(w >> 24).or_default() += 1;
                }
            }
            let most = |m: std::collections::HashMap<u32, u32>| {
                let mut v: Vec<(u32, u32)> = m.into_iter().collect();
                v.sort_by_key(|e| std::cmp::Reverse(e.1));
                (v.len(), v.into_iter().take(12).collect::<Vec<_>>())
            };
            tracing::info!(?resource, depths = ?most(depths), top_bytes = ?most(tops), "24-bit depth plane values (value, texels)");
        }
        bad_values(frame, i, resource, f.Format.0 as u32, f.Width as usize, f.Height as usize, pitch, rows);
        // `VICTORY_DUMP_RAW=1`: the bytes as they are, for looking at values:
        // a 16-byte header (width, height, row pitch, format as u32) and the rows.
        if crate::switch::on("VICTORY_DUMP_RAW")
            && let Some(folder) = folder()
        {
            let mut out = Vec::with_capacity(16 + rows.len());
            for v in [f.Width, f.Height, f.RowPitch, f.Format.0 as u32] {
                out.extend_from_slice(&v.to_le_bytes());
            }
            out.extend_from_slice(rows);
            let name = format!("frame-{frame}-{i:02}-{resource:?}-{}x{}-f{}.raw", d.Width, d.Height, d.Format.0);
            let _ = std::fs::write(folder.join(name), out);
        }
        if let Some(rgba) = to_rgba(f.Format.0 as u32, f.Width as usize, f.Height as usize, pitch, rows) {
            let name = format!(
                "frame-{frame}-{i:02}-{resource:?}-{}x{}-f{}",
                d.Width, d.Height, d.Format.0
            );
            save_as(&name, f.Width, f.Height, f.Width as usize * 4, false, &rgba);
        } else {
            // What it holds, at least: the share of bytes that are not zero
            // (the bake's block textures and the BC3 textures it copies
            // into: CLAUDE.md, heads).
            let mut nonzero = 0usize;
            let mut total = 0usize;
            for y in 0..f.Height as usize {
                let row = &rows[y * pitch..y * pitch + (pitch.min(rows.len() - y * pitch))];
                total += row.len();
                nonzero += row.iter().filter(|&&b| b != 0).count();
            }
            tracing::info!(
                frame,
                format = f.Format.0,
                ?resource,
                width = d.Width,
                height = d.Height,
                nonzero,
                total,
                "target not dumped as a picture (format); its first level's bytes"
            );
        }
        buffer.Unmap(0, None);
    }
}

/// Logs which values a stencil plane read back by [`read_back_of`] holds
/// (the most common first), how many texels have each of its bits, and the
/// box of the texels with bit 3 (0x08).
fn stencil_values(
    buffer: &ID3D12Resource,
    footprint: &D3D12_PLACED_SUBRESOURCE_FOOTPRINT,
    frame: u64,
    resource: crate::object::This,
) {
    let f = footprint.Footprint;
    let (w, h, pitch) = (f.Width as usize, f.Height as usize, f.RowPitch as usize);
    let mut data = std::ptr::null_mut();
    // SAFETY: the copy finished; the mapping spans the footprint's rows of
    // one byte a texel, the last row without its padding.
    unsafe {
        if h == 0 || w == 0 || buffer.Map(0, None, Some(&mut data)).is_err() {
            return;
        }
        let rows = std::slice::from_raw_parts(data.cast::<u8>(), pitch * (h - 1) + w);
        let mut values = [0u32; 256];
        let mut bits = [0u32; 8];
        // Left, top, right, bottom of the texels with bit 3.
        let mut inside = [u32::MAX, u32::MAX, 0, 0];
        for y in 0..h {
            for (x, &v) in rows[y * pitch..y * pitch + w].iter().enumerate() {
                values[usize::from(v)] += 1;
                for (bit, count) in bits.iter_mut().enumerate() {
                    *count += u32::from(v >> bit & 1);
                }
                if v & 8 != 0 {
                    inside = [
                        inside[0].min(x as u32),
                        inside[1].min(y as u32),
                        inside[2].max(x as u32),
                        inside[3].max(y as u32),
                    ];
                }
            }
        }
        let mut most: Vec<(usize, u32)> = values
            .iter()
            .copied()
            .enumerate()
            .filter(|v| v.1 != 0)
            .collect();
        most.sort_by_key(|v| std::cmp::Reverse(v.1));
        most.truncate(16);
        tracing::info!(
            frame,
            ?resource,
            width = w,
            height = h,
            values = ?most,
            texels_with_bit = ?bits,
            bit3_box = ?inside,
            "stencil plane values (value, texels)"
        );
        buffer.Unmap(0, None);
    }
}

/// For a float target dumped by [`dump_one`]: how many of its values are
/// NaN, infinite, or huge (over 60,000: a firefly a bloom spreads over the
/// screen), and the largest finite one. Logged for every float target.
#[allow(clippy::too_many_arguments)]
fn bad_values(frame: u64, i: usize, resource: crate::object::This, format: u32, w: usize, h: usize, pitch: usize, rows: &[u8]) {
    // (bytes a texel, channels, half floats)
    let (bytes, channels, halves) = match format {
        2 => (16, 4, false),
        10 => (8, 4, true),
        16 => (8, 2, false),
        34 => (4, 2, true),
        41 => (4, 1, false),
        54 => (2, 1, true),
        26 => (4, 3, false),
        _ => return,
    };
    let (mut nan, mut inf, mut huge, mut most, mut texels_bad) = (0u64, 0u64, 0u64, 0f32, 0u64);
    let mut first: Option<(usize, usize)> = None;
    for y in 0..h {
        let row = &rows[y * pitch..];
        for x in 0..w {
            let mut bad = false;
            for c in 0..channels {
                let v = if format == 26 {
                    let at = x * 4;
                    let word = u32::from_le_bytes([row[at], row[at + 1], row[at + 2], row[at + 3]]);
                    match c {
                        0 => small_float(word & 0x7ff, 6),
                        1 => small_float((word >> 11) & 0x7ff, 6),
                        _ => small_float(word >> 22, 5),
                    }
                } else if halves {
                    let at = x * bytes + c * 2;
                    half(u16::from_le_bytes([row[at], row[at + 1]]))
                } else {
                    let at = x * bytes + c * 4;
                    f32::from_le_bytes([row[at], row[at + 1], row[at + 2], row[at + 3]])
                };
                if v.is_nan() {
                    nan += 1;
                    bad = true;
                } else if v.is_infinite() {
                    inf += 1;
                    bad = true;
                } else {
                    if v.abs() > 60_000.0 {
                        huge += 1;
                        bad = true;
                    }
                    most = most.max(v.abs());
                }
            }
            if bad {
                texels_bad += 1;
                first.get_or_insert((x, y));
            }
        }
    }
    tracing::info!(
        frame, i, ?resource, format, w, h, nan, inf, huge, texels_bad, largest_finite = most, ?first,
        "a float target's bad values (VICTORY_DUMP_TARGETS)"
    );
}

fn half(h: u16) -> f32 {
    let (sign, exp, man) = ((h >> 15) as u32, ((h >> 10) & 0x1f) as i32, (h & 0x3ff) as f32);
    let v = match exp {
        0 => man * 2f32.powi(-24),
        31 if man == 0.0 => f32::INFINITY,
        31 => f32::NAN,
        e => (1.0 + man / 1024.0) * 2f32.powi(e - 15),
    };
    if sign == 1 { -v } else { v }
}

/// A float packed in `bits` with a 5-bit exponent and `man` mantissa bits
/// (the 11- and 10-bit floats of R11G11B10).
fn small_float(bits: u32, man: u32) -> f32 {
    let (exp, m) = ((bits >> man) & 0x1f, (bits & ((1 << man) - 1)) as f32);
    match exp {
        0 => m / (1 << man) as f32 * 2f32.powi(-14),
        31 if m == 0.0 => f32::INFINITY,
        31 => f32::NAN,
        e => (1.0 + m / (1 << man) as f32) * 2f32.powi(e as i32 - 15),
    }
}

/// Converts host-format rows to opaque 8-bit RGBA for the RGB dump. Byte
/// colors and packed 16-bit BGR use their full channel range. Other formats
/// scale to the highest finite value, with single channels shown in grey
/// from their lowest to highest value. Returns `None` for unhandled formats.
fn to_rgba(format: u32, w: usize, h: usize, pitch: usize, rows: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(w * h * 4);
    let px = |x: usize, y: usize, n: usize| &rows[y * pitch + x * n..][..n];
    let u16_at = |b: &[u8], i: usize| u16::from_le_bytes([b[2 * i], b[2 * i + 1]]);
    let u32_at = |b: &[u8], i: usize| u32::from_le_bytes(b[4 * i..4 * i + 4].try_into().unwrap_or([0; 4]));
    // Channel values as floats, then scaled.
    type Decode = Box<dyn Fn(&[u8]) -> [f32; 3]>;
    let (n, decode): (usize, Decode) = match format {
        27..=32 => {
            for y in 0..h {
                for x in 0..w {
                    let p = px(x, y, 4);
                    out.extend([p[0], p[1], p[2], 255]);
                }
            }
            return Some(out);
        }
        // B8G8R8A8 and B8G8R8X8 (89 is R10G10B10_XR_BIAS_A2, below).
        87 | 88 | 90..=93 => {
            for y in 0..h {
                for x in 0..w {
                    let p = px(x, y, 4);
                    out.extend([p[2], p[1], p[0], 255]);
                }
            }
            return Some(out);
        }
        // B5G6R5, B5G5R5A1 and B4G4R4A4 store blue in the low bits.
        85 | 86 | 115 => {
            let (rb_bits, green_bits) = match format {
                85 => (5, 6),
                86 => (5, 5),
                _ => (4, 4),
            };
            let unorm8 = |value: u16, bits: u32| {
                let max = (1u16 << bits) - 1;
                (((value & max) * 255 + max / 2) / max) as u8
            };
            for y in 0..h {
                for x in 0..w {
                    let word = u16_at(px(x, y, 2), 0);
                    out.extend([
                        unorm8(word >> (rb_bits + green_bits), rb_bits),
                        unorm8(word >> rb_bits, green_bits),
                        unorm8(word, rb_bits),
                        255,
                    ]);
                }
            }
            return Some(out);
        }
        23..=25 | 89 => (4, Box::new(move |b| {
            let v = u32_at(b, 0);
            [(v & 0x3ff) as f32, (v >> 10 & 0x3ff) as f32, (v >> 20 & 0x3ff) as f32]
        })),
        26 => (4, Box::new(move |b| {
            let v = u32_at(b, 0);
            [small_float(v & 0x7ff, 6), small_float(v >> 11 & 0x7ff, 6), small_float(v >> 22, 5)]
        })),
        9..=10 => (8, Box::new(move |b| [half(u16_at(b, 0)), half(u16_at(b, 1)), half(u16_at(b, 2))])),
        11..=14 => (8, Box::new(move |b| [0, 1, 2].map(|i| f32::from(u16_at(b, i))))),
        33..=34 => (4, Box::new(move |b| [half(u16_at(b, 0)), half(u16_at(b, 1)), 0.0])),
        1..=2 => (16, Box::new(move |b| {
            [0, 1, 2].map(|i| f32::from_bits(u32_at(b, i)))
        })),
        15..=16 => (8, Box::new(move |b| [f32::from_bits(u32_at(b, 0)), f32::from_bits(u32_at(b, 1)), 0.0])),
        35..=38 => (4, Box::new(move |b| [f32::from(u16_at(b, 0)), f32::from(u16_at(b, 1)), 0.0])),
        48..=52 => (2, Box::new(move |b| [f32::from(b[0]), f32::from(b[1]), 0.0])),
        // Single channels (and depth planes): shown as grey.
        39..=43 => (4, Box::new(move |b| [f32::from_bits(u32_at(b, 0)); 3])),
        19..=22 => (8, Box::new(move |b| [f32::from_bits(u32_at(b, 0)); 3])),
        44..=47 => (4, Box::new(move |b| [(u32_at(b, 0) & 0xff_ffff) as f32; 3])),
        53..=54 => (2, Box::new(move |b| [half(u16_at(b, 0)); 3])),
        55..=59 => (2, Box::new(move |b| [f32::from(u16_at(b, 0)); 3])),
        60..=65 => (1, Box::new(move |b| [f32::from(b[0]); 3])),
        _ => return None,
    };
    let values: Vec<[f32; 3]> = (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .map(|(x, y)| decode(px(x, y, n)))
        .collect();
    let grey = matches!(format, 19..=22 | 39..=47 | 53..=65);
    let finite = values.iter().flatten().copied().filter(|v| v.is_finite());
    let (low, high) = if grey {
        finite.fold((f32::MAX, f32::MIN), |(l, h), v| (l.min(v), h.max(v)))
    } else {
        (0.0, finite.fold(0.0f32, f32::max))
    };
    let range = (high - low).max(1e-20);
    // How much of the target holds anything: a lit scene and one bright
    // lamp on black have the same highest value.
    let above = values.iter().filter(|v| v.iter().any(|c| c.is_finite() && *c > low)).count();
    let nonzero_percent = above as f32 * 100.0 / values.len().max(1) as f32;
    tracing::info!(format, low, high, nonzero_percent, "target values");
    // Small float colour targets (the 1x1 luminance and exposure targets):
    // every texel's four channels as numbers. The picture has no alpha and
    // eight bits a channel.
    if matches!(format, 1..=2 | 9..=10) && w * h <= 16 {
        for y in 0..h {
            for x in 0..w {
                let b = px(x, y, n);
                let texel: [f32; 4] = if n == 16 {
                    [0, 1, 2, 3].map(|i| f32::from_bits(u32_at(b, i)))
                } else {
                    [0, 1, 2, 3].map(|i| half(u16_at(b, i)))
                };
                tracing::info!(format, x, y, ?texel, "target texel");
            }
        }
    }
    // R32_UINT targets hold packed light (the title reads them back as
    // R9G9B9E5): as floats their low, high and share above the lowest say
    // nothing. How many texels hold any bit, and the highest channel value
    // of the packed reading.
    if format == 42 {
        let (mut set, mut packed_high) = (0usize, 0f32);
        for y in 0..h {
            for x in 0..w {
                let v = u32_at(px(x, y, 4), 0);
                set += usize::from(v != 0);
                let scale = 2f32.powi((v >> 27) as i32 - 24);
                for k in 0..3 {
                    packed_high = packed_high.max((v >> (9 * k) & 0x1ff) as f32 * scale);
                }
            }
        }
        let nonzero_bits_percent = set as f32 * 100.0 / (w * h).max(1) as f32;
        tracing::info!(format, nonzero_bits_percent, packed_high, "target values as packed light");
        // The same words as plain numbers, by class. Tables of indices and
        // masks say nothing as floats or as packed light: in the title's
        // shadow-mask table 0 is a block in full shadow, a word up to 255
        // one value for the block, above that a block of the atlas, and all
        // ones a texel never written.
        let mut classes = [0usize; 6];
        let mut highest_below_ones = 0u32;
        for y in 0..h {
            for x in 0..w {
                let v = u32_at(px(x, y, 4), 0);
                classes[match v {
                    0 => 0,
                    1..=15 => 1,
                    16..=255 => 2,
                    256..=0x00ff_ffff => 3,
                    u32::MAX => 5,
                    _ => 4,
                }] += 1;
                if v != u32::MAX {
                    highest_below_ones = highest_below_ones.max(v);
                }
            }
        }
        tracing::info!(
            format,
            width = w,
            height = h,
            zero = classes[0],
            one_to_15 = classes[1],
            to_255 = classes[2],
            to_24_bits = classes[3],
            larger = classes[4],
            all_ones = classes[5],
            highest_below_ones,
            "target values as words"
        );
    }
    // Float colours (scene light) go through a cube root: scaled linearly,
    // a night scene under one lamp of 50 units came out all black.
    let curved = matches!(format, 1..=2 | 9..=10 | 26);
    for v in values {
        let c = v.map(|c| {
            let t = ((c - low) / range).clamp(0.0, 1.0);
            ((if curved { t.cbrt() } else { t }) * 255.0) as u8
        });
        out.extend([c[0], c[1], c[2], 255]);
    }
    Some(out)
}

/// Pixels per side of the grid [`probe`] reads.
const GRID: u32 = 4;
/// Bytes between the grid's pixels in the readback buffer (placement
/// alignment).
const SLOT: u64 = 512;

/// Records copies of a grid of pixels of `texture` (8-bit color, in the
/// copy-source state) into a readback buffer, to tell black frames.
pub(crate) fn probe(
    device: &ID3D12Device,
    list: &ID3D12GraphicsCommandList,
    texture: &ID3D12Resource,
) -> Option<ID3D12Resource> {
    // SAFETY: a live resource.
    let d = unsafe { texture.GetDesc() };
    if !matches!(d.Format.0, 27..=29 | 87 | 90 | 91) {
        return None;
    }
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
        Width: SLOT * u64::from(GRID * GRID),
        Height: 1,
        DepthOrArraySize: 1,
        MipLevels: 1,
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
        ..Default::default()
    };
    let heap = D3D12_HEAP_PROPERTIES {
        Type: D3D12_HEAP_TYPE_READBACK,
        ..Default::default()
    };
    let mut buffer: Option<ID3D12Resource> = None;
    // SAFETY: plain creation; an open list; locations naming live resources.
    unsafe {
        device
            .CreateCommittedResource(
                &heap,
                D3D12_HEAP_FLAG_NONE,
                &desc,
                D3D12_RESOURCE_STATE_COPY_DEST,
                None,
                &mut buffer,
            )
            .ok()?;
        let buffer = buffer?;
        for i in 0..GRID * GRID {
            let (x, y) = (
                (2 * (i % GRID) + 1) * d.Width as u32 / (2 * GRID),
                (2 * (i / GRID) + 1) * d.Height / (2 * GRID),
            );
            let to = D3D12_TEXTURE_COPY_LOCATION {
                pResource: std::mem::transmute_copy(&buffer),
                Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
                Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                    PlacedFootprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                        Offset: SLOT * u64::from(i),
                        Footprint: D3D12_SUBRESOURCE_FOOTPRINT {
                            Format: d.Format,
                            Width: 1,
                            Height: 1,
                            Depth: 1,
                            RowPitch: 256,
                        },
                    },
                },
            };
            let from = D3D12_TEXTURE_COPY_LOCATION {
                pResource: std::mem::transmute_copy(texture),
                Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
                Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                    SubresourceIndex: 0,
                },
            };
            let pixel = D3D12_BOX {
                left: x,
                top: y,
                front: 0,
                right: x + 1,
                bottom: y + 1,
                back: 1,
            };
            list.CopyTextureRegion(&to, 0, 0, 0, &from, Some(&pixel));
        }
        Some(buffer)
    }
}

/// Whether every pixel [`probe`] read is (near) black.
pub(crate) fn black(buffer: &ID3D12Resource) -> bool {
    let mut data = std::ptr::null_mut();
    // SAFETY: the copies finished (every submission is waited for).
    unsafe {
        if buffer.Map(0, None, Some(&mut data)).is_err() {
            return false;
        }
        let bytes =
            std::slice::from_raw_parts(data.cast::<u8>(), (SLOT * u64::from(GRID * GRID)) as usize);
        let level = bytes
            .chunks(SLOT as usize)
            .flat_map(|pixel| pixel[..3].iter().copied())
            .max()
            .unwrap_or(0);
        buffer.Unmap(0, None);
        let mut levels = LEVELS.lock().unwrap_or_else(|e| e.into_inner());
        if levels.len() == 12 {
            levels.pop_front();
        }
        levels.push_back(level);
        level < 8
    }
}

/// The brightest probed channel of the last frames, oldest first: a fade
/// darkens over several, a glitch drops at once.
static LEVELS: std::sync::Mutex<std::collections::VecDeque<u8>> =
    std::sync::Mutex::new(std::collections::VecDeque::new());

pub(crate) fn recent_levels() -> Vec<u8> {
    let levels = LEVELS.lock().unwrap_or_else(|e| e.into_inner());
    levels.iter().copied().collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn crc_matches_the_png_check_value() {
        assert_eq!(super::crc32(b"IEND"), 0xae42_6082);
    }

    #[test]
    fn packed_bgr_targets_preserve_color_and_skip_row_padding() {
        // Each 2x2 target has red, green, blue and a mixed color. The first
        // row has a padding word, and alpha bits do not affect the RGB dump.
        for (format, words, mixed) in [
            (85, [0xf800u16, 0x07e0, 0x001f, 0x8408], [132, 130, 66, 255]),
            (86, [0x7c00, 0x03e0, 0x801f, 0xc208], [132, 132, 66, 255]),
            (115, [0x0f00, 0x00f0, 0xf00f, 0xf841], [136, 68, 17, 255]),
        ] {
            let [red, green, blue, blend] = words;
            let rows = [red, green, 0xcafe, blue, blend]
                .map(u16::to_le_bytes)
                .concat();
            let expected = [[255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255], mixed].concat();
            assert_eq!(
                super::to_rgba(format, 2, 2, 6, &rows),
                Some(expected),
                "format {format}"
            );
        }
    }

    /// R16G16B16A16_UNORM is integers, not half floats; 89 is 10:10:10:2,
    /// not B8G8R8A8.
    #[test]
    fn unorm16_and_xr_bias_targets_decode_as_their_formats() {
        // Red 0x8000 (a half-float -0), green 0x4000, blue 0.
        let unorm16 = [0x00, 0x80, 0x00, 0x40, 0, 0, 0xff, 0xff];
        assert_eq!(super::to_rgba(11, 1, 1, 8, &unorm16), Some(vec![255, 127, 0, 255]));
        // Red 0x3ff, green 0x1ff, blue 0, alpha 3.
        let xr = (0x3ffu32 | 0x1ff << 10 | 3 << 30).to_le_bytes();
        assert_eq!(super::to_rgba(89, 1, 1, 4, &xr), Some(vec![255, 127, 0, 255]));
        // B8G8R8A8 still swaps to RGBA.
        assert_eq!(super::to_rgba(87, 1, 1, 4, &[1, 2, 3, 4]), Some(vec![3, 2, 1, 255]));
    }
}

/// `VICTORY_TRACE_TARGET=<width>x<height>` with `VICTORY_CAPTURE_FRAMES`:
/// in the listed frames, every texture of that size is copied out each time
/// a draw binds it as a target or a dispatch as an unordered view, before
/// the draw or dispatch runs (so a snapshot shows what the passes before it
/// left). Written at the frame's present as raw files
/// (`trace-<frame>-<seq>-<resource>-<w>x<h>-f<format>.raw`, the header of
/// `VICTORY_DUMP_RAW`), and a line `TRACE <seq>` in the frame's ops listing
/// marks where each was taken: the passes between two snapshots made the
/// difference. For finding the pass that adds an artifact. Run it with
/// `VICTORY_BIND_CACHE=0` (every draw binds its targets, and so moves them
/// back from the copy's state).
#[cfg(feature = "diagnostics")]
static TRACE: std::sync::Mutex<Vec<(u64, u64, usize, ID3D12Resource, D3D12_PLACED_SUBRESOURCE_FOOTPRINT, [u64; 2])>> =
    std::sync::Mutex::new(Vec::new());

#[cfg(feature = "diagnostics")]
fn trace_size() -> Option<(u64, u32)> {
    static SIZE: std::sync::OnceLock<Option<(u64, u32)>> = std::sync::OnceLock::new();
    *SIZE.get_or_init(|| {
        let Ok(v) = std::env::var("VICTORY_TRACE_TARGET") else {
            return burst().then_some((1280, 720));
        };
        let (w, h) = v.trim().split_once('x')?;
        Some((w.parse().ok()?, h.parse().ok()?))
    })
}

/// Before a draw or dispatch that writes `resource` ([`TRACE`]): bound as
/// a render target (`uav` false) or an unordered view.
#[cfg(feature = "diagnostics")]
pub(crate) fn trace_before(list: &crate::host::HostList, resource: crate::object::This, uav: bool) {
    let Some((w, h)) = trace_size() else { return };
    let frame = crate::queue::presented() + 1;
    if resource.is_null() || !listed(frame) {
        return;
    }
    let Some(copy) = crate::resource::host_copy(resource) else { return };
    // SAFETY: a live resource.
    let d = unsafe { copy.texture.GetDesc() };
    if d.Width != w || d.Height != h || d.SampleDesc.Count > 1 || d.Dimension != D3D12_RESOURCE_DIMENSION_TEXTURE2D {
        return;
    }
    // (`VICTORY_TRACE_FORMAT=<dxgi format>[,<format>...]`: only textures of
    // those; with [`burst`] 10 and 27 unless named.)
    static FORMAT: std::sync::OnceLock<Vec<i32>> = std::sync::OnceLock::new();
    let only = FORMAT.get_or_init(|| match std::env::var("VICTORY_TRACE_FORMAT") {
        Ok(v) => v.split(',').filter_map(|f| f.trim().parse().ok()).collect(),
        Err(_) if burst() => vec![10, 27],
        Err(_) => Vec::new(),
    });
    if !only.is_empty() && !only.contains(&d.Format.0) {
        return;
    }
    if trace_box().is_some() {
        box_seen(resource, frame);
        return;
    }
    if after_mode() {
        let mut lists = AFTER_LISTS.lock().unwrap_or_else(|e| e.into_inner());
        let key = (std::ptr::from_ref(list) as usize, resource as usize, uav);
        if lists.0 != frame {
            *lists = (frame, Vec::new());
        }
        if !lists.1.contains(&key) {
            lists.1.push(key);
        }
        return;
    }
    snapshot(list, resource, frame, &copy.texture, [d.Width, u64::from(d.Height)]);
}

/// The (list, texture, unordered) of [`after_mode`] this frame: textures
/// of the traced size a list binds as targets now (until it sets others,
/// [`targets_set`]) or bound as unordered views itself.
#[cfg(feature = "diagnostics")]
static AFTER_LISTS: std::sync::Mutex<(u64, Vec<(usize, usize, bool)>)> = std::sync::Mutex::new((0, Vec::new()));

/// `list` sets its render targets anew: the ones before are not written by
/// its next draws ([`AFTER_LISTS`]); those of [`once_formats`] drawn into
/// since their last snapshot are snapshotted now.
#[cfg(feature = "diagnostics")]
pub(crate) fn targets_set(list: &crate::host::HostList) {
    if !after_mode() || !listed(crate::queue::presented() + 1) {
        return;
    }
    let me = std::ptr::from_ref(list) as usize;
    once_out(list);
    AFTER_LISTS.lock().unwrap_or_else(|e| e.into_inner()).1.retain(|&(l, _, uav)| l != me || uav);
}

/// A host list is closing: targets of [`once_formats`] it drew into since
/// their last snapshot are snapshotted.
#[cfg(feature = "diagnostics")]
pub(crate) fn list_closing(list: &crate::host::HostList) {
    if !after_mode() || PENDING.lock().unwrap_or_else(|e| e.into_inner()).is_empty() {
        return;
    }
    once_out(list);
}

/// `VICTORY_TRACE_ONCE=<format>[,<format>...]`: render targets of these
/// formats are not snapshotted after every draw but once when a list stops
/// drawing into them (sets other targets, or closes): the albedo G-buffer
/// is drawn by hundreds of material draws a frame, each snapshot 3.7 MB
/// (the per-frame budget went to them before the lighting was reached).
/// With [`burst`] 27 unless named.
#[cfg(feature = "diagnostics")]
fn once_formats() -> &'static [i32] {
    static F: std::sync::OnceLock<Vec<i32>> = std::sync::OnceLock::new();
    F.get_or_init(|| match std::env::var("VICTORY_TRACE_ONCE") {
        Ok(v) => v.split(',').filter_map(|f| f.trim().parse().ok()).collect(),
        Err(_) if burst() => vec![27],
        Err(_) => Vec::new(),
    })
}

/// (list, texture) of [`once_formats`] drawn into since their last snapshot.
#[cfg(feature = "diagnostics")]
static PENDING: std::sync::Mutex<Vec<(usize, usize)>> = std::sync::Mutex::new(Vec::new());

#[cfg(feature = "diagnostics")]
fn once_out(list: &crate::host::HostList) {
    let me = std::ptr::from_ref(list) as usize;
    let due: Vec<usize> = {
        let mut pending = PENDING.lock().unwrap_or_else(|e| e.into_inner());
        let due = pending.iter().filter(|p| p.0 == me).map(|p| p.1).collect();
        pending.retain(|p| p.0 != me);
        due
    };
    let frame = crate::queue::presented() + 1;
    for resource in due {
        if let Some(copy) = crate::resource::host_copy(resource as crate::object::This) {
            // SAFETY: a live resource.
            let d = unsafe { copy.texture.GetDesc() };
            snapshot(list, resource as crate::object::This, frame, &copy.texture, [d.Width, u64::from(d.Height)]);
        }
    }
}

/// Snapshots taken of a frame so far, their bytes, and whether some were
/// refused ([`snapshot`]'s budget): (frame, count, bytes, cut).
#[cfg(feature = "diagnostics")]
static USE: std::sync::Mutex<Vec<(u64, usize, u64, bool)>> = std::sync::Mutex::new(Vec::new());

/// Whether a snapshot of `bytes` fits frame `frame`'s budget: at most
/// `VICTORY_TRACE_MAX` (600) snapshots and `VICTORY_TRACE_MB` (1024) MB
/// a frame, and none while the machine has less than
/// `VICTORY_TRACE_FREE_MB` (3072) MB available (the first burst took the
/// machine to 130 MB free and the card was lost). A refused snapshot marks
/// the frame cut: `trace-<frame>-cut.txt` (its later passes are missing).
#[cfg(feature = "diagnostics")]
fn budget(frame: u64, bytes: u64) -> bool {
    fn env(name: &str, default: u64) -> u64 {
        std::env::var(name).ok().and_then(|v| v.trim().parse().ok()).unwrap_or(default)
    }
    static LIMITS: std::sync::OnceLock<(usize, u64, u64)> = std::sync::OnceLock::new();
    let (max, mb, free) = *LIMITS.get_or_init(|| {
        (env("VICTORY_TRACE_MAX", 600) as usize, env("VICTORY_TRACE_MB", 1024), env("VICTORY_TRACE_FREE_MB", 3072))
    });
    let mut used = USE.lock().unwrap_or_else(|e| e.into_inner());
    let at = match used.iter().position(|u| u.0 == frame) {
        Some(i) => i,
        None => {
            used.push((frame, 0, 0, false));
            used.len() - 1
        }
    };
    let u = &mut used[at];
    if u.3 {
        return false;
    }
    let avail = {
        use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
        // SAFETY: plain query into a sized struct.
        let mut m: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
        m.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
        // SAFETY: as above.
        if unsafe { GlobalMemoryStatusEx(&mut m) } != 0 { m.ullAvailPhys >> 20 } else { u64::MAX }
    };
    if u.1 >= max || (u.2 + bytes) >> 20 > mb || avail < free {
        u.3 = true;
        tracing::warn!(
            frame,
            taken = u.1,
            mb = u.2 >> 20,
            available_mb = avail,
            "pass-by-pass snapshots stop for this frame (count, bytes or free memory): its later passes are missing"
        );
        return false;
    }
    u.1 += 1;
    u.2 += bytes;
    true
}

/// `VICTORY_TRACE_ONLY=<shader hash>` (with `VICTORY_TRACE_AFTER`): snapshots
/// only around the draws of pipelines with that shader, before and after
/// each ([`trace_after`] at both).
#[cfg(feature = "diagnostics")]
pub(crate) fn trace_only() -> Option<&'static str> {
    static ONLY: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    ONLY.get_or_init(|| std::env::var("VICTORY_TRACE_ONLY").ok().filter(|v| !v.is_empty())).as_deref()
}

/// `VICTORY_TRACE_AFTER=1`: the whole-texture snapshots are taken after
/// every draw and dispatch (of the textures of the traced size seen this
/// frame), not before the ones that bind them.
#[cfg(feature = "diagnostics")]
fn after_mode() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_TRACE_AFTER").is_some_and(|v| v == "1") || burst())
}

/// One whole-texture snapshot into the trace ([`TRACE`]).
#[cfg(feature = "diagnostics")]
fn snapshot(list: &crate::host::HostList, resource: crate::object::This, frame: u64, texture: &ID3D12Resource, size: [u64; 2]) {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let Some(host) = crate::host::host() else { return };
    let bytes = {
        // SAFETY: a live texture; a plain query.
        let desc = unsafe { texture.GetDesc() };
        let mut total = 0;
        // SAFETY: plain query.
        unsafe { host.device.GetCopyableFootprints(&desc, 0, 1, 0, None, None, None, Some(&mut total)) };
        total
    };
    if !budget(frame, bytes) {
        return;
    }
    crate::list::ensure_state(list, resource, 0x800);
    let Some((buffer, footprint)) = read_back(&host.device, &list.list, texture) else { return };
    list.keep(&buffer);
    let seq = SEQ.fetch_add(1, Relaxed);
    list.note_op(|| format!("TRACE {seq} of {resource:?}"));
    TRACE.lock().unwrap_or_else(|e| e.into_inner()).push((frame, seq, resource as usize, buffer, footprint, size));
}

/// At the present of a listed frame: the snapshots of the frames presented
/// so far written out ([`trace_before`]), after the card ran everything
/// given to it (snapshots of the next frame, whose lists are being
/// recorded meanwhile, wait for its present). A snapshot equal to the
/// last written one of the same texture in the frame (in the order taken)
/// is not written again: `trace-<frame>-same.txt` has `<seq> <resource>
/// <seq of the equal one>` for it.
#[cfg(feature = "diagnostics")]
pub(crate) fn trace_flush() {
    let now = crate::queue::presented();
    let taken: Vec<_> = {
        let mut all = TRACE.lock().unwrap_or_else(|e| e.into_inner());
        if all.is_empty() {
            return;
        }
        let (ready, later) = std::mem::take(&mut *all).into_iter().partition(|t| t.0 <= now);
        *all = later;
        ready
    };
    if taken.is_empty() {
        return;
    }
    // Every submission so far has run once a list of ours behind them has.
    if let Some(host) = crate::host::host()
        && let Ok(list) = host.new_list()
    {
        list.close();
        host.execute(&[&list]);
    }
    let Some(folder) = folder() else { return };
    let mut taken = taken;
    taken.sort_by_key(|t| (t.0, t.1));
    let (mut written, mut same, mut bytes) = (0usize, 0usize, 0u64);
    // Per (frame, resource): the last written snapshot's seq and hash.
    let mut last: std::collections::HashMap<(u64, usize), (u64, u64)> = std::collections::HashMap::new();
    let mut same_lines: std::collections::BTreeMap<u64, String> = std::collections::BTreeMap::new();
    for (frame, seq, resource, buffer, footprint, [w, h]) in taken {
        let f = footprint.Footprint;
        let mut data = std::ptr::null_mut();
        // SAFETY: the copy ran (the card ran every submission above); the
        // mapping spans the footprint's rows.
        unsafe {
            if buffer.Map(0, None, Some(&mut data)).is_err() {
                continue;
            }
            let rows = &mapped_rows(data.cast(), 0, &buffer, f.RowPitch as usize * f.Height as usize)[..];
            let hash = {
                use std::hash::{Hash, Hasher};
                let mut h = std::collections::hash_map::DefaultHasher::new();
                rows.hash(&mut h);
                h.finish()
            };
            if let Some(&(was, was_hash)) = last.get(&(frame, resource))
                && was_hash == hash
            {
                same += 1;
                let line = same_lines.entry(frame).or_default();
                line.push_str(&format!("{seq} {resource:#x} {was}\n"));
                buffer.Unmap(0, None);
                continue;
            }
            last.insert((frame, resource), (seq, hash));
            let mut out = Vec::with_capacity(16 + rows.len());
            for v in [f.Width, f.Height, f.RowPitch, f.Format.0 as u32] {
                out.extend_from_slice(&v.to_le_bytes());
            }
            out.extend_from_slice(rows);
            let name = format!("trace-{frame}-{seq:04}-{resource:#x}-{w}x{h}-f{}.raw", f.Format.0);
            if std::fs::write(folder.join(name), &out).is_ok() {
                written += 1;
                bytes += out.len() as u64;
            }
            buffer.Unmap(0, None);
        }
    }
    for (frame, lines) in &same_lines {
        let _ = std::fs::write(folder.join(format!("trace-{frame}-same.txt")), lines);
    }
    let mut used = USE.lock().unwrap_or_else(|e| e.into_inner());
    for &(frame, n, b, cut) in used.iter().filter(|u| u.0 <= now) {
        if cut {
            let _ = std::fs::write(folder.join(format!("trace-{frame}-cut.txt")), format!("{n} snapshots, {} MB, then refused\n", b >> 20));
        }
    }
    used.retain(|u| u.0 > now);
    drop(used);
    tracing::info!(frame = now, written, same, mb = bytes >> 20, "pass-by-pass snapshots written");
}

/// `VICTORY_TRACE_BOX=<x>,<y>,<w>,<h>[,<x>,...]` (one or more boxes) with `VICTORY_TRACE_TARGET` and
/// `VICTORY_CAPTURE_FRAMES`: instead of whole snapshots before the passes
/// that bind them, a box of every texture of that size bound as a target or
/// unordered view in the frame so far is copied out after EVERY draw and
/// dispatch of the listed frames (into one read-back buffer of 256 MiB),
/// and written at the present as `traceboxes-<frame>.bin`: records of
/// seq u64, resource u64, list u64, x, y, width, height, row pitch, format
/// (u32 each), then the rows. A line `TBOX <seq>` in the ops listing marks each
/// op. The first op after which the box shows the artifact names the pass.
/// Run with `VICTORY_BIND_CACHE=0`.
#[cfg(feature = "diagnostics")]
fn trace_box() -> Option<&'static [[u32; 4]]> {
    static BOX: std::sync::OnceLock<Vec<[u32; 4]>> = std::sync::OnceLock::new();
    let boxes = BOX.get_or_init(|| {
        let v = std::env::var("VICTORY_TRACE_BOX").unwrap_or_default();
        let n: Vec<u32> = v.split(',').filter_map(|s| s.trim().parse().ok()).collect();
        n.chunks_exact(4).map(|c| [c[0], c[1], c[2], c[3]]).collect()
    });
    (!boxes.is_empty()).then_some(boxes.as_slice())
}

/// The traced textures seen this frame, and the boxes taken: (seq,
/// resource, list, box origin, footprint at its offset), into a buffer of
/// this frame's own; frames done taking wait in `pending` until their lists
/// have surely run (a list recorded in a frame can run after its present:
/// one buffer for all frames was overwritten under late lists).
#[cfg(feature = "diagnostics")]
struct Boxes {
    frame: u64,
    seen: Vec<usize>,
    taken: Vec<(u64, usize, usize, [u32; 2], D3D12_PLACED_SUBRESOURCE_FOOTPRINT)>,
    buffer: Option<ID3D12Resource>,
    used: u64,
    pending: Vec<(u64, ID3D12Resource, Vec<(u64, usize, usize, [u32; 2], D3D12_PLACED_SUBRESOURCE_FOOTPRINT)>)>,
}

#[cfg(feature = "diagnostics")]
static BOXES: std::sync::Mutex<Boxes> = std::sync::Mutex::new(Boxes {
    frame: 0,
    seen: Vec::new(),
    taken: Vec::new(),
    buffer: None,
    used: 0,
    pending: Vec::new(),
});

#[cfg(feature = "diagnostics")]
const BOX_BYTES: u64 = 256 << 20;

/// A traced texture was bound as a target or an unordered view.
#[cfg(feature = "diagnostics")]
fn box_seen(resource: crate::object::This, frame: u64) {
    let mut boxes = BOXES.lock().unwrap_or_else(|e| e.into_inner());
    if boxes.frame != frame {
        // The frame before is done taking: its buffer waits for its lists.
        let taken = std::mem::take(&mut boxes.taken);
        if let Some(buffer) = boxes.buffer.take() {
            let before = boxes.frame;
            boxes.pending.push((before, buffer, taken));
        }
        boxes.used = 0;
        boxes.frame = frame;
        boxes.seen.clear();
    }
    if !boxes.seen.contains(&(resource as usize)) && boxes.seen.len() < 32 {
        boxes.seen.push(resource as usize);
    }
}

/// After a draw (`draw`) or dispatch: the boxes of the traced textures
/// ([`trace_box`]), or whole snapshots ([`after_mode`]) of what it can have
/// written: after a draw the list's targets, after a dispatch the textures
/// the list bound as unordered views (a texture a dispatch writes through
/// an index into the heap, not a table, is not seen).
#[cfg(feature = "diagnostics")]
pub(crate) fn trace_after(list: &crate::host::HostList, p: Option<&crate::pipeline::host::HostPipeline>, draw: bool) {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
    static SEQ: AtomicU64 = AtomicU64::new(0);
    if let Some(only) = trace_only()
        && !p.is_some_and(|p| p.name.contains(only))
    {
        return;
    }
    let frame = crate::queue::presented() + 1;
    if after_mode() && trace_box().is_none() {
        if !listed(frame) {
            return;
        }
        let me = std::ptr::from_ref(list) as usize;
        let seen: Vec<usize> = {
            let lists = AFTER_LISTS.lock().unwrap_or_else(|e| e.into_inner());
            if lists.0 != frame {
                return;
            }
            let all = trace_only().is_some();
            lists.1.iter().filter(|&&(l, _, uav)| l == me && (all || uav != draw)).map(|&(_, r, _)| r).collect()
        };
        for resource in seen {
            if let Some(copy) = crate::resource::host_copy(resource as crate::object::This) {
                // SAFETY: a live resource.
                let d = unsafe { copy.texture.GetDesc() };
                if draw && trace_only().is_none() && once_formats().contains(&d.Format.0) {
                    let mut pending = PENDING.lock().unwrap_or_else(|e| e.into_inner());
                    if !pending.contains(&(me, resource)) {
                        pending.push((me, resource));
                    }
                    continue;
                }
                snapshot(list, resource as crate::object::This, frame, &copy.texture, [d.Width, u64::from(d.Height)]);
                // (Before a draw (`VICTORY_TRACE_ONLY`) the draw writes it
                // next: back to a target, not left a copy's source.)
                if trace_only().is_some() && d.Flags.contains(D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET) {
                    crate::list::ensure_state(list, resource as crate::object::This, D3D12_RESOURCE_STATE_RENDER_TARGET.0 as u32);
                }
            }
        }
        return;
    }
    let Some(areas) = trace_box() else { return };
    if !listed(frame) {
        return;
    }
    let Some(host) = crate::host::host() else { return };
    let seen = {
        let boxes = BOXES.lock().unwrap_or_else(|e| e.into_inner());
        if boxes.frame != frame {
            return;
        }
        boxes.seen.clone()
    };
    let seq = SEQ.fetch_add(1, Relaxed);
    let mut any = false;
    for (resource, &[bx, by, bw, bh]) in seen.iter().flat_map(|&r| areas.iter().map(move |a| (r, a))) {
        let Some(copy) = crate::resource::host_copy(resource as crate::object::This) else { continue };
        // SAFETY: a live resource.
        let mut d = unsafe { copy.texture.GetDesc() };
        let (x0, y0) = (bx.min(d.Width as u32 - 1), by.min(d.Height - 1));
        let (w, h) = (bw.min(d.Width as u32 - x0), bh.min(d.Height - y0));
        d.Width = u64::from(w);
        d.Height = h;
        d.MipLevels = 1;
        d.DepthOrArraySize = 1;
        let mut footprint = D3D12_PLACED_SUBRESOURCE_FOOTPRINT::default();
        let mut total = 0;
        // SAFETY: plain query.
        unsafe { host.device.GetCopyableFootprints(&d, 0, 1, 0, Some(&mut footprint), None, None, Some(&mut total)) };
        let mut boxes = BOXES.lock().unwrap_or_else(|e| e.into_inner());
        let offset = boxes.used.next_multiple_of(512);
        if offset + total > BOX_BYTES {
            return;
        }
        if boxes.buffer.is_none() {
            let heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_READBACK, ..Default::default() };
            let desc = D3D12_RESOURCE_DESC {
                Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
                Width: BOX_BYTES,
                Height: 1,
                DepthOrArraySize: 1,
                MipLevels: 1,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
                ..Default::default()
            };
            let mut buffer: Option<ID3D12Resource> = None;
            // SAFETY: plain creation.
            unsafe {
                if host
                    .device
                    .CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &desc, D3D12_RESOURCE_STATE_COPY_DEST, None, &mut buffer)
                    .is_err()
                {
                    return;
                }
            }
            boxes.buffer = buffer;
        }
        let Some(buffer) = boxes.buffer.clone() else { return };
        boxes.used = offset + total;
        footprint.Offset = offset;
        boxes.taken.push((seq, resource, std::ptr::from_ref(list) as usize, [x0, y0], footprint));
        drop(boxes);
        crate::list::ensure_state(list, resource as crate::object::This, 0x800);
        // SAFETY: an open list; live resources; the box lies in the texture.
        unsafe {
            let to = D3D12_TEXTURE_COPY_LOCATION {
                pResource: std::mem::transmute_copy(&buffer),
                Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
                Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { PlacedFootprint: footprint },
            };
            let from = D3D12_TEXTURE_COPY_LOCATION {
                pResource: std::mem::transmute_copy(&copy.texture),
                Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
                Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
            };
            let area = D3D12_BOX { left: x0, top: y0, front: 0, right: x0 + w, bottom: y0 + h, back: 1 };
            list.list.CopyTextureRegion(&to, 0, 0, 0, &from, Some(&area));
        }
        list.keep(&copy.texture);
        any = true;
    }
    if any {
        list.note_op(|| format!("TBOX {seq}"));
    }
}

/// At every present: the boxes of frames presented four or more frames ago
/// written out ([`trace_after`]).
#[cfg(feature = "diagnostics")]
pub(crate) fn trace_boxes_flush() {
    let now = crate::queue::presented();
    let ready: Vec<_> = {
        let mut boxes = BOXES.lock().unwrap_or_else(|e| e.into_inner());
        // A traced frame that has been presented is done taking.
        if boxes.frame <= now && boxes.buffer.is_some() {
            let taken = std::mem::take(&mut boxes.taken);
            let frame = boxes.frame;
            if let Some(buffer) = boxes.buffer.take() {
                boxes.pending.push((frame, buffer, taken));
            }
            boxes.used = 0;
        }
        if boxes.pending.is_empty() {
            return;
        }
        let (ready, wait): (Vec<_>, Vec<_>) = std::mem::take(&mut boxes.pending).into_iter().partition(|(f, ..)| *f + 4 <= now);
        boxes.pending = wait;
        ready
    };
    let Some(folder) = folder() else { return };
    for (frame, buffer, taken) in ready {
        let mut data = std::ptr::null_mut();
        // SAFETY: the copies ran (four presents on); the mapping spans them.
        unsafe {
            if buffer.Map(0, None, Some(&mut data)).is_err() {
                continue;
            }
            let mut out = Vec::new();
            for (seq, resource, list, [x0, y0], footprint) in taken {
                let f = footprint.Footprint;
                let rows = &mapped_rows(data.cast(), footprint.Offset, &buffer, f.RowPitch as usize * f.Height as usize)[..];
                out.extend_from_slice(&seq.to_le_bytes());
                out.extend_from_slice(&(resource as u64).to_le_bytes());
                out.extend_from_slice(&(list as u64).to_le_bytes());
                for v in [x0, y0, f.Width, f.Height, f.RowPitch, f.Format.0 as u32] {
                    out.extend_from_slice(&v.to_le_bytes());
                }
                out.extend_from_slice(rows);
            }
            buffer.Unmap(0, None);
            let _ = std::fs::write(folder.join(format!("traceboxes-{frame}.bin")), out);
        }
    }
}
