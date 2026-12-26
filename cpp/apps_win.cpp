// The apps Explorer's Open With menu offers for a file, and opening the
// file with one of them, or another app of a name or path the user typed
// (appsToOpen and openWithApp in native.h), through the shell's
// association handlers and ShellExecuteEx; and the preview pane's
// thumbnails and icons, as Explorer shows them (makeThumbnail), and what
// its Details say of a file (fileProperties); and shutting down, which
// waits for unsaved changes (askBeforeSessionEnds). Windows only, which
// build.rs adds only there (native.cpp has what the others get): apart,
// as windows.h's macros would clash with native.cpp's names.

#include "native.h"

#include <QtCore/QDeadlineTimer>
#include <QtCore/QFileInfo>
#include <QtCore/QJsonArray>
#include <QtCore/QJsonDocument>
#include <QtCore/QJsonObject>
#include <QtCore/QMutex>
#include <QtCore/QSize>
#include <QtCore/QThreadPool>
#include <QtCore/QWaitCondition>
#include <QtGui/QGuiApplication>
#include <QtGui/QImage>
#include <QtGui/QSessionManager>
#include <QtGui/QWindow>

#include <atomic>
#include <cstdlib>
#include <memory>
#include <string>

#include <QtCore/qt_windows.h>
#include <propkey.h>
#include <propsys.h>
#include <propvarutil.h>
#include <shellapi.h>
#include <shlobj.h>
#include <shlwapi.h>
#include <shobjidl.h>
#include <wrl/client.h>

using Microsoft::WRL::ComPtr;

namespace {

// COM on this thread while it's in scope. The GUI thread has it already
// (Qt's OleInitialize), and then this only counts once more.
struct ComScope
{
  HRESULT result = CoInitializeEx(nullptr, COINIT_APARTMENTTHREADED);
  ~ComScope()
  {
    if (SUCCEEDED(result))
      CoUninitialize();
  }
};

// What Windows looks a file's apps up by: its extension, as Explorer reads
// it (a dotfile's whole name, `.gitignore`), or `.` for none.
std::wstring
extensionOf(const QString& path)
{
  const QString name = QFileInfo(path).fileName();
  const qsizetype dot = name.lastIndexOf(u'.');
  return (dot < 0 ? QStringLiteral(".") : name.sliced(dot)).toStdWString();
}

// A string the shell gave, freed after.
QString
taken(LPWSTR text)
{
  const QString string = text ? QString::fromWCharArray(text) : QString();
  CoTaskMemFree(text);
  return string;
}

// The handlers Explorer's Open With menu shows for `extension`, or null.
ComPtr<IEnumAssocHandlers>
handlersOf(const std::wstring& extension)
{
  ComPtr<IEnumAssocHandlers> handlers;
  if (FAILED(SHAssocEnumHandlers(extension.c_str(), ASSOC_FILTER_RECOMMENDED, &handlers)))
    return nullptr;
  return handlers;
}

// `bitmap`, a thumbnail the shell made (32 bits a pixel, its rows bottom
// up or top down), as a QImage. A thumbnail with transparency (a PNG's)
// has its alpha premultiplied, as AlphaBlend takes it, but one without
// (a photo's) has it all 0, which would be clear: then it's opaque. One
// whose colors are over their alpha isn't premultiplied, as some
// providers make it.
QImage
imageOf(HBITMAP bitmap)
{
  BITMAP info = {};
  if (!GetObjectW(bitmap, sizeof(info), &info) || info.bmWidth <= 0 || info.bmHeight == 0)
    return {};
  const int width = info.bmWidth;
  const int height = std::abs(info.bmHeight);
  QImage image(width, height, QImage::Format_ARGB32_Premultiplied);
  if (image.isNull())
    return {};
  // Top down, as a QImage's rows are, each 4 bytes a pixel, as its are
  // (blue first, then green, red and alpha: a QRgb on Windows' x86).
  BITMAPINFO format = {};
  format.bmiHeader.biSize = sizeof(BITMAPINFOHEADER);
  format.bmiHeader.biWidth = width;
  format.bmiHeader.biHeight = -height;
  format.bmiHeader.biPlanes = 1;
  format.bmiHeader.biBitCount = 32;
  format.bmiHeader.biCompression = BI_RGB;
  HDC screen = GetDC(nullptr);
  const int rows = GetDIBits(screen, bitmap, 0, UINT(height), image.bits(), &format, DIB_RGB_COLORS);
  ReleaseDC(nullptr, screen);
  if (rows != height)
    return {};
  bool alpha = false;
  bool straight = false;
  for (int y = 0; y < height; ++y) {
    const auto* line = reinterpret_cast<const QRgb*>(image.constScanLine(y));
    for (int x = 0; x < width; ++x) {
      const int a = qAlpha(line[x]);
      alpha = alpha || a != 0;
      straight = straight || qRed(line[x]) > a || qGreen(line[x]) > a || qBlue(line[x]) > a;
    }
  }
  if (!alpha) {
    for (int y = 0; y < height; ++y) {
      auto* line = reinterpret_cast<QRgb*>(image.scanLine(y));
      for (int x = 0; x < width; ++x)
        line[x] |= 0xff000000;
    }
    image.reinterpretAsFormat(QImage::Format_RGB32);
  } else if (straight) {
    image.reinterpretAsFormat(QImage::Format_ARGB32);
  }
  return image;
}

// The ProgID of the entry `handler` is (`Koil.Text`, `VSCode.txt`, a
// Store app's `AppX…`), or empty: one an app's `Applications\<exe>` key
// lists (its SupportedTypes, or the type's OpenWithList) has none.
std::wstring
progIdOf(IAssocHandler* handler)
{
  ComPtr<IObjectWithProgID> object;
  LPWSTR id = nullptr;
  if (FAILED(handler->QueryInterface(IID_PPV_ARGS(&object))) || FAILED(object->GetProgID(&id)))
    return {};
  return taken(id).toStdWString();
}

// The executable the file type's default app runs, or empty.
QString
defaultApp(const std::wstring& extension)
{
  wchar_t path[MAX_PATH * 2];
  DWORD length = DWORD(std::size(path));
  if (FAILED(AssocQueryStringW(ASSOCF_NOTRUNCATE, ASSOCSTR_EXECUTABLE, extension.c_str(), L"open", path, &length)))
    return {};
  return QString::fromWCharArray(path);
}

// The shell's picture of `file` (a path with `\`) that fits in `size`, or
// null if it has none of what `which` asks for. Needs COM.
QImage
shellImage(const std::wstring& file, SIZE size, SIIGBF which)
{
  ComPtr<IShellItemImageFactory> factory;
  HBITMAP bitmap = nullptr;
  if (FAILED(SHCreateItemFromParsingName(file.c_str(), nullptr, IID_PPV_ARGS(&factory)))
      || FAILED(factory->GetImage(size, which, &bitmap)) || !bitmap)
    return {};
  const QImage image = imageOf(bitmap);
  DeleteObject(bitmap);
  return image;
}

// The threads the shell is asked for pictures on. It makes them in a
// process of its own, one for all programs, and once that hangs, no answer
// comes for any file, for good. So nothing waits for these threads: not
// Qt's pool, whose threads Qt waits for as Koil quits (its process then
// stayed), and never deleted, which waits for them too. Once all of them
// hang, no more are started.
QThreadPool&
shellThreads()
{
  static QThreadPool* const threads = [] {
    auto* pool = new QThreadPool;
    pool->setMaxThreadCount(4);
    return pool;
  }();
  return *threads;
}

// How many of hasCover's answers are late: while there are any, the shell
// hangs, or is too busy to wait for.
std::atomic_int lateCovers = 0;

// Whether the sound `file` has a thumbnail, which is its cover. Not if it
// takes the shell longer than a moment (most take some 50 ms): the preview's
// threads, which wait here, are few, and four sounds took them all when it
// hung, so nothing was previewed any more.
bool
hasCover(const std::wstring& file)
{
  constexpr int moment = 2000;
  if (lateCovers > 0)
    return false;
  struct Asked
  {
    QMutex mutex;
    QWaitCondition answered;
    bool done = false;
    bool late = false;
    bool cover = false;
  };
  const auto asked = std::make_shared<Asked>();
  shellThreads().start([=] {
    ComScope com;
    // About as big as the pane shows it, as the shell keeps it, so it's
    // soon made again for that.
    const bool cover = !shellImage(file, SIZE{ 256, 256 }, SIIGBF_THUMBNAILONLY).isNull();
    QMutexLocker lock(&asked->mutex);
    asked->done = true;
    asked->cover = cover;
    if (asked->late)
      --lateCovers;
    asked->answered.wakeAll();
  });
  QMutexLocker lock(&asked->mutex);
  const QDeadlineTimer deadline(moment);
  while (!asked->done && asked->answered.wait(&asked->mutex, deadline)) {
  }
  if (!asked->done) {
    asked->late = true;
    ++lateCovers;
  }
  return asked->cover;
}

} // namespace

QString
appsToOpen(const QString& path)
{
  QJsonArray apps;
  // Explorer has no Open With for a folder.
  if (!QFileInfo(path).isDir()) {
    ComScope com;
    const std::wstring extension = extensionOf(path);
    const QString standard = defaultApp(extension);
    const ComPtr<IEnumAssocHandlers> handlers = handlersOf(extension);
    ComPtr<IAssocHandler> handler;
    while (handlers && handlers->Next(1, &handler, nullptr) == S_OK) {
      LPWSTR name = nullptr;
      LPWSTR shown = nullptr;
      const QString app = SUCCEEDED(handler->GetName(&name)) ? taken(name) : QString();
      const QString title = SUCCEEDED(handler->GetUIName(&shown)) ? taken(shown) : QString();
      if (app.isEmpty())
        continue;
      apps.append(QJsonObject{
        { QStringLiteral("name"), title.isEmpty() ? QFileInfo(app).completeBaseName() : title },
        { QStringLiteral("path"), app },
        { QStringLiteral("default"), app.compare(standard, Qt::CaseInsensitive) == 0 },
      });
    }
  }
  return QString::fromUtf8(QJsonDocument(apps).toJson(QJsonDocument::Compact));
}

QString
openWithApp(const QString& path, const QString& app)
{
  ComScope com;
  const ComPtr<IEnumAssocHandlers> handlers = handlersOf(extensionOf(path));
  ComPtr<IAssocHandler> handler;
  bool found = false;
  while (!found && handlers && handlers->Next(1, &handler, nullptr) == S_OK) {
    LPWSTR name = nullptr;
    found = SUCCEEDED(handler->GetName(&name)) && taken(name).compare(app, Qt::CaseInsensitive) == 0;
  }
  const std::wstring file = QString(path).replace(u'/', u'\\').toStdWString();
  SHELLEXECUTEINFOW info = {};
  info.cbSize = sizeof(info);
  // No dialog if it fails.
  info.fMask = SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI;
  info.nShow = SW_SHOWNORMAL;
  // One it isn't listed for (or no longer is), with the path as its
  // argument, quoted (a path can't have a `"`).
  if (!found) {
    const std::wstring program = app.toStdWString();
    const std::wstring argument = L"\"" + file + L"\"";
    info.lpVerb = L"open";
    info.lpFile = program.c_str();
    info.lpParameters = argument.c_str();
    if (ShellExecuteExW(&info))
      return {};
    const DWORD error = GetLastError();
    return error == ERROR_FILE_NOT_FOUND || error == ERROR_PATH_NOT_FOUND
             ? QStringLiteral("there's no app of that name")
             : qt_error_string(int(error)).trimmed();
  }
  // A listed one runs its own command for the file, the default verb of
  // its entry: by its ProgID, or else by its `Applications\<exe>` key. Not
  // through the handler's Invoke, which on Windows 11 opens Windows' "Pick
  // an app" dialog (OpenWith.exe) instead, unless the app is the type's
  // default.
  const std::wstring progId = progIdOf(handler.Get());
  const QString exe = QFileInfo(app).fileName();
  const std::wstring applications = L"Applications\\" + exe.toStdWString();
  HKEY key = nullptr;
  if (!progId.empty()) {
    info.fMask |= SEE_MASK_CLASSNAME;
    info.lpClass = progId.c_str();
  } else if (!exe.isEmpty()
             && RegOpenKeyExW(HKEY_CLASSES_ROOT, applications.c_str(), 0, KEY_READ, &key) == ERROR_SUCCESS) {
    info.fMask |= SEE_MASK_CLASSKEY;
    info.hkeyClass = key;
  }
  if (progId.empty() && !key) {
    // Neither: the handler's own way, as Explorer's menu would.
    ComPtr<IShellItem> item;
    ComPtr<IDataObject> data;
    HRESULT result = SHCreateItemFromParsingName(file.c_str(), nullptr, IID_PPV_ARGS(&item));
    if (SUCCEEDED(result))
      result = item->BindToHandler(nullptr, BHID_DataObject, IID_PPV_ARGS(&data));
    if (SUCCEEDED(result))
      result = handler->Invoke(data.Get());
    return SUCCEEDED(result) ? QString() : qt_error_string(int(result)).trimmed();
  }
  info.lpFile = file.c_str();
  const bool opened = ShellExecuteExW(&info);
  const DWORD error = GetLastError();
  if (key)
    RegCloseKey(key);
  return opened ? QString() : qt_error_string(int(error)).trimmed();
}

std::function<void()>
makeThumbnail(const QString& path, const QSize& size, bool icon, std::function<void(const QImage&)> done)
{
  auto canceled = std::make_shared<std::atomic_bool>(false);
  // On threads, as the shell can take a while (a video's frame, a share),
  // each in COM's apartment for the shell's objects.
  shellThreads().start([=] {
    // Explorer has a thumbnail of a folder (its files, peeking out), which
    // the pane leaves out, as on macOS.
    if (*canceled || QFileInfo(path).isDir()) {
      done({});
      return;
    }
    ComScope com;
    const std::wstring file = QString(path).replace(u'/', u'\\').toStdWString();
    // A thumbnail alone, not the file's icon, which the shell gives a file
    // it has none for (a text): the pane asks for that apart (`icon`), to
    // show it with what's known of the file.
    // As big as `size` at most, in its proportions, and no bigger than the
    // picture is (no SIIGBF_SCALEUP), as Explorer has them (a photo
    // upright), and kept, so going back to a file shows it at once. A
    // provider runs in a process of its own by default (dllhost), so a
    // file that breaks one doesn't break Koil.
    const SIIGBF which = icon ? SIIGBF_ICONONLY : SIIGBF_THUMBNAILONLY;
    done(shellImage(file, SIZE{ size.width(), size.height() }, which));
  });
  return [canceled] { *canceled = true; };
}

QString
fileProperties(const QString& path)
{
  ComScope com;
  const std::wstring file = QString(path).replace(u'/', u'\\').toStdWString();
  QJsonObject found;
  // By its extension alone, as Explorer's Type column.
  SHFILEINFOW info = {};
  if (SHGetFileInfoW(
        file.c_str(), FILE_ATTRIBUTE_NORMAL, &info, sizeof(info), SHGFI_TYPENAME | SHGFI_USEFILEATTRIBUTES))
    found[QStringLiteral("kind")] = QString::fromWCharArray(info.szTypeName);
  // Not what a photo or a video has, which are shown by their thumbnails:
  // reading it would only make them wait.
  PERCEIVED perceived = PERCEIVED_TYPE_UNSPECIFIED;
  PERCEIVEDFLAG flag = PERCEIVEDFLAG_UNDEFINED;
  const std::wstring extension = extensionOf(path);
  const bool known = SUCCEEDED(AssocGetPerceivedType(extension.c_str(), &perceived, &flag, nullptr));
  const bool pictured = known && (perceived == PERCEIVED_TYPE_IMAGE || perceived == PERCEIVED_TYPE_VIDEO);
  // A sound has a thumbnail only if it has a cover.
  if (known && perceived == PERCEIVED_TYPE_AUDIO) {
    found[QStringLiteral("sound")] = true;
    found[QStringLiteral("cover")] = hasCover(file);
  }
  ComPtr<IPropertyStore> store;
  if (!pictured && SUCCEEDED(SHGetPropertyStoreFromParsingName(file.c_str(), nullptr, GPS_DEFAULT, IID_PPV_ARGS(&store)))) {
    const auto text = [&](const PROPERTYKEY& key) {
      PROPVARIANT value;
      PropVariantInit(&value);
      LPWSTR string = nullptr;
      // Several artists come as one string, with `; ` between them.
      const bool has = SUCCEEDED(store->GetValue(key, &value)) && value.vt != VT_EMPTY
                       && SUCCEEDED(PropVariantToStringAlloc(value, &string));
      PropVariantClear(&value);
      return has ? taken(string) : QString();
    };
    const auto number = [&](const PROPERTYKEY& key) {
      PROPVARIANT value;
      PropVariantInit(&value);
      ULONGLONG n = 0;
      if (FAILED(store->GetValue(key, &value)) || FAILED(PropVariantToUInt64(value, &n)))
        n = 0;
      PropVariantClear(&value);
      return double(n);
    };
    // An installer's title is always "Installation Database", and its
    // subject and author are the product's and who made it.
    const bool installer = QStringView(extension).compare(u".msi", Qt::CaseInsensitive) == 0;
    found[QStringLiteral("description")] = text(installer ? PKEY_Subject : PKEY_FileDescription);
    found[QStringLiteral("company")] = text(installer ? PKEY_Author : PKEY_Company);
    found[QStringLiteral("version")] = text(PKEY_FileVersion);
    if (!installer)
      found[QStringLiteral("title")] = text(PKEY_Title);
    found[QStringLiteral("artist")] = text(PKEY_Music_Artist);
    found[QStringLiteral("album")] = text(PKEY_Music_AlbumTitle);
    // In 100 ns.
    found[QStringLiteral("duration")] = number(PKEY_Media_Duration) / 10000;
    found[QStringLiteral("bitrate")] = number(PKEY_Audio_EncodingBitrate);
  }
  return QString::fromUtf8(QJsonDocument(found).toJson(QJsonDocument::Compact));
}

void
askBeforeSessionEnds()
{
  // Directly, as Windows waits for the answer.
  QObject::connect(
    qApp,
    &QGuiApplication::commitDataRequest,
    qApp,
    [](QSessionManager& session) {
      QWindow* asks = nullptr;
      const auto windows = QGuiApplication::topLevelWindows();
      for (QWindow* window : windows) {
        // Koil's main windows, not Settings and the like.
        if (window->metaObject()->indexOfMethod("keepsSession()") < 0)
          continue;
        QVariant why;
        QMetaObject::invokeMethod(window, "keepsSession", Q_RETURN_ARG(QVariant, why));
        const std::wstring reason = why.toString().toStdWString();
        const auto handle = reinterpret_cast<HWND>(window->winId());
        // What it said the last time.
        ShutdownBlockReasonDestroy(handle);
        if (reason.empty())
          continue;
        // Which Windows shows next to Koil's name, as what it waits for.
        ShutdownBlockReasonCreate(handle, reason.c_str());
        if (!asks || window->isActive())
          asks = window;
      }
      if (!asks)
        return;
      session.cancel();
      // After the answer, or Windows would wait for the question's too.
      QMetaObject::invokeMethod(asks, "quitKoil", Qt::QueuedConnection);
    },
    Qt::DirectConnection);
}
