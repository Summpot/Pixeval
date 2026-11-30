#import <UIKit/UIKit.h>
#import <ImageIO/ImageIO.h>
#import <notify.h>

// Publish only complete attachments. The containing app claims the opaque file
// on foreground and presents the usual link or image confirmation screen.
static NSString *const Group = @"group.io.github.pixeval.nativeshell.share";
static const NSUInteger MaxImage = 16 * 1024 * 1024;
static const NSUInteger MaxText = 32 * 1024;

@interface PixevalShareController : UIViewController
@end

@implementation PixevalShareController {
    BOOL _started;
}

- (void)finishWithData:(NSData *)data image:(BOOL)image {
    NSError *error = nil;
    NSFileManager *files = NSFileManager.defaultManager;
    NSURL *group = [files containerURLForSecurityApplicationGroupIdentifier:Group];
    NSURL *directory = [group URLByAppendingPathComponent:image ? @"pending-image-shares" : @"pending-text-shares" isDirectory:YES];
    BOOL success = data.length > 0 && data.length <= (image ? MaxImage : MaxText) && group != nil;
    if (success) success = [files createDirectoryAtURL:directory withIntermediateDirectories:YES attributes:nil error:&error];
    if (success) {
        NSURL *target = [directory URLByAppendingPathComponent:NSUUID.UUID.UUIDString.lowercaseString];
        success = [data writeToURL:target options:NSDataWritingAtomic | NSDataWritingFileProtectionCompleteUntilFirstUserAuthentication error:&error];
    }
    dispatch_async(dispatch_get_main_queue(), ^{
        if (success) {
            notify_post("io.github.pixeval.nativeshell.share-ready");
            [self.extensionContext completeRequestReturningItems:@[] completionHandler:nil];
        }
        else [self.extensionContext cancelRequestWithError:error ?: [NSError errorWithDomain:NSCocoaErrorDomain code:NSFileReadCorruptFileError userInfo:nil]];
    });
}

- (void)viewDidAppear:(BOOL)animated {
    [super viewDidAppear:animated];
    if (_started) return;
    _started = YES;
    for (NSExtensionItem *item in self.extensionContext.inputItems) {
        for (NSItemProvider *provider in item.attachments) {
            if ([provider hasItemConformingToTypeIdentifier:@"public.image"]) {
                [provider loadFileRepresentationForTypeIdentifier:@"public.image" completionHandler:^(NSURL *url, NSError *error) {
                    NSNumber *size = nil;
                    [url getResourceValue:&size forKey:NSURLFileSizeKey error:nil];
                    NSData *data = size && size.unsignedLongLongValue <= MaxImage
                        ? [NSData dataWithContentsOfURL:url options:NSDataReadingMappedIfSafe error:nil] : nil;
                    if (data.length) {
                        CGImageSourceRef source = CGImageSourceCreateWithData((__bridge CFDataRef)data, NULL);
                        NSString *type = source ? (__bridge NSString *)CGImageSourceGetType(source) : nil;
                        if (![(@[@"public.jpeg", @"public.png", @"org.webmproject.webp"]) containsObject:type ?: @""]) {
                            NSDictionary *options = @{(__bridge NSString *)kCGImageSourceCreateThumbnailFromImageAlways:@YES,
                                (__bridge NSString *)kCGImageSourceCreateThumbnailWithTransform:@YES,
                                (__bridge NSString *)kCGImageSourceThumbnailMaxPixelSize:@2048};
                            CGImageRef thumb = source ? CGImageSourceCreateThumbnailAtIndex(source, 0, (__bridge CFDictionaryRef)options) : NULL;
                            data = thumb ? UIImageJPEGRepresentation([UIImage imageWithCGImage:thumb], 0.88) : nil;
                            if (thumb) CGImageRelease(thumb);
                        }
                        if (source) CFRelease(source);
                    }
                    [self finishWithData:data image:YES];
                }];
                return;
            }
            for (NSString *type in @[@"public.url", @"public.plain-text"]) {
                if (![provider hasItemConformingToTypeIdentifier:type]) continue;
                [provider loadItemForTypeIdentifier:type options:nil completionHandler:^(id<NSSecureCoding> object, NSError *error) {
                    NSString *text = nil;
                    if ([(id)object isKindOfClass:NSURL.class]) text = [(NSURL *)object absoluteString];
                    else if ([(id)object isKindOfClass:NSString.class]) text = (NSString *)object;
                    NSData *data = text.length <= MaxText ? [text dataUsingEncoding:NSUTF8StringEncoding] : nil;
                    [self finishWithData:data image:NO];
                }];
                return;
            }
        }
        if (item.attributedContentText.length > 0 && item.attributedContentText.length <= MaxText) {
            [self finishWithData:[item.attributedContentText.string dataUsingEncoding:NSUTF8StringEncoding] image:NO];
            return;
        }
    }
    [self finishWithData:nil image:NO];
}
@end
