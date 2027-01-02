#import <AppKit/AppKit.h>
#import <QuartzCore/QuartzCore.h>
#import "Writing.h"
#import "ReadingMarks.h"

// A spread has one text store and one or two linked TextKit containers.
// Only mounted pages have views. Page boundaries are source positions in
// the rendered NSH document, never estimates based on a character count.
typedef void (*Emit)(void *, NSString *, NSData *);

static NSColor *ink(unsigned hex) {
    return [NSColor colorWithSRGBRed:((hex >> 16) & 255) / 255.0
                               green:((hex >> 8) & 255) / 255.0
                                blue:(hex & 255) / 255.0
                               alpha:1];
}
static NSRange runRange(NSArray *a) {
    return NSMakeRange([a[1] unsignedIntegerValue], [a[2] unsignedIntegerValue]);
}
@class PaperBook;
@interface PaperLeaf : NSTextView
@property (nonatomic, weak) PaperBook *book;
@property (nonatomic) BOOL selecting;
@end

@interface PaperBook : NSView <NSTextViewDelegate>
@property (nonatomic) Emit emit;
@property (nonatomic) void *context;
@property (nonatomic, copy) NSDictionary *document, *config;
@property (nonatomic, copy) NSArray *marks;
@property (nonatomic, strong) NSAttributedString *article;
@property (nonatomic, strong) NSTextStorage *visibleText;
@property (nonatomic, strong) NSMutableArray<NSNumber *> *starts;
@property (nonatomic, strong) NSMutableArray<PaperLeaf *> *leaves;
@property (nonatomic, strong) NSColor *inkColor, *muted, *accent;
@property (nonatomic) NSUInteger spread, anchor, begin, end, columns, revision;
@property (nonatomic) CGFloat columnWidth, gap, em;
@property (nonatomic) BOOL rebuildPending, installing, wantsFocus;
@property (nonatomic) CGFloat wheel;
@property (nonatomic) NSTimeInterval lastWheel, turned;
- (void)requestLayout;
- (void)seek:(NSUInteger)target;
- (void)turn:(BOOL)forward;
- (void)selectionChanged:(NSTextView *)leaf;
- (void)send:(NSString *)event value:(id)value;
@end

@implementation PaperLeaf
- (BOOL)acceptsFirstMouse:(NSEvent *)event {
    return YES;
}
- (void)mouseDown:(NSEvent *)event {
    NSPoint p = [self convertPoint:event.locationInWindow fromView:nil];
    NSLayoutManager *layout = self.layoutManager;
    NSUInteger g = [layout glyphIndexForPoint:p
                              inTextContainer:self.textContainer
               fractionOfDistanceThroughGlyph:NULL];
    if (g < layout.numberOfGlyphs) {
        NSUInteger c = [layout characterIndexForGlyphAtIndex:g];
        NSNumber *note = [self.textStorage attribute:@"PaperFootnote" atIndex:c effectiveRange:NULL];
        if (note && NSPointInRect(p, NSInsetRect([layout boundingRectForGlyphRange:NSMakeRange(g, 1)
                                                                   inTextContainer:self.textContainer],
                                                 -2, -2))) {
            NSView *root = self.window.contentView;
            NSPoint pos = [root convertPoint:p fromView:self];
            if (!root.isFlipped)
                pos.y = NSHeight(root.bounds) - pos.y;
            [self.book send:@"footnote"
                      value:@{
                          @"number" : note,
                          @"x" : @(MAX(0, round(pos.x))),
                          @"y" : @(MAX(0, round(pos.y)) + 10)
                      }];
            return;
        }
        NSString *url = [self.textStorage attribute:@"PaperImage" atIndex:c effectiveRange:NULL];
        if (url && NSPointInRect(p, [layout boundingRectForGlyphRange:NSMakeRange(g, 1)
                                                      inTextContainer:self.textContainer])) {
            [self.book send:@"image" value:url];
            return;
        }
    }
    _selecting = YES;
    [super mouseDown:event];
    _selecting = NO;
    [self.book selectionChanged:self];
}
- (void)scrollWheel:(NSEvent *)event {
    [self.book scrollWheel:event];
}
- (void)keyDown:(NSEvent *)event {
    if (!(event.modifierFlags & (NSEventModifierFlagCommand | NSEventModifierFlagControl |
                                 NSEventModifierFlagOption | NSEventModifierFlagShift))) {
        switch (event.keyCode) {
        case 123:
        case 126:
        case 116:
            [self.book turn:NO];
            return;
        case 124:
        case 125:
        case 121:
        case 49:
            [self.book turn:YES];
            return;
        case 115:
            [self.book seek:0];
            return;
        case 119:
            [self.book seek:self.book.article.length];
            return;
        case 53:
            [self.book send:@"tools" value:@YES];
            return;
        }
    }
    [super keyDown:event];
}
- (void)selectAll:(id)sender {
    self.selectedRange = NSMakeRange(0, MIN(self.string.length, self.book.end - self.book.begin));
}
// Split each excerpt at column edges and visual line breaks, including bidirectional runs.
- (void)drawViewBackgroundInRect:(NSRect)dirty {
    [super drawViewBackgroundInRect:dirty];
    PaperBook *book = self.book;
    if (!self.layoutManager || !book)
        return;
    NSLayoutManager *lm = self.layoutManager;
    NSRange visible = [lm glyphRangeForTextContainer:self.textContainer];
    NSPoint origin = self.textContainerOrigin;
    NSRange chars = [lm characterRangeForGlyphRange:visible actualGlyphRange:NULL];
    // Intersect with this leaf so a callout can continue across page breaks.
    [self.textStorage
        enumerateAttribute:@"PaperCallout"
                   inRange:chars
                   options:0
                usingBlock:^(NSColor *tint, NSRange range, BOOL *stop) {
                    (void)stop;
                    if (!tint || !range.length)
                        return;
                    NSRange glyphs = [lm glyphRangeForCharacterRange:range actualCharacterRange:NULL];
                    NSRect first = [lm lineFragmentRectForGlyphAtIndex:glyphs.location effectiveRange:NULL];
                    NSRect last = [lm lineFragmentRectForGlyphAtIndex:NSMaxRange(glyphs) - 1
                                                       effectiveRange:NULL];
                    NSRect panel = NSOffsetRect(NSUnionRect(first, last), origin.x, origin.y);
                    if (NSIntersectsRect(panel, dirty)) {
                        panel = NSInsetRect(panel, 0, -book.em * .28);
                        paperCallout(panel, tint);
                        NSString *symbol = [self.textStorage attribute:@"PaperSymbol"
                                                               atIndex:range.location
                                                        effectiveRange:NULL];
                        if (symbol)
                            paperCalloutIcon(
                                symbol, tint,
                                NSMakePoint(NSMinX(panel) + book.em * 1.3, NSMidY(first) + origin.y),
                                book.em);
                    }
                }];
    if (!book.marks.count)
        return;
    NSUInteger theme = [book.config[@"theme"] unsignedIntegerValue];
    BOOL dark = theme == 3 || (!theme && [book.config[@"dark"] boolValue]);
    for (NSArray *m in book.marks) {
        NSRange range = NSMakeRange([m[0] unsignedIntegerValue], [m[1] unsignedIntegerValue]);
        range = NSIntersectionRange(range, NSMakeRange(book.begin, book.end - book.begin));
        if (!range.length)
            continue;
        range.location -= book.begin;
        NSRange glyphs = NSIntersectionRange(visible, [lm glyphRangeForCharacterRange:range
                                                                 actualCharacterRange:NULL]);
        for (NSUInteger i = glyphs.location; i < NSMaxRange(glyphs);) {
            NSRange line;
            NSRect box = [lm lineFragmentRectForGlyphAtIndex:i effectiveRange:&line];
            NSRange part = NSIntersectionRange(glyphs, line);
            if (!part.length)
                break;
            NSUInteger ch = [lm characterIndexForGlyphAtIndex:i];
            NSFont *font = [self.textStorage attribute:NSFontAttributeName atIndex:ch effectiveRange:NULL];
            CGFloat em = MAX(book.em * .85, font.pointSize);
            CGFloat baseline = NSMinY(box) + [lm locationForGlyphAtIndex:i].y + origin.y;
            void (^stroke)(NSRect, BOOL *) = ^(NSRect rect, BOOL *stop) {
                (void)stop;
                NSRect lineBox = NSMakeRect(origin.x + NSMinX(rect), baseline - em * .94, NSWidth(rect),
                                            em * ([m[2] isEqual:@"highlight"] ? 1.18 : 1.26));
                paperDrawMark(m[2], lineBox, dark);
            };
            [lm enumerateEnclosingRectsForGlyphRange:part
                            withinSelectedGlyphRange:NSMakeRange(NSNotFound, 0)
                                     inTextContainer:self.textContainer
                                          usingBlock:stroke];
            i = NSMaxRange(part);
        }
    }
}
@end

@implementation PaperBook
- (BOOL)isFlipped {
    return YES;
}
- (void)send:(NSString *)event value:(id)value {
    if (!_emit || !_document)
        return;
    NSData *bytes = [NSJSONSerialization dataWithJSONObject:@[ _document[@"id"], value ]
                                                    options:0
                                                      error:NULL];
    if (bytes)
        _emit(_context, event, bytes);
}
- (void)setFrameSize:(NSSize)next {
    BOOL changed = !NSEqualSizes(self.frame.size, next);
    [super setFrameSize:next];
    if (changed)
        [self requestLayout];
}
- (void)viewDidMoveToWindow {
    [super viewDidMoveToWindow];
    if (self.window)
        [self requestLayout];
}
- (void)requestLayout {
    if (_rebuildPending || !_document || !_config || !_emit)
        return;
    _rebuildPending = YES;
    __weak PaperBook *weak = self;
    dispatch_async(dispatch_get_main_queue(), ^{
        PaperBook *book = weak;
        book.rebuildPending = NO;
        if (book.emit && NSWidth(book.bounds) > 50 && NSHeight(book.bounds) > 50)
            [book reflow];
    });
}
- (void)colors {
    BOOL dark = [_config[@"dark"] boolValue];
    switch ([_config[@"theme"] unsignedIntegerValue]) {
    case 1:
        _inkColor = ink(0x41392e);
        _muted = ink(0x806e57);
        _accent = ink(0x90623c);
        break;
    case 2:
        _inkColor = ink(0x243d31);
        _muted = ink(0x54715e);
        _accent = ink(0x26755a);
        break;
    case 3:
        dark = YES;
        __attribute__((fallthrough));
    default:
        _inkColor = ink(dark ? 0xd6dae3 : 0x151c27);
        _muted = ink(dark ? 0xa6abb8 : 0x626c7b);
        _accent = ink(dark ? 0xb9adff : 0x6551d7);
    }
}
- (void)typeset {
    NSString *s = _document[@"text"];
    NSUInteger theme = [_config[@"theme"] unsignedIntegerValue];
    BOOL dark = theme == 3 || (!theme && [_config[@"dark"] boolValue]);
    NSFont *bodyFont = paperDocumentFont(_config[@"font"], _em);
    NSFont * (^face)(CGFloat) = ^NSFont *(CGFloat size) {
        return [[NSFontManager sharedFontManager] convertFont:bodyFont toSize:size];
    };
    NSMutableParagraphStyle *normal = [NSMutableParagraphStyle new];
    CGFloat leading = MAX(1.3, MIN(2.5, [_config[@"spacing"] doubleValue]));
    normal.minimumLineHeight = normal.maximumLineHeight = _em * leading;
    normal.alignment = [_document[@"plain"] boolValue] ? NSTextAlignmentNatural : NSTextAlignmentJustified;
    normal.lineBreakMode = NSLineBreakByWordWrapping;
    CGFloat lift = _em * MAX(0, (leading - 1.24) * .5);
    NSMutableAttributedString *out =
        [[NSMutableAttributedString alloc] initWithString:s
                                               attributes:@{
                                                   NSFontAttributeName : bodyFont,
                                                   NSForegroundColorAttributeName : _inkColor,
                                                   NSParagraphStyleAttributeName : normal,
                                                   NSBaselineOffsetAttributeName : @(lift),
                                                   NSKernAttributeName : @(_em * .012)
                                               }];
    // Preserve the two real newlines separating NSH blocks, but use a
    // smaller blank line between paragraphs than between baselines.
    NSMutableParagraphStyle *space = [normal mutableCopy];
    space.minimumLineHeight = space.maximumLineHeight = _em * .92;
    for (NSUInteger i = 0; i < s.length;) {
        NSUInteger end, content;
        [s getLineStart:NULL end:&end contentsEnd:&content forRange:NSMakeRange(i, 0)];
        if (end <= i)
            break;
        if (content == i)
            [out addAttributes:@{
                NSParagraphStyleAttributeName : space,
                NSBaselineOffsetAttributeName : @0,
                NSFontAttributeName : face(_em * .5)
            }
                         range:NSMakeRange(i, end - i)];
        i = end;
    }
    for (NSArray *span in _document[@"spans"]) {
        NSRange r = runRange(span);
        if (!r.length || NSMaxRange(r) > s.length)
            continue;
        NSString *kind = span[0];
        id payload = span[3];
        NSMutableParagraphStyle *p = nil;
        if ([kind isEqual:@"heading"]) {
            NSInteger level = [payload integerValue];
            CGFloat size = _em * (level == 1 ? 1.56 : level == 2 ? 1.4 : level == 3 ? 1.28 : 1.12);
            p = [normal mutableCopy];
            p.alignment = NSTextAlignmentNatural;
            p.minimumLineHeight = p.maximumLineHeight = size * 1.56;
            p.paragraphSpacingBefore = _em * .82;
            p.paragraphSpacing = _em * .32;
            [out addAttributes:@{
                NSFontAttributeName : face(size),
                NSBaselineOffsetAttributeName : @(size * .15),
                NSKernAttributeName : @0,
                @"PaperHeading" : @YES
            }
                         range:r];
        } else if ([kind isEqual:@"strong"]) {
            [out addAttribute:NSStrokeWidthAttributeName value:@(-3.2) range:r];
        } else if ([kind isEqual:@"em"]) {
            [out addAttribute:NSObliquenessAttributeName value:@.16 range:r];
        } else if ([kind isEqual:@"strike"]) {
            [out addAttribute:NSStrikethroughStyleAttributeName value:@1 range:r];
        } else if ([kind isEqual:@"highlight"]) {
            [out addAttribute:NSBackgroundColorAttributeName value:paperHighlight(dark) range:r];
        } else if ([kind isEqual:@"reference"]) {
            [out addAttributes:@{
                @"PaperFootnote" : payload,
                NSForegroundColorAttributeName : _accent,
                NSFontAttributeName : face(_em * .72),
                NSStrokeWidthAttributeName : @(-2.5),
                NSBaselineOffsetAttributeName : @(lift + _em * .36),
                NSCursorAttributeName : NSCursor.pointingHandCursor
            }
                         range:r];
        } else if ([kind isEqual:@"noteLabel"]) {
            [out addAttributes:@{
                NSForegroundColorAttributeName : _accent,
                NSFontAttributeName : face(_em * .9),
                NSStrokeWidthAttributeName : @(-2.5)
            }
                         range:r];
        } else if ([kind isEqual:@"calloutTitle"]) {
            [out addAttributes:paperTitleAttributes(bodyFont, paperTint(payload, dark)) range:r];
            [out addAttribute:@"PaperSymbol" value:payload[@"symbol"] range:r];
        } else if ([kind isEqual:@"callout"]) {
            [out addAttribute:@"PaperCallout" value:paperTint(payload, dark) range:r];
            // A label and its text can now share a font run. Resize only the
            // body after the two-character label, preserving code and superscripts.
            NSRange title;
            [out attribute:@"PaperSymbol" atIndex:r.location effectiveRange:&title];
            NSRange content = NSMakeRange(NSMaxRange(title), NSMaxRange(r) - NSMaxRange(title));
            NSFont *small = face(paperCalloutBodySize(_em));
            [out enumerateAttribute:NSFontAttributeName
                            inRange:content
                            options:0
                         usingBlock:^(NSFont *font, NSRange run, BOOL *stop) {
                             (void)stop;
                             if ([font isEqual:bodyFont])
                                 [out addAttribute:NSFontAttributeName value:small range:run];
                         }];
            p = [normal mutableCopy];
            p.alignment = NSTextAlignmentNatural;
            p.firstLineHeadIndent = _em * 2.1;
            p.headIndent = _em * 4.6;
            p.tailIndent = -_em * .85;
        } else if ([kind isEqual:@"underline"]) {
            [out addAttribute:NSUnderlineStyleAttributeName value:@1 range:r];
        } else if ([kind isEqual:@"link"]) {
            [out addAttribute:NSLinkAttributeName value:payload range:r];
        } else if ([kind isEqual:@"quote"] || [kind isEqual:@"list"]) {
            p = [normal mutableCopy];
            p.headIndent = _em * 1.5;
            if ([kind isEqual:@"quote"]) {
                p.firstLineHeadIndent = p.headIndent;
                p.tailIndent = -_em;
                [out addAttribute:NSForegroundColorAttributeName value:_muted range:r];
            }
        } else if ([kind isEqual:@"table"]) {
            p = [normal mutableCopy];
            p.tabStops = @[];
            p.alignment = NSTextAlignmentNatural;
            p.defaultTabInterval = _columnWidth / MAX(1, [payload unsignedIntegerValue]);
        } else if ([kind isEqual:@"rule"] || [kind isEqual:@"caption"]) {
            [out addAttributes:@{
                NSForegroundColorAttributeName : _muted,
                NSFontAttributeName : face(_em * .8)
            }
                         range:r];
            if ([kind isEqual:@"rule"]) {
                p = [normal mutableCopy];
                p.alignment = NSTextAlignmentCenter;
            }
        } else if ([kind isEqual:@"code"] || [kind isEqual:@"pre"]) {
            NSFont *mono = [NSFont fontWithName:@"Menlo" size:_em * .86]
                               ?: [NSFont monospacedSystemFontOfSize:_em * .86 weight:NSFontWeightRegular];
            [out addAttributes:@{
                NSFontAttributeName : mono,
                NSForegroundColorAttributeName : _accent,
                NSKernAttributeName : @0
            }
                         range:r];
            if ([kind isEqual:@"pre"]) {
                p = [normal mutableCopy];
                p.alignment = NSTextAlignmentNatural;
            }
        } else if ([kind isEqual:@"image"]) {
            // Only previously checked local bytes reach this view. TextKit
            // never resolves Markdown URLs as files or network resources.
            NSString *base64 = _document[@"images"][payload];
            NSData *bytes = base64 ? [[NSData alloc] initWithBase64EncodedString:base64 options:0] : nil;
            NSImage *image = bytes ? [[NSImage alloc] initWithData:bytes] : nil;
            if (image.size.width > 0 && image.size.height > 0) {
                CGFloat ratio = MIN(1., MIN((_columnWidth - 4) / image.size.width,
                                            NSHeight(self.bounds) * .56 / image.size.height));
                NSSize size = NSMakeSize(floor(image.size.width * ratio), floor(image.size.height * ratio));
                NSTextAttachment *a = [NSTextAttachment new];
                a.image = image;
                a.bounds = NSMakeRect(0, 0, size.width, size.height);
                [out addAttributes:@{
                    NSAttachmentAttributeName : a,
                    NSBaselineOffsetAttributeName : @0,
                    @"PaperImage" : payload
                }
                             range:r];
                p = [normal mutableCopy];
                p.maximumLineHeight = size.height + _em * .5;
                p.alignment = NSTextAlignmentCenter;
            } else {
                [out replaceCharactersInRange:r withString:@"▧"];
            }
        }
        if (p)
            [out addAttribute:NSParagraphStyleAttributeName value:p range:[s paragraphRangeForRange:r]];
    }
    _article = out;
}
- (NSUInteger)skipBreaks:(NSUInteger)start {
    NSString *s = _article.string;
    while (start < s.length && [NSCharacterSet.newlineCharacterSet
                                   characterIsMember:[s characterAtIndex:start]])
        start++;
    return start;
}
- (void)reflow {
    _revision++;
    [self colors];
    CGFloat width = NSWidth(self.bounds);
    CGFloat preferred = MAX(430, MIN(950, [_config[@"width"] doubleValue]));
    NSUInteger mode = [_config[@"columns"] unsignedIntegerValue];
    _columns = (mode == 2 && width >= 560) || (mode == 0 && width >= 790) ? 2 : 1;
    _gap = _columns == 2 ? MIN(124, round(width * .098)) : 0;
    CGFloat available = (width - _gap) / _columns;
    // The existing measure preference is specified for a single column.
    _columnWidth = floor(MIN(_columns == 2 ? preferred * .72 : preferred, available));
    CGFloat size = MAX(14, MIN(32, [_config[@"size"] doubleValue]));
    _em = size * (_columns == 2 ? MAX(.78, MIN(1., available / 505.)) : 1.);
    [self typeset];
    NSUInteger first = [self skipBreaks:[_document[@"first"] unsignedIntegerValue]];
    _starts = [NSMutableArray arrayWithObject:@(first)];
    // Short notes that fit in one column get a centered measure in Auto.
    if (!mode && _columns == 2 && _article.length - first < 4096) {
        NSUInteger split = 0;
        [self layoutAt:first storage:NULL split:&split];
        if (split >= _article.length) {
            _columns = 1;
            _gap = 0;
            _columnWidth = floor(MIN(width, preferred));
            _em = size;
            [self typeset];
        }
    }
    [self seek:_anchor];
}
// Measure a bounded piece of text, even when opening a multi-megabyte book.
// Double the look-ahead if both columns consume the entire slice.
- (NSUInteger)layoutAt:(NSUInteger)start storage:(NSTextStorage **)result split:(NSUInteger *)split {
    NSUInteger left = _article.length - start;
    NSUInteger count = MIN(left, 4096);
    for (;;) {
        if (count < left) {
            NSRange last = [_article.string rangeOfComposedCharacterSequenceAtIndex:start + count - 1];
            count = NSMaxRange(last) - start;
        }
        NSAttributedString *part = [_article attributedSubstringFromRange:NSMakeRange(start, count)];
        NSTextStorage *storage = [[NSTextStorage alloc] initWithAttributedString:part];
        NSLayoutManager *lm = [NSLayoutManager new];
        [storage addLayoutManager:lm];
        for (NSUInteger i = 0; i < _columns; i++) {
            NSTextContainer *container =
                [[NSTextContainer alloc] initWithSize:NSMakeSize(_columnWidth, NSHeight(self.bounds))];
            container.lineFragmentPadding = 0;
            [lm addTextContainer:container];
        }
        NSUInteger consumed = 0;
        NSUInteger i = 0;
        for (NSTextContainer *c in lm.textContainers) {
            [lm ensureLayoutForTextContainer:c];
            NSRange glyphs = [lm glyphRangeForTextContainer:c];
            if (glyphs.length) {
                NSRange chars = [lm characterRangeForGlyphRange:glyphs actualGlyphRange:NULL];
                // A heading at the foot of a column belongs with the
                // paragraph that follows, including across a page turn.
                NSUInteger last = NSMaxRange(chars);
                while (last > chars.location &&
                       [NSCharacterSet.newlineCharacterSet
                           characterIsMember:[storage.string characterAtIndex:last - 1]])
                    last--;
                NSRange heading;
                if (last > chars.location && NSMaxRange(chars) < count &&
                    [storage attribute:@"PaperHeading" atIndex:last - 1 effectiveRange:&heading] &&
                    heading.location > chars.location) {
                    NSUInteger g = [lm glyphIndexForCharacterAtIndex:heading.location];
                    CGFloat y = NSMinY([lm lineFragmentRectForGlyphAtIndex:g effectiveRange:NULL]);
                    if (y > _em * 2.) {
                        c.size = NSMakeSize(_columnWidth, y);
                        [lm ensureLayoutForTextContainer:c];
                        chars = [lm characterRangeForGlyphRange:[lm glyphRangeForTextContainer:c]
                                               actualGlyphRange:NULL];
                    }
                }
                consumed = NSMaxRange(chars);
            }
            if (i++ == 0 && split)
                *split = start + consumed;
        }
        if (consumed < count || count == left) {
            if (result)
                *result = storage;
            return [self skipBreaks:start + consumed];
        }
        count = MIN(left, count * 2);
    }
}
- (void)seek:(NSUInteger)target {
    _anchor = MIN(target, _article.length);
    NSUInteger lo = 0, hi = _starts.count;
    while (lo + 1 < hi) {
        NSUInteger mid = lo + (hi - lo) / 2;
        if (_starts[mid].unsignedIntegerValue <= _anchor)
            lo = mid;
        else
            hi = mid;
    }
    [self locate:lo ticket:++_revision];
}
- (void)locate:(NSUInteger)index ticket:(NSUInteger)ticket {
    if (!_emit || ticket != _revision || index >= _starts.count)
        return;
    NSTimeInterval deadline = NSProcessInfo.processInfo.systemUptime + .010;
    for (;;) {
        @autoreleasepool {
            NSUInteger start = _starts[index].unsignedIntegerValue;
            NSTextStorage *storage;
            NSUInteger end = [self layoutAt:start storage:&storage split:NULL];
            if (end <= start && start < _article.length)
                return;
            if (end > start && end < _article.length && index + 1 == _starts.count)
                [_starts addObject:@(end)];
            if (_anchor < end || end >= _article.length) {
                _spread = index;
                _begin = start;
                _end = end;
                [self install:storage];
                return;
            }
            index++;
            if (NSProcessInfo.processInfo.systemUptime >= deadline) {
                __weak PaperBook *weak = self;
                dispatch_async(dispatch_get_main_queue(), ^{
                    [weak locate:index ticket:ticket];
                });
                return;
            }
        }
    }
}
- (void)turn:(BOOL)forward {
    if (!_visibleText || (!forward && !_spread) || (forward && _end >= _article.length))
        return;
    _wantsFocus = YES;
    [self seek:forward ? _end : _starts[_spread - 1].unsignedIntegerValue];
}
- (void)install:(NSTextStorage *)storage {
    _installing = YES;
    BOOL focus = _wantsFocus || [_leaves containsObject:(id)self.window.firstResponder];
    for (PaperLeaf *v in _leaves) {
        v.delegate = nil;
        v.book = nil;
        [v removeFromSuperview];
    }
    [_leaves removeAllObjects];
    _visibleText = storage;
    CGFloat x = floor((NSWidth(self.bounds) - _columnWidth * _columns - _gap) / 2);
    CGFloat inset = x;
    NSLayoutManager *lm = storage.layoutManagers.firstObject;
    for (NSTextContainer *container in lm.textContainers) {
        NSRect frame = NSMakeRect(x, 0, _columnWidth, NSHeight(self.bounds));
        PaperLeaf *v = [[PaperLeaf alloc] initWithFrame:frame textContainer:container];
        v.drawsBackground = NO;
        v.editable = NO;
        v.selectable = YES;
        v.textContainerInset = NSZeroSize;
        v.horizontallyResizable = NO;
        v.verticallyResizable = NO;
        v.book = self;
        v.delegate = self;
        v.linkTextAttributes =
            @{NSForegroundColorAttributeName : _accent, NSUnderlineStyleAttributeName : @1};
        v.selectedTextAttributes =
            @{NSBackgroundColorAttributeName : [_accent colorWithAlphaComponent:.18]};
        [self addSubview:v];
        [_leaves addObject:v];
        x += _columnWidth + _gap;
    }
    if (focus && self.window) {
        [self.window makeFirstResponder:_leaves.firstObject];
        _wantsFocus = NO;
    }
    _installing = NO;
    [self send:@"spread"
         value:@{
             @"number" : @(_spread + 1),
             @"inset" : @(inset),
             @"columns" : @(_columns),
             @"start" : @(_spread ? _begin : 0),
             @"end" : @(_end),
             @"length" : @(_article.length),
             @"anchor" : @(_anchor)
         }];
}
- (void)textViewDidChangeSelection:(NSNotification *)note {
    if (!_installing && ![self.leaves.firstObject isHiddenOrHasHiddenAncestor]) {
        for (PaperLeaf *v in self.leaves)
            if (v.selecting)
                return;
        [self selectionChanged:note.object];
    }
}
- (void)selectionChanged:(NSTextView *)leaf {
    if (_installing || ![_leaves containsObject:(id)leaf])
        return;
    NSRange r = leaf.selectedRange;
    if (!r.length || r.location >= _end - _begin) {
        [self send:@"selection" value:@{}];
        return;
    }
    r.length = MIN(r.length, _end - _begin - r.location);
    NSLayoutManager *lm = leaf.layoutManager;
    NSRange glyphs = [lm glyphRangeForCharacterRange:r actualCharacterRange:NULL];
    for (PaperLeaf *v in _leaves) {
        NSRange part = NSIntersectionRange(glyphs, [lm glyphRangeForTextContainer:v.textContainer]);
        if (!part.length)
            continue;
        NSRect rect = [lm boundingRectForGlyphRange:part inTextContainer:v.textContainer];
        NSRect bounds = paperSelectionRect(v, rect);
        [self send:@"selection"
             value:@{
                 @"text" : [leaf.string substringWithRange:r],
                 @"start" : @(_begin + r.location),
                 @"x" : @(MAX(0, round(NSMidX(bounds)))),
                 @"y" : @(MAX(0, round(NSMinY(bounds)))),
                 @"bottom" : @(MAX(0, round(NSMaxY(bounds))))
             }];
        break;
    }
}
- (BOOL)textView:(NSTextView *)textView clickedOnLink:(id)link atIndex:(NSUInteger)index {
    (void)textView;
    (void)index;
    [self send:@"link" value:[link description]];
    return YES;
}
- (void)scrollWheel:(NSEvent *)e {
    if (e.momentumPhase != NSEventPhaseNone)
        return;
    if (e.timestamp - _lastWheel > .24 || e.phase == NSEventPhaseBegan)
        _wheel = 0;
    _lastWheel = e.timestamp;
    if (e.timestamp - _turned < .32)
        return;
    CGFloat d = fabs(e.scrollingDeltaY) >= fabs(e.scrollingDeltaX) ? e.scrollingDeltaY : e.scrollingDeltaX;
    _wheel += d;
    if (fabs(_wheel) >= (e.hasPreciseScrollingDeltas ? 35. : 1.)) {
        [self turn:_wheel < 0];
        _turned = e.timestamp;
        _wheel = 0;
    }
}
@end

NSView *paper_book_create(void *context, Emit emit) NS_RETURNS_RETAINED {
    PaperBook *book = [[PaperBook alloc] initWithFrame:NSZeroRect];
    book.context = context;
    book.emit = emit;
    book.leaves = NSMutableArray.array;
    book.wantsFocus = YES;
    return book;
}
void paper_book_detach(PaperBook *book) {
    book.emit = NULL;
    book.context = NULL;
    for (PaperLeaf *v in book.leaves) {
        v.book = nil;
        v.delegate = nil;
    }
}
bool paper_book_focus(PaperBook *book) {
    if (!book.leaves.count) {
        book.wantsFocus = YES;
        return false;
    }
    return [book.window makeFirstResponder:book.leaves.firstObject];
}
void paper_book_command(PaperBook *book, NSString *command, NSData *data) {
    id arg = [NSJSONSerialization JSONObjectWithData:data options:NSJSONReadingFragmentsAllowed error:NULL];
    if ([command isEqual:@"document"]) {
        book.document = arg;
        book.anchor = arg[@"anchor"] == NSNull.null ? 0 : [arg[@"anchor"] unsignedIntegerValue];
        [book requestLayout];
    } else if ([command isEqual:@"appearance"]) {
        book.config = arg;
        [book requestLayout];
    } else if ([command isEqual:@"marks"]) {
        book.marks = arg;
        for (PaperLeaf *leaf in book.leaves)
            leaf.needsDisplay = YES;
    } else if ([command isEqual:@"clearSelection"]) {
        for (PaperLeaf *leaf in book.leaves) {
            if (leaf.selectedRange.length) {
                leaf.selectedRange = NSMakeRange(leaf.selectedRange.location, 0);
                break;
            }
        }
    } else if ([command isEqual:@"next"] || [command isEqual:@"prev"]) {
        [book turn:[command isEqual:@"next"]];
    } else if ([command isEqual:@"seek"]) {
        if (!book.article || book.rebuildPending)
            book.anchor = [arg unsignedIntegerValue];
        else
            [book seek:[arg unsignedIntegerValue]];
    }
}
