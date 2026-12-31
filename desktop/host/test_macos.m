// Standalone AppKit adapter check. Uses a unique private pasteboard, no
// physical input events and no system clipboard.
#import "macos.m"
#import <assert.h>

static NSWindow *testWindow;
void *blood_mac_nswindow(uint64_t host) {
    return host == 42 ? (__bridge void *)testWindow : NULL;
}

@interface TestDrag : NSObject
@property(nonatomic, strong) NSPasteboard *draggingPasteboard;
@property(nonatomic) NSPoint draggingLocation;
@end
@implementation TestDrag
@end

int main(void) {
    @autoreleasepool {
        [NSApplication sharedApplication];
        testWindow = [[NSWindow alloc] initWithContentRect:NSMakeRect(0,0,520,380)
                         styleMask:NSWindowStyleMaskTitled backing:NSBackingStoreBuffered defer:NO];
        testWindow.contentView = [[NSView alloc] initWithFrame:NSMakeRect(0,0,520,380)];
        NSView *body = [[NSView alloc] initWithFrame:testWindow.contentView.bounds];
        [testWindow.contentView addSubview:body];
        assert(measure_ui_attach(0) == 0);
        assert(measure_ui_attach(42) == 1);
        assert(body.superview == testWindow.contentView);
        TestDrag *test = [TestDrag new];
        test.draggingLocation = NSMakePoint(10,300);
        test.draggingPasteboard = [NSPasteboard pasteboardWithUniqueName];
        NSArray *files = @[[NSURL fileURLWithPath:@"/tmp/Trasa A.csv"], [NSURL fileURLWithPath:@"/tmp/Územie.sqc"]];
        assert([test.draggingPasteboard writeObjects:files]);
        assert([testWindow.contentView performDragOperation:(id<NSDraggingInfo>)test]);
        [test.draggingPasteboard releaseGlobally];
        float x = 0, y = 0;
        uint8_t bytes[128];
        uint64_t n = measure_ui_paths(42, &x, &y, NULL, 0);
        assert(n > 0 && n <= sizeof(bytes));
        assert(measure_ui_paths(42, &x, &y, bytes, sizeof(bytes)) == n);
        assert(bytes[n-1] == 0);
        size_t at = 0;
        for (NSURL *url in files) {
            assert(at < n);
            NSString *path = [NSString stringWithUTF8String:(const char *)bytes + at];
            // Filesystem representation may decompose accented characters.
            assert([url.path compare:path] == NSOrderedSame);
            at += strlen((const char *)bytes + at) + 1;
        }
        assert(at == n);
        assert(x == 10 && y == 80);
        assert(measure_ui_paths(42, &x, &y, NULL, 0) == 0);
        assert(!measure_ui_open_pdf((const uint8_t *)"https://a.org/a.pdf",19));
        assert(!measure_ui_open_pdf((const uint8_t *)"/tmp/test.app",13));
        measure_ui_clear();
    }
    return 0;
}
