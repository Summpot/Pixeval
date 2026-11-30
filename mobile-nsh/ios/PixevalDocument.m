#import <UIKit/UIKit.h>
#import <objc/runtime.h>

typedef void (*PixevalDocumentResult)(void *, int);

@interface PixevalExportDelegate : NSObject <UIDocumentPickerDelegate, UIAdaptivePresentationControllerDelegate>
@property(nonatomic) void *context;
@property(nonatomic) PixevalDocumentResult reply;
@end

@implementation PixevalExportDelegate
- (void)finish:(int)result {
    PixevalDocumentResult callback = self.reply;
    self.reply = NULL;
    if (callback) callback(self.context, result);
}
- (void)documentPicker:(UIDocumentPickerViewController *)controller didPickDocumentsAtURLs:(NSArray<NSURL *> *)urls {
    [self finish:urls.count ? 1 : -1];
}
- (void)documentPickerWasCancelled:(UIDocumentPickerViewController *)controller {
    [self finish:0];
}
- (void)presentationControllerDidDismiss:(UIPresentationController *)controller {
    [self finish:0];
}
- (void)dealloc {
    if (_reply) _reply(_context, 0);
}
@end

void pixeval_export_document(const char *path, void *context, PixevalDocumentResult reply) {
    NSURL *file = [NSURL fileURLWithPath:[NSString stringWithUTF8String:path]];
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
            reply(context, -1);
            return;
        }
        UIDocumentPickerViewController *picker =
            [[UIDocumentPickerViewController alloc] initForExportingURLs:@[file] asCopy:YES];
        PixevalExportDelegate *delegate = [PixevalExportDelegate new];
        delegate.context = context;
        delegate.reply = reply;
        picker.delegate = delegate;
        picker.presentationController.delegate = delegate;
        static char delegateKey;
        objc_setAssociatedObject(picker, &delegateKey, delegate, OBJC_ASSOCIATION_RETAIN_NONATOMIC);
        [presenter presentViewController:picker animated:YES completion:nil];
    });
}
