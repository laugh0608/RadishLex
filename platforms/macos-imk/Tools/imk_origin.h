#import <Carbon/Carbon.h>
#import <Foundation/Foundation.h>
#import <Security/Security.h>
#include <sys/stat.h>

typedef enum {
    RLXOriginOK = 0,
    RLXOriginBundle = 10,
    RLXOriginProcess = 11,
    RLXOriginSignature = 12,
    RLXOriginSource = 13,
    RLXOriginClient = 14,
    RLXOriginChanged = 15,
} RLXOriginResult;

typedef struct {
    pid_t pid;
    uid_t uid;
    uint64_t seconds;
    uint64_t microseconds;
    dev_t device;
    ino_t inode;
} RLXProcessInstance;

BOOL RLXSameProcess(RLXProcessInstance left, RLXProcessInstance right);
BOOL RLXExactPinyin(NSDictionary *properties);
BOOL RLXValidateBundle(NSString *bundle, SecRequirementRef requirement);
BOOL RLXValidateCommunityBundle(NSString *bundle, SecRequirementRef requirement);
RLXOriginResult RLXValidateCommunityProcess(pid_t pid, NSString *executable,
                                           SecRequirementRef requirement, RLXProcessInstance *instance);
RLXOriginResult RLXValidateProcess(pid_t pid, NSString *executable,
                                   SecRequirementRef requirement, RLXProcessInstance *instance);
