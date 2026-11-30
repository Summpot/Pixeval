#import <Foundation/Foundation.h>
#include <string.h>

static NSString *key(const char *profile) {
    return [@"io.github.pixeval.folder." stringByAppendingString:[NSString stringWithUTF8String:profile]];
}

static NSURL *resolve(NSData *bookmark) {
    if (!bookmark) return nil;
    BOOL stale = NO;
    NSURL *url = [NSURL URLByResolvingBookmarkData:bookmark options:NSURLBookmarkResolutionWithoutUI
        relativeToURL:nil bookmarkDataIsStale:&stale error:nil];
    return stale ? nil : url;
}

static BOOL available(NSURL *url) {
    if (![url startAccessingSecurityScopedResource]) return NO;
    __block BOOL directory = NO;
    NSFileCoordinator *coordinator = [[NSFileCoordinator alloc] initWithFilePresenter:nil];
    [coordinator coordinateReadingItemAtURL:url options:0 error:nil byAccessor:^(NSURL *root) {
        NSNumber *isDirectory = nil, *isWritable = nil;
        [root getResourceValue:&isDirectory forKey:NSURLIsDirectoryKey error:nil];
        [root getResourceValue:&isWritable forKey:NSURLIsWritableKey error:nil];
        directory = isDirectory.boolValue && isWritable.boolValue;
    }];
    [url stopAccessingSecurityScopedResource];
    return directory;
}

int pixeval_folder_select(const char *profile, const char *encoded) {
    @autoreleasepool {
        NSData *bookmark = [[NSData alloc] initWithBase64EncodedString:[NSString stringWithUTF8String:encoded] options:0];
        NSURL *url = resolve(bookmark);
        if (!available(url)) return 0;
        NSUserDefaults *prefs = NSUserDefaults.standardUserDefaults;
        NSString *prefKey = key(profile);
        NSDictionary *old = [prefs dictionaryForKey:prefKey];
        BOOL same = [resolve(old[@"bookmark"]) isEqual:url];
        [prefs setObject:@{@"bookmark":bookmark, @"name":url.lastPathComponent,
            @"identity":same ? old[@"identity"] : NSUUID.UUID.UUIDString,
            @"automatic":@(same && [old[@"automatic"] boolValue])} forKey:prefKey];
        return 1;
    }
}

char *pixeval_folder_value(const char *profile, int automatic) {
    @autoreleasepool {
        NSDictionary *record = [NSUserDefaults.standardUserDefaults dictionaryForKey:key(profile)];
        if (!record) return strdup("");
        if (automatic) return strdup([record[@"automatic"] boolValue] ? [record[@"identity"] UTF8String] : "");
        NSURL *url = resolve(record[@"bookmark"]);
        NSString *value = available(url) ? [@"+" stringByAppendingString:url.lastPathComponent] :
            [@"-" stringByAppendingString:record[@"name"]];
        return strdup(value.UTF8String);
    }
}

int pixeval_folder_auto(const char *profile, int enabled) {
    @autoreleasepool {
        NSUserDefaults *prefs = NSUserDefaults.standardUserDefaults;
        NSString *prefKey = key(profile);
        NSMutableDictionary *record = [[prefs dictionaryForKey:prefKey] mutableCopy];
        if (!record || (enabled && !available(resolve(record[@"bookmark"])))) return 0;
        record[@"automatic"] = @(enabled != 0);
        [prefs setObject:record forKey:prefKey];
        return 1;
    }
}

void pixeval_folder_forget(const char *profile) {
    @autoreleasepool { [NSUserDefaults.standardUserDefaults removeObjectForKey:key(profile)]; }
}

int pixeval_folder_write(const char *profile, void *context, void (*write)(void *, const char *)) {
    @autoreleasepool {
        NSDictionary *record = [NSUserDefaults.standardUserDefaults dictionaryForKey:key(profile)];
        NSURL *url = resolve(record[@"bookmark"]);
        if (![url startAccessingSecurityScopedResource]) return 0;
        NSError *error = nil;
        __block BOOL ran = NO;
        NSFileCoordinator *coordinator = [[NSFileCoordinator alloc] initWithFilePresenter:nil];
        [coordinator coordinateWritingItemAtURL:url options:NSFileCoordinatorWritingForMerging error:&error
            byAccessor:^(NSURL *root) {
                if (root.fileSystemRepresentation) {
                    write(context, root.fileSystemRepresentation);
                    ran = YES;
                }
            }];
        [url stopAccessingSecurityScopedResource];
        return ran && !error;
    }
}
