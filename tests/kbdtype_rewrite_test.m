// Verify the host-side keyboard type rewrite contract.
//
// macOS selects a layout table from kCGKeyboardEventKeyboardType when it turns
// a key code into characters. The Mac Studio has no physical keyboard, so its
// default type is an ANSI table; the helper must force the JIS type (42) on
// synthesized events before applications see them.
#include <ApplicationServices/ApplicationServices.h>
#include <stdint.h>
#include <stdio.h>

#include "../installer/sunlight-kbdtype.h"

static int fail(const char *message) {
    fprintf(stderr, "FAIL: %s\n", message);
    return 1;
}

int main(void) {
    if (kSunlightJisKeyboardType != 42) {
        return fail("the JIS keyboard type constant must be 42");
    }

    CGEventRef event = CGEventCreateKeyboardEvent(NULL, 0x21, true);
    if (event == NULL) {
        return fail("CGEventCreateKeyboardEvent returned NULL");
    }

    // 128 selects the ANSI table on the same macOS version; the helper must
    // replace it with the JIS table.
    CGEventSetIntegerValueField(event, kCGKeyboardEventKeyboardType, 128);
    sunlight_force_jis_keyboard_type(event);
    int64_t actual = CGEventGetIntegerValueField(event, kCGKeyboardEventKeyboardType);
    CFRelease(event);

    if (actual != (int64_t)kSunlightJisKeyboardType) {
        fprintf(stderr, "FAIL: expected keyboard type 42, got %lld\n", (long long)actual);
        return 1;
    }

    printf("kbdtype rewrite test passed\n");
    return 0;
}
