#import "../Tools/imk_origin.h"
#include <poll.h>
#include <unistd.h>

#define CHECK(condition) do { \
    if (!(condition)) { \
        fprintf(stderr, "IMK origin contract failed at line %d\n", __LINE__); \
        exit(1); \
    } \
} while (0)

static void checkInputMode(void) {
    NSDictionary *valid = @{
        (__bridge NSString *)kTISPropertyBundleID: @"org.radishlex.inputmethod.macos",
        (__bridge NSString *)kTISPropertyInputSourceID: @"org.radishlex.inputmethod.macos.Pinyin",
        (__bridge NSString *)kTISPropertyInputSourceCategory: (__bridge NSString *)kTISCategoryKeyboardInputSource,
        (__bridge NSString *)kTISPropertyInputSourceType: (__bridge NSString *)kTISTypeKeyboardInputMode,
        (__bridge NSString *)kTISPropertyInputSourceIsEnabled: @YES,
        (__bridge NSString *)kTISPropertyInputSourceIsSelected: @YES,
        (__bridge NSString *)kTISPropertyInputSourceIsSelectCapable: @YES,
    };
    CHECK(RLXExactPinyin(valid));
    for (NSString *key in valid) {
        NSMutableDictionary *bad = [valid mutableCopy];
        [bad removeObjectForKey:key];
        CHECK(!RLXExactPinyin(bad));
        bad[key] = @NO;
        CHECK(!RLXExactPinyin(bad));
    }
    NSMutableDictionary *other = [valid mutableCopy];
    other[(__bridge NSString *)kTISPropertyInputSourceID] = @"org.radishlex.inputmethod.macos";
    CHECK(!RLXExactPinyin(other));
    other[(__bridge NSString *)kTISPropertyInputSourceID] = @"org.radishlex.inputmethod.macos.Pinyin.Other";
    CHECK(!RLXExactPinyin(other));
}

static SecRequirementRef requirement(NSString *cdhash) {
    NSString *rule = [NSString stringWithFormat:@"cdhash H\"%@\"", cdhash];
    SecRequirementRef req = NULL;
    CHECK(!SecRequirementCreateWithString((__bridge CFStringRef)rule, kSecCSDefaultFlags, &req));
    return req;
}

static NSString *testHash(NSURL *url) {
    SecStaticCodeRef code = NULL;
    CHECK(!SecStaticCodeCreateWithPath((__bridge CFURLRef)url, kSecCSDefaultFlags, &code));
    CFDictionaryRef raw = NULL;
    CHECK(!SecCodeCopySigningInformation(code, kSecCSDefaultFlags, &raw));
    CFRelease(code);
    NSDictionary *info = CFBridgingRelease(raw);
    NSData *data = info[(__bridge NSString *)kSecCodeInfoUnique];
    CHECK(data.length == 20);
    NSMutableString *hex = [NSMutableString string];
    const uint8_t *bytes = data.bytes;
    for (NSUInteger i = 0; i < data.length; ++i) [hex appendFormat:@"%02x", bytes[i]];
    return hex;
}

static RLXProcessInstance checkChild(NSURL *url, NSURL *other, SecRequirementRef pass,
                                     SecRequirementRef reject) {
    // Only the two byte-identical, bare contract executables in a private temp dir.
    NSTask *child = [NSTask new];
    NSPipe *pipe = [NSPipe pipe];
    child.executableURL = url;
    child.arguments = @[@"--wait"];
    child.standardInput = pipe;
    CHECK([child launchAndReturnError:NULL]);
    pid_t pid = child.processIdentifier;
    RLXProcessInstance instance, changed;
    CHECK(RLXValidateProcess(pid, url.path, pass, &instance) == RLXOriginOK);
    CHECK(RLXValidateProcess(pid, other.path, pass, &changed) == RLXOriginProcess);
    CHECK(RLXValidateProcess(pid, url.path, reject, &changed) == RLXOriginSignature);
    CHECK(RLXValidateProcess(pid, url.path, pass, &changed) == RLXOriginOK);
    CHECK(RLXSameProcess(instance, changed));
    CHECK(RLXValidateCommunityProcess(pid, url.path, pass, &changed) == RLXOriginOK);
    CHECK(RLXSameProcess(instance, changed));
    CHECK(RLXValidateCommunityProcess(pid, url.path, reject, &changed) == RLXOriginSignature);
    CHECK(RLXValidateCommunityProcess(pid, other.path, pass, &changed) == RLXOriginProcess);
    changed.microseconds ^= 1;
    CHECK(!RLXSameProcess(instance, changed));
    changed = instance;
    changed.inode ^= 1;
    CHECK(!RLXSameProcess(instance, changed));
    [pipe.fileHandleForWriting closeFile];
    [child waitUntilExit];
    CHECK(child.terminationStatus == 0);
    return instance;
}

int main(int argc, const char *argv[]) {
    @autoreleasepool {
        if (argc == 2 && !strcmp(argv[1], "--wait")) {
            struct pollfd p = {STDIN_FILENO, POLLIN, 0};
            char c;
            return poll(&p, 1, 8000) > 0 && read(STDIN_FILENO, &c, 1) == 0 ? 0 : 1;
        }
        CHECK(argc == 1);
        checkInputMode();
        NSURL *first = [NSURL fileURLWithPath:[NSString stringWithUTF8String:argv[0]]];
        NSURL *second = [first URLByAppendingPathExtension:@"twin"];
        NSData *bytes = [NSData dataWithContentsOfURL:first];
        CHECK(bytes && [bytes isEqual:[NSData dataWithContentsOfURL:second]]);
        NSString *hash = testHash(first);
        CHECK([testHash(second) isEqual:hash]);
        NSString *different = [hash stringByReplacingCharactersInRange:NSMakeRange(0, 1)
                                                            withString:[hash hasPrefix:@"0"] ? @"1" : @"0"];
        SecRequirementRef pass = requirement(hash), reject = requirement(different);
        CHECK(!RLXValidateBundle(first.path, pass));
        RLXProcessInstance a = checkChild(first, second, pass, reject);
        RLXProcessInstance b = checkChild(second, first, pass, reject);
        CHECK(a.inode != b.inode && !RLXSameProcess(a, b));
        CFRelease(pass);
        CFRelease(reject);
        puts("IMK origin contract passed: synthetic TIS, process identity, signature and same-byte copy.");
    }
    return 0;
}
