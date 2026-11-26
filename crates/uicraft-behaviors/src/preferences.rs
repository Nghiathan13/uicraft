//! OS User Preferences (`ColorScheme`, `ContrastPreference`, `MotionPreference`) — 0 deps, Sans-I/O.
//!
//! Spec: W3C CSS Media Queries Level 5 (`prefers-color-scheme`, `prefers-contrast`, `prefers-reduced-motion`)
//!
//! Dùng chung giữa `uicraft-runtime` (đồng bộ `WindowEvent::ThemeChanged`), `Tween`/`Spring`
//! (tự tắt animation khi `prefers_reduced_motion`), và `TestHarness` headless.

/// Chế độ màu ưa thích của hệ điều hành (`prefers-color-scheme`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum ColorScheme {
    #[default]
    NoPreference,
    Light,
    Dark,
}

/// Chế độ tương phản ưa thích (`prefers-contrast`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum ContrastPreference {
    #[default]
    NoPreference,
    More,
    Less,
}

/// Chế độ giảm chuyển động (`prefers-reduced-motion`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum MotionPreference {
    #[default]
    NoPreference,
    Reduce,
}

/// Tập tùy chọn tiếp cận & giao diện cấp hệ điều hành.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct UserPreferences {
    pub color_scheme: ColorScheme,
    pub contrast: ContrastPreference,
    pub motion: MotionPreference,
}

impl UserPreferences {
    pub const fn new(
        color_scheme: ColorScheme,
        contrast: ContrastPreference,
        motion: MotionPreference,
    ) -> Self {
        Self {
            color_scheme,
            contrast,
            motion,
        }
    }

    #[inline]
    pub const fn prefers_dark(self) -> bool {
        matches!(self.color_scheme, ColorScheme::Dark)
    }

    #[inline]
    pub const fn prefers_light(self) -> bool {
        matches!(self.color_scheme, ColorScheme::Light)
    }

    #[inline]
    pub const fn prefers_high_contrast(self) -> bool {
        matches!(self.contrast, ContrastPreference::More)
    }

    #[inline]
    pub const fn prefers_reduced_motion(self) -> bool {
        matches!(self.motion, MotionPreference::Reduce)
    }

    /// Trả về `0` khi người dùng bật `prefers-reduced-motion`, ngược lại giữ nguyên `duration_ms`.
    #[inline]
    pub const fn effective_duration_ms(self, duration_ms: u64) -> u64 {
        if self.prefers_reduced_motion() {
            0
        } else {
            duration_ms
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reduced_motion_collapses_animation_duration_to_zero() {
        let normal = UserPreferences::new(
            ColorScheme::Dark,
            ContrastPreference::NoPreference,
            MotionPreference::NoPreference,
        );
        assert!(normal.prefers_dark());
        assert!(!normal.prefers_reduced_motion());
        assert_eq!(normal.effective_duration_ms(250), 250);

        let reduced = UserPreferences::new(
            ColorScheme::Light,
            ContrastPreference::More,
            MotionPreference::Reduce,
        );
        assert!(reduced.prefers_light());
        assert!(reduced.prefers_high_contrast());
        assert!(reduced.prefers_reduced_motion());
        assert_eq!(reduced.effective_duration_ms(250), 0);
    }
}
