qt_add_executable(launcher-test launcher_test.cpp)
target_link_libraries(launcher-test PRIVATE deckcore Qt6::Test)
add_test(NAME launcher COMMAND launcher-test)

qt_add_executable(processes-test processes_test.cpp)
target_link_libraries(processes-test PRIVATE deckshell Qt6::Test)
add_test(NAME processes COMMAND processes-test)

# Needs the simulated daemon, see tests/interface.sh.
qt_add_executable(shell-test shell_test.cpp)
target_link_libraries(shell-test PRIVATE deckshell Qt6::Test)

# Needs a stand-in for NetworkManager, see tests/network.py.
qt_add_executable(network-test network_test.cpp)
target_link_libraries(network-test PRIVATE deckshell Qt6::Test)

# Needs the simulated daemon and tests/bin, see tests/interface.sh.
qt_add_executable(desk-test desk_test.cpp)
target_link_libraries(desk-test PRIVATE deckshell Qt6::Test)

qt_add_executable(devices-test devices_test.cpp)
target_link_libraries(devices-test PRIVATE deckshell Qt6::Test)
add_test(NAME devices COMMAND devices-test)

# Needs a stand-in for BlueZ, see tests/bluetooth.py.
qt_add_executable(bluetooth-test bluetooth_test.cpp)
target_link_libraries(bluetooth-test PRIVATE deckshell Qt6::Test)

qt_add_executable(files-test files_test.cpp)
target_link_libraries(files-test PRIVATE deckshell Qt6::Test)
add_test(NAME files COMMAND files-test)

qt_add_executable(games-test games_test.cpp)
target_link_libraries(games-test PRIVATE deckshell Qt6::Network Qt6::Test ZLIB::ZLIB)
add_test(NAME games COMMAND games-test)

qt_add_executable(code-test code_test.cpp)
target_link_libraries(code-test PRIVATE deckshell Qt6::Test)
add_test(NAME code COMMAND code-test)

qt_add_executable(tunnels-test tunnels_test.cpp)
target_link_libraries(tunnels-test PRIVATE deckshell Qt6::Test)
add_test(NAME tunnels COMMAND tunnels-test)

qt_add_executable(streams-test streams_test.cpp)
target_link_libraries(streams-test PRIVATE deckshell Qt6::Network Qt6::Test)
add_test(NAME streams COMMAND streams-test)

qt_add_executable(phone-test phone_test.cpp)
target_link_libraries(phone-test PRIVATE deckshell Qt6::Network Qt6::Test)
add_test(NAME phone COMMAND phone-test)

qt_add_executable(backup-test backup_test.cpp)
target_link_libraries(backup-test PRIVATE deckshell Qt6::Test)
add_test(NAME backup COMMAND backup-test)

# The login screen runs in the program of SDDM, so only QtQuick is there.
qt_add_executable(login-test login_test.cpp)
target_link_libraries(login-test PRIVATE Qt6::Quick Qt6::Test)
target_compile_definitions(login-test PRIVATE LOGIN_THEME="${CMAKE_BINARY_DIR}/login/pideck")
add_test(NAME login COMMAND login-test)
set_tests_properties(login PROPERTIES ENVIRONMENT "QT_QPA_PLATFORM=offscreen;QT_QUICK_BACKEND=software")

qt_add_executable(camera-test camera_test.cpp)
target_link_libraries(camera-test PRIVATE deckshell Qt6::Test)
target_compile_definitions(camera-test PRIVATE STAND_INS="${CMAKE_SOURCE_DIR}/../tests/camera")
add_test(NAME camera COMMAND camera-test)

qt_add_executable(today-test today_test.cpp)
target_link_libraries(today-test PRIVATE deckshell Qt6::Test)
add_test(NAME today COMMAND today-test)

qt_add_executable(signs-test signs_test.cpp)
target_link_libraries(signs-test PRIVATE deckshell Qt6::Test)
add_test(NAME signs COMMAND signs-test)

qt_add_executable(store-test store_test.cpp flathub.h)
target_link_libraries(store-test PRIVATE deckshell Qt6::Network Qt6::Test)
target_compile_definitions(store-test PRIVATE APPSTREAM="${CMAKE_SOURCE_DIR}/../tests/appstream")
add_test(NAME store COMMAND store-test)
