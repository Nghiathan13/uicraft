use uicraft::prelude::*;
use uicraft_components::{
    carousel::{CarouselRenderConfig, CarouselSlide, mount_carousel},
    tokens::GeistTokens,
};

pub const LABEL: &str = "Model tuning workflow";
pub const INTERVAL_MS: u64 = 4000;
pub const SLIDES: [(&str, &str); 3] = [
    ("Compare models", "Review model sizes and quantization."),
    ("Check hardware", "See which device can run the model."),
    ("Save a profile", "Keep a working configuration for later."),
];

pub fn create_carousel(
    [region, pause, previous, next, status, picker, panel]: [NodeId; 7],
    dots: [NodeId; 3],
    timer: TimerId,
) -> Carousel {
    Carousel::new(region, previous, next, status, picker, dots.to_vec())
        .with_pause_button(pause)
        .with_slide_panel(panel)
        .with_autoplay(timer, INTERVAL_MS)
        .with_initially_paused()
}

// Add carousel.tab_order() to the window's focus order. Apply handle_event() effects
// for keyboard, pointer, semantic actions and timer ticks. Track hover over the region.
pub fn mount_preview(
    tree: &mut UnstyledTree,
    carousel: &Carousel,
    heading: NodeId,
    content_ids: [NodeId; 4],
    area: Rect,
    tokens: &GeistTokens,
) {
    let width = area.width.min(404.0);
    let height = area.height.min(228.0);
    let bounds = Rect {
        x: area.x + (area.width - width) * 0.5,
        y: area.y + (area.height - height) * 0.5,
        width,
        height,
    };
    let slides = SLIDES.map(|(title, description)| CarouselSlide::new("", title, description, ""));
    mount_carousel(
        tree,
        carousel,
        &slides,
        bounds,
        &CarouselRenderConfig::new(LABEL)
            .with_heading_id(heading)
            .with_slide_content_ids(content_ids),
        tokens,
    );
}
