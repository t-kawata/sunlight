// Reports or selects the current macOS keyboard input source.
//
// The E2E harness uses this to prove that the client's genuine JIS kana key
// travels through Sunshine and the input broker and reaches the host's
// input-source handling. It is a test helper only and is never shipped.
//
// Usage:
//   input_source_probe            -> prints "CURRENT:<input-source-id>"
//   input_source_probe <substr>   -> selects the source whose id contains
//                                    <substr>, then prints "CURRENT:<id>"

#import <Carbon/Carbon.h>
#include <stdio.h>
#include <string.h>

static void print_current_id(void) {
    TISInputSourceRef current = TISCopyCurrentKeyboardInputSource();
    if (current == NULL) {
        printf("CURRENT:<none>\n");
        return;
    }
    CFStringRef identifier = TISGetInputSourceProperty(current, kTISPropertyInputSourceID);
    char buffer[256] = {0};
    if (identifier != NULL) {
        CFStringGetCString(identifier, buffer, sizeof(buffer), kCFStringEncodingUTF8);
    }
    printf("CURRENT:%s\n", buffer);
    CFRelease(current);
}

static int select_source(const char *needle) {
    CFArrayRef list = TISCreateInputSourceList(NULL, false);
    if (list == NULL) {
        return 1;
    }
    int found = 1;
    long count = CFArrayGetCount(list);
    for (long index = 0; index < count; index++) {
        TISInputSourceRef source = (TISInputSourceRef)CFArrayGetValueAtIndex(list, index);
        CFStringRef identifier = TISGetInputSourceProperty(source, kTISPropertyInputSourceID);
        char buffer[256] = {0};
        if (identifier != NULL) {
            CFStringGetCString(identifier, buffer, sizeof(buffer), kCFStringEncodingUTF8);
        }
        if (strstr(buffer, needle) != NULL) {
            if (TISSelectInputSource(source) == noErr) {
                found = 0;
            }
            break;
        }
    }
    CFRelease(list);
    return found;
}

int main(int argc, const char *argv[]) {
    @autoreleasepool {
        if (argc > 1 && select_source(argv[1]) != 0) {
            fprintf(stderr, "ERROR: no input source matches '%s'\n", argv[1]);
            return 1;
        }
        // Give the input-source agent a moment before reading the result.
        CFRunLoopRunInMode(kCFRunLoopDefaultMode, 0.5, false);
        print_current_id();
    }
    return 0;
}
