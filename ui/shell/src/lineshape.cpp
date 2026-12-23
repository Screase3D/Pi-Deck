#include "lineshape.h"

#include <QPainter>

LineShape::LineShape(QQuickItem *parent)
    : QQuickPaintedItem(parent)
{
    setAntialiasing(true);
    connect(this, &LineShape::changed, this, [this] { update(); });
}

QVariantList LineShape::points() const
{
    return QVariantList(m_points.cbegin(), m_points.cend());
}

void LineShape::setPoints(const QVariantList &points)
{
    m_points.clear();
    m_points.reserve(points.size());
    for (const auto &point : points) {
        m_points << point.toPointF();
    }
    Q_EMIT changed();
}

void LineShape::paint(QPainter *painter)
{
    if (m_points.size() < 2) {
        return;
    }
    if (m_fill > 0) {
        QPolygonF area = m_points;
        area << QPointF(m_points.last().x(), height()) << QPointF(m_points.first().x(), height());
        QColor color = m_color;
        color.setAlphaF(float(m_fill));
        painter->setPen(Qt::NoPen);
        painter->setBrush(color);
        painter->drawPolygon(area);
    }
    painter->setBrush(Qt::NoBrush);
    painter->setPen(QPen(m_color, m_lineWidth, Qt::SolidLine, Qt::FlatCap, Qt::RoundJoin));
    painter->drawPolyline(m_points);
}
