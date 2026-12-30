#include "native.h"
#include "koil/src/ffi.cxx.h"

#include <algorithm>
#include <array>
#include <atomic>
#include <cmath>
#include <memory>
#include <optional>

#include <QtCore/QCoreApplication>
#include <QtCore/QElapsedTimer>
#include <QtCore/QEventLoop>
#include <QtCore/QJsonArray>
#include <QtCore/QJsonDocument>
#include <QtCore/QJsonObject>
#include <QtCore/QMimeData>
#include <QtCore/QMimeDatabase>
#include <QtCore/QMutex>
#include <QtCore/QCache>
#include <QtCore/QPointer>
#include <QtCore/QRegularExpression>
#include <QtCore/QSet>
#include <QtCore/QThread>
#ifndef Q_OS_WASM
#include <QtCore/QThreadPool>
#endif
#include <QtCore/QTimer>
#include <QtCore/QTranslator>
#include <QtCore/QUrl>
#include <QtGui/QAbstractTextDocumentLayout>
#include <QtGui/QClipboard>
#include <QtGui/QFileOpenEvent>
#include <QtGui/QFontDatabase>
#include <QtGui/QFontMetricsF>
#include <QtGui/QGlyphRun>
#include <QtGui/QGuiApplication>
#include <QtGui/QIcon>
#include <QtGui/QImage>
#include <QtGui/QImageReader>
#include <QtGui/QKeyEvent>
#include <QtGui/QMouseEvent>
#include <QtGui/QPainter>
#include <QtGui/QPixmap>
#include <QtGui/QRawFont>
#include <QtGui/QScreen>
#include <QtGui/QSyntaxHighlighter>
#include <QtGui/QTextBlockFormat>
#include <QtGui/QTextBlockUserData>
#include <QtGui/QTextCursor>
#include <QtGui/QTextDocument>
#include <QtGui/QTextFrame>
#include <QtGui/QTextLayout>
#include <QtGui/QWindow>
#ifndef Q_OS_WASM
#include <QtNetwork/QLocalServer>
#include <QtNetwork/QLocalSocket>
#endif
#include <QtQml/QQmlApplicationEngine>
#include <QtQuick/QQuickImageProvider>
#include <QtQuick/QQuickItem>
#include <QtQuick/QQuickTextDocument>
#include <QtQuick/QQuickWindow>
#include <QtQuickControls2/QQuickStyle>

namespace {

const QString dataFormat = QStringLiteral("application/x-koil-data");

// The font useNerdFont added (-1: none).
int nerdFontId = -1;

class MacMenuTranslator : public QTranslator
{
public:
  using QTranslator::QTranslator;

  QString translate(const char* context,
                    const char* sourceText,
                    const char* disambiguation,
                    int n) const override
  {
    Q_UNUSED(disambiguation);
    Q_UNUSED(n);
    if (qstrcmp(context, "MAC_APPLICATION_MENU") == 0 &&
        qstrcmp(sourceText, "Preferences...") == 0) {
      return QStringLiteral("Settings…");
    }
    return {};
  }

  bool isEmpty() const override { return false; }
};

// Drops the user's input while waitForWork waits, but Esc, which `work` is
// told, and says whether to stop waiting.
class WaitFilter : public QObject
{
public:
  WaitFilter(QEventLoop* loop, const Work& work)
    : QObject(loop)
    , loop(loop)
    , work(work)
  {
  }

  bool eventFilter(QObject*, QEvent* event) override
  {
    switch (event->type()) {
      case QEvent::KeyPress:
        if (static_cast<QKeyEvent*>(event)->key() == Qt::Key_Escape && work.stop()) {
          stopped = true;
          loop->quit();
        }
        // Taken, so nothing else has it (macOS's menus would).
        event->accept();
        return true;
      // Refused: the window stays, and so does the app, as it quits only
      // once each window closes.
      case QEvent::Close:
        event->ignore();
        return true;
      case QEvent::KeyRelease:
      case QEvent::ShortcutOverride:
      case QEvent::Shortcut:
      case QEvent::InputMethod:
      case QEvent::MouseButtonPress:
      case QEvent::MouseButtonRelease:
      case QEvent::MouseButtonDblClick:
      case QEvent::Wheel:
      case QEvent::NativeGesture:
      case QEvent::TouchBegin:
      case QEvent::TouchUpdate:
      case QEvent::TouchEnd:
      case QEvent::TouchCancel:
      case QEvent::TabletPress:
      case QEvent::TabletRelease:
      case QEvent::ContextMenu:
      case QEvent::DragEnter:
      case QEvent::DragMove:
      case QEvent::Drop:
      case QEvent::FileOpen:
        event->accept();
        return true;
      case QEvent::MouseMove:
        // A move without buttons is a hover, which changes nothing.
        return static_cast<QMouseEvent*>(event)->buttons() != Qt::NoButton;
      default:
        return false;
    }
  }

  QEventLoop* loop;
  const Work& work;
  bool stopped = false;
};

// Hands the files the system asks the app to open (macOS's Open With) to
// `document`'s fileOpened signal: the Document of the window the user was
// in last (see watchFileOpens), none while it's gone.
class FileOpenFilter : public QObject
{
public:
  using QObject::QObject;

  QPointer<QObject> document;

  bool eventFilter(QObject* watched, QEvent* event) override
  {
    if (event->type() != QEvent::FileOpen)
      return QObject::eventFilter(watched, event);
    const auto* open = static_cast<QFileOpenEvent*>(event);
    const QString path = open->file().isEmpty() ? open->url().toLocalFile() : open->file();
    if (document && !path.isEmpty())
      fileOpened(document, path);
    return true;
  }
};

// Keeps the mouse presses a window gets where a popup window of its own is
// (a Popup.Window) from its items, with the moves and release that follow
// (see keepPopupClicks). An application's filter, as Qt hands such a press
// to the popup first, then to the window: this sees it reach the window.
class PopupClickFilter : public QObject
{
public:
  using QObject::QObject;

  bool eventFilter(QObject* watched, QEvent* event) override
  {
    const QEvent::Type type = event->type();
    if (type != QEvent::MouseButtonPress && type != QEvent::MouseButtonDblClick &&
        type != QEvent::MouseMove && type != QEvent::MouseButtonRelease)
      return false;
    const auto* window = qobject_cast<QWindow*>(watched);
    if (!window || window->type() == Qt::Popup)
      return false;
    const auto* mouse = static_cast<QMouseEvent*>(event);
    // A press decides for what follows it, till its release: a drag from
    // a popup's row goes on to the window without its press.
    if (type == QEvent::MouseButtonPress || type == QEvent::MouseButtonDblClick)
      dropping = overPopup(window, mouse->globalPosition().toPoint());
    // A move without buttons is a hover, which the window may have.
    return dropping && (type != QEvent::MouseMove || mouse->buttons() != Qt::NoButton);
  }

private:
  // Whether `global` (on the screen) is on a popup window `window` shows.
  static bool overPopup(const QWindow* window, const QPoint& global)
  {
    const QWindowList windows = QGuiApplication::topLevelWindows();
    return std::any_of(windows.cbegin(), windows.cend(), [&](const QWindow* popup) {
      return popup->type() == Qt::Popup && popup->isVisible() &&
             popup->transientParent() == window && popup->geometry().contains(global);
    });
  }

  // Whether the window's last press was dropped.
  bool dropping = false;
};

// Has an item get a character of two UTF-16 units as a key press and its
// release, rather than as an input method's text (see typePairsAsKeys).
class PairFilter : public QObject
{
public:
  using QObject::QObject;

  bool eventFilter(QObject* watched, QEvent* event) override
  {
    if (event->type() != QEvent::InputMethod)
      return false;
    const auto* input = static_cast<QInputMethodEvent*>(event);
    const QString text = input->commitString();
    if (text.size() != 2 || !text.at(0).isHighSurrogate() || !text.at(1).isLowSurrogate() ||
        !input->preeditString().isEmpty() || input->replacementLength() != 0 ||
        watched->property("inputMethodComposing").toBool())
      return false;
    for (const auto type : { QEvent::KeyPress, QEvent::KeyRelease }) {
      QKeyEvent key(type, 0, Qt::NoModifier, text);
      QCoreApplication::sendEvent(watched, &key);
    }
    return true;
  }
};

#ifdef Q_OS_MACOS
// Has Cmd+Backspace in a TextInput delete back to its start (see
// useLineDeleteKey). An application's filter, as the key goes to the item
// through it, before its Keys handlers and its own keyPressEvent.
class LineDeleteFilter : public QObject
{
public:
  using QObject::QObject;

  bool eventFilter(QObject* watched, QEvent* event) override
  {
    if (event->type() != QEvent::KeyPress || !watched->inherits("QQuickTextInput") ||
        watched->property("readOnly").toBool())
      return false;
    const auto* key = static_cast<QKeyEvent*>(event);
    // Qt's ControlModifier is Cmd on macOS.
    if (key->key() != Qt::Key_Backspace || key->modifiers() != Qt::ControlModifier)
      return false;
    int start = watched->property("selectionStart").toInt();
    int end = watched->property("selectionEnd").toInt();
    if (start == end) {
      start = 0;
      end = watched->property("cursorPosition").toInt();
    }
    // Nothing to delete: its Keys handlers have it (the help's search
    // closes on a Backspace in an empty field).
    if (start == end)
      return false;
    // TextInput's own, so Cmd+Z undoes it.
    QMetaObject::invokeMethod(watched, "remove", Q_ARG(int, start), Q_ARG(int, end));
    return true;
  }
};
#endif

#ifdef Q_OS_WIN
// Keeps Ctrl+Alt and a letter or digit from a TextInput (see
// dropCtrlAltLetters). An application's filter, as LineDeleteFilter.
class CtrlAltFilter : public QObject
{
public:
  using QObject::QObject;

  bool eventFilter(QObject* watched, QEvent* event) override
  {
    if (event->type() != QEvent::KeyPress || !watched->inherits("QQuickTextInput"))
      return false;
    const auto* key = static_cast<QKeyEvent*>(event);
    constexpr auto both = Qt::ControlModifier | Qt::AltModifier;
    const QString text = key->text();
    if ((key->modifiers() & both) != both || text.size() != 1)
      return false;
    const char16_t typed = text[0].toUpper().unicode();
    return typed == key->key() && ((typed >= u'A' && typed <= u'Z') || (typed >= u'0' && typed <= u'9'));
  }
};
#endif

// Whether a family has Latin letters, digits and punctuation, all the same
// width. Not QFontDatabase::isFixedPitch: a font says it's monospaced only
// if every glyph is, so Nerd Fonts with wide icons (all but the "Mono"
// ones) don't, though their text is. It's also slower, since it (like
// writingSystems) loads every style of the family.
bool
hasFixedWidthText(const QString& family)
{
  QFont font(family);
  font.setPixelSize(40);
  font.setStyleStrategy(QFont::NoFontMerging); // no widths from other fonts
  const QFontMetricsF metrics(font);
  const qreal width = metrics.horizontalAdvance(QLatin1Char('M'));
  for (const QChar ch : QStringLiteral("iMW0.,_|"))
    if (!metrics.inFont(ch) || !qFuzzyCompare(metrics.horizontalAdvance(ch), width))
      return false;
  return width > 0;
}

// Whether a line was last colored as pending and as a file that can be
// run (see setEntryLines), or as an entry (see setTextEntryLines), as its
// block's user data. None is as none of them.
struct ColoredAs : QTextBlockUserData
{
  bool pending = false;
  bool executable = false;
  bool entry = false;
};

// See setListingColors and setPathColors.
class ListingHighlighter : public QSyntaxHighlighter
{
public:
  using QSyntaxHighlighter::QSyntaxHighlighter;

  static inline const QString name = QStringLiteral("koilListingHighlighter");

  // Whether it colors the path field (setPathColors) rather than the
  // listing.
  bool isPath = false;
  QHash<QString, QTextCharFormat> icons;
  // The icon of a pending entry: one on a line in `pending`, and the name
  // of a file that can be run, on a line in `executable` (see
  // setEntryLines).
  QTextCharFormat pendingIcon;
  QSet<int> pending;
  QTextCharFormat executableName;
  QSet<int> executable;
  QTextCharFormat directory;
  struct Span
  {
    int start;
    int length;
    QTextCharFormat format;
  };
  QList<Span> spans;

protected:
  void highlightBlock(const QString& text) override
  {
    if (isPath) {
      setFormat(0, text.size(), directory);
      if (currentBlock().blockNumber() == 0)
        for (const auto& span : std::as_const(spans))
          setFormat(span.start, span.length, span.format);
      return;
    }
    const int line = currentBlock().blockNumber();
    const bool isPending = pending.contains(line), isExecutable = executable.contains(line);
    auto* colored = dynamic_cast<ColoredAs*>(currentBlockUserData());
    if (!colored && (isPending || isExecutable)) {
      colored = new ColoredAs;
      setCurrentBlockUserData(colored);
    }
    if (colored) {
      colored->pending = isPending;
      colored->executable = isExecutable;
    }
    const QStringView trimmed = QStringView(text).trimmed();
    if (trimmed.isEmpty())
      return;
    qsizetype start = text.indexOf(trimmed.front());
    const qsizetype length =
      text.at(start).isHighSurrogate() && start + 1 < text.size() ? 2 : 1;
    const auto icon = icons.constFind(text.mid(start, length));
    if (icon != icons.cend()) {
      setFormat(start, length, isPending ? pendingIcon : *icon);
      start += length;
    }
    // A dir's name ends with a `/`, and so do the dirs in a pattern's
    // path (`src/main.rs`): all of it up to the last one is dirs.
    const qsizetype slash = text.lastIndexOf(u'/');
    if (slash >= start)
      setFormat(start, slash + 1 - start, directory);
    // A file's name, after the dirs it's in.
    const qsizetype name = std::max(start, slash + 1);
    if (isExecutable)
      setFormat(name, text.size() - name, executableName);
  }
};

// The document of a TextEdit's `textDocument` (a QQuickTextDocument), if
// it's one.
QTextDocument*
documentOf(QObject* textDocument)
{
  auto* quickDocument = qobject_cast<QQuickTextDocument*>(textDocument);
  return quickDocument ? quickDocument->textDocument() : nullptr;
}

// Koil's T of a TextEdit's document (a QQuickTextDocument), if it has one.
// Koil's classes have no Q_OBJECT (so no moc), so it's found by its name
// (T::name) rather than by type.
template<class T>
T*
childOf(QObject* textDocument)
{
  auto* document = documentOf(textDocument);
  if (!document)
    return nullptr;
  return static_cast<T*>(document->findChild<QObject*>(T::name, Qt::FindDirectChildrenOnly));
}

// The highlighter T of a TextEdit's document, if it has one, or else a new
// one if `create` is set.
template<class T>
T*
highlighterOf(QObject* textDocument, bool create)
{
  auto* highlighter = childOf<T>(textDocument);
  auto* document = documentOf(textDocument);
  if (!highlighter && create && document) {
    highlighter = new T(document);
    highlighter->setObjectName(T::name);
  }
  return highlighter;
}

QTextCharFormat
colored(const QString& color)
{
  QTextCharFormat format;
  format.setForeground(QColor(color));
  return format;
}

// The colors in `keysAndColors`, which alternates keys and their colors, by
// key.
QHash<QString, QTextCharFormat>
colorsByKey(const QStringList& keysAndColors)
{
  QHash<QString, QTextCharFormat> colors;
  for (qsizetype i = 0; i + 1 < keysAndColors.size(); i += 2)
    colors.insert(keysAndColors.at(i), colored(keysAndColors.at(i + 1)));
  return colors;
}

// See setSpanColors.
class SpanHighlighter : public QSyntaxHighlighter
{
public:
  using QSyntaxHighlighter::QSyntaxHighlighter;

  static inline const QString name = QStringLiteral("koilSpanHighlighter");

  struct Span
  {
    int start;
    int length;
    QTextCharFormat format;
  };
  // By line.
  QHash<int, QList<Span>> spans;

protected:
  void highlightBlock(const QString&) override
  {
    for (const auto& span : spans.value(currentBlock().blockNumber()))
      setFormat(span.start, span.length, span.format);
  }
};

// See setOutputColors.
class OutputHighlighter : public QSyntaxHighlighter
{
public:
  using QSyntaxHighlighter::QSyntaxHighlighter;

  static inline const QString name = QStringLiteral("koilOutputHighlighter");

  // The bits of a span's look (see shell::Style).
  enum Look
  {
    Bold = 1,
    Dim = 2,
    Italic = 4,
    Underline = 8,
    Struck = 16,
    Reversed = 32,
  };

  struct Span
  {
    int start;
    int length;
    QString color;
    QString background;
    int look;
  };
  QStringList palette;
  // By line.
  QList<QList<Span>> lines;

protected:
  void highlightBlock(const QString&) override
  {
    const int line = currentBlock().blockNumber();
    if (line < lines.size())
      for (const auto& span : lines.at(line))
        setFormat(span.start, span.length, format(span));
  }

private:
  // `name` (see setOutputColors), or else the palette's `fallback`.
  QColor color(const QString& name, qsizetype fallback) const
  {
    if (name.startsWith(u'#'))
      return QColor(name);
    bool number = false;
    const int i = name.toInt(&number);
    return palette.value(number && i >= 0 && i < 16 ? i : fallback);
  }

  QTextCharFormat format(const Span& span) const
  {
    QColor color = this->color(span.color, 16), background;
    if (!span.background.isEmpty() || span.look & Reversed)
      background = this->color(span.background, 17);
    if (span.look & Reversed)
      std::swap(color, background);
    // Halfway to the background.
    if (span.look & Dim) {
      const QColor behind = background.isValid() ? background : this->color({}, 17);
      color = QColor::fromRgbF((color.redF() + behind.redF()) / 2,
                               (color.greenF() + behind.greenF()) / 2,
                               (color.blueF() + behind.blueF()) / 2);
    }
    QTextCharFormat format;
    if (!span.color.isEmpty() || span.look & (Reversed | Dim))
      format.setForeground(color);
    if (background.isValid())
      format.setBackground(background);
    if (span.look & Bold)
      format.setFontWeight(QFont::Bold);
    if (span.look & Italic)
      format.setFontItalic(true);
    if (span.look & Underline)
      format.setFontUnderline(true);
    if (span.look & Struck)
      format.setFontStrikeOut(true);
    return format;
  }
};

// Whether a change to `document` is only to its format (see FormatOnly),
// which leaves its text as it was.
bool
formatOnly(const QTextDocument* document)
{
  return document->property("koilFormatOnly").toBool();
}

// While it lives, the changes to `document` are only to its format: its
// colors, or the layout it's laid out by (see setLineFormat). So the text
// isn't colored again (see TextColors), nor taken as changed (see
// TextChanges).
class FormatOnly
{
public:
  explicit FormatOnly(QTextDocument* document)
    : document(document)
    , was(formatOnly(document))
  {
    document->setProperty("koilFormatOnly", true);
  }
  ~FormatOnly() { document->setProperty("koilFormatOnly", was); }

private:
  QTextDocument* document;
  bool was;
};

// While it lives, `document` isn't laid out (unless not `paused`), and then
// it's laid out once: Qt lays it out after each change otherwise.
class LayoutPaused
{
public:
  explicit LayoutPaused(QTextDocument* document, bool paused = true)
    : document(paused ? document : nullptr)
  {
    if (this->document)
      this->document->setLayoutEnabled(false);
  }
  ~LayoutPaused()
  {
    if (document)
      document->setLayoutEnabled(true);
  }

private:
  QTextDocument* document;
};

// The characters of `document` from `from` to `to`, as it keeps them (a
// block's end as a paragraph separator). Not through a QTextCursor, which
// lays out the line it's put in to find its x, all of a long one.
QString
textBetween(const QTextDocument* document, int from, int to)
{
  QString text;
  if (to - from < 4096) {
    text.reserve(qMax(0, to - from));
    for (int i = from; i < to; ++i)
      text.append(document->characterAt(i));
    return text;
  }
  for (QTextBlock block = document->findBlock(from); block.isValid() && block.position() < to;
       block = block.next()) {
    const int start = qMax(from, block.position());
    const int end = block.position() + block.length() - 1; // its paragraph separator
    if (qMin(to, end) > start)
      text += block.text().mid(start - block.position(), qMin(to, end) - start);
    if (to > end)
      text += QChar::ParagraphSeparator;
  }
  return text;
}

// `text` of a document as toPlainText gives it, but with its no-break
// spaces, which that makes spaces: a file's are saved.
QString
plainText(QString text)
{
  for (QChar& c : text) {
    switch (c.unicode()) {
      case 0xfdd0: // QTextBeginningOfFrame
      case 0xfdd1: // QTextEndOfFrame
      case QChar::ParagraphSeparator:
      case QChar::LineSeparator:
        c = u'\n';
        break;
      default:
        break;
    }
  }
  return text;
}

// How much of a line syntax.rs colors (syntax::MAX_LENGTH).
constexpr int coloredLength = 3000;

// How many columns apart a line's tab stops are (see TextLayout's
// layoutBlock).
constexpr int tabColumns = 4;

// Colors a file's text (see setTextColors), following edits, as a
// QSyntaxHighlighter would, but a line's colors go to its layout as they
// are, where QSyntaxHighlighter goes through a format for each of its
// characters: 5 ms for a line of a megabyte, and every line again whenever
// the format of any changed, though only the first `coloredLength`
// characters of one get colors. Each line's state (in a /* */ comment, say)
// is its block's user state, as a QSyntaxHighlighter's.
class TextColors : public QObject
{
public:
  explicit TextColors(QTextDocument* document)
    : QObject(document)
  {
    setObjectName(name);
    connect(document, &QTextDocument::contentsChange, this, [this](int from, int, int added) {
      if (!formatOnly(this->document()))
        color(from, from + added);
    });
  }

  static inline const QString name = QStringLiteral("koilTextColors");

  QTextDocument* document() const { return static_cast<QTextDocument*>(parent()); }

  // A format for each SyntaxKind, in its order, or none, which colors no
  // syntax.
  QList<QTextCharFormat> formats;
  // The colors of the icons of entries, by icon, as the listing's (see
  // ListingHighlighter): in the scratchpad, where entries are pasted. A
  // line in `entries` (one that starts with an icon hiding an ID) is
  // colored as the listing's: its icon, its dirs, and its name if it's in
  // `executable` too (see setTextEntryLines).
  QHash<QString, QTextCharFormat> icons;
  QTextCharFormat directory;
  QTextCharFormat executableName;
  QSet<int> entries;
  QSet<int> executable;
  // What the first line starts in (syntax.rs's State::first).
  int first = -1;

  // Takes the lines of the entries and of the files that can be run, and
  // colors those that were colored otherwise, as setEntryLines does: by
  // what each was colored as (see ColoredAs), not by the lines before,
  // whose numbers an edit changes.
  void setEntries(const QSet<int>& entryLines, const QSet<int>& executableLines)
  {
    entries = entryLines;
    executable = executableLines;
    auto* doc = document();
    QList<QTextBlock> changed;
    for (QTextBlock block = doc->begin(); block.isValid(); block = block.next()) {
      const auto* colored = dynamic_cast<ColoredAs*>(block.userData());
      const int line = block.blockNumber();
      const bool entry = entries.contains(line), runs = entry && executable.contains(line);
      if ((colored && colored->entry) != entry || (colored && colored->executable) != runs)
        changed.append(block);
    }
    if (changed.isEmpty())
      return;
    const FormatOnly formatting(doc);
    const LayoutPaused paused(doc, changed.size() > 20);
    QTextCursor cursor(doc);
    cursor.beginEditBlock();
    for (const auto& block : std::as_const(changed))
      colorLine(block);
    cursor.endEditBlock();
  }
  // Whether the lines must be colored again (see setTextColors).
  bool stale = false;

  // Colors the lines from `from` to `to`, and those after them for as long
  // as the state a line ends in changes (a /* */ goes on).
  void color(int from, int to)
  {
    bool next = false;
    for (QTextBlock block = document()->findBlock(from);
         block.isValid() && (block.position() <= to || next);
         block = block.next()) {
      const int state = block.userState();
      colorLine(block);
      next = block.userState() != state;
    }
  }

  // Colors all the lines again, or takes the colors away (`clear`), as
  // one edit (see recolor), if any changed: an edit block, even with
  // nothing in it, has the TextEdit take all of its text as changed.
  void recolor(bool clear = false)
  {
    auto* doc = document();
    const FormatOnly formatting(doc);
    const LayoutPaused paused(doc);
    QTextCursor cursor(doc);
    bool editing = false;
    for (QTextBlock block = doc->begin(); block.isValid(); block = block.next()) {
      const auto colors = clear ? QList<QTextLayout::FormatRange>() : colorsOf(block);
      if (block.layout()->formats() == colors)
        continue;
      if (!editing)
        cursor.beginEditBlock();
      editing = true;
      setColors(block, colors);
    }
    if (editing)
      cursor.endEditBlock();
  }

private:
  void colorLine(const QTextBlock& block) { setColors(block, colorsOf(block)); }

  // A line's colors, and its state as its block's user state.
  QList<QTextLayout::FormatRange> colorsOf(QTextBlock block)
  {
    const QString text =
      block.length() - 1 > coloredLength
        ? textBetween(document(), block.position(), block.position() + coloredLength)
        : block.text();
    const rust::Slice<const uint16_t> line(reinterpret_cast<const uint16_t*>(text.constData()),
                                           static_cast<size_t>(text.size()));
    const QTextBlock before = block.previous();
    rust::Vec<SyntaxSpan> spans;
    QList<QTextLayout::FormatRange> colors;
    if (formats.isEmpty()) {
      block.setUserState(-1);
    } else {
      block.setUserState(
        syntaxSpans(line, before.isValid() ? before.userState() : first, spans));
      for (const auto& span : spans)
        colors.append({ span.start, span.length, formats.value(static_cast<int>(span.kind)) });
    }
    if (icons.isEmpty())
      return colors;
    // What it was colored as (see setEntries).
    const int number = block.blockNumber();
    const bool entry = entries.contains(number), runs = entry && executable.contains(number);
    auto* colored = dynamic_cast<ColoredAs*>(block.userData());
    if (!colored && entry) {
      colored = new ColoredAs;
      block.setUserData(colored);
    }
    if (colored) {
      colored->entry = entry;
      colored->executable = runs;
    }
    const auto listed = entry ? entryColors(text, runs) : QList<QTextLayout::FormatRange>();
    return listed.isEmpty() ? colors : listed;
  }

  // The colors of a line that starts with an entry's icon (after blanks),
  // as the listing colors it (see ListingHighlighter), in place of a
  // file's: its icon, the dirs up to its last `/`, and its name if it can
  // be run (`runs`). None if it starts with no icon of a listing's.
  QList<QTextLayout::FormatRange> entryColors(const QString& text, bool runs) const
  {
    qsizetype at = 0;
    while (at < text.size() && text.at(at).isSpace())
      at++;
    if (at == text.size())
      return {};
    const qsizetype length = text.at(at).isHighSurrogate() && at + 1 < text.size() ? 2 : 1;
    const auto icon = icons.constFind(text.mid(at, length));
    if (icon == icons.cend())
      return {};
    const int start = static_cast<int>(at + length), size = static_cast<int>(text.size());
    QList<QTextLayout::FormatRange> colors{ { static_cast<int>(at), static_cast<int>(length), *icon } };
    const int slash = static_cast<int>(text.lastIndexOf(u'/'));
    if (slash >= start)
      colors.append({ start, slash + 1 - start, directory });
    const int name = std::max(start, slash + 1);
    if (runs && size > name)
      colors.append({ name, size - name, executableName });
    return colors;
  }

  // As QSyntaxHighlighter does: the layout has a line's formats, and the
  // line is laid out again (now, unless the change being made does it).
  void setColors(const QTextBlock& block, const QList<QTextLayout::FormatRange>& colors)
  {
    auto* layout = block.layout();
    if (layout->formats() == colors)
      return;
    layout->setFormats(colors);
    document()->markContentsDirty(block.position(), block.length());
  }
};

// Colors the document's lines again: the ones in `lines` (numbers, from
// 0), or all of them. It's one edit, so the text's change signals (and what
// QML does on them) come once, not once a line. QSyntaxHighlighter also
// lays the document out again after each line whose colors change, which
// took a second for all of a few thousand lines, so for more than a few the
// layout waits until the end, and is done once.
void
recolor(QSyntaxHighlighter* highlighter, const std::optional<QSet<int>>& lines = std::nullopt)
{
  auto* document = highlighter->document();
  const LayoutPaused paused(document, !lines || lines->size() > 20);
  if (lines) {
    QTextCursor cursor(document);
    cursor.beginEditBlock();
    for (const int line : *lines)
      highlighter->rehighlightBlock(document->findBlockByNumber(line));
    cursor.endEditBlock();
  } else {
    highlighter->rehighlight();
  }
}

// A TextEdit with more characters than this builds only the lines in view
// (QQuickTextEditPrivate::largeTextSizeThreshold).
constexpr qsizetype largeTextSize = 10000;

// The code point at `i` of `text`, and the one before it.
char32_t
codePointAt(QStringView text, qsizetype i)
{
  const QChar c = text.at(i);
  if (c.isHighSurrogate() && i + 1 < text.size() && text.at(i + 1).isLowSurrogate())
    return QChar::surrogateToUcs4(c, text.at(i + 1));
  return c.unicode();
}

char32_t
codePointBefore(QStringView text, qsizetype i)
{
  const QChar c = text.at(i - 1);
  if (c.isLowSurrogate() && i >= 2 && text.at(i - 2).isHighSurrogate())
    return QChar::surrogateToUcs4(text.at(i - 2), c);
  return c.unicode();
}

// A space a row can end after: not a no-break one.
bool
isBlank(char32_t c)
{
  return QChar::isSpace(c) && c != 0xa0 && c != 0x2007 && c != 0x202f;
}

// A character of a word: a letter or a digit (not `_`, as a regex's \w
// has it, so `snake_case` breaks after its `_`s).
bool
isWord(char32_t c)
{
  return QChar::isLetterOrNumber(c) || QChar::isMark(c);
}

// What ends something (a `,`, a `.`, a closing bracket or quote) or joins
// two words (a `-`, a `_`, a `/`), which stays with the word before it.
bool
staysBefore(char32_t c)
{
  switch (QChar::category(c)) {
    case QChar::Punctuation_Close:
    case QChar::Punctuation_FinalQuote:
      return true;
    default:
      return c < 0x80 && QStringView(u",.;:!?%'\"-_/").contains(QChar(c));
  }
}

// Whether a row may end before the character at `i` of `text`, so that it
// starts the next one: after a space, or where a word starts or ends, as a
// regex's \b does (but at a `_` too), not before a space (which ends the
// row it's on), nor before what stays with the word before it (see
// staysBefore).
bool
breaksBefore(QStringView text, qsizetype i)
{
  const char32_t c = codePointAt(text, i), before = codePointBefore(text, i);
  if (isBlank(c))
    return false;
  if (isBlank(before))
    return true;
  return isWord(before) != isWord(c) && !staysBefore(c);
}

// Where the name starts on a line of the listing, after its prefix: an
// icon (one character) and two spaces, or three spaces (see Prefixes in
// Vim.qml). 0 if it has none.
qsizetype
prefixEnd(QStringView text)
{
  if (text.isEmpty())
    return 0;
  const qsizetype icon = text.at(0).isHighSurrogate() && text.size() > 1 ? 2 : 1;
  return text.mid(icon).startsWith(u"  ") ? icon + 2 : 0;
}

// How many rows each line of a document takes, by line number, with how
// many come before a line, found in O(log n) (a Fenwick tree, `tree`): the
// layout gives a line's place each time Qt asks, many times a frame, and an
// edit changes the counts of its own lines only. A line has a row at least.
class RowCounts
{
public:
  int size() const { return int(counts.size()); }
  qint64 total() const { return sum; }
  int at(int line) const { return counts.at(line); }

  void reset(std::vector<int> all)
  {
    counts = std::move(all);
    rebuild();
  }

  // Replaces the counts of `removed` lines from `line` with `added`.
  void replace(int line, int removed, const std::vector<int>& added)
  {
    if (removed == int(added.size())) {
      for (int i = 0; i < removed; ++i)
        set(line + i, added.at(i));
      return;
    }
    counts.erase(counts.begin() + line, counts.begin() + line + removed);
    counts.insert(counts.begin() + line, added.begin(), added.end());
    rebuild();
  }

  // The rows of the lines before `line`.
  qint64 before(int line) const
  {
    qint64 rows = 0;
    for (int i = line; i > 0; i -= i & -i)
      rows += tree.at(i);
    return rows;
  }

  // The line row `row` is on (the last one, past the end).
  int lineAt(qint64 row) const
  {
    int line = 0;
    int step = 1;
    while (step * 2 <= size())
      step *= 2;
    for (; step; step /= 2) {
      if (line + step <= size() && tree.at(line + step) <= row) {
        line += step;
        row -= tree.at(line);
      }
    }
    return qBound(0, line, size() - 1);
  }

private:
  void set(int line, int rows)
  {
    const int change = rows - counts.at(line);
    if (!change)
      return;
    counts.at(line) = rows;
    sum += change;
    for (int i = line + 1; i <= size(); i += i & -i)
      tree.at(i) += change;
  }

  void rebuild()
  {
    tree.assign(counts.size() + 1, 0);
    sum = 0;
    for (int i = 1; i <= size(); ++i) {
      tree.at(i) += counts.at(i - 1);
      sum += counts.at(i - 1);
      if (const int up = i + (i & -i); up <= size())
        tree.at(up) += tree.at(i);
    }
  }

  std::vector<int> counts;
  std::vector<qint64> tree;
  qint64 sum = 0;
};

class TextLayout;

// A line too long for Qt (see TextLayout), as its block's user data, which
// Qt deletes with the block: its length, which the layout keeps the longest
// of.
struct LongLine : QTextBlockUserData
{
  explicit LongLine(TextLayout* layout);
  ~LongLine() override;

  TextLayout* layout;
  int length = 0;
};

// Koil's layout of a TextEdit's document, in place of Qt's (see
// setLineFormat). Every line's rows are on a grid of rows `lineHeight`
// tall, with the text's baseline `baseline` down each, however tall its
// characters are (an emoji's font is taller), or if `lineHeight` is 0, as
// tall as the font's lines, as Qt's are (see rowHeight). While lines wrap, a row ends
// where breaksBefore lets it, the last place that fits, or else where the
// next character doesn't fit; in the listing (`prefixed`), not in a line's
// prefix nor right after it, which would leave its icon alone, and the rows
// after a line's first start under its name (see indent). None reaches
// into the `rightMargin`. A line longer than `longLength` is hidden from Qt
// (QTextBlock::setVisible), which neither lays it out nor draws it (a
// megabyte took seconds, and as long for each edit): it's given its rows
// here, `rowLength` characters a row while lines wrap, and Koil draws what's
// in view of it (see longLineRuns). Qt's own layout can do none of this: its
// rows break where Unicode's line breaking says, it places a line by its
// characters' heights, and it gives a hidden line no room, so the lines
// after hidden ones had to be given margins as tall as their rows.
// In a long text (see startMeasuring), a plain line (see estimate) is only
// measured, which tells its rows and width without Qt, and is laid out once
// something reads its lines (see shape): the lines in view before each
// frame (shapeInView), as Qt Quick tells which lines it draws by their
// layouts, and any other once Qt asks where it is (blockBoundingRect, as
// Qt's own layout does, which lays out as it goes) or what's under a point
// (hitTest). Laying out all of a dir of 260,000 files took 6 s.
class TextLayout : public QAbstractTextDocumentLayout
{
public:
  TextLayout(QTextDocument* document, QQuickItem* textEdit)
    : QAbstractTextDocumentLayout(document)
    , textEdit(textEdit)
  {
    setObjectName(name);
    // Told before each change to the text, but not before one to what it's
    // laid out by (see documentChanged).
    connect(document, &QTextDocument::contentsChange, this, [this] { textChanged = true; });
    connect(textEdit, &QQuickItem::windowChanged, this, &TextLayout::watchWindow);
    watchWindow(textEdit->window());
  }

  ~TextLayout() override
  {
    for (auto* line : std::as_const(longLines))
      line->layout = nullptr;
  }

  static inline const QString name = QStringLiteral("koilTextLayout");

  double lineHeight = 1;
  double baseline = 0;
  double rightMargin = 0;
  bool prefixed = false;
  int longLength = largeTextSize;
  QSet<LongLine*> longLines;

  // Takes a new grid (see setLineFormat), and lays the text out again as
  // far as it changes it.
  void setFormat(double height, double base, double margin, bool listing, int longAt)
  {
    const bool rows = rightMargin != margin || prefixed != listing;
    const bool moved = lineHeight != height || baseline != base;
    const bool hiding = longLength != longAt;
    if (!rows && !moved && !hiding)
      return;
    lineHeight = height;
    baseline = base;
    rightMargin = margin;
    prefixed = listing;
    longLength = longAt;
    if (!canLayout()) {
      stale = true;
      return;
    }
    // A line's rows depend on these only while lines wrap.
    if (hiding || (rows && wrapping()))
      layoutAll();
    else
      placeAll();
    // The TextEdit hears of no change to the text, so its size, its lines
    // (drawn again where they are now) and its cursor's place are told
    // here, through slots of Qt's that aren't public.
    for (const char* slot : { "updateSize", "updateWholeDocument", "moveCursorDelegate" })
      QMetaObject::invokeMethod(textEdit, slot);
  }

  // How tall a row is, and how far down it its baseline is: as the grid
  // was given, else the font's line spacing and ascent, as Qt lays out a
  // line (not lineSpacing itself: Qt rounds a line's height up).
  qreal rowHeight() const
  {
    return lineHeight > 0 ? lineHeight
                          : std::ceil(QFontMetricsF(document()->defaultFont()).lineSpacing());
  }

  qreal rowBaseline() const
  {
    return lineHeight > 0 ? baseline : QFontMetricsF(document()->defaultFont()).ascent();
  }

  // How wide a column is: every character of the font advances one (see
  // Icon font in CLAUDE.md), as far as a hidden line goes.
  qreal charWidth() const
  {
    return qMax<qreal>(1, QFontMetricsF(document()->defaultFont()).horizontalAdvance(u' '));
  }

  // How much further right the rows a line wraps to start: in the listing,
  // under a name rather than its icon, past the prefix (three columns).
  qreal indent() const { return prefixed ? 3 * charWidth() : 0; }

  // Whether lines wrap: not without a width, which a TextEdit gives none
  // while it measures how wide its text is unwrapped.
  bool wrapping() const
  {
    const auto mode = document()->defaultTextOption().wrapMode();
    return mode != QTextOption::NoWrap && mode != QTextOption::ManualWrap &&
           document()->textWidth() >= 0;
  }

  // How many characters a row of a hidden line has while lines wrap (as
  // many as fit), else 0.
  int rowLength() const
  {
    if (!wrapping())
      return 0;
    return qMax(1, int(std::floor((textWidth() - rightMargin) / charWidth())));
  }

  int rowsOf(const QTextBlock& block) const { return rows.at(block.blockNumber()); }
  qint64 rowOf(const QTextBlock& block) const { return rows.before(block.blockNumber()); }

  // The block row `row` is in (the last one, past the end).
  QTextBlock blockAtRow(qint64 row) const
  {
    return rows.size() ? document()->findBlockByNumber(rows.lineAt(row)) : QTextBlock();
  }

  // How wide the widest line Qt lays out is, unwrapped, wrapped or not.
  qreal width() const { return widest; }

  int longest() const
  {
    int n = 0;
    for (const auto* line : std::as_const(longLines))
      n = qMax(n, line->length);
    return n;
  }

  // The position closest to `column` (a UTF-16 index) in row `row` of
  // `block`, a hidden line.
  int positionInRow(const QTextBlock& block, int row, double column) const
  {
    const int length = block.length() - 1, n = rowLength();
    const int rowCount = rowsOf(block);
    int from = 0, to = length;
    if (n) {
      row = qBound(0, row, rowCount - 1);
      from = row * n;
      // Not past a row's last character but in the last row: the position
      // after it is the next row's.
      to = row == rowCount - 1 ? length : from + n - 1;
    }
    int position = block.position() + from + qBound(0, qRound(column), to - from);
    if (position > block.position() && document()->characterAt(position).isLowSurrogate())
      --position;
    return position;
  }

  void draw(QPainter* painter, const PaintContext& context) override
  {
    Q_UNUSED(context);
    for (QTextBlock block = document()->begin(); block.isValid(); block = block.next()) {
      if (block.isVisible()) {
        const QPointF at = blockBoundingRect(block).topLeft(); // which lays it out
        block.layout()->draw(painter, at);
      }
    }
  }

  int hitTest(const QPointF& point, Qt::HitTestAccuracy accuracy) const override
  {
    Q_UNUSED(accuracy);
    if (!rows.size())
      return 0;
    const qreal margin = document()->documentMargin();
    const qint64 row =
      qBound<qint64>(0, qint64(std::floor((point.y() - margin) / rowHeight())), rows.total() - 1);
    const QTextBlock block = blockAtRow(row);
    const int r = int(row - rowOf(block));
    const qreal x = point.x() - margin;
    if (!block.isVisible())
      return positionInRow(block, r, x / charWidth());
    shapeAsked(block);
    const QTextLayout* layout = block.layout();
    if (!layout->lineCount())
      return block.position();
    return block.position() + layout->lineAt(qMin(r, layout->lineCount() - 1)).xToCursor(x);
  }

  int pageCount() const override { return 1; }

  QSizeF documentSize() const override
  {
    const qreal margin = document()->documentMargin();
    const qreal width = wrapping() ? qMax<qreal>(0, textWidth()) : widest;
    return { width + 2 * margin, qreal(rows.total()) * rowHeight() + 2 * margin };
  }

  QRectF frameBoundingRect(QTextFrame* frame) const override
  {
    return frame == document()->rootFrame() ? QRectF(QPointF(), documentSize()) : QRectF();
  }

  // Also a hidden line's, where it is: Qt's is empty, so a TextEdit put
  // the lines it draws after one in the wrong place as they moved (it moves
  // what it drew by how much the first line of it moved). A line only
  // measured is laid out first, as Qt asks for this before it reads a
  // line's layout (where the cursor is, a QTextCursor going up or down).
  QRectF blockBoundingRect(const QTextBlock& block) const override
  {
    const int line = block.blockNumber();
    if (!block.isValid() || line >= rows.size())
      return {};
    shapeAsked(block);
    const qreal margin = document()->documentMargin();
    return { margin,
             margin + qreal(rows.before(line)) * rowHeight(),
             documentSize().width() - 2 * margin,
             rows.at(line) * rowHeight() };
  }

  // Has the lines in view built from scratch in the next frame.
  void rebuildNext()
  {
    rebuilding = true;
    textEdit->update();
  }

  // Has the TextEdit build the lines in view from scratch (see redrawText),
  // as Qt does when fonts change (q_invalidate, a slot of Qt's, not
  // public), which tells the document all of its text changed, though it
  // didn't: so the lines only measured lose what shapeInView laid out of
  // them for this frame, which is laid out again. Before that, a long
  // listing shown again in place of a long one (the same dir read again
  // with `:set hidden`, a find that found as much) had only its first line
  // drawn, until an edit.
  void rebuild()
  {
    QMetaObject::invokeMethod(textEdit, "q_invalidate");
    shapeInView();
  }

protected:
  // Qt's QTextDocument calls this with the part of the text that changed
  // (an edit, or new colors: what a highlighter colors while an edit is
  // told is in the edit's part), after it tells the change (contentsChange),
  // and with (0, 0, its length) when what the text is laid out by changes
  // (its width, font or wrap mode, or the layout is enabled again), which it
  // doesn't tell: so a resize while lines don't wrap lays out nothing. Also
  // while the layout is disabled (setLayoutEnabled), when it waits.
  void documentChanged(int from, int removed, int added) override
  {
    const bool told = std::exchange(textChanged, false);
    auto* doc = document();
    // Qt would build none of the lines left (see drawnFrom).
    if (told && doc->lastBlock().position() < drawnFrom)
      rebuildNext();
    // Made now, in this thread, if clearing the text deleted it: Qt Quick
    // asks for it as it draws, in its render thread (where a QObject of the
    // document can't be made), and Qt's layout asked first.
    doc->rootFrame();
    if (!canLayout()) {
      stale = true;
      return;
    }
    const Settings now = settings();
    if (!told && from == 0 && removed == 0 && added == doc->characterCount()) {
      if (stale || !rows.size() || now.relayoutsAfter(laidOutBy))
        layoutAll();
      laidOutBy = now;
      return;
    }
    if (stale || now.relayoutsAfter(laidOutBy)) {
      layoutAll();
      laidOutBy = now;
      return;
    }
    const QTextBlock first = doc->findBlock(qMin(from, doc->characterCount() - 1));
    const QTextBlock last = doc->findBlock(qMin(from + added, doc->characterCount() - 1));
    if (!first.isValid() || !last.isValid()) {
      layoutAll();
      return;
    }
    const int line = first.blockNumber(), count = last.blockNumber() - line + 1;
    // The lines that were where these are.
    const int was = count - (doc->blockCount() - rows.size());
    if (was < 1 || line + was > rows.size()) {
      layoutAll();
      return;
    }
    std::vector<int> counts;
    std::vector<qreal> widths;
    counts.reserve(count);
    widths.reserve(count);
    const bool measuring = startMeasuring();
    for (QTextBlock block = first;; block = block.next()) {
      const auto [blockRows, blockWidth] = layoutBlock(block, measuring && block != doc->begin());
      counts.push_back(blockRows);
      widths.push_back(blockWidth);
      if (block == last)
        break;
    }
    rows.replace(line, was, counts);
    // The widest line again, from all of them only if it was one of these.
    bool wasWidest = false;
    for (int i = line; i < line + was; ++i)
      wasWidest = wasWidest || lineWidths.at(i) >= widest;
    lineWidths.erase(lineWidths.begin() + line, lineWidths.begin() + line + was);
    lineWidths.insert(lineWidths.begin() + line, widths.begin(), widths.end());
    const qreal widestHere = widths.empty() ? 0 : *std::max_element(widths.begin(), widths.end());
    if (wasWidest && widestHere < widest)
      widest = lineWidths.empty() ? 0 : *std::max_element(lineWidths.begin(), lineWidths.end());
    else
      widest = qMax(widest, widestHere);
  }

private:
  // What the text is laid out by, other than this layout's own grid.
  struct Settings
  {
    QFont font;
    bool wrap = false;
    qreal width = 0;
    qreal tabs = 0;
    bool designMetrics = false;

    // Whether text laid out by `was` must be laid out again: the width
    // matters only while lines wrap.
    bool relayoutsAfter(const Settings& was) const
    {
      return font != was.font || wrap != was.wrap || tabs != was.tabs ||
             designMetrics != was.designMetrics || (wrap && width != was.width);
    }
  };

  Settings settings() const
  {
    const auto option = document()->defaultTextOption();
    return { document()->defaultFont(),
             wrapping(),
             textWidth(),
             option.tabStopDistance(),
             option.useDesignMetrics() };
  }

  bool canLayout() const
  {
    return document()->isLayoutEnabled() && !document()->pageSize().isNull();
  }

  qreal textWidth() const { return document()->textWidth() - 2 * document()->documentMargin(); }

  void layoutAll()
  {
    std::vector<int> counts;
    lineWidths.clear();
    counts.reserve(document()->blockCount());
    lineWidths.reserve(document()->blockCount());
    widest = 0;
    measured = false;
    const bool measuring = startMeasuring();
    for (QTextBlock block = document()->begin(); block.isValid(); block = block.next()) {
      // The first line laid out, whose ascent is the TextEdit's baseline.
      const auto [blockRows, blockWidth] =
        layoutBlock(block, measuring && block != document()->begin());
      counts.push_back(blockRows);
      lineWidths.push_back(blockWidth);
      widest = qMax(widest, blockWidth);
    }
    rows.reset(std::move(counts));
    stale = false;
    laidOutBy = settings();
  }

  // Puts the rows of the lines Qt lays out on the grid as it is now.
  void placeAll()
  {
    const Grid grid = this->grid();
    for (QTextBlock block = document()->begin(); block.isValid(); block = block.next()) {
      auto* layout = block.layout();
      if (!block.isVisible())
        continue;
      for (int i = 0; i < layout->lineCount(); ++i)
        place(layout->lineAt(i), i, grid);
    }
  }

  // Where a row goes: its height, its baseline, and how far right the rows
  // after a line's first start.
  struct Grid
  {
    qreal height;
    qreal baseline;
    qreal indent;
  };

  Grid grid() const { return { rowHeight(), rowBaseline(), indent() }; }

  static void place(QTextLine line, int row, const Grid& grid)
  {
    line.setPosition(
      QPointF(row ? grid.indent : 0, row * grid.height + grid.baseline - line.ascent()));
  }

  // Lays out a line (a block), or hides it from Qt if it's too long, and
  // gives how many rows it takes and how wide it is. Only measured if it's
  // plain and `measure` (see estimate), and laid out once its lines are read
  // (see shape).
  std::pair<int, qreal> layoutBlock(QTextBlock block, bool measure)
  {
    const int length = block.length() - 1;
    const bool isLong = length > longLength;
    auto* line = dynamic_cast<LongLine*>(block.userData());
    if (isLong && !line && !block.userData()) {
      line = new LongLine(this);
      block.setUserData(line);
    } else if (!isLong && line) {
      block.setUserData(nullptr); // which deletes it
      line = nullptr;
    }
    if (line)
      line->length = length;
    if (block.isVisible() == isLong)
      block.setVisible(!isLong);
    auto* layout = block.layout();
    if (isLong) {
      layout->clearLayout();
      const int n = rowLength();
      return { n ? qMax(1, (length + n - 1) / n) : 1, 0 };
    }
    if (measure) {
      if (const auto measured = estimate(block, layout)) {
        layout->clearLayout(); // lines laid out before, as they were
        return *measured;
      }
    }
    return shapeBlock(block, layout);
  }

  // Lays out a line Qt lays out (a block that isn't hidden), and gives how
  // many rows it takes and how wide it is.
  std::pair<int, qreal> shapeBlock(const QTextBlock& block, QTextLayout* layout)
  {
    const bool wrap = wrapping();
    QTextOption option = document()->defaultTextOption();
    option.setWrapMode(wrap ? QTextOption::WrapAnywhere : QTextOption::NoWrap);
    // Every line from the left, as in other editors, whatever it starts
    // with: Hebrew and Arabic in it still go to the left. A TextEdit's own
    // option has the direction of the text's first letter, for all of it
    // (code after a comment in Hebrew read `;let x = 1`).
    option.setTextDirection(Qt::LeftToRight);
    // Aligned left, too: in a line without an alignment (a TextEdit's text
    // option has none, or with the Hebrew above, the right), a tab is as
    // wide as its glyph, not as far as its tab stop, where it's drawn. So
    // the line was narrower than drawn, the view didn't scroll as far as
    // its end, and xToCursor (a click) put the cursor at its end.
    option.setAlignment(Qt::AlignLeft);
    // Tab stops every tabColumns columns, so what's after a tab is on the
    // grid of columns (Qt's are every 80 pixels, whatever the font).
    option.setTabStopDistance(tabColumns * charWidth());
    layout->setTextOption(option);
    // As the layout has it: with what an input method is typing.
    QString text = block.text();
    if (layout->preeditAreaPosition() >= 0)
      text.insert(layout->preeditAreaPosition(), layout->preeditAreaText());
    const qsizetype after = prefixed ? prefixEnd(text) : 0;
    const qreal room = textWidth() - rightMargin, column = charWidth();
    const Grid grid = this->grid();
    int row = 0;
    // How wide the line is unwrapped: its rows' text side by side.
    qreal width = 0;
    layout->beginLayout();
    for (;; ++row) {
      QTextLine textLine = layout->createLine();
      if (!textLine.isValid())
        break;
      const qreal rowWidth = qMax(room - (row ? grid.indent : 0), column);
      textLine.setLineWidth(rowWidth);
      if (wrap)
        breakRow(layout, textLine, text, after, rowWidth);
      place(textLine, row, grid);
      width += textLine.horizontalAdvance();
      // Qt's advance leaves out the spaces a row ends with, which the line
      // unwrapped has between its words: a box sized to it wrapped there
      // again, a space too narrow.
      const int end = textLine.textStart() + textLine.textLength();
      int spaces = end;
      while (spaces > textLine.textStart() && text.at(spaces - 1).isSpace())
        --spaces;
      if (end < text.size() && spaces < end)
        width += QFontMetricsF(document()->defaultFont()).horizontalAdvance(text.mid(spaces, end - spaces));
    }
    layout->endLayout();
    return { qMax(1, row), width };
  }

  // Ends `line`, laid out to break anywhere, where breaksBefore lets it
  // (the last place in it), not before `after` (a listing line's prefix):
  // else it breaks where the next character doesn't fit. It's laid out
  // again as wide as up to that place, and halfway into the character
  // after it, which then doesn't fit.
  static void breakRow(QTextLayout* layout,
                       QTextLine& line,
                       QStringView text,
                       qsizetype after,
                       qreal rowWidth)
  {
    const int start = line.textStart(), end = start + line.textLength();
    if (end >= text.size())
      return; // the last row
    int at = end;
    while (at > start && at > after &&
           !(layout->isValidCursorPosition(at) && breaksBefore(text, at)))
      --at;
    if (at == end || at <= start || at <= after)
      return;
    const qreal x = line.cursorToX(at), next = line.cursorToX(layout->nextCursorPosition(at));
    line.setLineWidth((x + next) / 2);
    if (line.textStart() + line.textLength() != at)
      line.setLineWidth(rowWidth); // as it was, if that didn't end it there (right to left)
  }

  // Whether lines are only measured as they're laid out (see estimate): in
  // a long text, as a TextEdit then draws only the lines in view (see
  // largeTextSize). A short one is drawn whole, and laid out as quickly.
  // Also readies what measuring takes (the characters' advances).
  bool startMeasuring()
  {
    if (document()->characterCount() <= largeTextSize)
      return false;
    measured = true;
    const auto option = document()->defaultTextOption();
    const QFont font = document()->defaultFont();
    if (font != measuredFont || option.useDesignMetrics() != measuredDesign) {
      measuredFont = font;
      measuredDesign = option.useDesignMetrics();
      asciiAdvances.fill(-1);
      advances.clear();
    }
    // A line that ends closer than a column to a row's end is laid out, as
    // a glyph can reach past its advance (an icon over the next column).
    measuredRoom = wrapping() ? qMax(textWidth() - rightMargin, charWidth()) - charWidth() : -1;
    return true;
  }

  // How many rows `block` takes and how wide it is, told without laying it
  // out if that can be: a plain line, of printable ASCII and icons (the
  // Private Use Area's), whose characters each advance as far as alone, as
  // in Koil's fonts, which are monospaced, and which fits a row (as a big
  // listing's do). Its width as a line's: with the spaces it ends with, as
  // Qt's advance of a line's last row has them. Laid out after, each of
  // 260,000 listing lines and Vim.qml's took the rows and width measured,
  // wrapped or not; one that didn't would be taken as laid out (see shape).
  std::optional<std::pair<int, qreal>> estimate(const QTextBlock& block, const QTextLayout* layout)
  {
    if (layout->preeditAreaPosition() >= 0)
      return std::nullopt;
    const QString text = block.text();
    qreal width = 0;
    for (qsizetype i = 0; i < text.size(); ++i) {
      char32_t c = text.at(i).unicode();
      if (QChar::isHighSurrogate(c) && i + 1 < text.size() && text.at(i + 1).isLowSurrogate()) {
        c = QChar::surrogateToUcs4(text.at(i), text.at(i + 1));
        ++i;
      }
      const qreal advance = advanceOf(c);
      if (advance < 0)
        return std::nullopt;
      width += advance;
    }
    if (measuredRoom >= 0 && width > measuredRoom)
      return std::nullopt;
    return std::pair{ 1, width };
  }

  // How far `c` advances alone, as Qt lays it out with the document's font
  // (a fallback's, for an icon the font hasn't), or -1 if it isn't a plain
  // line's character (see estimate).
  qreal advanceOf(char32_t c)
  {
    if (c >= 0x20 && c < 0x7f) {
      qreal& advance = asciiAdvances[c];
      if (advance < 0)
        advance = measureAlone(c);
      return advance;
    }
    if (!((c >= 0xe000 && c <= 0xf8ff) || (c >= 0xf0000 && c <= 0x10fffd)))
      return -1;
    auto known = advances.constFind(c);
    if (known == advances.cend())
      known = advances.insert(c, measureAlone(c));
    return *known;
  }

  qreal measureAlone(char32_t c) const
  {
    QTextLayout alone(QString::fromUcs4(&c, 1), measuredFont);
    QTextOption option = document()->defaultTextOption();
    option.setWrapMode(QTextOption::NoWrap);
    option.setTextDirection(Qt::LeftToRight);
    option.setAlignment(Qt::AlignLeft);
    alone.setTextOption(option);
    alone.beginLayout();
    const QTextLine line = alone.createLine();
    alone.endLayout();
    // Past a space too, which a line's advance has at its end.
    return line.isValid() ? line.cursorToX(alone.text().size()) : -1;
  }

  // Lays out `block` if it's a line only measured (see layoutBlock), before
  // its lines are read. Not while an edit is told, before documentChanged
  // counts the lines again. If it then takes other rows than it was
  // measured to (it shouldn't), or is the widest, those are taken; true if
  // so, and the TextEdit must hear of it.
  bool shape(const QTextBlock& block)
  {
    if (!block.isValid() || !block.isVisible() || stale || !canLayout())
      return false;
    auto* layout = block.layout();
    if (layout->lineCount() > 0 || rows.size() != document()->blockCount())
      return false;
    const int line = block.blockNumber();
    const auto [blockRows, blockWidth] = shapeBlock(block, layout);
    const qreal was = std::exchange(lineWidths.at(line), blockWidth);
    bool changed = false;
    if (blockWidth > widest) {
      widest = blockWidth;
      changed = true;
    } else if (was >= widest && blockWidth < was) {
      widest = *std::max_element(lineWidths.begin(), lineWidths.end());
      changed = true;
    }
    if (blockRows != rows.at(line)) {
      rows.replace(line, 1, { blockRows });
      changed = true;
    }
    return changed;
  }

  // `shape`, as Qt asks where `block` is or what's under a point: not
  // while the frame is synced (see syncing), when Qt Quick asks where every
  // line is up to the view. What changed is told the TextEdit once Qt is
  // done.
  void shapeAsked(const QTextBlock& block) const
  {
    if (syncing)
      return;
    auto* self = const_cast<TextLayout*>(this);
    if (self->shape(block) && !std::exchange(self->telling, true))
      QMetaObject::invokeMethod(self, [self] { self->tell(); }, Qt::QueuedConnection);
  }

  // Lays out the lines in view before a frame is synced, as Qt Quick tells
  // which lines it draws by their layouts (QTextLayout::boundingRect), and
  // those a view above and below, as it draws a few lines at a time. All of
  // them while the TextEdit draws all of its text (a short one).
  void shapeInView()
  {
    if (!measured || !rows.size() || stale || !canLayout() ||
        rows.size() != document()->blockCount())
      return;
    qint64 first = 0, last = rows.total() - 1;
    if (textEdit->flags().testFlag(QQuickItem::ItemObservesViewport)) {
      const QRectF view = textEdit->clipRect();
      const qreal top = textEdit->property("topPadding").toReal() + document()->documentMargin();
      const qreal height = rowHeight(), margin = qMax(view.height(), 64 * height);
      first = qMax<qint64>(0, qint64(std::floor((view.top() - margin - top) / height)));
      last = qMin(last, qint64(std::ceil((view.bottom() + margin - top) / height)));
    }
    bool changed = false;
    for (QTextBlock block = blockAtRow(first); block.isValid() && rowOf(block) <= last;
         block = block.next())
      changed = shape(block) || changed;
    if (changed)
      tell();
  }

  // Tells the TextEdit that lines took other rows, or the widest another
  // width, than they were measured to.
  void tell()
  {
    telling = false;
    for (const char* slot : { "updateSize", "updateWholeDocument", "moveCursorDelegate" })
      QMetaObject::invokeMethod(textEdit, slot);
  }

  // Before a frame is synced: lays out the lines in view, or builds them
  // from scratch if an edit asked for that, and notes where they start.
  void prepareFrame()
  {
    // What it was is of the text before, which building again tells of.
    drawnFrom = 0;
    const bool fromScratch = std::exchange(rebuilding, false);
    if (fromScratch)
      rebuild();
    else
      shapeInView();
    if (!textEdit->flags().testFlag(QQuickItem::ItemObservesViewport))
      return;
    const qreal view = textEdit->clipRect().top();
    // Scrolled up, Qt builds the lines that came into view, but takes the
    // one over the first it builds for built too (if the view's top is in
    // the room between them, which our lines have), so that stayed empty
    // as it came into view: it's asked at each step. Not as all of it is
    // built from scratch, which that would undo: only the lines from the
    // first it had would be, and an edit can have the view go up from there.
    if (view < std::exchange(viewTop, view) && !fromScratch)
      QMetaObject::invokeMethod(textEdit, "updateWholeDocument");
    if (stale || rows.size() != document()->blockCount())
      return;
    const qreal top = textEdit->property("topPadding").toReal() + document()->documentMargin();
    const auto row = qint64(std::floor((view - top) / rowHeight()));
    const QTextBlock first = blockAtRow(qBound<qint64>(0, row, rows.total() - 1));
    drawnFrom = first.isValid() ? first.position() : 0;
  }

  // Lays out the lines in view before each frame of `window` is synced, and
  // lays out none as asked while it is (see shapeAsked).
  void watchWindow(QQuickWindow* window)
  {
    for (const auto& connection : std::as_const(windowConnections))
      disconnect(connection);
    windowConnections.clear();
    syncing = false;
    if (!window)
      return;
    windowConnections = {
      connect(window, &QQuickWindow::afterAnimating, this, &TextLayout::prepareFrame),
      // In its render thread, while this one waits.
      connect(
        window,
        &QQuickWindow::beforeSynchronizing,
        this,
        [this] { syncing = true; },
        Qt::DirectConnection),
      connect(
        window,
        &QQuickWindow::afterSynchronizing,
        this,
        [this] { syncing = false; },
        Qt::DirectConnection),
    };
  }

  QQuickItem* textEdit;
  RowCounts rows;
  // How wide each line is, by number, and the widest of them.
  std::vector<qreal> lineWidths;
  qreal widest = 0;
  // What measuring lines goes by (see startMeasuring): the characters'
  // advances alone, by code point, with the font they're of, and how wide a
  // line can be to fit a row (-1 for any while lines don't wrap).
  QFont measuredFont;
  bool measuredDesign = false;
  std::array<qreal, 0x80> asciiAdvances = [] {
    std::array<qreal, 0x80> none;
    none.fill(-1);
    return none;
  }();
  QHash<char32_t, qreal> advances;
  qreal measuredRoom = -1;
  // Whether a line may have been only measured since the text was last
  // laid out whole.
  bool measured = false;
  // Whether the TextEdit's window is syncing a frame (see shapeAsked), and
  // what tells this.
  std::atomic<bool> syncing = false;
  QList<QMetaObject::Connection> windowConnections;
  // Whether `tell` is due.
  bool telling = false;
  // Where the text in view started as it was drawn last. Qt builds a long
  // text's lines from there on, and after an edit those that changed from
  // where they started before it: none of them, if the text's last line
  // starts before that now, so the view stayed empty until something else
  // changed (`:%s/ *$//` or `:8,$d` at the end of a long file). Then the
  // lines are built from scratch in the next frame.
  int drawnFrom = 0;
  bool rebuilding = false;
  // Where the view's top was as the text was drawn last.
  qreal viewTop = 0;
  // Whether the text must be laid out again (the layout was disabled).
  bool stale = true;
  // Whether the document told of a change to the text since the last
  // documentChanged.
  bool textChanged = false;
  Settings laidOutBy;
};

LongLine::LongLine(TextLayout* layout)
  : layout(layout)
{
  layout->longLines.insert(this);
}

LongLine::~LongLine()
{
  if (layout)
    layout->longLines.remove(this);
}

// What changed in a document's text since it was last taken (see
// watchTextChanges), as one change: [from, from + removed) of the text then
// became [from, from + added) of the text now.
class TextChanges : public QObject
{
public:
  explicit TextChanges(QTextDocument* document)
    : QObject(document)
    , length(document->characterCount() - 1)
  {
    setObjectName(name);
    connect(document, &QTextDocument::contentsChange, this, &TextChanges::changed);
  }

  static inline const QString name = QStringLiteral("koilTextChanges");

  // The text's length as it was last taken.
  int length;
  // -1 for no change.
  int from = -1;
  int removed = 0;
  int added = 0;

  void changed(int at, int charsRemoved, int charsAdded)
  {
    if (formatOnly(static_cast<QTextDocument*>(parent())))
      return;
    if (from < 0) {
      from = at;
      removed = charsRemoved;
      added = charsAdded;
      return;
    }
    // Both as one, with what's between them: where they end in the text
    // between them, and so in the text before and after.
    const int start = qMin(from, at);
    const int end = qMax(from + added, at + charsRemoved);
    const int wasRemoved = end - (added - removed) - start;
    added = end + (charsAdded - charsRemoved) - start;
    removed = wasRemoved;
    from = start;
  }

  // The change, as from, removed and the text added (as toPlainText gives
  // it), or nothing if there's none (or it's not `withText`), and starts
  // over.
  QStringList take(bool withText)
  {
    auto* doc = static_cast<QTextDocument*>(parent());
    const int now = doc->characterCount() - 1;
    QStringList change;
    if (from >= 0 && withText) {
      // Not the paragraph separator Qt keeps after the text.
      const int start = qMin(from, now);
      const QString text = plainText(textBetween(doc, start, qMin(from + added, now)));
      change = { QString::number(start), QString::number(qMin(removed, length - start)), text };
    }
    from = -1;
    length = now;
    return change;
  }
};

} // namespace

void
useSettingsMenuTitle()
{
  auto* app = QCoreApplication::instance();
  app->installTranslator(new MacMenuTranslator(app));
}

void
useNerdFont(const QByteArray& data)
{
  nerdFontId = QFontDatabase::addApplicationFontFromData(data);
#if QT_VERSION >= QT_VERSION_CHECK(6, 8, 0)
  // Private use characters have no script, which Qt treats as common.
  const QString family = nerdFontFamily();
  if (!family.isEmpty())
    QFontDatabase::addApplicationFallbackFontFamily(QChar::Script_Common, family);
#endif
}

void
useWindowIcon(const QByteArray& png)
{
  QGuiApplication::setWindowIcon(QIcon(QPixmap::fromImage(QImage::fromData(png, "PNG"))));
}

void
useLineDeleteKey()
{
#ifdef Q_OS_MACOS
  auto* app = QCoreApplication::instance();
  app->installEventFilter(new LineDeleteFilter(app));
#endif
}

void
dropCtrlAltLetters()
{
#ifdef Q_OS_WIN
  auto* app = QCoreApplication::instance();
  app->installEventFilter(new CtrlAltFilter(app));
#endif
}

void
keepPopupClicks()
{
  auto* app = QCoreApplication::instance();
  app->installEventFilter(new PopupClickFilter(app));
}

bool
waitForWork(const Work& work)
{
  if (work.done())
    return true;
  QEventLoop loop;
  auto* filter = new WaitFilter(&loop, work);
  qApp->installEventFilter(filter);
  // The work's thread can't reach the loop, which goes once it's done:
  // it's asked every moment.
  QTimer poll;
  QObject::connect(&poll, &QTimer::timeout, &loop, [&] {
    if (work.done())
      loop.quit();
  });
  poll.start(10);
  loop.exec();
  qApp->removeEventFilter(filter);
  return !filter->stopped && work.done();
}

namespace {

// Loads another of Koil's windows, main.qml (at `url`), with `start` as
// its `startWith` (see openWindow): beside `from`, if there's one.
void
loadWindow(QQmlApplicationEngine* engine, const QWindow* from, const QString& url, const QString& start)
{
  QVariantMap properties{ { QStringLiteral("startWith"), start } };
  if (from) {
    // A step of the title bar's height (Qt's offscreen windows have none).
    const QMargins frame = from->frameMargins();
    const int step = std::max(frame.top(), 24);
    QRect place = from->geometry().translated(step, step);
    if (const QScreen* screen = from->screen()) {
      const QRect area = screen->availableGeometry();
      if (!area.contains(place.marginsAdded(frame)))
        place.moveTopLeft(area.topLeft() + QPoint(frame.left(), frame.top()));
    }
    properties.insert({ { QStringLiteral("x"), place.x() },
                        { QStringLiteral("y"), place.y() },
                        { QStringLiteral("width"), place.width() },
                        { QStringLiteral("height"), place.height() } });
  }
  // A local file loads at once, so the properties are only this window's.
  engine->setInitialProperties(properties);
  engine->load(QUrl(url));
  engine->setInitialProperties({});
}

} // namespace

void
openWindow(QObject* window, const QString& url, const QString& start)
{
  auto* engine = qobject_cast<QQmlApplicationEngine*>(qmlEngine(window));
  if (!engine)
    return;
  // Once the menu item (or the QML that asked) is done, rather than in
  // the middle of its JavaScript.
  QMetaObject::invokeMethod(
    engine,
    [engine, from = QPointer(qobject_cast<QWindow*>(window)), url, start] { loadWindow(engine, from, url, start); },
    Qt::QueuedConnection);
}

#ifndef Q_OS_WASM
namespace {

// The command line's requests (see listenForRequests). One that Koil quits
// without having taken gets no answer, and is handed to another Koil (see
// instance.rs), so none is taken that can't be opened any more.
class RequestServer : public QObject
{
public:
  RequestServer(QQmlApplicationEngine& engine, const QString& url)
    : QObject(&engine)
    , engine(engine)
    , url(url)
  {
    server->setSocketOptions(QLocalServer::UserAccessOption);
    // As many as macOS lets wait to be accepted, while a window opens: it
    // refuses the others, which then try again (see instance.rs).
    server->setListenBacklogSize(128);
    connect(server, &QLocalServer::newConnection, this, &RequestServer::accept);
    qApp->installEventFilter(this);
    // Before the app is done, as the window's end can take long.
    connect(qApp, &QCoreApplication::aboutToQuit, this, [this] {
      quitting = true;
      server->close();
      qDeleteAll(server->findChildren<QLocalSocket*>());
    });
  }

  QLocalServer* server = new QLocalServer(this);
  QQmlApplicationEngine& engine;
  const QString url;
  // The window used last (see takeRequests).
  QPointer<QWindow> lastWindow;
  // The command lines that wait for a window to close, by their requests'
  // IDs.
  QHash<int, QPointer<QLocalSocket>> waiting;
  int lastId = 0;
  // Koil is quitting, unless a window won't close.
  bool quitting = false;

  bool eventFilter(QObject* object, QEvent* event) override
  {
    if (object == qApp && event->type() == QEvent::Quit) {
      quitting = true;
      // Runs only if a window kept Koil from quitting (its changes aren't
      // saved): the requests that came meanwhile are taken then.
      QMetaObject::invokeMethod(
        this,
        [this] {
          quitting = false;
          const auto sockets = server->findChildren<QLocalSocket*>();
          for (QLocalSocket* socket : sockets)
            read(socket);
        },
        Qt::QueuedConnection);
    }
    return QObject::eventFilter(object, event);
  }

  void accept()
  {
    while (QLocalSocket* socket = server->nextPendingConnection()) {
      connect(socket, &QLocalSocket::disconnected, socket, &QObject::deleteLater);
      connect(socket, &QLocalSocket::readyRead, this, [this, socket] { read(socket); });
      read(socket);
    }
  }

  // The request, once all of its line is in (a long text from stdin comes
  // in parts), and only one.
  void read(QLocalSocket* socket)
  {
    if (quitting || !socket->canReadLine())
      return;
    disconnect(socket, &QLocalSocket::readyRead, this, nullptr);
    take(socket, socket->readLine());
  }

  void take(QLocalSocket* socket, const QByteArray& line)
  {
    QJsonObject start = QJsonDocument::fromJson(line).object();
    if (start.isEmpty()) {
      answer(socket, { { QStringLiteral("error"), QStringLiteral("Koil couldn't read what was asked") } });
      return;
    }
    const bool wait = start.value(QStringLiteral("wait")).toBool();
    if (wait) {
      waiting.insert(++lastId, socket);
      start.insert(QStringLiteral("request"), lastId);
    }
    const QString json = QString::fromUtf8(QJsonDocument(start).toJson(QJsonDocument::Compact));
    // First, as a window takes a moment to open, and nothing keeps it from
    // that any more: it opens before anything else happens here.
    if (wait)
      write(socket, { { QStringLiteral("taken"), true } });
    else
      answer(socket, {});
    QWindow* used = usedWindow();
    if (start.value(QStringLiteral("existing")).toBool() && used) {
      QMetaObject::invokeMethod(used, "takeRequest", Q_ARG(QVariant, QVariant(json)));
    } else {
      // The last window may have just closed, and Koil be about to quit
      // for it: not with another one open, as Qt itself has it.
      QCoreApplication::removePostedEvents(qApp, QEvent::Quit);
      loadWindow(&engine, used, url, json);
      if (engine.rootObjects().isEmpty())
        QCoreApplication::quit();
    }
  }

  // The window used last, or if it closed, another one; null for none.
  QWindow* usedWindow() const
  {
    // A window that closed is hidden, until it's deleted.
    if (lastWindow && lastWindow->isVisible())
      return lastWindow;
    const auto objects = engine.rootObjects();
    for (QObject* object : objects)
      if (auto* window = qobject_cast<QWindow*>(object); window && window->isVisible())
        return window;
    return nullptr;
  }

  // Writes `reply` all out, even as Koil quits (a window's answer, as it
  // closes).
  static void write(QLocalSocket* socket, const QJsonObject& reply)
  {
    socket->write(QJsonDocument(reply).toJson(QJsonDocument::Compact) + '\n');
    while (socket->bytesToWrite() > 0 && socket->waitForBytesWritten(3000)) {
    }
  }

  // The last one, which lets the command line go.
  static void answer(QLocalSocket* socket, const QJsonObject& reply)
  {
    write(socket, reply);
    socket->disconnectFromServer();
  }
};

QPointer<RequestServer> requests;

} // namespace

bool
listenForRequests(QQmlApplicationEngine& engine, const QString& name, const QString& url, bool serve)
{
  requests = new RequestServer(engine, url);
  // What a Koil that crashed left: none that listens, as this one has the
  // place to (see instance.rs).
  QLocalServer::removeServer(name);
  if (!requests->server->listen(name)) {
    qWarning("Koil can't take requests on %s: %s", qPrintable(name), qPrintable(requests->server->errorString()));
    return false;
  }
  // Its command line went before asking (it would have, by now).
  if (serve)
    QTimer::singleShot(30000, requests, [&engine] {
      if (engine.rootObjects().isEmpty())
        QCoreApplication::quit();
    });
  return true;
}

void
takeRequests(QObject* window)
{
  if (requests)
    requests->lastWindow = qobject_cast<QWindow*>(window);
}

void
answerRequest(int id, const QString& reply)
{
  if (!requests)
    return;
  if (QPointer<QLocalSocket> socket = requests->waiting.take(id))
    RequestServer::answer(socket, QJsonDocument::fromJson(reply.toUtf8()).object());
}
#else
void
takeRequests(QObject*)
{
}

void
answerRequest(int, const QString&)
{
}
#endif

void
deleteWhenClosed(QObject* window)
{
  auto* closed = qobject_cast<QWindow*>(window);
  if (!closed)
    return;
  // Closed, a window is hidden, which nothing else does to Koil's (one
  // minimized, or the app hidden, is still visible). The engine forgets
  // its windows as they're deleted.
  QObject::connect(closed, &QWindow::visibleChanged, closed, [closed](bool visible) {
    if (!visible)
      closed->deleteLater();
  });
}

void
callWindows(QObject* window, const QString& method, const QString& argument)
{
  if (!window || window->objectName().isEmpty())
    return;
  const QByteArray name = method.toUtf8();
  const auto windows = QGuiApplication::topLevelWindows();
  for (QWindow* other : windows)
    if (other != window && other->objectName() == window->objectName())
      QMetaObject::invokeMethod(other, name.constData(), Q_ARG(QVariant, QVariant(argument)));
}

void
watchFileOpens(QObject* document)
{
  // One filter, the app's, which hands the files to one window at a time.
  static QPointer<FileOpenFilter> filter;
  if (!filter) {
    filter = new FileOpenFilter(qApp);
    qApp->installEventFilter(filter);
  }
  filter->document = document;
}

#ifndef Q_OS_MACOS
// macOS's are in finder_mac.mm.
void
watchFinderService(QObject*)
{
}

QString
finderServiceShortcut()
{
  return {};
}

std::int64_t
importantCapacity(const QString&)
{
  return -1;
}

void
setUnsaved(QObject*, bool)
{
}

bool
quickLook(const QString&)
{
  return false;
}

void
closeQuickLook()
{
}

bool
quickLookShown()
{
  return false;
}
#endif

#if !defined(Q_OS_MACOS) && !defined(Q_OS_WIN)
// macOS's is in finder_mac.mm, Windows' in apps_win.cpp.
QString
appsToOpen(const QString&)
{
  return {};
}
#endif

#ifndef Q_OS_WIN
// Windows' are in apps_win.cpp.
void
askBeforeSessionEnds()
{
}

QString
openWithApp(const QString&, const QString&)
{
  return QStringLiteral("Koil can't open a file with another app here");
}
#endif

#ifndef Q_OS_WASM
namespace {

// A thumbnail on its way (see useThumbnails), from makeThumbnail, which
// may finish on any thread, also once Qt deleted the response (canceled,
// or done with), so what it finishes is kept apart, and knows whether the
// response is still there.
class ThumbnailResponse : public QQuickImageResponse
{
public:
  ThumbnailResponse(const QString& path, const QSize& size, bool icon)
    : made(std::make_shared<Made>())
  {
    made->response = this;
    cancelIt = makeThumbnail(path, size, icon, [made = made](const QImage& image) {
      QMutexLocker lock(&made->mutex);
      if (!made->response)
        return;
      made->image = image;
      // Queued, on the response's thread (Qt's image reader's, which it
      // was made on), so Qt has it even when makeThumbnail finishes
      // before the response is given to it. Posted before the response
      // can go, which then drops it.
      QMetaObject::invokeMethod(made->response, &QQuickImageResponse::finished, Qt::QueuedConnection);
    });
  }

  ~ThumbnailResponse() override
  {
    QMutexLocker lock(&made->mutex);
    made->response = nullptr;
  }

  // None if there's no thumbnail, which the Image takes for an empty
  // one, rather than an error, which it would write to the console for
  // every file that has none (a folder).
  QQuickTextureFactory* textureFactory() const override
  {
    QMutexLocker lock(&made->mutex);
    return made->image.isNull() ? nullptr : QQuickTextureFactory::textureFactoryForImage(made->image);
  }

  QString errorString() const override { return {}; }

  void cancel() override
  {
    if (cancelIt)
      cancelIt();
  }

private:
  struct Made
  {
    QMutex mutex;
    ThumbnailResponse* response = nullptr;
    QImage image;
  };

  std::shared_ptr<Made> made;
  std::function<void()> cancelIt;
};

class ThumbnailProvider : public QQuickAsyncImageProvider
{
public:
  // Whether it gives icons, not thumbnails.
  explicit ThumbnailProvider(bool icon)
    : icon(icon)
  {
  }

  QQuickImageResponse* requestImageResponse(const QString& id, const QSize& requestedSize) override
  {
    // Qt gives the id with some of the URL's escapes decoded (spaces),
    // and others not (%25, %23, %3F), which this decodes: a path's `%`
    // came as %25, as the rest of what encodeURIComponent escapes.
    const QString path = QUrl::fromPercentEncoding(id.toUtf8());
    // The Image's sourceSize, in pixels: Qt multiplies it by the screen's
    // ratio for an image provider's.
    const QSize size = requestedSize.isValid() && !requestedSize.isEmpty() ? requestedSize : QSize(512, 512);
    return new ThumbnailResponse(path, size, icon);
  }

private:
  const bool icon;
};

} // namespace

void
useThumbnails(QQmlApplicationEngine& engine)
{
  engine.addImageProvider(QStringLiteral("thumbnail"), new ThumbnailProvider(false));
  engine.addImageProvider(QStringLiteral("icon"), new ThumbnailProvider(true));
}
#endif

#if !defined(Q_OS_MACOS) && !defined(Q_OS_WIN) && !defined(Q_OS_WASM)
// macOS's is in finder_mac.mm, Windows' in apps_win.cpp. Qt's image
// plugins, on its pool's threads: those the system's Qt has on Linux,
// whose desktops share no one way to make thumbnails.
std::function<void()>
makeThumbnail(const QString& path, const QSize& size, bool icon, std::function<void(const QImage&)> done)
{
  auto canceled = std::make_shared<std::atomic_bool>(false);
  QThreadPool::globalInstance()->start([=] {
    // No icon: the pane shows the listing's.
    if (*canceled || icon) {
      done({});
      return;
    }
    QImageReader reader(path);
    // Upright, as a camera's EXIF says, so a turned photo fits as shown.
    reader.setAutoTransform(true);
    const bool turned = reader.transformation().testFlag(QImageIOHandler::TransformationRotate90);
    // Read no bigger than it's shown (a JPEG reads at a fraction of its
    // size much faster), and never bigger than it is. The size is the
    // file's, before it's turned.
    const QSize full = reader.size();
    const QSize box = turned ? size.transposed() : size;
    if (full.isValid() && (full.width() > box.width() || full.height() > box.height()))
      reader.setScaledSize(full.scaled(box, Qt::KeepAspectRatio));
    done(reader.read());
  });
  return [canceled] { *canceled = true; };
}
#endif

#if !defined(Q_OS_MACOS) && !defined(Q_OS_WIN)
// macOS's is in finder_mac.mm, Windows' in apps_win.cpp.
QString
fileProperties(const QString& path)
{
#ifdef Q_OS_WASM
  Q_UNUSED(path);
  return {};
#else
  const QJsonObject found{ { QStringLiteral("kind"), QMimeDatabase().mimeTypeForFile(path).comment() } };
  return QString::fromUtf8(QJsonDocument(found).toJson(QJsonDocument::Compact));
#endif
}
#endif

QString
nerdFontFamily()
{
  // The font has a family name for old systems and one for new ones, and
  // which one Qt uses depends on the platform.
  return QFontDatabase::applicationFontFamilies(nerdFontId).value(0);
}

void
setControlsStyle(const QString& style)
{
  QQuickStyle::setStyle(style);
}

QString
clipboardText()
{
  return QGuiApplication::clipboard()->text();
}

QString
clipboardData()
{
  const auto* data = QGuiApplication::clipboard()->mimeData();
  if (data && data->hasFormat(dataFormat))
    return QString::fromUtf8(data->data(dataFormat));
  return {};
}

#ifndef Q_OS_MACOS
QStringList
clipboardFiles()
{
  QStringList files;
  const auto* data = QGuiApplication::clipboard()->mimeData();
  if (!data)
    return files;
  const auto urls = data->urls();
  for (const auto& url : urls) {
    if (url.isLocalFile())
      files.append(url.toLocalFile());
  }
  return files;
}
#endif

bool
shiftHeld()
{
  return QGuiApplication::queryKeyboardModifiers().testFlag(Qt::ShiftModifier);
}

bool
clipboardCut()
{
  const auto* data = QGuiApplication::clipboard()->mimeData();
  if (!data)
    return false;
  // What Windows calls CFSTR_PREFERREDDROPEFFECT, as Qt names a format it
  // has no MIME type for: a DROPEFFECT, whose first byte has 1 for a copy
  // and 2 for a move.
  const auto effect = data->data(QStringLiteral("application/x-qt-windows-mime;value=\"Preferred DropEffect\""));
  return !effect.isEmpty() && (effect.at(0) & 3) == 2;
}

void
clearClipboard()
{
  QGuiApplication::clipboard()->clear();
}

void
setClipboardText(const QString& text, const QString& data)
{
  auto* mimeData = new QMimeData;
  mimeData->setText(text);
  if (!data.isEmpty())
    mimeData->setData(dataFormat, data.toUtf8());
  QGuiApplication::clipboard()->setMimeData(mimeData);
}

void
setLineFormat(QObject* textEdit,
              double lineHeight,
              double baseline,
              double rightMargin,
              bool listing,
              int longLength)
{
  auto* item = qobject_cast<QQuickItem*>(textEdit);
  auto* textDocument = item ? item->property("textDocument").value<QObject*>() : nullptr;
  auto* document = documentOf(textDocument);
  if (!document)
    return;
  if (auto* layout = childOf<TextLayout>(textDocument)) {
    layout->setFormat(lineHeight, baseline, rightMargin, listing, longLength);
    return;
  }
  auto* layout = new TextLayout(document, item);
  layout->lineHeight = lineHeight;
  layout->baseline = baseline;
  layout->rightMargin = rightMargin;
  layout->prefixed = listing;
  layout->longLength = longLength;
  {
    // Which Qt tells as a change to all the text, which it isn't.
    const FormatOnly formatting(document);
    document->setDocumentLayout(layout); // which deletes Qt's
  }
  for (const char* slot : { "updateSize", "updateWholeDocument" })
    QMetaObject::invokeMethod(item, slot);
}

double
layoutWidth(QObject* textDocument)
{
  auto* layout = childOf<TextLayout>(textDocument);
  return layout ? layout->width() : 0;
}

void
setText(QObject* textEdit, const QString& text)
{
  auto* item = qobject_cast<QQuickItem*>(textEdit);
  if (!item)
    return;
  auto* textDocument = item->property("textDocument").value<QObject*>();
  auto* document = documentOf(textDocument);
  if (!document)
    return;
  // The old text out and the new one in, in an edit block: the document
  // tells its layout and the TextEdit when it ends. Emptying the TextEdit
  // first (the way setting its text does) changed its width, as the scroll
  // bar went, and that laid out the new text again.
  // The new text is colored as it goes in, with the colors as they are now.
  if (auto* colors = childOf<TextColors>(textDocument))
    colors->stale = false;
  const bool undo = document->isUndoRedoEnabled();
  document->setUndoRedoEnabled(false);
  QTextCursor cursor(document);
  cursor.beginEditBlock();
  // Cleared, as setting the text does, rather than the old text selected
  // and removed: the document keeps the text it removes in its buffer
  // (letting it go only once the buffer is nearly full), where Qt's
  // positions are ints, so a gigabyte's file opened again after the
  // listing went past them, and crashed.
  document->clear();
  cursor.insertText(text);
  cursor.endEditBlock();
  document->setUndoRedoEnabled(undo);
  // As setting the text does: the cursor at the start, and for a long text,
  // only the lines in view built.
  item->setProperty("cursorPosition", 0);
  followTextLength(item);
}

void
replaceText(QObject* textEdit, int start, int end, const QString& text)
{
  auto* document = textEdit ? documentOf(textEdit->property("textDocument").value<QObject*>())
                            : nullptr;
  if (!document)
    return;
  // As TextEdit's remove does, which is in bounds, and its insert, which a
  // cursor's insertText does after it removes the selection, in one edit
  // block. Both then update the cursor's rectangle only if the character
  // format there changed, which plain text's doesn't.
  const int last = document->characterCount() - 1;
  QTextCursor cursor(document);
  cursor.setPosition(qBound(0, start, last));
  cursor.setPosition(qBound(0, end, last), QTextCursor::KeepAnchor);
  cursor.insertText(text);
}

void
followTextLength(QObject* textEdit)
{
  auto* item = qobject_cast<QQuickItem*>(textEdit);
  if (!item)
    return;
  const bool large = item->property("length").toInt() > largeTextSize;
  if (large == item->flags().testFlag(QQuickItem::ItemObservesViewport))
    return;
  item->setFlag(QQuickItem::ItemObservesViewport, large);
  // The lines built again. A short text had all its lines built, from its
  // start, so marking them all changed builds just those in view, without
  // laying out the long text again. A long text's built lines start at the
  // view, and Qt builds again only from there, which may be past the end of
  // the text now, so a short one starts over (q_invalidate, which lays it
  // out again, quickly, as it's short).
  QMetaObject::invokeMethod(item, large ? "updateWholeDocument" : "q_invalidate");
}

void
redrawText(QObject* textEdit)
{
  auto* item = qobject_cast<QQuickItem*>(textEdit);
  if (!item || !item->window() || !(item->flags() & QQuickItem::ItemObservesViewport))
    return;
  // q_invalidate (a slot of Qt's, not public) is what Qt runs when fonts
  // change. It must run right before the frame is synced: a change after it
  // (to the text, its colors or the selection) asks for the changed lines
  // only, as before. The layout lays out the lines in view after it (see
  // TextLayout::rebuild).
  if (auto* layout = childOf<TextLayout>(item->property("textDocument").value<QObject*>())) {
    layout->rebuildNext();
    return;
  }
  QObject::connect(
    item->window(),
    &QQuickWindow::afterAnimating,
    item,
    [item] { QMetaObject::invokeMethod(item, "q_invalidate"); },
    Qt::SingleShotConnection);
}

int
longestLine(QObject* textDocument)
{
  auto* layout = childOf<TextLayout>(textDocument);
  return layout ? layout->longest() : 0;
}

int
lineState(QObject* textDocument, int position)
{
  auto* document = documentOf(textDocument);
  const QTextBlock before = document ? document->findBlock(position).previous() : QTextBlock();
  if (before.isValid())
    return before.userState();
  const auto* colors = childOf<TextColors>(textDocument);
  return colors ? colors->first : -1;
}

QString
longLineSpot(QObject* textDocument, int position)
{
  auto* layout = childOf<TextLayout>(textDocument);
  if (!layout || layout->longLines.isEmpty())
    return {};
  const QTextBlock block = layout->document()->findBlock(position);
  if (!block.isValid() || block.isVisible())
    return {};
  int column = position - block.position();
  qint64 row = layout->rowOf(block);
  if (const int n = layout->rowLength()) {
    // Where a row ends is where the next one starts, but at the line's end.
    int rows = column / n;
    if (rows && rows * n == column && column == block.length() - 1)
      --rows;
    row += rows;
    column -= rows * n;
  }
  return QString::number(row) + u' ' + QString::number(column);
}

int
longLinePosition(QObject* textDocument, int row, double column)
{
  auto* layout = childOf<TextLayout>(textDocument);
  if (!layout || layout->longLines.isEmpty() || row < 0)
    return -1;
  const QTextBlock block = layout->blockAtRow(row);
  if (!block.isValid() || block.isVisible())
    return -1;
  const qint64 first = layout->rowOf(block);
  if (row >= first + layout->rowsOf(block))
    return -1;
  return layout->positionInRow(block, int(row - first), column);
}

QString
longLineRuns(QObject* textDocument, int firstRow, int lastRow, int firstColumn, int lastColumn)
{
  QJsonArray runs;
  auto* layout = childOf<TextLayout>(textDocument);
  if (!layout || layout->longLines.isEmpty())
    return QStringLiteral("[]");
  auto* doc = layout->document();
  const int rowLength = layout->rowLength();
  QTextBlock block = layout->blockAtRow(qMax(0, firstRow));
  for (qint64 row = layout->rowOf(block); block.isValid() && row <= lastRow; block = block.next()) {
    const int rows = layout->rowsOf(block);
    if (!block.isVisible()) {
      const int position = block.position(), length = block.length() - 1;
      // The highlighter's colors, in order.
      const auto formats = block.layout()->formats();
      for (qint64 r = qMax<qint64>(0, firstRow - row); r < rows && row + r <= lastRow; ++r) {
        const int rowStart = int(r) * rowLength;
        const int rowEnd = rowLength ? qMin(length, rowStart + rowLength) : length;
        int from = qMin(rowEnd, rowStart + qMax(0, firstColumn));
        int to = qMin(rowEnd, rowStart + qMax(0, lastColumn));
        // Whole characters.
        if (from > 0 && from < to && doc->characterAt(position + from).isLowSurrogate())
          --from;
        if (to > from && to < length && doc->characterAt(position + to).isLowSurrogate())
          ++to;
        for (int at = from; at < to;) {
          // The format over `at` (they're apart: syntax::apart), until one
          // starts or ends.
          int next = to;
          QTextCharFormat format;
          for (const auto& range : formats) {
            if (range.start > at)
              next = qMin(next, range.start);
            else if (range.start + range.length > at) {
              format.merge(range.format);
              next = qMin(next, range.start + range.length);
            }
          }
          // A tab is a column, as every other character.
          QJsonObject run{
            { QStringLiteral("row"), row + r },
            { QStringLiteral("column"), at - rowStart },
            { QStringLiteral("text"),
              textBetween(doc, position + at, position + next).replace(u'\t', u' ') }
          };
          if (format.hasProperty(QTextFormat::ForegroundBrush))
            run.insert(QStringLiteral("color"), format.foreground().color().name(QColor::HexArgb));
          if (format.fontUnderline())
            run.insert(QStringLiteral("underline"), true);
          runs.append(run);
          at = next;
        }
      }
    }
    row += rows;
  }
  return QString::fromUtf8(QJsonDocument(runs).toJson(QJsonDocument::Compact));
}

QString
visualRuns(QObject* textDocument, int start, int end)
{
  auto* layout = childOf<TextLayout>(textDocument);
  if (!layout)
    return QStringLiteral("[]");
  const QTextBlock block = layout->document()->findBlock(start);
  if (!block.isValid() || !block.isVisible())
    return QStringLiteral("[]");
  layout->blockBoundingRect(block); // which lays it out
  const QTextLayout* text = block.layout();
  const QTextLine line = text->lineForTextPosition(start - block.position());
  if (!line.isValid())
    return QStringLiteral("[]");
  struct Run
  {
    int start;
    int end;
    double left;
    double right;
    // Which way its characters go: 1 or -1 (to the left), or 0 for one.
    int way = 0;
  };
  QList<Run> runs;
  const int to = std::min({ end - block.position(), block.length() - 1, line.textStart() + line.textLength() });
  for (int at = start - block.position(); at < to;) {
    const int next = std::max(at + 1, text->nextCursorPosition(at));
    // Where its glyphs are, not cursorToX, which has the first character
    // after a change of direction where the one before it ends, on the other
    // side of the run. A tab has none.
    Run character{ at, next, line.cursorToX(at), line.cursorToX(at, QTextLine::Trailing) };
    bool drawn = false;
    for (const QGlyphRun& glyphs : line.glyphRuns(at, next - at)) {
      const auto places = glyphs.positions();
      const auto advances = glyphs.rawFont().advancesForGlyphIndexes(glyphs.glyphIndexes());
      for (qsizetype i = 0; i < std::min(places.size(), advances.size()); ++i) {
        const double left = places.at(i).x(), right = left + advances.at(i).x();
        character.left = drawn ? std::min(character.left, left) : left;
        character.right = drawn ? std::max(character.right, right) : right;
        drawn = true;
      }
    }
    if (character.right < character.left)
      std::swap(character.left, character.right);
    // On from the characters before, if it's right beside them, on the side
    // they go to (within a pixel, as fonts kern).
    Run* last = runs.isEmpty() ? nullptr : &runs.last();
    const int way = !last ? 0
      : last->way >= 0 && std::abs(character.left - last->right) < 1 ? 1
      : last->way <= 0 && std::abs(character.right - last->left) < 1 ? -1
                                                                     : 0;
    if (way) {
      last->end = next;
      last->left = std::min(last->left, character.left);
      last->right = std::max(last->right, character.right);
      last->way = way;
    } else {
      runs.append(character);
    }
    at = next;
  }
  QJsonArray found;
  for (const Run& run : std::as_const(runs))
    found.append(QJsonObject{ { QStringLiteral("start"), block.position() + run.start },
                              { QStringLiteral("end"), std::min(end, block.position() + run.end) },
                              { QStringLiteral("left"), run.left },
                              { QStringLiteral("right"), run.right } });
  return QString::fromUtf8(QJsonDocument(found).toJson(QJsonDocument::Compact));
}

void
watchTextChanges(QObject* textDocument)
{
  auto* document = documentOf(textDocument);
  if (document && !childOf<TextChanges>(textDocument))
    new TextChanges(document);
}

QStringList
takeTextChange(QObject* textDocument, bool withText)
{
  auto* changes = childOf<TextChanges>(textDocument);
  return changes ? changes->take(withText) : QStringList();
}

QString
wholeText(QObject* textEdit)
{
  auto* document = textEdit ? documentOf(textEdit->property("textDocument").value<QObject*>())
                            : nullptr;
  return document ? plainText(document->toRawText()) : QString();
}

void
scrollToCursorInQml(QObject* textArea)
{
  // Qt's TextArea scrolls its Flickable to show its cursor rectangle (in a
  // private slot of its own), which is at the line's start in a line it
  // doesn't lay out (see TextLayout), however far into it the cursor is.
  if (textArea)
    QObject::disconnect(textArea, SIGNAL(cursorRectangleChanged()), textArea, nullptr);
}

void
typePairsAsKeys(QObject* textArea)
{
  if (textArea)
    textArea->installEventFilter(new PairFilter(textArea));
}

void
setListingColors(QObject* textDocument,
                 const QStringList& iconColors,
                 const QString& pendingIconColor,
                 const QString& executableColor,
                 const QString& directoryColor)
{
  auto* highlighter = highlighterOf<ListingHighlighter>(textDocument, !directoryColor.isEmpty());
  if (!highlighter)
    return;
  if (directoryColor.isEmpty()) {
    delete highlighter; // which takes its colors away
    return;
  }
  const auto icons = colorsByKey(iconColors);
  const auto pendingIcon = colored(pendingIconColor);
  const auto executableName = colored(executableColor);
  const auto directory = colored(directoryColor);
  if (icons == highlighter->icons && pendingIcon == highlighter->pendingIcon &&
      executableName == highlighter->executableName && directory == highlighter->directory)
    return;
  highlighter->icons = icons;
  highlighter->pendingIcon = pendingIcon;
  highlighter->executableName = executableName;
  highlighter->directory = directory;
  recolor(highlighter);
}

void
setEntryLines(QObject* textDocument, const QStringList& pendingLines, const QStringList& executableLines)
{
  auto* highlighter = highlighterOf<ListingHighlighter>(textDocument, false);
  if (!highlighter || highlighter->isPath)
    return;
  const auto numbers = [](const QStringList& lines) {
    QSet<int> set;
    for (const auto& line : lines)
      set.insert(line.toInt());
    return set;
  };
  const auto pending = numbers(pendingLines), executable = numbers(executableLines);
  // The lines colored otherwise than they're pending (or run) now: not
  // only those that were, as Qt colors a line as an edit reaches it, with
  // the lines it has then, and vim's edit is a remove and an insert,
  // between which lines are other numbers (a :s's preview, a few lines
  // longer at each key, left a file's icon white).
  highlighter->pending = pending;
  highlighter->executable = executable;
  QSet<int> changed;
  for (auto block = highlighter->document()->begin(); block.isValid(); block = block.next()) {
    const auto* colored = dynamic_cast<ColoredAs*>(block.userData());
    const int line = block.blockNumber();
    if ((colored && colored->pending) != pending.contains(line) ||
        (colored && colored->executable) != executable.contains(line))
      changed.insert(line);
  }
  if (!changed.isEmpty())
    recolor(highlighter, changed);
}

void
setPathColors(QObject* textDocument, const QString& directoryColor, const QStringList& spans)
{
  auto* highlighter = highlighterOf<ListingHighlighter>(textDocument, true);
  if (!highlighter)
    return;
  highlighter->isPath = true;
  highlighter->directory = colored(directoryColor);
  highlighter->spans.clear();
  for (qsizetype i = 0; i + 2 < spans.size(); i += 3)
    highlighter->spans.append({ spans.at(i).toInt(), spans.at(i + 1).toInt(), colored(spans.at(i + 2)) });
  recolor(highlighter);
}

void
setSpanColors(QObject* textDocument, const QStringList& spans)
{
  auto* highlighter = highlighterOf<SpanHighlighter>(textDocument, !spans.isEmpty());
  if (!highlighter)
    return;
  if (spans.isEmpty()) {
    delete highlighter; // which takes its colors away
    return;
  }
  highlighter->spans.clear();
  for (qsizetype i = 0; i + 3 < spans.size(); i += 4)
    highlighter->spans[spans.at(i).toInt()].append(
      { spans.at(i + 1).toInt(), spans.at(i + 2).toInt(), colored(spans.at(i + 3)) });
  recolor(highlighter);
}

void
setOutputColors(QObject* textDocument,
                const QStringList& palette,
                int drop,
                int from,
                const QStringList& spans)
{
  auto* highlighter = highlighterOf<OutputHighlighter>(textDocument, false);
  const bool made = !highlighter;
  if (made)
    highlighter = highlighterOf<OutputHighlighter>(textDocument, true);
  if (!highlighter)
    return;
  auto& lines = highlighter->lines;
  lines.remove(0, std::min<qsizetype>(std::max(drop, 0), lines.size()));
  if (from >= 0) {
    lines.resize(std::min<qsizetype>(from, lines.size()));
    for (qsizetype i = 0; i + 5 < spans.size(); i += 6) {
      const int line = spans.at(i).toInt();
      if (line < from)
        continue;
      if (line >= lines.size())
        lines.resize(line + 1);
      lines[line].append({ spans.at(i + 1).toInt(),
                           spans.at(i + 2).toInt(),
                           spans.at(i + 3),
                           spans.at(i + 4),
                           spans.at(i + 5).toInt() });
    }
  }
  // A highlighter made for a document that has text colors it, but only
  // once the event loop runs (QSyntaxHighlighter::setDocument), and not
  // the edits until then: so it's made as the box opens, with no text.
  if (made || palette != highlighter->palette) {
    highlighter->palette = palette;
    recolor(highlighter);
  }
}

void
setTextColors(QObject* textDocument,
              const QStringList& colors,
              const QStringList& iconColors,
              const QString& directoryColor,
              const QString& executableColor,
              const QString& file)
{
  auto* document = documentOf(textDocument);
  if (!document)
    return;
  auto* textColors = childOf<TextColors>(textDocument);
  const int first = syntaxStart(file);
  const auto icons = colorsByKey(iconColors);
  if (colors.isEmpty() && icons.isEmpty()) {
    if (textColors) {
      textColors->recolor(true);
      delete textColors;
    }
    return;
  }
  QList<QTextCharFormat> formats;
  for (const auto& color : colors)
    formats.append(colored(color));
  const auto url = static_cast<int>(SyntaxKind::Url);
  if (url < formats.size())
    formats[url].setFontUnderline(true);
  const auto directory = colored(directoryColor), executableName = colored(executableColor);
  if (!textColors) {
    textColors = new TextColors(document);
    textColors->formats = formats;
    textColors->icons = icons;
    textColors->directory = directory;
    textColors->executableName = executableName;
    textColors->first = first;
    textColors->recolor();
    return;
  }
  if (formats == textColors->formats && icons == textColors->icons &&
      directory == textColors->directory && executableName == textColors->executableName &&
      first == textColors->first)
    return;
  textColors->formats = formats;
  textColors->icons = icons;
  textColors->directory = directory;
  textColors->executableName = executableName;
  textColors->first = first;
  // Once the event loop runs, as going to a file from the scratchpad (or
  // back, whose icons differ) sets them right before its text, which
  // setText colors as it puts it in (and then it isn't stale): coloring
  // the old text first laid out a long one again.
  textColors->stale = true;
  QTimer::singleShot(0, textColors, [textColors] {
    if (textColors->stale) {
      textColors->stale = false;
      textColors->recolor();
    }
  });
}

void
setTextEntryLines(QObject* textDocument, const QStringList& entryLines, const QStringList& executableLines)
{
  auto* textColors = childOf<TextColors>(textDocument);
  if (!textColors)
    return;
  const auto numbers = [](const QStringList& lines) {
    QSet<int> r;
    for (const auto& line : lines)
      r.insert(line.toInt());
    return r;
  };
  textColors->setEntries(numbers(entryLines), numbers(executableLines));
}

QStringList
monospaceFamilies()
{
  QStringList families;
  // The font useNerdFont added has two names, both of which Windows lists:
  // only the one nerdFontFamily gives.
  const QString own = nerdFontFamily();
  const QStringList names = QFontDatabase::applicationFontFamilies(nerdFontId);
  for (const auto& family : QFontDatabase::families())
    if (!QFontDatabase::isPrivateFamily(family) && (family == own || !names.contains(family)) &&
        hasFixedWidthText(family))
      families.append(family);
  return families;
}

// ---- Regular expressions --------------------------------------------------

namespace {

// `pattern` compiled, kept for the next time it's asked for: a search asks
// at every key and every scroll. A copy shares what's compiled. Kept per
// thread, though only the GUI's asks (and the tests', each from its own).
QRegularExpression
compiledRegex(const QString& pattern, const QString& flags)
{
  thread_local QCache<QString, QRegularExpression> kept(64);
  const bool ignoreCase = flags.contains(QLatin1Char('i'));
  const QString key = QLatin1Char(ignoreCase ? 'i' : ' ') + pattern;
  if (const auto* found = kept.object(key))
    return *found;
  QRegularExpression::PatternOptions options =
    QRegularExpression::MultilineOption | QRegularExpression::UseUnicodePropertiesOption;
  if (ignoreCase)
    options |= QRegularExpression::CaseInsensitiveOption;
  const QRegularExpression regex(pattern, options);
  // Compiled to machine code now, not after a few matches.
  regex.optimize();
  kept.insert(key, new QRegularExpression(regex));
  return regex;
}

// Whether `text` is UTF-16 all through, which PCRE2 needs (half a surrogate
// pair could have it read past the end): a text that isn't has no matches.
// PCRE2 would check it itself, at every match it's asked for, from where
// it starts looking to the text's end: 5,000 matches in 10 MB took 32 s,
// and one right at the cursor 7 ms. So matches are asked for without that
// check (`unchecked`), and the text is checked here, once: the last one
// found right is kept (it shares the text, so it's the same one for as
// long as it has the same characters at the same place), and let go half
// a minute after it was last asked about, as it would keep a text that was
// edited since in memory. Only the GUI thread keeps one (the tests ask
// from theirs, without an app to time it).
bool
isUtf16(const QString& text)
{
  // A line of it (spell checking asks about many) is checked as quickly.
  if (text.size() < 10000)
    return text.isValidUtf16();
  static QString checked;
  static QElapsedTimer asked;
  static QTimer* forget = nullptr;
  const QCoreApplication* app = QCoreApplication::instance();
  const bool keeps = app && QThread::currentThread() == app->thread();
  if (keeps && checked.size() == text.size() && checked.constData() == text.constData()) {
    asked.start();
    return true;
  }
  if (!text.isValidUtf16())
    return false;
  if (!keeps)
    return true;
  checked = text;
  asked.start();
  if (!forget) {
    forget = new QTimer(QCoreApplication::instance());
    forget->setInterval(30000);
    QObject::connect(forget, &QTimer::timeout, forget, [] {
      if (asked.elapsed() < forget->interval())
        return;
      checked = QString();
      forget->stop();
    });
  }
  if (!forget->isActive())
    forget->start();
  return true;
}

const QRegularExpression::MatchOptions unchecked = QRegularExpression::DontCheckSubjectStringMatchOption;

// `at`, or the next place if it's inside a surrogate pair: a match can't
// start there, and PCRE2 mustn't be asked to look from there.
qsizetype
characterStart(const QString& text, qsizetype at)
{
  const bool inside = at > 0 && at < text.size() && text.at(at).isLowSurrogate() && text.at(at - 1).isHighSurrogate();
  return inside ? at + 1 : at;
}

// Where to look for the next match after `match`: after it, or a
// character on if it's of nothing (a whole one, not half a surrogate pair).
qsizetype
afterMatch(const QString& text, const QRegularExpressionMatch& match)
{
  const qsizetype end = match.capturedEnd();
  if (match.capturedLength() > 0)
    return end;
  return end + (end + 1 < text.size() && text.at(end + 1).isLowSurrogate() ? 2 : 1);
}

} // namespace

QString
regexError(const QString& pattern, const QString& flags)
{
  const QRegularExpression regex = compiledRegex(pattern, flags);
  return regex.isValid() ? QString() : regex.errorString();
}

QByteArray
regexMatches(const QString& text,
             const QString& pattern,
             const QString& flags,
             int from,
             int to,
             int limit)
{
  QList<qint32> found;
  // The numbers as they are in memory, for QML's Int32Array.
  const auto bytes = [&found] {
    return QByteArray(reinterpret_cast<const char*>(found.constData()), found.size() * qsizetype(sizeof(qint32)));
  };
  const bool perLine = flags.contains(QLatin1Char('l'));
  const QRegularExpression regex = compiledRegex(pattern, flags);
  if (!regex.isValid())
    return bytes();
  const int groups = regex.captureCount() + 1;
  found.append(2 * groups);
  if (!isUtf16(text))
    return bytes();
  qsizetype at = characterStart(text, qMax(0, from));
  for (int n = 0; n < limit && at <= text.size(); n++) {
    const QRegularExpressionMatch match = regex.matchView(text, at, QRegularExpression::NormalMatch, unchecked);
    if (!match.hasMatch() || match.capturedStart() > to)
      break;
    for (int group = 0; group < groups; group++) {
      found.append(qint32(match.capturedStart(group)));
      found.append(qint32(match.capturedEnd(group)));
    }
    at = afterMatch(text, match);
    if (perLine) {
      const qsizetype lineEnd = text.indexOf(QLatin1Char('\n'), match.capturedStart());
      if (lineEnd < 0)
        break;
      at = qMax(at, lineEnd + 1);
    }
  }
  return bytes();
}

QList<int>
regexBefore(const QString& text, const QString& pattern, const QString& flags, int at)
{
  const QRegularExpression regex = compiledRegex(pattern, flags);
  int before = -1;
  int last = -1;
  if (!regex.isValid() || !isUtf16(text))
    return { before, last };
  for (qsizetype from = 0; from <= text.size();) {
    const QRegularExpressionMatch match = regex.matchView(text, from, QRegularExpression::NormalMatch, unchecked);
    if (!match.hasMatch())
      break;
    const int start = int(match.capturedStart());
    if (start >= at && before >= 0)
      break;
    last = start;
    if (start < at)
      before = start;
    from = afterMatch(text, match);
  }
  return { before, last };
}

QStringList
regexGroupNames(const QString& pattern, const QString& flags)
{
  const QRegularExpression regex = compiledRegex(pattern, flags);
  return regex.isValid() ? regex.namedCaptureGroups() : QStringList();
}
