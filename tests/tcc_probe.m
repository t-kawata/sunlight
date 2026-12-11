#import <ApplicationServices/ApplicationServices.h>
#import <CoreGraphics/CoreGraphics.h>
#import <Foundation/Foundation.h>
#include <stdio.h>
#include <string.h>

// Probe the two TCC permissions the loopback E2E needs. The process that runs
// this helper is the responsible process, so running it from the terminal
// checks and prompts for the terminal that launches Sunshine.
int main(int argc, char *argv[]) {
    bool should_request = argc > 1 && strcmp(argv[1], "--request") == 0;

    bool screen_recording = CGPreflightScreenCaptureAccess();
    if (!screen_recording && should_request) {
        screen_recording = CGRequestScreenCaptureAccess();
    }

    bool accessibility = AXIsProcessTrusted();
    if (!accessibility && should_request) {
        NSDictionary *options = @{(__bridge NSString *)kAXTrustedCheckOptionPrompt: @YES};
        accessibility = AXIsProcessTrustedWithOptions((__bridge CFDictionaryRef)options);
    }

    printf("SCREEN_RECORDING=%d ACCESSIBILITY=%d\n",
           screen_recording ? 1 : 0,
           accessibility ? 1 : 0);
    return (screen_recording && accessibility) ? 0 : 1;
}
