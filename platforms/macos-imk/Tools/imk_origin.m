#import "imk_origin.h"
#include <libproc.h>
#include <unistd.h>

BOOL RLXSameProcess(RLXProcessInstance a, RLXProcessInstance b) {
    return a.pid == b.pid && a.uid == b.uid && a.seconds == b.seconds &&
           a.microseconds == b.microseconds && a.device == b.device && a.inode == b.inode;
}

BOOL RLXExactPinyin(NSDictionary *properties) {
    return [properties[(__bridge NSString *)kTISPropertyBundleID]
               isEqual:@"org.radishlex.inputmethod.macos"] &&
           [properties[(__bridge NSString *)kTISPropertyInputSourceID]
               isEqual:@"org.radishlex.inputmethod.macos.Pinyin"] &&
           [properties[(__bridge NSString *)kTISPropertyInputSourceCategory]
               isEqual:(__bridge NSString *)kTISCategoryKeyboardInputSource] &&
           [properties[(__bridge NSString *)kTISPropertyInputSourceType]
               isEqual:(__bridge NSString *)kTISTypeKeyboardInputMode] &&
           properties[(__bridge NSString *)kTISPropertyInputSourceIsEnabled] == (__bridge id)kCFBooleanTrue &&
           properties[(__bridge NSString *)kTISPropertyInputSourceIsSelected] == (__bridge id)kCFBooleanTrue &&
           properties[(__bridge NSString *)kTISPropertyInputSourceIsSelectCapable] == (__bridge id)kCFBooleanTrue;
}

static BOOL mainExecutableMatches(NSDictionary *info, NSString *executable) {
    NSURL *url = info[(__bridge NSString *)kSecCodeInfoMainExecutable];
    return [url isKindOfClass:NSURL.class] && url.isFileURL && [url.path isEqual:executable] &&
           [executable.stringByResolvingSymlinksInPath isEqual:executable];
}

static BOOL developmentSigner(NSDictionary *info) {
    // The caller's requirement also pins the Apple anchor, identifier and CDHash.
    NSArray *chain = info[(__bridge NSString *)kSecCodeInfoCertificates];
    NSString *team = info[(__bridge NSString *)kSecCodeInfoTeamIdentifier];
    if (![chain isKindOfClass:NSArray.class] || chain.count < 2 ||
        ![team isKindOfClass:NSString.class] || team.length == 0) return NO;
    CFStringRef name = NULL;
    OSStatus status = SecCertificateCopyCommonName((__bridge SecCertificateRef)chain.firstObject, &name);
    NSString *commonName = CFBridgingRelease(name);
    return status == errSecSuccess && [commonName hasPrefix:@"Apple Development: "];
}

static BOOL communitySigner(NSDictionary *info) {
    NSNumber *flags = info[(__bridge NSString *)kSecCodeInfoFlags];
    NSArray *chain = info[(__bridge NSString *)kSecCodeInfoCertificates];
    return [flags isKindOfClass:NSNumber.class] &&
           flags.unsignedLongLongValue == kSecCodeSignatureAdhoc &&
           [info[(__bridge NSString *)kSecCodeInfoIdentifier] isEqual:@"org.radishlex.inputmethod.macos"] &&
           !info[(__bridge NSString *)kSecCodeInfoTeamIdentifier] &&
           (!chain || ([chain isKindOfClass:NSArray.class] && chain.count == 0));
}

static BOOL validateBundle(NSString *bundle, SecRequirementRef requirement, BOOL community) {
    if (!requirement) return NO;
    NSURL *url = [NSURL fileURLWithPath:bundle isDirectory:YES];
    SecStaticCodeRef code = NULL;
    if (SecStaticCodeCreateWithPath((__bridge CFURLRef)url, kSecCSDefaultFlags, &code) ||
        !code) return NO;
    // Check every slice and nested resource, then match the host architecture
    // against the independent CDHash, not a hash read out of this installation.
    SecCSFlags flags = kSecCSStrictValidate | kSecCSCheckNestedCode | kSecCSCheckAllArchitectures;
    CFDictionaryRef raw = NULL;
    BOOL valid = SecStaticCodeCheckValidity(code, flags, NULL) == errSecSuccess &&
                 SecStaticCodeCheckValidity(code, kSecCSDefaultFlags, requirement) == errSecSuccess &&
                 SecCodeCopySigningInformation(code, kSecCSSigningInformation, &raw) == errSecSuccess;
    CFRelease(code);
    NSDictionary *info = CFBridgingRelease(raw);
    NSString *executable = [bundle stringByAppendingPathComponent:@"Contents/MacOS/RadishLex"];
    return valid && mainExecutableMatches(info, executable) &&
           (community ? communitySigner(info) : developmentSigner(info));
}

BOOL RLXValidateBundle(NSString *bundle, SecRequirementRef requirement) {
    return validateBundle(bundle, requirement, NO);
}

BOOL RLXValidateCommunityBundle(NSString *bundle, SecRequirementRef requirement) {
    return validateBundle(bundle, requirement, YES);
}

static BOOL observe(pid_t pid, NSString *executable, RLXProcessInstance *sample) {
    struct proc_bsdinfo bsd = {0};
    if (pid <= 1 ||
        proc_pidinfo(pid, PROC_PIDTBSDINFO, 0, &bsd, sizeof(bsd)) != (int)sizeof(bsd) ||
        bsd.pbi_pid != (uint32_t)pid || bsd.pbi_uid != getuid() || bsd.pbi_ruid != getuid() ||
        !bsd.pbi_start_tvsec) return NO;

    char path[PROC_PIDPATHINFO_MAXSIZE] = {0};
    int length = proc_pidpath(pid, path, sizeof(path));
    struct stat file;
    if (length <= 0 || length >= (int)sizeof(path) ||
        strcmp(path, executable.fileSystemRepresentation) || lstat(path, &file) ||
        !S_ISREG(file.st_mode) || file.st_uid != getuid() || file.st_nlink != 1 ||
        (file.st_mode & 07022) != 0) return NO;

    *sample = (RLXProcessInstance){
        pid, bsd.pbi_uid, bsd.pbi_start_tvsec, bsd.pbi_start_tvusec, file.st_dev, file.st_ino
    };
    return YES;
}

static RLXOriginResult validateProcess(pid_t pid, NSString *executable, SecRequirementRef requirement,
                                       RLXProcessInstance *instance, BOOL community) {
    RLXProcessInstance initial;
    if (!requirement || !instance || !observe(pid, executable, &initial)) return RLXOriginProcess;
    NSDictionary *selector = @{(__bridge NSString *)kSecGuestAttributePid: @(pid)};
    SecCodeRef guest = NULL;
    if (SecCodeCopyGuestWithAttributes(NULL, (__bridge CFDictionaryRef)selector,
                                       kSecCSDefaultFlags, &guest) || !guest) return RLXOriginProcess;

    // Signing information by itself describes disk state. Require dynamic validity as well.
    SecStaticCodeRef origin = NULL;
    CFDictionaryRef raw = NULL;
    BOOL valid = SecCodeCheckValidity(guest, kSecCSDefaultFlags, requirement) == errSecSuccess &&
                 SecCodeCopyStaticCode(guest, kSecCSDefaultFlags, &origin) == errSecSuccess &&
                 origin && SecCodeCopySigningInformation(origin, community ? kSecCSSigningInformation : kSecCSDefaultFlags, &raw) == errSecSuccess &&
                 SecCodeCheckValidity(guest, kSecCSDefaultFlags, requirement) == errSecSuccess;
    if (origin) CFRelease(origin);
    CFRelease(guest);
    NSDictionary *info = CFBridgingRelease(raw);
    if (!valid || !mainExecutableMatches(info, executable) ||
        (community && !communitySigner(info))) return RLXOriginSignature;
    if (!observe(pid, executable, instance) || !RLXSameProcess(initial, *instance)) return RLXOriginChanged;
    return RLXOriginOK;
}

RLXOriginResult RLXValidateProcess(pid_t pid, NSString *executable,
                                   SecRequirementRef requirement, RLXProcessInstance *instance) {
    return validateProcess(pid, executable, requirement, instance, NO);
}

RLXOriginResult RLXValidateCommunityProcess(pid_t pid, NSString *executable,
                                           SecRequirementRef requirement, RLXProcessInstance *instance) {
    return validateProcess(pid, executable, requirement, instance, YES);
}
