//! Primitive `Calendar`: Lịch tháng thuần toán học (0 dependency ngày tháng bên ngoài!)
//! chọn 1 ngày (`Single`) hoặc khoảng ngày (`Range`).
//! Hỗ trợ `←/→/↑/↓`, `Home`/`End` (đầu/cuối tuần), `PageUp`/`PageDown` (chuyển tháng),
//! `Shift+PageUp`/`Shift+PageDown` (chuyển năm), và tính chuẩn năm nhuận!
//!
//! Spec: W3C WAI-ARIA APG Date Picker Dialog / Grid Pattern + React Aria Calendar

use std::{
    collections::BTreeSet,
    sync::atomic::{AtomicU64, Ordering},
};
use uicraft_behaviors::{
    Effect, InputEvent, Key, Modifiers, NodeId, PointerButton, PressBehavior, SemanticAction,
};

mod navigation;
use navigation::CalendarNavigation;
pub use navigation::{CalendarNavigationMode, CalendarNavigationPart, NAVIGATION_COLUMNS};

// The low 41 bits encode the signed year, month and day. Month zero is reserved for rows.
const DATE_ID_BITS: u32 = 41;
const DATE_ID_MASK: u64 = (1 << DATE_ID_BITS) - 1;
const CALENDAR_ID_TAG: u64 = 1 << 63;
static NEXT_CALENDAR_ID: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CalendarDate {
    pub year: i32,
    pub month: u8, // 1..=12
    pub day: u8,   // 1..=31
}

impl CalendarDate {
    pub fn new(year: i32, month: u8, day: u8) -> Self {
        let month = month.clamp(1, 12);
        let max_d = days_in_month(year, month);
        Self {
            year,
            month,
            day: day.clamp(1, max_d),
        }
    }

    /// Encode a date as `YYYYMMDD`. Use [`Calendar::day_id`] for an interactive day cell.
    pub fn to_node_id(self) -> NodeId {
        let code = (self.year.max(0) as u64) * 10_000 + (self.month as u64) * 100 + self.day as u64;
        NodeId(code)
    }

    /// Decode a date-only ID made by [`CalendarDate::to_node_id`].
    pub fn from_node_id(id: NodeId) -> Option<Self> {
        let y = (id.0 / 10_000) as i32;
        let m = ((id.0 / 100) % 100) as u8;
        let d = (id.0 % 100) as u8;
        if (1..=12).contains(&m) && (1..=days_in_month(y, m)).contains(&d) {
            Some(Self {
                year: y,
                month: m,
                day: d,
            })
        } else {
            None
        }
    }

    /// Thứ trong tuần: 0 = Chủ nhật .. 6 = Thứ 7 (công thức Sakamoto).
    pub fn weekday(self) -> u8 {
        const T: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
        let mut y = self.year;
        if self.month < 3 {
            y -= 1;
        }
        ((y + y / 4 - y / 100 + y / 400 + T[(self.month - 1) as usize] + self.day as i32)
            .rem_euclid(7)) as u8
    }

    pub fn add_months(self, delta: i32) -> Self {
        let total = self.year * 12 + (self.month as i32 - 1) + delta;
        let year = total.div_euclid(12);
        let month = (total.rem_euclid(12) + 1) as u8;
        Self::new(year, month, self.day)
    }

    pub fn add_days(self, delta: i32) -> Self {
        let mut y = self.year;
        let mut m = self.month;
        let mut d = self.day as i32 + delta;

        while d > days_in_month(y, m) as i32 {
            d -= days_in_month(y, m) as i32;
            if m == 12 {
                m = 1;
                y += 1;
            } else {
                m += 1;
            }
        }
        while d < 1 {
            if m == 1 {
                m = 12;
                y -= 1;
            } else {
                m -= 1;
            }
            d += days_in_month(y, m) as i32;
        }

        Self {
            year: y,
            month: m,
            day: d as u8,
        }
    }

    pub const fn month_name(month: u8) -> &'static str {
        match month {
            1 => "January",
            2 => "February",
            3 => "March",
            4 => "April",
            5 => "May",
            6 => "June",
            7 => "July",
            8 => "August",
            9 => "September",
            10 => "October",
            11 => "November",
            12 => "December",
            _ => "",
        }
    }

    pub const fn weekday_name(weekday: u8) -> &'static str {
        match weekday {
            0 => "Sunday",
            1 => "Monday",
            2 => "Tuesday",
            3 => "Wednesday",
            4 => "Thursday",
            5 => "Friday",
            6 => "Saturday",
            _ => "",
        }
    }

    pub const fn weekday_short(weekday: u8) -> &'static str {
        match weekday {
            0 => "Su",
            1 => "Mo",
            2 => "Tu",
            3 => "We",
            4 => "Th",
            5 => "Fr",
            6 => "Sa",
            _ => "",
        }
    }

    pub fn format_iso(self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }

    /// Signed difference in days, using the proleptic Gregorian calendar.
    pub fn days_until(self, end: Self) -> i64 {
        fn ordinal(date: CalendarDate) -> i64 {
            let march_based_year = i64::from(date.year) - i64::from(date.month < 3);
            let era = march_based_year.div_euclid(400);
            let year = march_based_year.rem_euclid(400);
            let month = (i64::from(date.month) + 9) % 12;
            let day = (153 * month + 2) / 5 + i64::from(date.day) - 1;
            era * 146_097 + 365 * year + year / 4 - year / 100 + day
        }
        ordinal(end) - ordinal(self)
    }

    pub fn accessible_label(self) -> String {
        format!(
            "{}, {} {}, {}",
            Self::weekday_name(self.weekday()),
            Self::month_name(self.month),
            self.day,
            self.year
        )
    }
}

pub fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}

pub fn days_in_month(year: i32, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(year) {
                29
            } else {
                28
            }
        }
        _ => 30,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalendarSelectionMode {
    Single,
    Range,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalendarSelectionError {
    OutsideBounds,
    UnavailableDate(CalendarDate),
    RangeTooShort(u32),
    RangeTooLong(u32),
}

/// Date labels and week order for an application's locale. Weekday arrays start on Sunday.
#[derive(Debug, Clone, Copy)]
pub struct CalendarLocale {
    pub first_weekday: u8,
    pub month_names: [&'static str; 12],
    pub weekday_names: [&'static str; 7],
    pub weekday_abbreviations: [&'static str; 7],
    pub format_month_year: fn(i32, &str) -> String,
    pub format_day: fn(CalendarDate, &str, &str) -> String,
    pub format_error: fn(CalendarSelectionError) -> String,
    pub previous_month: &'static str,
    pub next_month: &'static str,
    pub today: &'static str,
    pub unavailable: &'static str,
    pub keyboard_hint: &'static str,
    pub keyboard_help: &'static str,
}

impl CalendarLocale {
    pub const EN_US: Self = Self {
        first_weekday: 0,
        month_names: [
            "January",
            "February",
            "March",
            "April",
            "May",
            "June",
            "July",
            "August",
            "September",
            "October",
            "November",
            "December",
        ],
        weekday_names: [
            "Sunday",
            "Monday",
            "Tuesday",
            "Wednesday",
            "Thursday",
            "Friday",
            "Saturday",
        ],
        weekday_abbreviations: ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"],
        format_month_year: |year, month| format!("{month} {year}"),
        format_day: |date, weekday, month| {
            format!("{weekday}, {month} {}, {}", date.day, date.year)
        },
        format_error: |error| match error {
            CalendarSelectionError::OutsideBounds => "Date is outside the allowed range.".into(),
            CalendarSelectionError::UnavailableDate(date) => {
                format!("{} is unavailable.", date.accessible_label())
            }
            CalendarSelectionError::RangeTooShort(days) => format!("Choose at least {days} days."),
            CalendarSelectionError::RangeTooLong(days) => format!("Choose at most {days} days."),
        },
        previous_month: "Previous month",
        next_month: "Next month",
        today: "Today",
        unavailable: "Unavailable",
        keyboard_hint: "Arrows move. Page Up/Down change month. Enter selects.",
        keyboard_help: "Arrow keys move by day or week. Page Up and Page Down change month. Hold Shift to change year. Press Enter or Space to select.",
    };

    pub const VI_VN: Self = Self {
        first_weekday: 1,
        month_names: [
            "tháng 1",
            "tháng 2",
            "tháng 3",
            "tháng 4",
            "tháng 5",
            "tháng 6",
            "tháng 7",
            "tháng 8",
            "tháng 9",
            "tháng 10",
            "tháng 11",
            "tháng 12",
        ],
        weekday_names: [
            "Chủ nhật",
            "Thứ Hai",
            "Thứ Ba",
            "Thứ Tư",
            "Thứ Năm",
            "Thứ Sáu",
            "Thứ Bảy",
        ],
        weekday_abbreviations: ["CN", "T2", "T3", "T4", "T5", "T6", "T7"],
        format_month_year: |year, month| format!("{month} năm {year}"),
        format_day: |date, weekday, month| {
            format!("{weekday}, ngày {} {month} năm {}", date.day, date.year)
        },
        format_error: |error| match error {
            CalendarSelectionError::OutsideBounds => "Ngày nằm ngoài khoảng cho phép.".into(),
            CalendarSelectionError::UnavailableDate(date) => format!(
                "Ngày {}/{}/{} không khả dụng.",
                date.day, date.month, date.year
            ),
            CalendarSelectionError::RangeTooShort(days) => format!("Chọn ít nhất {days} ngày."),
            CalendarSelectionError::RangeTooLong(days) => format!("Chọn tối đa {days} ngày."),
        },
        previous_month: "Tháng trước",
        next_month: "Tháng sau",
        today: "Hôm nay",
        unavailable: "Không khả dụng",
        keyboard_hint: "Mũi tên di chuyển. Page Up/Down đổi tháng. Enter chọn.",
        keyboard_help: "Dùng mũi tên để di chuyển theo ngày hoặc tuần. Page Up và Page Down đổi tháng. Giữ Shift để đổi năm. Nhấn Enter hoặc Space để chọn.",
    };
}

/// A month grid with its own day and row IDs. Construct a new calendar for each mounted grid.
/// Cloning preserves the identity of the original calendar.
#[derive(Debug, Clone)]
pub struct Calendar {
    id_prefix: u64,
    viewed_year: i32,
    viewed_month: u8,
    focused_date: CalendarDate,
    mode: CalendarSelectionMode,
    selected_start: Option<CalendarDate>,
    selected_end: Option<CalendarDate>,
    min_date: Option<CalendarDate>,
    max_date: Option<CalendarDate>,
    unavailable_dates: BTreeSet<CalendarDate>,
    min_range_days: u32,
    max_range_days: Option<u32>,
    selection_error: Option<CalendarSelectionError>,
    locale: CalendarLocale,
    today: Option<CalendarDate>,
    grid_focused: bool,
    press: PressBehavior,
    navigation: Option<CalendarNavigation>,
}

impl Calendar {
    pub fn new(initial_date: CalendarDate, mode: CalendarSelectionMode) -> Self {
        let instance = NEXT_CALENDAR_ID.fetch_add(1, Ordering::Relaxed);
        assert!(
            instance < CALENDAR_ID_TAG >> DATE_ID_BITS,
            "Calendar node IDs exhausted"
        );
        Self {
            id_prefix: CALENDAR_ID_TAG | (instance << DATE_ID_BITS),
            viewed_year: initial_date.year,
            viewed_month: initial_date.month,
            focused_date: initial_date,
            mode,
            selected_start: Some(initial_date),
            selected_end: None,
            min_date: None,
            max_date: None,
            unavailable_dates: BTreeSet::new(),
            min_range_days: 1,
            max_range_days: None,
            selection_error: None,
            locale: CalendarLocale::EN_US,
            today: None,
            grid_focused: false,
            press: PressBehavior::new(),
            navigation: None,
        }
    }

    pub fn with_min_date(mut self, min: CalendarDate) -> Self {
        self.min_date = Some(min);
        self.sync_bounds();
        self
    }

    pub fn with_max_date(mut self, max: CalendarDate) -> Self {
        self.max_date = Some(max);
        self.sync_bounds();
        self
    }

    pub const fn with_today(mut self, today: CalendarDate) -> Self {
        self.today = Some(today);
        self
    }

    pub fn with_locale(mut self, locale: CalendarLocale) -> Self {
        self.set_locale(locale);
        self
    }

    pub fn set_locale(&mut self, mut locale: CalendarLocale) {
        locale.first_weekday %= 7;
        self.locale = locale;
    }

    pub const fn locale(&self) -> &CalendarLocale {
        &self.locale
    }

    pub fn with_unavailable_dates(mut self, dates: impl IntoIterator<Item = CalendarDate>) -> Self {
        self.unavailable_dates = dates.into_iter().collect();
        self.sync_bounds();
        self
    }

    /// Set the inclusive number of days allowed in a completed range.
    pub fn with_range_length(mut self, min: u32, max: Option<u32>) -> Self {
        self.min_range_days = min.max(1);
        self.max_range_days = max.map(|max| max.max(self.min_range_days));
        self.sync_bounds();
        self
    }

    pub fn is_date_unavailable(&self, date: CalendarDate) -> bool {
        self.unavailable_dates.contains(&date)
    }

    pub const fn selection_error(&self) -> Option<CalendarSelectionError> {
        self.selection_error
    }

    pub fn selection_error_label(&self) -> Option<String> {
        self.selection_error.map(self.locale.format_error)
    }

    pub fn day_label(&self, date: CalendarDate) -> String {
        (self.locale.format_day)(
            date,
            self.locale.weekday_names[usize::from(date.weekday())],
            self.locale.month_names[usize::from(date.month - 1)],
        )
    }

    pub fn column_for_date(&self, date: CalendarDate) -> usize {
        usize::from((date.weekday() + 7 - self.locale.first_weekday) % 7)
    }

    pub fn weekday_for_column(&self, column: usize) -> usize {
        (usize::from(self.locale.first_weekday) + column % 7) % 7
    }

    pub const fn min_date(&self) -> Option<CalendarDate> {
        self.min_date
    }

    pub const fn max_date(&self) -> Option<CalendarDate> {
        self.max_date
    }

    pub const fn today(&self) -> Option<CalendarDate> {
        self.today
    }

    pub const fn mode(&self) -> CalendarSelectionMode {
        self.mode
    }

    pub fn viewed_month(&self) -> (i32, u8) {
        (self.viewed_year, self.viewed_month)
    }

    pub fn focused_date(&self) -> CalendarDate {
        self.focused_date
    }

    pub fn is_date_disabled(&self, date: CalendarDate) -> bool {
        self.min_date.is_some_and(|min| date < min) || self.max_date.is_some_and(|max| date > max)
    }

    pub const fn is_grid_focused(&self) -> bool {
        self.grid_focused
    }

    pub fn focus_stop(&self) -> NodeId {
        self.day_id(self.focused_date)
    }

    /// Return the ID for this calendar's cell representing the given date.
    pub fn day_id(&self, date: CalendarDate) -> NodeId {
        NodeId(
            self.id_prefix
                | (u64::from(date.year as u32) << 9)
                | (u64::from(date.month) << 5)
                | u64::from(date.day),
        )
    }

    /// The heading row has index zero. Positive indices identify the week's row.
    pub fn row_id(&self, index: usize) -> NodeId {
        assert!(index <= 6, "calendar row index out of bounds");
        NodeId(self.id_prefix | index as u64)
    }

    pub fn help_id(&self) -> NodeId {
        NodeId(self.id_prefix | 7)
    }

    /// Decode a cell ID owned by this calendar and present in its current month.
    pub fn date_for_node(&self, id: NodeId) -> Option<CalendarDate> {
        if id.0 & !DATE_ID_MASK != self.id_prefix {
            return None;
        }
        let year = ((id.0 & DATE_ID_MASK) >> 9) as u32 as i32;
        let month = ((id.0 >> 5) & 0xf) as u8;
        let day = (id.0 & 0x1f) as u8;
        (year == self.viewed_year
            && month == self.viewed_month
            && (1..=days_in_month(year, month)).contains(&day))
        .then_some(CalendarDate { year, month, day })
    }

    pub fn is_pressed(&self) -> bool {
        self.press.pressed().is_some()
    }

    pub fn is_day_pressed(&self, date: CalendarDate) -> bool {
        self.press.is_pressed(self.day_id(date))
    }

    pub fn month_year_label(&self) -> String {
        (self.locale.format_month_year)(
            self.viewed_year,
            self.locale.month_names[usize::from(self.viewed_month - 1)],
        )
    }

    pub fn can_prev_month(&self) -> bool {
        if let (Some(min), Some(max)) = (self.min_date, self.max_date)
            && min > max
        {
            return false;
        }
        let first_of_month = CalendarDate::new(self.viewed_year, self.viewed_month, 1);
        self.min_date.is_none_or(|min| first_of_month > min)
    }

    pub fn can_next_month(&self) -> bool {
        if let (Some(min), Some(max)) = (self.min_date, self.max_date)
            && min > max
        {
            return false;
        }
        let last_of_month = CalendarDate::new(
            self.viewed_year,
            self.viewed_month,
            days_in_month(self.viewed_year, self.viewed_month),
        );
        self.max_date.is_none_or(|max| last_of_month < max)
    }

    pub fn contains_date_id(&self, id: NodeId) -> bool {
        self.date_for_node(id).is_some()
    }

    pub fn is_range_endpoint(&self, date: CalendarDate) -> bool {
        self.selected_range()
            .is_some_and(|(s, e)| date == s || date == e)
    }

    pub fn selected_range(&self) -> Option<(CalendarDate, CalendarDate)> {
        let start = self.selected_start?;
        let end = self.selected_end.unwrap_or(start);
        Some(if start <= end {
            (start, end)
        } else {
            (end, start)
        })
    }

    pub fn clear_selection(&mut self) {
        self.selected_start = None;
        self.selected_end = None;
        self.selection_error = None;
    }

    pub(crate) fn restore_range(&mut self, range: Option<(CalendarDate, CalendarDate)>) {
        let range = range.filter(|&(start, end)| self.validate_range(start, end).is_ok());
        self.selected_start = range.map(|(start, _)| start);
        self.selected_end = range.map(|(_, end)| end);
        self.selection_error = None;
    }

    pub(crate) fn clear_selection_error(&mut self) {
        self.selection_error = None;
    }

    pub fn validate_range(
        &self,
        start: CalendarDate,
        end: CalendarDate,
    ) -> Result<(), CalendarSelectionError> {
        let (start, end) = (start.min(end), start.max(end));
        if self.is_date_disabled(start) || self.is_date_disabled(end) {
            return Err(CalendarSelectionError::OutsideBounds);
        }
        if let Some(&date) = self.unavailable_dates.range(start..=end).next() {
            return Err(CalendarSelectionError::UnavailableDate(date));
        }
        let days = start.days_until(end) + 1;
        if days < i64::from(self.min_range_days) {
            return Err(CalendarSelectionError::RangeTooShort(self.min_range_days));
        }
        if let Some(max) = self.max_range_days
            && days > i64::from(max)
        {
            return Err(CalendarSelectionError::RangeTooLong(max));
        }
        Ok(())
    }

    fn reject_selection(&mut self, error: CalendarSelectionError) -> Vec<Effect> {
        self.selection_error = Some(error);
        vec![Effect::RequestRedraw]
    }

    pub(crate) fn set_selected_range(
        &mut self,
        start: CalendarDate,
        end: CalendarDate,
    ) -> Vec<Effect> {
        let (s, e) = if start <= end {
            (start, end)
        } else {
            (end, start)
        };
        if let Err(error) = self.validate_range(s, e) {
            return self.reject_selection(error);
        }
        self.selection_error = None;
        self.selected_start = Some(s);
        self.selected_end = Some(e);
        let mut effects = self.focus_date(s);
        let ids = if s != e {
            vec![self.day_id(s), self.day_id(e)]
        } else {
            vec![self.day_id(s)]
        };
        effects.push(Effect::SelectionChanged(ids));
        effects.push(Effect::RequestRedraw);
        effects
    }

    pub fn is_date_selected(&self, date: CalendarDate) -> bool {
        self.selected_range()
            .is_some_and(|(s, e)| date >= s && date <= e)
    }

    /// Trả các ô của tháng đang xem để Adapter vẽ lưới 7 cột.
    pub fn month_cells(&self) -> Vec<(CalendarDate, usize, usize)> {
        let first_wd =
            self.column_for_date(CalendarDate::new(self.viewed_year, self.viewed_month, 1));
        let days = days_in_month(self.viewed_year, self.viewed_month);
        (1..=days)
            .map(|d| {
                let offset = first_wd + (d as usize - 1);
                (
                    CalendarDate::new(self.viewed_year, self.viewed_month, d),
                    offset / 7,
                    offset % 7,
                )
            })
            .collect()
    }

    pub fn week_count(&self) -> usize {
        let first = CalendarDate::new(self.viewed_year, self.viewed_month, 1);
        (self.column_for_date(first) + usize::from(days_in_month(first.year, first.month)))
            .div_ceil(7)
    }

    /// Navigate to today without selecting it.
    pub fn go_to_today(&mut self) -> Vec<Effect> {
        match self.today.filter(|&today| !self.is_date_disabled(today)) {
            Some(today) => {
                self.grid_focused = true;
                self.focus_date(today)
            }
            None => Vec::new(),
        }
    }

    /// Navigate to a month, retaining the day-of-month when possible.
    pub fn show_month(&mut self, year: i32, month: u8) -> Vec<Effect> {
        let Some(target) =
            self.clamp_to_bounds(CalendarDate::new(year, month, self.focused_date.day))
        else {
            return Vec::new();
        };
        if self.grid_focused {
            self.focus_date(target)
        } else {
            self.update_view(target);
            vec![Effect::RequestRedraw]
        }
    }

    pub fn prev_month(&mut self) -> Vec<Effect> {
        if !self.can_prev_month() {
            return Vec::new();
        }
        self.shift_month(-1)
    }

    pub fn next_month(&mut self) -> Vec<Effect> {
        if !self.can_next_month() {
            return Vec::new();
        }
        self.shift_month(1)
    }

    pub fn set_grid_focused(&mut self, focused: bool) -> Vec<Effect> {
        if focused && self.is_date_disabled(self.focused_date) {
            return Vec::new();
        }
        if self.grid_focused == focused {
            return if focused {
                Vec::new()
            } else {
                self.press.cancel()
            };
        }
        self.grid_focused = focused;
        if focused {
            vec![Effect::SetFocus(self.focus_stop()), Effect::RequestRedraw]
        } else {
            let mut effects = self.press.cancel();
            effects.push(Effect::ClearFocus);
            if !effects.contains(&Effect::RequestRedraw) {
                effects.push(Effect::RequestRedraw);
            }
            effects
        }
    }

    pub fn set_focused_date(&mut self, date: CalendarDate) -> Vec<Effect> {
        if self.is_date_disabled(date) {
            return Vec::new();
        }
        if self.focused_date == date
            && self.viewed_year == date.year
            && self.viewed_month == date.month
        {
            return Vec::new();
        }
        self.focus_date(date)
    }

    fn clamp_to_bounds(&self, mut date: CalendarDate) -> Option<CalendarDate> {
        if let (Some(min), Some(max)) = (self.min_date, self.max_date)
            && min > max
        {
            return None;
        }
        if let Some(min) = self.min_date
            && date < min
        {
            date = min;
        }
        if let Some(max) = self.max_date
            && date > max
        {
            date = max;
        }
        Some(date)
    }

    fn sync_bounds(&mut self) {
        if let Some(clamped) = self.clamp_to_bounds(self.focused_date) {
            self.focused_date = clamped;
            self.viewed_year = clamped.year;
            self.viewed_month = clamped.month;
        }
        if let Some(start) = self.selected_start {
            let invalid = match self.selected_end {
                Some(end) => self.validate_range(start, end).is_err(),
                None => self.is_date_disabled(start) || self.is_date_unavailable(start),
            };
            if invalid {
                self.clear_selection();
            }
        }
        let _ = self.press.cancel();
    }

    fn shift_month(&mut self, delta: i32) -> Vec<Effect> {
        let Some(target) = self.clamp_to_bounds(self.focused_date.add_months(delta)) else {
            return Vec::new();
        };
        if self.grid_focused {
            self.focus_date(target)
        } else {
            self.update_view(target);
            vec![Effect::RequestRedraw]
        }
    }

    fn update_view(&mut self, date: CalendarDate) {
        self.viewed_year = date.year;
        self.viewed_month = date.month;
        self.focused_date = date;
    }

    fn focus_date(&mut self, date: CalendarDate) -> Vec<Effect> {
        if self.is_date_disabled(date) {
            return Vec::new();
        }
        let mut effects = if date != self.focused_date {
            self.press.cancel()
        } else {
            Vec::new()
        };
        self.update_view(date);
        effects.push(Effect::SetFocus(self.focus_stop()));
        if !effects.contains(&Effect::RequestRedraw) {
            effects.push(Effect::RequestRedraw);
        }
        effects
    }

    fn select_date(&mut self, date: CalendarDate) -> Vec<Effect> {
        if self.is_date_disabled(date) {
            return Vec::new();
        }
        if self.is_date_unavailable(date) {
            return self.reject_selection(CalendarSelectionError::UnavailableDate(date));
        }
        if self.mode == CalendarSelectionMode::Range
            && let (Some(start), None) = (self.selected_start, self.selected_end)
            && let Err(error) = self.validate_range(start, date)
        {
            return self.reject_selection(error);
        }
        self.selection_error = None;
        match self.mode {
            CalendarSelectionMode::Single => {
                self.selected_start = Some(date);
                self.selected_end = None;
            }
            CalendarSelectionMode::Range => match (self.selected_start, self.selected_end) {
                (Some(_), None) => {
                    self.selected_end = Some(date);
                }
                _ => {
                    self.selected_start = Some(date);
                    self.selected_end = None;
                }
            },
        }

        let ids = match self.selected_range() {
            Some((s, e)) if s != e => vec![self.day_id(s), self.day_id(e)],
            Some((s, _)) => vec![self.day_id(s)],
            None => Vec::new(),
        };
        vec![Effect::SelectionChanged(ids), Effect::RequestRedraw]
    }

    pub fn handle_event(&mut self, event: &InputEvent) -> Vec<Effect> {
        if let Some(effects) = self.handle_navigation_event(event) {
            return effects;
        }
        match event {
            InputEvent::PointerDown { button, target, .. } if *button == PointerButton::Primary => {
                let Some(date) = target
                    .and_then(|id| self.date_for_node(id))
                    .filter(|date| !self.is_date_disabled(*date))
                else {
                    return self.press.cancel();
                };
                self.grid_focused = true;
                let mut effects = self.focus_date(date);
                self.press.pointer_down_into(*button, *target, &mut effects);
                effects
            }
            InputEvent::PointerUp { button, target, .. } => {
                let mut effects = self.press.pointer_up(*button, *target);
                if let Some(id) = target
                    && effects.contains(&Effect::Activated(*id))
                    && let Some(date) = self.date_for_node(*id)
                {
                    effects.extend(self.select_date(date));
                }
                effects
            }
            InputEvent::WindowFocused(false) => self.press.cancel(),
            InputEvent::SemanticAction { target, action } => {
                let Some(date) = self.date_for_node(*target) else {
                    return Vec::new();
                };
                if self.is_date_disabled(date) {
                    return Vec::new();
                }
                match action {
                    SemanticAction::Focus => {
                        self.grid_focused = true;
                        self.focus_date(date)
                    }
                    SemanticAction::Click => {
                        self.grid_focused = true;
                        let mut effects = self.focus_date(date);
                        self.press.cancel_into(&mut effects);
                        effects.extend(self.select_date(date));
                        effects
                    }
                    _ => Vec::new(),
                }
            }
            InputEvent::KeyDown {
                key,
                repeat,
                modifiers:
                    Modifiers {
                        shift,
                        ctrl,
                        alt,
                        meta,
                    },
            } if !ctrl && !alt && !meta => {
                let raw_target = match key {
                    Key::Escape => return self.press.cancel(),
                    Key::ArrowRight => self.focused_date.add_days(1),
                    Key::ArrowLeft => self.focused_date.add_days(-1),
                    Key::ArrowDown => self.focused_date.add_days(7),
                    Key::ArrowUp => self.focused_date.add_days(-7),
                    Key::Home => {
                        let wd = self.column_for_date(self.focused_date) as i32;
                        self.focused_date.add_days(-wd)
                    }
                    Key::End => {
                        let wd = self.column_for_date(self.focused_date) as i32;
                        self.focused_date.add_days(6 - wd)
                    }
                    Key::PageDown => {
                        let delta = if *shift { 12 } else { 1 };
                        self.focused_date.add_months(delta)
                    }
                    Key::PageUp => {
                        let delta = if *shift { -12 } else { -1 };
                        self.focused_date.add_months(delta)
                    }
                    Key::Enter | Key::Space if !repeat => {
                        let mut effects = self.press.cancel();
                        effects.extend(self.select_date(self.focused_date));
                        return effects;
                    }
                    _ => return Vec::new(),
                };
                let Some(target) = self.clamp_to_bounds(raw_target) else {
                    return Vec::new();
                };
                if target == self.focused_date {
                    return Vec::new();
                }
                self.focus_date(target)
            }
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uicraft_behaviors::{Rect, Role, SemanticsNode, SemanticsTree, audit_semantics_tree};

    fn key_down(key: Key, modifiers: Modifiers) -> InputEvent {
        InputEvent::KeyDown {
            key,
            repeat: false,
            modifiers,
        }
    }

    #[test]
    fn handles_leap_year_month_crossing_and_range_selection() {
        // 2024 là năm nhuận -> tháng 2 có 29 ngày!
        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(days_in_month(2025, 2), 28);

        let mut cal = Calendar::new(CalendarDate::new(2024, 2, 28), CalendarSelectionMode::Range);

        let key = |c: &mut Calendar, k: Key, shift: bool| {
            c.handle_event(&InputEvent::KeyDown {
                key: k,
                repeat: false,
                modifiers: Modifiers {
                    shift,
                    ..Default::default()
                },
            });
        };

        // 28/02 -> 29/02 -> 01/03/2024!
        key(&mut cal, Key::ArrowRight, false);
        assert_eq!(cal.focused_date(), CalendarDate::new(2024, 2, 29));
        key(&mut cal, Key::ArrowRight, false);
        assert_eq!(cal.focused_date(), CalendarDate::new(2024, 3, 1));
        assert_eq!(cal.viewed_month(), (2024, 3));

        // Chọn ngày kết thúc của Range -> từ 28/02 đến 01/03 đều được chọn.
        key(&mut cal, Key::Enter, false);
        assert!(cal.is_date_selected(CalendarDate::new(2024, 2, 29)));

        // Shift+PageDown nhảy tới 01/03/2025.
        key(&mut cal, Key::PageDown, true);
        assert_eq!(cal.focused_date(), CalendarDate::new(2025, 3, 1));
    }

    #[test]
    fn vietnamese_locale_reorders_the_grid_and_home_end_use_that_order() {
        let nov1 = CalendarDate::new(2026, 11, 1);
        let nov4 = nov1.add_days(3);
        let mut calendar = Calendar::new(nov4, CalendarSelectionMode::Single)
            .with_locale(CalendarLocale::VI_VN)
            .with_today(nov1);
        assert_eq!(calendar.month_year_label(), "tháng 11 năm 2026");
        assert_eq!(calendar.weekday_for_column(0), 1);
        assert_eq!(calendar.month_cells()[0], (nov1, 0, 6));
        assert_eq!(calendar.day_label(nov4), "Thứ Tư, ngày 4 tháng 11 năm 2026");
        calendar.handle_event(&key_down(Key::Home, Modifiers::default()));
        assert_eq!(calendar.focused_date(), nov1.add_days(1));
        calendar.handle_event(&key_down(Key::End, Modifiers::default()));
        assert_eq!(calendar.focused_date(), nov1.add_days(7));
        calendar.show_month(2028, 2);
        assert_eq!(calendar.viewed_month(), (2028, 2));
        calendar.go_to_today();
        assert_eq!(calendar.focused_date(), nov1);
        assert_eq!(calendar.selected_range(), Some((nov4, nov4)));
        assert_eq!(
            CalendarDate::new(2028, 2, 28).days_until(CalendarDate::new(2028, 3, 1)),
            2
        );
    }

    #[test]
    fn unavailable_days_are_explorable_and_range_lengths_are_inclusive() {
        let start = CalendarDate::new(2026, 11, 10);
        let blocked = start.add_days(8);
        let mut calendar = Calendar::new(start, CalendarSelectionMode::Range)
            .with_unavailable_dates([blocked])
            .with_range_length(2, Some(4));
        assert_eq!(
            calendar.validate_range(start, start),
            Err(CalendarSelectionError::RangeTooShort(2))
        );
        assert!(calendar.validate_range(start.add_days(3), start).is_ok());
        assert_eq!(
            calendar.validate_range(start, start.add_days(4)),
            Err(CalendarSelectionError::RangeTooLong(4))
        );
        assert_eq!(
            calendar.validate_range(start, blocked),
            Err(CalendarSelectionError::UnavailableDate(blocked))
        );
        calendar.set_focused_date(blocked.add_days(-1));
        calendar.handle_event(&key_down(Key::ArrowRight, Modifiers::default()));
        assert_eq!(calendar.focused_date(), blocked);
        let day = calendar.day_semantics(blocked, Rect::default());
        assert!(day.disabled && day.focusable_when_disabled);
        let effects = calendar.handle_event(&key_down(Key::Enter, Modifiers::default()));
        assert!(
            !effects
                .iter()
                .any(|effect| matches!(effect, Effect::SelectionChanged(_)))
        );
        assert_eq!(
            calendar.selection_error(),
            Some(CalendarSelectionError::UnavailableDate(blocked))
        );
        assert_eq!(calendar.selected_range(), Some((start, start)));
    }

    #[test]
    fn formats_labels_weekdays_and_iso_dates() {
        let date = CalendarDate::new(2026, 11, 25);
        assert_eq!(CalendarDate::month_name(1), "January");
        assert_eq!(CalendarDate::month_name(11), "November");
        assert_eq!(CalendarDate::month_name(12), "December");
        assert_eq!(CalendarDate::weekday_name(0), "Sunday");
        assert_eq!(CalendarDate::weekday_name(3), "Wednesday");
        assert_eq!(CalendarDate::weekday_name(6), "Saturday");
        assert_eq!(CalendarDate::weekday_short(0), "Su");
        assert_eq!(CalendarDate::weekday_short(3), "We");
        assert_eq!(CalendarDate::weekday_short(6), "Sa");
        assert_eq!(date.format_iso(), "2026-11-25");
        assert_eq!(date.accessible_label(), "Wednesday, November 25, 2026");

        let cal = Calendar::new(date, CalendarSelectionMode::Single).with_today(date);
        assert_eq!(cal.month_year_label(), "November 2026");
        assert_eq!(cal.today(), Some(date));
        assert_eq!(cal.mode(), CalendarSelectionMode::Single);
        assert_eq!(cal.focus_stop(), cal.day_id(date));
        assert!(cal.contains_date_id(cal.day_id(date)));
        assert!(!cal.contains_date_id(cal.day_id(CalendarDate::new(2026, 12, 1))));
        assert!(!cal.contains_date_id(NodeId(7000)));
    }

    #[test]
    fn enforces_min_max_bounds_month_nav_and_clamps_keyboard_navigation() {
        let min = CalendarDate::new(2026, 11, 5);
        let max = CalendarDate::new(2026, 12, 20);
        let initial = CalendarDate::new(2026, 11, 25);
        let mut cal = Calendar::new(initial, CalendarSelectionMode::Single)
            .with_min_date(min)
            .with_max_date(max);

        assert_eq!(cal.min_date(), Some(min));
        assert_eq!(cal.max_date(), Some(max));
        assert!(cal.is_date_disabled(CalendarDate::new(2026, 11, 4)));
        assert!(!cal.is_date_disabled(min));
        assert!(!cal.is_date_disabled(max));
        assert!(cal.is_date_disabled(CalendarDate::new(2026, 12, 21)));

        // Nov 2026: prev month is disabled (min is Nov 5), next month is enabled (max is Dec 20)
        assert!(!cal.can_prev_month());
        assert!(cal.can_next_month());
        assert!(cal.prev_month().is_empty());
        assert_eq!(cal.viewed_month(), (2026, 11));

        // Clicking a disabled date does not move focus or change selection
        assert!(
            cal.handle_event(&InputEvent::PointerDown {
                position: Default::default(),
                button: PointerButton::Primary,
                target: Some(cal.day_id(CalendarDate::new(2026, 11, 1))),
            })
            .is_empty()
        );
        assert_eq!(cal.focused_date(), initial);
        assert_eq!(cal.selected_range(), Some((initial, initial)));

        // Home/End stay within current week & clamp against bounds
        cal.handle_event(&key_down(Key::Home, Modifiers::default()));
        assert_eq!(cal.focused_date(), CalendarDate::new(2026, 11, 22)); // Sunday
        cal.handle_event(&key_down(Key::End, Modifiers::default()));
        assert_eq!(cal.focused_date(), CalendarDate::new(2026, 11, 28)); // Saturday

        // Move up near min_date and verify Home / ArrowLeft clamp to min_date
        assert!(
            !cal.set_focused_date(CalendarDate::new(2026, 11, 7))
                .is_empty()
        );
        cal.handle_event(&key_down(Key::Home, Modifiers::default()));
        assert_eq!(cal.focused_date(), min);
        assert!(
            cal.handle_event(&key_down(Key::ArrowLeft, Modifiers::default()))
                .is_empty()
        );
        assert_eq!(cal.focused_date(), min);

        // PageDown / Shift+PageDown clamp at max_date and update month nav availability
        cal.set_focused_date(initial);
        let eff = cal.handle_event(&key_down(Key::PageDown, Modifiers::default()));
        assert!(eff.contains(&Effect::SetFocus(cal.day_id(max))));
        assert_eq!(cal.viewed_month(), (2026, 12));
        assert_eq!(cal.focused_date(), max);
        assert!(cal.can_prev_month());
        assert!(!cal.can_next_month());
        assert!(cal.next_month().is_empty());

        // Shift+PageUp clamps back to min_date in November
        cal.handle_event(&key_down(
            Key::PageUp,
            Modifiers {
                shift: true,
                ..Default::default()
            },
        ));
        assert_eq!(cal.viewed_month(), (2026, 11));
        assert_eq!(cal.focused_date(), min);

        // next_month() / prev_month() track grid_focused when emitting SetFocus
        let off_grid_eff = cal.next_month();
        assert!(!cal.is_grid_focused());
        assert!(off_grid_eff.contains(&Effect::RequestRedraw));
        assert!(
            !off_grid_eff
                .iter()
                .any(|e| matches!(e, Effect::SetFocus(_)))
        );
        assert_eq!(cal.viewed_month(), (2026, 12));
        assert_eq!(cal.focused_date(), CalendarDate::new(2026, 12, 5));

        let focus_eff = cal.set_grid_focused(true);
        assert!(cal.is_grid_focused());
        assert!(focus_eff.contains(&Effect::SetFocus(
            cal.day_id(CalendarDate::new(2026, 12, 5))
        )));
        let on_grid_eff = cal.prev_month();
        assert!(on_grid_eff.contains(&Effect::SetFocus(cal.day_id(min))));
        assert_eq!(cal.viewed_month(), (2026, 11));
    }

    #[test]
    fn guards_modifier_chords_and_handles_semantic_actions() {
        let min = CalendarDate::new(2026, 11, 5);
        let max = CalendarDate::new(2026, 11, 28);
        let initial = CalendarDate::new(2026, 11, 15);
        let mut cal = Calendar::new(initial, CalendarSelectionMode::Range)
            .with_min_date(min)
            .with_max_date(max);

        for mods in [
            Modifiers {
                ctrl: true,
                ..Default::default()
            },
            Modifiers {
                alt: true,
                ..Default::default()
            },
            Modifiers {
                meta: true,
                ..Default::default()
            },
        ] {
            for k in [
                Key::ArrowLeft,
                Key::ArrowRight,
                Key::ArrowUp,
                Key::ArrowDown,
                Key::Home,
                Key::End,
                Key::PageUp,
                Key::PageDown,
                Key::Enter,
                Key::Space,
            ] {
                assert!(
                    cal.handle_event(&key_down(k, mods)).is_empty(),
                    "chord should be ignored"
                );
            }
        }
        assert_eq!(cal.focused_date(), initial);

        // Disabled SemanticAction::{Focus, Click} are rejected
        assert!(
            cal.handle_event(&InputEvent::SemanticAction {
                target: cal.day_id(CalendarDate::new(2026, 11, 2)),
                action: SemanticAction::Focus,
            })
            .is_empty()
        );
        assert!(
            cal.handle_event(&InputEvent::SemanticAction {
                target: cal.day_id(CalendarDate::new(2026, 11, 30)),
                action: SemanticAction::Click,
            })
            .is_empty()
        );
        assert_eq!(cal.focused_date(), initial);

        // Enabled SemanticAction::{Focus, Click} focus & select range endpoints
        let d20 = CalendarDate::new(2026, 11, 20);
        let focus_eff = cal.handle_event(&InputEvent::SemanticAction {
            target: cal.day_id(d20),
            action: SemanticAction::Focus,
        });
        assert!(focus_eff.contains(&Effect::SetFocus(cal.day_id(d20))));
        assert_eq!(cal.focused_date(), d20);
        assert!(cal.is_grid_focused());
        assert_eq!(cal.selected_range(), Some((initial, initial)));

        let click_eff = cal.handle_event(&InputEvent::SemanticAction {
            target: cal.day_id(d20),
            action: SemanticAction::Click,
        });
        assert!(
            click_eff
                .iter()
                .any(|e| matches!(e, Effect::SelectionChanged(_)))
        );
        assert_eq!(cal.selected_range(), Some((initial, d20)));
        assert!(cal.is_range_endpoint(initial));
        assert!(!cal.is_range_endpoint(CalendarDate::new(2026, 11, 18)));
        assert!(cal.is_date_selected(CalendarDate::new(2026, 11, 18)));
        assert!(cal.is_range_endpoint(d20));
    }

    #[test]
    fn grid_and_day_semantics_pass_aria_audit_in_single_and_range_modes() {
        let root_id = NodeId(1);
        let heading_id = NodeId(2);
        let grid_id = NodeId(3);
        let b = Rect {
            x: 0.0,
            y: 0.0,
            width: 32.0,
            height: 32.0,
        };

        for (mode, expected_multi) in [
            (CalendarSelectionMode::Single, false),
            (CalendarSelectionMode::Range, true),
        ] {
            let mut cal = Calendar::new(CalendarDate::new(2026, 11, 10), mode)
                .with_min_date(CalendarDate::new(2026, 11, 5))
                .with_max_date(CalendarDate::new(2026, 11, 25));
            if mode == CalendarSelectionMode::Range {
                cal.set_selected_range(
                    CalendarDate::new(2026, 11, 10),
                    CalendarDate::new(2026, 11, 14),
                );
            }

            let mut tree = SemanticsTree::new(root_id).with_focus(Some(cal.focus_stop()));
            tree.push(
                SemanticsNode::new(root_id, Role::Window, "App")
                    .with_bounds(Rect {
                        x: 0.0,
                        y: 0.0,
                        width: 400.0,
                        height: 400.0,
                    })
                    .with_children([heading_id, grid_id]),
            );
            tree.push(
                SemanticsNode::new(heading_id, Role::Heading, cal.month_year_label())
                    .with_level(2)
                    .with_bounds(b),
            );
            for mut node in cal.semantics_nodes(grid_id, cal.month_year_label(), |_| b) {
                if node.id == grid_id {
                    node = node.with_labelled_by([heading_id]);
                }
                tree.push(node);
            }
            let violations = audit_semantics_tree(&tree);
            assert!(violations.is_empty(), "ARIA violations: {violations:?}");

            let grid = tree.find(grid_id).unwrap();
            assert_eq!(grid.role, Role::Grid);
            assert_eq!(grid.labelled_by, [heading_id]);
            assert_eq!(grid.multiselectable, expected_multi);
            assert_eq!(grid.children.len(), cal.week_count());
            assert!(
                grid.children
                    .iter()
                    .all(|id| tree.find(*id).unwrap().role == Role::GridRow)
            );

            let disabled_day = tree
                .find(cal.day_id(CalendarDate::new(2026, 11, 1)))
                .unwrap();
            assert_eq!(disabled_day.role, Role::GridCell);
            assert_eq!(disabled_day.label, "Sunday, November 1, 2026");
            assert!(disabled_day.disabled);
            assert_eq!(disabled_day.selected, Some(false));

            let selected_day = tree
                .find(cal.day_id(CalendarDate::new(2026, 11, 10)))
                .unwrap();
            assert_eq!(selected_day.selected, Some(true));
            assert!(!selected_day.disabled);
        }
    }
}
