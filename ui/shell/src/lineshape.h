// A line with an optional filled area below it, for graphs and curves.
#pragma once

#include <QColor>
#include <QPolygonF>
#include <QQuickPaintedItem>
#include <QVariantList>

class LineShape : public QQuickPaintedItem
{
    Q_OBJECT
    QML_ELEMENT
    /// List of `Qt.point()` in item coordinates.
    Q_PROPERTY(QVariantList points READ points WRITE setPoints NOTIFY changed)
    Q_PROPERTY(QColor color MEMBER m_color NOTIFY changed)
    Q_PROPERTY(qreal lineWidth MEMBER m_lineWidth NOTIFY changed)
    /// Opacity of the area between the line and the bottom.
    Q_PROPERTY(qreal fill MEMBER m_fill NOTIFY changed)

public:
    explicit LineShape(QQuickItem *parent = nullptr);
    QVariantList points() const;
    void setPoints(const QVariantList &points);
    void paint(QPainter *painter) override;

Q_SIGNALS:
    void changed();

private:
    QPolygonF m_points;
    QColor m_color;
    qreal m_lineWidth = 3;
    qreal m_fill = 0;
};
