#import <AppKit/AppKit.h>
#import <QuartzCore/QuartzCore.h>
#import <PDFKit/PDFKit.h>

static bool containsWebView(NSView *view) {
    if ([NSStringFromClass(view.class) containsString:@"WebView"])
        return true;
    for (NSView *child in view.subviews)
        if (containsWebView(child))
            return true;
    return false;
}

// Inspect only the app's own content, never capture the desktop.
bool paper_inspect(NSString *path) {
    for (NSWindow *window in NSApp.windows) {
        NSView *view = window.contentView;
        if (!window.visible || view.bounds.size.width < 600 || view.bounds.size.height < 400)
            continue;
        if (containsWebView(view))
            return false;
        if (path.length) {
            NSBitmapImageRep *rep = [view bitmapImageRepForCachingDisplayInRect:view.bounds];
            [view cacheDisplayInRect:view.bounds toBitmapImageRep:rep];
            // Emit sRGB at one pixel per layout point on both Retina and
            // non-Retina test machines so reference pixels are comparable.
            size_t width = (size_t)round(view.bounds.size.width);
            size_t height = (size_t)round(view.bounds.size.height);
            CGColorSpaceRef space = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
            CGContextRef context = CGBitmapContextCreate(NULL, width, height, 8, 0, space,
                                                         (CGBitmapInfo)kCGImageAlphaPremultipliedLast);
            CGColorSpaceRelease(space);
            if (!context)
                return false;
            CGContextDrawImage(context, CGRectMake(0, 0, width, height), rep.CGImage);
            CGImageRef picture = CGBitmapContextCreateImage(context);
            NSBitmapImageRep *shot = [[NSBitmapImageRep alloc] initWithCGImage:picture];
            CGImageRelease(picture);
            CGContextRelease(context);
            return [[shot representationUsingType:NSBitmapImageFileTypePNG properties:@{}] writeToFile:path
                                                                                            atomically:YES];
        }
        return true;
    }
    return false;
}

static NSWindow *appWindow(void) {
    for (NSWindow *window in NSApp.windows) {
        if (window.visible && window.contentView.bounds.size.width >= 600)
            return window;
    }
    return nil;
}

bool paper_key(NSString *key, unsigned short code, bool command) {
    NSWindow *window = appWindow();
    if (!window)
        return false;
    for (NSNumber *number in @[ @(NSEventTypeKeyDown), @(NSEventTypeKeyUp) ]) {
        NSEvent *event = [NSEvent keyEventWithType:number.unsignedIntegerValue
                                          location:NSZeroPoint
                                     modifierFlags:command ? NSEventModifierFlagCommand : 0
                                         timestamp:NSProcessInfo.processInfo.systemUptime
                                      windowNumber:window.windowNumber
                                           context:nil
                                        characters:key
                       charactersIgnoringModifiers:key
                                         isARepeat:NO
                                           keyCode:code];
        [NSApp sendEvent:event];
    }
    return true;
}

static NSView *findView(NSView *root, Class type, NSString *title) {
    if ([root isKindOfClass:type] && (!title || [[(NSButton *)root title] isEqual:title]))
        return root;
    for (NSView *child in root.subviews) {
        NSView *found = findView(child, type, title);
        if (found)
            return found;
    }
    return nil;
}

// Compare actual glyph baselines to the clickable title on the first line.
// The fixture ends without a newline to exercise TextKit's final paragraph.
bool paper_callouts_aligned(void) {
    NSTextView *v = (NSTextView *)findView(appWindow().contentView, NSClassFromString(@"PaperText"), nil);
    NSLayoutManager *lm = v.layoutManager;
    NSUInteger checked = 0;
    for (NSDictionary *item in [v valueForKey:@"ornaments"]) {
        if (![item[@"kind"] isEqual:@"callout"])
            continue;
        NSUInteger start = [item[@"pos"] unsignedIntegerValue];
        NSUInteger content = NSMaxRange([v.string lineRangeForRange:NSMakeRange(start, 0)]) + 2;
        if (content >= v.string.length)
            return false;
        NSFont *font = [v.textStorage attribute:NSFontAttributeName atIndex:content effectiveRange:NULL];
        NSUInteger g = [lm glyphIndexForCharacterAtIndex:content];
        NSRect line = [lm lineFragmentRectForGlyphAtIndex:g effectiveRange:NULL];
        NSRect title = [item[@"rect"] rectValue];
        NSRect panel = [item[@"panel"] rectValue];
        CGFloat body = NSMinY(line) + v.textContainerOrigin.y + [lm locationForGlyphAtIndex:g].y;
        CGFloat center =
            body - [lm defaultBaselineOffsetForFont:font] + [lm defaultLineHeightForFont:font] / 2;
        NSFont *label = item[@"font"];
        if (font.pointSize != MAX(12, label.pointSize - 1) || fabs(center - NSMidY(title)) > 1 ||
            NSHeight(panel) + 1 < [item[@"rowHeight"] doubleValue])
            return false;
        checked++;
    }
    return checked == 5;
}

bool paper_dialog(NSString *name, NSString *choice) {
    NSWindow *sheet = appWindow().attachedSheet;
    if (!sheet)
        return false;
    NSButton *button = (NSButton *)findView(sheet.contentView, NSButton.class, choice);
    if (!button)
        return false;
    if (name.length) {
        NSText *input = (NSText *)sheet.firstResponder;
        if (![input isKindOfClass:NSText.class])
            return false;
        [input selectAll:nil];
        [input insertText:name];
    }
    if (!button.enabled)
        return false;
    [button performClick:nil];
    return true;
}

static NSView *findId(NSView *root, NSString *identifier) {
    if (root.hidden)
        return nil;
    if ([root.accessibilityIdentifier isEqual:identifier])
        return root;
    for (NSView *child in root.subviews) {
        NSView *found = findId(child, identifier);
        if (found)
            return found;
    }
    return nil;
}
void paper_park_mouse(void) {
    NSWindow *window = appWindow();
    if (!window)
        return;
    NSPoint location =
        [window.contentView convertPoint:NSMakePoint(NSWidth(window.contentView.bounds) - 20,
                                                     NSHeight(window.contentView.bounds) - 100)
                                  toView:nil];
    NSEvent *e = [NSEvent mouseEventWithType:NSEventTypeMouseMoved
                                    location:location
                               modifierFlags:0
                                   timestamp:NSProcessInfo.processInfo.systemUptime
                                windowNumber:window.windowNumber
                                     context:nil
                                 eventNumber:0
                                  clickCount:0
                                    pressure:0];
    [NSApp sendEvent:e];
}

// Ask NSH for the actual onscreen bounds of a link in a rendered text span.
// This works across fonts, line wrapping, and changes to the preview width.
static NSRect noteLinkFrame(id root) {
    if (![root respondsToSelector:@selector(accessibilityChildren)])
        return NSZeroRect;
    for (id child in [root accessibilityChildren]) {
        if ([[child accessibilityRole] isEqual:NSAccessibilityLinkRole] &&
            [[child accessibilityLabel] isEqual:@"1"])
            return [child accessibilityFrame];
        NSRect rect = noteLinkFrame(child);
        if (!NSIsEmptyRect(rect))
            return rect;
    }
    return NSZeroRect;
}

bool paper_click(NSString *identifier) {
    NSWindow *window = appWindow();
    NSView *item = findId(window.contentView, identifier);
    NSRect target = item.bounds;
    if ([identifier isEqual:@"writing-reference"] || [identifier isEqual:@"writing-title"]) {
        item = findView(window.contentView, NSClassFromString(@"PaperText"), nil);
        NSString *kind = [identifier isEqual:@"writing-reference"] ? @"reference" : @"callout";
        for (NSDictionary *o in [item valueForKey:@"ornaments"]) {
            if ([o[@"kind"] isEqual:kind]) {
                target = [o[@"rect"] rectValue];
                if ([kind isEqual:@"callout"])
                    target.size.width = MIN(100, target.size.width);
                break;
            }
        }
    } else if ([identifier isEqual:@"writing-preview-note"]) {
        item = window.contentView;
        NSRect rect = noteLinkFrame(findId(item, @"reader") ?: item);
        if (!NSIsEmptyRect(rect))
            target = [item convertRect:[window convertRectFromScreen:rect] fromView:nil];
    } else if ([identifier isEqual:@"writing-book-note"]) {
        NSTextView *v = (NSTextView *)findView(window.contentView, NSClassFromString(@"PaperLeaf"), nil);
        item = v;
        NSLayoutManager *lm = v.layoutManager;
        for (NSUInteger i = 0; i < v.string.length; i++) {
            if (![v.textStorage attribute:@"PaperFootnote" atIndex:i effectiveRange:NULL])
                continue;
            target = [lm boundingRectForGlyphRange:[lm glyphRangeForCharacterRange:NSMakeRange(i, 1)
                                                              actualCharacterRange:NULL]
                                   inTextContainer:v.textContainer];
            break;
        }
    }
    if (!item || item.isHiddenOrHasHiddenAncestor || NSIsEmptyRect(target))
        return false;
    NSPoint location = [item convertPoint:NSMakePoint(NSMidX(target), NSMidY(target)) toView:nil];
    if (!NSPointInRect([window.contentView convertPoint:location fromView:nil], window.contentView.bounds))
        return false;
    for (NSNumber *type in
         @[ @(NSEventTypeMouseMoved), @(NSEventTypeLeftMouseDown), @(NSEventTypeLeftMouseUp) ]) {
        NSEvent *event = [NSEvent mouseEventWithType:type.unsignedIntegerValue
                                            location:location
                                       modifierFlags:0
                                           timestamp:NSProcessInfo.processInfo.systemUptime
                                        windowNumber:window.windowNumber
                                             context:nil
                                         eventNumber:0
                                          clickCount:1
                                            pressure:1.0];
        [NSApp postEvent:event atStart:NO];
    }
    return true;
}

// Type only into an active field of the isolated test window.
bool paper_fill(NSString *value) {
    NSResponder *view = appWindow().firstResponder;
    if (![view isKindOfClass:NSTextView.class])
        return false;
    NSTextView *text = (NSTextView *)view;
    [text selectAll:nil];
    [text insertText:value replacementRange:text.selectedRange];
    return true;
}

// Only the NSH fixture's hidden window is resized. Select against TextKit's
// real glyph ranges, so a synthetic selection can't pass on invisible text.
void paper_resize_fixture(double width, double height) {
    [appWindow() setContentSize:NSMakeSize(width, height)];
}
bool paper_select_excerpt(NSString *token) {
    NSWindow *window = appWindow();
    NSTextView *leaf = (NSTextView *)findView(window.contentView, NSClassFromString(@"PaperLeaf"), nil);
    if (!leaf || leaf.isHiddenOrHasHiddenAncestor) {
        PDFView *pdf = (PDFView *)findView(window.contentView, NSClassFromString(@"PaperReader"), nil);
        PDFPage *page = pdf.currentPage;
        if (!page)
            return false;
        NSRange match = [page.string rangeOfString:token];
        if (match.location == NSNotFound)
            return false;
        pdf.currentSelection = [page selectionForRange:match];
        return pdf.currentSelection.string.length > 0;
    }
    NSRange range = [leaf.string rangeOfString:token];
    if (range.location == NSNotFound)
        return false;
    NSLayoutManager *lm = leaf.layoutManager;
    NSRange glyphs = [lm glyphRangeForCharacterRange:range actualCharacterRange:NULL];
    for (NSTextContainer *container in lm.textContainers) {
        if (NSIntersectionRange(glyphs, [lm glyphRangeForTextContainer:container]).length) {
            NSTextView *view = container.textView;
            [window makeFirstResponder:view];
            view.selectedRange = range;
            return true;
        }
    }
    return false;
}
