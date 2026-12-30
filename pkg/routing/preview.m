#import <AppKit/AppKit.h>

// Rune declares nodeId on its internal UiA11yElement in ui/mac/a11y_mac.m.
// Leave AXPress (Open) to Rune. Preview is an independent action on the
// existing element, never another focus stop or a retained Blood callback.
@protocol CGMLinkView <NSObject>
@property(nonatomic, readonly) uint64_t shellHandle;
@end

@protocol CGMLinkNode <NSObject>
@property(nonatomic, readonly) uint64_t nodeId;
@end

extern NSWindow *cgm_route_private_window(uint64_t handle, uint64_t generation);

static uint64_t windowHandle, windowGeneration, ownerEditor, issued, requested;
static NSMapTable<NSNumber *, NSAccessibilityElement *> *mounted;

static void revokeLinkActions(void) {
    issued++;
    requested = 0;
    for (NSAccessibilityElement *node in mounted.objectEnumerator)
        node.accessibilityCustomActions = nil;
    [mounted removeAllObjects];
}

static void expose(NSArray *children, NSMutableDictionary *visible) {
    for (NSAccessibilityElement<CGMLinkNode> *node in children) {
        if (![node respondsToSelector:@selector(nodeId)]) continue;
        NSNumber *key = @(node.nodeId);
        if (visible[key] && node.isAccessibilityEnabled) visible[key] = node;
        expose(node.accessibilityChildren, visible);
    }
}

static uint64_t updateLinkActions(uint64_t handle, uint64_t generation, uint64_t editor,
                                  const uint64_t *ids, uint64_t count) {
    if (![NSThread isMainThread]) return 0;
    NSWindow *window = count ? cgm_route_private_window(handle, generation) : nil;
    if (!window) {
        revokeLinkActions();
        return 0;
    }
    if (!mounted) mounted = [NSMapTable strongToWeakObjectsMapTable];
    if (windowHandle != handle || windowGeneration != generation || ownerEditor != editor) {
        revokeLinkActions();
        windowHandle = handle;
        windowGeneration = generation;
        ownerEditor = editor;
    }
    NSMutableDictionary *visible = [NSMutableDictionary dictionaryWithCapacity:count];
    for (uint64_t i = 0; i < count; i++) visible[@(ids[i])] = NSNull.null;
    // Rune's Metal view owns the AX tree. The content view also contains
    // sibling backdrop views whose accessibility hierarchy is unrelated.
    for (NSView<CGMLinkView> *view in window.contentView.subviews) {
        if ([view respondsToSelector:@selector(shellHandle)] && view.shellHandle == handle)
            expose(view.accessibilityChildren, visible);
    }
    for (NSNumber *key in mounted.keyEnumerator.allObjects) {
        NSAccessibilityElement *element = [mounted objectForKey:key];
        if (element != visible[key]) {
            element.accessibilityCustomActions = nil;
            [mounted removeObjectForKey:key];
            if (requested == key.unsignedLongLongValue) requested = 0;
        }
    }
    uint64_t ticket = issued;
    for (NSNumber *key in visible) {
        if (visible[key] == NSNull.null || [mounted objectForKey:key]) continue;
        NSAccessibilityElement *node = visible[key];
        [mounted setObject:node forKey:key];
        __weak NSAccessibilityElement *weakNode = node;
        __block __weak NSAccessibilityCustomAction *sender;
        NSAccessibilityCustomAction *action = [[NSAccessibilityCustomAction alloc]
            initWithName:@"Preview" handler:^BOOL(void) {
                if (![NSThread isMainThread] || issued != ticket ||
                    !cgm_route_private_window(handle, generation)) return NO;
                NSAccessibilityElement *current = weakNode;
                if (!current.isAccessibilityEnabled || current != [mounted objectForKey:key] ||
                    ![current.accessibilityCustomActions containsObject:sender]) return NO;
                requested = key.unsignedLongLongValue;
                return YES;
            }];
        sender = action;
        node.accessibilityCustomActions = @[action];
    }
    uint64_t result = requested;
    requested = 0;
    return result;
}

uint64_t cgm_route_link_actions(uint64_t handle, uint64_t generation, uint64_t editor,
                                const uint64_t *ids, uint64_t count) {
    @autoreleasepool {
        return updateLinkActions(handle, generation, editor, ids, count);
    }
}
