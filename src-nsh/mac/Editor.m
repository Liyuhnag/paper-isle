#import <AppKit/AppKit.h>
#import <CoreText/CoreText.h>
#import <QuartzCore/QuartzCore.h>
#import "Writing.h"

// Enumerate visible families without matching a named face. Matching an
// optional macOS font can request its download while laying out a preview.
NSArray<NSString *> *paper_font_families(void) NS_RETURNS_RETAINED {
    return CFBridgingRelease(CTFontManagerCopyAvailableFontFamilyNames());
}

// AppKit owns input, marked text, selection, drag tracking and undo. NSH
// supplies ranges parsed from exactly the string being displayed. Hiding
// markup changes only attributes and never removes characters from a draft.
typedef void (*Emit)(void *, NSString *, NSData *);

static NSColor *rgb(unsigned color) {
    return [NSColor colorWithSRGBRed:((color >> 16) & 255) / 255.0
                               green:((color >> 8) & 255) / 255.0
                                blue:(color & 255) / 255.0
                               alpha:1];
}
static NSUInteger indexAt(NSString *s, NSUInteger line, NSUInteger col) {
    NSUInteger start = 0;
    while (line-- && start < s.length)
        start = NSMaxRange([s lineRangeForRange:NSMakeRange(start, 0)]);
    return start + MIN(col, s.length - start);
}
static NSRange span(NSArray *item) {
    return NSMakeRange([item[1] unsignedIntegerValue], [item[2] unsignedIntegerValue]);
}
static NSRange pairRange(NSString *s, NSArray *a) {
    NSUInteger start = indexAt(s, [a[0] unsignedIntegerValue], [a[1] unsignedIntegerValue]);
    NSUInteger end = indexAt(s, [a[2] unsignedIntegerValue], [a[3] unsignedIntegerValue]);
    return NSMakeRange(MIN(start, end), MAX(start, end) - MIN(start, end));
}

// Edit the source cell in place. Only the trimmed cell range is replaced,
// so all surrounding spacing, alignment delimiters and escaped pipes survive.
static NSRange cellRange(NSString *s, NSUInteger row, NSUInteger col) {
    NSUInteger start = indexAt(s, row, 0);
    if (start >= s.length)
        return NSMakeRange(NSNotFound, 0);
    NSUInteger end = NSMaxRange([s lineRangeForRange:NSMakeRange(start, 0)]);
    if (end && [s characterAtIndex:end - 1] == '\n')
        end--;
    NSCharacterSet *space = NSCharacterSet.whitespaceCharacterSet;
    while (start < end && [space characterIsMember:[s characterAtIndex:start]])
        start++;
    if (start < end && [s characterAtIndex:start] == '|')
        start++;
    NSUInteger n = 0;
    BOOL escaped = NO;
    for (NSUInteger i = start; i <= end; i++) {
        unichar c = i < end ? [s characterAtIndex:i] : '|';
        if ((c == '|' && !escaped) || i == end) {
            if (n++ == col) {
                while (start < i && [space characterIsMember:[s characterAtIndex:start]])
                    start++;
                while (i > start && [space characterIsMember:[s characterAtIndex:i - 1]])
                    i--;
                return NSMakeRange(start, i - start);
            }
            start = i + 1;
        }
        escaped = c == '\\' && !escaped;
    }
    return NSMakeRange(NSNotFound, 0);
}
static NSString *escapedCell(NSString *value) {
    NSMutableString *s = [NSMutableString string];
    BOOL escaped = NO;
    for (NSUInteger i = 0; i < value.length; i++) {
        unichar ch = [value characterAtIndex:i];
        if (!escaped && ch == '|')
            [s appendString:@"\\"];
        if (ch == '\n' || ch == '\r')
            ch = ' ';
        [s appendString:[NSString stringWithCharacters:&ch length:1]];
        escaped = ch == '\\' && !escaped;
    }
    return s;
}
@interface GridFieldCell : NSTextFieldCell
@end
@implementation GridFieldCell
- (NSRect)drawingRectForBounds:(NSRect)bounds {
    NSRect box = [super drawingRectForBounds:NSInsetRect(bounds, 13, 0)];
    CGFloat height = [self cellSizeForBounds:box].height;
    box.origin.y += MAX(0, (box.size.height - height) / 2);
    box.size.height = MIN(height, box.size.height);
    return box;
}
- (void)selectWithFrame:(NSRect)rect
                 inView:(NSView *)view
                 editor:(NSText *)field
               delegate:(id)delegate
                  start:(NSInteger)start
                 length:(NSInteger)length {
    [super selectWithFrame:[self drawingRectForBounds:rect]
                    inView:view
                    editor:field
                  delegate:delegate
                     start:start
                    length:length];
}
- (void)editWithFrame:(NSRect)rect
               inView:(NSView *)view
               editor:(NSText *)field
             delegate:(id)delegate
                event:(NSEvent *)event {
    [super editWithFrame:[self drawingRectForBounds:rect]
                  inView:view
                  editor:field
                delegate:delegate
                   event:event];
}
@end

@interface PaperCell : NSTextField <NSTextFieldDelegate>
@property (nonatomic) BOOL isEditingCell;
@property (nonatomic, copy) void (^choose)(BOOL);
@property (nonatomic, copy) void (^update)(NSString *);
@property (nonatomic, copy) void (^finish)(NSInteger);
@end
@implementation PaperCell
+ (Class)cellClass {
    return GridFieldCell.class;
}
- (void)mouseDown:(NSEvent *)event {
    if (self.isEditingCell && self.currentEditor) {
        [super mouseDown:event];
        return;
    }
    self.isEditingCell = YES;
    [self.window makeFirstResponder:self];
    [self selectText:nil];
    [self.currentEditor setSelectedRange:NSMakeRange(0, self.stringValue.length)];
    self.layer.borderColor = rgb(0x735ce5).CGColor;
    self.layer.borderWidth = 1.5;
}

- (void)rightMouseDown:(NSEvent *)event {
    self.choose(YES);
}
- (void)controlTextDidBeginEditing:(NSNotification *)note {
    self.layer.borderColor = rgb(0x735ce5).CGColor;
    self.layer.borderWidth = 1.5;
}
- (void)controlTextDidChange:(NSNotification *)note {
    if (![(NSTextView *)self.currentEditor hasMarkedText])
        self.update(self.stringValue);
}
- (void)controlTextDidEndEditing:(NSNotification *)note {
    self.isEditingCell = NO;
    self.layer.borderWidth = .5;
    self.layer.borderColor = rgb(0xe3e3eb).CGColor;
    self.update(self.stringValue);
    self.finish([note.userInfo[@"NSTextMovement"] integerValue]);
}
@end

@interface PaperDivider : NSView
@property (nonatomic) NSInteger column;
@property (nonatomic, copy) void (^resize)(CGFloat, BOOL);
@end
@implementation PaperDivider
- (void)resetCursorRects {
    [self addCursorRect:self.bounds cursor:NSCursor.resizeLeftRightCursor];
}
- (void)mouseDown:(NSEvent *)event {
    if (event.clickCount == 2) {
        self.resize(0, YES);
        return;
    }
    CGFloat x = event.locationInWindow.x;
    while (YES) {
        NSEvent *e =
            [self.window nextEventMatchingMask:NSEventMaskLeftMouseDragged | NSEventMaskLeftMouseUp];
        if (!e || e.type == NSEventTypeLeftMouseUp)
            break;
        self.resize(e.locationInWindow.x - x, NO);
        x = e.locationInWindow.x;
    }
}
@end

@interface PaperText : NSTextView <NSTextViewDelegate>
@property (nonatomic) Emit emit;
@property (nonatomic) void *context;
@property (nonatomic, copy) NSDictionary *config, *parsed, *assets;
@property (nonatomic, copy) NSString *identity;
@property (nonatomic, strong) NSMutableArray *ornaments;
@property (nonatomic, strong) NSMutableArray<NSBezierPath *> *inlineBoxes;
@property (nonatomic, strong) NSMutableArray<NSView *> *cells;
@property (nonatomic, strong) NSMutableDictionary *widths;
@property (nonatomic, strong) NSMutableSet *folds;
@property (nonatomic, strong) NSUndoManager *history;
@property (nonatomic, strong) id editKeys;
@property (nonatomic, strong) NSColor *ink, *heading, *accent, *purple, *paper, *quote;
@property (nonatomic, strong) NSColor *inlineInk, *inlineFill, *inlineBorder;
@property (nonatomic) BOOL ready, styling, wantsFocus;
@property (nonatomic) CGFloat pageWidth;
@property (nonatomic) NSRange completion;
@property (nonatomic) BOOL commandAI, writing, inserting, deleting;
@property (nonatomic) NSUInteger insertionStart, matchCount;
@property (nonatomic) NSInteger choice;
- (void)typeset;
- (void)report;
- (void)send:(NSString *)name payload:(id)object;
@end

@interface PaperScroll : NSScrollView
@end
@implementation PaperScroll
- (void)setFrameSize:(NSSize)size {
    CGFloat previous = self.contentSize.width;
    [super setFrameSize:size];
    PaperText *text = self.documentView;
    if (text.ready && previous != self.contentSize.width && size.width > 0)
        [text typeset];
}
@end

@implementation PaperText
- (void)send:(NSString *)name payload:(id)object {
    if (_emit)
        _emit(_context, name,
              [NSJSONSerialization dataWithJSONObject:@[ _identity ?: @"", object ]
                                              options:NSJSONWritingFragmentsAllowed
                                                error:NULL]);
}
- (NSUndoManager *)undoManagerForTextView:(NSTextView *)view {
    return _history;
}
- (void)viewDidMoveToWindow {
    [super viewDidMoveToWindow];
    if (self.window && _wantsFocus) {
        _wantsFocus = NO;
        [self.window makeFirstResponder:self];
    }
}
- (void)report {
    if (!_ready || _styling || self.hasMarkedText)
        return;
    NSString *s = self.string;
    NSRange selection = self.selectedRange;
    if (selection.location == NSNotFound || NSMaxRange(selection) > s.length)
        return;
    NSUInteger line = 1, start = 0;
    while (start < selection.location) {
        NSUInteger next = NSMaxRange([s lineRangeForRange:NSMakeRange(start, 0)]);
        if (next > selection.location || (next == s.length && ![s hasSuffix:@"\n"]))
            break;
        line++;
        start = next;
    }
    [self send:@"cursor"
        payload:@{
            @"line" : @(line),
            @"column" : @(selection.location - start + 1),
            @"selection" : [s substringWithRange:selection],
            @"undo" : @(_history.canUndo)
        }];
}
- (void)textViewDidChangeSelection:(NSNotification *)note {
    if (!_styling && !_inserting && !_deleting && _completion.length &&
        (self.selectedRange.length || self.selectedRange.location != NSMaxRange(_completion)))
        [self cancelSuggestion];
    [self report];
}
- (void)insertText:(id)value replacementRange:(NSRange)range {
    _inserting = !_writing && !_history.isUndoing && !_history.isRedoing;
    _insertionStart = range.location != NSNotFound
                          ? range.location
                          : (self.hasMarkedText ? self.markedRange.location : self.selectedRange.location);
    [super insertText:value replacementRange:range];
    _inserting = NO;
}
// Parsed spans refer to the buffer just before the key that opened the
// menu. Continuing the same query does not need to scan the spans again.
- (BOOL)insideMarkup:(NSRange)range {
    for (NSArray *s in _parsed[@"spans"]) {
        NSRange r = span(s);
        if (r.location >= range.location)
            break;
        if (NSMaxRange(range) >= NSMaxRange(r))
            continue;
        NSString *tag = s[0];
        if ([tag isEqual:@"inline"] ||
            (!range.length && ([tag isEqual:@"code"] || [tag isEqual:@"link"] || [tag isEqual:@"image"])))
            return YES;
    }
    return NO;
}
- (void)didChangeText {
    [super didChangeText];
    if (!_ready || self.hasMarkedText)
        return;
    [self send:@"changed" payload:@{@"text" : self.string}];
    [self report];
    if ((!_inserting && !_deleting) || !_config[@"markdown"]) {
        [self cancelSuggestion];
        return;
    }
    NSUInteger caret = self.selectedRange.location;
    NSString *s = self.string;
    if (caret > s.length || self.selectedRange.length) {
        [self cancelSuggestion];
        return;
    }
    NSUInteger lower = caret - MIN(caret, 49);
    for (NSUInteger i = caret; i > lower; i--) {
        NSUInteger start = i - 1;
        unichar ch = [s characterAtIndex:start];
        if ([NSCharacterSet.whitespaceAndNewlineCharacterSet characterIsMember:ch])
            break;
        if ([[NSCharacterSet alphanumericCharacterSet] characterIsMember:ch])
            continue;
        NSString *key =
            [[s substringWithRange:NSMakeRange(start, 1)] precomposedStringWithCompatibilityMapping];
        BOOL ai = [key isEqual:_config[@"ai"]];
        if (!ai && ![key isEqual:_config[@"markdown"]])
            continue;
        BOOL continuing = _completion.length && _completion.location == start && _commandAI == ai;
        if (!continuing &&
            (!_inserting || start < _insertionStart || [self insideMarkup:NSMakeRange(start, 0)]))
            break;
        if (start && !continuing) {
            NSString *prior = [[s substringWithRange:NSMakeRange(start - 1, 1)]
                precomposedStringWithCompatibilityMapping];
            unichar prev = [s characterAtIndex:start - 1];
            if ((prev < 128 && (isalnum(prev) || strchr("._~:/\\@", prev))) ||
                [prior isEqual:_config[@"markdown"]] || [prior isEqual:_config[@"ai"]])
                break;
            NSRange line = [s lineRangeForRange:NSMakeRange(start, 0)];
            NSString *before = [s substringWithRange:NSMakeRange(line.location, start - line.location)];
            if ([before hasSuffix:@"]("] || [before componentsSeparatedByString:@"`"].count % 2 == 0)
                break;
        }
        _completion = NSMakeRange(start, caret - start);
        _commandAI = ai;
        _choice = 0;
        _matchCount = 1;
        [self suggest:[s substringWithRange:NSMakeRange(start + 1, caret - start - 1)] typing:!_deleting];
        return;
    }
    [self cancelSuggestion];
}
- (NSPoint)pagePosition:(NSPoint)point {
    NSView *root = self.window.contentView;
    NSPoint p = [root convertPoint:point fromView:self];
    if (!root.isFlipped)
        p.y = root.bounds.size.height - p.y;
    return p;
}
- (void)openExtension:(NSString *)action
                   at:(NSRange)range
                typed:(BOOL)typed
                point:(NSPoint)point
               number:(NSNumber *)number {
    if (!self.editable || self.hasMarkedText || ![_parsed[@"body"] isEqual:self.string])
        return;
    [self cancelSuggestion];
    NSPoint p = [self pagePosition:point];
    [self send:@"extension"
        payload:@{
            @"action" : action,
            @"revision" : _parsed[@"revision"],
            @"typed" : @(typed),
            @"start" : @(range.location),
            @"length" : @(range.length),
            @"number" : number ?: @0,
            @"x" : @(MAX(0, round(p.x))),
            @"y" : @(MAX(0, round(p.y)) + 5)
        }];
}
- (void)requestExtension:(NSDictionary *)request {
    NSString *query = [request[@"query"] isKindOfClass:NSString.class] ? request[@"query"] : nil;
    if (query && ![self matchesQuery:query])
        return;
    NSRange r = query ? _completion : self.selectedRange;
    if (NSMaxRange(r) > self.string.length)
        return;
    NSRect caret = [self.layoutManager extraLineFragmentRect];
    if (self.string.length && (r.location < self.string.length || NSIsEmptyRect(caret))) {
        NSUInteger i =
            [self.layoutManager glyphIndexForCharacterAtIndex:MIN(r.location, self.string.length - 1)];
        caret = [self.layoutManager boundingRectForGlyphRange:NSMakeRange(i, 1)
                                              inTextContainer:self.textContainer];
    }
    NSPoint p =
        NSMakePoint(self.textContainerOrigin.x + NSMinX(caret), self.textContainerOrigin.y + NSMaxY(caret));
    [self openExtension:request[@"action"] at:r typed:query != nil point:p number:nil];
}
- (void)suggest:(NSString *)query typing:(BOOL)typing {
    NSUInteger idx = [self.layoutManager glyphIndexForCharacterAtIndex:_completion.location];
    NSRect line = [self.layoutManager lineFragmentRectForGlyphAtIndex:idx effectiveRange:NULL];
    NSPoint p = [self pagePosition:NSMakePoint(self.textContainerOrigin.x +
                                                   [self.layoutManager locationForGlyphAtIndex:idx].x,
                                               self.textContainerOrigin.y + NSMaxY(line))];
    [self send:@"command"
        payload:@{
            @"ai" : @(_commandAI),
            @"typing" : @(typing),
            @"query" : query,
            @"x" : @(MAX(0, round(p.x))),
            @"y" : @(MAX(0, round(p.y))),
            @"index" : @(_choice)
        }];
}
- (void)cancelSuggestion {
    if (_completion.length)
        [self send:@"cancel" payload:@{}];
    _completion = NSMakeRange(0, 0);
}

- (void)keyDown:(NSEvent *)event {
    NSString *key = event.characters.precomposedStringWithCompatibilityMapping;
    BOOL manual = (event.modifierFlags & (NSEventModifierFlagCommand | NSEventModifierFlagControl)) != 0;
    if ((manual || self.selectedRange.length) && self.editable && !self.hasMarkedText &&
        !(event.modifierFlags & NSEventModifierFlagOption) &&
        ([key isEqual:_config[@"markdown"]] || [key isEqual:_config[@"ai"]]) &&
        (manual || ![self insideMarkup:self.selectedRange])) {
        [self cancelSuggestion];
        [self report];
        [self send:@"manual" payload:@{@"ai" : @([key isEqual:_config[@"ai"]])}];
        return;
    }
    if (_completion.length && !self.hasMarkedText && !manual &&
        !(event.modifierFlags & NSEventModifierFlagOption) &&
        NSMaxRange(_completion) == self.selectedRange.location &&
        NSMaxRange(_completion) <= self.string.length) {
        if (event.keyCode == 53) {
            [self cancelSuggestion];
            return;
        }
        if (_matchCount && (event.keyCode == 125 || event.keyCode == 126)) {
            _choice = (_choice + _matchCount + (event.keyCode == 125 ? 1 : -1)) % _matchCount;
            [self suggest:[self.string substringWithRange:NSMakeRange(_completion.location + 1,
                                                                      _completion.length - 1)]
                   typing:NO];
            return;
        }
        if (_matchCount && (event.keyCode == 36 || event.keyCode == 48)) {
            [self send:@"complete"
                payload:@{
                    @"ai" : @(_commandAI),
                    @"index" : @(_choice),
                    @"query" : [self.string
                        substringWithRange:NSMakeRange(_completion.location + 1, _completion.length - 1)]
                }];
            return;
        }
    }
    // A displayed reference is one editing unit, including repeated references
    // with the same number. Backspace must never leave a dangling "[^id".
    if (self.editable && !manual && !self.hasMarkedText && (event.keyCode == 51 || event.keyCode == 117)) {
        NSRange deletion = self.selectedRange;
        if (!deletion.length && (event.keyCode != 51 || deletion.location)) {
            if (event.keyCode == 51)
                deletion.location--;
            deletion.length = 1;
        }
        BOOL reference = NO;
        for (NSDictionary *o in _ornaments) {
            if (![o[@"kind"] isEqual:@"reference"])
                continue;
            NSRange r = [o[@"range"] rangeValue];
            if (NSIntersectionRange(r, deletion).length) {
                deletion = NSUnionRange(deletion, r);
                reference = YES;
            }
        }
        if (reference && [_parsed[@"body"] isEqual:self.string]) {
            [self write:@"" range:deletion];
            return;
        }
    }
    _deleting = event.keyCode == 51 || event.keyCode == 117;
    [super keyDown:event];
    _deleting = NO;
}
- (void)resetCursorRects {
    [super resetCursorRects];
    for (NSDictionary *o in _ornaments)
        if ([o[@"kind"] isEqual:@"reference"] || [o[@"kind"] isEqual:@"callout"])
            [self addCursorRect:[o[@"rect"] rectValue] cursor:NSCursor.pointingHandCursor];
}
- (BOOL)acceptsFirstMouse:(NSEvent *)event {
    NSPoint p = [self convertPoint:event.locationInWindow fromView:nil];
    for (NSDictionary *o in _ornaments)
        if (([o[@"kind"] isEqual:@"reference"] || [o[@"kind"] isEqual:@"callout"]) &&
            NSPointInRect(p, [o[@"rect"] rectValue]))
            return YES;
    return [super acceptsFirstMouse:event];
}
- (void)mouseDown:(NSEvent *)e {
    [self cancelSuggestion];
    [self send:@"cancel" payload:@{}];
    NSPoint point = [self convertPoint:e.locationInWindow fromView:nil];
    for (NSDictionary *o in _ornaments) {
        if (([o[@"kind"] isEqual:@"reference"] || [o[@"kind"] isEqual:@"callout"]) &&
            NSPointInRect(point, [o[@"rect"] rectValue])) {
            [self openExtension:o[@"number"] ? @"footnote" : @"callout"
                             at:[o[@"range"] rangeValue]
                          typed:NO
                          point:NSMakePoint(NSMinX([o[@"rect"] rectValue]), NSMaxY([o[@"rect"] rectValue]))
                         number:o[@"number"]];
            return;
        }
        if ([o[@"kind"] isEqual:@"code"] && NSPointInRect(point, [o[@"rect"] rectValue])) {
            NSRect header = [o[@"rect"] rectValue];
            if (point.x > NSMaxX(header) - 66 && point.x < NSMaxX(header) - 32) {
                [NSPasteboard.generalPasteboard clearContents];
                [NSPasteboard.generalPasteboard setString:o[@"source"] forType:NSPasteboardTypeString];
                [self send:@"notice" payload:@"已复制代码"];
            } else if (fabs(point.x - NSMidX(header)) < 72) {
                [self send:@"language" payload:@{@"line" : o[@"line"], @"fence" : o[@"fence"]}];
            } else {
                if ([_folds containsObject:o[@"line"]])
                    [_folds removeObject:o[@"line"]];
                else
                    [_folds addObject:o[@"line"]];
                [self typeset];
            }
            return;
        }
        if ([o[@"kind"] isEqual:@"image"] && NSPointInRect(point, [o[@"rect"] rectValue])) {
            [self send:@"zoom" payload:o[@"url"]];
            return;
        }
        if ([o[@"kind"] isEqual:@"task"] && NSPointInRect(point, [o[@"rect"] rectValue])) {
            NSRange range = NSMakeRange([o[@"pos"] unsignedIntegerValue], 1);
            if (range.location < self.string.length)
                [self write:[o[@"done"] boolValue] ? @" " : @"x" range:range];
            return;
        }
    }
    NSUInteger index = [self characterIndexForInsertionAtPoint:point];
    if (index < self.string.length) {
        NSString *url = [self.textStorage attribute:@"PaperLink" atIndex:index effectiveRange:NULL];
        if (url) {
            [self send:@"link" payload:url];
            return;
        }
    }
    [super mouseDown:e];
}
- (void)rightMouseDown:(NSEvent *)event {
    NSPoint point = [self convertPoint:event.locationInWindow fromView:nil];
    if (self.selectedRange.length == 0)
        self.selectedRange = NSMakeRange([self characterIndexForInsertionAtPoint:point], 0);
    NSPoint p = [self pagePosition:point];
    [self send:@"menu" payload:@{@"x" : @(MAX(0, round(p.x))), @"y" : @(MAX(0, round(p.y)))}];
}
- (void)paste:(id)sender {
    NSPasteboard *board = NSPasteboard.generalPasteboard;
    NSString *plain = [board stringForType:NSPasteboardTypeString];
    if (plain) {
        [self write:[[plain stringByReplacingOccurrencesOfString:@"\r\n" withString:@"\n"]
                        stringByReplacingOccurrencesOfString:@"\r"
                                                  withString:@"\n"]
              range:self.selectedRange];
        return;
    } else {
        NSData *data = [board dataForType:NSPasteboardTypePNG];
        if (!data) {
            NSImage *img = [[NSImage alloc] initWithPasteboard:board];
            if (img)
                data = [[NSBitmapImageRep imageRepWithData:img.TIFFRepresentation]
                    representationUsingType:NSBitmapImageFileTypePNG
                                 properties:@{}];
        }
        if (data.length) {
            [self send:@"image" payload:[data base64EncodedStringWithOptions:0]];
            return;
        }
    }
    NSBeep();
}
- (void)write:(NSString *)text range:(NSRange)range {
    if (NSMaxRange(range) > self.string.length)
        return;
    [self breakUndoCoalescing];
    _writing = YES;
    [self insertText:text replacementRange:range];
    _writing = NO;
    [self breakUndoCoalescing];
}
- (BOOL)matchesQuery:(NSString *)query {
    NSRange at = self.completion;
    return at.length && !self.selectedRange.length && NSMaxRange(at) == self.selectedRange.location &&
           NSMaxRange(at) <= self.string.length &&
           [query isEqual:[self.string substringWithRange:NSMakeRange(at.location + 1, at.length - 1)]];
}
- (void)applySnippet:(NSDictionary *)command {
    NSString *query = [command[@"query"] isKindOfClass:NSString.class] ? command[@"query"] : nil;
    if ((query && ![self matchesQuery:query]) || !self.editable)
        return;
    NSRange at = query ? self.completion : self.selectedRange;
    NSString *body = self.string;
    if (at.location == NSNotFound || NSMaxRange(at) > body.length)
        return;
    NSString *text = command[@"text"];
    NSString *operation = command[@"operation"];
    NSArray *selection = command[@"selection"];
    NSRange caret = NSMakeRange(text.length, 0);
    if ([selection isKindOfClass:NSArray.class])
        caret = NSMakeRange([selection[0] unsignedIntegerValue], [selection[1] unsignedIntegerValue]);
    NSUInteger first, last;
    [body getLineStart:&first end:NULL contentsEnd:NULL forRange:NSMakeRange(at.location, 0)];
    [body getLineStart:NULL end:NULL contentsEnd:&last forRange:NSMakeRange(NSMaxRange(at), 0)];
    if ([operation isEqual:@"prefix"]) {
        // Change complete lines in a single undo step. Keep the part after
        // the caret and remove a typed trigger, never the user's selection.
        NSString *prefix = text;
        NSRange lines = NSMakeRange(first, last - first);
        NSMutableString *raw = [[body substringWithRange:lines] mutableCopy];
        if (query)
            [raw deleteCharactersInRange:NSMakeRange(at.location - first, at.length)];
        NSArray *parts = [raw componentsSeparatedByString:@"\n"];
        NSMutableArray *changed = [NSMutableArray arrayWithCapacity:parts.count];
        NSRegularExpression *marker = [NSRegularExpression
            regularExpressionWithPattern:@"^(?:#{1,6} |[-*+] (?:\\[[ xX]\\] )?|[0-9]+\\. |> )"
                                 options:0
                                   error:nil];
        for (NSString *line in parts) {
            if ([prefix isEqual:@"> "]) {
                [changed
                    addObject:[line rangeOfString:@"^ {0,3}>" options:NSRegularExpressionSearch].location ==
                                      0
                                  ? line
                                  : [prefix stringByAppendingString:line]];
            } else {
                NSString *mark =
                    [prefix isEqual:@"1. "]
                        ? [NSString stringWithFormat:@"%lu. ", (unsigned long)changed.count + 1]
                        : prefix;
                NSString *plain = [marker stringByReplacingMatchesInString:line
                                                                   options:0
                                                                     range:NSMakeRange(0, line.length)
                                                              withTemplate:@""];
                [changed addObject:[mark stringByAppendingString:plain]];
            }
        }
        text = [changed componentsJoinedByString:@"\n"];
        caret = NSMakeRange(MAX(prefix.length, text.length - MIN(text.length, last - NSMaxRange(at))), 0);
        at = lines;
    } else if ([operation isEqual:@"multiline"] || [operation isEqual:@"divider"]) {
        NSString *before = @"";
        if (at.location > first)
            before = @"\n\n";
        else if (first && [operation isEqual:@"divider"]) {
            NSRange prev = [body lineRangeForRange:NSMakeRange(first - 1, 0)];
            if ([[body substringWithRange:prev]
                    stringByTrimmingCharactersInSet:NSCharacterSet.whitespaceAndNewlineCharacterSet]
                    .length)
                before = @"\n";
        }
        NSString *after = NSMaxRange(at) < last && ![text hasSuffix:@"\n"] ? @"\n\n" : @"";
        text = [NSString stringWithFormat:@"%@%@%@", before, text, after];
        caret.location += before.length;
    }
    [self cancelSuggestion];
    [self.window makeFirstResponder:self];
    [self write:text range:at];
    caret.location += at.location;
    if (NSMaxRange(caret) <= self.string.length) {
        self.selectedRange = caret;
        [self scrollRangeToVisible:caret];
    }
    if (command[@"prompt"])
        [self send:@"prepare" payload:command[@"prompt"]];
}
- (void)hide:(NSRange)range {
    if (!range.length)
        return;
    [self.textStorage addAttributes:@{
        NSForegroundColorAttributeName : NSColor.clearColor,
        NSFontAttributeName : [NSFont systemFontOfSize:0.01],
        NSKernAttributeName : @0,
        NSStrokeWidthAttributeName : @0
    }
                              range:range];
}
- (void)setColors {
    BOOL dark = [_config[@"dark"] boolValue];
    int theme = [_config[@"theme"] intValue];
    _paper = rgb(dark ? 0x22232a : 0xffffff);
    _ink = rgb(dark ? 0xdcdde7 : 0x393b45);
    _heading = rgb(dark ? 0xeff0f7 : 0x22232b);
    _purple = rgb(dark ? 0xb9adff : 0x6551d7);
    _accent = rgb(dark ? 0xb0a1ff : 0x735ce5);
    _quote = rgb(dark ? 0xb4b6c1 : 0x696d7b);
    _inlineFill = nil;
    if (![_config[@"source"] boolValue]) {
        if (theme == 0) {
            _ink = rgb(dark ? 0xe1d8f2 : 0x503e68);
            _heading = rgb(dark ? 0xc9b2ff : 0x6540b8);
            _accent = rgb(dark ? 0xb69bf5 : 0x7553ca);
            _quote = rgb(dark ? 0xe2c6f6 : 0x714188);
        } else if (theme == 3) {
            _paper = rgb(dark ? 0x262422 : 0xfcfaf5);
            _ink = rgb(dark ? 0xe3ded5 : 0x443c35);
            _heading = rgb(dark ? 0xf5f1e8 : 0x302b26);
            _accent = rgb(dark ? 0xdcb892 : 0x916041);
            _inlineFill = rgb(dark ? 0x35312e : 0xf3eee5);
        }
    }
    id themeData = _config[@"custom"];
    if ([themeData isKindOfClass:NSDictionary.class] && ![_config[@"source"] boolValue]) {
        id colors = themeData[dark ? @"dark" : @"light"];
        if ([colors isKindOfClass:NSDictionary.class]) {
            for (NSString *key in @[ @"paper", @"heading", @"text", @"accent", @"quote", @"code" ]) {
                NSString *hex = colors[key];
                if (![hex isKindOfClass:NSString.class] || hex.length != 7 || ![hex hasPrefix:@"#"])
                    continue;
                unsigned color;
                NSScanner *scanner = [NSScanner scannerWithString:[hex substringFromIndex:1]];
                if (![scanner scanHexInt:&color] || !scanner.isAtEnd)
                    continue;
                NSColor *value = rgb(color);
                if ([key isEqual:@"paper"])
                    _paper = value;
                if ([key isEqual:@"text"])
                    _ink = value;
                if ([key isEqual:@"heading"])
                    _heading = value;
                if ([key isEqual:@"accent"])
                    _accent = _purple = value;
                if ([key isEqual:@"quote"])
                    _quote = value;
                if ([key isEqual:@"code"])
                    _inlineFill = value;
            }
        }
    }
    NSColor *tone = theme == 0 || theme == 3 ? _accent : _purple;
    _inlineInk = [tone blendedColorWithFraction:.26 ofColor:_ink];
    _inlineFill = _inlineFill ?: [tone colorWithAlphaComponent:.09];
    _inlineBorder = [tone colorWithAlphaComponent:.13];
    self.backgroundColor = _paper;
    self.enclosingScrollView.backgroundColor = _paper;
    self.insertionPointColor = _accent;
    self.selectedTextAttributes =
        @{NSBackgroundColorAttributeName : [_accent colorWithAlphaComponent:0.20]};
}

static const CGFloat inlinePadding = .38;

// The delimiters remain in the backing store for selection, undo and saving.
// Give the invisible glyphs their share of the width before TextKit wraps.
- (NSRange)styleInlineCode:(NSRange)range edge:(NSUInteger)edge {
    NSTextStorage *storage = self.textStorage;
    NSFont *surrounding = [storage attribute:NSFontAttributeName
                                     atIndex:range.location
                              effectiveRange:NULL];
    if (!edge || 2 * edge >= range.length || surrounding.pointSize < 1)
        return NSMakeRange(0, 0);
    NSRange content = NSMakeRange(range.location + edge, range.length - 2 * edge);
    CGFloat em = surrounding.pointSize * .86;
    NSFont *font = [NSFont fontWithName:@"Menlo" size:em]
                       ?: [NSFont monospacedSystemFontOfSize:em weight:NSFontWeightRegular];
    [storage addAttributes:@{
        NSFontAttributeName : font,
        NSForegroundColorAttributeName : _inlineInk,
        NSLigatureAttributeName : @0,
        NSObliquenessAttributeName : @0,
        NSKernAttributeName : @0
    }
                     range:content];
    [self hide:NSMakeRange(range.location, edge)];
    [self hide:NSMakeRange(NSMaxRange(content), edge)];
    NSNumber *padding = @(em * inlinePadding);
    [storage addAttribute:NSKernAttributeName value:padding range:NSMakeRange(content.location - 1, 1)];
    [storage addAttribute:NSKernAttributeName value:padding range:NSMakeRange(NSMaxRange(content), 1)];
    return content;
}

// Use glyph baselines rather than paragraph boxes, which include the writing
// theme's leading and any extra space above a heading or below a quote.
- (void)layoutInlineCode:(NSRange)content {
    NSLayoutManager *lm = self.layoutManager;
    NSFont *font = [self.textStorage attribute:NSFontAttributeName
                                       atIndex:content.location
                                effectiveRange:NULL];
    CGFloat em = font.pointSize;
    CGFloat top = round(font.ascender) + em * .17;
    CGFloat height = top - round(font.descender) + em * .17;
    NSRange glyphs = [lm glyphRangeForCharacterRange:content actualCharacterRange:NULL];
    NSPoint origin = self.textContainerOrigin;
    for (NSUInteger i = glyphs.location; i < NSMaxRange(glyphs);) {
        NSRange lineGlyphs;
        NSRect line = [lm lineFragmentRectForGlyphAtIndex:i effectiveRange:&lineGlyphs];
        NSRange part = NSIntersectionRange(lineGlyphs, glyphs);
        if (!part.length)
            break;
        CGFloat baseline = NSMinY(line) + [lm locationForGlyphAtIndex:i].y;
        void (^addBox)(NSRect, BOOL *) = ^(NSRect rect, BOOL *stop) {
            (void)stop;
            if (rect.size.width <= 0)
                return;
            rect = NSInsetRect(rect, -em * inlinePadding, 0);
            rect.origin.y = baseline - top;
            rect.size.height = height;
            rect = NSOffsetRect(rect, origin.x, origin.y);
            // Half a point on each side keeps the entire 1 pt stroke inside.
            CGFloat radius = em * .32 - .5;
            [self.inlineBoxes addObject:[NSBezierPath bezierPathWithRoundedRect:NSInsetRect(rect, .5, .5)
                                                                        xRadius:radius
                                                                        yRadius:radius]];
        };
        [lm enumerateEnclosingRectsForGlyphRange:part
                        withinSelectedGlyphRange:NSMakeRange(NSNotFound, 0)
                                 inTextContainer:self.textContainer
                                      usingBlock:addBox];
        i = NSMaxRange(part);
    }
}

// Paint beneath the native selection, composition underline and caret.
- (void)drawViewBackgroundInRect:(NSRect)dirty {
    [super drawViewBackgroundInRect:dirty];
    for (NSDictionary *o in _ornaments) {
        if ([o[@"kind"] isEqual:@"callout"] && NSIntersectsRect(dirty, [o[@"panel"] rectValue]))
            paperCallout([o[@"panel"] rectValue], paperTint(o[@"style"], [_config[@"dark"] boolValue]));
    }
    if (!_inlineBoxes.count)
        return;
    [NSGraphicsContext saveGraphicsState];
    [_inlineFill setFill];
    [_inlineBorder setStroke];
    for (NSBezierPath *path in _inlineBoxes) {
        if (NSIntersectsRect(NSInsetRect(path.bounds, -.5, -.5), dirty)) {
            [path fill];
            [path stroke];
        }
    }
    [NSGraphicsContext restoreGraphicsState];
}

- (void)typeset {
    if (!_ready || !_config || self.hasMarkedText || _styling)
        return;
    // A live table field owns its selection until focus leaves the grid.
    for (NSView *grid in _cells)
        for (NSView *item in grid.subviews)
            if ([item isKindOfClass:PaperCell.class] && [(PaperCell *)item currentEditor])
                return;
    NSString *body = self.string;
    if (![_parsed[@"body"] isEqualToString:body])
        return;
    _styling = YES;
    [self setColors];
    CGFloat width = self.enclosingScrollView.contentSize.width;
    if ([_config[@"width"] doubleValue] > 0)
        width = [_config[@"width"] doubleValue];
    BOOL source = [_config[@"source"] boolValue];
    NSUInteger theme = [_config[@"theme"] integerValue];
    CGFloat base = [_config[@"size"] doubleValue];
    CGFloat margin = width < 505   ? 20
                     : width < 620 ? 26
                                   : MAX(32, MIN(86, [_config[@"viewport"] doubleValue] * 0.041));
    CGFloat maxWidth = [_config[@"focus"] boolValue] ? 740 : 776;
    margin = MAX(margin, (width - maxWidth) / 2.);
    BOOL preview = [_config[@"preview"] boolValue];
    if (preview)
        margin = 0;
    self.textContainerInset = NSMakeSize(round(margin), preview ? 27 : 37);
    _pageWidth = MAX(20, width - 2 * round(margin));
    self.textContainer.containerSize = NSMakeSize(_pageWidth, CGFLOAT_MAX);
    self.textContainer.lineFragmentPadding = 0;
    NSFont *font = paperDocumentFont(_config[@"font"], base);
    if (source)
        font = [NSFont monospacedSystemFontOfSize:base * 0.87 weight:NSFontWeightRegular];
    CGFloat leading = source ? 1.65 : theme == 3 ? 2 : theme == 2 ? 1.75 : 1.9;
    NSMutableParagraphStyle *normal = [NSMutableParagraphStyle new];
    normal.minimumLineHeight = normal.maximumLineHeight = base * leading;
    NSDictionary *attributes = @{
        NSFontAttributeName : font,
        NSForegroundColorAttributeName : _ink,
        NSKernAttributeName : @(source ? 0 : base * .015),
        NSParagraphStyleAttributeName : normal
    };
    NSTextStorage *storage = self.textStorage;
    [storage beginEditing];
    [storage setAttributes:attributes range:NSMakeRange(0, body.length)];
    [_ornaments removeAllObjects];
    for (NSView *v in _cells)
        [v removeFromSuperview];
    [_cells removeAllObjects];
    NSMutableDictionary *blocks = [NSMutableDictionary dictionary];
    NSMutableArray *captions = [NSMutableArray array];
    NSMutableArray<NSValue *> *inlineRanges = [NSMutableArray array];
    NSArray *spans = source ? @[] : _parsed[@"spans"];
    for (NSArray *s in spans) {
        NSRange r = span(s);
        if (!r.length || NSMaxRange(r) > body.length)
            continue;
        if ([s[0] isEqual:@"code"] || [s[0] isEqual:@"h"] || [s[0] isEqual:@"rule"] ||
            [s[0] isEqual:@"grid"])
            blocks[@(r.location)] = s;
        if ([s[0] isEqual:@"callout"] || [s[0] isEqual:@"definition"])
            blocks[@([body lineRangeForRange:r].location)] = s;
        if ([s[0] isEqual:@"image"] && [body lineRangeForRange:r].location == r.location) {
            NSImage *img = _assets[s[3][0]];
            if (img && img.size.width > 0 && img.size.height > 0)
                blocks[@(r.location)] = s;
        }
    }
    BOOL previousHeading = NO;
    NSUInteger lineNumber = 0;
    CGFloat sizes[][6] = {{2, 1.7, 1.41, 1.18, 1.03, .94},
                          {2, 1.7, 1.41, 1.18, 1.03, .94},
                          {2, 1.5, 1.3, 1.16, 1.06, 1},
                          {1.95, 1.46, 1.28, 1.16, 1.08, 1}};
    NSUInteger codeEnd = 0, tableEnd = 0, codeLine = 0;
    // Center each font's natural line box on the same axis. A fixed
    // baseline offset would lift small fonts too far.
    NSFont *calloutBody = [[NSFontManager sharedFontManager] convertFont:font
                                                                  toSize:paperCalloutBodySize(base)];
    CGFloat calloutLine = base * 1.7;
    CGFloat calloutInset = base * .5;
    CGFloat calloutLift = (calloutLine - [self.layoutManager defaultLineHeightForFont:calloutBody]) / 2;
    NSUInteger calloutEnd = 0, definitionEnd = 0;
    CGFloat noteIndent = 0;
    BOOL folded = NO;
    for (NSUInteger start = 0; start < body.length && !source; lineNumber++) {
        NSRange line = [body lineRangeForRange:NSMakeRange(start, 0)];
        NSUInteger end = NSMaxRange(line);
        if (end <= start)
            break;
        NSRange range = NSMakeRange(start, end - start - ([body characterAtIndex:end - 1] == '\n'));
        NSString *raw = [body substringWithRange:range];
        NSArray *s = blocks[@(start)];
        NSString *kind = s[0];
        BOOL heading = [kind isEqual:@"h"];
        NSMutableParagraphStyle *ps = [normal mutableCopy];
        CGFloat height = base * leading;
        NSFont *face = font;
        CGFloat tracking = base * .015;
        NSColor *ink = _ink;
        CGFloat bold = 0;
        CGFloat lift =
            raw.length && ![kind isEqual:@"image"] && ![kind isEqual:@"grid"] ? (heading ? 5.7 : 6.3) : 0;
        NSUInteger hide = 0;
        if (start < tableEnd) {
            height = .1;
            hide = range.length;
        } else if ([kind isEqual:@"grid"]) {
            tableEnd = NSMaxRange(span(s));
            hide = range.length;
            NSArray *rows = s[3];
            height = (rows.count - 1) * 47. + 8.;
            [captions addObject:@{
                @"kind" : kind,
                @"pos" : @(start),
                @"rows" : rows,
                @"line" : @(lineNumber),
                @"raw" : [body substringWithRange:span(s)]
            }];
        } else if ([kind isEqual:@"image"]) {
            NSImage *img = _assets[s[3][0]];
            CGFloat ratio = MIN(1., MIN(_pageWidth / img.size.width, 500. / img.size.height));
            NSSize imgSize = NSMakeSize(img.size.width * ratio, img.size.height * ratio);
            NSString *alt = s[3][1];
            height = imgSize.height + (alt.length ? 27.8 : 0) + 3;
            [captions addObject:@{
                @"kind" : kind,
                @"pos" : @(start),
                @"size" : [NSValue valueWithSize:imgSize],
                @"url" : s[3][0],
                @"alt" : alt
            }];
            hide = span(s).length;
        } else if ([kind isEqual:@"code"] && ([raw hasPrefix:@"```"] || [raw hasPrefix:@"~~~"])) {
            codeEnd = NSMaxRange(span(s));
            codeLine = 0;
            folded = [_folds containsObject:@(lineNumber)];
            NSString *lang = [[raw substringFromIndex:3]
                stringByTrimmingCharactersInSet:NSCharacterSet.whitespaceCharacterSet];
            NSUInteger tail =
                codeEnd > start ? [body lineRangeForRange:NSMakeRange(codeEnd - 1, 0)].location : codeEnd;
            BOOL closed =
                tail > start && [[body substringFromIndex:tail] hasPrefix:[raw substringToIndex:3]];
            NSString *code =
                codeEnd > end ? [body substringWithRange:NSMakeRange(end, (closed ? tail : codeEnd) - end)]
                              : @"";
            if ([code hasSuffix:@"\n"])
                code = [code substringToIndex:code.length - 1];
            [captions addObject:@{
                @"kind" : @"code",
                @"pos" : @(start),
                @"end" : @(codeEnd),
                @"line" : @(lineNumber),
                @"source" : code,
                @"fence" : raw,
                @"lang" : lang.length ? lang : @"纯文本",
                @"folded" : @(folded)
            }];
            height = 41;
            hide = range.length;
        } else if (start < codeEnd) {
            BOOL tail = NSMaxRange(range) >= codeEnd && ([raw hasPrefix:@"```"] || [raw hasPrefix:@"~~~"]);
            if (folded || tail) {
                hide = range.length;
                height = folded ? .1 : 13;
            } else {
                if (!codeLine)
                    ps.paragraphSpacingBefore = 12;
                height = base * 1.47;
                face = [NSFont monospacedSystemFontOfSize:base * 14 / 17 weight:NSFontWeightRegular];
                ps.firstLineHeadIndent = ps.headIndent = 51;
                ps.tailIndent = -16;
                tracking = 0;
                ink = rgb([_config[@"dark"] boolValue] ? 0xd2d2de : 0x494c57);
                [captions addObject:@{
                    @"kind" : @"number",
                    @"pos" : @(start),
                    @"number" : @(++codeLine),
                    @"length" : @(range.length)
                }];
            }
        } else if ([kind isEqual:@"callout"] || start < calloutEnd) {
            if ([kind isEqual:@"callout"]) {
                calloutEnd = NSMaxRange(span(s));
                hide = range.length;
                // The hidden source header doubles as top padding. The visible title
                // and icon sit beside the first line of content.
                height = end >= calloutEnd ? calloutLine + 2 * calloutInset : calloutInset;
                [captions addObject:@{
                    @"kind" : kind,
                    @"pos" : @(start),
                    @"style" : s[3],
                    @"font" : font,
                    @"rowHeight" : @(calloutLine + 2 * calloutInset),
                    @"range" : [NSValue valueWithRange:span(s)]
                }];
            } else {
                while (hide < raw.length && [raw characterAtIndex:hide] == ' ')
                    hide++;
                if (hide < raw.length && [raw characterAtIndex:hide] == '>') {
                    hide++;
                    if (hide < raw.length && [raw characterAtIndex:hide] == ' ')
                        hide++;
                } else {
                    hide = 0;
                }
                height = range.length == hide && end < calloutEnd ? base * .65 : calloutLine;
            }
            face = calloutBody;
            lift = calloutLift;
            ps.firstLineHeadIndent = ps.headIndent = base * 4.6;
            ps.tailIndent = -base * .85;
            if (end >= calloutEnd && ![kind isEqual:@"callout"])
                ps.paragraphSpacing = calloutInset;
        } else if ([kind isEqual:@"definition"] || start < definitionEnd) {
            if ([kind isEqual:@"definition"]) {
                definitionEnd = NSMaxRange(span(s));
                hide = span(s).location - start + [s[3][@"prefix"] unsignedIntegerValue];
                id n = s[3][@"number"];
                NSString *label = n == NSNull.null ? @"未引用" : [NSString stringWithFormat:@"%@.", n];
                noteIndent =
                    [label sizeWithAttributes:@{NSFontAttributeName : [NSFont systemFontOfSize:13]}].width +
                    13;
                [captions addObject:@{@"kind" : kind, @"pos" : @(start), @"label" : label}];
            } else if ([raw hasPrefix:@"    "]) {
                hide = 4;
            }
            ps.firstLineHeadIndent = ps.headIndent = noteIndent;
            height = base * (raw.length ? 1.65 : .55);
            face = [NSFont fontWithName:font.fontName size:base * .91] ?: font;
            ink = _quote;
        } else if (!raw.length) {
            height = base * (previousHeading ? .60 : 1.03);
        } else if (heading) {
            NSInteger level = [s[3] integerValue];
            CGFloat sz = base * sizes[MIN(theme, 3)][level - 1];
            BOOL title = start == 0 && level == 1 && theme < 2;
            if (title)
                sz *= 1.18;
            face = [[NSFontManager sharedFontManager] convertFont:font toSize:sz];
            tracking = (level == 1 ? .06 : .025) * sz;
            ink = _heading;
            bold = level <= 4 ? -3.6 : -1.7;
            ps.paragraphSpacingBefore = start ? .47 * sz : 0;
            height = sz * (level == 1 && theme < 2 ? 1.4 : 1.45);
            ps.paragraphSpacing = title ? 12 : .08 * sz;
            if (title)
                ps.alignment = NSTextAlignmentCenter;
            if (title)
                [captions addObject:@{@"kind" : @"title", @"pos" : @(start)}];
            while (hide < raw.length && [raw characterAtIndex:hide] == '#')
                hide++;
            if (hide && hide < raw.length && [raw characterAtIndex:hide] == ' ')
                hide++;
        } else if ([raw hasPrefix:@">"]) {
            while (hide < raw.length &&
                   ([raw characterAtIndex:hide] == '>' || [raw characterAtIndex:hide] == ' '))
                hide++;
            ps.firstLineHeadIndent = ps.headIndent = theme < 2 ? 49 : 18;
            ps.tailIndent = -20;
            ink = _quote;
            height = base * 1.6;
            ps.paragraphSpacingBefore = ps.paragraphSpacing = theme < 2 ? 19 : 8;
            [captions addObject:@{@"kind" : @"quote", @"pos" : @(start), @"length" : @(range.length)}];
        } else if ([kind isEqual:@"rule"]) {
            height = base * 1.72;
            hide = raw.length;
            [captions addObject:@{@"kind" : kind, @"pos" : @(start)}];
        } else {
            NSUInteger indent = 0;
            while (indent < raw.length && [raw characterAtIndex:indent] == ' ')
                indent++;
            NSString *item = [raw substringFromIndex:indent];
            if ([item hasPrefix:@"- "] || [item hasPrefix:@"* "] || [item hasPrefix:@"+ "]) {
                BOOL task = item.length >= 6 && [item characterAtIndex:2] == '[' &&
                            [item characterAtIndex:4] == ']';
                BOOL done = task && [item characterAtIndex:3] != ' ';
                CGFloat inset = floor(indent / 2.) * base * 1.74;
                hide = indent + (task ? 6 : 2);
                height = base * 1.97;
                ps.firstLineHeadIndent = ps.headIndent = inset + base * (task ? 1.6 : 1.32);
                [captions addObject:@{
                    @"kind" : task ? @"task" : @"bullet",
                    @"pos" : @(start + indent + (task ? 3 : 0)),
                    @"indent" : @(inset),
                    @"done" : @(done)
                }];
                if (done)
                    [storage addAttribute:NSStrikethroughStyleAttributeName value:@1 range:range];
            }
        }
        if (preview && lineNumber == 2)
            ps.paragraphSpacingBefore = 8;
        previousHeading = heading;
        ps.minimumLineHeight = ps.maximumLineHeight = height;
        [storage addAttributes:@{
            NSFontAttributeName : face,
            NSParagraphStyleAttributeName : ps,
            NSKernAttributeName : @(tracking),
            NSForegroundColorAttributeName : ink,
            NSStrokeWidthAttributeName : @(bold),
            NSBaselineOffsetAttributeName : @(lift)
        }
                         range:line];
        [self hide:NSMakeRange(start, MIN(hide, range.length))];
        start = end;
    }
    for (NSArray *s in spans) {
        NSString *kind = s[0];
        NSRange range = span(s);
        if (!range.length || NSMaxRange(range) > body.length)
            continue;
        NSUInteger trim = 0;
        if ([kind isEqual:@"highlight"] && range.length > 4) {
            trim = 2;
            [storage addAttribute:NSBackgroundColorAttributeName
                            value:paperHighlight([_config[@"dark"] boolValue])
                            range:NSMakeRange(range.location + 2, range.length - 4)];
        } else if ([kind isEqual:@"reference"]) {
            [self hide:range];
            NSFont *small = [NSFont systemFontOfSize:MAX(10, base * .7) weight:NSFontWeightSemibold];
            CGFloat width =
                [[s[3] stringValue] sizeWithAttributes:@{NSFontAttributeName : small}].width + 5;
            [storage addAttribute:NSKernAttributeName value:@(width) range:NSMakeRange(range.location, 1)];
            [captions addObject:@{
                @"kind" : kind,
                @"pos" : @(range.location),
                @"number" : s[3],
                @"font" : small,
                @"width" : @(width),
                @"range" : [NSValue valueWithRange:range]
            }];
        } else if ([kind isEqual:@"bold"]) {
            [storage addAttributes:@{
                NSStrokeWidthAttributeName : @(-3.2),
                NSForegroundColorAttributeName : _purple
            }
                             range:range];
            trim = 2;
        } else if ([kind isEqual:@"italic"]) {
            [storage
                addAttributes:@{NSObliquenessAttributeName : @.18, NSForegroundColorAttributeName : _accent}
                        range:range];
            trim = 1;
        } else if ([kind isEqual:@"strike"]) {
            [storage addAttribute:NSStrikethroughStyleAttributeName value:@1 range:range];
            trim = 2;
        } else if ([kind isEqual:@"inline"]) {
            NSRange content = [self styleInlineCode:range edge:[s[3] unsignedIntegerValue]];
            if (content.length)
                [inlineRanges addObject:[NSValue valueWithRange:content]];
        } else if ([kind isEqual:@"link"]) {
            [storage addAttributes:@{
                NSUnderlineStyleAttributeName : @1,
                NSForegroundColorAttributeName : _purple,
                @"PaperLink" : s[3]
            }
                             range:range];
            NSRange bracket = [body rangeOfString:@"](" options:NSBackwardsSearch range:range];
            if (bracket.location != NSNotFound) {
                [self hide:NSMakeRange(range.location, 1)];
                [self hide:NSMakeRange(bracket.location, NSMaxRange(range) - bracket.location)];
            }
        }
        if (trim && range.length >= trim * 2) {
            [self hide:NSMakeRange(range.location, trim)];
            [self hide:NSMakeRange(NSMaxRange(range) - trim, trim)];
        }
    }
    static NSRegularExpression *tokens;
    static dispatch_once_t once;
    dispatch_once(&once, ^{
        tokens = [NSRegularExpression
            regularExpressionWithPattern:
                @"(//.*$|# "
                @".*$)|(\"[^\"]*\"|'[^']*')|\\b(import|from|return|if|else|for|in|while|fn|let|def|const|"
                @"var|class|function|async|await|pub|struct|export|use|match|impl|as)\\b|\\b(\\d+|true|"
                @"false|null|None|True|False)\\b"
                                 options:0
                                   error:NULL];
    });
    BOOL dark = [_config[@"dark"] boolValue];
    NSArray *colors = @[
        rgb(dark ? 0xa2a4b2 : 0x797d8a), rgb(dark ? 0x79d9bc : 0x127361), rgb(dark ? 0xc1afff : 0x6746b7),
        rgb(dark ? 0xefb77a : 0xaa651f)
    ];
    for (NSDictionary *o in captions)
        if ([o[@"kind"] isEqual:@"number"]) {
            NSRange range =
                NSMakeRange([o[@"pos"] unsignedIntegerValue], [o[@"length"] unsignedIntegerValue]);
            [tokens enumerateMatchesInString:body
                                     options:0
                                       range:range
                                  usingBlock:^(NSTextCheckingResult *m, NSMatchingFlags flags, BOOL *stop) {
                                      (void)flags;
                                      (void)stop;
                                      for (NSUInteger i = 1; i < m.numberOfRanges; i++)
                                          if ([m rangeAtIndex:i].location != NSNotFound) {
                                              [storage addAttribute:NSForegroundColorAttributeName
                                                              value:colors[i - 1]
                                                              range:m.range];
                                              break;
                                          }
                                  }];
        }
    [storage endEditing];
    self.typingAttributes = attributes;
    [self.layoutManager ensureLayoutForTextContainer:self.textContainer];
    [_inlineBoxes removeAllObjects];
    for (NSValue *range in inlineRanges)
        [self layoutInlineCode:range.rangeValue];
    for (NSDictionary *o in captions)
        [self place:o];
    [self.window invalidateCursorRectsForView:self];
    _styling = NO;
    self.needsDisplay = YES;
}
- (void)place:(NSDictionary *)o {
    NSUInteger start = [o[@"pos"] unsignedIntegerValue];
    if (start >= self.string.length)
        return;
    NSLayoutManager *lm = self.layoutManager;
    NSRect box = [lm lineFragmentRectForGlyphAtIndex:[lm glyphIndexForCharacterAtIndex:start]
                                      effectiveRange:NULL];
    box.origin.x = self.textContainerOrigin.x;
    box.origin.y += self.textContainerOrigin.y;
    box.size.width = _pageWidth;
    NSString *kind = o[@"kind"];
    CGFloat middle = NSMidY(box);
    if ([kind isEqual:@"callout"]) {
        NSRange r = [o[@"range"] rangeValue];
        NSUInteger last = [lm glyphIndexForCharacterAtIndex:NSMaxRange(r) - 1];
        NSRect end = [lm lineFragmentRectForGlyphAtIndex:last effectiveRange:NULL];
        NSRect bg = box;
        bg.size.height = NSMaxY(end) + self.textContainerOrigin.y - NSMinY(box);
        // TextKit omits paragraphSpacing after the last paragraph of a file
        // that has no final newline. Keep the same inset as an interior block.
        if (NSMaxRange(r) == self.string.length) {
            NSParagraphStyle *finalStyle = [self.textStorage attribute:NSParagraphStyleAttributeName
                                                               atIndex:NSMaxRange(r) - 1
                                                        effectiveRange:NULL];
            bg.size.height += finalStyle.paragraphSpacing;
        }
        NSMutableDictionary *item = o.mutableCopy;
        item[@"panel"] = [NSValue valueWithRect:bg];
        CGFloat em = [_config[@"size"] doubleValue];
        box.size.width = em * 4.6;
        box.size.height = MIN(bg.size.height, [o[@"rowHeight"] doubleValue]);
        item[@"rect"] = [NSValue valueWithRect:box];
        [_ornaments addObject:item];
        return;
    } else if ([kind isEqual:@"reference"]) {
        NSUInteger g = [lm glyphIndexForCharacterAtIndex:start];
        NSPoint pos = [lm locationForGlyphAtIndex:g];
        box.origin.x += pos.x;
        box.size.width = [o[@"width"] doubleValue];
        box.size.height = [o[@"font"] pointSize] + 6;
    } else if ([kind isEqual:@"code"]) {
        NSUInteger last = [o[@"end"] unsignedIntegerValue] - 1;
        NSRect end = [lm lineFragmentRectForGlyphAtIndex:[lm glyphIndexForCharacterAtIndex:last]
                                          effectiveRange:NULL];
        NSRect bg = box;
        bg.size.height = NSMaxY(end) + self.textContainerOrigin.y - box.origin.y;
        [_ornaments addObject:@{@"kind" : @"frame", @"rect" : [NSValue valueWithRect:bg]}];
        box.size.height = 41;
    } else if ([kind isEqual:@"title"]) {
        box = NSMakeRect(round(NSMidX(box) - 20), NSMaxY(box) - 4, 40, 4);
    } else if ([kind isEqual:@"image"]) {
        NSSize size = [o[@"size"] sizeValue];
        box = NSMakeRect(NSMidX(box) - size.width / 2, box.origin.y, size.width, size.height);
    } else if ([kind isEqual:@"quote"]) {
        NSRange range = NSMakeRange(start, [o[@"length"] unsignedIntegerValue]);
        NSRect text = [lm boundingRectForGlyphRange:[lm glyphRangeForCharacterRange:range
                                                               actualCharacterRange:NULL]
                                    inTextContainer:self.textContainer];
        box.size.height = MAX(box.size.height, NSMaxY(text) + self.textContainerOrigin.y - box.origin.y);
        if (NSMaxRange(range) == self.string.length)
            box.size.height += 19.;
        // TextKit includes the paragraph spacing in the line fragment.
    } else if ([kind isEqual:@"bullet"] || [kind isEqual:@"task"]) {
        CGFloat size = [kind isEqual:@"task"] ? 16 : 6.5;
        box = NSMakeRect(box.origin.x + [o[@"indent"] doubleValue] + 4, middle - size / 2, size, size);
    } else if ([kind isEqual:@"grid"]) {
        NSArray *rows = o[@"rows"];
        NSUInteger count = [rows[0] count], first = [o[@"line"] unsignedIntegerValue];
        CGFloat w = _pageWidth / MAX(1, count), h = 47;
        NSView *grid = [[NSView alloc]
            initWithFrame:NSMakeRect(box.origin.x, box.origin.y, _pageWidth, (rows.count - 1) * h + 2)];
        grid.wantsLayer = YES;
        grid.layer.cornerRadius = 8;
        grid.layer.masksToBounds = YES;
        grid.layer.borderWidth = 1;
        BOOL night = [_config[@"dark"] boolValue];
        NSColor *line = rgb(night ? 0x393b49 : 0xe3e3eb);
        grid.layer.borderColor = line.CGColor;
        __weak PaperText *weakSelf = self;
        __weak NSView *weakGrid = grid;
        NSMutableArray *widths = [NSMutableArray array];
        NSArray *known = _widths[@(first)];
        for (NSUInteger c = 0; c < count; c++)
            [widths addObject:@(known.count == count ? [known[c] doubleValue] * _pageWidth : w)];
        NSFont *face = [NSFont fontWithName:[_config[@"font"] componentsSeparatedByString:@", "].lastObject
                                       size:16]
                           ?: [NSFont systemFontOfSize:16];
        for (NSUInteger r = 0; r < rows.count; r++) {
            if (r == 1)
                continue;
            for (NSUInteger c = 0; c < [rows[r] count]; c++) {
                PaperCell *cell = [[PaperCell alloc]
                    initWithFrame:NSMakeRect(0, grid.bounds.size.height - (r ? r : 1) * h - 1, w, h)];
                [cell setAccessibilityIdentifier:[NSString stringWithFormat:@"table-%@-%lu-%lu", o[@"line"],
                                                                            (unsigned long)r,
                                                                            (unsigned long)c]];
                cell.tag = c;
                cell.bordered = NO;
                cell.bezeled = NO;
                cell.drawsBackground = NO;
                cell.focusRingType = NSFocusRingTypeNone;
                cell.wantsLayer = YES;
                cell.layer.backgroundColor = (r ? _paper : rgb(night ? 0x292a33 : 0xf5f5f9)).CGColor;
                cell.layer.borderWidth = .5;
                cell.layer.borderColor = line.CGColor;
                cell.font = face;
                cell.textColor = r ? _ink : rgb(night ? 0xd2d2de : 0x494c57);
                cell.stringValue = rows[r][c];
                cell.delegate = cell;
                cell.cell.usesSingleLineMode = YES;
                cell.lineBreakMode = NSLineBreakByTruncatingTail;
                cell.choose = ^(BOOL menu) {
                    PaperText *text = weakSelf;
                    if (!text)
                        return;
                    NSUInteger a = indexAt(text.string, first, 0),
                               b = indexAt(text.string, first + rows.count, 0);
                    NSString *raw = [text.string substringWithRange:NSMakeRange(a, b - a)];
                    if ([raw hasSuffix:@"\n"])
                        raw = [raw substringToIndex:raw.length - 1];
                    [text send:@"grid"
                        payload:@{
                            @"row" : @(r),
                            @"column" : @(c),
                            @"line" : @(first),
                            @"raw" : raw,
                            @"menu" : @(menu)
                        }];
                };
                cell.update = ^(NSString *value) {
                    PaperText *text = weakSelf;
                    if (!text || !text.ready || text.styling || !text.editable)
                        return;
                    NSRange edit = cellRange(text.string, first + r, c);
                    NSString *next = escapedCell(value);
                    if (edit.location == NSNotFound || [[text.string substringWithRange:edit] isEqual:next])
                        return;
                    if ([text shouldChangeTextInRange:edit replacementString:next]) {
                        [text.textStorage replaceCharactersInRange:edit withString:next];
                        [text didChangeText];
                    }
                };
                cell.finish = ^(NSInteger movement) {
                    NSInteger n = (r ? r - 1 : 0) * count + c;
                    if (movement == NSTabTextMovement)
                        n++;
                    else if (movement == NSBacktabTextMovement)
                        n--;
                    else if (movement == NSReturnTextMovement)
                        n += count;
                    else
                        n = -1;
                    if (n >= 0 && (NSUInteger)n < (rows.count - 1) * count) {
                        [weakGrid.window makeFirstResponder:weakGrid.subviews[n]];
                    } else if (movement == NSReturnTextMovement || movement == NSTabTextMovement) {
                        [weakSelf.window makeFirstResponder:weakSelf];
                    }
                };
                [grid addSubview:cell];
            }
        }
        void (^arrange)(void) = ^{
            NSView *table = weakGrid;
            CGFloat x = 0;
            for (NSUInteger c = 0; c < count; c++) {
                CGFloat width = [widths[c] doubleValue];
                for (NSView *child in table.subviews) {
                    if (([child isKindOfClass:PaperDivider.class] ? [(PaperDivider *)child column]
                                                                  : child.tag) != (NSInteger)c)
                        continue;
                    NSRect frame = child.frame;
                    if ([child isKindOfClass:PaperDivider.class])
                        frame.origin.x = round(x + width) - 3;
                    else {
                        frame.origin.x = round(x);
                        frame.size.width = round(x + width) - frame.origin.x;
                    }
                    child.frame = frame;
                }
                x += width;
            }
        };
        for (NSUInteger c = 0; c + 1 < count; c++) {
            PaperDivider *divider =
                [[PaperDivider alloc] initWithFrame:NSMakeRect(0, 0, 6, grid.frame.size.height)];
            divider.column = c;
            divider.resize = ^(CGFloat delta, BOOL reset) {
                if (reset) {
                    for (NSUInteger i = 0; i < count; i++)
                        widths[i] = @(w);
                } else {
                    CGFloat left = [widths[c] doubleValue], right = [widths[c + 1] doubleValue],
                            min = MIN(88, w * .6);
                    CGFloat change = MIN(right - min, MAX(min - left, delta));
                    widths[c] = @(left + change);
                    widths[c + 1] = @(right - change);
                }
                NSMutableArray *ratios = [NSMutableArray array];
                for (NSNumber *width in widths)
                    [ratios addObject:@(width.doubleValue / (w * count))];
                weakSelf.widths[@(first)] = ratios;
                arrange();
            };
            [grid addSubview:divider];
        }
        arrange();
        [self addSubview:grid];
        [_cells addObject:grid];
        return;
    }
    NSMutableDictionary *item = o.mutableCopy;
    item[@"rect"] = [NSValue valueWithRect:box];
    [_ornaments addObject:item];
}
- (void)drawRect:(NSRect)dirty {
    CGContextRef ctx = NSGraphicsContext.currentContext.CGContext;
    CGContextSaveGState(ctx);
    CGContextSetShouldSmoothFonts(ctx, false);
    [super drawRect:dirty];
    CGContextRestoreGState(ctx);
    for (NSDictionary *o in _ornaments) {
        NSRect r = [o[@"rect"] rectValue];
        if (!NSIntersectsRect(NSInsetRect(r, -8, -32), dirty))
            continue;
        NSString *kind = o[@"kind"];
        [_accent setFill];
        if ([kind isEqual:@"callout"]) {
            NSDictionary *style = o[@"style"];
            CGFloat em = [_config[@"size"] doubleValue];
            NSColor *tint = paperTint(style, [_config[@"dark"] boolValue]);
            paperCalloutIcon(style[@"symbol"], tint, NSMakePoint(NSMinX(r) + em * 1.3, NSMidY(r)), em);
            NSDictionary *attrs = paperTitleAttributes(o[@"font"], tint);
            NSString *title = style[@"title"];
            [title drawAtPoint:NSMakePoint(NSMinX(r) + em * 2.1,
                                           NSMidY(r) -
                                               [self.layoutManager defaultLineHeightForFont:o[@"font"]] / 2)
                withAttributes:attrs];
        } else if ([kind isEqual:@"reference"]) {
            [[o[@"number"] stringValue] drawAtPoint:NSMakePoint(NSMinX(r) + 2, NSMinY(r) + 2)
                                     withAttributes:@{
                                         NSFontAttributeName : o[@"font"],
                                         NSForegroundColorAttributeName : _purple
                                     }];
        } else if ([kind isEqual:@"definition"]) {
            [o[@"label"] drawAtPoint:NSMakePoint(NSMinX(r), NSMidY(r) - 8)
                      withAttributes:@{
                          NSFontAttributeName : [NSFont systemFontOfSize:13 weight:NSFontWeightMedium],
                          NSForegroundColorAttributeName : _quote
                      }];
        } else if ([kind isEqual:@"frame"]) {
            NSBezierPath *panel = [NSBezierPath bezierPathWithRoundedRect:NSInsetRect(r, .5, .5)
                                                                  xRadius:11
                                                                  yRadius:11];
            [[_ink colorWithAlphaComponent:.036] setFill];
            [panel fill];
            [[_ink colorWithAlphaComponent:.14] setStroke];
            [panel stroke];
        } else if ([kind isEqual:@"code"]) {
            BOOL dark = [_config[@"dark"] boolValue];
            NSColor *ink = rgb(dark ? 0xb4b6c1 : 0x696d7b);
            for (int i = 0; i < 3; i++) {
                [rgb(((unsigned[]){0xff6058, 0xffbd44, 0x29c840})[i]) setFill];
                [[NSBezierPath bezierPathWithOvalInRect:NSMakeRect(r.origin.x + 16 + 18 * i,
                                                                   r.origin.y + 15, 11, 11)] fill];
            }
            NSDictionary *attrs =
                @{NSFontAttributeName : [NSFont systemFontOfSize:13], NSForegroundColorAttributeName : ink};
            NSString *title = [o[@"lang"] stringByAppendingString:@"  ⌄"];
            if (title.length > 20)
                title = [title substringToIndex:20];
            [title drawAtPoint:NSMakePoint(NSMidX(r) - [title sizeWithAttributes:attrs].width / 2,
                                           r.origin.y + 12)
                withAttributes:attrs];
            [[o[@"folded"] boolValue] ? @"⧉    ›" : @"⧉    ⌄"
                   drawAtPoint:NSMakePoint(NSMaxX(r) - 57, r.origin.y + 12)
                withAttributes:attrs];
            if (![o[@"folded"] boolValue]) {
                [[ink colorWithAlphaComponent:.15] setFill];
                NSRectFill(NSMakeRect(r.origin.x + 1, NSMaxY(r) - 1, r.size.width - 2, 1));
            }
        } else if ([kind isEqual:@"number"]) {
            NSDictionary *attrs = @{
                NSFontAttributeName : [NSFont monospacedSystemFontOfSize:12 weight:NSFontWeightRegular],
                NSForegroundColorAttributeName : rgb(0x9599a6)
            };
            NSString *n = [o[@"number"] stringValue];
            [n drawAtPoint:NSMakePoint(r.origin.x + 34 - [n sizeWithAttributes:attrs].width, NSMaxY(r) - 21)
                withAttributes:attrs];
        } else if ([kind isEqual:@"title"]) {
            NSColor *soft = [_accent blendedColorWithFraction:.52 ofColor:NSColor.whiteColor];
            NSBezierPath *underline = [NSBezierPath bezierPathWithRoundedRect:r xRadius:2 yRadius:2];
            if ([_config[@"dark"] boolValue]) {
                [NSGraphicsContext saveGraphicsState];
                NSShadow *shadow = [NSShadow new];
                shadow.shadowColor = _accent;
                shadow.shadowBlurRadius = 5;
                shadow.shadowOffset = NSZeroSize;
                [shadow set];
                [underline fill];
                [NSGraphicsContext restoreGraphicsState];
            } else {
                NSGradient *gradient = [[NSGradient alloc] initWithColors:@[ soft, _accent, soft ]];
                [gradient drawInBezierPath:underline angle:0];
            }
        } else if ([kind isEqual:@"quote"]) {
            r = NSInsetRect(r, .5, .5);
            NSBezierPath *path = [NSBezierPath bezierPathWithRoundedRect:r xRadius:16 yRadius:16];
            [[_accent colorWithAlphaComponent:.04] setFill];
            [path fill];
            [[_accent colorWithAlphaComponent:.20] setStroke];
            [path stroke];
            [NSGraphicsContext saveGraphicsState];
            NSAffineTransform *rotation = [NSAffineTransform transform];
            [rotation translateXBy:r.origin.x + 24 yBy:r.origin.y + 28];
            [rotation rotateByDegrees:30];
            [rotation concat];
            [@"✨" drawAtPoint:NSMakePoint(-10, -10)
                withAttributes:@{NSFontAttributeName : [NSFont systemFontOfSize:20]}];
            [NSGraphicsContext restoreGraphicsState];
        } else if ([kind isEqual:@"bullet"]) {
            [[NSBezierPath bezierPathWithOvalInRect:r] fill];
        } else if ([kind isEqual:@"task"]) {
            [_accent setStroke];
            NSBezierPath *path = [NSBezierPath bezierPathWithRoundedRect:r xRadius:4 yRadius:4];
            [path stroke];
            if ([o[@"done"] boolValue]) {
                [path fill];
                [@"✓" drawAtPoint:NSMakePoint(r.origin.x + 2, r.origin.y)
                    withAttributes:@{NSForegroundColorAttributeName : NSColor.whiteColor}];
            }
        } else if ([kind isEqual:@"rule"]) {
            [[_accent colorWithAlphaComponent:.3] setFill];
            NSRectFill(NSMakeRect(r.origin.x, NSMidY(r), r.size.width, 1));
        } else if ([kind isEqual:@"image"]) {
            NSImage *img = _assets[o[@"url"]];
            [NSGraphicsContext saveGraphicsState];
            [[NSBezierPath bezierPathWithRoundedRect:r xRadius:10 yRadius:10] addClip];
            [img drawInRect:r
                      fromRect:NSZeroRect
                     operation:NSCompositingOperationSourceOver
                      fraction:1
                respectFlipped:YES
                         hints:nil];
            [NSGraphicsContext restoreGraphicsState];
            NSDictionary *attrs = @{
                NSFontAttributeName : [NSFont systemFontOfSize:13],
                NSForegroundColorAttributeName : rgb(0x797d8a)
            };
            NSString *alt = o[@"alt"];
            [alt drawAtPoint:NSMakePoint(NSMidX(r) - [alt sizeWithAttributes:attrs].width * .5,
                                         NSMaxY(r) + 7)
                withAttributes:attrs];
        }
    }
}
@end

NSView *paper_editor_create(void *context, Emit emit) NS_RETURNS_RETAINED {
    PaperScroll *scroll = [[PaperScroll alloc] initWithFrame:NSMakeRect(0, 0, 780, 680)];
    scroll.borderType = NSNoBorder;
    scroll.hasVerticalScroller = YES;
    scroll.autohidesScrollers = YES;
    scroll.scrollerStyle = NSScrollerStyleOverlay;
    PaperText *text = [[PaperText alloc] initWithFrame:scroll.bounds];
    text.context = context;
    text.emit = emit;
    text.ornaments = [NSMutableArray array];
    text.inlineBoxes = [NSMutableArray array];
    text.cells = [NSMutableArray array];
    text.widths = [NSMutableDictionary dictionary];
    text.folds = [NSMutableSet set];
    text.history = [NSUndoManager new];
    text.history.levelsOfUndo = 150;
    text.delegate = text;
    // NSH routes standard Edit roles through its own selection system. Only
    // claim the shortcut when this native view actually owns the keyboard.
    __weak PaperText *weakText = text;
    text.editKeys = [NSEvent
        addLocalMonitorForEventsMatchingMask:NSEventMaskKeyDown
                                     handler:^NSEvent *(NSEvent *event) {
                                         PaperText *target = weakText;
                                         if (!target || event.window != target.window ||
                                             target.window.firstResponder != target ||
                                             target.hasMarkedText || !target.editable)
                                             return event;
                                         NSEventModifierFlags modifiers =
                                             event.modifierFlags &
                                             NSEventModifierFlagDeviceIndependentFlagsMask;
                                         if (modifiers == NSEventModifierFlagCommand) {
                                             NSString *key =
                                                 event.charactersIgnoringModifiers.lowercaseString;
                                             if ([key isEqual:@"a"]) {
                                                 [target selectAll:nil];
                                                 [target report];
                                                 return nil;
                                             }
                                             if ([key isEqual:@"c"]) {
                                                 [target copy:nil];
                                                 return nil;
                                             }
                                             if ([key isEqual:@"x"]) {
                                                 [target cut:nil];
                                                 return nil;
                                             }
                                             if ([key isEqual:@"v"]) {
                                                 [target paste:nil];
                                                 return nil;
                                             }
                                             if ([key isEqual:@"z"]) {
                                                 [target.history undo];
                                                 return nil;
                                             }
                                         } else if (modifiers == (NSEventModifierFlagShift |
                                                                  NSEventModifierFlagCommand) &&
                                                    [event.charactersIgnoringModifiers.lowercaseString
                                                        isEqual:@"z"]) {
                                             [target.history redo];
                                             return nil;
                                         }
                                         return event;
                                     }];
    text.richText = NO;
    text.allowsUndo = YES;
    text.usesFindPanel = NO;
    text.automaticQuoteSubstitutionEnabled = NO;
    text.automaticDashSubstitutionEnabled = NO;
    text.automaticLinkDetectionEnabled = NO;
    text.automaticTextReplacementEnabled = NO;
    text.automaticSpellingCorrectionEnabled = NO;
    text.continuousSpellCheckingEnabled = NO;
    text.verticallyResizable = YES;
    text.horizontallyResizable = NO;
    text.autoresizingMask = NSViewWidthSizable;
    text.textContainer.widthTracksTextView = NO;
    text.textContainer.heightTracksTextView = NO;
    text.minSize = NSMakeSize(0, scroll.contentSize.height);
    text.maxSize = NSMakeSize(CGFLOAT_MAX, CGFLOAT_MAX);
    scroll.documentView = text;
    return scroll;
}
void paper_editor_detach(PaperScroll *scroll) {
    PaperText *text = scroll.documentView;
    if (text.editKeys)
        [NSEvent removeMonitor:text.editKeys];
    text.editKeys = nil;
    text.emit = NULL;
    text.context = NULL;
    text.delegate = nil;
    [text.history removeAllActions];
}
bool paper_editor_focus(PaperScroll *scroll) {
    if (!scroll.window)
        return false;
    return [scroll.window makeFirstResponder:scroll.documentView];
}
void paper_editor_command(PaperScroll *scroll, NSString *name, NSData *data) {
    PaperText *text = scroll.documentView;
    id arg = [NSJSONSerialization JSONObjectWithData:data options:NSJSONReadingFragmentsAllowed error:NULL];
    if ([name isEqual:@"initial"]) {
        text.ready = NO;
        for (NSView *grid in text.cells)
            [grid removeFromSuperview];
        [text.cells removeAllObjects];
        text.identity = arg[0];
        [text.widths removeAllObjects];
        [text.folds removeAllObjects];
        [text unmarkText];
        text.completion = NSMakeRange(0, 0);
        text.string = arg[1];
        [text.history removeAllActions];
        text.ready = YES;
        text.selectedRange = NSMakeRange(0, 0);
        text.wantsFocus = ![text.identity isEqual:@"specimen"] && !paper_editor_focus(scroll);
        [text typeset];
        [text scrollRangeToVisible:NSMakeRange(0, 0)];
        [text report];
    } else if ([name isEqual:@"document"]) {
        text.parsed = arg;
        [text typeset];
    } else if ([name isEqual:@"assets"]) {
        NSMutableDictionary *images = [NSMutableDictionary dictionary];
        for (NSString *key in arg) {
            NSData *bytes = [[NSData alloc] initWithBase64EncodedString:arg[key] options:0];
            NSImage *img = [[NSImage alloc] initWithData:bytes];
            if (img) {
                NSImageRep *rep = img.representations.firstObject;
                if (rep.pixelsWide > 0 && rep.pixelsHigh > 0)
                    img.size = NSMakeSize(rep.pixelsWide, rep.pixelsHigh);
                images[key] = img;
            }
        }
        text.assets = images;
        [text typeset];
    } else if ([name isEqual:@"appearance"]) {
        text.config = arg;
        text.editable = ![arg[@"read"] boolValue];
        [text typeset];
    } else if ([name isEqual:@"focus"]) {
        paper_editor_focus(scroll);
    } else if ([name isEqual:@"select"]) {
        text.selectedRange = pairRange(text.string, arg);
    } else if ([name isEqual:@"insert"]) {
        [text write:arg range:text.selectedRange];
    } else if ([name isEqual:@"edit"]) {
        [text write:arg[4] range:pairRange(text.string, arg)];
    } else if ([name isEqual:@"replaceDocument"]) {
        [text write:arg range:NSMakeRange(0, text.string.length)];
    } else if ([name isEqual:@"line"]) {
        text.selectedRange = NSMakeRange(indexAt(text.string, [arg unsignedIntegerValue], 0), 0);
        [text scrollRangeToVisible:text.selectedRange];
    } else if ([name isEqual:@"Undo"]) {
        [text.history undo];
    } else if ([name isEqual:@"Redo"]) {
        [text.history redo];
    } else if ([name isEqual:@"Copy"]) {
        [text copy:nil];
    } else if ([name isEqual:@"Cut"]) {
        [text cut:nil];
    } else if ([name isEqual:@"Paste"]) {
        [text paste:nil];
    } else if ([name isEqual:@"DuplicateLinesDown"]) {
        NSRange r = [text.string lineRangeForRange:text.selectedRange];
        NSString *line = [text.string substringWithRange:r];
        [text write:[line hasSuffix:@"\n"] ? line : [@"\n" stringByAppendingString:line]
              range:NSMakeRange(NSMaxRange(r), 0)];
    } else if ([name isEqual:@"FindNext"] || [name isEqual:@"FindPrevious"]) {
        if (![arg length])
            return;
        BOOL back = [name isEqual:@"FindPrevious"];
        NSUInteger next = NSMaxRange(text.selectedRange);
        NSRange scope = back ? NSMakeRange(0, text.selectedRange.location)
                             : NSMakeRange(next, text.string.length - next);
        NSStringCompareOptions options = NSCaseInsensitiveSearch | (back ? NSBackwardsSearch : 0);
        NSRange range = [text.string rangeOfString:arg options:options range:scope];
        if (range.location == NSNotFound)
            range = [text.string rangeOfString:arg options:options];
        if (range.location != NSNotFound) {
            text.selectedRange = range;
            [text scrollRangeToVisible:range];
        }
    } else if ([name isEqual:@"replaceAll"]) {
        if (![arg[0] length])
            return;
        [text write:[text.string stringByReplacingOccurrencesOfString:arg[0]
                                                           withString:arg[1]
                                                              options:NSCaseInsensitiveSearch
                                                                range:NSMakeRange(0, text.string.length)]
              range:NSMakeRange(0, text.string.length)];
    } else if ([name isEqual:@"replace"] || [name isEqual:@"upload"]) {
        if (![arg[0] length])
            return;
        NSRange range = [name isEqual:@"upload"] ? [text.string rangeOfString:arg[0]] : text.selectedRange;
        if (range.location != NSNotFound &&
            [[text.string substringWithRange:range] caseInsensitiveCompare:arg[0]] == NSOrderedSame)
            [text write:arg[1] range:range];
    } else if ([name isEqual:@"cancel"]) {
        [text cancelSuggestion];
    } else if ([name isEqual:@"matches"]) {
        if ([text matchesQuery:arg[0]])
            text.matchCount = [arg[1] unsignedIntegerValue];
    } else if ([name isEqual:@"extension"]) {
        [text requestExtension:arg];
    } else if ([name isEqual:@"applyExtension"]) {
        NSRange r =
            NSMakeRange([arg[@"start"] unsignedIntegerValue], [arg[@"length"] unsignedIntegerValue]);
        if (!text.editable || text.hasMarkedText || ![arg[@"revision"] isEqual:text.parsed[@"revision"]] ||
            ![text.parsed[@"body"] isEqual:text.string] || NSMaxRange(r) > text.string.length) {
            [text send:@"notice" payload:@"原稿已变化，请重新选择要编辑的位置"];
            return;
        }
        [scroll.window makeFirstResponder:text];
        NSPoint origin = scroll.contentView.bounds.origin;
        [text write:arg[@"text"] range:r];
        NSRange sel = NSMakeRange([arg[@"selection"][0] unsignedIntegerValue],
                                  [arg[@"selection"][1] unsignedIntegerValue]);
        if (NSMaxRange(sel) <= text.string.length) {
            text.selectedRange = sel;
            [scroll.contentView scrollToPoint:origin];
            [scroll reflectScrolledClipView:scroll.contentView];
            [text report];
        }
    } else if ([name isEqual:@"snippet"]) {
        [text applySnippet:arg];
    }
}
