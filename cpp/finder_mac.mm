// "Open in Koil", the service packaging/macos/Info.plist declares (see
// watchFinderService in native.h). macOS shows it in Finder for what's
// selected, in its right-click menu and the Services menu, and handles its
// shortcut, launching Koil if it isn't running; the files come on the
// pasteboard. And what Finder says is available on a volume
// (importantCapacity), which only Foundation tells, the apps its Open
// With lists (appsToOpen), which only AppKit does, mounting a share as
// its Connect to Server does (mountShare), which only NetFS does, the files
// copied to the clipboard (clipboardFiles), which Qt can miss, and the
// preview pane's thumbnails (makeThumbnail), which only Quick Look makes,
// as its panel shows a file (quickLook, Space P), and what macOS knows of
// a sound or an app (fileProperties). And the dot in a window's close
// button (setUnsaved).

#include "native.h"
#include "koil/src/ffi.cxx.h"

#include <QtCore/QHash>
#include <QtCore/QJsonArray>
#include <QtCore/QJsonDocument>
#include <QtCore/QJsonObject>
#include <QtCore/QPointer>
#include <QtCore/QSize>
#include <QtCore/QStringList>
#include <QtGui/QColorSpace>
#include <QtGui/QGuiApplication>
#include <QtGui/QImage>
#include <QtGui/QWindow>

#include <cmath>

#import <AVFoundation/AVFoundation.h>
#import <AppKit/AppKit.h>
#import <AudioToolbox/AudioToolbox.h>
#import <NetFS/NetFS.h>
#import <Quartz/Quartz.h>
#import <objc/runtime.h>
#import <QuickLookThumbnailing/QuickLookThumbnailing.h>
#import <UniformTypeIdentifiers/UniformTypeIdentifiers.h>

namespace {

// The Document that opens the folder: that of the window the user was in
// last (see watchFinderService), none while it's gone.
QPointer<QObject> document;

// A key equivalent as macOS keeps a service's ("@$e": its modifiers, then
// the key), as it shows one: ⇧⌘E.
QString
shortcutLabel(NSString* keyEquivalent)
{
  const QString text = QString::fromNSString(keyEquivalent);
  qsizetype keyStart = 0;
  while (keyStart < text.size() && QStringView(u"^~$@").contains(text[keyStart]))
    ++keyStart;
  if (keyStart == text.size())
    return {};
  const QStringView modifiers = QStringView(text).first(keyStart);
  QString label;
  if (modifiers.contains(u'^'))
    label += QStringLiteral("⌃");
  if (modifiers.contains(u'~'))
    label += QStringLiteral("⌥");
  if (modifiers.contains(u'$'))
    label += QStringLiteral("⇧");
  if (modifiers.contains(u'@'))
    label += QStringLiteral("⌘");
  const QString key = text.sliced(keyStart);
  // AppKit's function keys and arrows, in the Private Use Area.
  const char16_t c = key.size() == 1 ? key.front().unicode() : 0;
  if (c >= NSF1FunctionKey && c <= NSF35FunctionKey)
    return label + u'F' + QString::number(c - NSF1FunctionKey + 1);
  static const QHash<char16_t, QString> arrows = {
    { NSUpArrowFunctionKey, QStringLiteral("↑") },
    { NSDownArrowFunctionKey, QStringLiteral("↓") },
    { NSLeftArrowFunctionKey, QStringLiteral("←") },
    { NSRightArrowFunctionKey, QStringLiteral("→") },
  };
  return label + arrows.value(c, key.toUpper());
}

// Keeps an Objective-C object (no ARC here) while a copy of it is kept,
// so a C++ lambda can hold one.
class Retained
{
public:
  explicit Retained(id object)
    : object([object retain])
  {
  }
  Retained(const Retained& other)
    : object([other.object retain])
  {
  }
  Retained& operator=(const Retained&) = delete;
  ~Retained() { [object release]; }

  id object;
};

// `cgImage` as a QImage, its colors as sRGB's (an iPhone's photo is
// Display P3's), which is what Qt Quick draws in: drawn into the QImage's
// pixels, as Qt's own conversion does.
QImage
imageOf(CGImageRef cgImage)
{
  if (!cgImage)
    return {};
  QImage image(int(CGImageGetWidth(cgImage)), int(CGImageGetHeight(cgImage)), QImage::Format_ARGB32_Premultiplied);
  if (image.isNull())
    return {};
  image.fill(Qt::transparent);
  CGColorSpaceRef sRgb = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
  CGContextRef context = CGBitmapContextCreate(image.bits(),
                                               image.width(),
                                               image.height(),
                                               8,
                                               image.bytesPerLine(),
                                               sRgb,
                                               kCGImageAlphaPremultipliedFirst | kCGBitmapByteOrder32Host);
  CGColorSpaceRelease(sRgb);
  if (!context)
    return {};
  CGContextDrawImage(context, CGRectMake(0, 0, image.width(), image.height()), cgImage);
  CGContextRelease(context);
  image.setColorSpace(QColorSpace::SRgb);
  return image;
}

// The URL of the file at `path`, or of what it links to, as the preview
// pane shows that: of a link itself (/Applications/Safari.app is one),
// Quick Look's icon is some document's, and its type an alias.
NSURL*
followed(const QString& path)
{
  return [NSURL fileURLWithPath:path.toNSString()].URLByResolvingSymlinksInPath;
}

// The text `dictionary` has for `key`, on one line, or empty.
QString
textOf(NSDictionary* dictionary, NSString* key)
{
  const id value = dictionary[key];
  return [value isKindOfClass:NSString.class] ? QString::fromNSString(value).simplified() : QString();
}

// Adds to `found` (see fileProperties) what the sound at `url` says of
// itself.
void
addSound(NSURL* url, QJsonObject& found)
{
  found[QStringLiteral("sound")] = true;
  // Quick Look's thumbnail is its cover, or a note if it has none. It
  // finds one where AVFoundation does (not a FLAC's).
  AVURLAsset* asset = [AVURLAsset URLAssetWithURL:url options:nil];
  NSArray* covers = [AVMetadataItem metadataItemsFromArray:asset.commonMetadata
                                                   withKey:AVMetadataCommonKeyArtwork
                                                  keySpace:AVMetadataKeySpaceCommon];
  found[QStringLiteral("cover")] = covers.count > 0;

  // AudioToolbox has the tags of more of them (a FLAC's, an Ogg's).
  AudioFileID file = nullptr;
  if (AudioFileOpenURL((__bridge CFURLRef)url, kAudioFileReadPermission, 0, &file) != noErr)
    return;
  const auto read = [file](AudioFilePropertyID property, auto& value) {
    UInt32 size = sizeof(value);
    return AudioFileGetProperty(file, property, &size, &value) == noErr;
  };
  CFDictionaryRef tags = nullptr;
  if (read(kAudioFilePropertyInfoDictionary, tags) && tags) {
    NSDictionary* dictionary = (__bridge NSDictionary*)tags;
    found[QStringLiteral("title")] = textOf(dictionary, @kAFInfoDictionary_Title);
    found[QStringLiteral("artist")] = textOf(dictionary, @kAFInfoDictionary_Artist);
    found[QStringLiteral("album")] = textOf(dictionary, @kAFInfoDictionary_Album);
    CFRelease(tags);
  }
  // Its length, in seconds. An MP3 or a raw AAC may not say it, and
  // AudioToolbox guesses it by the first packets (61 s of 77), where
  // AVFoundation comes close; of an Ogg it's AVFoundation that's wrong.
  Float64 length = 0;
  AudioFileTypeID type = 0;
  read(kAudioFilePropertyEstimatedDuration, length);
  if (read(kAudioFilePropertyFileFormat, type) && (type == kAudioFileMP3Type || type == kAudioFileAAC_ADTSType))
    length = CMTimeGetSeconds(asset.duration);
  // Not a number if it isn't known, which JSON has none for.
  UInt64 bytes = 0;
  if (std::isfinite(length) && length > 0) {
    found[QStringLiteral("duration")] = length * 1000;
    if (read(kAudioFilePropertyAudioDataByteCount, bytes))
      found[QStringLiteral("bitrate")] = double(bytes) * 8 / length;
  }
  AudioFileClose(file);
}

// Adds to `found` (see fileProperties) what the app at `url` says of
// itself, as Finder's Get Info shows it. Nothing for a folder that's only
// called one (`x.app`), which has no Info.plist.
void
addApp(NSURL* url, QJsonObject& found)
{
  // Not NSBundle's, which keeps what it read, so an app that was updated
  // would have its old version until Koil quits.
  CFDictionaryRef info = CFBundleCopyInfoDictionaryForURL((__bridge CFURLRef)url);
  if (!info)
    return;
  NSDictionary* dictionary = (__bridge NSDictionary*)info;
  if (dictionary.count > 0) {
    found[QStringLiteral("app")] = true;
    const QString version = textOf(dictionary, @"CFBundleShortVersionString");
    found[QStringLiteral("version")] = version.isEmpty() ? textOf(dictionary, @"CFBundleVersion") : version;
    found[QStringLiteral("copyright")] = textOf(dictionary, @"NSHumanReadableCopyright");
  }
  CFRelease(info);
}

} // namespace

// Gets the service's requests (NSMessage in Info.plist).
@interface KoilServiceProvider : NSObject
- (void)openFolder:(NSPasteboard*)pasteboard userData:(NSString*)userData error:(NSString**)error;
@end

@implementation KoilServiceProvider
// Brings Koil to the front, as macOS doesn't for a service that gives
// nothing back, and has the Document open the first file, as a drop of
// several opens the first: a folder, or else the folder it's in. An app
// (or another package) is a folder, but Finder shows it as a file, and
// opens it rather than going into it.
- (void)openFolder:(NSPasteboard*)pasteboard userData:(NSString*)userData error:(NSString**)error
{
  NSArray<NSURL*>* urls = [pasteboard readObjectsForClasses:@[ NSURL.class ]
                                                    options:@{ NSPasteboardURLReadingFileURLsOnlyKey : @YES }];
  NSURL* url = urls.firstObject.filePathURL;
  if (!url.path) {
    *error = @"Open in Koil got nothing to open";
    return;
  }
  if (!document)
    return;
  // A link to a folder is one, as the listing shows it.
  NSURL* target = url.URLByResolvingSymlinksInPath;
  NSNumber* isDir = nil;
  NSNumber* isPackage = nil;
  [target getResourceValue:&isDir forKey:NSURLIsDirectoryKey error:nil];
  [target getResourceValue:&isPackage forKey:NSURLIsPackageKey error:nil];
  const bool file = !isDir.boolValue || isPackage.boolValue;
  if (@available(macOS 14, *)) {
    [NSApp activate];
  } else {
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wdeprecated-declarations"
    [NSApp activateIgnoringOtherApps:YES];
#pragma clang diagnostic pop
  }
  folderRequested(document, QString::fromNSString(url.path), file);
}
@end

void
watchFinderService(QObject* folderDocument)
{
  document = folderDocument;
  // Before Koil finishes launching, so a request that launched it comes.
  static KoilServiceProvider* provider = [[KoilServiceProvider alloc] init];
  NSApp.servicesProvider = provider;
}

QString
finderServiceShortcut()
{
  NSBundle* bundle = NSBundle.mainBundle;
  NSDictionary* service = [bundle.infoDictionary[@"NSServices"] firstObject];
  if (!bundle.bundleIdentifier || ![service isKindOfClass:NSDictionary.class])
    return {};
  // Info.plist's NSKeyEquivalent ("J": ⌘ and the key, with ⇧ if it's
  // uppercase; or modifiers and a key, "^$K", as pbs keeps them), unless
  // the user changed it in System Settings, which keeps it in pbs's
  // preferences, with whether the service is on.
  NSString* key = service[@"NSKeyEquivalent"][@"default"];
  if (key.length == 1)
    key = [key.lowercaseString isEqualToString:key] ? [@"@" stringByAppendingString:key]
                                                     : [@"@$" stringByAppendingString:key.lowercaseString];
  CFPreferencesAppSynchronize(CFSTR("pbs"));
  NSDictionary* status = CFBridgingRelease(CFPreferencesCopyAppValue(CFSTR("NSServicesStatus"), CFSTR("pbs")));
  NSString* name = [NSString stringWithFormat:@"%@ - %@ - %@",
                                              bundle.bundleIdentifier,
                                              service[@"NSMenuItem"][@"default"],
                                              service[@"NSMessage"]];
  NSDictionary* changed = [status isKindOfClass:NSDictionary.class] ? status[name] : nil;
  if ([changed isKindOfClass:NSDictionary.class]) {
    NSNumber* on = changed[@"enabled_services_menu"];
    if ([on isKindOfClass:NSNumber.class] && !on.boolValue)
      return {};
    if ([changed[@"key_equivalent"] isKindOfClass:NSString.class])
      key = changed[@"key_equivalent"];
  }
  return [key isKindOfClass:NSString.class] ? shortcutLabel(key) : QString();
}

std::int64_t
importantCapacity(const QString& path)
{
  // Its objects are autoreleased (no ARC here), and K may ask before the
  // event loop drains a pool.
  @autoreleasepool {
    NSURL* url = [NSURL fileURLWithPath:path.toNSString() isDirectory:YES];
    NSNumber* bytes = nil;
    if (![url getResourceValue:&bytes forKey:NSURLVolumeAvailableCapacityForImportantUsageKey error:nil]
        || ![bytes isKindOfClass:NSNumber.class])
      return -1;
    return bytes.longLongValue;
  }
}

QString
appsToOpen(const QString& path)
{
  @autoreleasepool {
    NSURL* url = [NSURL fileURLWithPath:path.toNSString()];
    NSWorkspace* workspace = NSWorkspace.sharedWorkspace;
    // Launch Services' order, the default first.
    NSArray<NSURL*>* urls = @[];
    if (@available(macOS 12, *))
      urls = [workspace URLsForApplicationsToOpenURL:url];
    NSString* standard = [workspace URLForApplicationToOpenURL:url].path;
    if (standard && ![[urls valueForKey:@"path"] containsObject:standard])
      urls = [@[ [NSURL fileURLWithPath:standard] ] arrayByAddingObjectsFromArray:urls];
    QJsonArray apps;
    for (NSURL* app in urls) {
      if (!app.path)
        continue;
      // As Finder shows it: localized, and with .app only if Finder shows
      // every extension, which a list of apps needn't.
      NSString* name = [NSFileManager.defaultManager displayNameAtPath:app.path];
      if ([name.pathExtension caseInsensitiveCompare:@"app"] == NSOrderedSame)
        name = name.stringByDeletingPathExtension;
      apps.append(QJsonObject{
        { QStringLiteral("name"), QString::fromNSString(name) },
        { QStringLiteral("path"), QString::fromNSString(app.path) },
        { QStringLiteral("default"), bool(standard && [app.path isEqualToString:standard]) },
      });
    }
    return QString::fromUtf8(QJsonDocument(apps).toJson(QJsonDocument::Compact));
  }
}

int
mountShare(const QString& url, QString& mounted)
{
  // On a thread of its own, which has no pool.
  @autoreleasepool {
    NSURL* share = [NSURL URLWithString:url.toNSString()];
    if (!share)
      return EINVAL;
    CFArrayRef mounts = nullptr;
    // With the user's name and password from the keychain, or else asked
    // for in macOS's own dialog (NetAuthAgent's), and the share mounted in
    // /Volumes, as Finder does.
    const int error = NetFSMountURLSync((__bridge CFURLRef)share, nullptr, nullptr, nullptr, nullptr, nullptr, &mounts);
    if (mounts) {
      NSArray* paths = (__bridge NSArray*)mounts;
      if (paths.count && [paths[0] isKindOfClass:NSString.class])
        mounted = QString::fromNSString(paths[0]);
      CFRelease(mounts);
    }
    return error == 0 && mounted.isEmpty() ? ENOENT : error;
  }
}

std::function<void()>
makeThumbnail(const QString& path, const QSize& size, bool icon, std::function<void(const QImage&)> done)
{
  @autoreleasepool {
    NSURL* url = followed(path);
    // In pixels, so a scale of 1. A thumbnail alone, not the file's icon,
    // which Quick Look gives a file it has none for (a folder): the pane
    // asks for that apart (`icon`), to show it with what's known of the
    // file.
    QLThumbnailGenerationRequest* request =
      [[QLThumbnailGenerationRequest alloc] initWithFileAtURL:url
                                                         size:CGSizeMake(size.width(), size.height())
                                                        scale:1
                                          representationTypes:icon ? QLThumbnailGenerationRequestRepresentationTypeIcon
                                                                   : QLThumbnailGenerationRequestRepresentationTypeThumbnail];
    const Retained kept(request);
    [request release];
    // On a queue of Quick Look's. Its extensions make it in processes of
    // their own, so a file that breaks one doesn't break Koil, and it keeps
    // what it made, so going back to a file shows it at once.
    [QLThumbnailGenerator.sharedGenerator
      generateBestRepresentationForRequest:request
                         completionHandler:^(QLThumbnailRepresentation* thumbnail, NSError* error) {
                           (void)error;
                           @autoreleasepool {
                             done(imageOf(thumbnail.CGImage));
                           }
                         }];
    return [kept] { [QLThumbnailGenerator.sharedGenerator cancelRequest:kept.object]; };
  }
}

QString
fileProperties(const QString& path)
{
  // On a thread of its own, which has no pool.
  @autoreleasepool {
    NSURL* url = followed(path);
    QJsonObject found;
    // As Finder's Kind column: "Unix Executable File".
    NSString* kind = nil;
    if ([url getResourceValue:&kind forKey:NSURLLocalizedTypeDescriptionKey error:nil]
        && [kind isKindOfClass:NSString.class])
      found[QStringLiteral("kind")] = QString::fromNSString(kind);
    UTType* type = nil;
    if ([url getResourceValue:&type forKey:NSURLContentTypeKey error:nil] && [type isKindOfClass:UTType.class]) {
      if ([type conformsToType:UTTypeAudio])
        addSound(url, found);
      else if ([type conformsToType:UTTypeApplicationBundle])
        addApp(url, found);
    }
    return QString::fromUtf8(QJsonDocument(found).toJson(QJsonDocument::Compact));
  }
}

// Quick Look's panel's data source and delegate (see quickLook): what it
// shows, and whether Koil wants to show it, which NSApplication's
// category below tells the panel, as the panel asks the responder chain
// for an object to control it.
@interface KoilQuickLook : NSObject <QLPreviewPanelDataSource, QLPreviewPanelDelegate>
{
@public
  NSArray<NSURL*>* items;
  BOOL wanted;
}
@end

@implementation KoilQuickLook
- (NSInteger)numberOfPreviewItemsInPreviewPanel:(QLPreviewPanel*)panel
{
  return NSInteger(items.count);
}

- (id<QLPreviewItem>)previewPanel:(QLPreviewPanel*)panel previewItemAtIndex:(NSInteger)index
{
  return index >= 0 && NSUInteger(index) < items.count ? items[NSUInteger(index)] : nil;
}

// A key the panel doesn't take itself (it takes Esc and Space, which close
// it, and the arrows), once it has the keys (it was clicked): Koil's window
// takes them back, with this one, so `j` moves the cursor on, as in Koil.
- (BOOL)previewPanel:(QLPreviewPanel*)panel handleEvent:(NSEvent*)event
{
  NSWindow* window = NSApp.mainWindow;
  if (event.type != NSEventTypeKeyDown || !window || window == panel)
    return NO;
  [window makeKeyWindow];
  [window sendEvent:event];
  return YES;
}
@end

namespace {

// The panel's one controller, for every window of Koil's.
KoilQuickLook*
quickLooker()
{
  static KoilQuickLook* looker = [[KoilQuickLook alloc] init];
  return looker;
}

// Has the windows of `window`'s class (Qt's, QNSWindow) answer the panel,
// which asks the key window's responder chain for an object to control
// it (the view with the keys, its superviews, then the window): Koil
// controls it while it wants to show something (quickLook), and gives it
// its items. Added to Qt's class as it runs, as Koil makes none of its
// own; once.
void
controlQuickLookFrom(NSWindow* window)
{
  Class windows = window.class;
  if (!windows || class_respondsToSelector(windows, @selector(acceptsPreviewPanelControl:)))
    return;
  const std::string accepts = std::string(@encode(BOOL)) + "@:@";
  class_addMethod(windows,
                  @selector(acceptsPreviewPanelControl:),
                  imp_implementationWithBlock(^BOOL(id, QLPreviewPanel*) {
                    return quickLooker()->wanted;
                  }),
                  accepts.c_str());
  class_addMethod(windows,
                  @selector(beginPreviewPanelControl:),
                  imp_implementationWithBlock(^(id, QLPreviewPanel* panel) {
                    panel.dataSource = quickLooker();
                    panel.delegate = quickLooker();
                  }),
                  "v@:@");
  class_addMethod(windows,
                  @selector(endPreviewPanelControl:),
                  imp_implementationWithBlock(^(id, QLPreviewPanel* panel) {
                    quickLooker()->wanted = NO;
                    panel.dataSource = nil;
                    panel.delegate = nil;
                  }),
                  "v@:@");
}

// Gives the keys back to Koil's window whenever the panel takes them by
// itself, as it does as it shows (after quickLook returns, as it's drawn),
// not for a click on it: then it keeps them (to scroll a PDF with the
// arrows), and the keys it doesn't take go back (see
// previewPanel:handleEvent:). Once.
void
keepKeysFrom(QLPreviewPanel* panel)
{
  static bool watching = false;
  if (watching)
    return;
  watching = true;
  [NSNotificationCenter.defaultCenter
    addObserverForName:NSWindowDidBecomeKeyNotification
                object:panel
                 queue:nil
            usingBlock:^(NSNotification*) {
              NSEvent* event = NSApp.currentEvent;
              const bool clicked = event.window == panel
                                   && (event.type == NSEventTypeLeftMouseDown || event.type == NSEventTypeRightMouseDown
                                       || event.type == NSEventTypeOtherMouseDown);
              NSWindow* koil = NSApp.mainWindow;
              if (!clicked && koil && koil != panel && quickLookShown())
                [koil makeKeyWindow];
            }];
}

} // namespace

bool
quickLook(const QString& path)
{
  @autoreleasepool {
    KoilQuickLook* looker = quickLooker();
    NSArray<NSURL*>* items = @[ [NSURL fileURLWithPath:path.toNSString()] ];
    [looker->items release];
    looker->items = [items retain];
    looker->wanted = YES;
    NSWindow* koil = NSApp.keyWindow ?: NSApp.mainWindow;
    // While the panel has the keys, Koil's window is still the main one.
    if ([koil isKindOfClass:QLPreviewPanel.class])
      koil = NSApp.mainWindow;
    controlQuickLookFrom(koil);
    QLPreviewPanel* panel = QLPreviewPanel.sharedPreviewPanel;
    keepKeysFrom(panel);
    if (!panel.isVisible)
      [panel orderFront:nil];
    // It asks for its controller once it's shown.
    [panel updateController];
    if (panel.dataSource != looker) {
      looker->wanted = NO;
      [panel orderOut:nil];
      return false;
    }
    // It takes the keys as it shows, now or as it's drawn: they go back to
    // Koil's window (see keepKeysFrom).
    if (NSApp.keyWindow != koil)
      [koil makeKeyWindow];
    [panel reloadData];
    return true;
  }
}

// Not while it goes away, as it does for a moment after closeQuickLook
// (or its own Esc), which no longer wants it.
bool
quickLookShown()
{
  if (![QLPreviewPanel sharedPreviewPanelExists])
    return false;
  QLPreviewPanel* panel = QLPreviewPanel.sharedPreviewPanel;
  return quickLooker()->wanted && panel.isVisible && panel.dataSource == quickLooker();
}

void
closeQuickLook()
{
  if (!quickLookShown())
    return;
  quickLooker()->wanted = NO;
  [QLPreviewPanel.sharedPreviewPanel orderOut:nil];
}

void
setUnsaved(QObject* window, bool unsaved)
{
  auto* shown = qobject_cast<QWindow*>(window);
  // Only Cocoa's windows have an NSView (not the offscreen platform's).
  if (!shown || QGuiApplication::platformName() != QLatin1String("cocoa"))
    return;
  auto* view = (__bridge NSView*)reinterpret_cast<void*>(shown->winId());
  view.window.documentEdited = unsaved;
}

QStringList
clipboardFiles()
{
  QStringList files;
  for (NSPasteboardItem* item in NSPasteboard.generalPasteboard.pasteboardItems) {
    if (![item.types containsObject:NSPasteboardTypeFileURL])
      continue;
    NSString* text = [item stringForType:NSPasteboardTypeFileURL];
    NSURL* url = text ? [NSURL URLWithString:text] : nil;
    // Finder's says which file by its number, which gives its path, if
    // it's still there.
    NSString* path = url.isFileURL ? url.filePathURL.path : nil;
    files.append(path ? QString::fromNSString(path) : QString());
  }
  return files;
}
