#ifndef SUNLIGHT_KBDTYPE_H
#define SUNLIGHT_KBDTYPE_H

#include <ApplicationServices/ApplicationServices.h>
#include <stdint.h>

// macOS keyboard type 42 selects the JIS layout table. The Mac Studio may have
// no physical keyboard, so CGSDefaultKeyboardID() falls back to an ANSI type
// and every synthesized key would otherwise be translated as a US key.
static const uint32_t kSunlightJisKeyboardType = 42;

static inline void sunlight_force_jis_keyboard_type(CGEventRef event) {
    CGEventSetIntegerValueField(event, kCGKeyboardEventKeyboardType,
                                kSunlightJisKeyboardType);
}

#endif
