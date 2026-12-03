//! Frame-local terrain transfer scheduling. This does not change view distance,
//! simulation rate or mesh quality. One oversized section may always advance.
use std::time::Duration;

const DEFAULT_MOBILE_BYTE_LIMIT: u64 = 8 << 20;
const EXPLICIT_BOOST_THRESHOLD: u64 = 4 << 20;
const LOW_RAM_THRESHOLD_MIB: u32 = 4608;

/// Target frame-time thresholds aligned to 100 FPS (10 ms) on mobile GPUs
/// such as MediaTek Helio G85 / Mali-G52 MC2.
const TARGET_100FPS_FRAME_DT: Duration = Duration::from_millis(10);
const ELEVATED_FRAME_DT: Duration = Duration::from_millis(14);
const SEVERE_FRAME_DT: Duration = Duration::from_millis(18);

pub struct UploadBudget {
    count_limit: usize,
    byte_limit: u64,
    time_limit: Option<Duration>,
    count: usize,
    bytes: u64,
}
impl UploadBudget {
    /// Use a little of the previous frame's GPU/display wait when there is
    /// headroom, without turning a slow frame into an unlimited upload batch.
    pub fn with_wait(count_limit: usize, byte_limit: u64, mobile: bool, wait: Duration) -> Self {
        let mut budget = Self::new(count_limit, byte_limit, mobile);
        if mobile {
            budget.time_limit =
                Some((wait / 4).clamp(Duration::from_millis(2), Duration::from_millis(8)));
        }
        budget
    }
    /// Frame-state aware budget for Android: prevents a missed VSync wait,
    /// small-section command-buffer floods, or active camera/menu interaction
    /// from triggering multi-millisecond mesh upload stalls on mobile tilers
    /// (e.g. Helio G85 / Mali-G52 MC2, 4 GB RAM, 100 FPS target).
    pub fn with_frame_state(
        count_limit: usize,
        byte_limit: u64,
        mobile: bool,
        wait: Duration,
        frame_dt: Duration,
        interactive: bool,
    ) -> Self {
        let mut budget = Self::new(count_limit, byte_limit, mobile);
        if mobile {
            // Check caller-requested boost BEFORE `Self::new` defaults `0` to 8 MiB,
            // so Auto mode (`byte_limit == 0`) never accidentally bypasses throttling.
            let explicit_boost = byte_limit >= EXPLICIT_BOOST_THRESHOLD;
            let batched = crate::android_runtime::gpu_batching();
            let device_ram_mib = crate::android_runtime::device_memory_mib();
            let low_ram = device_ram_mib > 0 && device_ram_mib <= LOW_RAM_THRESHOLD_MIB;

            let (byte_cap, time_cap, count_cap) = if frame_dt > SEVERE_FRAME_DT {
                // Severe hitch recovery (>18 ms, <55 FPS): drain at most 1–2 sections
                // under a sub-millisecond cap to recover pacing immediately.
                if explicit_boost {
                    (512 << 10, Duration::from_micros(500), 4)
                } else {
                    (256 << 10, Duration::from_micros(350), 2)
                }
            } else if frame_dt > ELEVATED_FRAME_DT {
                // Elevated frame time (>14 ms, <71 FPS): keep uploads tightly bounded.
                if explicit_boost {
                    (768 << 10, Duration::from_micros(750), 8)
                } else {
                    (512 << 10, Duration::from_micros(500), 4)
                }
            } else if frame_dt > TARGET_100FPS_FRAME_DT || interactive {
                // Active touch/camera/menu interaction or mild 100 FPS budget overrun (>10 ms):
                // stay sub-millisecond so touch panning and UI remain hitch-free.
                if explicit_boost {
                    (
                        if low_ram { 768 << 10 } else { 1 << 20 },
                        Duration::from_micros(1000),
                        12,
                    )
                } else {
                    (
                        if low_ram { 512 << 10 } else { 768 << 10 },
                        Duration::from_micros(750),
                        8,
                    )
                }
            } else {
                // Calm steady-state frame (<=10 ms, non-interactive): scale cleanly with
                // GPU batching, RAM tier, and bounded previous-frame GPU/VSync wait headroom.
                let steady_bytes = match (explicit_boost, batched, low_ram) {
                    (true, true, false) => 3 << 20,
                    (true, _, _) => 2 << 20,
                    (false, true, false) => 2 << 20,
                    (false, true, true) => 1536 << 10,
                    (false, false, false) => 1536 << 10,
                    (false, false, true) => 1 << 20,
                };
                let base_time = if batched {
                    Duration::from_micros(1500)
                } else {
                    Duration::from_micros(1000)
                };
                let max_time = match (explicit_boost, batched, low_ram) {
                    (true, true, false) => Duration::from_micros(3000),
                    (true, _, _) => Duration::from_micros(2000),
                    (false, true, false) => Duration::from_micros(2500),
                    (false, true, true) => Duration::from_micros(1800),
                    (false, false, _) => Duration::from_micros(1500),
                };
                // Convert spare previous-frame display/GPU wait into bounded headroom;
                // when `wait == 0` (Immediate / uncapped 100 FPS), stay at `base_time`.
                let wait_bonus = wait / 8;
                let steady_time = base_time.saturating_add(wait_bonus).min(max_time);
                let steady_count = match (explicit_boost, batched) {
                    (true, true) => 32,
                    (true, false) => 24,
                    (false, true) => 20,
                    (false, false) => 14,
                };
                (steady_bytes, steady_time, steady_count)
            };

            budget.byte_limit = budget.byte_limit.min(byte_cap);
            budget.time_limit = Some(time_cap);
            budget.count_limit = if count_limit == 0 {
                count_cap
            } else {
                count_limit.min(count_cap)
            };
        }
        budget
    }
    #[inline]
    pub fn new(count_limit: usize, byte_limit: u64, mobile: bool) -> Self {
        Self {
            count_limit,
            byte_limit: match (byte_limit, mobile) {
                (0, true) => DEFAULT_MOBILE_BYTE_LIMIT,
                (bytes, true) => bytes.min(DEFAULT_MOBILE_BYTE_LIMIT),
                (bytes, false) => bytes,
            },
            time_limit: mobile.then_some(Duration::from_millis(2)),
            count: 0,
            bytes: 0,
        }
    }
    #[inline]
    pub fn allows(&self, bytes: u64, elapsed: Duration) -> bool {
        self.count == 0
            || ((self.count_limit == 0 || self.count < self.count_limit)
                && (self.byte_limit == 0 || self.bytes.saturating_add(bytes) <= self.byte_limit)
                && self.time_limit.is_none_or(|limit| elapsed < limit))
    }
    #[inline]
    pub fn record(&mut self, bytes: u64) {
        self.count += 1;
        self.bytes = self.bytes.saturating_add(bytes);
    }
    #[inline]
    pub fn count_limit(&self) -> usize {
        self.count_limit
    }
    #[inline]
    pub fn byte_limit(&self) -> u64 {
        self.byte_limit
    }
    #[inline]
    pub fn time_limit(&self) -> Option<Duration> {
        self.time_limit
    }
    #[inline]
    pub fn uploaded_count(&self) -> usize {
        self.count
    }
    #[inline]
    pub fn uploaded_bytes(&self) -> u64 {
        self.bytes
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mobile_stops_a_backlog_without_starving_large_sections() {
        let mut budget = UploadBudget::new(0, 0, true);
        assert!(budget.allows(20 << 20, Duration::from_secs(1)));
        budget.record(20 << 20);
        assert!(!budget.allows(1, Duration::ZERO));
        let next_frame = UploadBudget::new(0, 0, true);
        assert!(next_frame.allows(20 << 20, Duration::ZERO));
    }
    #[test]
    fn elapsed_work_yields_even_with_small_meshes() {
        let mut budget = UploadBudget::new(0, 0, true);
        budget.record(32);
        assert!(budget.allows(32, Duration::from_millis(1)));
        assert!(!budget.allows(32, Duration::from_millis(2)));
    }
    #[test]
    fn gpu_wait_adds_bounded_headroom() {
        let mut budget = UploadBudget::with_wait(0, 0, true, Duration::from_millis(40));
        budget.record(32);
        assert!(budget.allows(32, Duration::from_millis(6)));
        assert!(!budget.allows(32, Duration::from_millis(8)));
    }
    #[test]
    fn user_limits_remain_stricter_and_desktop_unlimited_is_unchanged() {
        let mut count = UploadBudget::new(1, 0, true);
        count.record(8);
        assert!(!count.allows(8, Duration::ZERO));
        let mut bytes = UploadBudget::new(0, 64, true);
        bytes.record(32);
        assert!(!bytes.allows(33, Duration::ZERO));
        let mut desktop = UploadBudget::new(0, 0, false);
        desktop.record(1 << 30);
        assert!(desktop.allows(1 << 30, Duration::from_secs(30)));
    }
    #[test]
    fn auto_mode_does_not_falsely_trigger_boost_bypass() {
        let budget = UploadBudget::with_frame_state(
            0,
            0,
            true,
            Duration::ZERO,
            Duration::from_millis(20),
            true,
        );
        assert!(budget.byte_limit() <= (256 << 10));
        assert!(budget.time_limit().unwrap() <= Duration::from_micros(350));
        assert!(budget.count_limit() <= 2);
    }
    #[test]
    fn interactive_and_100fps_overrun_stay_sub_millisecond() {
        let interactive = UploadBudget::with_frame_state(
            0,
            2048 << 10,
            true,
            Duration::ZERO,
            Duration::from_millis(9),
            true,
        );
        assert!(interactive.time_limit().unwrap() <= Duration::from_micros(750));
        assert!(interactive.count_limit() <= 8);

        let overrun = UploadBudget::with_frame_state(
            0,
            2048 << 10,
            true,
            Duration::ZERO,
            Duration::from_millis(11),
            false,
        );
        assert!(overrun.time_limit().unwrap() <= Duration::from_micros(750));
    }
    #[test]
    fn wait_headroom_only_applies_to_calm_frames() {
        let no_wait = UploadBudget::with_frame_state(
            0,
            2048 << 10,
            true,
            Duration::ZERO,
            Duration::from_millis(8),
            false,
        );
        let with_wait = UploadBudget::with_frame_state(
            0,
            2048 << 10,
            true,
            Duration::from_millis(8),
            Duration::from_millis(8),
            false,
        );
        assert!(with_wait.time_limit().unwrap() > no_wait.time_limit().unwrap());
    }
}
