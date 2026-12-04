//! Mọi recipe phải truy được source (code panel của Studio dùng chính API này).

#[test]
fn every_component_module_has_embedded_source() {
    assert_eq!(uicraft_components::COMPONENT_MODULES.len(), 75);
    for module in uicraft_components::COMPONENT_MODULES {
        let src = uicraft_components::source(module)
            .unwrap_or_else(|| panic!("missing embedded source for `{module}`"));
        assert!(
            src.contains("pub fn "),
            "`{module}` source has no public builder"
        );
        assert!(
            src.starts_with("//!"),
            "`{module}` source must keep its module docs"
        );
    }
    assert!(uicraft_components::source("tokens").is_some());
    assert!(uicraft_components::source("does-not-exist").is_none());
}
