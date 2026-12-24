// Shows what the camera sees.
#pragma once

#include <QImage>
#include <QQuickItem>

class CameraView : public QQuickItem
{
    Q_OBJECT
    QML_ELEMENT
    /// Whether there is anything to see.
    Q_PROPERTY(bool filled READ filled NOTIFY filledChanged)

public:
    explicit CameraView(QQuickItem *parent = nullptr);
    bool filled() const { return !m_image.isNull(); }

Q_SIGNALS:
    void filledChanged();

protected:
    QSGNode *updatePaintNode(QSGNode *node, UpdatePaintNodeData *) override;

private:
    QImage m_image;
    bool m_fresh = false;
};
