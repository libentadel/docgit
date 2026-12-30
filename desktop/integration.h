// Only compiled in the integration build. Replace the native dialogs with
// paths inside the test runner's disposable working directory.
QString Bridge::integrationPick(const QString &purpose) {
    static int file = 0;
    static const QStringList docs = {"base.docx","left.docx","right.docx","special.docx","changed.docx","protected.docx"};
    if (purpose == "capture") return QDir::current().filePath(docs.value(file++));
    if (purpose == "new" || purpose == "open") return QDir::current().filePath("vault");
    if (purpose == "backup") return QDir::current().filePath("backup");
    return QDir::current().filePath(purpose + ".docx");
}
static void runIntegration(Window &view) {
    QTimer::singleShot(65000, &view, [] { qCritical() << "Desktop test timed out"; QCoreApplication::exit(2); });
    QObject::connect(&view, &QWebEngineView::loadFinished, &view, [&view](bool ok) {
        if (!ok) return QCoreApplication::exit(1);
        QFile test(":/app/integration.js");
        if (!test.open(QIODevice::ReadOnly)) return QCoreApplication::exit(1);
        view.page()->runJavaScript(QString::fromUtf8(test.readAll()));
        auto timer = new QTimer(&view);
        QObject::connect(timer, &QTimer::timeout, &view, [&view, timer] {
            view.page()->runJavaScript("window.checkpoint||''", [&view,timer](const QVariant &value) {
                auto key = value.toString();
                if (key.isEmpty()) return;
                timer->stop();
                qInfo() << key;
                if (key == "done") return QCoreApplication::exit(0);
                if (key.startsWith("error")) return QCoreApplication::exit(1);
                view.grab().save(key + ".png");
                view.page()->runJavaScript("window.checkpoint=''");
                timer->start();
            });
        });
        timer->start(100);
    });
}
