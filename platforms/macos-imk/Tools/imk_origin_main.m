#import "imk_origin.h"
#import <AppKit/AppKit.h>
#include <limits.h>
#include <pwd.h>
#include <unistd.h>

static BOOL currentPinyin(void) {
    TISInputSourceRef source = TISCopyCurrentKeyboardInputSource();
    if (!source) return NO;
    CFStringRef keys[] = {
        kTISPropertyBundleID, kTISPropertyInputSourceID, kTISPropertyInputSourceCategory,
        kTISPropertyInputSourceType, kTISPropertyInputSourceIsEnabled,
        kTISPropertyInputSourceIsSelected, kTISPropertyInputSourceIsSelectCapable
    };
    NSMutableDictionary *properties = [NSMutableDictionary dictionary];
    for (size_t i = 0; i < sizeof(keys) / sizeof(keys[0]); ++i) {
        CFTypeRef value = TISGetInputSourceProperty(source, keys[i]);
        if (value) properties[(__bridge NSString *)keys[i]] = (__bridge id)value;
    }
    CFRelease(source);
    return RLXExactPinyin(properties);
}

static pid_t textEditPID(void) {
    NSRunningApplication *front = NSWorkspace.sharedWorkspace.frontmostApplication;
    if (!front || ![front.bundleIdentifier isEqual:@"com.apple.TextEdit"] ||
        front.terminated || front.processIdentifier <= 1) return 0;
    return front.processIdentifier;
}

static BOOL fixedInstallation(NSString *bundle) {
    struct stat console;
    if (stat("/dev/console", &console) || console.st_uid != getuid()) return NO;
    struct passwd *account = getpwuid(getuid());
    if (!account || !account->pw_dir) return NO;
    NSString *home = [NSString stringWithUTF8String:account->pw_dir];
    return [bundle isEqual:[home stringByAppendingPathComponent:
                      @"Library/Input Methods/RadishLexInputMethod.app"]];
}

static RLXOriginResult check(NSString *bundle, SecRequirementRef requirement, pid_t pid, BOOL community) {
    if (pid && !fixedInstallation(bundle)) return RLXOriginProcess;
    BOOL valid = community ? RLXValidateCommunityBundle(bundle, requirement)
                           : RLXValidateBundle(bundle, requirement);
    if (!valid) return RLXOriginBundle;
    if (!pid) {
        puts("static");
        return RLXOriginOK;
    }
    pid_t client = textEditPID();
    if (!client) return RLXOriginClient;
    if (!currentPinyin()) return RLXOriginSource;
    for (NSRunningApplication *app in [NSRunningApplication
             runningApplicationsWithBundleIdentifier:@"org.radishlex.inputmethod.macos"]) {
        if (!app.terminated && app.processIdentifier != pid) return RLXOriginProcess;
    }
    RLXProcessInstance instance;
    NSString *main = [bundle stringByAppendingPathComponent:@"Contents/MacOS/RadishLex"];
    RLXOriginResult result = community ? RLXValidateCommunityProcess(pid, main, requirement, &instance)
                                       : RLXValidateProcess(pid, main, requirement, &instance);
    if (result != RLXOriginOK) return result;
    if (!currentPinyin() || textEditPID() != client) return RLXOriginChanged;

    // Private pipe to the driver. Only a digest is reported to the operator.
    printf("live %llu %llu %d\n", (unsigned long long)instance.seconds,
           (unsigned long long)instance.microseconds, client);
    return RLXOriginOK;
}

int main(int argc, const char *argv[]) {
    @autoreleasepool {
        BOOL community = argc == 5 && !strcmp(argv[4], "community-adhoc-v1");
        if ((argc != 4 && !community) || getuid() != geteuid() || !getuid()) return 2;
        NSString *bundle = [NSString stringWithUTF8String:argv[1]];
        if (!bundle.isAbsolutePath || ![bundle.lastPathComponent isEqual:@"RadishLexInputMethod.app"] ||
            ![bundle.stringByResolvingSymlinksInPath isEqual:bundle]) return 2;
        if (strlen(argv[2]) != 40 || strspn(argv[2], "0123456789abcdef") != 40) return 2;
        if (!argv[3][0] || strspn(argv[3], "0123456789") != strlen(argv[3])) return 2;
        long pid = strtol(argv[3], NULL, 10);
        if (pid < 0 || pid == 1 || pid > INT_MAX) return 2;
        NSString *predicate = community ? [NSString stringWithFormat:
            @"identifier \"org.radishlex.inputmethod.macos\" and cdhash H\"%s\"", argv[2]]
            : [NSString stringWithFormat:
            @"anchor apple generic and identifier \"org.radishlex.inputmethod.macos\" and cdhash H\"%s\"",
            argv[2]];
        SecRequirementRef requirement = NULL;
        if (SecRequirementCreateWithString((__bridge CFStringRef)predicate, kSecCSDefaultFlags,
                                            &requirement) || !requirement) return RLXOriginSignature;
        RLXOriginResult result = check(bundle, requirement, (pid_t)pid, community);
        CFRelease(requirement);
        return result;
    }
}
