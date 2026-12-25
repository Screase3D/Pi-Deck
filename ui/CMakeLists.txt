cmake_minimum_required(VERSION 3.25)

# One version for everything, kept in the Cargo workspace.
file(STRINGS "${CMAKE_CURRENT_SOURCE_DIR}/../Cargo.toml" version_line REGEX "^version = ")
string(REGEX MATCH "[0-9]+\\.[0-9]+\\.[0-9]+[^\"]*" PIDECK_VERSION "${version_line}")
string(REGEX MATCH "^[0-9.]+" PIDECK_VERSION_NUMBER "${PIDECK_VERSION}")
project(pideck-shell VERSION ${PIDECK_VERSION_NUMBER} LANGUAGES CXX)

option(PIDECK_QML_CACHE "Compile QML ahead of time. Ties the program to this Qt version." ON)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)
if(NOT CMAKE_BUILD_TYPE)
    set(CMAKE_BUILD_TYPE Release)
endif()

include(CTest)
include(GNUInstallDirs)
find_package(Qt6 6.4 REQUIRED COMPONENTS Core DBus Gui Network Qml Quick)
# The programs of Debian, see shelf.cpp.
find_package(AppStreamQt 1.0 REQUIRED)
# Compressed discs, see discs.cpp.
find_package(ZLIB REQUIRED)
qt_standard_project_setup()
if(QT_KNOWN_POLICY_QTP0004)
    # Every QML file imports the module, so directories need no qmldir.
    qt_policy(SET QTP0004 OLD)
endif()
add_compile_options(-Wall -Wextra)
add_compile_definitions(QT_NO_CAST_FROM_ASCII QT_NO_KEYWORDS)

add_subdirectory(shell)
add_subdirectory(login)
if(BUILD_TESTING)
    find_package(Qt6 REQUIRED COMPONENTS Test)
    add_subdirectory(tests)
endif()
