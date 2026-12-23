// Level made of slanted bars, the strokes of the logo.
#pragma once

#include <QColor>
#include <QList>
#include <QQuickPaintedItem>

class Meter : public QQuickPaintedItem
{
    Q_OBJECT
    QML_ELEMENT
    /// 0 to 1.
    Q_PROPERTY(qreal value READ value WRITE setValue NOTIFY valueChanged)
    Q_PROPERTY(int bars MEMBER m_bars NOTIFY changed)
    Q_PROPERTY(QColor empty MEMBER m_empty NOTIFY changed)
    /// Colours from low to high, `limits` holds the level where each one ends.
    Q_PROPERTY(QList<QColor> colors MEMBER m_colors NOTIFY changed)
    Q_PROPERTY(QList<qreal> limits MEMBER m_limits NOTIFY changed)

public:
    explicit Meter(QQuickItem *parent = nullptr);
    qreal value() const { return m_value; }
    void setValue(qreal value);
    void paint(QPainter *painter) override;

Q_SIGNALS:
    void valueChanged();
    void changed();

private:
    int filled() const;

    qreal m_value = 0;
    int m_bars = 28;
    QColor m_empty;
    QList<QColor> m_colors;
    QList<qreal> m_limits;
};
