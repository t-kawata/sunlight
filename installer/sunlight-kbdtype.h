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

#endif
