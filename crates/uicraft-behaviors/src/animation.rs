//! Bộ máy Hoạt ảnh (Animation Engine) thuần Sans-I/O (0 dependencies) cho 120 FPS:
//! - Không bao giờ gọi `Instant::now()` — nhận hoàn toàn [`Timestamp`] xác định để test chạy tức thì.
//! - [`Easing`] + [`Tween`]: nội suy theo đường cong (Linear, EaseIn, EaseOut, EaseInOut, CubicBezier).
//! - [`Spring`] + [`SpringConfig`]: lò xo vật lý tắt dần (damped harmonic oscillator chuẩn macOS/Makepad)
//!   có `is_settled()` để đưa event loop về ngủ sâu (`ControlFlow::Wait`) ngay khi dừng.
//!
//! Spec: W3C CSS Easing Functions Level 2 + Apple SwiftUI Spring Physics + W3C CSS Media Queries Level 5 (`prefers-reduced-motion`)

use crate::{Timestamp, UserPreferences};

/// Đường cong tốc độ cho [`Tween`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Easing {
    Linear,
    EaseIn,
    EaseOut,
    EaseInOut,
    /// Đường cong Cubic Bézier `(x1, y1, x2, y2)` chuẩn CSS `cubic-bezier(...)`.
    CubicBezier(f32, f32, f32, f32),
}

impl Easing {
    /// Đánh giá giá trị đường cong tại tiến độ `t` trong `[0.0, 1.0]`.
    pub fn sample(self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Self::Linear => t,
            Self::EaseIn => t * t * t,
            Self::EaseOut => {
                let inv = 1.0 - t;
                1.0 - inv * inv * inv
            }
            Self::EaseInOut => {
                if t < 0.5 {
                    4.0 * t * t * t
                } else {
                    1.0 - (-2.0 * t + 2.0).powi(3) * 0.5
                }
            }
            Self::CubicBezier(x1, y1, x2, y2) => solve_cubic_bezier(t, x1, y1, x2, y2),
        }
    }
}

fn cubic_bezier_coord(u: f32, p1: f32, p2: f32) -> f32 {
    let inv = 1.0 - u;
    3.0 * inv * inv * u * p1 + 3.0 * inv * u * u * p2 + u * u * u
}

fn cubic_bezier_deriv(u: f32, p1: f32, p2: f32) -> f32 {
    let inv = 1.0 - u;
    3.0 * inv * inv * p1 + 6.0 * inv * u * (p2 - p1) + 3.0 * u * u * (1.0 - p2)
}

fn solve_cubic_bezier(x: f32, x1: f32, y1: f32, x2: f32, y2: f32) -> f32 {
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    let mut u = x;
    for _ in 0..6 {
        let err = cubic_bezier_coord(u, x1, x2) - x;
        if err.abs() < 1e-5 {
            break;
        }
        let d = cubic_bezier_deriv(u, x1, x2);
        if d.abs() < 1e-6 {
            break;
        }
        u = (u - err / d).clamp(0.0, 1.0);
    }
    cubic_bezier_coord(u, y1, y2)
}

/// Hoạt ảnh chuyển tiếp có thời lượng cố định từ `from` -> `to`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tween {
    from: f32,
    to: f32,
    started_at: Timestamp,
    duration_ms: u64,
    easing: Easing,
}

impl Tween {
    pub const fn new(
        from: f32,
        to: f32,
        started_at: Timestamp,
        duration_ms: u64,
        easing: Easing,
    ) -> Self {
        Self {
            from,
            to,
            started_at,
            duration_ms,
            easing,
        }
    }

    /// Tiến độ tuyến tính `0.0..=1.0` tại mốc thời gian `now`.
    pub fn progress(&self, now: Timestamp) -> f32 {
        if self.duration_ms == 0 {
            return 1.0;
        }
        let elapsed = now.elapsed_since(self.started_at);
        (elapsed as f32 / self.duration_ms as f32).clamp(0.0, 1.0)
    }

    /// Giá trị đã nội suy theo [`Easing`] tại mốc thời gian `now`.
    pub fn value(&self, now: Timestamp) -> f32 {
        let eased = self.easing.sample(self.progress(now));
        self.from + (self.to - self.from) * eased
    }

    /// Trả `true` khi hoạt ảnh đã hoàn tất hoàn toàn (có thể ngừng yêu cầu redraw!).
    pub fn is_finished(&self, now: Timestamp) -> bool {
        now.elapsed_since(self.started_at) >= self.duration_ms
    }

    /// Khởi tạo [`Tween`] có tôn trọng `prefers-reduced-motion` từ [`UserPreferences`]
    /// (nếu `prefers_reduced_motion() == true`, thời lượng rút về `0ms` để nhảy tức thì tới đích).
    pub const fn new_with_prefs(
        from: f32,
        to: f32,
        started_at: Timestamp,
        duration_ms: u64,
        easing: Easing,
        prefs: UserPreferences,
    ) -> Self {
        Self::new(
            from,
            to,
            started_at,
            prefs.effective_duration_ms(duration_ms),
            easing,
        )
    }

    /// Đảo mục tiêu mượt mà từ vị trí hiện tại (không bị giật khi người dùng đổi ý giữa chừng).
    pub fn retarget(&mut self, next_to: f32, now: Timestamp, duration_ms: u64) {
        self.from = self.value(now);
        self.to = next_to;
        self.started_at = now;
        self.duration_ms = duration_ms;
    }

    /// Đảo mục tiêu có tôn trọng `prefers-reduced-motion` (WCAG 2.3.3 / CSS Media Queries L5):
    /// khi người dùng bật giảm chuyển động, chuyển thẳng tới `next_to` trong `0ms`.
    pub fn retarget_with_prefs(
        &mut self,
        next_to: f32,
        now: Timestamp,
        duration_ms: u64,
        prefs: UserPreferences,
    ) {
        self.retarget(next_to, now, prefs.effective_duration_ms(duration_ms));
    }
}

/// Tham số vật lý cho lò xo [`Spring`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpringConfig {
    /// Độ cứng lò xo (`k`, mặc định 260.0).
    pub stiffness: f32,
    /// Hệ số cản (`c`, mặc định 26.0 — gần tới hạn, nhanh và ít rung lắc).
    pub damping: f32,
    /// Khối lượng (`m`, mặc định 1.0).
    pub mass: f32,
    /// Ngưỡng sai lệch vị trí để coi như đã đứng yên.
    pub position_epsilon: f32,
    /// Ngưỡng vận tốc để coi như đã đứng yên.
    pub velocity_epsilon: f32,
}

impl Default for SpringConfig {
    fn default() -> Self {
        Self::snappy()
    }
}

impl SpringConfig {
    /// Mượt, nhanh, phản hồi tức thì cho nút/tab/popover.
    pub const fn snappy() -> Self {
        Self {
            stiffness: 300.0,
            damping: 28.0,
            mass: 1.0,
            position_epsilon: 0.001,
            velocity_epsilon: 0.01,
        }
    }

    /// Mềm mại, có chút độ nảy cho modal/sheet/drawer.
    pub const fn bouncy() -> Self {
        Self {
            stiffness: 220.0,
            damping: 16.0,
            mass: 1.0,
            position_epsilon: 0.001,
            velocity_epsilon: 0.01,
        }
    }
}

/// Lò xo vật lý dùng tích phân bán ẩn định bước (semi-implicit Euler sub-stepped <= 4ms)
/// đảm bảo ổn định tuyệt đối ở mọi tần số quét (60Hz / 120Hz / 240Hz / giật frame).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spring {
    value: f32,
    velocity: f32,
    target: f32,
    config: SpringConfig,
    last_timestamp: Timestamp,
    settled: bool,
    reduced_motion: bool,
}

impl Spring {
    pub const fn new(initial: f32, config: SpringConfig, now: Timestamp) -> Self {
        Self {
            value: initial,
            velocity: 0.0,
            target: initial,
            config,
            last_timestamp: now,
            settled: true,
            reduced_motion: false,
        }
    }

    /// Cấu hình chế độ giảm chuyển động (`prefers-reduced-motion` — WCAG 2.3.3 / CSS MQ L5).
    pub const fn with_reduced_motion(mut self, reduced: bool) -> Self {
        self.reduced_motion = reduced;
        self
    }

    pub const fn is_reduced_motion(&self) -> bool {
        self.reduced_motion
    }

    /// Bật/tắt chế độ giảm chuyển động trong lúc đang chạy.
    /// Nếu bật `true` khi lò xo đang chuyển động, lập tức chốt thẳng về `target` với vận tốc `0`.
    pub fn set_reduced_motion(&mut self, reduced: bool) {
        self.reduced_motion = reduced;
        if reduced && !self.settled {
            self.value = self.target;
            self.velocity = 0.0;
            self.settled = true;
        }
    }

    /// Đồng bộ cờ giảm chuyển động trực tiếp từ [`UserPreferences`].
    pub fn apply_preferences(&mut self, prefs: UserPreferences) {
        self.set_reduced_motion(prefs.prefers_reduced_motion());
    }

    pub const fn value(&self) -> f32 {
        self.value
    }

    pub const fn velocity(&self) -> f32 {
        self.velocity
    }

    pub const fn target(&self) -> f32 {
        self.target
    }

    pub const fn is_settled(&self) -> bool {
        self.settled
    }

    /// Đặt mục tiêu mới (giữ nguyên vận tốc hiện tại để chuyển động tự nhiên 100%).
    /// Khi `reduced_motion == true`, tự động snap thẳng tới `target` mà không dao động.
    pub fn set_target(&mut self, target: f32, now: Timestamp) {
        if self.reduced_motion {
            self.snap_to(target, now);
            return;
        }
        if (self.target - target).abs() > f32::EPSILON {
            if self.settled {
                self.last_timestamp = now;
            }
            self.target = target;
            self.settled = false;
        }
    }

    /// Đặt mục tiêu mới đồng thời áp dụng `prefers-reduced-motion` từ [`UserPreferences`].
    pub fn set_target_with_prefs(&mut self, target: f32, now: Timestamp, prefs: UserPreferences) {
        self.reduced_motion = prefs.prefers_reduced_motion();
        self.set_target(target, now);
    }

    /// Nhảy thẳng tới giá trị `value` và dừng ngay (dùng cho `prefers-reduced-motion`).
    pub fn snap_to(&mut self, value: f32, now: Timestamp) {
        self.value = value;
        self.target = value;
        self.velocity = 0.0;
        self.last_timestamp = now;
        self.settled = true;
    }

    /// Cập nhật trạng thái lò xo đến mốc `now`. Trả `true` nếu giá trị vừa thay đổi (cần vẽ lại).
    pub fn step_to(&mut self, now: Timestamp) -> bool {
        if self.settled {
            self.last_timestamp = now;
            return false;
        }
        let elapsed_ms = now.elapsed_since(self.last_timestamp);
        self.last_timestamp = now;
        if elapsed_ms == 0 {
            return false;
        }

        // Giới hạn bước lớn nhất 100ms để tránh nổ số nếu cửa sổ bị ngủ lâu.
        let mut remaining_s = (elapsed_ms.min(100) as f32) * 0.001;
        let max_substep = 0.004_f32; // 250Hz internal physics sub-step -> ổn định ở mọi FPS!
        let mass = self.config.mass.max(0.01);
        let prev = self.value;

        while remaining_s > 0.0 {
            let dt = remaining_s.min(max_substep);
            remaining_s -= dt;

            let force = -self.config.stiffness * (self.value - self.target)
                - self.config.damping * self.velocity;
            let accel = force / mass;
            self.velocity += accel * dt;
            self.value += self.velocity * dt;
        }

        if (self.value - self.target).abs() <= self.config.position_epsilon
            && self.velocity.abs() <= self.config.velocity_epsilon
        {
            self.value = self.target;
            self.velocity = 0.0;
            self.settled = true;
        }

        (self.value - prev).abs() > f32::EPSILON || self.settled
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tween_interpolates_and_retargets_smoothly() {
        let mut tw = Tween::new(0.0, 100.0, Timestamp(100), 200, Easing::EaseOut);
        assert_eq!(tw.value(Timestamp(100)), 0.0);
        assert!(!tw.is_finished(Timestamp(200)));
        let mid = tw.value(Timestamp(200));
        // EaseOut ở 50% phải > 50.0 (tăng nhanh ở đầu, chậm dần cuối).
        assert!(mid > 70.0 && mid < 100.0, "mid={mid}");
        assert_eq!(tw.value(Timestamp(300)), 100.0);
        assert!(tw.is_finished(Timestamp(300)));

        // Retarget mượt từ vị trí giữa chừng
        tw.retarget(0.0, Timestamp(200), 100);
        assert!((tw.value(Timestamp(200)) - mid).abs() < 1e-4);
        assert_eq!(tw.value(Timestamp(300)), 0.0);
    }

    #[test]
    fn cubic_bezier_endpoints_and_monotonicity() {
        let ease = Easing::CubicBezier(0.25, 0.1, 0.25, 1.0);
        assert_eq!(ease.sample(0.0), 0.0);
        assert_eq!(ease.sample(1.0), 1.0);
        let a = ease.sample(0.25);
        let b = ease.sample(0.5);
        let c = ease.sample(0.75);
        assert!(0.0 < a && a < b && b < c && c < 1.0);
    }

    #[test]
    fn spring_converges_deterministically_and_settles() {
        let mut s = Spring::new(0.0, SpringConfig::snappy(), Timestamp(0));
        assert!(s.is_settled());
        assert!(!s.step_to(Timestamp(16)));

        s.set_target(100.0, Timestamp(16));
        assert!(!s.is_settled());

        // Mô phỏng 120 FPS (~8ms / frame) trong tối đa 1.5 giây
        let mut t = 16u64;
        for _ in 0..200 {
            t += 8;
            s.step_to(Timestamp(t));
            if s.is_settled() {
                break;
            }
        }
        assert!(s.is_settled(), "Lò xo phải tự dừng gọn sau < 1.5s");
        assert_eq!(s.value(), 100.0);
        assert_eq!(s.velocity(), 0.0);
    }

    #[test]
    fn tween_and_spring_respect_prefers_reduced_motion() {
        use crate::{ColorScheme, ContrastPreference, MotionPreference};

        let reduced = UserPreferences::new(
            ColorScheme::Dark,
            ContrastPreference::NoPreference,
            MotionPreference::Reduce,
        );
        let normal = UserPreferences::default();

        // Tween::new_with_prefs -> snap ngay 0ms khi reduced motion.
        let mut tw =
            Tween::new_with_prefs(0.0, 100.0, Timestamp(10), 250, Easing::EaseOut, reduced);
        assert!(tw.is_finished(Timestamp(10)));
        assert_eq!(tw.value(Timestamp(10)), 100.0);

        // Retarget với normal -> chạy mượt trong 200ms; retarget với reduced -> chốt ngay ở t=50.
        tw.retarget_with_prefs(0.0, Timestamp(20), 200, normal);
        assert!(!tw.is_finished(Timestamp(50)));
        tw.retarget_with_prefs(50.0, Timestamp(50), 200, reduced);
        assert!(tw.is_finished(Timestamp(50)));
        assert_eq!(tw.value(Timestamp(50)), 50.0);

        // Spring với reduced_motion -> set_target snap tức thì, không tốn vòng vẽ.
        let mut s =
            Spring::new(0.0, SpringConfig::bouncy(), Timestamp(0)).with_reduced_motion(true);
        assert!(s.is_reduced_motion());
        s.set_target(120.0, Timestamp(16));
        assert!(s.is_settled());
        assert_eq!(s.value(), 120.0);
        assert_eq!(s.velocity(), 0.0);

        // Tắt reduced_motion -> lò xo chạy bình thường; bật lại giữa chừng -> chốt thẳng về target!
        s.apply_preferences(normal);
        s.set_target(0.0, Timestamp(32));
        assert!(!s.is_settled());
        assert!(s.step_to(Timestamp(48)));
        assert!(!s.is_settled());

        s.apply_preferences(reduced);
        assert!(s.is_settled());
        assert_eq!(s.value(), 0.0);
        assert_eq!(s.velocity(), 0.0);

        // set_target_with_prefs đồng bộ luôn cờ và nhảy thẳng về đích.
        s.set_target_with_prefs(42.0, Timestamp(64), reduced);
        assert!(s.is_settled());
        assert_eq!(s.value(), 42.0);
    }
}
