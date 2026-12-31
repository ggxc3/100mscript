#import <AppKit/AppKit.h>
#import "paths.h"

extern void *blood_mac_nswindow(uint64_t host);

@interface MeasurementContent : NSView
@property(nonatomic) uint64_t host;
@end

@implementation MeasurementContent
- (NSDragOperation)draggingEntered:(id<NSDraggingInfo>)sender {
    return sender.draggingSourceOperationMask & NSDragOperationCopy;
}
- (BOOL)performDragOperation:(id<NSDraggingInfo>)sender {
    NSArray<NSURL *> *urls = [sender.draggingPasteboard readObjectsForClasses:@[[NSURL class]]
                              options:@{NSPasteboardURLReadingFileURLsOnlyKey: @YES}];
    NSMutableData *data = [NSMutableData data];
    for (NSURL *url in urls) {
        const char *path = url.isFileURL ? url.path.UTF8String : NULL;
        if (!path || !path[0]) return NO;
        size_t n = strlen(path) + 1;
        if (n > MAX_PATH_BYTES - data.length) return NO;
        [data appendBytes:path length:n];
    }
    NSPoint pos = [self convertPoint:sender.draggingLocation fromView:nil];
    PathDrop *drop = paths_new(self.host, (float)pos.x, (float)(NSMaxY(self.bounds) - pos.y), data.length);
    if (!drop) return NO;
    memcpy(drop->bytes, data.bytes, data.length);
    paths_send(drop);
    return YES;
}
@end

int32_t measure_ui_attach(uint64_t host) {
    NSWindow *window = (__bridge NSWindow *)blood_mac_nswindow(host);
    NSView *base = window.contentView;
    if (!base) return 0;
    if ([base isKindOfClass:MeasurementContent.class]) return 1;
    // Keep the Metal view, first responder, window delegate and layer order.
    // Only the plain backing container needs the NSDraggingDestination methods.
    if ([base class] != NSView.class) return 0;
    NSResponder *responder = window.firstResponder;
    MeasurementContent *view = [[MeasurementContent alloc] initWithFrame:base.frame];
    view.host = host;
    view.wantsLayer = base.wantsLayer;
    view.autoresizingMask = base.autoresizingMask;
    [view registerForDraggedTypes:@[NSPasteboardTypeFileURL]];
    NSArray<NSView *> *children = base.subviews.copy;
    window.contentView = view;
    for (NSView *child in children) [view addSubview:child];
    if (responder) [window makeFirstResponder:responder];
    return 1;
}

int32_t measure_ui_open_pdf(const uint8_t *data, uint64_t n) {
    if (!n || n > MAX_PATH_BYTES || memchr(data, 0, n)) return 0;
    NSString *path = [[NSString alloc] initWithBytes:data length:n encoding:NSUTF8StringEncoding];
    if (!path.isAbsolutePath || ![path.pathExtension.lowercaseString isEqualToString:@"pdf"]) return 0;
    return [NSWorkspace.sharedWorkspace openURL:[NSURL fileURLWithPath:path]] ? 1 : 0;
}
