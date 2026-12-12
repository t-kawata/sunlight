// Force every key event in the user session to the JIS keyboard type.
//
// The Mac Studio can run headless: with no keyboard connected,
// CGSDefaultKeyboardID() falls back to an ANSI type, so Moonlight's physical
// JIS key positions are translated as US keys (Shift+2 -> '@', the '@' key ->
// '['). The installer loads this library into the Sunshine LaunchAgent, whose
// Accessibility grant already covers the session event tap. Every key event
// then carries keyboard type 42 before applications see it. The same tap
// restores the private VK_F13 yen sentinel to the genuine JIS yen key, so
// Option+¥ types '\' instead of '«'.
#include "sunlight-kbdtype.h"

#include <pthread.h>
#include <stdarg.h>
#include <stdbool.h>
#include <stdio.h>
#include <unistd.h>

static const int kTapRetryCount = 30;
static const useconds_t kTapRetryDelayMicroseconds = 500000;

static CFMachPortRef g_keyboard_tap = NULL;

static void log_status(const char *format, ...) {
    char line[512];
    int prefix_length = snprintf(line, sizeof line, "[sunlight-kbdtype] ");
    if (prefix_length < 0 || (size_t)prefix_length >= sizeof line) {
        return;
    }

    va_list arguments;
    va_start(arguments, format);
    vsnprintf(line + prefix_length, sizeof line - (size_t)prefix_length, format, arguments);
    va_end(arguments);

    // One stdio call keeps the installer's marker line from interleaving with
    // Sunshine's own logger output.
    fprintf(stdout, "%s\n", line);
    fflush(stdout);
}

static CGEventRef handle_key_event(CGEventTapProxy proxy, CGEventType type,
                                   CGEventRef event, void *context) {
    (void)proxy;
    (void)context;

    if (type == kCGEventTapDisabledByTimeout || type == kCGEventTapDisabledByUserInput) {
        if (g_keyboard_tap != NULL) {
            CGEventTapEnable(g_keyboard_tap, true);
        }
        return event;
    }

    if (type == kCGEventKeyDown || type == kCGEventKeyUp) {
        sunlight_normalize_key_event(event);
    }
    return event;
}

static bool install_keyboard_tap(void) {
    const CGEventMask mask =
        CGEventMaskBit(kCGEventKeyDown) | CGEventMaskBit(kCGEventKeyUp);

    for (int attempt = 1; attempt <= kTapRetryCount; attempt++) {
        g_keyboard_tap = CGEventTapCreate(kCGSessionEventTap, kCGHeadInsertEventTap,
                                          kCGEventTapOptionDefault, mask,
                                          handle_key_event, NULL);
        if (g_keyboard_tap != NULL) {
            log_status("tap ready uid=%u keyboard type forced to JIS (42)",
                       (unsigned)getuid());
            return true;
        }
        usleep(kTapRetryDelayMicroseconds);
    }

    log_status("tap failed uid=%u: not trusted for accessibility", (unsigned)getuid());
    return false;
}

static void *run_keyboard_tap(void *context) {
    (void)context;

    if (!install_keyboard_tap()) {
        return NULL;
    }

    CFRunLoopSourceRef source =
        CFMachPortCreateRunLoopSource(kCFAllocatorDefault, g_keyboard_tap, 0);
    if (source == NULL) {
        log_status("tap failed uid=%u: cannot create a run-loop source",
                   (unsigned)getuid());
        CFRelease(g_keyboard_tap);
        g_keyboard_tap = NULL;
        return NULL;
    }

    CFRunLoopAddSource(CFRunLoopGetCurrent(), source, kCFRunLoopCommonModes);
    CGEventTapEnable(g_keyboard_tap, true);
    CFRunLoopRun();

    CFRelease(source);
    CFRelease(g_keyboard_tap);
    g_keyboard_tap = NULL;
    return NULL;
}

__attribute__((constructor)) static void start_keyboard_type_override(void) {
    pthread_t thread;
    if (pthread_create(&thread, NULL, run_keyboard_tap, NULL) != 0) {
        log_status("tap failed uid=%u: cannot start the tap thread", (unsigned)getuid());
        return;
    }
    pthread_detach(thread);
}
