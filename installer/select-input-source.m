// Selects the macOS keyboard input source whose identifier contains a
// substring, so the server installer can put the host into a deterministic
// layout. Moonlight streams physical key positions, so the host layout must
// match the client layout; starting from a known source keeps the kana/eisu
// toggle predictable.
//
// Usage: sunlight-select-input <substring>
// Prints "SELECTED:<input-source-id>" and exits 0 when the source is found,
// exits 1 otherwise.

#import <Carbon/Carbon.h>
#include <stdio.h>
#include <string.h>

int main(int argc, const char *argv[]) {
    if (argc < 2) {
        fprintf(stderr, "Usage: %s <input-source-substring>\n", argv[0]);
        return 2;
    }
    @autoreleasepool {
        CFArrayRef list = TISCreateInputSourceList(NULL, false);
        if (list == NULL) {
            return 1;
        }
        int matched = 1;
        long count = CFArrayGetCount(list);
        for (long index = 0; index < count; index++) {
            TISInputSourceRef source = (TISInputSourceRef)CFArrayGetValueAtIndex(list, index);
            CFStringRef identifier = TISGetInputSourceProperty(source, kTISPropertyInputSourceID);
            if (identifier == NULL) {
                continue;
            }
            char buffer[256] = {0};
            CFStringGetCString(identifier, buffer, sizeof(buffer), kCFStringEncodingUTF8);
            if (strstr(buffer, argv[1]) != NULL) {
                if (TISSelectInputSource(source) == noErr) {
                    printf("SELECTED:%s\n", buffer);
                    matched = 0;
                }
                break;
            }
        }
        CFRelease(list);
        return matched;
    }
}
