#ifndef SUNLIGHT_KBDTYPE_H
#define SUNLIGHT_KBDTYPE_H

#include <ApplicationServices/ApplicationServices.h>
#include <stdbool.h>
#include <stdint.h>

// macOS keyboard type 42 selects the JIS layout table. The Mac Studio may have
// no physical keyboard, so CGSDefaultKeyboardID() falls back to an ANSI type
// and every synthesized key would otherwise be translated as a US key.
static const uint32_t kSunlightJisKeyboardType = 42;

// Moonlight's Windows VK space has no value for kVK_JIS_Yen. The client sends
// the JIS yen key as the private VK_F13 sentinel; libvirtualhid maps VK_F13 to
// kVK_F13, and this helper restores it to the genuine yen key. Without it,
// VK_OEM_5 turns the yen key into the bracket key and Option+¥ types '«'.
static const uint16_t kSunlightYenSentinelVirtualKey = 0x7C;  // VK_F13
static const int64_t kSunlightYenSentinelKeycode = 0x69;      // kVK_F13
static const int64_t kSunlightJisYenKeycode = 0x5D;           // kVK_JIS_Yen

static inline bool sunlight_rewrite_jis_yen_sentinel(CGEventRef event) {
    if (CGEventGetIntegerValueField(event, kCGKeyboardEventKeycode) !=
        kSunlightYenSentinelKeycode) {
        return false;
    }
    CGEventSetIntegerValueField(event, kCGKeyboardEventKeycode,
                                kSunlightJisYenKeycode);
    return true;
}

static inline void sunlight_force_jis_keyboard_type(CGEventRef event) {
    CGEventSetIntegerValueField(event, kCGKeyboardEventKeyboardType,
                                kSunlightJisKeyboardType);
}

static inline void sunlight_normalize_key_event(CGEventRef event) {
    sunlight_rewrite_jis_yen_sentinel(event);
    sunlight_force_jis_keyboard_type(event);
}

// The Moonlight VK space has no code for kVK_JIS_Eisu, so a doubled kana press
// is the host-side way back to alphanumeric input: the first press reaches the
// session as the genuine kana key, and a second press inside 500 ms selects
// the ABC input source instead of reaching the session as kana again. The tap
// in sunlight-kbdtype.m owns the timestamp state; this header owns only the
// pure classification so the contract is testable without an event tap.
static const int64_t kSunlightJisKanaKeycode = 0x68;  // kVK_JIS_Kana
static const uint64_t kSunlightKanaDoublePressNanoseconds = 500ULL * 1000ULL * 1000ULL;
static const char kSunlightAbcInputSourceID[] = "com.apple.keylayout.ABC";

enum SunlightKanaPressKind {
    SUNLIGHT_KANA_FIRST_PRESS = 0,
    SUNLIGHT_KANA_SECOND_PRESS = 1,
};

static inline enum SunlightKanaPressKind sunlight_classify_kana_press(
    uint64_t previous_press_nanoseconds, uint64_t current_press_nanoseconds) {
    if (previous_press_nanoseconds == 0) {
        return SUNLIGHT_KANA_FIRST_PRESS;
    }
    if (current_press_nanoseconds < previous_press_nanoseconds) {
        return SUNLIGHT_KANA_FIRST_PRESS;
    }
    if (current_press_nanoseconds - previous_press_nanoseconds <=
        kSunlightKanaDoublePressNanoseconds) {
        return SUNLIGHT_KANA_SECOND_PRESS;
    }
    return SUNLIGHT_KANA_FIRST_PRESS;
}

#endif
