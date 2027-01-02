#import <AppKit/AppKit.h>

// Both readers supply a separate, flipped text rectangle for every visual
// line. Keep private marks out of the attributed source and the PDF itself.
static inline void paperDrawMark(NSString *style, NSRect line, BOOL dark) {
    if (NSIsEmptyRect(line) || NSWidth(line) < 1)
        return;
    if ([style isEqual:@"highlight"]) {
        [[NSColor colorWithSRGBRed:1 green:.81 blue:.16 alpha:dark ? .32 : .43] setFill];
        [[NSBezierPath bezierPathWithRoundedRect:line xRadius:3 yRadius:3] fill];
        return;
    }

    CGFloat weight = MIN(2, MAX(1.2, NSHeight(line) * .065));
    CGFloat y = NSMaxY(line) - weight / 2;
    NSBezierPath *stroke = NSBezierPath.bezierPath;
    stroke.lineWidth = weight;
    stroke.lineCapStyle = NSLineCapStyleRound;
    [stroke moveToPoint:NSMakePoint(NSMinX(line), y)];
    if ([style isEqual:@"wave"]) {
        [[NSColor colorWithSRGBRed:dark ? .76 : .52 green:dark ? .67 : .39 blue:.96 alpha:1] setStroke];
        // An integer number of cycles gives the last letter a clean endpoint.
        NSUInteger halves = 2 * MAX(1, round(NSWidth(line) / (weight * 5.5)));
        CGFloat step = NSWidth(line) / halves;
        for (NSUInteger i = 0; i < halves; i++) {
            CGFloat x = NSMinX(line) + i * step;
            CGFloat peak = y + (i % 2 ? 1 : -1) * MIN(weight * 1.25, step * .55);
            [stroke curveToPoint:NSMakePoint(x + step, y)
                   controlPoint1:NSMakePoint(x + step / 3, peak)
                   controlPoint2:NSMakePoint(x + step * 2 / 3, peak)];
        }
    } else {
        [[NSColor colorWithSRGBRed:dark ? .38 : .10 green:dark ? .82 : .61 blue:dark ? .72 : .52
                             alpha:1] setStroke];
        [stroke lineToPoint:NSMakePoint(NSMaxX(line), y)];
    }
    [stroke stroke];
}

static inline NSRect paperSelectionRect(NSView *view, NSRect bounds) {
    NSView *root = view.window.contentView;
    NSRect r = [root convertRect:bounds fromView:view];
    if (!root.isFlipped)
        r.origin.y = NSHeight(root.bounds) - NSMaxY(r);
    return r;
}
