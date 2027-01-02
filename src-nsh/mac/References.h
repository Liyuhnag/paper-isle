#import <AppKit/AppKit.h>

// UI only. The text range, destination and broken-link checks belong to Rust.
@interface PaperReferences : NSView
@property(nonatomic, copy) void (^jump)(NSDictionary *);
@property(nonatomic, copy) void (^resize)(CGFloat);
@property(nonatomic, readonly) CGFloat contentHeight;
- (void)show:(id)data dark:(BOOL)dark;
@end

void PaperDrawDocument(NSRect frame, NSColor *color, BOOL broken);
