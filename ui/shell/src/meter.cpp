#include "meter.h"

#include <QPainter>
#include <QtMath>

Meter::Meter(QQuickItem *parent)
    : QQuickPaintedItem(parent)
{
    setAntialiasing(true);
    connect(this, &Meter::changed, this, [this] { update(); });
}

int Meter::filled() const
{
    // Anything above zero shows at least one bar.
    return m_value <= 0 ? 0 : qBound(1, qRound(m_value * m_bars), m_bars);
}

void Meter::setValue(qreal value)
{
    if (qFuzzyCompare(value + 1, m_value + 1)) {
        return;
    }
    const int before = filled();
    m_value = value;
    Q_EMIT valueChanged();
    if (filled() != before) {
        update();
    }
}

void Meter::paint(QPainter *painter)
{
    if (m_bars < 1) {
        return;
    }
    const qreal slant = height() * qTan(qDegreesToRadians(20.0));
    const qreal step = (width() - slant) / m_bars;
    const qreal bar = step * 0.68;
    painter->setPen(Qt::NoPen);
    for (int i = 0; i < m_bars; ++i) {
        QColor color = m_empty;
        if (i < filled()) {
            const qreal level = (i + 0.5) / m_bars;
            for (qsizetype c = 0; c < m_colors.size(); ++c) {
                color = m_colors[c];
                if (c < m_limits.size() && level < m_limits[c]) {
                    break;
                }
            }
        }
        const qreal x = i * step;
        painter->setBrush(color);
        painter->drawPolygon(QPolygonF{QPointF(x + slant, 0), QPointF(x + slant + bar, 0), QPointF(x + bar, height()),
                                       QPointF(x, height())});
    }
}
