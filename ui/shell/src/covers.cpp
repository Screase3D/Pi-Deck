#include "covers.h"

#include "consoles.h"
#include "session.h"

#include <QCoreApplication>
#include <QDateTime>
#include <QDir>
#include <QFile>
#include <QFileInfo>
#include <QJSEngine>
#include <QJsonArray>
#include <QJsonDocument>
#include <QNetworkReply>
#include <QSaveFile>
#include <QStandardPaths>
#include <QUrl>
#include <algorithm>
#include <utility>

using namespace Qt::StringLiterals;

namespace {

/// A picture of a box is a few hundred kilobytes.
constexpr qint64 largest = 8 << 20;

QString server()
{
    // FILE_PATH_CORE_THUMBNAILS_URL in the source of RetroArch.
    static const auto other = qEnvironmentVariable("PIDECK_COVERS");
    return other.isEmpty() ? u"https://thumbnails.libretro.com"_s : other;
}

/// The name of the file. Installed games of a PSP are all called the same, but
/// not their folders.
QString nameOf(const QString &path)
{
    const QFileInfo info(path);
    const auto name = info.completeBaseName();
    return name.compare("eboot"_L1, Qt::CaseInsensitive) == 0 ? info.dir().dirName() : name;
}

QString vainFile()
{
    return QStandardPaths::writableLocation(QStandardPaths::GenericCacheLocation) + u"/pideck/without-cover.json"_s;
}

QStringList urlsOf(const Games::Found &game)
{
    const auto *console = consoles::find(game.console);
    QStringList urls;
    if (console) {
        const auto names = Covers::names(nameOf(game.path), game.title);
        for (const auto &system : console->systems) {
            for (const auto &name : names) {
                urls << server() + u'/' + QString::fromLatin1(QUrl::toPercentEncoding(system)) + u"/Named_Boxarts/"_s
                        + QString::fromLatin1(QUrl::toPercentEncoding(name)) + u".png"_s;
            }
        }
    }
    return urls;
}

} // namespace

Covers *Covers::create(QQmlEngine *, QJSEngine *)
{
    static auto *covers = new Covers(QCoreApplication::instance());
    QJSEngine::setObjectOwnership(covers, QJSEngine::CppOwnership);
    return covers;
}

Covers::Covers(QObject *parent)
    : QObject(parent)
{
    m_worker.setMaxThreadCount(1);
    m_network.setRedirectPolicy(QNetworkRequest::NoLessSafeRedirectPolicy);
    connect(Games::create(nullptr, nullptr), &Games::listChanged, this, &Covers::count);
    if (Session::isSimulated()) {
        m_known = true;
        count();
        return;
    }
    // Not every start asks for the same games again.
    m_worker.start([this] {
        QFile file(vainFile());
        QSet<QString> vain;
        if (file.open(QIODevice::ReadOnly) && file.fileTime(QFileDevice::FileModificationTime).daysTo(QDateTime::currentDateTime()) < 30) {
            const auto all = QJsonDocument::fromJson(file.readAll()).array().toVariantList();
            for (const auto &one : all) {
                vain << one.toString();
            }
        }
        QMetaObject::invokeMethod(this, [this, vain] {
            m_vain = vain;
            m_known = true;
            count();
        });
    });
}

Covers::~Covers()
{
    m_worker.waitForDone();
}

QString Covers::place(const QString &folder, const Games::Found &game)
{
    return folder + u'/' + game.console + u'/' + nameOf(game.path) + u".png"_s;
}

QStringList Covers::names(const QString &file, const QString &title)
{
    const auto cleaned = [](QString name) {
        // The characters the server replaces.
        for (auto &c : name) {
            if (u"&*/:`<>?\\|\""_s.contains(c)) {
                c = u'_';
            }
        }
        return name.trimmed();
    };
    QStringList names;
    const auto add = [&names, &cleaned](const QString &name) {
        if (const auto plain = cleaned(name); !plain.isEmpty() && !names.contains(plain)) {
            names << plain;
        }
    };
    // Files are often named the way the server names them.
    add(file);
    const auto bracket = title.indexOf(u" ("_s);
    auto plain = (bracket > 0 ? title.first(bracket) : title).trimmed();
    plain.replace(u": "_s, u" - "_s);
    if (plain.startsWith("The "_L1)) {
        const auto rest = plain.sliced(4);
        const auto dash = rest.indexOf(u" - "_s);
        plain = dash > 0 ? rest.first(dash) + u", The"_s + rest.sliced(dash) : rest + u", The"_s;
    }
    if (!plain.isEmpty()) {
        for (const auto &region : {"Europe"_L1, "USA"_L1, "USA, Europe"_L1, "World"_L1, "Germany"_L1, "Japan"_L1}) {
            add(plain + u" ("_s + region + u')');
        }
        add(plain);
    }
    return names;
}

void Covers::setOn(bool on)
{
    if (on == m_on) {
        return;
    }
    m_on = on;
    Q_EMIT onChanged();
    if (on) {
        count();
    } else {
        m_queue.clear();
        if (m_reply) {
            m_reply->abort();
        }
    }
}

void Covers::again()
{
    m_vain.clear();
    count();
}

/// Sees what there is after every look at the games.
void Covers::count()
{
    const auto games = Games::create(nullptr, nullptr)->found();
    int missing = 0;
    int there = 0;
    QList<Search> queue;
    for (const auto &game : games) {
        const auto *console = consoles::find(game.console);
        if (!game.cover.isEmpty()) {
            ++there;
        }
        // The picture a PSP game brings along is only a stopgap.
        if ((game.cover.isEmpty() || game.stopgap) && console && !console->systems.isEmpty()) {
            missing += game.cover.isEmpty();
            if (!m_vain.contains(game.path)) {
                queue << Search{game, urlsOf(game)};
            }
        }
    }
    m_missing = missing;
    m_there = there;
    if (m_on && m_known && !m_busy && !queue.isEmpty() && !Session::isSimulated()) {
        m_queue = queue;
        m_found = 0;
        m_busy = true;
        next();
    }
    Q_EMIT changed();
}

void Covers::next()
{
    if (m_queue.isEmpty()) {
        done(false);
        return;
    }
    request();
}

/// One at a time, it is the server of volunteers.
void Covers::request()
{
    auto &search = m_queue.first();
    if (search.urls.isEmpty()) {
        m_vain.insert(search.game.path);
        m_queue.removeFirst();
        next();
        return;
    }
    QNetworkRequest request(QUrl(search.urls.takeFirst(), QUrl::StrictMode));
    request.setTransferTimeout(20'000);
    auto *reply = m_network.get(request);
    m_reply = reply;
    connect(reply, &QNetworkReply::downloadProgress, this, [reply](qint64 got, qint64 all) {
        if (std::max(got, all) > largest) {
            reply->abort();
        }
    });
    connect(reply, &QNetworkReply::finished, this, [this, reply] {
        reply->deleteLater();
        if (m_queue.isEmpty()) {
            done(false);
            return;
        }
        const auto error = reply->error();
        const auto data = reply->readAll();
        const int status = reply->attribute(QNetworkRequest::HttpStatusCodeAttribute).toInt();
        if (error == QNetworkReply::NoError && data.startsWith("\x89PNG")) {
            const auto game = m_queue.takeFirst().game;
            m_worker.start([this, game, data] {
                const auto file = place(Games::coverFolder(), game);
                QDir().mkpath(QFileInfo(file).path());
                QSaveFile out(file);
                const bool good = out.open(QIODevice::WriteOnly) && out.write(data) == data.size() && out.commit();
                QMetaObject::invokeMethod(this, [this, game, file, good] {
                    if (good) {
                        ++m_found;
                        Games::create(nullptr, nullptr)->setCover(game.path, file);
                    } else {
                        m_vain.insert(game.path);
                    }
                    next();
                });
            });
        } else if (error == QNetworkReply::NoError || (status >= 400 && status < 500 && status != 429)) {
            // Not this name.
            this->request();
        } else {
            m_queue.clear();
            done(true);
        }
    });
}

void Covers::done(bool offline)
{
    m_busy = false;
    m_worker.start([vain = QJsonArray::fromStringList(QStringList(m_vain.cbegin(), m_vain.cend()))] {
        QDir().mkpath(QFileInfo(vainFile()).path());
        QSaveFile file(vainFile());
        if (file.open(QIODevice::WriteOnly)) {
            file.write(QJsonDocument(vain).toJson());
            file.commit();
        }
    });
    Q_EMIT changed();
    Q_EMIT finished(m_found, offline);
}
