// Instance Qt créée côté C++ : cxx-qt-lib ne construit pas
// QGuiApplication. Elle vit aussi longtemps que le processus.

#include <QGuiApplication>
#include <QString>
#include <QtGlobal>

#include <cstdio>

namespace {

QGuiApplication *appInstance = nullptr;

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
}

} // namespace

extern "C" {

void qfluidsynth_mobile_app_create(const char *applicationName)
{
    if (appInstance != nullptr) {
        return;
    }

    static int argc = 1;
    static char name[] = "qfluidsynth-mobile";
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

int qfluidsynth_mobile_app_exec()
{
    if (appInstance == nullptr) {
        return 1;
    }
    return appInstance->exec();
}

} // extern "C"
