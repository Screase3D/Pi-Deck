qt_add_executable(launcher-test launcher_test.cpp)
target_link_libraries(launcher-test PRIVATE deckcore Qt6::Test)
add_test(NAME launcher COMMAND launcher-test)
