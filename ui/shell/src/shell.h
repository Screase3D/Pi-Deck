// Opens the window. Shared by the program and the test that operates it.
#pragma once

#include <QString>

class QQmlApplicationEngine;
class QQuickWindow;

namespace shell {

/// Loads the texts for the language of the system.
void translate();

/// Loads fonts and a window, which stays hidden. Nothing on failure.
QQuickWindow *open(QQmlApplicationEngine &engine, const QString &window = QStringLiteral("Main"));

} // namespace shell
