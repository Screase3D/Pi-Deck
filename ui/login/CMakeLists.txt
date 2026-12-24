# The login screen is a theme for SDDM. It is loaded by a program that is not
# ours, so everything it needs lies next to it. Put together here, so that the
# tests load the same directory that is installed.
set(theme "${CMAKE_CURRENT_BINARY_DIR}/pideck")
file(GLOB parts CONFIGURE_DEPENDS *.qml)
set(shell "${CMAKE_CURRENT_SOURCE_DIR}/../shell")
file(COPY ${parts} metadata.desktop theme.conf icons DESTINATION "${theme}")
file(COPY "${shell}/fonts/Inter-Medium.ttf" "${shell}/fonts/Inter-SemiBold.ttf"
    "${shell}/fonts/JetBrainsMono-Bold.ttf" "${shell}/fonts/JetBrainsMono-ExtraBold.ttf"
    DESTINATION "${theme}/fonts")
configure_file(background.jpg "${theme}/background.jpg" COPYONLY)
# Changes count without running CMake by hand.
set_property(DIRECTORY APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS ${parts} metadata.desktop theme.conf)
install(DIRECTORY "${theme}" DESTINATION "${CMAKE_INSTALL_DATADIR}/sddm/themes")
