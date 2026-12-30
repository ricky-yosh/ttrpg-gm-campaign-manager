// CoreText draws plain UTF-8 into a caller-owned coverage mask. No links,
// markup, files, external assets or campaign data cross this ABI.
#include <stdint.h>
#include <stddef.h>

#ifdef __APPLE__
#include <CoreFoundation/CoreFoundation.h>
#include <CoreGraphics/CoreGraphics.h>
#include <CoreText/CoreText.h>

static int complete(CTFrameRef frame, CFIndex length) {
    CFRange range = CTFrameGetVisibleStringRange(frame);
    if (range.location != 0 || range.length != length) return 0;
    CFArrayRef lines = CTFrameGetLines(frame);
    for (CFIndex i = 0; i < CFArrayGetCount(lines); i++) {
        CFArrayRef runs = CTLineGetGlyphRuns(CFArrayGetValueAtIndex(lines, i));
        for (CFIndex j = 0; j < CFArrayGetCount(runs); j++) {
            CTRunRef run = CFArrayGetValueAtIndex(runs, j);
            CTFontRef font = CFDictionaryGetValue(CTRunGetAttributes(run), kCTFontAttributeName);
            if (!font) return 0;
            CFStringRef name = CTFontCopyPostScriptName(font);
            if (!name) return 0;
            int missing = CFStringFind(name, CFSTR("LastResort"), kCFCompareCaseInsensitive).location != kCFNotFound;
            CFRelease(name);
            if (missing) return 0;
        }
    }
    return 1;
}
#endif

int32_t cgm_artwork_mask(const uint8_t *text, size_t len, uint64_t width,
                         uint64_t height, int32_t caption, uint8_t *mask, size_t count) {
#ifdef __APPLE__
    if (len > 4096 || width < 96 || width > 4096 || height < 96 || height > 4096 ||
        count != width * height) return 0;
    CFStringRef string = CFStringCreateWithBytes(NULL, text, (CFIndex)len, kCFStringEncodingUTF8, false);
    CTFontRef font = caption ? CTFontCreateWithName(CFSTR("Georgia-Bold"), 34, NULL)
                             : CTFontCreateUIFontForLanguage(kCTFontUIFontSystem, 30, NULL);
    const void *keys[] = {kCTFontAttributeName, kCTForegroundColorFromContextAttributeName};
    const void *values[] = {font, kCFBooleanTrue};
    CFDictionaryRef attrs = font ? CFDictionaryCreate(NULL, keys, values, 2,
        &kCFTypeDictionaryKeyCallBacks, &kCFTypeDictionaryValueCallBacks) : NULL;
    CFAttributedStringRef plain = string && attrs ? CFAttributedStringCreate(NULL, string, attrs) : NULL;
    CTFramesetterRef setter = plain ? CTFramesetterCreateWithAttributedString(plain) : NULL;
    CGPathRef bounds = CGPathCreateWithRect(CGRectMake(48, 48, width - 96, height - 96), NULL);
    CTFrameRef frame = setter && bounds ?
        CTFramesetterCreateFrame(setter, CFRangeMake(0, 0), bounds, NULL) : NULL;
    CGColorSpaceRef gray = CGColorSpaceCreateDeviceGray();
    CGContextRef ctx = gray ? CGBitmapContextCreate(mask, width, height, 8, width, gray, kCGImageAlphaNone) : NULL;
    int32_t ok = ctx && frame && complete(frame, CFStringGetLength(string));
    if (ok && caption && CFArrayGetCount(CTFrameGetLines(frame)) != 1) ok = 0;
    if (ok) {
        CGContextSetGrayFillColor(ctx, 1, 1);
        CTFrameDraw(frame, ctx);
        CGContextFlush(ctx);
    }
    if (ctx) CGContextRelease(ctx);
    if (gray) CGColorSpaceRelease(gray);
    if (frame) CFRelease(frame);
    if (bounds) CGPathRelease(bounds);
    if (setter) CFRelease(setter);
    if (plain) CFRelease(plain);
    if (attrs) CFRelease(attrs);
    if (font) CFRelease(font);
    if (string) CFRelease(string);
    return ok;
#else
    (void)text; (void)len; (void)width; (void)height; (void)caption; (void)mask; (void)count;
    return -1;
#endif
}
