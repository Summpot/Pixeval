#import <UIKit/UIKit.h>
#import <objc/runtime.h>
#import <UniformTypeIdentifiers/UniformTypeIdentifiers.h>

typedef void (*PixevalDocumentResult)(void *, int);
typedef void (^PickerReply)(NSURL *, int);

@interface PixevalExportDelegate : NSObject <UIDocumentPickerDelegate, UIAdaptivePresentationControllerDelegate>
@property(nonatomic, copy) PickerReply reply;
@end

@implementation PixevalExportDelegate
- (void)finish:(NSURL *)url result:(int)result {
    PickerReply callback = self.reply;
    self.reply = nil;
    if (callback) callback(url, result);
}
- (void)documentPicker:(UIDocumentPickerViewController *)controller didPickDocumentsAtURLs:(NSArray<NSURL *> *)urls {
    [self finish:urls.firstObject result:urls.count ? 1 : -1];
}
- (void)documentPickerWasCancelled:(UIDocumentPickerViewController *)controller {
    [self finish:nil result:0];
}
- (void)presentationControllerDidDismiss:(UIPresentationController *)controller {
    [self finish:nil result:0];
}
- (void)dealloc {
    if (_reply) _reply(nil, 0);
}
@end

static void presentPicker(UIDocumentPickerViewController *(^makePicker)(void), PickerReply reply) {
    dispatch_async(dispatch_get_main_queue(), ^{
        UIViewController *presenter = nil;
        for (UIScene *scene in UIApplication.sharedApplication.connectedScenes) {
            if (scene.activationState != UISceneActivationStateForegroundActive ||
                ![scene isKindOfClass:UIWindowScene.class]) continue;
            for (UIWindow *window in ((UIWindowScene *)scene).windows) {
                if (window.isKeyWindow) { presenter = window.rootViewController; break; }
            }
            if (presenter) break;
        }
        while (presenter.presentedViewController) presenter = presenter.presentedViewController;
        if (!presenter.view.window || presenter.isBeingDismissed || presenter.isBeingPresented) {
            reply(nil, -1);
            return;
        }
        UIDocumentPickerViewController *picker = makePicker();
        PixevalExportDelegate *delegate = [PixevalExportDelegate new];
        delegate.reply = reply;
        picker.delegate = delegate;
        picker.presentationController.delegate = delegate;
        static char delegateKey;
        objc_setAssociatedObject(picker, &delegateKey, delegate, OBJC_ASSOCIATION_RETAIN_NONATOMIC);
        [presenter presentViewController:picker animated:YES completion:nil];
    });
}

void pixeval_export_document(const char *path, void *context, PixevalDocumentResult reply) {
    NSURL *file = [NSURL fileURLWithPath:[NSString stringWithUTF8String:path]];
    presentPicker(^{
        return [[UIDocumentPickerViewController alloc] initForExportingURLs:@[file] asCopy:YES];
    }, ^(NSURL *url, int status) { reply(context, status); });
}

void pixeval_pick_folder(void *context, void (*reply)(void *, int, const char *)) {
    presentPicker(^{
        return [[UIDocumentPickerViewController alloc] initForOpeningContentTypes:@[UTTypeFolder] asCopy:NO];
    }, ^(NSURL *url, int status) {
        if (status <= 0) { reply(context, status, NULL); return; }
        if (![url startAccessingSecurityScopedResource]) { reply(context, -1, NULL); return; }
        NSData *bookmark = [url bookmarkDataWithOptions:NSURLBookmarkCreationMinimalBookmark
            includingResourceValuesForKeys:nil relativeToURL:nil error:nil];
        [url stopAccessingSecurityScopedResource];
        NSString *encoded = [bookmark base64EncodedStringWithOptions:0];
        reply(context, encoded ? 1 : -1, encoded.UTF8String);
    });
}
