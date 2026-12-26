// A picture that can be cut, drawn on and partly made unreadable.
#pragma once

#include <QColor>
#include <QImage>
#include <QList>
#include <QPolygonF>
#include <QQuickPaintedItem>

class Sketch : public QQuickPaintedItem
{
    Q_OBJECT
    QML_ELEMENT
    /// The file. Reading it takes a moment, see `ready`.
    Q_PROPERTY(QString source READ source WRITE setSource NOTIFY sourceChanged)
    Q_PROPERTY(bool ready READ ready NOTIFY pictureChanged)
    /// What the finger does: `cut`, `pen`, `marker` or `hide`.
    Q_PROPERTY(QString tool MEMBER m_tool NOTIFY toolChanged)
    Q_PROPERTY(QColor ink MEMBER m_ink NOTIFY toolChanged)
    /// How many changes can be taken back.
    Q_PROPERTY(int steps READ steps NOTIFY pictureChanged)
    Q_PROPERTY(QSize size READ size NOTIFY pictureChanged)

public:
    explicit Sketch(QQuickItem *parent = nullptr);
    QString source() const { return m_source; }
    void setSource(const QString &source);
    bool ready() const { return !m_picture.isNull(); }
    int steps() const { return int(m_past.size()); }
    QSize size() const { return m_picture.size(); }
    void paint(QPainter *painter) override;

    Q_INVOKABLE void undo();
    /// Writes it back into the file, or into one next to it that is new. The
    /// answer is `saved`.
    Q_INVOKABLE void save(bool beside = false);
    /// For a desktop, where only the program in front can do that.
    Q_INVOKABLE void copy() const;

    /// What the tools do, in the pixels of the picture.
    static QImage hidden(QImage picture, const QRect &area);
    static QImage drawn(QImage picture, const QPolygonF &line, const QColor &ink, bool marker);

Q_SIGNALS:
    void sourceChanged();
    void pictureChanged();
    void toolChanged();
    void failed();
    void saved(const QString &path, bool ok);

protected:
    void mousePressEvent(QMouseEvent *event) override;
    void mouseMoveEvent(QMouseEvent *event) override;
    void mouseReleaseEvent(QMouseEvent *event) override;
    void mouseUngrabEvent() override;

private:
    /// Where the picture is in this item.
    QRectF place() const;
    QPointF inPicture(const QPointF &position) const;
    QRect chosen() const;
    bool draws() const;
    void take(const QImage &next);
    void letGo();

    QString m_source;
    QString m_tool = QStringLiteral("cut");
    QColor m_ink = Qt::red;
    QImage m_picture;
    QList<QImage> m_past;
    /// The way of the finger, in the pixels of the picture.
    QPolygonF m_way;
};
