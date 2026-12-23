#import <AppKit/AppKit.h>
#import <Carbon/Carbon.h>

// Blood's window host owns NSApp.delegate. Receive only the Finder open
// document event, without replacing the UI event loop or retaining Blood data.
@interface CampaignDocuments : NSObject
@property(nonatomic, copy) NSData *pending;
@end

@implementation CampaignDocuments
- (void)install:(NSNotification *)note {
    (void)note;
    [NSAppleEventManager.sharedAppleEventManager setEventHandler:self
        andSelector:@selector(open:reply:) forEventClass:kCoreEventClass andEventID:kAEOpenDocuments];
}

- (void)open:(NSAppleEventDescriptor *)event reply:(NSAppleEventDescriptor *)reply {
    NSAppleEventDescriptor *items = [event paramDescriptorForKeyword:keyDirectObject];
    NSURL *url = items.numberOfItems == 1 ? [items descriptorAtIndex:1].fileURLValue : nil;
    if (self.pending || !url.isFileURL || (url.host.length && ![url.host isEqualToString:@"localhost"])) {
        if (!self.pending) self.pending = NSData.data;
        [reply setParamDescriptor:[NSAppleEventDescriptor descriptorWithInt32:errAEEventNotHandled]
                       forKeyword:keyErrorNumber];
        return;
    }
    self.pending = [url.path dataUsingEncoding:NSUTF8StringEncoding] ?: NSData.data;
}
@end

static CampaignDocuments *documents;

void cgm_finder_start(void) {
    @autoreleasepool {
        documents = [CampaignDocuments new];
        [NSNotificationCenter.defaultCenter addObserver:documents selector:@selector(install:)
             name:NSApplicationWillFinishLaunchingNotification object:nil];
    }
}

int32_t cgm_finder_take(uint8_t *out, uint64_t capacity) {
    @autoreleasepool {
        NSData *path = documents.pending;
        if (!path) return 0;
        documents.pending = nil;
        if (!path.length || path.length > capacity || path.length > INT32_MAX) return -1;
        [path getBytes:out length:path.length];
        return (int32_t)path.length;
    }
}
