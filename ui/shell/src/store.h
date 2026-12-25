// All programs of Debian and Flathub to look through. Installing them is the
// business of the system service.
#pragma once

#include <QHash>
#include <QNetworkAccessManager>
#include <QObject>
#include <QSet>
#include <QThread>
#include <QTimer>
#include <QVariantList>
#include <QtQml/qqmlregistration.h>
#include <functional>

class QJSEngine;
class QNetworkReply;
class QProcess;
class QQmlEngine;
class Shelf;

class Store : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON
    /// How many programs of Debian are described here, -1 as long as nobody
    /// has looked.
    Q_PROPERTY(int known READ known NOTIFY knownChanged)
    /// What the chosen area has. Maps with `kind` and `programs`, see
    /// `shelf`. The kinds are `trending`, `popular`, `fresh`, `flathub` and
    /// `debian`.
    Q_PROPERTY(QVariantList shelves READ shelves NOTIFY shelvesChanged)
    /// Programs that fit to the words, and packages without a description.
    Q_PROPERTY(QVariantList found READ found NOTIFY foundChanged)
    Q_PROPERTY(QVariantList packages READ packages NOTIFY foundChanged)
    /// The words `found` belongs to.
    Q_PROPERTY(QString words READ words NOTIFY foundChanged)
    Q_PROPERTY(bool busy READ busy NOTIFY busyChanged)
    /// Flathub did not answer the last time.
    Q_PROPERTY(bool offline READ offline NOTIFY offlineChanged)
    /// Everything about the program that is open: like the map it came from,
    /// with `text`, `pictures`, `home`, `licence`, `free`, `starts` and `ready`.
    Q_PROPERTY(QVariantMap sheet READ sheet NOTIFY sheetChanged)
    /// Counts up whenever `has` may answer something else.
    Q_PROPERTY(int stamp READ stamp NOTIFY stampChanged)

public:
    static Store *create(QQmlEngine *, QJSEngine *);
    ~Store() override;

    int known() const { return m_known; }
    QVariantList shelves() const { return m_shelves; }
    QVariantList found() const { return m_found; }
    QVariantList packages() const { return m_packages; }
    QString words() const { return m_foundFor; }
    bool busy() const { return m_busy; }
    bool offline() const { return m_offline; }
    QVariantMap sheet() const { return m_sheet; }
    int stamp() const { return m_stamp; }

    /// Has to be called whenever the page is opened.
    Q_INVOKABLE void look();
    /// Something may have come or gone.
    Q_INVOKABLE void refresh();
    /// `new` or a group of the catalogue.
    Q_INVOKABLE void browse(const QString &area);
    Q_INVOKABLE void search(const QString &words);
    Q_INVOKABLE void open(const QVariantMap &program);
    Q_INVOKABLE void close();
    /// Whether this pick is installed.
    Q_INVOKABLE bool has(const QString &pick) const;
    /// What the user calls it, for as long as this program runs.
    Q_INVOKABLE QString nameOf(const QString &pick) const;

    /// The picture of a program somebody has already seen here.
    Q_INVOKABLE QString iconOf(const QString &pick) const { return m_icons.value(pick); }

    /// For tests: another server, and descriptions from a directory.
    void useServer(const QString &server) { m_server = server; }
    Shelf *shelf() const { return m_shelf; }

Q_SIGNALS:
    void knownChanged();
    void shelvesChanged();
    void foundChanged();
    void busyChanged();
    void offlineChanged();
    void sheetChanged();
    void stampChanged();

private:
    explicit Store(QObject *parent);
    using Reader = std::function<void(const QByteArray &answer, int status)>;
    /// `body` makes it a question with POST.
    void ask(const QString &path, const QByteArray &body, const Reader &reader);
    void begin();
    void browseFlathub(const QString &area);
    void putShelf(const QString &kind, const QVariantList &programs);
    void searchNow();
    /// Shows what has come so far.
    void compose();
    void findPackages();
    void addToSheet(const QVariantMap &more);
    void openFlathub(QString id);
    void readPackage(const QString &name);
    void done(int parts = 1);
    void setBusy(bool busy);
    void setOffline(bool offline);
    void remember(const QVariantList &programs);

    QNetworkAccessManager m_network;
    QString m_server;
    QString m_language;
    QThread m_thread;
    Shelf *m_shelf;
    bool m_began = false;

    int m_known = -1;
    int m_stamp = 0;
    QSet<QString> m_installed;
    QHash<QString, QString> m_names;
    QHash<QString, QString> m_icons;

    QString m_area;
    int m_browsing = 0;
    QVariantList m_shelves;
    /// Answers of Flathub by path, so that going back is instant.
    struct Kept
    {
        qint64 when;
        QVariantList programs;
    };
    QHash<QString, Kept> m_kept;

    QString m_words;
    QString m_foundFor;
    int m_searching = 0;
    bool m_ownThere = false;
    bool m_othersThere = false;
    bool m_composed = false;
    QVariantList m_own;
    QVariantList m_others;
    QVariantList m_found;
    QVariantList m_packages;
    QSet<QString> m_ownPackages;
    QTimer m_typing;
    QTimer m_patience;
    QProcess *m_process = nullptr;
    bool m_busy = false;
    bool m_offline = false;

    QVariantMap m_sheet;
    int m_opened = 0;
    int m_open = 0;
    bool m_flathubAsked = false;
};
