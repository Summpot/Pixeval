#import <CFNetwork/CFNetwork.h>
#import <Foundation/Foundation.h>
#include <string.h>

typedef struct {
    CFArrayRef proxies;
    bool finished;
} PixevalPACResult;

static void receivePAC(void *context, CFArrayRef proxies, CFErrorRef error) {
    PixevalPACResult *result = context;
    if (proxies && !error) result->proxies = CFRetain(proxies);
    result->finished = true;
}

// Maho calls its system selector on a blocking worker, away from the UI thread.
static NSArray *runPAC(NSDictionary *proxy, NSURL *target) {
    PixevalPACResult result = {0};
    CFStreamClientContext context = {0, &result, NULL, NULL, NULL};
    CFRunLoopSourceRef source;
    if ([proxy[(__bridge NSString *)kCFProxyTypeKey] isEqual:(__bridge NSString *)kCFProxyTypeAutoConfigurationURL]) {
        NSURL *script = proxy[(__bridge NSString *)kCFProxyAutoConfigurationURLKey];
        if (!script) return nil;
        source = CFNetworkExecuteProxyAutoConfigurationURL((__bridge CFURLRef)script,
            (__bridge CFURLRef)target, receivePAC, &context);
    } else {
        NSString *script = proxy[(__bridge NSString *)kCFProxyAutoConfigurationJavaScriptKey];
        if (!script) return nil;
        source = CFNetworkExecuteProxyAutoConfigurationScript((__bridge CFStringRef)script,
            (__bridge CFURLRef)target, receivePAC, &context);
    }
    if (!source) return nil;
    CFStringRef mode = CFSTR("io.github.pixeval.proxy");
    CFRunLoopAddSource(CFRunLoopGetCurrent(), source, mode);
    CFAbsoluteTime deadline = CFAbsoluteTimeGetCurrent() + 5;
    while (!result.finished) {
        CFTimeInterval remaining = deadline - CFAbsoluteTimeGetCurrent();
        if (remaining <= 0 || CFRunLoopRunInMode(mode, remaining, true) != kCFRunLoopRunHandledSource) break;
    }
    CFRunLoopSourceInvalidate(source);
    CFRelease(source);
    return CFBridgingRelease(result.proxies);
}

// Empty string selects DIRECT. NULL is an error and must never bypass a required proxy.
char *pixeval_system_proxy(const char *origin) {
    @autoreleasepool {
        NSURL *target = [NSURL URLWithString:[NSString stringWithUTF8String:origin]];
        NSDictionary *settings = CFBridgingRelease(CFNetworkCopySystemProxySettings());
        if (!settings || !target.host.length) return NULL;
        NSArray *routes = CFBridgingRelease(CFNetworkCopyProxiesForURL((__bridge CFURLRef)target,
            (__bridge CFDictionaryRef)settings));
        NSDictionary *first = routes.firstObject;
        NSString *type = first[(__bridge NSString *)kCFProxyTypeKey];
        if ([type isEqual:(__bridge NSString *)kCFProxyTypeAutoConfigurationURL] ||
            [type isEqual:(__bridge NSString *)kCFProxyTypeAutoConfigurationJavaScript]) {
            first = runPAC(first, target).firstObject;
            type = first[(__bridge NSString *)kCFProxyTypeKey];
        }
        if ([type isEqual:(__bridge NSString *)kCFProxyTypeNone]) return strdup("");
        if (![type isEqual:(__bridge NSString *)kCFProxyTypeHTTP]) return NULL;
        NSString *host = first[(__bridge NSString *)kCFProxyHostNameKey];
        NSNumber *port = first[(__bridge NSString *)kCFProxyPortNumberKey];
        if (!host.length || port.integerValue < 1 || port.integerValue > 65535) return NULL;
        NSURLComponents *proxy = [NSURLComponents new];
        proxy.scheme = @"http";
        proxy.host = host;
        proxy.port = port;
        const char *address = proxy.URL.absoluteString.UTF8String;
        return address ? strdup(address) : NULL;
    }
}
