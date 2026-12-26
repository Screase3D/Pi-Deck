// Emojis and the characters that are on no key, found by their names.
#pragma once

#include <QList>
#include <QObject>
#include <QStringList>
#include <QVariantList>
#include <QtQml/qqmlregistration.h>

class QJSEngine;
class QQmlEngine;

class Signs : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON
    /// Maps with `id` and the `sign` that stands for it.
    Q_PROPERTY(QVariantList groups READ groups CONSTANT)

public:
    static Signs *create(QQmlEngine *, QJSEngine *);
    static QVariantList groups();
    /// What fits to all the words, the best first. Without words everything of
    /// the group. Maps with `sign`, `name` and `text` for those that are no
    /// emojis; `tone` from 1 to 5 is the colour
    /// of the skin, 0 the yellow one.
    Q_INVOKABLE QVariantList find(const QString &words, const QString &group, int tone);
    /// The same for signs that are known already, such as the last ones.
    Q_INVOKABLE QVariantList named(const QStringList &signs);

private:
    struct Sign {
        QString group;
        QString sign;
        QStringList tones;
        QString name;
        /// Of both languages, folded. The first is the name, and so is this one
        /// in the other language.
        QStringList words;
        qsizetype second = 0;
    };

    using QObject::QObject;
    void load();
    QList<Sign> m_signs;
};
