#import <Foundation/Foundation.h>
#import <CoreGraphics/CoreGraphics.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

@interface CGVirtualDisplayMode : NSObject
- (instancetype)initWithWidth:(NSUInteger)width height:(NSUInteger)height refreshRate:(double)refreshRate;
@end

@interface CGVirtualDisplaySettings : NSObject
@property (nonatomic, strong) NSArray<CGVirtualDisplayMode *> *modes;
@property (nonatomic) unsigned int hiDPI;
@end

@interface CGVirtualDisplayDescriptor : NSObject
@property (nonatomic, strong) dispatch_queue_t queue;
@property (nonatomic, strong) NSString *name;
@property (nonatomic) unsigned int maxPixelsWide;
@property (nonatomic) unsigned int maxPixelsHigh;
@property (nonatomic) CGSize sizeInMillimeters;
@property (nonatomic) uint32_t productID;
@property (nonatomic) uint32_t vendorID;
@property (nonatomic) uint32_t serialNum;
@end

@interface CGVirtualDisplay : NSObject
- (instancetype)initWithDescriptor:(CGVirtualDisplayDescriptor *)descriptor;
- (BOOL)applySettings:(CGVirtualDisplaySettings *)settings;
@property (nonatomic, readonly) CGDirectDisplayID displayID;
@end

static CGVirtualDisplay *gDisplay = nil;

static bool make_display_main(CGDirectDisplayID target) {
    CGDisplayConfigRef config = NULL;
    if (CGBeginDisplayConfiguration(&config) != kCGErrorSuccess) {
        return false;
    }

    uint32_t display_count = 0;
    if (CGGetActiveDisplayList(0, NULL, &display_count) != kCGErrorSuccess ||
        display_count == 0 || display_count > 16) {
        CGCancelDisplayConfiguration(config);
        return false;
    }

    CGDirectDisplayID displays[16];
    if (CGGetActiveDisplayList(display_count, displays, &display_count) != kCGErrorSuccess) {
        CGCancelDisplayConfiguration(config);
        return false;
    }

    bool found_target = false;
    int32_t next_origin_x = (int32_t)CGDisplayBounds(target).size.width;
    for (uint32_t index = 0; index < display_count; index++) {
        CGError error;
        if (displays[index] == target) {
            error = CGConfigureDisplayOrigin(config, displays[index], 0, 0);
            found_target = true;
        } else {
            error = CGConfigureDisplayOrigin(config, displays[index], next_origin_x, 0);
            next_origin_x += (int32_t)CGDisplayBounds(displays[index]).size.width;
        }
        if (error != kCGErrorSuccess) {
            CGCancelDisplayConfiguration(config);
            return false;
        }
    }

    if (!found_target) {
        CGCancelDisplayConfiguration(config);
        return false;
    }

    // App-only configuration reverts automatically when this helper exits.
    return CGCompleteDisplayConfiguration(config, kCGConfigureForAppOnly) == kCGErrorSuccess;
}

static void wait_for_display(CGDirectDisplayID target) {
    for (int attempt = 0; attempt < 20; attempt++) {
        uint32_t display_count = 0;
        CGDirectDisplayID displays[16];
        if (CGGetActiveDisplayList(16, displays, &display_count) == kCGErrorSuccess) {
            for (uint32_t index = 0; index < display_count; index++) {
                if (displays[index] == target) {
                    return;
                }
            }
        }
        [NSThread sleepForTimeInterval:0.05];
    }
}

int main(int argc, char *argv[]) {
    bool should_make_main = (argc > 1 && strcmp(argv[1], "--make-main") == 0) ||
                            getenv("VDISPLAY_MAKE_MAIN") != NULL;
    @autoreleasepool {
        CGVirtualDisplayDescriptor *desc = [[CGVirtualDisplayDescriptor alloc] init];
        desc.queue = dispatch_get_main_queue();
        desc.name = @"MacStudio Virtual Display";
        desc.maxPixelsWide = 2560;
        desc.maxPixelsHigh = 1440;
        desc.sizeInMillimeters = CGSizeMake(597, 336);
        desc.productID = 0x1001;
        desc.vendorID = 0x1001;
        desc.serialNum = 0x0001;

        CGVirtualDisplayMode *mode1080 = [[CGVirtualDisplayMode alloc] initWithWidth:1920 height:1080 refreshRate:60.0];
        CGVirtualDisplayMode *mode1440 = [[CGVirtualDisplayMode alloc] initWithWidth:2560 height:1440 refreshRate:60.0];

        CGVirtualDisplaySettings *settings = [[CGVirtualDisplaySettings alloc] init];
        settings.hiDPI = 0;
        settings.modes = @[mode1080, mode1440];

        gDisplay = [[CGVirtualDisplay alloc] initWithDescriptor:desc];
        if (!gDisplay || gDisplay.displayID == 0) {
            fprintf(stderr, "ERROR: Failed to initialize CGVirtualDisplay\n");
            return 1;
        }
        if (![gDisplay applySettings:settings]) {
            fprintf(stderr, "ERROR: Failed to apply CGVirtualDisplaySettings\n");
            return 1;
        }
        printf("DISPLAY_ID=%u\n", gDisplay.displayID);
        fflush(stdout);

        if (should_make_main) {
            wait_for_display(gDisplay.displayID);
            if (make_display_main(gDisplay.displayID)) {
                printf("MAIN_DISPLAY=%u\n", gDisplay.displayID);
            } else {
                fprintf(stderr, "WARNING: could not make the virtual display main\n");
            }
            fflush(stdout);
        }
    }
    dispatch_main();
    return 0;
}
