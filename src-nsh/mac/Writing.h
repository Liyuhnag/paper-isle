#import <AppKit/AppKit.h>

// Shared TextKit palette. The callout metadata comes from the Rust parser.
static inline NSColor *paperTint(NSDictionary *style, BOOL dark) {
    unsigned hex = [style[dark ? @"dark" : @"light"] unsignedIntValue];
    return [NSColor colorWithSRGBRed:((hex >> 16) & 255) / 255.0
                               green:((hex >> 8) & 255) / 255.0
                                blue:(hex & 255) / 255.0
                               alpha:1];
}
static inline NSColor *paperHighlight(BOOL dark) {
    return [NSColor colorWithSRGBRed:1 green:.81 blue:.18 alpha:dark ? .25 : .36];
}
// NSH returns the registered family for imported fonts and the bundled
// WenKai face. TextKit accepts a family or PostScript name, not a CSS list.
static inline NSFont *paperDocumentFont(NSString *families, CGFloat size) {
    for (NSString *family in [families componentsSeparatedByString:@", "]) {
        NSFont *font = [NSFont fontWithName:family size:size];
        if (!font && [family containsString:@"WenKai"])
            font = [NSFont fontWithName:@"LXGWWenKai-Regular" size:size];
        if (font)
            return font;
    }
    return [NSFont fontWithName:@"PingFangSC-Regular" size:size] ?: [NSFont systemFontOfSize:size];
}

// The bundled WenKai only has a regular face. Keep its letterforms when
// emphasizing a label rather than falling back to a different bold font.
static inline NSDictionary *paperTitleAttributes(NSFont *font, NSColor *tint) {
    return @{
        NSFontAttributeName : font,
        NSForegroundColorAttributeName : tint,
        NSStrokeWidthAttributeName : @(-3.2)
    };
}
static inline CGFloat paperCalloutBodySize(CGFloat em) { return MAX(12, em - 1); }
static inline void paperCallout(NSRect box, NSColor *tint) {
    [[tint colorWithAlphaComponent:.065] setFill];
    [[NSBezierPath bezierPathWithRoundedRect:box xRadius:11 yRadius:11] fill];
}

// Keep the icon small and on the first baseline, even for a multi-page note.
static inline void paperCalloutIcon(NSString *symbol, NSColor *tint, NSPoint center, CGFloat em) {
    NSImageSymbolConfiguration *size =
        [NSImageSymbolConfiguration configurationWithPointSize:em * .85 weight:NSFontWeightMedium];
    NSImageSymbolConfiguration *palette =
        [NSImageSymbolConfiguration configurationWithPaletteColors:@[ tint ]];
    NSImage *image = [[NSImage imageWithSystemSymbolName:symbol accessibilityDescription:nil]
        imageWithSymbolConfiguration:[size configurationByApplyingConfiguration:palette]];
    NSRect frame = NSMakeRect(round(center.x - image.size.width / 2),
                              round(center.y - image.size.height / 2), image.size.width, image.size.height);
    [image drawInRect:frame
              fromRect:NSZeroRect
             operation:NSCompositingOperationSourceOver
              fraction:1
        respectFlipped:YES
                 hints:nil];
}
