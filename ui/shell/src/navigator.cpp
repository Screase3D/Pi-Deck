#include "navigator.h"

#include <QCoreApplication>
#include <QKeyEvent>
#include <QPropertyAnimation>
#include <QQmlEngine>
#include <QQuickWindow>
#include <algorithm>
#include <iterator>
#include <limits>

namespace {

void collect(QQuickItem *item, QList<QQuickItem *> &found)
{
    if (!item || !item->isVisible() || !item->isEnabled()) {
        return;
    }
    if (item->activeFocusOnTab()) {
        found << item;
    }
    const auto children = item->childItems();
    for (auto *child : children) {
        collect(child, found);
    }
}

QRectF area(const QQuickItem *item)
{
    return item->mapRectToScene(QRectF(0, 0, item->width(), item->height()));
}

QQuickItem *flickableAround(const QQuickItem *item)
{
    auto *parent = item->parentItem();
    while (parent && !parent->inherits("QQuickFlickable")) {
        parent = parent->parentItem();
    }
    return parent;
}

/// Gap between two ranges, 0 if they overlap.
qreal gap(qreal a1, qreal a2, qreal b1, qreal b2)
{
    return qMax(0.0, qMax(b1 - a2, a1 - b2));
}

/// The item to go to from `current`, nothing if there is none that way.
QQuickItem *closest(const QQuickItem *current, const QList<QQuickItem *> &items, int key)
{
    const QRectF from = area(current);
    QQuickItem *best = nullptr;
    qreal lowest = std::numeric_limits<qreal>::max();
    for (auto *item : items) {
        if (item == current || item->isAncestorOf(current)) {
            continue;
        }
        const QRectF to = area(item);
        qreal ahead = 0;
        qreal aside = 0;
        switch (key) {
        case Qt::Key_Left:
            ahead = from.left() - to.right();
            aside = gap(from.top(), from.bottom(), to.top(), to.bottom());
            break;
        case Qt::Key_Right:
            ahead = to.left() - from.right();
            aside = gap(from.top(), from.bottom(), to.top(), to.bottom());
            break;
        case Qt::Key_Up:
            ahead = from.top() - to.bottom();
            aside = gap(from.left(), from.right(), to.left(), to.right());
            break;
        case Qt::Key_Down:
            ahead = to.top() - from.bottom();
            aside = gap(from.left(), from.right(), to.left(), to.right());
            break;
        default:
            return nullptr;
        }
        // Neighbours may overlap by a pixel.
        if (ahead < -2) {
            continue;
        }
        // Among equals the one closest to the middle wins.
        const QPointF offset = to.center() - from.center();
        const qreal score = ahead + 4 * aside + 0.01 * offset.manhattanLength();
        if (score < lowest) {
            lowest = score;
            best = item;
        }
    }
    return best;
}

} // namespace

Navigator::Navigator(QObject *parent)
    : QObject(parent)
{
}

Navigator *Navigator::instance()
{
    static auto *navigator = new Navigator(QCoreApplication::instance());
    return navigator;
}

Navigator *Navigator::create(QQmlEngine *, QJSEngine *)
{
    QJSEngine::setObjectOwnership(instance(), QJSEngine::CppOwnership);
    return instance();
}

void Navigator::watch(QQuickWindow *window)
{
    m_window = window;
    window->installEventFilter(this);
}

QQuickItem *Navigator::scrollArea(const QQuickItem *item) const
{
    return item ? flickableAround(item) : nullptr;
}

bool Navigator::contains(const QQuickItem *scope, const QQuickItem *item) const
{
    return scope && item && scope->isAncestorOf(item);
}

bool Navigator::reaches(const QQuickItem *item) const
{
    return !m_scope || contains(m_scope, item);
}

void Navigator::focus(QQuickItem *item)
{
    item->forceActiveFocus(Qt::TabFocusReason);
    reveal(item);
}

/// Scrolls every list around the item so far that it can be seen.
void Navigator::reveal(QQuickItem *item)
{
    for (auto *area = flickableAround(item); area; area = flickableAround(area)) {
        const QRectF rect = item->mapRectToItem(area, QRectF(0, 0, item->width(), item->height()));
        if (area->property("contentWidth").toReal() > area->width()) {
            scroll(area, "X", rect.left(), rect.right(), area->width());
        }
        if (area->property("contentHeight").toReal() > area->height()) {
            scroll(area, "Y", rect.top(), rect.bottom(), area->height());
        }
    }
}

void Navigator::scroll(QQuickItem *area, const char *axis, qreal start, qreal end, qreal size)
{
    // As wide as the margin of the pages.
    constexpr qreal margin = 24;
    const bool sideways = *axis == 'X';
    const QByteArray position = QByteArray("content") + axis;
    const auto name = QStringLiteral("scroll") + QLatin1Char(*axis);

    // With the key held down the last movement is still running. Go on from
    // where it was heading.
    auto *running = area->findChild<QPropertyAnimation *>(name, Qt::FindDirectChildrenOnly);
    const qreal now = area->property(position).toReal();
    const qreal heading = running ? running->endValue().toReal() : now;
    start -= heading - now;
    end -= heading - now;

    qreal wanted = heading;
    if (start < margin) {
        wanted += start - margin;
    } else if (end > size - margin) {
        wanted += end - size + margin;
    }
    const qreal origin = area->property(sideways ? "originX" : "originY").toReal();
    const qreal length = area->property(sideways ? "contentWidth" : "contentHeight").toReal();
    const qreal first = origin - area->property(sideways ? "leftMargin" : "topMargin").toReal();
    const qreal last = origin + length + area->property(sideways ? "rightMargin" : "bottomMargin").toReal() - size;
    wanted = qBound(first, wanted, qMax(first, last));
    if (qFuzzyCompare(wanted + 1, heading + 1)) {
        return;
    }
    delete running;
    if (!m_smooth) {
        area->setProperty(position, wanted);
        return;
    }
    auto *animation = new QPropertyAnimation(area, position, area);
    animation->setObjectName(name);
    animation->setDuration(220);
    animation->setEasingCurve(QEasingCurve::OutCubic);
    animation->setEndValue(wanted);
    // A finger on the list takes over.
    connect(area, SIGNAL(dragStarted()), animation, SLOT(stop()));
    animation->start(QAbstractAnimation::DeleteWhenStopped);
}

void Navigator::setKeyboard(bool keyboard)
{
    if (keyboard != m_keyboard) {
        m_keyboard = keyboard;
        Q_EMIT keyboardChanged();
    }
}

bool Navigator::eventFilter(QObject *watched, QEvent *event)
{
    switch (event->type()) {
    case QEvent::KeyPress: {
        const auto *key = static_cast<QKeyEvent *>(event);
        setKeyboard(true);
        if (key->key() == Qt::Key_Tab || key->key() == Qt::Key_Backtab) {
            if (!(key->modifiers() & (Qt::AltModifier | Qt::ControlModifier | Qt::MetaModifier))) {
                Q_EMIT tabPressed(key->key() == Qt::Key_Backtab);
                return true;
            }
        }
        break;
    }
    case QEvent::MouseButtonPress:
    case QEvent::TouchBegin:
        setKeyboard(false);
        break;
    default:
        break;
    }
    return QObject::eventFilter(watched, event);
}

bool Navigator::enter(QQuickItem *scope)
{
    QList<QQuickItem *> items;
    collect(scope, items);
    if (items.isEmpty()) {
        return false;
    }
    focus(items.first());
    return true;
}

bool Navigator::move(QQuickItem *scope, int key)
{
    auto *current = m_window ? m_window->activeFocusItem() : nullptr;
    if (!current || !current->activeFocusOnTab()) {
        return enter(scope);
    }
    QList<QQuickItem *> items;
    collect(scope, items);

    // Lists come first: their next entry may be hidden below the edge, where
    // something outside of the list would be closer.
    const auto *list = flickableAround(current);
    if (list) {
        QList<QQuickItem *> inside;
        std::copy_if(items.cbegin(), items.cend(), std::back_inserter(inside),
                     [list](const QQuickItem *item) { return flickableAround(item) == list; });
        if (auto *next = closest(current, inside, key)) {
            focus(next);
            return true;
        }
    }
    items.removeIf([list](const QQuickItem *item) {
        const auto *own = flickableAround(item);
        return own && (own == list || !area(own).contains(area(item).center()));
    });
    auto *next = closest(current, items, key);
    if (!next) {
        return false;
    }
    focus(next);
    return true;
}
