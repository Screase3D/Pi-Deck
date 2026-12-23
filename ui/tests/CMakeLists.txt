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
