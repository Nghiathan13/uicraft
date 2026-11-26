// Phase 1.5 — Qt 6.12.1 Widgets (CPU QRasterPaintEngine SIMD + Partial Dirty-Rect) Suite
// ScopeTag: [FULL-CPU-PIXEL] (real ARGB32_Premultiplied QImage rasterization via QWidget::render)

#include "common.hpp"

#include <QAbstractListModel>
#include <QAbstractTableModel>
#include <QAccessible>
#include <QApplication>
#include <QCheckBox>
#include <QColor>
#include <QCoreApplication>
#include <QFont>
#include <QHeaderView>
#include <QImage>
#include <QKeyEvent>
#include <QListView>
#include <QPainter>
#include <QPainterPath>
#include <QPlainTextEdit>
#include <QPushButton>
#include <QScrollBar>
#include <QSlider>
#include <QString>
#include <QTableView>
#include <QTextBlock>
#include <QTextCursor>
#include <QWidget>

static constexpr int VP_W = 1280;
static constexpr int VP_H = 720;

static const QColor BG_COLOR(15, 23, 42);
static const QColor CARD_EVEN(30, 58, 138);
static const QColor CARD_ODD(30, 41, 59);
static const QColor CARD_HOVER(59, 130, 246);
static const QColor CARD_BORDER(71, 85, 105);
static const QColor TEXT_LIGHT(248, 250, 252);

// ============================================================================
// Custom Card QWidget (matches exact 118x34 + 8px radius + 1.5px border + text)
// ============================================================================

class CardWidget : public QWidget {
public:
    QString label;
    QColor fill;
    QFont cardFont;

    explicit CardWidget(QWidget* parent = nullptr) : QWidget(parent) {
        setAttribute(Qt::WA_OpaquePaintEvent, false);
        cardFont = font();
        cardFont.setPointSizeF(9.5);
    }

protected:
    void paintEvent(QPaintEvent*) override {
        QPainter p(this);
        p.setRenderHint(QPainter::Antialiasing, true);
        QPainterPath path;
        path.addRoundedRect(QRectF(0.75, 0.75, width() - 1.5, height() - 1.5), 8.0, 8.0);
        p.fillPath(path, fill);
        p.setPen(QPen(CARD_BORDER, 1.5));
        p.drawPath(path);
        p.setFont(cardFont);
        p.setPen(TEXT_LIGHT);
        p.drawText(rect(), Qt::AlignCenter, label);
    }
};

class DashboardRoot : public QWidget {
public:
    std::vector<CardWidget*> cards;

    explicit DashboardRoot(int count) {
        setFixedSize(VP_W, VP_H);
        cards.reserve(count);
        for (int i = 0; i < count; ++i) {
            auto* c = new CardWidget(this);
            int col = i % 10;
            int row = i / 10;
            c->setGeometry(col * 126 + 8, row * 42 + 8, 118, 34);
            c->label = QString("Nút #%1").arg(i, 4, 10, QChar('0'));
            c->fill = (i % 2 == 0) ? CARD_EVEN : CARD_ODD;
            cards.push_back(c);
        }
    }

protected:
    void paintEvent(QPaintEvent* ev) override {
        QPainter p(this);
        p.fillRect(ev->rect(), BG_COLOR);
    }
};

// ============================================================================
// B2: Input Dispatch (100x ArrowDown on 100-item List)
// ============================================================================

class B2ListWidget : public QWidget {
public:
    int selected = 0;
    explicit B2ListWidget() { setFixedSize(VP_W, VP_H); }

protected:
    void keyPressEvent(QKeyEvent* ev) override {
        if (ev->key() == Qt::Key_Down) {
            selected = (selected + 1) % 100;
            ev->accept();
            return;
        }
        QWidget::keyPressEvent(ev);
    }
};

static void run_b2_input_100(int samples) {
    B2ListWidget w;
    w.show();
    QCoreApplication::processEvents();

    std::vector<double> times;
    times.reserve(samples);
    auto a0 = alloc_snapshot();
    for (int s = 0; s < samples; ++s) {
        auto t0 = std::chrono::steady_clock::now();
        for (int k = 0; k < 100; ++k) {
            QKeyEvent press(QEvent::KeyPress, Qt::Key_Down, Qt::NoModifier);
            QCoreApplication::sendEvent(&w, &press);
            QKeyEvent release(QEvent::KeyRelease, Qt::Key_Down, Qt::NoModifier);
            QCoreApplication::sendEvent(&w, &release);
        }
        times.push_back(now_us_since(t0));
    }
    auto a1 = alloc_snapshot();
    volatile int sink = w.selected;
    (void)sink;
    emit_record("qt6-widgets", "b2_input_100", "QT6-EVENT-DISPATCH",
                std::move(times), a1.count - a0.count, a1.bytes - a0.bytes);
}

// ============================================================================
// B3: Dashboard Full Redraw (500 & 2,000 widgets)
// ============================================================================

static void run_b3_full(int count, int samples) {
    DashboardRoot root(count);
    root.show();
    QImage img(VP_W, VP_H, QImage::Format_ARGB32_Premultiplied);
    root.render(&img);

    std::vector<QString> labels_a(count), labels_b(count);
    for (int i = 0; i < count; ++i) {
        labels_a[i] = QString("Nút #%1").arg(i, 4, 10, QChar('0'));
        labels_b[i] = QString("Mục #%1").arg(i, 4, 10, QChar('0'));
    }

    std::vector<double> times;
    times.reserve(samples);
    auto a0 = alloc_snapshot();
    for (int step = 1; step <= samples; ++step) {
        int flip = step % 2;
        const auto& lbls = (flip == 0) ? labels_a : labels_b;
        auto t0 = std::chrono::steady_clock::now();
        for (int i = 0; i < count; ++i) {
            root.cards[i]->label = lbls[i];
            root.cards[i]->fill = ((i + flip) % 2 == 0) ? CARD_EVEN : CARD_ODD;
        }
        root.render(&img);
        times.push_back(now_us_since(t0));
    }
    auto a1 = alloc_snapshot();
    volatile uint32_t px = img.pixel(16, 16);
    (void)px;
    std::string scen = (count == 500) ? "b3_full_500" : "b3_full_2000";
    emit_record("qt6-widgets", scen, "FULL-CPU-PIXEL",
                std::move(times), a1.count - a0.count, a1.bytes - a0.bytes);
}

// ============================================================================
// B4: Partial Single-Widget Update (500 / 2,000 / 5,000 widgets)
// ============================================================================

static void run_b4_partial(int count, int samples) {
    DashboardRoot root(count);
    root.show();
    QImage img(VP_W, VP_H, QImage::Format_ARGB32_Premultiplied);
    root.render(&img);

    int target = std::min(count / 2, 40);
    QColor base_fill = (target % 2 == 0) ? CARD_EVEN : CARD_ODD;
    QRect dirty = root.cards[target]->geometry();
    QRegion dirty_region(dirty);
    uint64_t area = static_cast<uint64_t>(dirty.width()) * static_cast<uint64_t>(dirty.height());

    std::vector<double> times;
    times.reserve(samples);
    auto a0 = alloc_snapshot();
    for (int step = 0; step < samples; ++step) {
        auto t0 = std::chrono::steady_clock::now();
        root.cards[target]->fill = (step % 2 == 0) ? CARD_HOVER : base_fill;
        root.render(&img, dirty.topLeft(), dirty_region);
        times.push_back(now_us_since(t0));
    }
    auto a1 = alloc_snapshot();
    volatile uint32_t px = img.pixel(dirty.center());
    (void)px;
    std::string scen = "b4_partial_" + std::to_string(count);
    emit_record("qt6-widgets", scen, "FULL-CPU-PIXEL",
                std::move(times), a1.count - a0.count, a1.bytes - a0.bytes,
                "{\"damage_area_px\":" + std::to_string(area) + "}");
}

// ============================================================================
// B5: Virtualized Table 100,000 x 8 via QTableView + Zero-Copy QAbstractTableModel
// ============================================================================

class Virtual100kTableModel : public QAbstractTableModel {
public:
    int rowCount(const QModelIndex& = {}) const override { return 100000; }
    int columnCount(const QModelIndex& = {}) const override { return 8; }
    QVariant data(const QModelIndex& index, int role = Qt::DisplayRole) const override {
        if (!index.isValid()) return {};
        if (role == Qt::DisplayRole) {
            return QString("R%1·C%2").arg(index.row()).arg(index.column());
        }
        if (role == Qt::BackgroundRole) {
            return (index.row() % 2 == 0) ? QBrush(CARD_ODD) : QBrush(QColor(24, 33, 47));
        }
        if (role == Qt::ForegroundRole) {
            return QBrush(TEXT_LIGHT);
        }
        return {};
    }
};

static void run_b5_vtable_100k(int samples) {
    QTableView view;
    Virtual100kTableModel model;
    view.setModel(&model);
    view.setFixedSize(VP_W, VP_H);
    view.horizontalHeader()->setDefaultSectionSize(VP_W / 8);
    view.verticalHeader()->setDefaultSectionSize(28);
    view.verticalHeader()->hide();
    view.horizontalHeader()->hide();
    view.show();

    QImage img(VP_W, VP_H, QImage::Format_ARGB32_Premultiplied);
    view.viewport()->render(&img);

    std::vector<double> times;
    times.reserve(samples);
    auto a0 = alloc_snapshot();
    for (int step = 0; step < samples; ++step) {
        int top_row = (step * 17) % 99900;
        auto t0 = std::chrono::steady_clock::now();
        view.verticalScrollBar()->setValue(top_row);
        view.viewport()->render(&img);
        times.push_back(now_us_since(t0));
    }
    auto a1 = alloc_snapshot();
    volatile uint32_t px = img.pixel(40, 40);
    (void)px;
    emit_record("qt6-widgets", "b5_vtable_100k", "FULL-CPU-PIXEL",
                std::move(times), a1.count - a0.count, a1.bytes - a0.bytes);
}

// ============================================================================
// B6: Variable-Height List 10,000 via QListView + QAbstractListModel
// ============================================================================

class Virtual10kVarListModel : public QAbstractListModel {
public:
    int rowCount(const QModelIndex& = {}) const override { return 10000; }
    QVariant data(const QModelIndex& index, int role = Qt::DisplayRole) const override {
        if (!index.isValid()) return {};
        int row = index.row();
        int h = 32 + (row % 5) * 16;
        if (role == Qt::DisplayRole) {
            if (h >= 64) {
                return QString("Hạng mục #%1 (%2px)\nChi tiết phụ cho mục chiều cao biến thiên")
                    .arg(row, 5, 10, QChar('0'))
                    .arg(h);
            }
            return QString("Hạng mục #%1 (%2px)").arg(row, 5, 10, QChar('0')).arg(h);
        }
        if (role == Qt::SizeHintRole) {
            return QSize(VP_W - 24, h);
        }
        if (role == Qt::BackgroundRole) {
            return (row % 2 == 0) ? QBrush(CARD_EVEN) : QBrush(CARD_ODD);
        }
        if (role == Qt::ForegroundRole) {
            return QBrush(TEXT_LIGHT);
        }
        return {};
    }
};

static void run_b6_varlist_10k(int samples) {
    QListView view;
    Virtual10kVarListModel model;
    view.setModel(&model);
    view.setFixedSize(VP_W, VP_H);
    view.setVerticalScrollMode(QAbstractItemView::ScrollPerPixel);
    view.show();

    QImage img(VP_W, VP_H, QImage::Format_ARGB32_Premultiplied);
    view.viewport()->render(&img);

    int max_scroll = std::max(view.verticalScrollBar()->maximum(), 1);
    std::vector<double> times;
    times.reserve(samples);
    auto a0 = alloc_snapshot();
    for (int step = 0; step < samples; ++step) {
        int val = (step * 113) % max_scroll;
        auto t0 = std::chrono::steady_clock::now();
        view.verticalScrollBar()->setValue(val);
        view.viewport()->render(&img);
        times.push_back(now_us_since(t0));
    }
    auto a1 = alloc_snapshot();
    volatile uint32_t px = img.pixel(40, 40);
    (void)px;
    emit_record("qt6-widgets", "b6_varlist_10k", "FULL-CPU-PIXEL",
                std::move(times), a1.count - a0.count, a1.bytes - a0.bytes);
}

// ============================================================================
// B7: 100,000-Line Code Editor via Built-in `QPlainTextEdit` (Qt Creator engine!)
// ============================================================================

static void run_b7_editor_100k(int samples) {
    QString doc;
    doc.reserve(100000 * 64);
    for (int i = 0; i < 100000; ++i) {
        doc.append(QString("pub fn item_%1(val: u64) -> u64 { val + %2 } // Dòng #%2\n")
                       .arg(i, 6, 10, QChar('0'))
                       .arg(i));
    }

    QPlainTextEdit edit;
    edit.setFixedSize(VP_W, VP_H);
    edit.setLineWrapMode(QPlainTextEdit::NoWrap);
    QFont mono("monospace", 10);
    edit.setFont(mono);
    edit.setPlainText(doc);
    edit.show();

    // Jump to line 50,010
    QTextBlock blk = edit.document()->findBlockByNumber(50010);
    QTextCursor cur(blk);
    cur.movePosition(QTextCursor::EndOfBlock);
    edit.setTextCursor(cur);
    edit.centerCursor();

    QImage img(VP_W, VP_H, QImage::Format_ARGB32_Premultiplied);
    edit.viewport()->render(&img);

    auto a0 = alloc_snapshot();

    // 1. Typing 1 char on line 50,010 + dirty-line repaint
    std::vector<double> typing_us;
    typing_us.reserve(samples);
    for (int i = 0; i < samples; ++i) {
        auto t0 = std::chrono::steady_clock::now();
        QTextCursor c = edit.textCursor();
        if (i % 2 == 0) {
            c.insertText(QStringLiteral("a"));
        } else {
            c.deletePreviousChar();
        }
        edit.setTextCursor(c);
        QRect line_rect = edit.cursorRect();
        line_rect.setLeft(0);
        line_rect.setWidth(VP_W);
        edit.viewport()->render(&img, line_rect.topLeft(), QRegion(line_rect));
        typing_us.push_back(now_us_since(t0));
    }

    // 2. Caret blink (exact cursorRect dirty repaint)
    QRect caret_rect = edit.cursorRect();
    if (caret_rect.width() < 2) caret_rect.setWidth(2);
    uint64_t caret_area = static_cast<uint64_t>(caret_rect.width()) * static_cast<uint64_t>(caret_rect.height());
    std::vector<double> caret_us;
    caret_us.reserve(samples);
    for (int i = 0; i < samples; ++i) {
        auto t0 = std::chrono::steady_clock::now();
        edit.setCursorWidth((i % 2 == 0) ? 2 : 0);
        edit.viewport()->render(&img, caret_rect.topLeft(), QRegion(caret_rect));
        caret_us.push_back(now_us_since(t0));
    }

    // 3. Scroll to cold lines
    std::vector<double> scroll_us;
    scroll_us.reserve(samples);
    for (int i = 0; i < samples; ++i) {
        int top = 10000 + (i * 3) % 80000;
        auto t0 = std::chrono::steady_clock::now();
        edit.verticalScrollBar()->setValue(top);
        edit.viewport()->render(&img);
        scroll_us.push_back(now_us_since(t0));
    }

    auto a1 = alloc_snapshot();
    uint64_t total_iters = static_cast<uint64_t>(samples * 3);
    uint64_t avg_a = (a1.count - a0.count) / total_iters;
    uint64_t avg_b = (a1.bytes - a0.bytes) / total_iters;

    emit_record("qt6-widgets", "b7_editor_typing", "FULL-CPU-PIXEL",
                std::move(typing_us), avg_a * samples, avg_b * samples);
    emit_record("qt6-widgets", "b7_editor_caret_blink", "FULL-CPU-PIXEL",
                std::move(caret_us), avg_a * samples, avg_b * samples,
                "{\"caret_damage_area_px\":" + std::to_string(caret_area) + "}");
    emit_record("qt6-widgets", "b7_editor_scroll", "FULL-CPU-PIXEL",
                std::move(scroll_us), avg_a * samples, avg_b * samples);
}

// ============================================================================
// B8: Accessibility Tree Traversal via `QAccessible::queryAccessibleInterface`
// ============================================================================

static void run_b8_a11y(int count, int samples) {
    QWidget root;
    root.setFixedSize(VP_W, VP_H);
    root.setAccessibleName(QStringLiteral("Root Window"));
    for (int i = 0; i < count; ++i) {
        QWidget* w = nullptr;
        if (i % 3 == 0) {
            w = new QPushButton(QString("Điều khiển #%1").arg(i, 3, 10, QChar('0')), &root);
        } else if (i % 3 == 1) {
            auto* cb = new QCheckBox(QString("Điều khiển #%1").arg(i, 3, 10, QChar('0')), &root);
            cb->setChecked(i % 2 == 0);
            w = cb;
        } else {
            auto* sl = new QSlider(Qt::Horizontal, &root);
            sl->setAccessibleName(QString("Điều khiển #%1").arg(i, 3, 10, QChar('0')));
            sl->setValue(i % 100);
            w = sl;
        }
        w->setGeometry((i % 10) * 124 + 8, (i / 10) * 32 + 8, 118, 28);
    }
    root.show();
    QAccessible::setActive(true);

    int visited = 0;
    std::vector<double> times;
    times.reserve(samples);
    auto a0 = alloc_snapshot();
    for (int s = 0; s < samples; ++s) {
        auto t0 = std::chrono::steady_clock::now();
        QAccessibleInterface* iface = QAccessible::queryAccessibleInterface(&root);
        int cnt = 0;
        if (iface) {
            int n = iface->childCount();
            for (int i = 0; i < n; ++i) {
                QAccessibleInterface* ch = iface->child(i);
                if (ch && ch->isValid()) {
                    volatile int role = static_cast<int>(ch->role());
                    QString name = ch->text(QAccessible::Name);
                    auto st = ch->state();
                    QVariant val;
                    if (auto* vi = ch->valueInterface()) {
                        val = vi->currentValue();
                    }
                    (void)role;
                    (void)name;
                    (void)st;
                    (void)val;
                    ++cnt;
                }
            }
        }
        visited = cnt;
        times.push_back(now_us_since(t0));
    }
    auto a1 = alloc_snapshot();
    std::string scen = (count == 100) ? "b8_a11y_100" : "b8_a11y_500";
    emit_record("qt6-a11y", scen, "QT6-QACCESSIBLE",
                std::move(times), a1.count - a0.count, a1.bytes - a0.bytes,
                "{\"accessible_nodes\":" + std::to_string(visited) + "}");
}

// ============================================================================
// B9: 100 Concurrent Springs (QPainter Fast Path) & 500-Node QWidget Tree Churn
// ============================================================================

static void run_b9_springs_100(int samples) {
    QImage img(VP_W, VP_H, QImage::Format_ARGB32_Premultiplied);
    QColor fills[100];
    for (int i = 0; i < 100; ++i) {
        fills[i] = QColor(50 + ((i * 2) % 180), 130, 240);
    }
    float pos[100] = {};
    float vel[100] = {};

    std::vector<double> times;
    times.reserve(samples);
    auto a0 = alloc_snapshot();
    for (int step = 0; step < samples; ++step) {
        float target = ((step / 30) % 2 == 0) ? 80.0f : 0.0f;
        auto t0 = std::chrono::steady_clock::now();
        QPainter p(&img);
        p.setRenderHint(QPainter::Antialiasing, true);
        p.fillRect(0, 0, VP_W, VP_H, BG_COLOR);
        p.setPen(Qt::NoPen);
        for (int i = 0; i < 100; ++i) {
            float force = (target - pos[i]) * 180.0f - vel[i] * 18.0f;
            vel[i] += force * (1.0f / 60.0f);
            pos[i] += vel[i] * (1.0f / 60.0f);
            float x = static_cast<float>(i % 10) * 120.0f + 16.0f + pos[i];
            float y = static_cast<float>(i / 10) * 68.0f + 16.0f;
            p.setBrush(fills[i]);
            p.drawRoundedRect(QRectF(x, y, 48.0, 24.0), 6.0, 6.0);
        }
        p.end();
        times.push_back(now_us_since(t0));
    }
    auto a1 = alloc_snapshot();
    volatile uint32_t px = img.pixel(24, 24);
    (void)px;
    emit_record("qt6-widgets", "b9_springs_100", "FULL-CPU-PIXEL",
                std::move(times), a1.count - a0.count, a1.bytes - a0.bytes);
}

static void run_b9_churn_500(int samples) {
    QWidget root;
    root.setFixedSize(VP_W, VP_H);
    root.show();
    std::vector<QString> labels(500);
    for (int i = 0; i < 500; ++i) {
        labels[i] = QString("Item #%1").arg(i, 3, 10, QChar('0'));
    }
    QImage img(VP_W, VP_H, QImage::Format_ARGB32_Premultiplied);
    std::vector<CardWidget*> current;

    auto rebuild = [&](bool mode_a) {
        for (auto* c : current) delete c;
        current.clear();
        current.reserve(500);
        for (int i = 0; i < 500; ++i) {
            auto* c = new CardWidget(&root);
            c->label = labels[i];
            if (mode_a) {
                c->fill = CARD_EVEN;
                c->setGeometry((i % 11) * 114 + 6, (i / 11) * 34 + 6, 110, 30);
            } else {
                c->fill = CARD_ODD;
                c->setGeometry((i % 20) * 64, (i / 20) * 28, 62, 26);
            }
            c->show();
            current.push_back(c);
        }
        root.render(&img);
    };

    rebuild(true);
    std::vector<double> times;
    times.reserve(samples);
    auto a0 = alloc_snapshot();
    for (int step = 0; step < samples; ++step) {
        auto t0 = std::chrono::steady_clock::now();
        rebuild(step % 2 == 0);
        times.push_back(now_us_since(t0));
    }
    auto a1 = alloc_snapshot();
    for (auto* c : current) delete c;
    emit_record("qt6-widgets", "b9_churn_500", "FULL-CPU-PIXEL",
                std::move(times), a1.count - a0.count, a1.bytes - a0.bytes);
}

static void run_smoke() {
    DashboardRoot root(500);
    root.show();
    QImage img(VP_W, VP_H, QImage::Format_ARGB32_Premultiplied);
    root.render(&img);
    volatile uint32_t px = img.pixel(16, 16);
    (void)px;
    std::cout << "{\"peak_rss_mb\":" << std::fixed << std::setprecision(3) << read_vm_hwm_mb() << "}\n";
}

int main(int argc, char* argv[]) {
    if (argc < 2) {
        std::cerr << "Usage: bench_qt6_widgets <scenario> [samples]\n";
        return 2;
    }
    QApplication app(argc, argv);
    std::string scenario = argv[1];
    int samples = (argc >= 3) ? std::atoi(argv[2]) : 40;

    if (scenario == "smoke") {
        run_smoke();
    } else if (scenario == "b2_input_100") {
        run_b2_input_100(samples);
    } else if (scenario == "b3_full_500") {
        run_b3_full(500, samples);
    } else if (scenario == "b3_full_2000") {
        run_b3_full(2000, samples);
    } else if (scenario == "b4_partial_500") {
        run_b4_partial(500, samples);
    } else if (scenario == "b4_partial_2000") {
        run_b4_partial(2000, samples);
    } else if (scenario == "b4_partial_5000") {
        run_b4_partial(5000, samples);
    } else if (scenario == "b5_vtable_100k") {
        run_b5_vtable_100k(samples);
    } else if (scenario == "b6_varlist_10k") {
        run_b6_varlist_10k(samples);
    } else if (scenario == "b7_editor_100k") {
        run_b7_editor_100k(samples);
    } else if (scenario == "b8_a11y_100") {
        run_b8_a11y(100, samples);
    } else if (scenario == "b8_a11y_500") {
        run_b8_a11y(500, samples);
    } else if (scenario == "b9_springs_100") {
        run_b9_springs_100(samples);
    } else if (scenario == "b9_churn_500") {
        run_b9_churn_500(samples);
    } else {
        std::cerr << "Unknown scenario: " << scenario << "\n";
        return 2;
    }
    return 0;
}
