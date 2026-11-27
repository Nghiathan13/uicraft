//! Danh mục Behavior-First: ánh xạ đủ **27 Behaviors (`uicraft-behaviors`) → 51 Primitives (`uicraft-primitives`)**
//! vào 9 nhóm tương tác rõ ràng cho ứng dụng `examples/studio`.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BehaviorGroup {
    FocusPress,
    Selection,
    Overlays,
    HoverPolygon,
    Inputs,
    DragSpinColor,
    GridCalendar,
    DndFiles,
    ScrollTreeAnim,
}

impl BehaviorGroup {
    pub const ALL: &'static [Self] = &[
        Self::FocusPress,
        Self::Selection,
        Self::Overlays,
        Self::HoverPolygon,
        Self::Inputs,
        Self::DragSpinColor,
        Self::GridCalendar,
        Self::DndFiles,
        Self::ScrollTreeAnim,
    ];

    pub const fn title(self) -> &'static str {
        match self {
            Self::FocusPress => "1. Focus & Press",
            Self::Selection => "2. Selection & Search",
            Self::Overlays => "3. Overlays & Trap",
            Self::HoverPolygon => "4. Hover & Polygon",
            Self::Inputs => "5. Text & Forms",
            Self::DragSpinColor => "6. Drag, Spin & Color",
            Self::GridCalendar => "7. Grid & Calendar",
            Self::DndFiles => "8. DnD & Files",
            Self::ScrollTreeAnim => "9. Scroll, Anim & AI",
        }
    }

    pub const fn behaviors_summary(self) -> &'static str {
        match self {
            Self::FocusPress => "RovingFocus · PressBehavior · ToggleBehavior · FocusVisible",
            Self::Selection => "SelectionModel · Typeahead · Disclosure · ShortcutRegistry",
            Self::Overlays => "Disclosure · FocusTrap · FocusRecovery · LayerStack · Spring",
            Self::HoverPolygon => "HoverIntent · SkipDelayGroup · SafePolygon · PopupPlacement",
            Self::Inputs => "TextBuffer · History (Undo/Redo) · FormField · AgentMark",
            Self::DragSpinColor => "DragBehavior · NumberSpin · ResizableBehavior · Color2D/HSV",
            Self::GridCalendar => "GridFocus (2D) · ScrollModel · virtual_visible_range O(1)",
            Self::DndFiles => "ReorderBehavior · CrossContainerDnd · PressBehavior",
            Self::ScrollTreeAnim => {
                "ScrollModel · TreeModel · PaginationModel · Tween/Spring · Agent"
            }
        }
    }

    pub const fn demos(self) -> &'static [PrimitiveDemo] {
        match self {
            Self::FocusPress => &[
                PrimitiveDemo::Buttons,
                PrimitiveDemo::Toolbar,
                PrimitiveDemo::Tabs,
                PrimitiveDemo::RadioGroup,
                PrimitiveDemo::CheckboxSwitch,
                PrimitiveDemo::Breadcrumb,
                PrimitiveDemo::Stepper,
                PrimitiveDemo::Carousel,
            ],
            Self::Selection => &[
                PrimitiveDemo::Listbox,
                PrimitiveDemo::Select,
                PrimitiveDemo::Combobox,
                PrimitiveDemo::Dropdown,
                PrimitiveDemo::CommandPalette,
            ],
            Self::Overlays => &[
                PrimitiveDemo::Dialog,
                PrimitiveDemo::AlertDialog,
                PrimitiveDemo::Sheet,
                PrimitiveDemo::Popover,
                PrimitiveDemo::AccordionCollapsible,
            ],
            Self::HoverPolygon => &[
                PrimitiveDemo::Tooltip,
                PrimitiveDemo::HoverCard,
                PrimitiveDemo::NavigationMenu,
                PrimitiveDemo::MenuBarContext,
            ],
            Self::Inputs => &[
                PrimitiveDemo::TextInputArea,
                PrimitiveDemo::CodeEditorLab,
                PrimitiveDemo::PasswordInput,
                PrimitiveDemo::Editable,
                PrimitiveDemo::TagsInput,
                PrimitiveDemo::OtpInput,
            ],
            Self::DragSpinColor => &[
                PrimitiveDemo::Sliders,
                PrimitiveDemo::NumberInput,
                PrimitiveDemo::TimeField,
                PrimitiveDemo::RatingGroup,
                PrimitiveDemo::Resizable,
                PrimitiveDemo::ColorPicker,
            ],
            Self::GridCalendar => &[
                PrimitiveDemo::Calendar,
                PrimitiveDemo::DatePicker,
                PrimitiveDemo::DateRangePicker,
                PrimitiveDemo::DataGrid,
            ],
            Self::DndFiles => &[
                PrimitiveDemo::SortableList,
                PrimitiveDemo::KanbanBoard,
                PrimitiveDemo::FileDropZone,
            ],
            Self::ScrollTreeAnim => &[
                PrimitiveDemo::ScrollArea,
                PrimitiveDemo::Tree,
                PrimitiveDemo::Pagination,
                PrimitiveDemo::ProgressMeter,
                PrimitiveDemo::ToastQueue,
                PrimitiveDemo::AnimationLab,
                PrimitiveDemo::AgentGuardrails,
                PrimitiveDemo::EngineLab,
            ],
        }
    }
}

/// Toàn bộ 40 màn hình tương tác phủ kín **51/51 Primitives + Animation + Agent Guardrails**.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PrimitiveDemo {
    // 1. Focus & Press
    Buttons,
    Toolbar,
    Tabs,
    RadioGroup,
    CheckboxSwitch,
    Breadcrumb,
    Stepper,
    Carousel,
    // 2. Selection & Typeahead
    Listbox,
    Select,
    Combobox,
    Dropdown,
    CommandPalette,
    // 3. Overlays & FocusTrap
    Dialog,
    AlertDialog,
    Sheet,
    Popover,
    AccordionCollapsible,
    // 4. Hover & SafePolygon
    Tooltip,
    HoverCard,
    NavigationMenu,
    MenuBarContext,
    // 5. Text & Forms
    TextInputArea,
    CodeEditorLab,
    PasswordInput,
    Editable,
    TagsInput,
    OtpInput,
    // 6. Drag, Spin & Color
    Sliders,
    NumberInput,
    TimeField,
    RatingGroup,
    Resizable,
    ColorPicker,
    // 7. Grid & Calendar
    Calendar,
    DatePicker,
    DateRangePicker,
    DataGrid,
    // 8. DnD & Files
    SortableList,
    KanbanBoard,
    FileDropZone,
    // 9. Scroll, Tree, Animation & Agent
    ScrollArea,
    Tree,
    Pagination,
    ProgressMeter,
    ToastQueue,
    AnimationLab,
    AgentGuardrails,
    EngineLab,
}

impl PrimitiveDemo {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Buttons => "Button / Toggle",
            Self::Toolbar => "Toolbar",
            Self::Tabs => "Tabs",
            Self::RadioGroup => "RadioGroup",
            Self::CheckboxSwitch => "Checkbox / Switch",
            Self::Breadcrumb => "Breadcrumb",
            Self::Stepper => "Stepper",
            Self::Carousel => "Carousel",
            Self::Listbox => "Listbox",
            Self::Select => "Select",
            Self::Combobox => "Combobox (Tags)",
            Self::Dropdown => "Dropdown",
            Self::CommandPalette => "CommandPalette",
            Self::Dialog => "Dialog",
            Self::AlertDialog => "AlertDialog",
            Self::Sheet => "Sheet (Spring)",
            Self::Popover => "Popover",
            Self::AccordionCollapsible => "Accordion",
            Self::Tooltip => "Tooltip",
            Self::HoverCard => "HoverCard",
            Self::NavigationMenu => "NavigationMenu",
            Self::MenuBarContext => "MenuBar / Context",
            Self::TextInputArea => "TextInput / Area",
            Self::CodeEditorLab => "RichText & Editor",
            Self::PasswordInput => "PasswordInput",
            Self::Editable => "Editable",
            Self::TagsInput => "TagsInput",
            Self::OtpInput => "OtpInput",
            Self::Sliders => "Slider / Range",
            Self::NumberInput => "NumberInput",
            Self::TimeField => "TimeField",
            Self::RatingGroup => "RatingGroup",
            Self::Resizable => "Resizable",
            Self::ColorPicker => "ColorPicker",
            Self::Calendar => "Calendar",
            Self::DatePicker => "DatePicker",
            Self::DateRangePicker => "DateRangePicker",
            Self::DataGrid => "DataGrid (100k)",
            Self::SortableList => "SortableList",
            Self::KanbanBoard => "KanbanBoard",
            Self::FileDropZone => "FileDropZone",
            Self::ScrollArea => "ScrollArea",
            Self::Tree => "Tree (Tri-state)",
            Self::Pagination => "Pagination",
            Self::ProgressMeter => "Progress / Meter",
            Self::ToastQueue => "ToastQueue",
            Self::AnimationLab => "Tween & Spring",
            Self::AgentGuardrails => "Agent Guardrails",
            Self::EngineLab => "Wave 9 Engine Lab",
        }
    }

    pub const fn hint(self) -> &'static str {
        match self {
            Self::Buttons => {
                "Click hoặc Enter/Space trên Button, ToggleButton (aria-pressed), ToggleGroup (←/→)."
            }
            Self::Toolbar => "Điều hướng 4 nút bằng ←/→/Home/End (bỏ qua nút disabled).",
            Self::Tabs => "Chuyển Tab bằng click hoặc ←/→/Home/End (Automatic activation).",
            Self::RadioGroup => "Chọn Radio bằng click hoặc ↑/↓/←/→ (tự bỏ qua mục bị khóa).",
            Self::CheckboxSwitch => {
                "Checkbox 3 trạng thái (Space), Switch 2 trạng thái (Enter/Space)."
            }
            Self::Breadcrumb => "Click từng cấp đường dẫn để chuyển vị trí hiện tại.",
            Self::Stepper => {
                "Wizard 3 bước tuyến tính: bấm Next để hoàn thành bước và mở khóa bước kế."
            }
            Self::Carousel => "Trượt slide bằng Prev/Next/Dots (tự dừng autoplay khi hover/focus).",
            Self::Listbox => "Chọn mục hoặc gõ chữ cái đầu (Typeahead 500ms) để nhảy nhanh.",
            Self::Select => "Click hoặc Space/ArrowDown mở danh sách; gõ chữ ngay cả khi đóng!",
            Self::Combobox => "Gõ lọc danh sách, Enter thêm chip đa chọn, Backspace xóa chip cuối.",
            Self::Dropdown => {
                "Mở menu nổi auto-flip theo mép cửa sổ, chọn bằng ↑/↓/Enter hoặc Esc."
            }
            Self::CommandPalette => {
                "Bấm nút hoặc Ctrl+K mở hộp lệnh nhanh, lọc theo từ khóa và Enter chạy."
            }
            Self::Dialog => {
                "Modal khóa Tab (FocusTrap), Esc hoặc click Confirm/Cancel trả focus về nút mở."
            }
            Self::AlertDialog => {
                "Hộp thoại cảnh báo bắt buộc xác nhận tường minh (chặn click nền & Esc)."
            }
            Self::Sheet => "Ngăn kéo trượt cạnh phải điều khiển bởi vật lý lò xo Spring (0..1).",
            Self::Popover => "Mở khung nổi cạnh nút trigger, Esc hoặc click ngoài để đóng.",
            Self::AccordionCollapsible => {
                "Mở/thu từng mục Accordion (Single) & Collapsible độc lập."
            }
            Self::Tooltip => {
                "Rê chuột vào 2 nút để thấy HoverIntent delay & SkipDelayGroup mở tức thì."
            }
            Self::HoverCard => {
                "Rê chuột vào trigger và đi chéo vào thẻ: SafePolygon giữ thẻ không đóng!"
            }
            Self::NavigationMenu => {
                "Mega-Menu ngang: rê chuyển mục 0ms delay + SafePolygon vào nội dung."
            }
            Self::MenuBarContext => {
                "MenuBar đa cấp + Checkbox/Radio item & ContextMenu chuột phải."
            }
            Self::TextInputArea => {
                "Hỗ trợ IME, Ctrl+A/Z/Shift+Z, nhảy từ, TextInput 1 dòng & TextArea."
            }
            Self::CodeEditorLab => {
                "Wave 8 Lab: Rich Text + Color Emoji + Subpixel AA + Rope 100k dòng, Multi-Cursor & Rust Syntax!"
            }
            Self::PasswordInput => {
                "Mật khẩu ẩn chấm tròn + nút hiện/ẩn; tự gắn secret guardrail cho AI Agent!"
            }
            Self::Editable => {
                "Click để chuyển từ Preview sang Edit; Enter lưu, Esc hoàn tác bản cũ."
            }
            Self::TagsInput => {
                "Gõ tag + Enter hoặc dấu phẩy `,`; Backspace 2 nhịp để xóa tag cuối."
            }
            Self::OtpInput => {
                "6 ô mã OTP: gõ số tự nhảy ô kế, Backspace lùi ô, hỗ trợ dán cả chuỗi."
            }
            Self::Sliders => {
                "Kéo chuột (PointerCapture) hoặc ←/→ trên Slider đơn & RangeSlider 2 đầu."
            }
            Self::NumberInput => {
                "Nút +/- hoặc ↑/↓ (Shift tăng bước x10), tự kẹp min..max không trôi float."
            }
            Self::TimeField => {
                "Chọn segment giờ/phút/giây bằng ←/→, tăng giảm ↑/↓ hoặc gõ số trực tiếp."
            }
            Self::RatingGroup => "Rê chuột xem trước nửa sao 0.5, click hoặc bấm ←/→/phím 1..5.",
            Self::Resizable => "Kéo thanh chia (Split Pane) hoặc ←/→/Enter để gập/mở panel.",
            Self::ColorPicker => {
                "Kéo ô 2D Saturation/Value + thanh Hue + Alpha cập nhật mã HEX tức thì."
            }
            Self::Calendar => {
                "Lịch tháng 2D (←/→/↑/↓, PageUp/PageDown đổi tháng, tự tính năm nhuận)."
            }
            Self::DatePicker => {
                "Click trigger mở lịch nổi, chọn ngày xong tự đóng & trả focus về trigger."
            }
            Self::DateRangePicker => {
                "Click ngày bắt đầu, rê chuột xem preview, click ngày kết thúc để chốt!"
            }
            Self::DataGrid => {
                "Bảng ảo hóa O(1) 100.000 dòng × 4 cột: click tiêu đề sort, cuộn wheel, ↑/↓/←/→."
            }
            Self::SortableList => {
                "Kéo chuột hoặc bấm Space → ↑/↓ → Enter để đổi thứ tự danh sách (Esc hủy)."
            }
            Self::KanbanBoard => {
                "Kéo thẻ giữa các cột Todo / Doing / Done bằng chuột hoặc bàn phím!"
            }
            Self::FileDropZone => {
                "Bấm thử thả file giả lập để xem kiểm duyệt MIME, kích thước & số lượng."
            }
            Self::ScrollArea => {
                "Cuộn mượt 200 dòng ảo hóa O(1) bằng con lăn chuột hoặc kéo thanh cuộn."
            }
            Self::Tree => {
                "Cây thư mục thu/mở nhánh (←/→) và chọn checkbox 3 trạng thái tự lan truyền."
            }
            Self::Pagination => "Chuyển trang 1..50 tự rút gọn dấu `...` bằng PaginationModel.",
            Self::ProgressMeter => {
                "Thanh tiến trình Progress & đồng hồ đo ngưỡng Meter (Optimal/Suboptimal/Critical)."
            }
            Self::ToastQueue => {
                "Bấm thêm Toast thông báo tự hết hạn bằng đồng hồ ảo (tự dừng khi hover)."
            }
            Self::AnimationLab => {
                "Bấm chạy thử đường cong CubicBezier Tween & vật lý lò xo Spring real-time!"
            }
            Self::AgentGuardrails => {
                "Thử 3 Guardrail: secret (ẩn mật khẩu), off_limits (ẩn nhánh), confirm (xác nhận)."
            }
            Self::EngineLab => {
                "Wave 9 Desktop Engine: BackdropBlur (Glassmorphism), 2D Vector Path, 0-dep SvgIcon & Custom WGSL Shader!"
            }
        }
    }
}
