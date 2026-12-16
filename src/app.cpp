// Instance Qt créée côté C++ : cxx-qt-lib ne construit pas
// QGuiApplication. Elle vit aussi longtemps que le processus.

#include <QGuiApplication>
#include <QQmlApplicationEngine>
#include <QString>
#include <QtGlobal>

#include <cstdio>

#if defined(Q_OS_ANDROID)
#include <QJniObject>
#include <android/log.h>
#endif

namespace {

QGuiApplication *appInstance = nullptr;
// Échec de chargement QML signalé par le moteur (nommé par Rust au moment
// du load, voir qfluidsynth_mobile_app_watch_engine).
static bool qmlLoadFailed = false;


void qtMessageHandler(QtMsgType type, const QMessageLogContext &context,
                      const QString &message)
{
    const char *level = "debug";
    switch (type) {
    case QtInfoMsg:
        level = "info";
        break;
    case QtWarningMsg:
        level = "warning";
        break;
    case QtCriticalMsg:
        level = "critical";
        break;
    case QtFatalMsg:
        level = "fatal";
        break;
    default:
        break;
    }
    std::fprintf(stderr, "qt[%s][%s]: %s\n", level,
                 context.category != nullptr ? context.category : "default",
                 message.toUtf8().constData());
    std::fflush(stderr);
#if defined(Q_OS_ANDROID)
    // Sur Android, stderr n'est pas visible dans logcat : on journalise aussi
    // via __android_log pour garder une trace (indispensable en CI émulateur).
    const char *tag = context.category != nullptr ? context.category : "default";
    const int prio = type == QtFatalMsg || type == QtCriticalMsg ? ANDROID_LOG_ERROR
                     : type == QtWarningMsg                      ? ANDROID_LOG_WARN
                     : type == QtInfoMsg                         ? ANDROID_LOG_INFO
                                                                : ANDROID_LOG_DEBUG;
    __android_log_print(prio, tag, "%s", message.toUtf8().constData());
#endif
}

} // namespace

extern "C" {

// Fournit le contexte Android à AndroidMidi. Depuis Qt 6.8, QtNative.activity()
// n'est plus public : la réflexion Java échoue et sans ce contexte les
// fichiers, MidiManager (USB) et Oboe (audio) sont inutilisables.
void qfluidsynth_mobile_android_set_context()
{
#if defined(Q_OS_ANDROID)
    QJniObject context = QNativeInterface::QAndroidApplication::context();
    if (!context.isValid()) {
        return;
    }
    QJniObject::callStaticMethod<void>(
        "com/qfluidsynthmobile/AndroidMidi",
        "setContext",
        "(Landroid/content/Context;)V",
        context.object());
#endif
}

void qfluidsynth_mobile_app_create(const char *applicationName)
{
    if (appInstance != nullptr) {
        return;
    }

    static int argc = 1;
    // argv[0] repris du nom fourni par Rust (applicationName) plutôt qu'une
    // chaîne codée en dur dupliquée ici : un seul nom de programme.
    static char name[256] = "qfluidsynth-mobile";
    if (applicationName != nullptr && applicationName[0] != '\0') {
        // Copie dans le tampon persistant : argv doit vivre comme
        // QGuiApplication.
        std::snprintf(name, sizeof(name), "%s", applicationName);
    }
    static char *argv[] = {name, nullptr};

    qInstallMessageHandler(qtMessageHandler);

    appInstance = new QGuiApplication(argc, argv);

    const QString nameFromRust = applicationName != nullptr
        ? QString::fromUtf8(applicationName)
        : QStringLiteral("qfluidsynth-mobile");

    appInstance->setApplicationName(nameFromRust);
    appInstance->setApplicationDisplayName(
        QStringLiteral("qfluidsynth-mobile"));
    appInstance->setDesktopFileName(nameFromRust);
}

void qfluidsynth_mobile_app_watch_engine(void *enginePtr)
{
    if (enginePtr == nullptr) {
        return;
    }
    auto *engine = static_cast<QQmlApplicationEngine *>(enginePtr);
    // objectCreationFailed (Qt >= 6.4) : le load QML a échoué. On le retient
    // pour que exec() rende un code d'erreur explicite au lieu d'une fenêtre
    // vide silencieuse.
    qmlLoadFailed = false;
    QObject::connect(engine, &QQmlApplicationEngine::objectCreationFailed,
                     engine, [](const QUrl &) { qmlLoadFailed = true; });
}

int qfluidsynth_mobile_app_qml_failed()
{
    return qmlLoadFailed ? 1 : 0;
}

int qfluidsynth_mobile_app_exec()
{
    if (appInstance == nullptr) {
        return 1;
    }
    const int code = appInstance->exec();
    if (code == 0 && qmlLoadFailed) {
        // Sans fenêtre et sans erreur visible : on sort en échec clair.
        std::fprintf(stderr, "qfluidsynth-mobile: le chargement QML a échoué\n");
        std::fflush(stderr);
#if defined(Q_OS_ANDROID)
        __android_log_print(ANDROID_LOG_ERROR, "qfluidsynth-mobile",
                            "le chargement QML a échoué");
#endif
        return 1;
    }
    return code;
}

} // extern "C"
