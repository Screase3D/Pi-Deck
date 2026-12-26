#include "sketch.h"

#include <QBuffer>
#include <QClipboard>
#include <QFile>
#include <QFileInfo>
#include <QGuiApplication>
#include <QImageReader>
#include <QMouseEvent>
#include <QPainter>
#include <QPainterPath>
#include <QPointer>
#include <QSaveFile>
#include <QThreadPool>

#include <algorithm>

using namespace Qt::StringLiterals;

namespace {

/// Less than that was a tap.
constexpr int smallest = 12;
/// Together with the picture itself no more than some 200 MB.
constexpr qsizetype mostBytes = 180'000'000;
constexpr qsizetype mostSteps = 30;

/// Through the middles of the points, so that a quick line has no corners.
QPainterPath smooth(const QPolygonF &line)
{
    QPainterPath path;
    if (line.isEmpty()) {
        return path;
    }
    path.moveTo(line.first());
    for (qsizetype i = 1; i + 1 < line.size(); ++i) {
        path.quadTo(line[i], (line[i] + line[i + 1]) / 2);
    }
    // A single point is a dot.
    path.lineTo(line.size() > 1 ? line.last() : line.first() + QPointF(0.1, 0));
    return path;
}

void draw(QPainter &painter, const QSize &size, const QPolygonF &line, const QColor &ink, bool marker)
{
    const qreal unit = std::max(size.width(), size.height()) / 1024.0;
    painter.setRenderHint(QPainter::Antialiasing);
    // The writing below a marker stays readable on bright and dark ground.
    painter.setOpacity(marker ? 0.42 : 1);
    painter.setPen(QPen(ink, unit * (marker ? 22 : 4.5), Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin));
    painter.drawPath(smooth(line));
    painter.setOpacity(1);
}

} // namespace

Sketch::Sketch(QQuickItem *parent)
    : QQuickPaintedItem(parent)
{
    setAcceptedMouseButtons(Qt::LeftButton);
    setAntialiasing(true);
    connect(this, &QQuickItem::widthChanged, this, [this] { update(); });
    connect(this, &QQuickItem::heightChanged, this, [this] { update(); });
}

void Sketch::setSource(const QString &source)
{
    if (source == m_source) {
        return;
    }
    m_source = source;
    m_picture = {};
    m_past.clear();
    m_way.clear();
    Q_EMIT sourceChanged();
    Q_EMIT pictureChanged();
    update();
    if (source.isEmpty()) {
        return;
    }
    QThreadPool::globalInstance()->start([self = QPointer(this), source] {
        QImageReader reader(source);
        reader.setAutoTransform(true);
        const auto picture = reader.read().convertToFormat(QImage::Format_RGB32);
        QMetaObject::invokeMethod(qApp, [self, source, picture] {
            if (!self || self->m_source != source) {
                return;
            }
            self->m_picture = picture;
            Q_EMIT self->pictureChanged();
            self->update();
            if (picture.isNull()) {
                Q_EMIT self->failed();
            }
        });
    });
}

QRectF Sketch::place() const
{
    if (m_picture.isNull()) {
        return {};
    }
    // A small part does not have to fill everything.
    auto size = QSizeF(m_picture.size()).scaled(boundingRect().size(), Qt::KeepAspectRatio);
    if (size.width() > m_picture.width() * 3) {
        size = QSizeF(m_picture.size()) * 3;
    }
    return {QPointF((width() - size.width()) / 2, (height() - size.height()) / 2), size};
}

QPointF Sketch::inPicture(const QPointF &position) const
{
    const auto at = place();
    const QPointF point = (position - at.topLeft()) * (m_picture.width() / at.width());
    return {std::clamp(point.x(), 0.0, qreal(m_picture.width())), std::clamp(point.y(), 0.0, qreal(m_picture.height()))};
}

QRect Sketch::chosen() const
{
    if (m_way.size() < 2) {
        return {};
    }
    return QRectF(m_way.first(), m_way.last()).normalized().toAlignedRect() & m_picture.rect();
}

bool Sketch::draws() const
{
    return m_tool == "pen"_L1 || m_tool == "marker"_L1;
}

void Sketch::paint(QPainter *painter)
{
    const auto at = place();
    if (at.isEmpty()) {
        return;
    }
    painter->setRenderHint(QPainter::SmoothPixmapTransform);
    painter->drawImage(at, m_picture);
    if (m_way.isEmpty()) {
        return;
    }
    const qreal scale = at.width() / m_picture.width();
    painter->save();
    painter->translate(at.topLeft());
    painter->scale(scale, scale);
    if (draws()) {
        painter->setClipRect(m_picture.rect());
        draw(*painter, m_picture.size(), m_way, m_ink, m_tool == "marker"_L1);
    }
    painter->restore();
    const auto area = chosen();
    if (draws() || area.isEmpty()) {
        return;
    }
    const QRectF frame(at.topLeft() + QPointF(area.topLeft()) * scale, QSizeF(area.size()) * scale);
    if (m_tool == "cut"_L1) {
        QPainterPath outside;
        outside.addRect(at);
        outside.addRect(frame);
        painter->fillPath(outside, QColor(0, 0, 0, 150));
    } else {
        painter->fillRect(frame, QColor(0, 0, 0, 110));
    }
    painter->setPen(QPen(Qt::white, 2));
    painter->drawRect(frame);
}

QImage Sketch::hidden(QImage picture, const QRect &wanted)
{
    const auto area = wanted & picture.rect();
    if (area.isEmpty()) {
        return picture;
    }
    // Large enough that nothing of a line of text is left to guess.
    const int block = std::max({16, picture.width() / 48, area.height() / 8});
    const QSize coarse(std::max(1, area.width() / block), std::max(1, area.height() / block));
    const auto part = picture.copy(area).scaled(coarse, Qt::IgnoreAspectRatio, Qt::SmoothTransformation);
    QPainter painter(&picture);
    painter.drawImage(area, part.scaled(area.size(), Qt::IgnoreAspectRatio, Qt::FastTransformation));
    return picture;
}

QImage Sketch::drawn(QImage picture, const QPolygonF &line, const QColor &ink, bool marker)
{
    QPainter painter(&picture);
    draw(painter, picture.size(), line, ink, marker);
    return picture;
}

void Sketch::take(const QImage &next)
{
    m_past << m_picture;
    while (m_past.size() > 1 && (m_past.size() > mostSteps || m_past.size() * m_past.last().sizeInBytes() > mostBytes)) {
        m_past.removeFirst();
    }
    m_picture = next;
    Q_EMIT pictureChanged();
}

void Sketch::undo()
{
    if (m_past.isEmpty()) {
        return;
    }
    m_picture = m_past.takeLast();
    m_way.clear();
    Q_EMIT pictureChanged();
    update();
}

void Sketch::save(bool beside)
{
    QThreadPool::globalInstance()->start([self = QPointer(this), source = m_source, beside, picture = m_picture, same = m_past.isEmpty()] {
        auto path = source;
        if (beside) {
            const QFileInfo info(source);
            const auto name = info.path() + u'/' + info.completeBaseName();
            int number = 2;
            do {
                path = name + u'-' + QString::number(number++) + u".png"_s;
            } while (QFileInfo::exists(path));
        }
        bool ok = !picture.isNull();
        if (ok && (!same || beside)) {
            QSaveFile file(path);
            ok = file.open(QIODevice::WriteOnly) && picture.save(&file, "PNG") && file.commit();
        }
        QMetaObject::invokeMethod(qApp, [self, path, ok] {
            if (self) {
                Q_EMIT self->saved(path, ok);
            }
        });
    });
}

void Sketch::copy() const
{
    QGuiApplication::clipboard()->setImage(m_picture);
}

void Sketch::mousePressEvent(QMouseEvent *event)
{
    if (!ready()) {
        event->ignore();
        return;
    }
    // Neither the page nor the edge may take the finger away.
    setKeepMouseGrab(true);
    m_way = {inPicture(event->position())};
    update();
}

void Sketch::mouseMoveEvent(QMouseEvent *event)
{
    if (m_way.isEmpty()) {
        return;
    }
    const auto point = inPicture(event->position());
    if (draws()) {
        m_way << point;
    } else {
        m_way = {m_way.first(), point};
    }
    update();
}

void Sketch::mouseReleaseEvent(QMouseEvent *)
{
    letGo();
}

void Sketch::mouseUngrabEvent()
{
    m_way.clear();
    update();
}

void Sketch::letGo()
{
    setKeepMouseGrab(false);
    if (m_way.isEmpty()) {
        return;
    }
    if (draws()) {
        take(drawn(m_picture, m_way, m_ink, m_tool == "marker"_L1));
    } else if (const auto area = chosen(); area.width() >= smallest && area.height() >= smallest) {
        take(m_tool == "cut"_L1 ? m_picture.copy(area) : hidden(m_picture, area));
    }
    m_way.clear();
    update();
}
