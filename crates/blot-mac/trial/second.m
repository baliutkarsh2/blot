// Plugs a pretend screen into a Mac for as long as this runs. Only for a spare Mac.
//
//   second WIDTH HEIGHT SHARP X Y      SHARP is 1 or 2, X and Y are its top left corner
#import <Cocoa/Cocoa.h>

@interface CGVirtualDisplayDescriptor : NSObject
@property(retain) dispatch_queue_t queue;
@property(retain) NSString *name;
@property unsigned int maxPixelsWide, maxPixelsHigh, productID, vendorID, serialNum;
@property CGSize sizeInMillimeters;
@end
@interface CGVirtualDisplayMode : NSObject
- (instancetype)initWithWidth:(unsigned int)w height:(unsigned int)h refreshRate:(double)hz;
@end
@interface CGVirtualDisplaySettings : NSObject
@property unsigned int hiDPI;
@property(retain) NSArray *modes;
@end
@interface CGVirtualDisplay : NSObject
@property(readonly) CGDirectDisplayID displayID;
- (instancetype)initWithDescriptor:(CGVirtualDisplayDescriptor *)d;
- (BOOL)applySettings:(CGVirtualDisplaySettings *)s;
@end

int main(int n, char **a) {
    @autoreleasepool {
        if (n < 6) return 2;
        unsigned w = atoi(a[1]), h = atoi(a[2]), k = atoi(a[3]);
        int x = atoi(a[4]), y = atoi(a[5]);
        CGVirtualDisplayDescriptor *d = [NSClassFromString(@"CGVirtualDisplayDescriptor") new];
        d.queue = dispatch_get_main_queue();
        d.name = @"Second";
        d.maxPixelsWide = w * k; d.maxPixelsHigh = h * k;
        d.sizeInMillimeters = CGSizeMake(w * .27, h * .27);
        d.productID = 0x1234; d.vendorID = 0x3456; d.serialNum = 1;
        CGVirtualDisplay *screen = [[NSClassFromString(@"CGVirtualDisplay") alloc] initWithDescriptor:d];
        CGVirtualDisplaySettings *s = [NSClassFromString(@"CGVirtualDisplaySettings") new];
        s.hiDPI = k > 1;
        s.modes = @[ [[NSClassFromString(@"CGVirtualDisplayMode") alloc] initWithWidth:w height:h refreshRate:60] ];
        BOOL ok = screen && [screen applySettings:s];
        printf("plugged in %d, screen %u\n", ok, screen.displayID); fflush(stdout);
        if (!ok) return 1;
        sleep(2);
        CGDisplayConfigRef c;
        CGBeginDisplayConfiguration(&c);
        CGConfigureDisplayMirrorOfDisplay(c, screen.displayID, kCGNullDirectDisplay);
        CGConfigureDisplayOrigin(c, screen.displayID, x, y);
        printf("put it there, %d\n", CGCompleteDisplayConfiguration(c, kCGConfigureForSession)); fflush(stdout);
        CFRunLoopRun();
        [screen class];
    }
}
