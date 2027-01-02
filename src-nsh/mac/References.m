#import "References.h"

void PaperDrawDocument(NSRect frame, NSColor *color, BOOL broken) {
    NSImage *image = [NSImage imageWithSystemSymbolName:broken ? @"exclamationmark.triangle" : @"doc.text"
                               accessibilityDescription:nil];
    NSImage *tinted = [NSImage imageWithSize:frame.size flipped:YES drawingHandler:^BOOL(NSRect rect) {
        [image drawInRect:rect];
        [color setFill];
        NSRectFillUsingOperation(rect, NSCompositingOperationSourceIn);
        return YES;
    }];
    [tinted drawInRect:frame];
}

@interface PaperRefButton : NSButton
@property(nonatomic, copy) void (^activate)(void);
@end
@implementation PaperRefButton
- (void)resetCursorRects {
    [self addCursorRect:self.bounds cursor:NSCursor.pointingHandCursor];
}
- (void)invoke:(id)sender {
    self.activate();
}
@end

@interface PaperReferences ()
@property(nonatomic, copy) NSDictionary *data;
@property(nonatomic) BOOL outgoing, dark;
@property(nonatomic) CGFloat contentHeight;
@property(nonatomic, strong) NSMutableSet *expanded;
@property(nonatomic, strong) NSColor *ink, *muted, *accent;
@end
@implementation PaperReferences
- (BOOL)isFlipped { return YES; }
- (void)show:(id)data dark:(BOOL)dark {
    if (![data isKindOfClass:NSDictionary.class])
        data = nil;
    if (dark == _dark && (_data == data || [_data isEqual:data]))
        return;
    if (![_data[@"id"] isEqual:data[@"id"]]) {
        _expanded = [NSMutableSet set];
        _outgoing = NO;
    }
    _dark = dark;
    _data = data;
    _ink = dark ? [NSColor colorWithWhite:.91 alpha:1] : [NSColor colorWithWhite:.19 alpha:1];
    _muted = [_ink colorWithAlphaComponent:.68];
    _accent = dark ? [NSColor colorWithSRGBRed:.73 green:.68 blue:1 alpha:1]
                   : [NSColor colorWithSRGBRed:.39 green:.30 blue:.82 alpha:1];
    [self rebuild];
}
- (void)setFrameSize:(NSSize)size {
    BOOL changed = size.width != self.frame.size.width;
    [super setFrameSize:size];
    if (changed && _data)
        [self rebuild];
}
- (PaperRefButton *)button:(NSString *)label id:(NSString *)name frame:(NSRect)rect
                     color:(NSColor *)ink size:(CGFloat)size strong:(BOOL)strong
                       run:(void (^)(void))run {
    PaperRefButton *b = [[PaperRefButton alloc] initWithFrame:rect];
    b.bordered = NO;
    b.focusRingType = NSFocusRingTypeNone;
    b.alignment = NSTextAlignmentLeft;
    b.lineBreakMode = NSLineBreakByTruncatingTail;
    b.font = [NSFont systemFontOfSize:size weight:strong ? NSFontWeightSemibold : NSFontWeightRegular];
    b.title = label;
    b.contentTintColor = ink;
    b.attributedTitle = [[NSAttributedString alloc] initWithString:label
        attributes:@{NSFontAttributeName:b.font, NSForegroundColorAttributeName:ink}];
    b.accessibilityIdentifier = name;
    b.accessibilityLabel = label;
    b.toolTip = label;
    b.activate = run;
    b.target = b;
    b.action = @selector(invoke:);
    [self addSubview:b];
    return b;
}
- (void)rebuild {
    for (NSView *v in self.subviews.copy)
        [v removeFromSuperview];
    CGFloat w = NSWidth(self.bounds), y = 0;
    if (_data && w > 0) {
        __weak PaperReferences *weak = self;
        NSArray *incoming = _data[@"incoming"], *outgoing = _data[@"outgoing"];
        if (!incoming.count || !outgoing.count)
            _outgoing = !incoming.count;
        CGFloat tab = MIN(126, w / 2);
        for (int i = 0; i < 2; i++) {
            BOOL selected = _outgoing == i;
            NSUInteger count = i ? outgoing.count : incoming.count;
            NSString *s = [NSString stringWithFormat:@"%@  %lu", i ? @"本文引用" : @"引用本文", (unsigned long)count];
            PaperRefButton *button = [self button:s id:i ? @"refs-out" : @"refs-in"
                frame:NSMakeRect(tab*i, 12, tab, 32) color:selected ? _accent : _muted size:13 strong:selected run:^{
                    PaperReferences *view = weak;
                    if (view && count && view.outgoing != i) {
                        view.outgoing = i;
                        [view rebuild];
                    }
                }];
            button.enabled = count > 0;
        }
        NSArray *groups = _outgoing ? outgoing : incoming;
        y = 51;
        NSUInteger n = 0;
        for (NSDictionary *group in groups) {
            NSString *key = [NSString stringWithFormat:@"%d:%@", _outgoing, group[@"path"]];
            NSArray *items = group[@"items"];
            BOOL open = [_expanded containsObject:key];
            CGFloat countWidth = MIN(92, w*.36);
            NSString *row = [NSString stringWithFormat:@"refs-title-%lu",(unsigned long)n];
            NSString *label = [@"  " stringByAppendingString:group[@"title"]];
            PaperRefButton *name = [self button:label id:row
                frame:NSMakeRect(0,y,MAX(1,w-countWidth-6),34) color:_ink size:13.5 strong:YES run:^{
                    PaperReferences *view = weak;
                    if (view.jump)
                        view.jump(@{@"path":group[@"path"]});
                }];
            name.image = [NSImage imageWithSystemSymbolName:@"doc.text" accessibilityDescription:nil];
            name.imagePosition = NSImageLeft;
            name.imageScaling = NSImageScaleProportionallyDown;
            name.toolTip = group[@"path"];
            NSString *count = [NSString stringWithFormat:@"%lu 处  %@",(unsigned long)items.count,open ? @"⌃" : @"⌄"];
            PaperRefButton *toggle = [self button:count id:[NSString stringWithFormat:@"refs-count-%lu",(unsigned long)n]
                frame:NSMakeRect(w-countWidth,y,countWidth,34) color:open ? _accent : _muted size:12 strong:NO run:^{
                    PaperReferences *view = weak;
                    if (open) [view.expanded removeObject:key]; else [view.expanded addObject:key];
                    [view rebuild];
                }];
            toggle.alignment = NSTextAlignmentRight;
            y += 34;
            if (open) {
                NSUInteger j = 0;
                for (NSDictionary *item in items) {
                    NSString *section = item[@"section"];
                    NSString *text = [section isKindOfClass:NSString.class]
                        ? [NSString stringWithFormat:@"%@  ·  %@",section,item[@"text"]] : item[@"text"];
                    NSString *identifier = [NSString stringWithFormat:@"refs-context-%lu-%lu",(unsigned long)n,(unsigned long)j++];
                    [self button:text id:identifier frame:NSMakeRect(22,y,MAX(1,w-22),29)
                         color:_muted size:12.5 strong:NO run:^{
                             PaperReferences *view = weak;
                             if (view.jump) view.jump(item);
                         }];
                    y += 29;
                }
                y += 6;
            }
            n++;
        }
        y += 16;
    }
    self.needsDisplay = YES;
    if (y != _contentHeight) {
        _contentHeight = y;
        if (_resize) _resize(y);
    }
}
- (void)drawRect:(NSRect)r {
    if (!_data) return;
    [[_ink colorWithAlphaComponent:.14] setFill];
    NSRectFillUsingOperation(NSMakeRect(0,0,NSWidth(self.bounds),1),NSCompositingOperationSourceOver);
}
@end

// The side-by-side preview is an NSH scroll view. Publish its intrinsic
// footer height when the tab changes or a row expands.
typedef void (*Emit)(void *, NSString *, NSData *);
@interface PaperPreviewRefs : PaperReferences
@property(nonatomic,copy) NSDictionary *appearanceOptions;
@property(nonatomic,strong) id groups;
@end
@implementation PaperPreviewRefs
@end
NSView *paper_references_create(void *context, Emit emit) NS_RETURNS_RETAINED {
    PaperPreviewRefs *view = [[PaperPreviewRefs alloc] initWithFrame:NSMakeRect(0,0,300,0)];
    view.jump = ^(NSDictionary *event) {
        emit(context,@"jump",[NSJSONSerialization dataWithJSONObject:event options:0 error:NULL]);
    };
    view.resize = ^(CGFloat height) {
        emit(context,@"height",[NSJSONSerialization dataWithJSONObject:@(height)
            options:NSJSONWritingFragmentsAllowed error:NULL]);
    };
    return view;
}
void paper_references_detach(PaperPreviewRefs *view) {
    view.jump = nil;
    view.resize = nil;
}
bool paper_references_focus(PaperPreviewRefs *view) { (void)view; return false; }
void paper_references_command(PaperPreviewRefs *view, NSString *name, NSData *data) {
    id arg = [NSJSONSerialization JSONObjectWithData:data options:NSJSONReadingFragmentsAllowed error:NULL];
    if ([name isEqual:@"references"]) view.groups = arg;
    if ([name isEqual:@"appearance"]) view.appearanceOptions = arg;
    NSInteger theme = [view.appearanceOptions[@"theme"] integerValue];
    [view show:view.groups dark:theme == 3 || (theme == 0 && [view.appearanceOptions[@"dark"] boolValue])];
}
