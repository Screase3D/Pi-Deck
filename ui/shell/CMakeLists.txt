set(qml_files
    qml/Main.qml
    qml/Theme.qml
    qml/Fmt.qml
    qml/Setup.qml
    qml/QuickMenu.qml
    qml/controls/AppTile.qml
    qml/controls/ConfirmBox.qml
    qml/controls/DeckButton.qml
    qml/controls/DeckSlider.qml
    qml/controls/DeckText.qml
    qml/controls/FanIcon.qml
    qml/controls/FocusRing.qml
    qml/controls/FooterBar.qml
    qml/controls/HeaderBar.qml
    qml/controls/Heading.qml
    qml/controls/HistoryGraph.qml
    qml/controls/KeyHint.qml
    qml/controls/Panel.qml
    qml/controls/Pivot.qml
    qml/controls/ProfilePicker.qml
    qml/controls/Segmented.qml
    qml/controls/SlashMeter.qml
    qml/controls/Stepper.qml
    qml/controls/SwitchRow.qml
    qml/controls/Toast.qml
    qml/controls/ValueRow.qml
    qml/pages/AppsPage.qml
    qml/pages/FanPage.qml
    qml/pages/HistoryPage.qml
    qml/pages/MonitorPage.qml
    qml/pages/PowerPage.qml
    qml/pages/StartPage.qml
    qml/pages/UpdatePage.qml
)
set_source_files_properties(qml/Theme.qml qml/Fmt.qml PROPERTIES QT_QML_SINGLETON_TYPE TRUE)

if(PIDECK_QML_CACHE)
    set(cache_option "")
else()
    set(cache_option NO_CACHEGEN)
endif()

# Everything but main, so that the tests can use it.
qt_add_library(deckcore STATIC
    src/launcher.cpp src/launcher.h
)
target_link_libraries(deckcore PUBLIC Qt6::Core)
target_include_directories(deckcore PUBLIC src)

qt_add_executable(pideck-shell src/main.cpp)
qt_add_qml_module(pideck-shell
    URI PiDeck
    VERSION 1.0
    RESOURCE_PREFIX /qt/qml
    ${cache_option}
    QML_FILES ${qml_files}
    SOURCES
        src/daemon.cpp src/daemon.h
        src/lineshape.cpp src/lineshape.h
        src/meter.cpp src/meter.h
        src/navigator.cpp src/navigator.h
        src/prefs.cpp src/prefs.h
        src/programs.cpp src/programs.h
        src/session.cpp src/session.h
)
target_include_directories(pideck-shell PRIVATE src)
target_compile_definitions(pideck-shell PRIVATE PIDECK_VERSION="${PIDECK_VERSION}")
target_link_libraries(pideck-shell PRIVATE deckcore Qt6::DBus Qt6::Gui Qt6::Qml Qt6::Quick)

# Translations. English is the source language.
find_program(LRELEASE NAMES lrelease HINTS /usr/lib/qt6/bin REQUIRED)
find_program(LUPDATE NAMES lupdate HINTS /usr/lib/qt6/bin)
set(ts "${CMAKE_CURRENT_SOURCE_DIR}/i18n/pideck_de.ts")
set(qm "${CMAKE_CURRENT_BINARY_DIR}/pideck_de.qm")
add_custom_command(OUTPUT "${qm}" COMMAND "${LRELEASE}" -silent "${ts}" -qm "${qm}" DEPENDS "${ts}" VERBATIM)
if(LUPDATE)
    add_custom_target(update-translations
        COMMAND "${LUPDATE}" -no-obsolete -locations none -source-language en -target-language de
                "${CMAKE_CURRENT_SOURCE_DIR}/src" "${CMAKE_CURRENT_SOURCE_DIR}/qml" -ts "${ts}"
        VERBATIM)
endif()
set_source_files_properties("${qm}" PROPERTIES QT_RESOURCE_ALIAS pideck_de.qm)
qt_add_resources(pideck-shell translations PREFIX /i18n FILES "${qm}")

file(GLOB fonts RELATIVE "${CMAKE_CURRENT_SOURCE_DIR}" fonts/*.ttf)
qt_add_resources(pideck-shell assets PREFIX / FILES ${fonts} images/hero.jpg)

install(TARGETS pideck-shell RUNTIME DESTINATION "${CMAKE_INSTALL_BINDIR}")
