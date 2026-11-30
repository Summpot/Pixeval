#import <AVFoundation/AVFoundation.h>
#import <ImageIO/ImageIO.h>

static NSDictionary *settings(size_t width, size_t height) {
    return @{AVVideoCodecKey:AVVideoCodecTypeH264, AVVideoWidthKey:@(width), AVVideoHeightKey:@(height),
             AVVideoCompressionPropertiesKey:@{AVVideoAllowFrameReorderingKey:@NO,
                 AVVideoAverageBitRateKey:@(MIN(32000000, MAX(400000, width * height * 6)))}};
}

int pixeval_mp4_available(void) {
    @autoreleasepool {
        NSString *path = [NSTemporaryDirectory() stringByAppendingPathComponent:NSUUID.UUID.UUIDString];
        NSURL *url = [NSURL fileURLWithPath:path];
        AVAssetWriter *writer = [[AVAssetWriter alloc] initWithURL:url
                                                          fileType:AVFileTypeMPEG4 error:nil];
        BOOL available = [writer canApplyOutputSettings:settings(64, 64) forMediaType:AVMediaTypeVideo];
        writer = nil;
        [[NSFileManager defaultManager] removeItemAtURL:url error:nil];
        return available;
    }
}

static CGImageSourceRef source(const char *path, size_t *width, size_t *height) {
    NSURL *url = [NSURL fileURLWithPath:[NSString stringWithUTF8String:path]];
    CGImageSourceRef image = CGImageSourceCreateWithURL((__bridge CFURLRef)url, NULL);
    if (!image) return NULL;
    NSDictionary *properties = CFBridgingRelease(CGImageSourceCopyPropertiesAtIndex(image, 0, NULL));
    *width = [properties[(__bridge NSString *)kCGImagePropertyPixelWidth] unsignedIntegerValue];
    *height = [properties[(__bridge NSString *)kCGImagePropertyPixelHeight] unsignedIntegerValue];
    if (!*width || !*height || *width > 16777216 / *height) {
        CFRelease(image);
        return NULL;
    }
    return image;
}

static BOOL append(AVAssetWriterInput *input, const char *path, size_t width, size_t height,
                   CMTime pts, CMTime duration) {
    size_t w, h;
    CGImageSourceRef image = source(path, &w, &h);
    if (!image) return NO;
    CGImageRef frame = w == width && h == height ? CGImageSourceCreateImageAtIndex(image, 0, NULL) : NULL;
    CFRelease(image);
    if (!frame) return NO;
    size_t evenWidth = (width + 1) & ~(size_t)1, evenHeight = (height + 1) & ~(size_t)1;
    CVPixelBufferRef pixels = NULL;
    NSDictionary *attrs = @{(__bridge NSString *)kCVPixelBufferIOSurfacePropertiesKey:@{},
                            (__bridge NSString *)kCVPixelBufferCGBitmapContextCompatibilityKey:@YES};
    CVReturn created = CVPixelBufferCreate(NULL, evenWidth, evenHeight, kCVPixelFormatType_32BGRA,
                                           (__bridge CFDictionaryRef)attrs, &pixels);
    if (created != kCVReturnSuccess || CVPixelBufferLockBaseAddress(pixels, 0) != kCVReturnSuccess) {
        if (pixels) CVPixelBufferRelease(pixels);
        CGImageRelease(frame);
        return NO;
    }
    CGColorSpaceRef rgb = CGColorSpaceCreateDeviceRGB();
    CGContextRef canvas = CGBitmapContextCreate(CVPixelBufferGetBaseAddress(pixels), evenWidth, evenHeight, 8,
        CVPixelBufferGetBytesPerRow(pixels), rgb, kCGBitmapByteOrder32Little | kCGImageAlphaNoneSkipFirst);
    CGColorSpaceRelease(rgb);
    BOOL rendered = canvas != NULL;
    if (rendered) {
        CGContextSetRGBFillColor(canvas, 0, 0, 0, 1);
        CGContextFillRect(canvas, CGRectMake(0, 0, evenWidth, evenHeight));
        CGContextDrawImage(canvas, CGRectMake(0, evenHeight - height, width, height), frame);
        CGContextRelease(canvas);
    }
    CGImageRelease(frame);
    CVPixelBufferUnlockBaseAddress(pixels, 0);
    CMVideoFormatDescriptionRef format = NULL;
    CMSampleBufferRef sample = NULL;
    CMSampleTimingInfo timing = {duration, pts, kCMTimeInvalid};
    BOOL appended = rendered && CMVideoFormatDescriptionCreateForImageBuffer(NULL, pixels, &format) == noErr &&
        CMSampleBufferCreateReadyWithImageBuffer(NULL, pixels, format, &timing, &sample) == noErr &&
        [input appendSampleBuffer:sample];
    if (sample) CFRelease(sample);
    if (format) CFRelease(format);
    CVPixelBufferRelease(pixels);
    return appended;
}

// Called synchronously on the queue's conversion worker. Only a complete
// staged file is promoted by the Rust download manager.
int pixeval_mp4_encode(const char *const *paths, const uint32_t *delays, size_t count, const char *output) {
    @autoreleasepool {
        if (!count) return 0;
        size_t width, height;
        CGImageSourceRef first = source(paths[0], &width, &height);
        if (!first) return 0;
        CFRelease(first);
        NSURL *url = [NSURL fileURLWithPath:[NSString stringWithUTF8String:output]];
        AVAssetWriter *writer = [[AVAssetWriter alloc] initWithURL:url fileType:AVFileTypeMPEG4 error:nil];
        NSDictionary *video = settings((width + 1) & ~(size_t)1, (height + 1) & ~(size_t)1);
        if (![writer canApplyOutputSettings:video forMediaType:AVMediaTypeVideo]) return 0;
        AVAssetWriterInput *input = [AVAssetWriterInput assetWriterInputWithMediaType:AVMediaTypeVideo outputSettings:video];
        input.mediaTimeScale = 1000;
        if (![writer canAddInput:input]) return 0;
        [writer addInput:input];
        if (![writer startWriting]) return 0;
        [writer startSessionAtSourceTime:kCMTimeZero];
        int64_t millis = 0;
        for (size_t i = 0; i < count; i++) {
            @autoreleasepool {
                NSTimeInterval limit = NSProcessInfo.processInfo.systemUptime + 15;
                while (!input.readyForMoreMediaData && writer.status == AVAssetWriterStatusWriting &&
                       NSProcessInfo.processInfo.systemUptime < limit) [NSThread sleepForTimeInterval:0.005];
                if (!input.readyForMoreMediaData || !delays[i] || millis > INT64_MAX - delays[i] ||
                    !append(input, paths[i], width, height, CMTimeMake(millis, 1000), CMTimeMake(delays[i], 1000))) {
                    [writer cancelWriting];
                    return 0;
                }
                millis += delays[i];
            }
        }
        [writer endSessionAtSourceTime:CMTimeMake(millis, 1000)];
        [input markAsFinished];
        dispatch_semaphore_t finished = dispatch_semaphore_create(0);
        [writer finishWritingWithCompletionHandler:^{ dispatch_semaphore_signal(finished); }];
        if (dispatch_semaphore_wait(finished, dispatch_time(DISPATCH_TIME_NOW, 60 * NSEC_PER_SEC))) {
            [writer cancelWriting];
            return 0;
        }
        return writer.status == AVAssetWriterStatusCompleted;
    }
}
