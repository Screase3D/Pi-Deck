// Opens the window. Shared by the program and the test that operates it.
#pragma once

class QQmlApplicationEngine;
class QQuickWindow;

namespace shell {

/// Loads the texts for the language of the system.
void translate();

/// Loads fonts and the main window, which stays hidden. Nothing on failure.
QQuickWindow *open(QQmlApplicationEngine &engine);

} // namespace shell
