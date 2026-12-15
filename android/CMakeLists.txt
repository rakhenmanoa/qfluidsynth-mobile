cmake_minimum_required(VERSION 3.21)
project(qfluidsynth_mobile LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_AUTOMOC ON)

find_package(Qt6 REQUIRED COMPONENTS Core Gui Qml Quick QuickControls2)

if(NOT ANDROID)
    message(FATAL_ERROR "Ce CMakeLists.txt cible Android (utiliser qt-cmake via android/build.sh).")
endif()

# Cible Rust + NDK (arm64-v8a par défaut). Le script android/build.sh exporte
# le linker NDK, QMAKE (Qt Android) et FLUIDSYNTH_ANDROID_PREFIX.
set(RUST_TARGET "aarch64-linux-android" CACHE STRING "Rust target triple Android")
set(RUST_PROFILE "release" CACHE STRING "Profil Cargo (release/debug)")
set(CARGO_TARGET_DIR "${CMAKE_BINARY_DIR}/cargo-target")
set(RUST_LIB "${CARGO_TARGET_DIR}/${RUST_TARGET}/${RUST_PROFILE}/libqfluidsynth_mobile.a")

add_custom_command(
    OUTPUT "${RUST_LIB}"
    COMMAND ${CMAKE_COMMAND} -E env
        "CARGO_TARGET_DIR=${CARGO_TARGET_DIR}"
        "FLUIDSYNTH_ANDROID_PREFIX=$ENV{FLUIDSYNTH_ANDROID_PREFIX}"
        "QMAKE=$ENV{QMAKE}"
        cargo build --lib --features android-port --target ${RUST_TARGET} --profile ${RUST_PROFILE}
    WORKING_DIRECTORY "${CMAKE_SOURCE_DIR}/.."
    DEPENDS
        "${CMAKE_SOURCE_DIR}/../Cargo.toml"
        "${CMAKE_SOURCE_DIR}/../build.rs"
        "${CMAKE_SOURCE_DIR}/../src/lib.rs"
        "${CMAKE_SOURCE_DIR}/../src/android.rs"
        "${CMAKE_SOURCE_DIR}/../src/audio.rs"
        "${CMAKE_SOURCE_DIR}/../src/bridge.rs"
        "${CMAKE_SOURCE_DIR}/../src/storage.rs"
        "${CMAKE_SOURCE_DIR}/../src/app.cpp"
        "${CMAKE_SOURCE_DIR}/../src/app.rs"
        "${CMAKE_SOURCE_DIR}/../qml/Main.qml"
    COMMENT "Compilation Rust + CXX-Qt pour ${RUST_TARGET} (${RUST_PROFILE})"
    VERBATIM
)

# Le QML vit côté Rust (cxx-qt-build compile qml/Main.qml dans la bibliothèque
# liée plus bas) : CMake ne le voit pas dans ses sources, donc le scan
# d'imports au déploiement (qmlimportscanner, via androiddeployqt) ne trouve
# aucun QML de la cible et ne déploie pas les plugins d'import
# QtQuick.Layouts / QtQuick.Dialogs / QtQuick.Controls.Basic utilisés par
# Main.qml. Au lancement, QQmlApplicationEngine échoue alors (« module … is
# not installed ») et l'application sort proprement en code 1. Remède
# documenté par Qt (androiddeployqt) : donner au scanner les imports
# référencés à l'exécution. On attache donc le vrai Main.qml à la cible — il
# n'est pas recompilé ici (HEADER_FILE_ONLY, seule la bibliothèque Rust le
# compile) — pour que le scan le voie et déploie ses plugins.
qt_add_executable(qfluidsynth_mobile "${CMAKE_SOURCE_DIR}/../android_main.cpp")
target_sources(qfluidsynth_mobile PRIVATE "${CMAKE_SOURCE_DIR}/../qml/Main.qml")
set_source_files_properties("${CMAKE_SOURCE_DIR}/../qml/Main.qml" PROPERTIES HEADER_FILE_ONLY ON)
add_custom_target(qfluidsynth_rust DEPENDS "${RUST_LIB}")
add_dependencies(qfluidsynth_mobile qfluidsynth_rust)

# Préfixe NDK de FluidSynth (vcpkg ou build local) : en-têtes et bibliothèque
# statique, résolus au link final de l'APK.
if(DEFINED ENV{FLUIDSYNTH_ANDROID_PREFIX} AND NOT "$ENV{FLUIDSYNTH_ANDROID_PREFIX}" STREQUAL "")
    target_include_directories(qfluidsynth_mobile PRIVATE "$ENV{FLUIDSYNTH_ANDROID_PREFIX}/include")
    target_link_directories(qfluidsynth_mobile PRIVATE "$ENV{FLUIDSYNTH_ANDROID_PREFIX}/lib")
endif()

target_link_libraries(qfluidsynth_mobile PRIVATE
    Qt6::Core
    Qt6::Gui
    Qt6::Qml
    Qt6::Quick
    Qt6::QuickControls2
    "${RUST_LIB}"
    fluidsynth
    log
    android
    OpenSLES
    dl
    m
)

set_target_properties(qfluidsynth_mobile PROPERTIES
    QT_ANDROID_PACKAGE_SOURCE_DIR "${CMAKE_SOURCE_DIR}"
    QT_ANDROID_MIN_SDK_VERSION 28
    QT_ANDROID_TARGET_SDK_VERSION 35
    QT_ANDROID_VERSION_CODE 1
    QT_ANDROID_VERSION_NAME "0.2.1"
    QT_ANDROID_APP_NAME "qfluidsynth-mobile"
)

# cxx-qt génère l'enregistrement du module QML dans la bibliothèque Rust ;
# Qt le charge via QQmlApplicationEngine::load("qrc:/qt/qml/.../Main.qml").
include(GNUInstallDirs)
install(TARGETS qfluidsynth_mobile
    BUNDLE DESTINATION .
    RUNTIME DESTINATION ${CMAKE_INSTALL_BINDIR}
    LIBRARY DESTINATION ${CMAKE_INSTALL_LIBDIR}
)
