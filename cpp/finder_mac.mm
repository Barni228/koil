// "Open in Koil", the service packaging/macos/Info.plist declares (see
// watchFinderService in native.h). macOS shows it in Finder for what's
// selected, in its right-click menu and the Services menu, and handles its
// shortcut, launching Koil if it isn't running; the files come on the
// pasteboard. And what Finder says is available on a volume
// (importantCapacity), which only Foundation tells, the apps its Open
// With lists (appsToOpen), which only AppKit does, mounting a share as
// its Connect to Server does (mountShare), which only NetFS does, and the
// preview pane's thumbnails (makeThumbnail), which only Quick Look makes.

#include "native.h"
#include "koil/src/ffi.cxx.h"

#include <QtCore/QHash>
#include <QtCore/QJsonArray>
#include <QtCore/QJsonDocument>
#include <QtCore/QJsonObject>
#include <QtCore/QPointer>
#include <QtCore/QSize>
#include <QtGui/QColorSpace>
#include <QtGui/QImage>

#import <AppKit/AppKit.h>
#import <NetFS/NetFS.h>
#import <QuickLookThumbnailing/QuickLookThumbnailing.h>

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
makeThumbnail(const QString& path, const QSize& size, std::function<void(const QImage&)> done)
{
  @autoreleasepool {
    NSURL* url = [NSURL fileURLWithPath:path.toNSString()];
    // In pixels, so a scale of 1. A thumbnail alone, not the file's icon,
    // which Quick Look gives a file it has none for (a folder): the pane
    // says there's no preview instead.
    QLThumbnailGenerationRequest* request =
      [[QLThumbnailGenerationRequest alloc] initWithFileAtURL:url
                                                         size:CGSizeMake(size.width(), size.height())
                                                        scale:1
                                          representationTypes:QLThumbnailGenerationRequestRepresentationTypeThumbnail];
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
