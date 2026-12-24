#include "cameraview.h"

#include "camera.h"

#include <QQuickWindow>
#include <QSGImageNode>

CameraView::CameraView(QQuickItem *parent)
    : QQuickItem(parent)
{
    setFlag(ItemHasContents);
    connect(Camera::instance(), &Camera::frame, this, [this](const QImage &image) {
        const bool first = m_image.isNull();
        m_image = image;
        m_fresh = true;
        update();
        if (first) {
            Q_EMIT filledChanged();
        }
    });
}

QSGNode *CameraView::updatePaintNode(QSGNode *old, UpdatePaintNodeData *)
{
    auto *node = static_cast<QSGImageNode *>(old);
    if (m_image.isNull()) {
        delete node;
        return nullptr;
    }
    if (!node) {
        node = window()->createImageNode();
        node->setOwnsTexture(true);
        node->setFiltering(QSGTexture::Linear);
        m_fresh = true;
    }
    if (m_fresh) {
        m_fresh = false;
        // Takes the place of the last one, which goes away with it.
        node->setTexture(window()->createTextureFromImage(m_image, QQuickWindow::TextureIsOpaque));
        node->setSourceRect(QRectF(QPointF(), m_image.size()));
    }
    node->setRect(boundingRect());
    return node;
}
