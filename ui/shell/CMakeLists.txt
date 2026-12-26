set(qml_files
    qml/LockPicture.qml
    qml/Main.qml
    qml/CameraWindow.qml
    qml/Theme.qml
    qml/Fmt.qml
    qml/FocusFrame.qml
    qml/OnTop.qml
    qml/ControllerMaps.qml
    qml/PadLayouts.qml
    qml/PageHost.qml
    qml/Scenes.qml
    qml/Tint.qml
    qml/Setup.qml
    qml/Backdrop.qml
    qml/QuickMenu.qml
    qml/controls/ActionRow.qml
    qml/controls/AppTile.qml
    qml/controls/Bubble.qml
    qml/controls/ChoiceRow.qml
    qml/controls/ClipBox.qml
    qml/controls/ClockBar.qml
    qml/controls/ColourPicker.qml
    qml/controls/ConfirmBox.qml
    qml/controls/DeckButton.qml
    qml/controls/DeckSlider.qml
    qml/controls/DeckText.qml
    qml/controls/DeviceRow.qml
    qml/controls/ExamBox.qml
    qml/controls/FanIcon.qml
    qml/controls/FilePane.qml
    qml/controls/FooterBar.qml
    qml/controls/FormBox.qml
    qml/controls/GameTile.qml
    qml/controls/Glyph.qml
    qml/controls/HeaderBar.qml
    qml/controls/Heading.qml
    qml/controls/HistoryGraph.qml
    qml/controls/InputBox.qml
    qml/controls/KeyHint.qml
    qml/controls/ControllerBox.qml
    qml/controls/ControllerPicture.qml
    qml/controls/KeysBox.qml
    qml/controls/LaunchCover.qml
    qml/controls/MenuBox.qml
    qml/controls/NewsBox.qml
    qml/controls/NoticeRow.qml
    qml/controls/Optimiser.qml
    qml/controls/PadPart.qml
    qml/controls/Panel.qml
    qml/controls/PickBox.qml
    qml/controls/PictureBox.qml
    qml/controls/BackgroundRow.qml
    qml/controls/ClockFace.qml
    qml/controls/PictureTile.qml
    qml/controls/RoundPicture.qml
    qml/controls/PickRow.qml
    qml/controls/Pivot.qml
    qml/controls/PowerMenu.qml
    qml/controls/ProfilePicker.qml
    qml/controls/ProgramIcon.qml
    qml/controls/ProposalBanner.qml
    qml/controls/QuickTile.qml
    qml/controls/SearchBox.qml
    qml/controls/Segmented.qml
    qml/controls/SignalIcon.qml
    qml/controls/SlashMeter.qml
    qml/controls/SliderRow.qml
    qml/controls/SignsBox.qml
    qml/controls/SketchBox.qml
    qml/controls/SpacesBox.qml
    qml/controls/StartTile.qml
    qml/controls/StoreCard.qml
    qml/controls/StoreSheet.qml
    qml/controls/Stepper.qml
    qml/controls/SwitchRow.qml
    qml/controls/Tap.qml
    qml/controls/TextField.qml
    qml/controls/Toast.qml
    qml/controls/TrialBanner.qml
    qml/controls/ValueRow.qml
    qml/controls/WifiList.qml
    qml/controls/WindowCard.qml
    qml/controls/Dial.qml
    qml/controls/MonthGrid.qml
    qml/controls/RingBox.qml
    qml/controls/TileList.qml
    qml/controls/TileChooser.qml
    qml/controls/TimeBox.qml
    qml/controls/TimerRow.qml
    qml/controls/TodayBox.qml
    qml/controls/TodayCard.qml
    qml/controls/RegionRows.qml
    qml/controls/RestClock.qml
    qml/controls/WeatherIcon.qml
    qml/pages/AppsPage.qml
    qml/pages/CatalogPage.qml
    qml/pages/ChatPage.qml
    qml/pages/CheckPage.qml
    qml/pages/ClockPage.qml
    qml/pages/FanPage.qml
    qml/pages/FilesPage.qml
    qml/pages/GamesPage.qml
    qml/pages/HistoryPage.qml
    qml/pages/LayoutsPage.qml
    qml/pages/MonitorPage.qml
    qml/pages/NetworkPage.qml
    qml/pages/PowerPage.qml
    qml/pages/ProjectsPage.qml
    qml/pages/ProcessPage.qml
    qml/pages/RemotePage.qml
    qml/pages/SelfTestPage.qml
    qml/pages/ServicesPage.qml
    qml/pages/SettingsPage.qml
    qml/pages/StartPage.qml
    qml/pages/StoragePage.qml
    qml/pages/StreamPage.qml
    qml/pages/TidyPage.qml
    qml/pages/TransferPage.qml
    qml/pages/ColoursPage.qml
    qml/controls/TestPicture.qml
    qml/controls/TintEffect.qml
    qml/pages/TunnelPage.qml
    qml/pages/TweaksPage.qml
    qml/pages/UpdatePage.qml
    qml/pages/WindowsPage.qml
    qml/settings/BackupSettings.qml
    qml/settings/BluetoothSettings.qml
    qml/settings/RestSettings.qml
    qml/settings/GameSettings.qml
    qml/settings/InputSettings.qml
    qml/settings/ControllerSettings.qml
    qml/settings/ProgramSettings.qml
    qml/settings/ScreenSettings.qml
    qml/settings/SoundSettings.qml
)
set_source_files_properties(qml/Theme.qml qml/Fmt.qml qml/PadLayouts.qml qml/ControllerMaps.qml qml/Scenes.qml qml/Tint.qml PROPERTIES QT_QML_SINGLETON_TYPE TRUE)

if(PIDECK_QML_CACHE)
    set(cache_option "")
else()
    set(cache_option NO_CACHEGEN)
endif()

# Everything but main, so that the tests can use it.
qt_add_library(deckcore STATIC
    src/consoles.cpp src/consoles.h
    src/cores.cpp src/cores.h
    src/discs.cpp src/discs.h
    src/fileops.cpp src/fileops.h
    src/launcher.cpp src/launcher.h
    src/mimeapps.cpp src/mimeapps.h
)
target_link_libraries(deckcore PUBLIC Qt6::Core PRIVATE ZLIB::ZLIB)
target_include_directories(deckcore PUBLIC src)

# The interface is a library too, so that a test can operate it.
qt_add_library(deckshell STATIC)
qt_add_qml_module(deckshell
    URI PiDeck
    VERSION 1.0
    NO_PLUGIN
    OUTPUT_DIRECTORY "${CMAKE_CURRENT_BINARY_DIR}/PiDeck"
    RESOURCE_PREFIX /qt/qml
    ${cache_option}
    QML_FILES ${qml_files}
    SOURCES
        src/audio.cpp src/audio.h
        src/backlight.cpp src/backlight.h
        src/backup.cpp src/backup.h
        src/bluetooth.cpp src/bluetooth.h
        src/chat.cpp src/chat.h
        src/controllers.cpp src/controllers.h
        src/covers.cpp src/covers.h
        src/daemon.cpp src/daemon.h
        src/desk.cpp src/desk.h
        src/door.cpp src/door.h
        src/drives.cpp src/drives.h
        src/emulators.cpp src/emulators.h
        src/exam.cpp src/exam.h
        src/exchange.cpp src/exchange.h
        src/remote.cpp src/remote.h
        src/finder.cpp src/finder.h
        src/folder.cpp src/folder.h
        src/framemeter.cpp src/framemeter.h
        src/games.cpp src/games.h
        src/glyphs.cpp src/glyphs.h
        src/idle.cpp src/idle.h
        src/lineshape.cpp src/lineshape.h
        src/meter.cpp src/meter.h
        src/navigator.cpp src/navigator.h
        src/layouts.cpp src/layouts.h
        src/mixer.cpp src/mixer.h
        src/network.cpp src/network.h
        src/pictures.cpp src/pictures.h
        src/places.cpp src/places.h
        src/player.cpp src/player.h
        src/prefs.cpp src/prefs.h
        src/processes.cpp src/processes.h
        src/programs.cpp src/programs.h
        src/qrcode.cpp src/qrcode.h
        src/projects.cpp src/projects.h
        src/recorder.cpp src/recorder.h
        src/regions.cpp src/regions.h
        src/camera.cpp src/camera.h
        src/cameraview.cpp src/cameraview.h
        src/sections.h
        src/session.cpp src/session.h
        src/signs.cpp src/signs.h
        src/sketch.cpp src/sketch.h
        src/shelf.cpp src/shelf.h
        src/shell.cpp src/shell.h
        src/storage.cpp src/storage.h
        src/store.cpp src/store.h
        src/streams.cpp src/streams.h
        src/thumbs.cpp src/thumbs.h
        src/timers.cpp src/timers.h
        src/transfers.cpp src/transfers.h
        src/tunnels.cpp src/tunnels.h
        src/weather.cpp src/weather.h
        src/wine.cpp src/wine.h
)
target_include_directories(deckshell PUBLIC src)
target_compile_definitions(deckshell PUBLIC PIDECK_VERSION="${PIDECK_VERSION}")
target_link_libraries(deckshell PUBLIC deckcore Qt6::DBus Qt6::Gui Qt6::Network Qt6::Qml Qt6::Quick PRIVATE AppStreamQt)

qt_add_executable(pideck-shell src/main.cpp)
target_link_libraries(pideck-shell PRIVATE deckshell)

# Translations. English is the source language.
find_program(LRELEASE NAMES lrelease HINTS /usr/lib/qt6/bin REQUIRED)
find_program(LUPDATE NAMES lupdate HINTS /usr/lib/qt6/bin)
set(ts "${CMAKE_CURRENT_SOURCE_DIR}/i18n/pideck_de.ts")
set(qm "${CMAKE_CURRENT_BINARY_DIR}/pideck_de.qm")
add_custom_command(OUTPUT "${qm}" COMMAND "${LRELEASE}" -silent "${ts}" -qm "${qm}" DEPENDS "${ts}" VERBATIM)
# Even English needs one, for "1 program" and "2 programs".
set(plurals "${CMAKE_CURRENT_SOURCE_DIR}/i18n/pideck_en.ts")
set(plurals_qm "${CMAKE_CURRENT_BINARY_DIR}/pideck_en.qm")
add_custom_command(OUTPUT "${plurals_qm}" COMMAND "${LRELEASE}" -silent "${plurals}" -qm "${plurals_qm}" DEPENDS "${plurals}" VERBATIM)
if(LUPDATE)
    add_custom_target(update-translations
        COMMAND "${LUPDATE}" -no-obsolete -locations none -source-language en -target-language de
                "${CMAKE_CURRENT_SOURCE_DIR}/src" "${CMAKE_CURRENT_SOURCE_DIR}/qml" -ts "${ts}"
        COMMAND "${LUPDATE}" -no-obsolete -locations none -pluralonly -source-language en -target-language en_GB
                "${CMAKE_CURRENT_SOURCE_DIR}/src" "${CMAKE_CURRENT_SOURCE_DIR}/qml" -ts "${plurals}"
        VERBATIM)
endif()
set_source_files_properties("${qm}" PROPERTIES QT_RESOURCE_ALIAS pideck_de.qm)
set_source_files_properties("${plurals_qm}" PROPERTIES QT_RESOURCE_ALIAS pideck_en.qm)
qt_add_resources(deckshell translations PREFIX /i18n FILES "${qm}" "${plurals_qm}")

file(GLOB fonts RELATIVE "${CMAKE_CURRENT_SOURCE_DIR}" CONFIGURE_DEPENDS fonts/*.ttf)
file(GLOB images RELATIVE "${CMAKE_CURRENT_SOURCE_DIR}" CONFIGURE_DEPENDS images/*.jpg images/*.png)
file(GLOB icons RELATIVE "${CMAKE_CURRENT_SOURCE_DIR}" CONFIGURE_DEPENDS icons/*.svg)
qt_add_resources(deckshell assets PREFIX / FILES ${fonts} ${images} ${icons} shaders/tint.frag.qsb sounds/chime.wav web/phone.html web/pin.html
    signs/signs.txt)

# Shown after an update.
set(changes "${CMAKE_CURRENT_SOURCE_DIR}/../../CHANGELOG.md")
set_source_files_properties("${changes}" PROPERTIES QT_RESOURCE_ALIAS CHANGELOG.md)
qt_add_resources(deckshell changes PREFIX / FILES "${changes}")

install(TARGETS pideck-shell RUNTIME DESTINATION "${CMAKE_INSTALL_BINDIR}")
