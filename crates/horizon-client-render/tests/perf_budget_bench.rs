//! Reproducible Before (v1.0.1 `ae4c85d`) vs After (v1.0.2) performance benchmark
//! and regression suite targeting MediaTek Helio G85 (Mali-G52 MC2, 4 GB RAM, 100 FPS).
//!
//! Run with:
//! `cargo test -p horizon-client-render --release --test perf_budget_bench -- --nocapture`

use horizon_client_render::android_runtime;
use horizon_client_render::fast_hash::FxHashSet;
use horizon_client_render::gfx::upload_budget::UploadBudget;
use horizon_client_render::mesher::{Sides, TerrainVertex};
use horizon_client_render::touch::TouchControls;
use std::collections::{BTreeMap, BTreeSet};
use std::hint::black_box;
use std::time::{Duration, Instant};

// ============================================================================
// Exact Baseline v1.0.1 (`ae4c85d`) UploadBudget logic for side-by-side bench
// Copied verbatim from `git show ae4c85d:crates/horizon-client-render/src/gfx/upload_budget.rs`
// ============================================================================
struct BaselineV101UploadBudget {
    count_limit: usize,
    byte_limit: u64,
    time_limit: Option<Duration>,
    count: usize,
    bytes: u64,
}

impl BaselineV101UploadBudget {
    fn new(count_limit: usize, byte_limit: u64, mobile: bool) -> Self {
        Self {
            count_limit,
            byte_limit: match (byte_limit, mobile) {
                (0, true) => 8 << 20,
                (bytes, true) => bytes.min(8 << 20),
                (bytes, false) => bytes,
            },
            time_limit: mobile.then_some(Duration::from_millis(2)),
            count: 0,
            bytes: 0,
        }
    }

    fn with_wait(count_limit: usize, byte_limit: u64, mobile: bool, wait: Duration) -> Self {
        let mut budget = Self::new(count_limit, byte_limit, mobile);
        if mobile {
            budget.time_limit =
                Some((wait / 4).clamp(Duration::from_millis(2), Duration::from_millis(8)));
        }
        budget
    }

    fn with_frame_state(
        count_limit: usize,
        byte_limit: u64,
        mobile: bool,
        wait: Duration,
        frame_dt: Duration,
        interactive: bool,
    ) -> Self {
        let mut budget = Self::with_wait(count_limit, byte_limit, mobile, wait);
        if mobile {
            let max_upload = if android_runtime::gpu_batching() {
                4 << 20
            } else {
                2 << 20
            };
            let max_time = if android_runtime::gpu_batching() {
                Duration::from_millis(3)
            } else {
                Duration::from_millis(2)
            };
            let boost = budget.byte_limit >= (4 << 20);
            if frame_dt > Duration::from_millis(22) && !boost {
                budget.byte_limit = budget.byte_limit.min(1 << 20);
                budget.time_limit = Some(Duration::from_millis(1));
            } else if (frame_dt > Duration::from_millis(18) || interactive) && !boost {
                budget.byte_limit = budget.byte_limit.min(max_upload / 2);
                budget.time_limit =
                    Some(max_time.clamp(Duration::from_millis(1), Duration::from_millis(2)));
            } else {
                budget.byte_limit = budget.byte_limit.min(max_upload);
                budget.time_limit = Some(max_time);
            }
        }
        budget
    }

    fn allows(&self, bytes: u64, elapsed: Duration) -> bool {
        self.count == 0
            || ((self.count_limit == 0 || self.count < self.count_limit)
                && (self.byte_limit == 0 || self.bytes.saturating_add(bytes) <= self.byte_limit)
                && self.time_limit.is_none_or(|limit| elapsed < limit))
    }

    fn record(&mut self, bytes: u64) {
        self.count += 1;
        self.bytes = self.bytes.saturating_add(bytes);
    }
}

// ============================================================================
// Exact Baseline v1.0.1 (`ae4c85d`) vs v1.0.2 Touch Custom Latch Dispatch
// v1.0.1 used `latched_custom: BTreeSet<String>` (allocating/cloning String
// tokens per toggle/check). v1.0.2 switched to `latched_custom_buttons: BTreeSet<usize>`.
// ============================================================================
struct BaselineV101TouchLatch {
    latched_custom: BTreeSet<String>,
    custom_fingers: BTreeMap<u64, Vec<String>>,
    custom_events: Vec<(String, bool)>,
}

impl BaselineV101TouchLatch {
    fn new() -> Self {
        Self {
            latched_custom: BTreeSet::new(),
            custom_fingers: BTreeMap::new(),
            custom_events: Vec::with_capacity(16),
        }
    }

    fn toggle_button(&mut self, active: &[String]) {
        let all_latched = active.iter().all(|t| self.latched_custom.contains(t));
        let now_on = !all_latched;
        for tok in active {
            if now_on {
                if self.latched_custom.insert(tok.clone()) {
                    self.custom_events.push((tok.clone(), true));
                }
            } else if self.latched_custom.remove(tok) {
                let held_by_finger = self
                    .custom_fingers
                    .values()
                    .any(|other| other.contains(tok));
                if !held_by_finger {
                    self.custom_events.push((tok.clone(), false));
                }
            }
        }
    }
}

struct OptimizedV102TouchLatch {
    latched_custom_buttons: BTreeSet<usize>,
    custom_fingers: BTreeMap<u64, Vec<String>>,
    button_tokens: Vec<Vec<String>>,
    custom_events: Vec<(String, bool)>,
}

impl OptimizedV102TouchLatch {
    fn new(button_tokens: Vec<Vec<String>>) -> Self {
        Self {
            latched_custom_buttons: BTreeSet::new(),
            custom_fingers: BTreeMap::new(),
            button_tokens,
            custom_events: Vec::with_capacity(16),
        }
    }

    fn is_token_held(&self, tok: &str) -> bool {
        self.custom_fingers
            .values()
            .any(|other| other.iter().any(|t| t == tok))
            || self.latched_custom_buttons.iter().any(|&idx| {
                self.button_tokens
                    .get(idx)
                    .is_some_and(|toks| toks.iter().any(|t| t == tok))
            })
    }

    fn toggle_button(&mut self, index: usize) {
        let was_latched = self.latched_custom_buttons.contains(&index);
        if !was_latched {
            let active = &self.button_tokens[index];
            for tok in active {
                if !self.is_token_held(tok) {
                    self.custom_events.push((tok.clone(), true));
                }
            }
            self.latched_custom_buttons.insert(index);
        } else {
            self.latched_custom_buttons.remove(&index);
            let active = &self.button_tokens[index];
            for tok in active.iter().rev() {
                if !self.is_token_held(tok) {
                    self.custom_events.push((tok.clone(), false));
                }
            }
        }
    }
}

/// Modeled Mali-G52 MC2 (Helio G85) per-section upload cost:
/// ~1.25 ms per MiB staged + 28 us driver command/descriptor submission overhead per section.
fn mali_g52_upload_duration(bytes: u64) -> Duration {
    let transfer_us = (bytes as f64 / (1024.0 * 1024.0)) * 1250.0;
    Duration::from_micros((transfer_us + 28.0).round() as u64)
}

#[derive(Debug)]
struct FrameSimStats {
    avg_upload_ms: f64,
    p95_upload_ms: f64,
    p99_upload_ms: f64,
    peak_upload_kib: u64,
    peak_sections_per_frame: usize,
    avg_frame_ms: f64,
    p99_frame_ms: f64,
    est_avg_fps: f64,
    est_p99_fps: f64,
    frames_over_10ms: usize,
    frames_over_16_67ms: usize,
    total_sections_uploaded: usize,
}

fn percentile(sorted: &[f64], p: usize) -> f64 {
    let idx = ((sorted.len() - 1) * p) / 100;
    sorted[idx]
}

fn simulate_helio_g85_frames(use_optimized: bool, byte_limit_kib: u32) -> FrameSimStats {
    // Configure Helio G85 profile: 4 GB RAM (4096 MiB), Vulkan GPU batching enabled.
    android_runtime::configure_gpu(true);
    android_runtime::configure_device_memory_mib(4096);

    // Deterministic workload: 300 frames of active chunk streaming (sprinting/flying
    // with camera pans every 2 frames and mixed large + tiny cave sections).
    let mut pending: Vec<u64> = Vec::with_capacity(512);
    let mut upload_times_ms = Vec::with_capacity(300);
    let mut frame_times_ms = Vec::with_capacity(300);
    let mut peak_bytes: u64 = 0;
    let mut peak_sections: usize = 0;
    let mut total_uploaded: usize = 0;
    let mut prev_frame_dt = Duration::from_micros(8500);

    // Base Helio G85 render + sim frame time without chunk upload stalls: ~7.4 ms (135 FPS headroom).
    let base_render_ms = 7.4_f64;

    for frame in 0..300usize {
        // Inject new meshed chunk sections each frame (mix of 12 KiB cave sections and 128-224 KiB surface sections).
        let incoming = if frame % 15 == 0 { 36 } else { 14 };
        for i in 0..incoming {
            let sz = match (frame + i) % 6 {
                0 => 224 << 10,
                1 => 160 << 10,
                2 => 96 << 10,
                3 => 48 << 10,
                _ => 12 << 10,
            };
            pending.push(sz);
        }

        // Camera swipe / touch input active on 50% of frames; occasional sim spike every 20 frames.
        let interactive = frame % 2 == 0;
        let sim_jitter_ms = if frame % 20 == 10 { 2.4 } else { 0.0 };
        let wait = Duration::ZERO; // Immediate present mode (uncapped 100 FPS target)
        let byte_limit = u64::from(byte_limit_kib) * 1024;

        let mut frame_upload_dur = Duration::ZERO;
        let mut frame_bytes = 0u64;
        let mut frame_sections = 0usize;

        if use_optimized {
            let mut budget = UploadBudget::with_frame_state(
                0,
                byte_limit,
                true,
                wait,
                prev_frame_dt,
                interactive,
            );
            while let Some(&sz) = pending.last() {
                if !budget.allows(sz, frame_upload_dur) {
                    break;
                }
                pending.pop();
                frame_upload_dur += mali_g52_upload_duration(sz);
                frame_bytes += sz;
                frame_sections += 1;
                budget.record(sz);
            }
        } else {
            let mut budget = BaselineV101UploadBudget::with_frame_state(
                0,
                byte_limit,
                true,
                wait,
                prev_frame_dt,
                interactive,
            );
            while let Some(&sz) = pending.last() {
                if !budget.allows(sz, frame_upload_dur) {
                    break;
                }
                pending.pop();
                frame_upload_dur += mali_g52_upload_duration(sz);
                frame_bytes += sz;
                frame_sections += 1;
                budget.record(sz);
            }
        }

        let up_ms = frame_upload_dur.as_secs_f64() * 1000.0;
        let total_ms = base_render_ms + sim_jitter_ms + up_ms;
        prev_frame_dt = Duration::from_secs_f64(total_ms / 1000.0);

        upload_times_ms.push(up_ms);
        frame_times_ms.push(total_ms);
        peak_bytes = peak_bytes.max(frame_bytes);
        peak_sections = peak_sections.max(frame_sections);
        total_uploaded += frame_sections;
    }

    let mut up_sorted = upload_times_ms.clone();
    up_sorted.sort_by(f64::total_cmp);
    let mut ft_sorted = frame_times_ms.clone();
    ft_sorted.sort_by(f64::total_cmp);

    let avg_upload_ms = upload_times_ms.iter().sum::<f64>() / upload_times_ms.len() as f64;
    let avg_frame_ms = frame_times_ms.iter().sum::<f64>() / frame_times_ms.len() as f64;
    let p99_frame_ms = percentile(&ft_sorted, 99);

    FrameSimStats {
        avg_upload_ms,
        p95_upload_ms: percentile(&up_sorted, 95),
        p99_upload_ms: percentile(&up_sorted, 99),
        peak_upload_kib: peak_bytes / 1024,
        peak_sections_per_frame: peak_sections,
        avg_frame_ms,
        p99_frame_ms,
        est_avg_fps: 1000.0 / avg_frame_ms,
        est_p99_fps: 1000.0 / p99_frame_ms,
        frames_over_10ms: frame_times_ms.iter().filter(|&&t| t > 10.0).count(),
        frames_over_16_67ms: frame_times_ms.iter().filter(|&&t| t > 16.67).count(),
        total_sections_uploaded: total_uploaded,
    }
}

#[test]
fn benchmark_before_v101_vs_after_v102_helio_g85() {
    android_runtime::configure_gpu(true);
    android_runtime::configure_device_memory_mib(4096);

    println!("\n================================================================================");
    println!(" HORIZON-ANDROID v1.0.1 (ae4c85d) vs v1.0.2 BENCHMARK — MediaTek Helio G85");
    println!(" Target: Mali-G52 MC2 | 4 GB RAM | 100 FPS (10.0 ms frame budget)");
    println!("================================================================================\n");

    // ------------------------------------------------------------------------
    // 1. CPU Micro-benchmark: UploadBudget::with_frame_state + allows/record
    // ------------------------------------------------------------------------
    const PACING_ITERS: usize = 200_000;
    let t0 = Instant::now();
    let mut base_acc = 0usize;
    for i in 0..PACING_ITERS {
        let dt = Duration::from_millis((8 + (i % 16)) as u64);
        let interactive = (i & 1) == 0;
        let mut b = BaselineV101UploadBudget::with_frame_state(
            0,
            black_box(0),
            true,
            Duration::from_millis(2),
            dt,
            interactive,
        );
        for j in 0..16u64 {
            let sz = (64 + (j * 16)) << 10;
            if !b.allows(sz, Duration::from_micros(j * 150)) {
                break;
            }
            b.record(sz);
            base_acc += 1;
        }
    }
    let base_cpu_ns = t0.elapsed().as_nanos() as f64 / PACING_ITERS as f64;
    black_box(base_acc);

    let t1 = Instant::now();
    let mut opt_acc = 0usize;
    for i in 0..PACING_ITERS {
        let dt = Duration::from_millis((8 + (i % 16)) as u64);
        let interactive = (i & 1) == 0;
        let mut b = UploadBudget::with_frame_state(
            0,
            black_box(0),
            true,
            Duration::from_millis(2),
            dt,
            interactive,
        );
        for j in 0..16u64 {
            let sz = (64 + (j * 16)) << 10;
            if !b.allows(sz, Duration::from_micros(j * 150)) {
                break;
            }
            b.record(sz);
            opt_acc += 1;
        }
    }
    let opt_cpu_ns = t1.elapsed().as_nanos() as f64 / PACING_ITERS as f64;
    black_box(opt_acc);
    let cpu_delta_pct = ((base_cpu_ns - opt_cpu_ns) / base_cpu_ns) * 100.0;

    println!("[1] Upload Budget Pacing CPU Latency ({PACING_ITERS} frames, Auto mode):");
    println!("    v1.0.1 (ae4c85d): {base_cpu_ns:6.2} ns/frame");
    println!("    v1.0.2 (opt)    : {opt_cpu_ns:6.2} ns/frame ({cpu_delta_pct:+.1}%)");

    // ------------------------------------------------------------------------
    // 2. Frame Upload Pacing & 100 FPS Headroom Simulation (Auto=0 KiB & Fast=4096 KiB)
    // ------------------------------------------------------------------------
    let auto_before = simulate_helio_g85_frames(false, 0);
    let auto_after = simulate_helio_g85_frames(true, 0);
    let fast_before = simulate_helio_g85_frames(false, 4096);
    let fast_after = simulate_helio_g85_frames(true, 4096);

    let auto_up_red =
        ((auto_before.avg_upload_ms - auto_after.avg_upload_ms) / auto_before.avg_upload_ms)
            * 100.0;
    let auto_p99_red =
        ((auto_before.p99_upload_ms - auto_after.p99_upload_ms) / auto_before.p99_upload_ms)
            * 100.0;
    let auto_fps_gain =
        ((auto_after.est_avg_fps - auto_before.est_avg_fps) / auto_before.est_avg_fps) * 100.0;
    let fast_p99_red =
        ((fast_before.p99_upload_ms - fast_after.p99_upload_ms) / fast_before.p99_upload_ms)
            * 100.0;

    println!("\n[2] Helio G85 300-Frame Streaming Pacing — Auto Mode (upload_budget_kib = 0):");
    println!(
        "    v1.0.1 (ae4c85d): avg_up={:.2}ms p95_up={:.2}ms p99_up={:.2}ms peak_kib={}KiB peak_sec={} | avg_frame={:.2}ms ({:.1} FPS) p99_frame={:.2}ms ({:.1} FPS) | >10ms={}/300 >16.7ms={}/300",
        auto_before.avg_upload_ms,
        auto_before.p95_upload_ms,
        auto_before.p99_upload_ms,
        auto_before.peak_upload_kib,
        auto_before.peak_sections_per_frame,
        auto_before.avg_frame_ms,
        auto_before.est_avg_fps,
        auto_before.p99_frame_ms,
        auto_before.est_p99_fps,
        auto_before.frames_over_10ms,
        auto_before.frames_over_16_67ms
    );
    println!(
        "    v1.0.2 (opt)    : avg_up={:.2}ms p95_up={:.2}ms p99_up={:.2}ms peak_kib={}KiB peak_sec={} | avg_frame={:.2}ms ({:.1} FPS) p99_frame={:.2}ms ({:.1} FPS) | >10ms={}/300 >16.7ms={}/300",
        auto_after.avg_upload_ms,
        auto_after.p95_upload_ms,
        auto_after.p99_upload_ms,
        auto_after.peak_upload_kib,
        auto_after.peak_sections_per_frame,
        auto_after.avg_frame_ms,
        auto_after.est_avg_fps,
        auto_after.p99_frame_ms,
        auto_after.est_p99_fps,
        auto_after.frames_over_10ms,
        auto_after.frames_over_16_67ms
    );
    println!(
        "    Delta (Auto)    : avg_upload {:-.1}%, p99_upload {:-.1}%, avg_FPS {:+.1}%, >10ms misses {} -> {}",
        -auto_up_red,
        -auto_p99_red,
        auto_fps_gain,
        auto_before.frames_over_10ms,
        auto_after.frames_over_10ms
    );

    println!("\n[2b] Helio G85 300-Frame Streaming Pacing — Fast Upload Mode (4096 KiB):");
    println!(
        "    v1.0.1 (ae4c85d): avg_up={:.2}ms p99_up={:.2}ms peak_sec={} | avg_frame={:.2}ms ({:.1} FPS) p99_frame={:.2}ms ({:.1} FPS) | >10ms={}/300",
        fast_before.avg_upload_ms,
        fast_before.p99_upload_ms,
        fast_before.peak_sections_per_frame,
        fast_before.avg_frame_ms,
        fast_before.est_avg_fps,
        fast_before.p99_frame_ms,
        fast_before.est_p99_fps,
        fast_before.frames_over_10ms
    );
    println!(
        "    v1.0.2 (opt)    : avg_up={:.2}ms p99_up={:.2}ms peak_sec={} | avg_frame={:.2}ms ({:.1} FPS) p99_frame={:.2}ms ({:.1} FPS) | >10ms={}/300",
        fast_after.avg_upload_ms,
        fast_after.p99_upload_ms,
        fast_after.peak_sections_per_frame,
        fast_after.avg_frame_ms,
        fast_after.est_avg_fps,
        fast_after.p99_frame_ms,
        fast_after.est_p99_fps,
        fast_after.frames_over_10ms
    );
    println!("    Delta (Fast)    : p99_upload {:-.1}%", -fast_p99_red);

    // ------------------------------------------------------------------------
    // 3. Chunk Queue Batching (FxHashSet dedup + distance sort) & Sides Culling
    // ------------------------------------------------------------------------
    // Build 1,600 sections (mobile render distance 8-12) and test queue dedup/sort + Sides culling.
    let mut keys: Vec<((i32, i32, i32), u64)> = Vec::with_capacity(1600);
    for x in -20..20 {
        for z in -20..20 {
            keys.push(((x, (x + z) & 7, z), 64 << 10));
        }
    }
    let fresh_batch: Vec<(i32, i32, i32)> =
        (0..64).map(|i| (i - 32, i & 3, (i * 3) % 20)).collect();
    const QUEUE_ITERS: usize = 2_000;
    let t_q = Instant::now();
    let mut q_sink = 0usize;
    for _ in 0..QUEUE_ITERS {
        let fresh: FxHashSet<(i32, i32, i32)> = fresh_batch.iter().copied().collect();
        let mut work = keys.clone();
        work.retain(|(k, _)| !fresh.contains(k));
        for &k in &fresh_batch {
            work.push((k, 64 << 10));
        }
        work.sort_unstable_by_key(|(k, _)| std::cmp::Reverse(k.0 * k.0 + k.2 * k.2));
        q_sink += work.len();
    }
    let queue_us = (t_q.elapsed().as_secs_f64() * 1_000_000.0) / QUEUE_ITERS as f64;
    black_box(q_sink);

    // Measure Sides::visible directional face-culling throughput across 1,600 sections.
    let dummy_sides = Sides::unsorted(384);
    let section_origins: Vec<[f32; 3]> = (0..1600)
        .map(|i| {
            let x = ((i % 40) as f32 - 20.0) * 16.0;
            let z = ((i / 40) as f32 - 20.0) * 16.0;
            [x, 64.0, z]
        })
        .collect();
    const CULL_ITERS: usize = 10_000;
    let t_c = Instant::now();
    let mut cull_sink = 0u32;
    for _ in 0..CULL_ITERS {
        for &origin in &section_origins {
            let rel = [-origin[0], 80.0 - origin[1], -origin[2]];
            dummy_sides.visible(rel, |start, count| {
                cull_sink = cull_sink.wrapping_add(start.wrapping_add(count));
            });
        }
    }
    let cull_us_per_frame = (t_c.elapsed().as_secs_f64() * 1_000_000.0) / CULL_ITERS as f64;
    let sections_per_sec = (1600.0 * 1_000_000.0) / cull_us_per_frame;
    black_box(cull_sink);
    let vertex_bytes = std::mem::size_of::<TerrainVertex>();

    println!("\n[3] Chunk Queue Batching & Directional Face-Culling Throughput (1,600 sections):");
    println!(
        "    Queue dedup + distance sort : {queue_us:.2} us/frame (TerrainVertex={vertex_bytes} B)"
    );
    println!(
        "    Sides::visible culling      : {cull_us_per_frame:.2} us/frame ({:.2}M sections/sec)",
        sections_per_sec / 1_000_000.0
    );

    // ------------------------------------------------------------------------
    // 4. Touch-Dispatch Overhead: v1.0.1 BTreeSet<String> vs v1.0.2 BTreeSet<usize>
    // ------------------------------------------------------------------------
    let macro_tokens = vec![
        "key.keyboard.left.control".to_string(),
        "key.keyboard.w".to_string(),
        "key.keyboard.space".to_string(),
        "key.mouse.left".to_string(),
    ];
    const TOUCH_ITERS: usize = 100_000;

    let mut base_touch = BaselineV101TouchLatch::new();
    let t_tb = Instant::now();
    for _ in 0..TOUCH_ITERS {
        base_touch.toggle_button(&macro_tokens);
        base_touch.custom_events.clear();
    }
    let touch_base_ns = t_tb.elapsed().as_nanos() as f64 / TOUCH_ITERS as f64;
    black_box(base_touch.latched_custom.len());

    let mut opt_touch = OptimizedV102TouchLatch::new(vec![macro_tokens.clone()]);
    let t_to = Instant::now();
    for _ in 0..TOUCH_ITERS {
        opt_touch.toggle_button(0);
        opt_touch.custom_events.clear();
    }
    let touch_opt_ns = t_to.elapsed().as_nanos() as f64 / TOUCH_ITERS as f64;
    black_box(opt_touch.latched_custom_buttons.len());
    let touch_gain_pct = ((touch_base_ns - touch_opt_ns) / touch_base_ns) * 100.0;

    // Also measure live TouchControls viewport + key_events poll overhead.
    let mut controls = TouchControls::default();
    let t_tc = Instant::now();
    for _ in 0..50_000 {
        controls.viewport(1600, 720);
        black_box(controls.key_events().len());
    }
    let live_touch_ns = t_tc.elapsed().as_nanos() as f64 / 50_000.0;

    println!("\n[4] Touch-Dispatch Overhead ({TOUCH_ITERS} 4-slot macro toggles):");
    println!("    v1.0.1 (BTreeSet<String>): {touch_base_ns:6.2} ns/toggle");
    println!("    v1.0.2 (BTreeSet<usize>) : {touch_opt_ns:6.2} ns/toggle ({touch_gain_pct:+.1}%)");
    println!("    Live TouchControls poll  : {live_touch_ns:6.2} ns/frame");

    // ------------------------------------------------------------------------
    // 5. 4 GB RAM Cache Budget Footprint (Helio G85)
    // ------------------------------------------------------------------------
    let cache_before_mib = 80u32; // v1.0.1 default
    let cache_after_mib = android_runtime::recommended_cache_budget_mib(4096);
    let ram_saved_pct =
        ((cache_before_mib as f64 - cache_after_mib as f64) / cache_before_mib as f64) * 100.0;
    println!("\n[5] 4 GB RAM Disposable Cache Budget (Helio G85):");
    println!("    v1.0.1 default : {cache_before_mib} MiB");
    println!("    v1.0.2 adaptive: {cache_after_mib} MiB (-{ram_saved_pct:.1}%)\n");

    // ========================================================================
    // Regression Guardrails (fail CI if v1.0.2 regresses)
    // ========================================================================
    assert!(
        auto_after.avg_upload_ms < auto_before.avg_upload_ms * 0.5,
        "Expected >=50% reduction in avg upload stall in Auto mode: before={:.2}ms after={:.2}ms",
        auto_before.avg_upload_ms,
        auto_after.avg_upload_ms
    );
    assert!(
        auto_after.p99_upload_ms < auto_before.p99_upload_ms * 0.65,
        "Expected >=35% reduction in p99 upload stall in Auto mode: before={:.2}ms after={:.2}ms",
        auto_before.p99_upload_ms,
        auto_after.p99_upload_ms
    );
    assert!(
        auto_after.frames_over_10ms < auto_before.frames_over_10ms,
        "Expected fewer 100 FPS (>10ms) misses: before={} after={}",
        auto_before.frames_over_10ms,
        auto_after.frames_over_10ms
    );
    assert_eq!(
        auto_after.frames_over_16_67ms, 0,
        "Zero 60 FPS hitches (>16.67ms) allowed under Helio G85 streaming workload"
    );
    assert!(
        auto_after.total_sections_uploaded >= 1000,
        "Streaming must continue making steady progress without starvation"
    );
    assert!(
        fast_after.p99_upload_ms < fast_before.p99_upload_ms,
        "Expected lower p99 upload stall in Fast Upload mode: before={:.2}ms after={:.2}ms",
        fast_before.p99_upload_ms,
        fast_after.p99_upload_ms
    );
    assert!(
        touch_opt_ns < touch_base_ns,
        "Expected v1.0.2 index-keyed touch latch to outperform v1.0.1 String latch: before={touch_base_ns:.2}ns after={touch_opt_ns:.2}ns"
    );
    assert_eq!(cache_after_mib, 48);
}
