#include <QApplication>
#include <QCloseEvent>
#include <QFileDialog>
#include <QJsonDocument>
#include <QJsonObject>
#include <QMessageBox>
#include <QProcess>
#include <QRegularExpression>
#include <QResource>
#include <QSettings>
#include <QStandardPaths>
#include <QTemporaryDir>
#include <QTimer>
#include <QWebChannel>
#include <QWebEnginePage>
#include <QWebEngineProfile>
#include <QWebEngineSettings>
#include <QWebEngineUrlRequestInterceptor>
#include <QWebEngineView>

static const QUrl entry("qrc:/app/index.html");

class LocalOnly : public QWebEngineUrlRequestInterceptor {
public:
    void interceptRequest(QWebEngineUrlRequestInfo &req) override {
        const auto scheme = req.requestUrl().scheme();
        if (scheme != "qrc" && scheme != "data" && scheme != "blob") req.block(true);
    }
};

class Page : public QWebEnginePage {
public:
    using QWebEnginePage::QWebEnginePage;
    bool acceptNavigationRequest(const QUrl &url, NavigationType, bool main) override {
        return main && url == entry;
    }
    QWebEnginePage *createWindow(WebWindowType) override { return nullptr; }
};

class Window : public QWebEngineView {
public:
    bool processing = false;
    void closeEvent(QCloseEvent *event) override {
        if (processing) { event->ignore(); return; }
        QWebEngineView::closeEvent(event);
    }
};

// The renderer supplies revision numbers and decisions. Only the native
// picker chooses filesystem paths. One asynchronous operation runs at a time.
class Bridge : public QObject {
    Q_OBJECT
    Window *view;
    QSettings settings;
    QTemporaryDir sample;
    QString vault;
    bool demo = false;
    QString pick(const QString &purpose, const QString &suggest = {}) {
#ifdef DOCGIT_INTEGRATION
        Q_UNUSED(suggest);
        return integrationPick(purpose);
#else
        if (purpose == "capture")
            return QFileDialog::getOpenFileName(view, "Capture a saved copy", {}, "Word documents (*.docx *.DOCX)");
        if (purpose == "draft" || purpose == "restore") {
            auto dir = QStandardPaths::writableLocation(QStandardPaths::DocumentsLocation);
            auto file = QFileDialog::getSaveFileName(view, "Choose a new filename", QDir(dir).filePath(suggest),
                "Word documents (*.docx)", nullptr, QFileDialog::DontConfirmOverwrite);
            if (!file.isEmpty() && !file.endsWith(".docx", Qt::CaseInsensitive)) file += ".docx";
            return file;
        }
        return QFileDialog::getExistingDirectory(view,
            purpose == "new" ? "Choose a folder for a new vault" :
            purpose == "backup" ? "Choose a separate folder for your backup" : "Open a DocGit vault");
#endif
    }
    void fail(const QString &error) {
        view->processing = false;
        emit completed(false, error);
    }
    bool validKey(const QString &key) const {
        static const QRegularExpression pattern("^(preferences|choices/[0-9a-f]{64})$");
        return pattern.match(key).hasMatch();
    }
public:
    explicit Bridge(Window *window) : QObject(window), view(window) {}
#ifdef DOCGIT_INTEGRATION
    QString integrationPick(const QString &purpose);
#endif
signals:
    void completed(bool success, QString result);
public slots:
    QString load(QString key) {
        if (key == "recent" || validKey(key)) return settings.value(key).toString();
        return {};
    }
    bool save(QString key, QString data) {
        if (!validKey(key) || data.size() > 4000000) return false;
        settings.setValue(key, data);
        settings.sync();
        return settings.status() == QSettings::NoError;
    }
    void run(QString action, QVariantMap args) {
        if (view->processing) return;
        view->processing = true;
        const auto id = [&](const QString &key) { return QString::number(args.value(key).toLongLong()); };
        auto cancel = [&] { fail({}); };
        QString path = vault, command = action, output;
        QStringList flags;
        QByteArray input;
        const bool opening = action == "sample" || action == "new" || action == "open" || action == "recent";
        if (opening) {
            if (action == "sample") {
                if (!sample.isValid()) return fail("Cannot create the temporary sample folder.");
                path = sample.path();
                command = QFileInfo::exists(path + "/vault.sqlite") ? "history" : "init";
            } else {
                path = action == "recent" ? load("recent") : pick(action);
                if (path.isEmpty()) return cancel();
                command = action == "new" ? "init" : "history";
            }
        } else if (path.isEmpty()) {
            return fail("Open a vault first.");
        } else if (action == "capture") {
            QString file;
            if (demo) {
                const QString side = args.value("side").toString();
                if (!QStringList{"base","left","right"}.contains(side))
                    return fail("Create a personal vault to add your own files.");
                file = path + "/" + side + ".docx";
                if (!QFileInfo::exists(file) && !QFile::copy(":/app/" + side + ".docx", file))
                    return fail("Cannot unpack the sample documents.");
            } else {
                file = pick(action);
                if (file.isEmpty()) return cancel();
            }
            flags << file;
            if (id("parent") == "0") flags << "--new";
            else flags << "--parent" << id("parent");
            const auto label = args.value("label").toString().trimmed();
            flags << ("--label=" + (label.isEmpty() ? QFileInfo(file).fileName() : label.left(120)));
        } else if (action == "review" || action == "draft" || action == "restore") {
            if (action == "restore") flags << id("revision");
            else flags << "--base" << id("base") << "--left" << id("left") << "--right" << id("right");
            if (action == "review") flags << "--workspace";
            else {
                if (action == "draft") {
                    flags << "--stdin";
                    input = QJsonDocument::fromVariant(args.value("decisions")).toJson(QJsonDocument::Compact);
                }
                QString stem = args.value("name").toString().section('/', -1).section('\\', -1).left(100);
                stem.replace(QRegularExpression("[^\\p{L}\\p{N} _-]"), "_");
                output = pick(action, stem + (action == "draft" ? " reviewed.docx" : " restored.docx"));
                if (output.isEmpty()) return cancel();
                if (QFileInfo::exists(output)) return fail("That file already exists. Choose a new filename.");
                flags << "--out" << output;
            }
        } else if (action == "backup") {
            output = pick(action);
            if (output.isEmpty()) return cancel();
            flags << "--out" << output;
        } else if (action != "history" && action != "verify" && action != "stats") {
            return fail("Unsupported action.");
        }
        auto process = new QProcess(this);
        connect(process, &QProcess::errorOccurred, this, [this, process](QProcess::ProcessError e) {
            if (e == QProcess::FailedToStart) {
                process->deleteLater();
                fail("Cannot start the Rust engine. Check the docgit executable beside DocGit.");
            }
        });
        connect(process, &QProcess::finished, this, [=, this](int code, QProcess::ExitStatus status) {
            process->deleteLater();
            if (code || status != QProcess::NormalExit) {
                auto error = QString::fromUtf8(process->readAllStandardError()).trimmed();
                return fail(error.isEmpty() ? "The local engine stopped unexpectedly." : error);
            }
            QString result = QString::fromUtf8(process->readAllStandardOutput()).trimmed();
            if (opening) {
                vault = path;
                demo = action == "sample";
                if (!demo) settings.setValue("recent", vault);
                result = demo ? "Practice vault" : vault;
            }
            view->processing = false;
            emit completed(true, output.isEmpty() ? result : output);
        });
        process->start(QCoreApplication::applicationDirPath() + "/docgit", QStringList{command, path} + flags);
        if (!input.isEmpty()) process->write(input);
        process->closeWriteChannel();
    }
};

#ifdef DOCGIT_INTEGRATION
#include "integration.h"
#endif

int main(int argc, char **argv) {
    QApplication app(argc, argv);
    app.setApplicationName("DocGit");
    app.setDesktopFileName("docgit");
    app.setOrganizationName("DocGit");
    if (!QResource::registerResource(app.applicationDirPath() + "/docgit.rcc")) {
        QMessageBox::critical(nullptr, "DocGit", "Missing desktop resources. Rebuild the desktop application.");
        return 1;
    }
    LocalOnly local;
    QWebEngineProfile profile;
    profile.setUrlRequestInterceptor(&local);
    Window view;
    view.setPage(new Page(&profile, &view));
    view.setWindowIcon(QIcon(":/app/docgit.svg"));
    view.setWindowTitle("DocGit");
    view.resize(1440, 920);
    view.setMinimumSize(800, 580);
    view.setAcceptDrops(false);
    view.setContextMenuPolicy(Qt::NoContextMenu);
    view.settings()->setAttribute(QWebEngineSettings::LocalContentCanAccessFileUrls, false);
    view.settings()->setAttribute(QWebEngineSettings::LocalContentCanAccessRemoteUrls, false);
    view.settings()->setAttribute(QWebEngineSettings::JavascriptCanOpenWindows, false);
    QWebChannel channel;
    Bridge bridge(&view);
    channel.registerObject("desktop", &bridge);
    view.page()->setWebChannel(&channel);
#ifdef DOCGIT_INTEGRATION
    runIntegration(view);
#endif
    view.load(entry);
    view.show();
    return app.exec();
}
#include "main.moc"
