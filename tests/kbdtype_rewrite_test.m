// Verify the host-side keyboard normalization contract.
//
// macOS selects a layout table from kCGKeyboardEventKeyboardType when it turns
// a key code into characters. The Mac Studio has no physical keyboard, so its
// default type is an ANSI table; the helper must force the JIS type (42) and
// restore the private VK_F13 yen sentinel to the real JIS yen key. It must
// also turn a doubled kana press into Eisu (ABC), because the Moonlight VK
// space has no code for the genuine Eisu key: first press -> Kana, second
// press inside the interval -> ABC.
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
    if (kSunlightYenSentinelVirtualKey != 0x7C) {
        return fail("the yen sentinel must be VK_F13 (0x7C)");
    }
    if (kSunlightYenSentinelKeycode != 0x69) {
        return fail("VK_F13 must arrive as kVK_F13 (0x69)");
    }
    if (kSunlightJisYenKeycode != 0x5D) {
        return fail("the real JIS yen key must be kVK_JIS_Yen (0x5D)");
    }

    // An ordinary key keeps its keycode and gains the JIS layout type.
    CGEventRef bracket = CGEventCreateKeyboardEvent(NULL, 0x2A, true);
    if (bracket == NULL) {
        return fail("CGEventCreateKeyboardEvent returned NULL for the bracket key");
    }
    CGEventSetIntegerValueField(bracket, kCGKeyboardEventKeyboardType, 128);
    sunlight_normalize_key_event(bracket);
    int64_t bracket_keycode =
        CGEventGetIntegerValueField(bracket, kCGKeyboardEventKeycode);
    int64_t bracket_type =
        CGEventGetIntegerValueField(bracket, kCGKeyboardEventKeyboardType);
    CFRelease(bracket);
    if (bracket_keycode != 0x2A) {
        fprintf(stderr, "FAIL: the bracket keycode changed to 0x%llX\n",
                (long long)bracket_keycode);
        return 1;
    }
    if (bracket_type != (int64_t)kSunlightJisKeyboardType) {
        return fail("the bracket event did not get the JIS keyboard type");
    }

    // The sentinel becomes the genuine yen key and also gets the JIS type.
    CGEventRef sentinel = CGEventCreateKeyboardEvent(NULL, 0x69, true);
    if (sentinel == NULL) {
        return fail("CGEventCreateKeyboardEvent returned NULL for the sentinel");
    }
    CGEventSetIntegerValueField(sentinel, kCGKeyboardEventKeyboardType, 128);
    sunlight_normalize_key_event(sentinel);
    int64_t sentinel_keycode =
        CGEventGetIntegerValueField(sentinel, kCGKeyboardEventKeycode);
    int64_t sentinel_type =
        CGEventGetIntegerValueField(sentinel, kCGKeyboardEventKeyboardType);
    CFRelease(sentinel);
    if (sentinel_keycode != (int64_t)kSunlightJisYenKeycode) {
        fprintf(stderr, "FAIL: the sentinel keycode became 0x%llX, expected 0x5D\n",
                (long long)sentinel_keycode);
        return 1;
    }
    if (sentinel_type != (int64_t)kSunlightJisKeyboardType) {
        return fail("the sentinel event did not get the JIS keyboard type");
    }

    // Kana double-press: the Moonlight VK space has no Eisu code, so a second
    // kana press inside the interval must be classified as Eisu (ABC) instead
    // of another kana press.
    if (kSunlightJisKanaKeycode != 0x68) {
        return fail("the JIS kana keycode must be kVK_JIS_Kana (0x68)");
    }
    if (kSunlightKanaDoublePressNanoseconds != 500LL * 1000LL * 1000LL) {
        return fail("the kana double-press interval must be 500ms");
    }
    if (strcmp(kSunlightAbcInputSourceID, "com.apple.keylayout.ABC") != 0) {
        return fail("the Eisu fallback must select the ABC input source");
    }
    {
        uint64_t first_press = 1000000000ULL;
        if (sunlight_classify_kana_press(0, first_press) != SUNLIGHT_KANA_FIRST_PRESS) {
            return fail("the first kana press must be classified as a first press");
        }
        if (sunlight_classify_kana_press(first_press,
                                         first_press + 200000000ULL) !=
            SUNLIGHT_KANA_SECOND_PRESS) {
            return fail("a kana press 200ms after the first must be a second press");
        }
        if (sunlight_classify_kana_press(first_press,
                                         first_press + 600000000ULL) !=
            SUNLIGHT_KANA_FIRST_PRESS) {
            return fail("a kana press 600ms after the first must start a new pair");
        }
        if (sunlight_classify_kana_press(0, first_press) != SUNLIGHT_KANA_FIRST_PRESS) {
            return fail("a zero previous timestamp must be a first press");
        }
    }

    printf("kbdtype rewrite test passed\n");
    return 0;
}
