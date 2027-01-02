#import <AppKit/AppKit.h>
#import <PDFKit/PDFKit.h>
#import <QuartzCore/QuartzCore.h>
#import "ReadingMarks.h"

// NSH owns the view and its callback for exactly the lifetime of the component.
// PDFKit sees checked document bytes, never a file URL or a project directory.
typedef void (*Report)(void *, NSUInteger, NSUInteger, NSString *, NSString *, NSUInteger, double, double,
                       double);

@interface PaperLinks : NSObject <PDFViewDelegate>
@end
@implementation PaperLinks
// Document links cannot open local files or launch arbitrary applications.
- (void)PDFViewWillClickOnLink:(PDFView *)sender withURL:(NSURL *)url {
    if ([@[ @"https", @"http", @"mailto" ] containsObject:url.scheme.lowercaseString])
        [NSWorkspace.sharedWorkspace openURL:url];
}
@end

// PDFKit owns the overlay's transform (including zoom and page rotation).
// No annotations are added to the PDFDocument, even temporarily.
@interface PaperPageMarks : NSView
@property(nonatomic, weak) PDFView *reader;
@property(nonatomic, weak) PDFPage *page;
@property(nonatomic, copy) NSArray<NSArray *> *lines;
@end
@implementation PaperPageMarks
- (BOOL)isFlipped {
    return YES;
}
- (NSView *)hitTest:(NSPoint)point {
    return nil;
}
- (void)drawRect:(NSRect)dirty {
    if (!self.reader || !self.page)
        return;
    for (NSArray *line in self.lines) {
        NSRect pageRect = [line[0] rectValue];
        NSRect inReader = [self.reader convertRect:pageRect fromPage:self.page];
        NSRect rect = [self convertRect:inReader fromView:self.reader];
        if (NSIntersectsRect(dirty, rect))
            paperDrawMark(line[1], rect, NO);
    }
}
@end

@interface PaperReader : PDFView <PDFPageOverlayViewProvider>
@property (nonatomic, strong) PaperLinks *links;
@property (nonatomic) Report report;
@property (nonatomic) void *context;
@property (nonatomic) NSArray<NSDictionary *> *marks;
@property(nonatomic, strong) NSMapTable<PDFPage *, PaperPageMarks *> *overlays;
@end

@implementation PaperReader
- (void)reportPage {
    PDFPage *page = self.currentPage;
    if (!_report || !page)
        return;
    PDFSelection *selection = self.currentSelection;
    NSUInteger start =
        [selection numberOfTextRangesOnPage:page] > 0 ? [selection rangeAtIndex:0 onPage:page].location : 0;
    NSRect bounds = NSZeroRect;
    if (selection.string.length && [selection.pages containsObject:page]) {
        NSRect area = [self convertRect:[selection boundsForPage:page] fromPage:page];
        area = NSIntersectionRect(area, self.bounds);
        if (!NSIsEmptyRect(area))
            bounds = paperSelectionRect(self, area);
    }
    _report(_context, [self.document indexForPage:page] + 1, self.document.pageCount, page.string ?: @"",
            selection.string ?: @"", start, NSMidX(bounds), NSMinY(bounds), NSMaxY(bounds));
}
- (void)pageChanged:(NSNotification *)note {
    [self reportPage];
    [self applyMarks];
}
- (void)selectionChanged:(NSNotification *)note {
    [self reportPage];
}
- (NSView *)pdfView:(PDFView *)view overlayViewForPage:(PDFPage *)page {
    PaperPageMarks *overlay = [PaperPageMarks new];
    overlay.reader = view;
    // Dark PDF glyphs stay legible under translucent yellow.
    overlay.wantsLayer = YES;
    overlay.layer.compositingFilter = @"multiplyBlendMode";
    overlay.page = page;
    [self.overlays setObject:overlay forKey:page];
    [self updateOverlay:overlay page:page];
    return overlay;
}
- (void)applyMarks {
    for (PDFPage *page in self.overlays)
        [self updateOverlay:[self.overlays objectForKey:page] page:page];
}
- (void)updateOverlay:(PaperPageMarks *)overlay page:(PDFPage *)page {
    if (!overlay || !page)
        return;
    NSUInteger index = [self.document indexForPage:page] + 1;
    NSMutableArray *lines = [NSMutableArray array];
    for (NSDictionary *m in _marks) {
        if ([m[@"page"] unsignedIntegerValue] != index)
            continue;
        NSString *s = page.string, *quote = m[@"quote"];
        if (!s.length || !quote.length)
            continue;
        NSRange range = NSMakeRange([m[@"start"] unsignedIntegerValue], quote.length);
        if (range.location > s.length || range.length > s.length - range.location ||
            ![[s substringWithRange:range] isEqualToString:quote]) {
            range = [s rangeOfString:quote];
            // An ambiguous quote must stay unmarked if the PDF changed.
            if (range.location == NSNotFound ||
                [s rangeOfString:quote options:NSBackwardsSearch].location != range.location)
                continue;
        }
        PDFSelection *match = [page selectionForRange:range];
        for (PDFSelection *line in match.selectionsByLine) {
            NSRect rect = [line boundsForPage:page];
            if (!NSIsEmptyRect(rect))
                [lines addObject:@[ [NSValue valueWithRect:rect], m[@"style"] ]];
        }
    }
    overlay.lines = lines;
    overlay.needsDisplay = YES;
}
- (void)performAction:(PDFAction *)action {
    if ([action isKindOfClass:PDFActionGoTo.class])
        [super performAction:action];
    else if ([action isKindOfClass:PDFActionURL.class])
        [self.links PDFViewWillClickOnLink:self withURL:((PDFActionURL *)action).URL];
}
@end

NSView *paper_reader_create(void *context, Report report) NS_RETURNS_RETAINED {
    PaperReader *view = [[PaperReader alloc] initWithFrame:NSMakeRect(0, 0, 650, 720)];
    view.context = context;
    view.report = report;
    view.links = [PaperLinks new];
    view.delegate = view.links;
    view.overlays = [NSMapTable weakToWeakObjectsMapTable];
    view.pageOverlayViewProvider = view;
    view.displayMode = kPDFDisplaySinglePage;
    view.autoScales = YES;
    NSNotificationCenter *center = NSNotificationCenter.defaultCenter;
    [center addObserver:view
               selector:@selector(pageChanged:)
                   name:PDFViewPageChangedNotification
                 object:view];
    [center addObserver:view
               selector:@selector(selectionChanged:)
                   name:PDFViewSelectionChangedNotification
                 object:view];
    return view;
}

void paper_reader_detach(PaperReader *view) {
    [NSNotificationCenter.defaultCenter removeObserver:view];
    view.report = NULL;
    view.context = NULL;
    view.pageOverlayViewProvider = nil;
    view.delegate = nil;
}

bool paper_reader_load(PaperReader *view, NSData *data, NSUInteger page) {
    PDFDocument *doc = [[PDFDocument alloc] initWithData:data];
    if (!doc || doc.isLocked || !doc.pageCount)
        return false;
    view.document = doc;
    [view goToPage:[doc pageAtIndex:MIN(MAX(page, 1), doc.pageCount) - 1]];
    view.autoScales = YES;
    [view applyMarks];
    [view reportPage];
    return true;
}

void paper_reader_command(PaperReader *view, NSString *action, NSData *json) {
    if ([action isEqual:@"clearSelection"])
        [view clearSelection];
    if ([action isEqual:@"next"])
        [view goToNextPage:nil];
    if ([action isEqual:@"prev"])
        [view goToPreviousPage:nil];
    if ([action isEqual:@"in"])
        [view zoomIn:nil];
    if ([action isEqual:@"out"])
        [view zoomOut:nil];
    if ([action isEqual:@"fit"])
        view.autoScales = YES;
    if ([action isEqual:@"marks"]) {
        view.marks = [NSJSONSerialization JSONObjectWithData:json options:0 error:NULL];
        [view applyMarks];
    }
    if ([action isEqual:@"page"]) {
        NSUInteger page = [[NSJSONSerialization JSONObjectWithData:json
                                                           options:NSJSONReadingFragmentsAllowed
                                                             error:NULL] unsignedIntegerValue];
        if (page && page <= view.document.pageCount)
            [view goToPage:[view.document pageAtIndex:page - 1]];
    }
}

// Validate the picked PDF and thumbnail only its first page on the import
// worker. The input is borrowed for the duration of this synchronous call.
NSData *paper_pdf_thumbnail(const void *bytes, size_t length) NS_RETURNS_RETAINED {
    @autoreleasepool {
        CGDataProviderRef input = CGDataProviderCreateWithData(NULL, bytes, length, NULL);
        if (!input)
            return nil;
        CGPDFDocumentRef doc = CGPDFDocumentCreateWithProvider(input);
        CGDataProviderRelease(input);
        if (!doc)
            return nil;
        CGPDFPageRef page = CGPDFDocumentIsUnlocked(doc) ? CGPDFDocumentGetPage(doc, 1) : NULL;
        if (!page) {
            CGPDFDocumentRelease(doc);
            return nil;
        }
        CGRect pageRect = CGPDFPageGetBoxRect(page, kCGPDFCropBox);
        if (CGRectIsEmpty(pageRect)) {
            CGPDFDocumentRelease(doc);
            return nil;
        }
        CGRect bounds = CGRectMake(0, 0, 360, 502);
        CGColorSpaceRef space = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
        CGContextRef ctx = CGBitmapContextCreate(NULL, 360, 502, 8, 0, space,
                                                 (CGBitmapInfo)kCGImageAlphaPremultipliedLast);
        CGColorSpaceRelease(space);
        if (!ctx) {
            CGPDFDocumentRelease(doc);
            return NSData.data;
        }
        CGContextSetRGBFillColor(ctx, 1, 1, 1, 1);
        CGContextFillRect(ctx, bounds);
        CGContextConcatCTM(ctx, CGPDFPageGetDrawingTransform(page, kCGPDFCropBox, bounds, 0, true));
        CGContextDrawPDFPage(ctx, page);
        CGPDFDocumentRelease(doc);
        CGImageRef image = CGBitmapContextCreateImage(ctx);
        CGContextRelease(ctx);
        if (!image)
            return NSData.data;
        NSBitmapImageRep *rep = [[NSBitmapImageRep alloc] initWithCGImage:image];
        CGImageRelease(image);
        return [rep representationUsingType:NSBitmapImageFileTypePNG properties:@{}] ?: NSData.data;
    }
}
