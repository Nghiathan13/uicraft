// Phase 1.5 — Qt 6.12.1 Quick GPU Scene Graph (QQuickRenderControl + QRhi Vulkan AMD RADV)
// ScopeTag: [FULL-GPU-SYNC] (real offscreen Vulkan QRhiTexture + rhi->finish(), zero CPU readback)

#include "common.hpp"

#include <QAbstractListModel>
#include <QColor>
#include <QGuiApplication>
#include <QQmlComponent>
#include <QQmlContext>
#include <QQmlEngine>
#include <QQuickItem>
#include <QQuickRenderControl>
#include <QQuickRenderTarget>
#include <QQuickWindow>
#include <QSGRendererInterface>
#include <rhi/qrhi.h>

static constexpr int VP_W = 1280;
static constexpr int VP_H = 720;

static const QColor CARD_EVEN(30, 58, 138);
static const QColor CARD_ODD(30, 41, 59);
static const QColor CARD_HOVER(59, 130, 246);

// ============================================================================
// Models exposed to Qt Quick Scene Graph
// ============================================================================

class CardModel : public QAbstractListModel {
    Q_OBJECT
public:
    enum Roles { LabelRole = Qt::UserRole + 1, FillRole };
    struct Card {
        QString label;
        QColor fill;
    };
    std::vector<Card> items;

    int rowCount(const QModelIndex& = {}) const override { return static_cast<int>(items.size()); }
    QVariant data(const QModelIndex& idx, int role) const override {
        if (!idx.isValid() || idx.row() < 0 || idx.row() >= static_cast<int>(items.size())) return {};
        const auto& c = items[idx.row()];
        if (role == LabelRole) return c.label;
        if (role == FillRole) return c.fill;
        return {};
    }
    QHash<int, QByteArray> roleNames() const override {
        return {{LabelRole, "label"}, {FillRole, "fill"}};
    }

    void updateAll(const std::vector<QString>& labels, int flip) {
        const int n = static_cast<int>(items.size());
        for (int i = 0; i < n; ++i) {
            items[i].label = labels[i];
            items[i].fill = ((i + flip) % 2 == 0) ? CARD_EVEN : CARD_ODD;
        }
        emit dataChanged(index(0), index(n - 1), {LabelRole, FillRole});
    }

    void updateSingleFill(int row, const QColor& fill) {
        items[row].fill = fill;
        emit dataChanged(index(row), index(row), {FillRole});
    }
};

class Virtual100kTableModel : public QAbstractListModel {
    Q_OBJECT
public:
    enum Roles {
        EvenRole = Qt::UserRole + 1,
        C0, C1, C2, C3, C4, C5, C6, C7
    };
    int rowCount(const QModelIndex& = {}) const override { return 100000; }
    QVariant data(const QModelIndex& idx, int role) const override {
        if (!idx.isValid()) return {};
        int r = idx.row();
        if (role == EvenRole) return (r % 2 == 0);
        int c = role - C0;
        if (c >= 0 && c < 8) return QString("R%1·C%2").arg(r).arg(c);
        return {};
    }
    QHash<int, QByteArray> roleNames() const override {
        return {
            {EvenRole, "even"},
            {C0, "c0"}, {C1, "c1"}, {C2, "c2"}, {C3, "c3"},
            {C4, "c4"}, {C5, "c5"}, {C6, "c6"}, {C7, "c7"},
        };
    }
};

class Virtual10kVarModel : public QAbstractListModel {
    Q_OBJECT
public:
    enum Roles { HeightRole = Qt::UserRole + 1, EvenRole, TitleRole, SubRole };
    int rowCount(const QModelIndex& = {}) const override { return 10000; }
    QVariant data(const QModelIndex& idx, int role) const override {
        if (!idx.isValid()) return {};
        int r = idx.row();
        int h = 32 + (r % 5) * 16;
        if (role == HeightRole) return h;
        if (role == EvenRole) return (r % 2 == 0);
        if (role == TitleRole) return QString("Hạng mục #%1 (%2px)").arg(r, 5, 10, QChar('0')).arg(h);
        if (role == SubRole) return (h >= 64) ? QStringLiteral("Chi tiết phụ cho mục chiều cao biến thiên") : QString();
        return {};
    }
    QHash<int, QByteArray> roleNames() const override {
        return {{HeightRole, "itemH"}, {EvenRole, "even"}, {TitleRole, "title"}, {SubRole, "sub"}};
    }
};

class EditorModel : public QAbstractListModel {
    Q_OBJECT
public:
    enum Roles { LineNoRole = Qt::UserRole + 1, CodeRole, ActiveRole };
    struct Line {
        QString no;
        QString code;
        bool active;
    };
    std::vector<Line> visible;

    int rowCount(const QModelIndex& = {}) const override { return static_cast<int>(visible.size()); }
    QVariant data(const QModelIndex& idx, int role) const override {
        if (!idx.isValid()) return {};
        const auto& l = visible[idx.row()];
        if (role == LineNoRole) return l.no;
        if (role == CodeRole) return l.code;
        if (role == ActiveRole) return l.active;
        return {};
    }
    QHash<int, QByteArray> roleNames() const override {
        return {{LineNoRole, "lineNo"}, {CodeRole, "code"}, {ActiveRole, "isActive"}};
    }

    void setRow(int row, const QString& no, const QString& code, bool active) {
        visible[row] = {no, code, active};
        emit dataChanged(index(row), index(row), {LineNoRole, CodeRole, ActiveRole});
    }
    void emitAll() {
        emit dataChanged(index(0), index(static_cast<int>(visible.size()) - 1), {LineNoRole, CodeRole, ActiveRole});
    }
};

class SpringsModel : public QAbstractListModel {
    Q_OBJECT
public:
    enum Roles { XRole = Qt::UserRole + 1, YRole, FillRole };
    struct Item {
        float x;
        float y;
        QColor fill;
    };
    std::vector<Item> items;

    int rowCount(const QModelIndex& = {}) const override { return static_cast<int>(items.size()); }
    QVariant data(const QModelIndex& idx, int role) const override {
        if (!idx.isValid()) return {};
        const auto& s = items[idx.row()];
        if (role == XRole) return s.x;
        if (role == YRole) return s.y;
        if (role == FillRole) return s.fill;
        return {};
    }
    QHash<int, QByteArray> roleNames() const override {
        return {{XRole, "rx"}, {YRole, "ry"}, {FillRole, "fill"}};
    }
    void notifyAll() {
        emit dataChanged(index(0), index(static_cast<int>(items.size()) - 1), {XRole});
    }
};

// ============================================================================
// Headless Offscreen Vulkan QQuickRenderControl Harness
// ============================================================================

struct QuickVulkanHarness {
    QQuickRenderControl renderControl;
    QQuickWindow window;
    QQmlEngine engine;
    QRhi* rhi = nullptr;
    QRhiTexture* colorTex = nullptr;
    QRhiTextureRenderTarget* rt = nullptr;
    QRhiRenderPassDescriptor* rp = nullptr;
    QQuickItem* rootItem = nullptr;

    QuickVulkanHarness() : window(&renderControl) {
        window.setColor(QColor(15, 23, 42));
        window.resize(VP_W, VP_H);

        if (!renderControl.initialize()) {
            std::cerr << "QQuickRenderControl::initialize() failed\n";
            std::exit(1);
        }
        rhi = renderControl.rhi();
        if (!rhi) {
            std::cerr << "QRhi is null after initialize()\n";
            std::exit(1);
        }
        colorTex = rhi->newTexture(
            QRhiTexture::RGBA8,
            QSize(VP_W, VP_H),
            1,
            QRhiTexture::RenderTarget | QRhiTexture::UsedAsTransferSource
        );
        if (!colorTex->create()) {
            std::cerr << "Failed to create offscreen QRhiTexture\n";
            std::exit(1);
        }
        rt = rhi->newTextureRenderTarget({colorTex});
        rp = rt->newCompatibleRenderPassDescriptor();
        rt->setRenderPassDescriptor(rp);
        if (!rt->create()) {
            std::cerr << "Failed to create QRhiTextureRenderTarget\n";
            std::exit(1);
        }
        window.setRenderTarget(QQuickRenderTarget::fromRhiRenderTarget(rt));
    }

    ~QuickVulkanHarness() {
        delete rootItem;
        renderControl.invalidate();
        delete rp;
        delete rt;
        delete colorTex;
    }

    void loadQml(const QByteArray& qmlSource) {
        QQmlComponent comp(&engine);
        comp.setData(qmlSource, QUrl(QStringLiteral("qrc:/bench.qml")));
        if (comp.isError()) {
            std::cerr << "QML error: " << comp.errorString().toStdString() << "\n";
            std::exit(1);
        }
        rootItem = qobject_cast<QQuickItem*>(comp.create());
        if (!rootItem) {
            std::cerr << "Failed to instantiate QML root item\n";
            std::exit(1);
        }
        rootItem->setParentItem(window.contentItem());
        rootItem->setSize(QSizeF(VP_W, VP_H));
    }

    void renderFrame() {
        renderControl.polishItems();
        renderControl.beginFrame();
        renderControl.sync();
        renderControl.render();
        renderControl.endFrame();
        rhi->finish();
    }
};

// ============================================================================
// Scenarios
// ============================================================================

static const char* QML_DASHBOARD = R"(
import QtQuick
Item {
    width: 1280; height: 720
    Repeater {
        model: cardModel
        Rectangle {
            x: (index % 10) * 126 + 8
            y: Math.floor(index / 10) * 42 + 8
            width: 118; height: 34; radius: 8
            border.width: 1.5; border.color: "#475569"
            color: model.fill
            Text {
                anchors.centerIn: parent
                text: model.label
                color: "#f8fafc"
                font.pixelSize: 13
            }
        }
    }
}
)";

static void run_b3_full(int count, int samples) {
    QuickVulkanHarness h;
    CardModel model;
    model.items.reserve(count);
    std::vector<QString> labels_a(count), labels_b(count);
    for (int i = 0; i < count; ++i) {
        labels_a[i] = QString("Nút #%1").arg(i, 4, 10, QChar('0'));
        labels_b[i] = QString("Mục #%1").arg(i, 4, 10, QChar('0'));
        model.items.push_back({labels_a[i], (i % 2 == 0) ? CARD_EVEN : CARD_ODD});
    }
    h.engine.rootContext()->setContextProperty(QStringLiteral("cardModel"), &model);
    h.loadQml(QML_DASHBOARD);
    h.renderFrame();

    std::vector<double> times;
    times.reserve(samples);
    auto a0 = alloc_snapshot();
    for (int step = 1; step <= samples; ++step) {
        int flip = step % 2;
        auto t0 = std::chrono::steady_clock::now();
        model.updateAll((flip == 0) ? labels_a : labels_b, flip);
        h.renderFrame();
        times.push_back(now_us_since(t0));
    }
    auto a1 = alloc_snapshot();
    std::string scen = (count == 500) ? "b3_full_500" : "b3_full_2000";
    emit_record("qt6-quick-gpu", scen, "FULL-GPU-SYNC",
                std::move(times), a1.count - a0.count, a1.bytes - a0.bytes);
}

static void run_b4_partial(int count, int samples) {
    QuickVulkanHarness h;
    CardModel model;
    model.items.reserve(count);
    for (int i = 0; i < count; ++i) {
        model.items.push_back({QString("Nút #%1").arg(i, 4, 10, QChar('0')), (i % 2 == 0) ? CARD_EVEN : CARD_ODD});
    }
    h.engine.rootContext()->setContextProperty(QStringLiteral("cardModel"), &model);
    h.loadQml(QML_DASHBOARD);
    h.renderFrame();

    int target = std::min(count / 2, 40);
    QColor base_fill = (target % 2 == 0) ? CARD_EVEN : CARD_ODD;

    std::vector<double> times;
    times.reserve(samples);
    auto a0 = alloc_snapshot();
    for (int step = 0; step < samples; ++step) {
        auto t0 = std::chrono::steady_clock::now();
        model.updateSingleFill(target, (step % 2 == 0) ? CARD_HOVER : base_fill);
        h.renderFrame();
        times.push_back(now_us_since(t0));
    }
    auto a1 = alloc_snapshot();
    std::string scen = "b4_partial_" + std::to_string(count);
    emit_record("qt6-quick-gpu", scen, "FULL-GPU-SYNC",
                std::move(times), a1.count - a0.count, a1.bytes - a0.bytes,
                "{\"damage_area_px\":921600}");
}

static const char* QML_VTABLE = R"(
import QtQuick
ListView {
    id: lv
    width: 1280; height: 720
    clip: true
    model: tableModel
    delegate: Rectangle {
        width: 1280; height: 28
        color: model.even ? "#1e293b" : "#18212f"
        Text { x: 8;    width: 152; height: 28; text: model.c0; color: "#f8fafc"; font.pixelSize: 13; verticalAlignment: Text.AlignVCenter }
        Text { x: 168;  width: 152; height: 28; text: model.c1; color: "#f8fafc"; font.pixelSize: 13; verticalAlignment: Text.AlignVCenter }
        Text { x: 328;  width: 152; height: 28; text: model.c2; color: "#f8fafc"; font.pixelSize: 13; verticalAlignment: Text.AlignVCenter }
        Text { x: 488;  width: 152; height: 28; text: model.c3; color: "#f8fafc"; font.pixelSize: 13; verticalAlignment: Text.AlignVCenter }
        Text { x: 648;  width: 152; height: 28; text: model.c4; color: "#f8fafc"; font.pixelSize: 13; verticalAlignment: Text.AlignVCenter }
        Text { x: 808;  width: 152; height: 28; text: model.c5; color: "#f8fafc"; font.pixelSize: 13; verticalAlignment: Text.AlignVCenter }
        Text { x: 968;  width: 152; height: 28; text: model.c6; color: "#f8fafc"; font.pixelSize: 13; verticalAlignment: Text.AlignVCenter }
        Text { x: 1128; width: 152; height: 28; text: model.c7; color: "#f8fafc"; font.pixelSize: 13; verticalAlignment: Text.AlignVCenter }
    }
}
)";

static void run_b5_vtable_100k(int samples) {
    QuickVulkanHarness h;
    Virtual100kTableModel model;
    h.engine.rootContext()->setContextProperty(QStringLiteral("tableModel"), &model);
    h.loadQml(QML_VTABLE);
    h.renderFrame();

    std::vector<double> times;
    times.reserve(samples);
    auto a0 = alloc_snapshot();
    for (int step = 0; step < samples; ++step) {
        int top_row = (step * 17) % 99900;
        auto t0 = std::chrono::steady_clock::now();
        h.rootItem->setProperty("contentY", static_cast<qreal>(top_row * 28));
        h.renderFrame();
        times.push_back(now_us_since(t0));
    }
    auto a1 = alloc_snapshot();
    emit_record("qt6-quick-gpu", "b5_vtable_100k", "FULL-GPU-SYNC",
                std::move(times), a1.count - a0.count, a1.bytes - a0.bytes);
}

static const char* QML_VARLIST = R"(
import QtQuick
ListView {
    width: 1280; height: 720
    clip: true
    model: varModel
    delegate: Rectangle {
        width: 1264; height: model.itemH; radius: 6
        border.width: 1; border.color: "#475569"
        color: model.even ? "#1e3a8a" : "#1e293b"
        Text { x: 12; y: 4; text: model.title; color: "#f8fafc"; font.pixelSize: 13 }
        Text { x: 12; y: 22; visible: model.sub.length > 0; text: model.sub; color: "#cbd5e1"; font.pixelSize: 12 }
    }
}
)";

static void run_b6_varlist_10k(int samples) {
    QuickVulkanHarness h;
    Virtual10kVarModel model;
    h.engine.rootContext()->setContextProperty(QStringLiteral("varModel"), &model);
    h.loadQml(QML_VARLIST);
    h.renderFrame();

    std::vector<double> times;
    times.reserve(samples);
    auto a0 = alloc_snapshot();
    for (int step = 0; step < samples; ++step) {
        qreal y = static_cast<qreal>((step * 113) % 500000);
        auto t0 = std::chrono::steady_clock::now();
        h.rootItem->setProperty("contentY", y);
        h.renderFrame();
        times.push_back(now_us_since(t0));
    }
    auto a1 = alloc_snapshot();
    emit_record("qt6-quick-gpu", "b6_varlist_10k", "FULL-GPU-SYNC",
                std::move(times), a1.count - a0.count, a1.bytes - a0.bytes);
}

static const char* QML_EDITOR = R"(
import QtQuick
Item {
    id: root
    property bool caretOn: true
    width: 1280; height: 720
    Repeater {
        model: editorModel
        Rectangle {
            x: 0; y: index * 20; width: 1280; height: 20
            color: model.isActive ? "#1e293b" : "#0f172a"
            Rectangle {
                x: 0; y: 0; width: 64; height: 20; color: "#111827"
                Text { x: 8; width: 48; height: 20; text: model.lineNo; color: "#64748b"; font.family: "monospace"; font.pixelSize: 13; verticalAlignment: Text.AlignVCenter }
            }
            Text {
                x: 72; y: 0; width: 1180; height: 20; text: model.code; color: "#f8fafc"; font.family: "monospace"; font.pixelSize: 13; verticalAlignment: Text.AlignVCenter
            }
            Rectangle {
                visible: model.isActive
                x: 520; y: 1; width: 2; height: 18
                color: root.caretOn ? "#38bdf8" : "#1e293b"
            }
        }
    }
}
)";

static void run_b7_editor_100k(int samples) {
    std::vector<QString> lines;
    lines.reserve(100000);
    for (int i = 0; i < 100000; ++i) {
        lines.push_back(QString("pub fn item_%1(val: u64) -> u64 { val + %2 } // Dòng #%2")
                            .arg(i, 6, 10, QChar('0'))
                            .arg(i));
    }

    QuickVulkanHarness h;
    EditorModel model;
    model.visible.resize(36);
    for (int off = 0; off < 36; ++off) {
        int idx = 50000 + off;
        model.visible[off] = {QString::number(idx + 1), lines[idx], off == 10};
    }
    h.engine.rootContext()->setContextProperty(QStringLiteral("editorModel"), &model);
    h.loadQml(QML_EDITOR);
    h.renderFrame();

    auto a0 = alloc_snapshot();

    std::vector<double> typing_us;
    typing_us.reserve(samples);
    for (int i = 0; i < samples; ++i) {
        auto t0 = std::chrono::steady_clock::now();
        if (i % 2 == 0) lines[50010].append(QChar('a'));
        else lines[50010].chop(1);
        model.setRow(10, QStringLiteral("50011"), lines[50010], true);
        h.renderFrame();
        typing_us.push_back(now_us_since(t0));
    }

    std::vector<double> caret_us;
    caret_us.reserve(samples);
    for (int i = 0; i < samples; ++i) {
        auto t0 = std::chrono::steady_clock::now();
        h.rootItem->setProperty("caretOn", (i % 2 == 0));
        h.renderFrame();
        caret_us.push_back(now_us_since(t0));
    }

    std::vector<double> scroll_us;
    scroll_us.reserve(samples);
    for (int i = 0; i < samples; ++i) {
        int top = 10000 + (i * 3) % 80000;
        auto t0 = std::chrono::steady_clock::now();
        for (int off = 0; off < 36; ++off) {
            int idx = top + off;
            model.visible[off] = {QString::number(idx + 1), lines[idx], off == 10};
        }
        model.emitAll();
        h.renderFrame();
        scroll_us.push_back(now_us_since(t0));
    }

    auto a1 = alloc_snapshot();
    uint64_t total_iters = static_cast<uint64_t>(samples * 3);
    uint64_t avg_a = (a1.count - a0.count) / total_iters;
    uint64_t avg_b = (a1.bytes - a0.bytes) / total_iters;

    emit_record("qt6-quick-gpu", "b7_editor_typing", "FULL-GPU-SYNC",
                std::move(typing_us), avg_a * samples, avg_b * samples);
    emit_record("qt6-quick-gpu", "b7_editor_caret_blink", "FULL-GPU-SYNC",
                std::move(caret_us), avg_a * samples, avg_b * samples,
                "{\"caret_damage_area_px\":921600}");
    emit_record("qt6-quick-gpu", "b7_editor_scroll", "FULL-GPU-SYNC",
                std::move(scroll_us), avg_a * samples, avg_b * samples);
}

static const char* QML_SPRINGS = R"(
import QtQuick
Item {
    width: 1280; height: 720
    Repeater {
        model: springsModel
        Rectangle {
            x: model.rx; y: model.ry; width: 48; height: 24; radius: 6
            color: model.fill
        }
    }
}
)";

static void run_b9_springs_100(int samples) {
    QuickVulkanHarness h;
    SpringsModel model;
    model.items.reserve(100);
    for (int i = 0; i < 100; ++i) {
        model.items.push_back({
            static_cast<float>(i % 10) * 120.0f + 16.0f,
            static_cast<float>(i / 10) * 68.0f + 16.0f,
            QColor(50 + ((i * 2) % 180), 130, 240)
        });
    }
    h.engine.rootContext()->setContextProperty(QStringLiteral("springsModel"), &model);
    h.loadQml(QML_SPRINGS);
    h.renderFrame();

    float pos[100] = {};
    float vel[100] = {};
    std::vector<double> times;
    times.reserve(samples);
    auto a0 = alloc_snapshot();
    for (int step = 0; step < samples; ++step) {
        float target = ((step / 30) % 2 == 0) ? 80.0f : 0.0f;
        auto t0 = std::chrono::steady_clock::now();
        for (int i = 0; i < 100; ++i) {
            float force = (target - pos[i]) * 180.0f - vel[i] * 18.0f;
            vel[i] += force * (1.0f / 60.0f);
            pos[i] += vel[i] * (1.0f / 60.0f);
            model.items[i].x = static_cast<float>(i % 10) * 120.0f + 16.0f + pos[i];
        }
        model.notifyAll();
        h.renderFrame();
        times.push_back(now_us_since(t0));
    }
    auto a1 = alloc_snapshot();
    emit_record("qt6-quick-gpu", "b9_springs_100", "FULL-GPU-SYNC",
                std::move(times), a1.count - a0.count, a1.bytes - a0.bytes);
}

static const char* QML_CHURN = R"(
import QtQuick
Item {
    id: root
    property bool modeA: true
    width: 1280; height: 720
    Loader {
        anchors.fill: parent
        sourceComponent: root.modeA ? compA : compB
    }
    Component {
        id: compA
        Item {
            Repeater {
                model: 500
                Rectangle {
                    x: (index % 11) * 114 + 6; y: Math.floor(index / 11) * 34 + 6
                    width: 110; height: 30; radius: 6; color: "#1e3a8a"
                    border.width: 1; border.color: "#475569"
                    Text { anchors.centerIn: parent; text: "Item #" + index; color: "#f8fafc"; font.pixelSize: 12 }
                }
            }
        }
    }
    Component {
        id: compB
        Item {
            Repeater {
                model: 500
                Rectangle {
                    x: (index % 20) * 64; y: Math.floor(index / 20) * 28
                    width: 62; height: 26; radius: 4; color: "#1e293b"
                    border.width: 1; border.color: "#475569"
                    Text { anchors.centerIn: parent; text: "Item #" + index; color: "#f8fafc"; font.pixelSize: 11 }
                }
            }
        }
    }
}
)";

static void run_b9_churn_500(int samples) {
    QuickVulkanHarness h;
    h.loadQml(QML_CHURN);
    h.renderFrame();

    std::vector<double> times;
    times.reserve(samples);
    auto a0 = alloc_snapshot();
    for (int step = 0; step < samples; ++step) {
        auto t0 = std::chrono::steady_clock::now();
        h.rootItem->setProperty("modeA", (step % 2 == 0));
        h.renderFrame();
        times.push_back(now_us_since(t0));
    }
    auto a1 = alloc_snapshot();
    emit_record("qt6-quick-gpu", "b9_churn_500", "FULL-GPU-SYNC",
                std::move(times), a1.count - a0.count, a1.bytes - a0.bytes);
}

static void run_smoke() {
    QuickVulkanHarness h;
    CardModel model;
    for (int i = 0; i < 500; ++i) {
        model.items.push_back({QString("Nút #%1").arg(i, 4, 10, QChar('0')), (i % 2 == 0) ? CARD_EVEN : CARD_ODD});
    }
    h.engine.rootContext()->setContextProperty(QStringLiteral("cardModel"), &model);
    h.loadQml(QML_DASHBOARD);
    h.renderFrame();
    std::cout << "{\"peak_rss_mb\":" << std::fixed << std::setprecision(3) << read_vm_hwm_mb()
              << ",\"rhi_backend\":\"" << h.rhi->backendName()
              << "\",\"gpu_device\":\"" << h.rhi->driverInfo().deviceName.constData() << "\"}\n";
}

int main(int argc, char* argv[]) {
    if (argc < 2) {
        std::cerr << "Usage: bench_qt6_quick <scenario> [samples]\n";
        return 2;
    }
    const char* api_env = std::getenv("QT6_BENCH_API");
    if (api_env && std::strcmp(api_env, "vulkan") == 0) {
        QQuickWindow::setGraphicsApi(QSGRendererInterface::Vulkan);
    } else {
        QQuickWindow::setGraphicsApi(QSGRendererInterface::OpenGL);
    }
    QGuiApplication app(argc, argv);
    std::string scenario = argv[1];
    int samples = (argc >= 3) ? std::atoi(argv[2]) : 40;

    if (scenario == "smoke") {
        run_smoke();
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

#include "bench_qt6_quick.moc"
