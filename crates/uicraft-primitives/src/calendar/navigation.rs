use super::*;

const MONTH_COUNT: u8 = 12;
const YEARS_PER_PAGE: i64 = 10;
pub const NAVIGATION_COLUMNS: u8 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalendarNavigationMode {
    Days,
    Months { year: i32 },
    Years { year: i32, decade: i64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalendarNavigationPart {
    Toggle,
    Previous,
    Next,
    Group,
    Option(u8),
}

#[derive(Debug, Clone)]
pub(super) struct CalendarNavigation {
    mode: CalendarNavigationMode,
    focused: Option<NodeId>,
    option_stop: Option<NodeId>,
    press: PressBehavior,
}

impl Calendar {
    /// Enable a compact month and year browser for the calendar header.
    pub fn with_navigation(mut self) -> Self {
        self.set_navigation_enabled(true);
        self
    }

    pub fn set_navigation_enabled(&mut self, enabled: bool) {
        if enabled == self.navigation.is_some() {
            return;
        }
        self.navigation = enabled.then(|| CalendarNavigation {
            mode: CalendarNavigationMode::Days,
            focused: None,
            option_stop: None,
            press: PressBehavior::new(),
        });
    }

    pub fn navigation_mode(&self) -> Option<CalendarNavigationMode> {
        self.navigation.as_ref().map(|nav| nav.mode)
    }

    pub fn navigation_id(&self, part: CalendarNavigationPart) -> NodeId {
        let slot = match part {
            CalendarNavigationPart::Toggle => 0,
            CalendarNavigationPart::Previous => 1,
            CalendarNavigationPart::Next => 2,
            CalendarNavigationPart::Group => 3,
            CalendarNavigationPart::Option(index) => {
                assert!(
                    index < MONTH_COUNT,
                    "calendar navigation option index out of bounds"
                );
                4 + u64::from(index)
            }
        };
        NodeId(self.id_prefix | (13 << 5) | slot)
    }

    pub fn navigation_part(&self, id: NodeId) -> Option<CalendarNavigationPart> {
        use CalendarNavigationPart::*;
        let mode = self.navigation_mode()?;
        let slot = id.0.checked_sub(self.navigation_id(Toggle).0)?;
        match (slot, mode) {
            (0, _) => Some(Toggle),
            (_, CalendarNavigationMode::Days) => None,
            (1, _) => Some(Previous),
            (2, _) => Some(Next),
            (3, _) => Some(Group),
            (4..=15, _) if slot - 4 < u64::from(self.navigation_option_count()) => {
                Some(Option((slot - 4) as u8))
            }
            _ => None,
        }
    }

    pub fn navigation_option_count(&self) -> u8 {
        match self.navigation_mode() {
            Some(CalendarNavigationMode::Months { .. }) => MONTH_COUNT,
            Some(CalendarNavigationMode::Years { .. }) => YEARS_PER_PAGE as u8,
            _ => 0,
        }
    }

    pub fn navigation_option_label(&self, index: u8) -> Option<String> {
        if index >= self.navigation_option_count() {
            return None;
        }
        match self.navigation_mode()? {
            CalendarNavigationMode::Months { .. } => self
                .locale
                .month_names
                .get(usize::from(index))
                .map(ToString::to_string),
            CalendarNavigationMode::Years { decade, .. } => {
                Some((decade + i64::from(index)).to_string())
            }
            CalendarNavigationMode::Days => None,
        }
    }

    pub fn navigation_option_is_current(&self, index: u8) -> bool {
        match self.navigation_mode() {
            Some(CalendarNavigationMode::Months { year }) => {
                year == self.viewed_year && index.saturating_add(1) == self.viewed_month
            }
            Some(CalendarNavigationMode::Years { year, decade }) => {
                decade + i64::from(index) == i64::from(year)
            }
            _ => false,
        }
    }

    pub fn navigation_is_enabled(&self, part: CalendarNavigationPart) -> bool {
        use CalendarNavigationMode::*;
        use CalendarNavigationPart::*;
        let Some(mode) = self.navigation_mode() else {
            return false;
        };
        match (mode, part) {
            (_, Toggle) => true,
            (Months { year }, Previous) => self.includes_year(i64::from(year) - 1),
            (Months { year }, Next) => self.includes_year(i64::from(year) + 1),
            (Years { decade, .. }, Previous) => self.includes_year(decade - 1),
            (Years { decade, .. }, Next) => self.includes_year(decade + YEARS_PER_PAGE),
            (Months { year }, Option(index)) if index < MONTH_COUNT => {
                let month = index + 1;
                !self
                    .min_date
                    .is_some_and(|min| (year, month) < (min.year, min.month))
                    && !self
                        .max_date
                        .is_some_and(|max| (year, month) > (max.year, max.month))
            }
            (Years { decade, .. }, Option(index)) if i64::from(index) < YEARS_PER_PAGE => {
                self.includes_year(decade + i64::from(index))
            }
            _ => false,
        }
    }

    fn includes_year(&self, year: i64) -> bool {
        i32::try_from(year).is_ok_and(|year| {
            self.min_date.is_none_or(|date| date.year <= year)
                && self.max_date.is_none_or(|date| date.year >= year)
        })
    }

    pub fn navigation_focused(&self) -> Option<NodeId> {
        self.navigation.as_ref()?.focused
    }

    pub fn navigation_is_pressed(&self, id: NodeId) -> bool {
        self.navigation
            .as_ref()
            .is_some_and(|nav| nav.press.is_pressed(id))
    }

    pub fn navigation_tab_order(&self) -> impl Iterator<Item = NodeId> {
        use CalendarNavigationPart::*;
        let stop = self.navigation.as_ref().and_then(|nav| nav.option_stop);
        [Previous, Toggle, Next]
            .into_iter()
            .filter(|part| self.navigation_is_enabled(*part))
            .map(|part| self.navigation_id(part))
            .chain(stop)
    }

    pub fn set_navigation_focus(&mut self, target: Option<NodeId>) {
        let part = target.and_then(|id| self.navigation_part(id));
        let target = target.filter(|_| part.is_some_and(|part| self.navigation_is_enabled(part)));
        if target.is_some() {
            let _ = self.set_grid_focused(false);
        }
        if let Some(nav) = self.navigation.as_mut() {
            if nav.focused != target {
                let _ = nav.press.cancel();
            }
            nav.focused = target;
            if matches!(part, Some(CalendarNavigationPart::Option(_))) && target.is_some() {
                nav.option_stop = target;
            }
        }
    }

    pub fn reset_navigation(&mut self) {
        if let Some(nav) = self.navigation.as_mut() {
            nav.mode = CalendarNavigationMode::Days;
            nav.focused = None;
            nav.option_stop = None;
            let _ = nav.press.cancel();
        }
    }

    /// Handle the optional month/year controls before dispatching an event to the day grid.
    pub fn handle_navigation_event(&mut self, event: &InputEvent) -> Option<Vec<Effect>> {
        use CalendarNavigationPart::*;
        let nav = self.navigation.as_ref()?;
        let valid = |id| {
            self.navigation_part(id)
                .is_some_and(|part| self.navigation_is_enabled(part))
        };
        let focused = nav.focused;
        let mut effects = match event {
            InputEvent::PointerDown {
                button: PointerButton::Primary,
                target: Some(id),
                ..
            } if self.navigation_part(*id).is_some() => {
                if !valid(*id) {
                    return Some(Vec::new());
                }
                self.set_navigation_focus(Some(*id));
                let mut effects = self
                    .navigation
                    .as_mut()?
                    .press
                    .pointer_down(PointerButton::Primary, Some(*id));
                effects.push(Effect::SetFocus(*id));
                effects
            }
            InputEvent::PointerUp {
                button: PointerButton::Primary,
                target,
                ..
            } if nav.press.pressed().is_some() => {
                let target = target.filter(|id| valid(*id));
                self.navigation
                    .as_mut()?
                    .press
                    .pointer_up(PointerButton::Primary, target)
            }
            InputEvent::KeyDown {
                key,
                modifiers,
                repeat,
            } if focused.is_some() && !modifiers.ctrl && !modifiers.alt && !modifiers.meta => {
                match key {
                    Key::Escape if nav.mode != CalendarNavigationMode::Days => {
                        return Some(self.back_from_navigation());
                    }
                    Key::Enter | Key::Space => self
                        .navigation
                        .as_mut()?
                        .press
                        .key_down(key, *repeat, focused),
                    _ => return self.move_navigation_focus(key),
                }
            }
            InputEvent::KeyUp {
                key: key @ (Key::Enter | Key::Space),
            } if focused.is_some() => self.navigation.as_mut()?.press.key_up(key),
            InputEvent::SemanticAction { target, action } => {
                let part = self.navigation_part(*target)?;
                if !self.navigation_is_enabled(part) {
                    return Some(Vec::new());
                }
                match action {
                    SemanticAction::Focus => self.focus_navigation_part(part),
                    SemanticAction::Click => vec![Effect::Activated(*target)],
                    _ => Vec::new(),
                }
            }
            InputEvent::WindowFocused(false) if nav.press.pressed().is_some() => {
                self.navigation.as_mut()?.press.cancel()
            }
            _ => return None,
        };
        if let Some(part) = effects.iter().find_map(|effect| match effect {
            Effect::Activated(id) => self.navigation_part(*id),
            _ => None,
        }) {
            match part {
                Toggle => effects.extend(self.toggle_navigation()),
                Previous => effects.extend(self.page_navigation(-1, false)),
                Next => effects.extend(self.page_navigation(1, false)),
                Option(index) => effects.extend(self.choose_navigation_option(index)),
                Group => {}
            }
        }
        Some(effects)
    }

    fn open_navigation_view(&mut self, mode: CalendarNavigationMode) -> Vec<Effect> {
        let Some(nav) = self.navigation.as_mut() else {
            return Vec::new();
        };
        nav.mode = mode;
        nav.option_stop = None;
        let target = (0..self.navigation_option_count())
            .filter(|&index| self.navigation_is_enabled(CalendarNavigationPart::Option(index)))
            .min_by_key(|&index| !self.navigation_option_is_current(index))
            .map_or(
                CalendarNavigationPart::Toggle,
                CalendarNavigationPart::Option,
            );
        self.focus_navigation_part(target)
    }

    fn focus_navigation_part(&mut self, part: CalendarNavigationPart) -> Vec<Effect> {
        let id = self.navigation_id(part);
        self.set_navigation_focus(Some(id));
        vec![Effect::SetFocus(id), Effect::RequestRedraw]
    }

    fn toggle_navigation(&mut self) -> Vec<Effect> {
        use CalendarNavigationMode::*;
        match self.navigation_mode() {
            Some(Days) => self.open_navigation_view(Months {
                year: self.viewed_year,
            }),
            Some(Months { year }) => self.open_navigation_view(Years {
                year,
                decade: i64::from(year).div_euclid(YEARS_PER_PAGE) * YEARS_PER_PAGE,
            }),
            Some(Years { year, .. }) => self.open_navigation_view(Months { year }),
            None => Vec::new(),
        }
    }

    fn back_from_navigation(&mut self) -> Vec<Effect> {
        use CalendarNavigationMode::*;
        match self.navigation_mode() {
            Some(Years { year, .. }) => self.open_navigation_view(Months { year }),
            Some(Months { .. }) => self.open_navigation_view(Days),
            _ => Vec::new(),
        }
    }

    fn choose_navigation_option(&mut self, index: u8) -> Vec<Effect> {
        use CalendarNavigationMode::*;
        match self.navigation_mode() {
            Some(Months { year }) => {
                self.reset_navigation();
                let mut effects = self.show_month(year, index + 1);
                effects.extend(self.set_grid_focused(true));
                effects
            }
            Some(Years { decade, .. }) => {
                let year = i32::try_from(decade + i64::from(index)).expect("enabled calendar year");
                self.open_navigation_view(Months { year })
            }
            _ => Vec::new(),
        }
    }

    fn page_navigation(&mut self, delta: i32, from_options: bool) -> Vec<Effect> {
        use CalendarNavigationMode::*;
        use CalendarNavigationPart::{Next, Previous, Toggle};
        let button = if delta < 0 { Previous } else { Next };
        if !self.navigation_is_enabled(button) {
            return Vec::new();
        }
        let mode = match self.navigation_mode() {
            Some(Months { year }) => Months { year: year + delta },
            Some(Years { year, decade }) => Years {
                year,
                decade: decade + YEARS_PER_PAGE * i64::from(delta),
            },
            _ => return Vec::new(),
        };
        let mut effects = self.open_navigation_view(mode);
        if !from_options {
            effects.extend(
                self.focus_navigation_part(if self.navigation_is_enabled(button) {
                    button
                } else {
                    Toggle
                }),
            );
        }
        effects
    }

    fn move_navigation_focus(&mut self, key: &Key) -> Option<Vec<Effect>> {
        use CalendarNavigationPart::Option;
        let Option(index) = self.navigation_part(self.navigation_focused()?)? else {
            return None;
        };
        let count = self.navigation_option_count();
        let delta = match key {
            Key::ArrowLeft => -1,
            Key::ArrowRight => 1,
            Key::ArrowUp => -i16::from(NAVIGATION_COLUMNS),
            Key::ArrowDown => i16::from(NAVIGATION_COLUMNS),
            Key::Home => -i16::from(count),
            Key::End => i16::from(count),
            Key::PageUp => return Some(self.page_navigation(-1, true)),
            Key::PageDown => return Some(self.page_navigation(1, true)),
            _ => return None,
        };
        let target = (i16::from(index) + delta).clamp(0, i16::from(count - 1)) as u8;
        let enabled = |index| self.navigation_is_enabled(Option(index));
        let target = if delta < 0 {
            (0..=target)
                .rev()
                .find(|&index| enabled(index))
                .or_else(|| (target..count).find(|&index| enabled(index)))
        } else {
            (target..count)
                .find(|&index| enabled(index))
                .or_else(|| (0..=target).rev().find(|&index| enabled(index)))
        };
        Some(target.map_or_else(Vec::new, |index| self.focus_navigation_part(Option(index))))
    }
}
