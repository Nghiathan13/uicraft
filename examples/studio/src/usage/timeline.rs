use uicraft::prelude::*;
use uicraft_components::{
    scroll_area::{ScrollAreaRenderConfig, mount_scroll_area, scroll_area_metrics},
    timeline::TimelineLayout,
    tokens::GeistTokens,
};

const LABEL: &str = "Release activity";

pub struct TimelinePreview {
    timeline: Timeline,
    scroll: ScrollArea,
    track_height: Option<f64>,
    text: TextEngine,
}

impl TimelinePreview {
    pub fn new(
        [id, build, smoke_test, verification, publish]: [NodeId; 5],
        [viewport, thumb]: [NodeId; 2],
    ) -> Self {
        let timeline = Timeline::new(
            id,
            [
                TimelineItem::new(build, "Build signed artifacts", TimelineStatus::Completed)
                    .with_timestamp("09:00"),
                TimelineItem::new(smoke_test, "Run smoke tests", TimelineStatus::Error)
                    .with_timestamp("09:10"),
                TimelineItem::new(verification, "Verify patched build", TimelineStatus::Active)
                    .with_timestamp("09:30"),
                TimelineItem::new(publish, "Publish release", TimelineStatus::Pending),
            ],
        );
        Self {
            timeline,
            scroll: ScrollArea::new(viewport, thumb, Size::default(), Size::default()),
            track_height: None,
            text: TextEngine::with_cache_limits(32, 128),
        }
    }

    pub fn mount_preview(
        &mut self,
        tree: &mut UnstyledTree,
        area: Rect,
        scale: f32,
        tokens: &GeistTokens,
    ) {
        let width = area.width.min(320.0);
        let layout = TimelineLayout::measure(&self.timeline, width, tokens, &mut self.text, scale);
        let x = area.x + (area.width - width) * 0.5;
        self.track_height = None;
        if layout.height() <= area.height || area.height <= 2.0 || width <= 2.0 {
            let _ = self.scroll.set_sizes(Size::default(), Size::default());
            let origin = Point {
                x,
                y: area.y + ((area.height - layout.height()) * 0.5).max(0.0),
            };
            layout.mount(tree, LABEL, origin);
            return;
        }

        let bounds = Rect { x, width, ..area };
        let inner = scroll_area_metrics(bounds, &self.scroll).viewport_rect;
        let viewport = Size {
            width: inner.width,
            height: inner.height,
        };
        // Reserve the shared scrollbar gutter before measuring wrapped rows.
        let mut measured_scroll = self.scroll.clone();
        let _ = measured_scroll.set_sizes(
            viewport,
            Size {
                width: viewport.width,
                height: layout.height(),
            },
        );
        let viewport = Size {
            width: scroll_area_metrics(bounds, &measured_scroll)
                .viewport_rect
                .width,
            ..viewport
        };
        let layout = TimelineLayout::measure(
            &self.timeline,
            viewport.width,
            tokens,
            &mut self.text,
            scale,
        );
        let _ = self.scroll.set_sizes(
            viewport,
            Size {
                width: viewport.width,
                height: layout.height(),
            },
        );

        let config = ScrollAreaRenderConfig::new("Release timeline viewport")
            .with_vertical_scrollbar_label("Scroll release activity")
            .with_children([self.timeline.root_id()]);
        let metrics = mount_scroll_area(tree, &self.scroll, bounds, &config, tokens, |_, _| {});
        self.track_height = Some(metrics.v_track_rect.height);
        let clip = metrics.viewport_rect;
        let origin = Point {
            x: metrics.content_rect.x,
            y: metrics.content_rect.y,
        };
        tree.with_clip(clip, |tree| layout.mount(tree, LABEL, origin));
    }

    pub fn tab_stops(&self) -> impl Iterator<Item = NodeId> {
        self.track_height
            .map(|_| [self.scroll.area_id(), self.scroll.v_thumb_id()])
            .into_iter()
            .flatten()
    }

    pub fn is_dragging(&self) -> bool {
        self.scroll.is_dragging()
    }

    pub fn handle_event(&mut self, event: &InputEvent, focus: Option<NodeId>) -> Vec<Effect> {
        let is_control = |id| id == self.scroll.area_id() || id == self.scroll.v_thumb_id();
        let focused = focus.is_some_and(is_control);
        let relevant = match event {
            InputEvent::PointerWheel { target, .. } => target.is_some_and(|id| {
                is_control(id) || self.timeline.items().iter().any(|item| item.id == id)
            }),
            InputEvent::PointerDown { target, .. } => target.is_some_and(is_control),
            InputEvent::PointerMoved { .. }
            | InputEvent::PointerUp { .. }
            | InputEvent::WindowFocused(false) => self.scroll.is_dragging(),
            InputEvent::KeyDown { .. } => focused,
            InputEvent::SemanticAction { target, .. } => is_control(*target),
            _ => false,
        };
        if !relevant || (self.track_height.is_none() && !self.scroll.is_dragging()) {
            return Vec::new();
        }
        self.scroll.set_focused(focused);
        self.scroll
            .handle_event(event, self.track_height.unwrap_or_default())
    }
}
