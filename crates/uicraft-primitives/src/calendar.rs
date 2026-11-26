//! Primitive `Calendar`: Lịch tháng thuần toán học (0 dependency ngày tháng bên ngoài!)
//! kết hợp `GridFocus` (2D) + chọn 1 ngày (`Single`) hoặc khoảng ngày (`Range`).
//! Hỗ trợ `←/→/↑/↓`, `Home`/`End` (đầu/cuối tuần), `PageUp`/`PageDown` (chuyển tháng),
//! `Shift+PageUp`/`Shift+PageDown` (chuyển năm), và tính chuẩn năm nhuận!
//!
//! Spec: W3C WAI-ARIA APG Date Picker Dialog / Grid Pattern + React Aria Calendar

use uicraft_behaviors::{
    Effect, GridCell, GridFocus, InputEvent, Key, Modifiers, NodeId, PointerButton,
};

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

    /// Mã hóa thành `NodeId` duy nhất (`YYYYMMDD`), tiện dùng trực tiếp trong `SemanticsTree`.
    pub fn to_node_id(self) -> NodeId {
        let code = (self.year.max(0) as u64) * 10_000 + (self.month as u64) * 100 + self.day as u64;
        NodeId(code)
    }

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

#[derive(Debug, Clone)]
pub struct Calendar {
    viewed_year: i32,
    viewed_month: u8,
    focused_date: CalendarDate,
    mode: CalendarSelectionMode,
    selected_start: Option<CalendarDate>,
    selected_end: Option<CalendarDate>,
    grid: GridFocus,
}

impl Calendar {
    pub fn new(initial_date: CalendarDate, mode: CalendarSelectionMode) -> Self {
        let cells = build_month_cells(initial_date.year, initial_date.month);
        let mut grid = GridFocus::new(cells, 4);
        grid.set_focused(Some(initial_date.to_node_id()));
        Self {
            viewed_year: initial_date.year,
            viewed_month: initial_date.month,
            focused_date: initial_date,
            mode,
            selected_start: Some(initial_date),
            selected_end: None,
            grid,
        }
    }

    pub fn viewed_month(&self) -> (i32, u8) {
        (self.viewed_year, self.viewed_month)
    }

    pub fn focused_date(&self) -> CalendarDate {
        self.focused_date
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
        self.selected_start = Some(s);
        self.selected_end = Some(e);
        let mut effects = self.focus_date(s);
        let ids = if s != e {
            vec![s.to_node_id(), e.to_node_id()]
        } else {
            vec![s.to_node_id()]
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
        let first_wd = CalendarDate::new(self.viewed_year, self.viewed_month, 1).weekday() as usize;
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

    fn focus_date(&mut self, date: CalendarDate) -> Vec<Effect> {
        if date.year != self.viewed_year || date.month != self.viewed_month {
            self.viewed_year = date.year;
            self.viewed_month = date.month;
            self.grid
                .set_cells(build_month_cells(self.viewed_year, self.viewed_month));
        }
        self.focused_date = date;
        let mut effects = self.grid.set_focused(Some(date.to_node_id()));
        if effects.is_empty() {
            effects.push(Effect::RequestRedraw);
        }
        effects
    }

    fn select_date(&mut self, date: CalendarDate) -> Vec<Effect> {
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
            Some((s, e)) if s != e => vec![s.to_node_id(), e.to_node_id()],
            Some((s, _)) => vec![s.to_node_id()],
            None => Vec::new(),
        };
        vec![Effect::SelectionChanged(ids), Effect::RequestRedraw]
    }

    pub fn handle_event(&mut self, event: &InputEvent) -> Vec<Effect> {
        match event {
            InputEvent::PointerDown { button, target, .. } if *button == PointerButton::Primary => {
                let Some(date) = target.and_then(CalendarDate::from_node_id) else {
                    return Vec::new();
                };
                let mut effects = self.focus_date(date);
                effects.extend(self.select_date(date));
                effects
            }
            InputEvent::KeyDown {
                key,
                modifiers: Modifiers { shift, .. },
                ..
            } => match key {
                Key::ArrowRight => self.focus_date(self.focused_date.add_days(1)),
                Key::ArrowLeft => self.focus_date(self.focused_date.add_days(-1)),
                Key::ArrowDown => self.focus_date(self.focused_date.add_days(7)),
                Key::ArrowUp => self.focus_date(self.focused_date.add_days(-7)),
                Key::Home => {
                    let wd = self.focused_date.weekday() as i32;
                    self.focus_date(self.focused_date.add_days(-wd))
                }
                Key::End => {
                    let wd = self.focused_date.weekday() as i32;
                    self.focus_date(self.focused_date.add_days(6 - wd))
                }
                Key::PageDown => {
                    let delta = if *shift { 12 } else { 1 };
                    self.focus_date(self.focused_date.add_months(delta))
                }
                Key::PageUp => {
                    let delta = if *shift { -12 } else { -1 };
                    self.focus_date(self.focused_date.add_months(delta))
                }
                Key::Enter | Key::Space => self.select_date(self.focused_date),
                _ => Vec::new(),
            },
            _ => Vec::new(),
        }
    }
}

fn build_month_cells(year: i32, month: u8) -> Vec<GridCell> {
    let first_wd = CalendarDate::new(year, month, 1).weekday() as usize;
    let days = days_in_month(year, month);
    (1..=days)
        .map(|d| {
            let offset = first_wd + (d as usize - 1);
            GridCell {
                id: CalendarDate::new(year, month, d).to_node_id(),
                row: offset / 7,
                col: offset % 7,
                disabled: false,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
