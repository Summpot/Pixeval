#import <Foundation/Foundation.h>
#import <Photos/Photos.h>

typedef void (*PixevalPhotoResult)(void *, int);

void pixeval_photo_access(void *context, PixevalPhotoResult reply) {
    dispatch_async(dispatch_get_main_queue(), ^{
        [PHPhotoLibrary requestAuthorizationForAccessLevel:PHAccessLevelAddOnly handler:^(PHAuthorizationStatus status) {
            reply(context, status == PHAuthorizationStatusAuthorized || status == PHAuthorizationStatusLimited);
        }];
    });
}

void pixeval_photo_add(const char *file, const char *name, void *context, PixevalPhotoResult reply) {
    @autoreleasepool {
        NSURL *source = [NSURL fileURLWithPath:[NSString stringWithUTF8String:file]];
        NSString *filename = [NSString stringWithUTF8String:name];
        [PHPhotoLibrary.sharedPhotoLibrary performChanges:^{
            PHAssetCreationRequest *request = [PHAssetCreationRequest creationRequestForAsset];
            PHAssetResourceCreationOptions *options = [PHAssetResourceCreationOptions new];
            options.originalFilename = filename;
            [request addResourceWithType:PHAssetResourceTypePhoto fileURL:source options:options];
        } completionHandler:^(BOOL success, NSError *error) {
            reply(context, success);
        }];
    }
}
