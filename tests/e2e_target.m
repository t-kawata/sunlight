#import <Cocoa/Cocoa.h>
#import <CoreGraphics/CoreGraphics.h>
#include <stdio.h>

static FILE *gLog = NULL;

@interface PatternView : NSView
@end

@implementation PatternView
- (BOOL)acceptsFirstResponder { return YES; }

- (void)drawRect:(NSRect)dirtyRect {
    NSRect bounds = self.bounds;
    [[NSColor colorWithSRGBRed:1.0 green:0.0 blue:1.0 alpha:1.0] setFill];
    NSRectFill(NSMakeRect(0, 0, bounds.size.width / 2.0, bounds.size.height));
    [[NSColor colorWithSRGBRed:0.0 green:1.0 blue:1.0 alpha:1.0] setFill];
    NSRectFill(NSMakeRect(bounds.size.width / 2.0, 0, bounds.size.width / 2.0, bounds.size.height));
}

- (void)mouseDown:(NSEvent *)event {
    NSPoint point = event.locationInWindow;
    if (gLog) {
        fprintf(gLog, "MOUSE_DOWN x=%.1f y=%.1f\n", point.x, point.y);
        fflush(gLog);
    }
    [self.window makeFirstResponder:self];
}

- (void)scrollWheel:(NSEvent *)event {
    if (gLog) {
        fprintf(gLog, "SCROLL dx=%.2f dy=%.2f\n", event.scrollingDeltaX, event.scrollingDeltaY);
        fflush(gLog);
    }
}

- (void)keyDown:(NSEvent *)event {
    if (gLog) {
        fprintf(gLog, "KEY_DOWN code=%u chars=%s\n", event.keyCode,
                [event.charactersIgnoringModifiers UTF8String]);
        fflush(gLog);
    }
}
@end

/// A borderless NSWindow cannot become key by default. Overriding the key and
/// main-window predicates is what makes the E2E key roundtrip meaningful.
@interface KeyableWindow : NSWindow
@end

@implementation KeyableWindow
- (BOOL)canBecomeKeyWindow { return YES; }
- (BOOL)canBecomeMainWindow { return YES; }
@end

int main(int argc, const char *argv[]) {
    if (argc < 3) {
        fprintf(stderr, "Usage: %s <CGDirectDisplayID> <log_path>\n", argv[0]);
        return 1;
    }
    CGDirectDisplayID targetID = (CGDirectDisplayID)strtoul(argv[1], NULL, 10);
    gLog = fopen(argv[2], "w");
    if (!gLog) {
        perror("fopen");
        return 1;
    }

    @autoreleasepool {
        [NSApplication sharedApplication];
        [NSApp setActivationPolicy:NSApplicationActivationPolicyRegular];

        NSScreen *targetScreen = nil;
        for (NSScreen *screen in [NSScreen screens]) {
            NSNumber *number = screen.deviceDescription[@"NSScreenNumber"];
            if (number && number.unsignedIntValue == targetID) {
                targetScreen = screen;
                break;
            }
        }
        if (!targetScreen) {
            fprintf(stderr, "ERROR: no NSScreen for displayID=%u\n", targetID);
            return 2;
        }

        NSRect frame = targetScreen.frame;
        KeyableWindow *window = [[KeyableWindow alloc]
            initWithContentRect:frame
                      styleMask:NSWindowStyleMaskBorderless
                        backing:NSBackingStoreBuffered
                          defer:NO];
        [window setLevel:NSFloatingWindowLevel];
        [window setFrame:frame display:YES];

        PatternView *view = [[PatternView alloc] initWithFrame:NSMakeRect(0, 0, frame.size.width, frame.size.height)];
        [window setContentView:view];
        [window makeKeyAndOrderFront:nil];
        [window makeFirstResponder:view];
        [NSApp activateIgnoringOtherApps:YES];

        fprintf(gLog, "READY displayID=%u frame=%.0fx%.0f\n", targetID, frame.size.width, frame.size.height);
        fflush(gLog);
        [NSApp run];
    }
    return 0;
}
