#include "qrcode.h"

#include <QUrl>
#include <array>
#include <climits>
#include <cstdlib>

namespace {

constexpr int versions = 10;
// Medium error correction, by version.
constexpr std::array<int, versions> codewords{26, 44, 70, 100, 134, 172, 196, 242, 292, 346};
constexpr std::array<int, versions> correction{10, 16, 26, 18, 24, 16, 18, 22, 22, 26};
constexpr std::array<int, versions> blocks{1, 1, 1, 2, 2, 4, 4, 4, 5, 5};

quint8 multiply(quint8 a, quint8 b)
{
    int product = 0;
    for (int i = 7; i >= 0; --i) {
        product = (product << 1) ^ ((product >> 7) * 0x11D);
        product ^= ((b >> i) & 1) * a;
    }
    return quint8(product);
}

/// Reed-Solomon remainder of `data` for `degree` correction bytes.
QByteArray remainder(const QByteArray &data, int degree)
{
    QByteArray divisor(degree, '\0');
    divisor[degree - 1] = 1;
    quint8 root = 1;
    for (int i = 0; i < degree; ++i) {
        for (int j = 0; j < degree; ++j) {
            divisor[j] = char(multiply(quint8(divisor[j]), root));
            if (j + 1 < degree) {
                divisor[j] = char(divisor[j] ^ divisor[j + 1]);
            }
        }
        root = multiply(root, 2);
    }
    QByteArray result(degree, '\0');
    for (const char byte : data) {
        const auto factor = quint8(byte ^ result[0]);
        result = result.mid(1) + '\0';
        for (int i = 0; i < degree; ++i) {
            result[i] = char(result[i] ^ char(multiply(quint8(divisor[i]), factor)));
        }
    }
    return result;
}

class Grid
{
public:
    explicit Grid(int version)
        : m_version(version)
        , m_size(17 + 4 * version)
        , m_dark(m_size, QByteArray(m_size, '0'))
        , m_fixed(m_size, QByteArray(m_size, '0'))
    {
    }

    void drawPatterns()
    {
        for (int i = 0; i < m_size; ++i) {
            fix(6, i, i % 2 == 0);
            fix(i, 6, i % 2 == 0);
        }
        finder(3, 3);
        finder(m_size - 4, 3);
        finder(3, m_size - 4);
        const auto places = alignment();
        const auto last = places.size() - 1;
        for (qsizetype i = 0; i <= last; ++i) {
            for (qsizetype j = 0; j <= last; ++j) {
                if ((i == 0 && j == 0) || (i == 0 && j == last) || (i == last && j == 0)) {
                    continue;
                }
                for (int dy = -2; dy <= 2; ++dy) {
                    for (int dx = -2; dx <= 2; ++dx) {
                        fix(places[i] + dx, places[j] + dy, qMax(std::abs(dx), std::abs(dy)) != 1);
                    }
                }
            }
        }
        drawFormat(0);
        drawVersion();
    }

    void drawData(const QByteArray &data)
    {
        qsizetype i = 0;
        for (int right = m_size - 1; right >= 1; right -= 2) {
            if (right == 6) {
                right = 5;
            }
            for (int step = 0; step < m_size; ++step) {
                for (int j = 0; j < 2; ++j) {
                    const int x = right - j;
                    const bool up = ((right + 1) & 2) == 0;
                    const int y = up ? m_size - 1 - step : step;
                    if (m_fixed[y][x] == '0' && i < data.size() * 8) {
                        m_dark[y][x] = (quint8(data[i / 8]) >> (7 - i % 8)) & 1 ? '1' : '0';
                        ++i;
                    }
                }
            }
        }
    }

    void mask(int number)
    {
        for (int y = 0; y < m_size; ++y) {
            for (int x = 0; x < m_size; ++x) {
                bool turn = false;
                switch (number) {
                case 0: turn = (x + y) % 2 == 0; break;
                case 1: turn = y % 2 == 0; break;
                case 2: turn = x % 3 == 0; break;
                case 3: turn = (x + y) % 3 == 0; break;
                case 4: turn = (x / 3 + y / 2) % 2 == 0; break;
                case 5: turn = x * y % 2 + x * y % 3 == 0; break;
                case 6: turn = (x * y % 2 + x * y % 3) % 2 == 0; break;
                default: turn = ((x + y) % 2 + x * y % 3) % 2 == 0; break;
                }
                if (turn && m_fixed[y][x] == '0') {
                    m_dark[y][x] = m_dark[y][x] == '1' ? '0' : '1';
                }
            }
        }
    }

    void drawFormat(int maskNumber)
    {
        // Medium correction has the number 0.
        const int data = maskNumber;
        int rest = data;
        for (int i = 0; i < 10; ++i) {
            rest = (rest << 1) ^ ((rest >> 9) * 0x537);
        }
        const int bits = (data << 10 | rest) ^ 0x5412;
        const auto bit = [bits](int i) { return ((bits >> i) & 1) != 0; };
        for (int i = 0; i <= 5; ++i) {
            fix(8, i, bit(i));
        }
        fix(8, 7, bit(6));
        fix(8, 8, bit(7));
        fix(7, 8, bit(8));
        for (int i = 9; i < 15; ++i) {
            fix(14 - i, 8, bit(i));
        }
        for (int i = 0; i < 8; ++i) {
            fix(m_size - 1 - i, 8, bit(i));
        }
        for (int i = 8; i < 15; ++i) {
            fix(8, m_size - 15 + i, bit(i));
        }
        fix(8, m_size - 8, true);
    }

    /// Lower is easier to read for a camera: no long lines, no blocks, as many
    /// dark modules as light ones.
    int penalty() const
    {
        int sum = 0;
        int dark = 0;
        for (int y = 0; y < m_size; ++y) {
            int across = 0;
            int down = 0;
            for (int x = 0; x < m_size; ++x) {
                dark += m_dark[y][x] == '1';
                across = x > 0 && m_dark[y][x] == m_dark[y][x - 1] ? across + 1 : 1;
                down = x > 0 && m_dark[x][y] == m_dark[x - 1][y] ? down + 1 : 1;
                sum += (across == 5 ? 3 : across > 5) + (down == 5 ? 3 : down > 5);
                if (x > 0 && y > 0 && m_dark[y][x] == m_dark[y][x - 1] && m_dark[y][x] == m_dark[y - 1][x]
                    && m_dark[y][x] == m_dark[y - 1][x - 1]) {
                    sum += 3;
                }
            }
        }
        return sum + std::abs(dark * 20 - m_size * m_size * 10) / (m_size * m_size) * 10;
    }

    QList<QByteArray> rows() const { return m_dark; }

private:
    void fix(int x, int y, bool dark)
    {
        m_dark[y][x] = dark ? '1' : '0';
        m_fixed[y][x] = '1';
    }

    void finder(int x, int y)
    {
        for (int dy = -4; dy <= 4; ++dy) {
            for (int dx = -4; dx <= 4; ++dx) {
                const int away = qMax(std::abs(dx), std::abs(dy));
                if (x + dx >= 0 && x + dx < m_size && y + dy >= 0 && y + dy < m_size) {
                    fix(x + dx, y + dy, away != 2 && away != 4);
                }
            }
        }
    }

    QList<int> alignment() const
    {
        if (m_version == 1) {
            return {};
        }
        const int count = m_version / 7 + 2;
        const int step = (m_version * 4 + count * 2 + 1) / (count * 2 - 2) * 2;
        QList<int> places{6};
        for (int i = 0, place = m_size - 7; i < count - 1; ++i, place -= step) {
            places.insert(1, place);
        }
        return places;
    }

    void drawVersion()
    {
        if (m_version < 7) {
            return;
        }
        int rest = m_version;
        for (int i = 0; i < 12; ++i) {
            rest = (rest << 1) ^ ((rest >> 11) * 0x1F25);
        }
        const int bits = m_version << 12 | rest;
        for (int i = 0; i < 18; ++i) {
            const int a = m_size - 11 + i % 3;
            const int b = i / 3;
            fix(a, b, ((bits >> i) & 1) != 0);
            fix(b, a, ((bits >> i) & 1) != 0);
        }
    }

    int m_version;
    int m_size;
    QList<QByteArray> m_dark;
    QList<QByteArray> m_fixed;
};

} // namespace

QList<QByteArray> qrcode::encode(const QByteArray &text)
{
    int version = 1;
    int room = 0;
    for (;; ++version) {
        if (version > versions) {
            return {};
        }
        room = codewords[version - 1] - correction[version - 1] * blocks[version - 1];
        // Four bits for the kind, then the length, which grows with version 10.
        if (4 + (version < 10 ? 8 : 16) + text.size() * 8 <= room * 8) {
            break;
        }
    }

    QByteArray bits;
    const auto append = [&bits](int value, int count) {
        for (int i = count - 1; i >= 0; --i) {
            bits += (value >> i) & 1 ? '1' : '0';
        }
    };
    append(4, 4);
    append(int(text.size()), version < 10 ? 8 : 16);
    for (const char byte : text) {
        append(quint8(byte), 8);
    }
    bits += QByteArray(qMin<qsizetype>(4, room * 8 - bits.size()), '0');
    bits += QByteArray((8 - bits.size() % 8) % 8, '0');
    QByteArray data;
    for (qsizetype i = 0; i < bits.size(); i += 8) {
        data += char(bits.mid(i, 8).toInt(nullptr, 2));
    }
    for (int filler = 0xEC; data.size() < room; filler ^= 0xEC ^ 0x11) {
        data += char(filler);
    }

    // The data is spread over blocks, the last ones may be a byte longer.
    const int count = blocks[version - 1];
    const int degree = correction[version - 1];
    const int all = codewords[version - 1];
    const int shorter = count - all % count;
    const int length = all / count - degree;
    QList<QByteArray> parts;
    QList<QByteArray> checks;
    for (qsizetype i = 0, at = 0; i < count; ++i) {
        parts << data.mid(at, length + (i < shorter ? 0 : 1));
        at += parts.last().size();
        checks << remainder(parts.last(), degree);
    }
    QByteArray sent;
    for (int i = 0; i <= length; ++i) {
        for (const auto &part : std::as_const(parts)) {
            if (i < part.size()) {
                sent += part[i];
            }
        }
    }
    for (int i = 0; i < degree; ++i) {
        for (const auto &check : std::as_const(checks)) {
            sent += check[i];
        }
    }

    Grid grid(version);
    grid.drawPatterns();
    grid.drawData(sent);
    int best = 0;
    int least = INT_MAX;
    for (int i = 0; i < 8; ++i) {
        auto trial = grid;
        trial.mask(i);
        trial.drawFormat(i);
        if (const int penalty = trial.penalty(); penalty < least) {
            least = penalty;
            best = i;
        }
    }
    grid.mask(best);
    grid.drawFormat(best);
    return grid.rows();
}

qrcode::Provider::Provider()
    : QQuickImageProvider(QQuickImageProvider::Image)
{
}

QImage qrcode::Provider::requestImage(const QString &id, QSize *size, const QSize &)
{
    const auto rows = encode(QUrl::fromPercentEncoding(id.toUtf8()).toUtf8());
    constexpr int quiet = 3;
    const int side = int(rows.size()) + 2 * quiet;
    QImage image(side, side, QImage::Format_RGB32);
    image.fill(Qt::white);
    for (int y = 0; y < rows.size(); ++y) {
        for (int x = 0; x < rows.size(); ++x) {
            if (rows[y][x] == '1') {
                image.setPixel(x + quiet, y + quiet, qRgb(20, 20, 19));
            }
        }
    }
    if (size) {
        *size = image.size();
    }
    return image;
}
