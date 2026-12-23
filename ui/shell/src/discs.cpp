#include "discs.h"

#include <QFile>
#include <QtEndian>
#include <algorithm>
#include <zlib.h>

using namespace Qt::StringLiterals;

namespace {

constexpr qint64 sector = 2048;
/// Everything here is small, larger numbers come from a broken file.
constexpr qint64 most = 4 << 20;

template<typename T>
T number(const QByteArray &data, qsizetype at)
{
    return at >= 0 && at + qsizetype(sizeof(T)) <= data.size() ? qFromLittleEndian<T>(data.constData() + at) : T(0);
}

/// A disc image, compressed or not.
class Disc
{
public:
    explicit Disc(const QString &path)
        : m_file(path)
    {
    }

    bool open()
    {
        if (!m_file.open(QIODevice::ReadOnly)) {
            return false;
        }
        const auto head = m_file.read(24);
        if (!head.startsWith("CISO")) {
            return true;
        }
        const auto size = number<quint64>(head, 8);
        m_block = number<quint32>(head, 16);
        m_shift = quint8(head.at(21));
        if (m_block < 512 || m_block > (1 << 16) || size == 0 || size > (qint64(16) << 30) || m_shift > 11) {
            return false;
        }
        m_blocks = qint64((size + quint64(m_block) - 1) / quint64(m_block));
        return true;
    }

    QByteArray read(qint64 from, qint64 length)
    {
        if (from < 0 || length <= 0 || length > most) {
            return {};
        }
        if (m_block == 0) {
            return m_file.seek(from) ? m_file.read(length) : QByteArray();
        }
        QByteArray all;
        for (qint64 n = from / m_block; n * m_block < from + length; ++n) {
            const auto one = block(n);
            if (one.isEmpty()) {
                return {};
            }
            all += one;
        }
        return all.sliced(from % m_block).first(qMin(length, qint64(all.size()) - from % m_block));
    }

private:
    QByteArray block(qint64 n)
    {
        if (n >= m_blocks || !m_file.seek(24 + n * 4)) {
            return {};
        }
        const auto index = m_file.read(8);
        const auto begin = number<quint32>(index, 0);
        const auto end = number<quint32>(index, 4);
        const bool plain = begin & 0x8000'0000;
        const auto from = qint64(begin & 0x7fff'ffff) << m_shift;
        const auto to = qint64(end & 0x7fff'ffff) << m_shift;
        if (to < from || to - from > 2 * m_block + 4096 || !m_file.seek(from)) {
            return {};
        }
        const auto packed = m_file.read(plain ? m_block : to - from);
        if (plain) {
            return packed;
        }
        QByteArray data(m_block, '\0');
        z_stream stream = {};
        // Raw data without a head.
        if (inflateInit2(&stream, -15) != Z_OK) {
            return {};
        }
        stream.next_in = reinterpret_cast<Bytef *>(const_cast<char *>(packed.constData()));
        stream.avail_in = uInt(packed.size());
        stream.next_out = reinterpret_cast<Bytef *>(data.data());
        stream.avail_out = uInt(data.size());
        const int result = inflate(&stream, Z_FINISH);
        const auto got = data.size() - qsizetype(stream.avail_out);
        inflateEnd(&stream);
        return (result == Z_STREAM_END || result == Z_BUF_ERROR) && got > 0 ? data.first(got) : QByteArray();
    }

    QFile m_file;
    qint64 m_block = 0;
    qint64 m_blocks = 0;
    int m_shift = 0;
};

struct Extent
{
    qint64 from = 0;
    qint64 size = 0;
};

/// An entry of a directory of the disc.
Extent find(Disc &disc, const Extent &directory, QByteArrayView wanted)
{
    const auto data = disc.read(directory.from, qMin(directory.size, most));
    for (qsizetype at = 0; at + 33 < data.size();) {
        const int length = quint8(data.at(at));
        if (length == 0) {
            // Entries do not cross the border of a sector.
            at = (at / sector + 1) * sector;
            continue;
        }
        const int letters = quint8(data.at(at + 32));
        auto name = data.mid(at + 33, letters);
        if (const auto version = name.indexOf(';'); version > 0) {
            name.truncate(version);
        }
        if (name.compare(wanted, Qt::CaseInsensitive) == 0) {
            return {number<quint32>(data, at + 2) * sector, number<quint32>(data, at + 10)};
        }
        at += length;
    }
    return {};
}

std::optional<discs::Label> readPbp(const QString &path)
{
    QFile file(path);
    if (!file.open(QIODevice::ReadOnly)) {
        return {};
    }
    const auto head = file.read(40);
    if (!head.startsWith(QByteArrayView("\0PBP", 4))) {
        return {};
    }
    const auto part = [&](int n) {
        const auto from = number<quint32>(head, 8 + n * 4);
        const auto to = number<quint32>(head, 12 + n * 4);
        return to > from && to - from < most && file.seek(from) ? file.read(to - from) : QByteArray();
    };
    return discs::Label{discs::title(part(0)), part(1), part(4)};
}

} // namespace

QString discs::title(const QByteArray &sfo)
{
    if (!sfo.startsWith(QByteArrayView("\0PSF", 4))) {
        return {};
    }
    const auto keys = number<quint32>(sfo, 8);
    const auto values = number<quint32>(sfo, 12);
    const auto count = qMin(number<quint32>(sfo, 16), 200u);
    for (quint32 i = 0; i < count; ++i) {
        const auto at = 20 + qsizetype(i) * 16;
        const auto key = sfo.mid(qsizetype(keys) + number<quint16>(sfo, at), 6);
        if (key != QByteArrayView("TITLE\0", 6)) {
            continue;
        }
        auto text = sfo.mid(qsizetype(values) + number<quint32>(sfo, at + 12), number<quint32>(sfo, at + 4));
        if (const auto end = text.indexOf('\0'); end >= 0) {
            text.truncate(end);
        }
        return QString::fromUtf8(text).simplified();
    }
    return {};
}

std::optional<discs::Label> discs::read(const QString &path)
{
    if (path.endsWith(".pbp"_L1, Qt::CaseInsensitive)) {
        return readPbp(path);
    }
    Disc disc(path);
    if (!disc.open()) {
        return {};
    }
    const auto volume = disc.read(16 * sector, sector);
    if (volume.mid(1, 5) != "CD001") {
        return {};
    }
    const Extent root{number<quint32>(volume, 156 + 2) * sector, number<quint32>(volume, 156 + 10)};
    const auto game = find(disc, root, "PSP_GAME");
    if (game.size == 0) {
        return {};
    }
    const auto sfo = find(disc, game, "PARAM.SFO");
    const auto icon = find(disc, game, "ICON0.PNG");
    const auto scene = find(disc, game, "PIC1.PNG");
    return Label{title(disc.read(sfo.from, sfo.size)), disc.read(icon.from, icon.size), disc.read(scene.from, scene.size)};
}
