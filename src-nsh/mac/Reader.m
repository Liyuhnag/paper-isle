#import <AppKit/AppKit.h>
#import <PDFKit/PDFKit.h>

// NSH owns the view and its callback for exactly the lifetime of the component.
// PDFKit sees checked document bytes, never a file URL or a project directory.
typedef void (*Report)(void *, NSUInteger, NSUInteger, NSString *, NSString *, NSUInteger);

@interface PaperLinks : NSObject <PDFViewDelegate>
@end
@implementation PaperLinks
// Document links cannot open local files or launch arbitrary applications.
- (void)PDFViewWillClickOnLink:(PDFView *)sender withURL:(NSURL *)url {
    if ([@[ @"https", @"http", @"mailto" ] containsObject:url.scheme.lowercaseString])
        [NSWorkspace.sharedWorkspace openURL:url];
}
@end

@interface PaperReader : PDFView
@property (nonatomic, strong) PaperLinks *links;
@property (nonatomic) Report report;
@property (nonatomic) void *context;
@property (nonatomic) NSArray<NSDictionary *> *marks;
@end

@implementation PaperReader
- (void)reportPage {
    PDFPage *page = self.currentPage;
    if (!_report || !page)
        return;
    PDFSelection *selection = self.currentSelection;
    NSUInteger start =
        [selection numberOfTextRangesOnPage:page] > 0 ? [selection rangeAtIndex:0 onPage:page].location : 0;
    _report(_context, [self.document indexForPage:page] + 1, self.document.pageCount, page.string ?: @"",
            selection.string ?: @"", start);
}
- (void)pageChanged:(NSNotification *)note {
    [self reportPage];
    [self applyMarks];
}
- (void)selectionChanged:(NSNotification *)note {
    [self reportPage];
}
- (void)applyMarks {
    PDFPage *page = self.currentPage;
    if (!page)
        return;
    NSUInteger index = [self.document indexForPage:page] + 1;
    NSMutableArray *highlights = [NSMutableArray array];
    for (NSDictionary *m in _marks) {
        if ([m[@"page"] unsignedIntegerValue] != index || [m[@"bookmark"] boolValue])
            continue;
        NSString *s = page.string, *quote = m[@"quote"];
        if (!s.length || !quote.length)
            continue;
        NSRange range = NSMakeRange([m[@"start"] unsignedIntegerValue], quote.length);
        if (range.location > s.length || range.length > s.length - range.location ||
            ![[s substringWithRange:range] isEqualToString:quote]) {
            range = [s rangeOfString:quote];
            if (range.location == NSNotFound)
                continue;
        }
        PDFSelection *match = [page selectionForRange:range];
        if (match) {
            match.color = [NSColor.systemYellowColor colorWithAlphaComponent:0.48];
            [highlights addObject:match];
        }
    }
    self.highlightedSelections = highlights;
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
