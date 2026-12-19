#import <AppKit/AppKit.h>
#import <InputMethodKit/InputMethodKit.h>

@protocol RLXCandidatePanelOwner <NSObject>
- (void)candidatePanelDidRequestSelectionAtIndex:(NSUInteger)index
                                      selectionID:(uint64_t)selectionID;
@end

FOUNDATION_EXPORT NSInteger RLXCandidateIndexByMoving(
    NSInteger currentIndex, NSInteger offset, NSUInteger candidateCount);
FOUNDATION_EXPORT NSRect RLXCandidatePanelFrame(NSSize panelSize,
                                                NSRect anchorRect,
                                                NSRect visibleFrame,
                                                CGFloat gap);

@interface RLXCandidatePanel : NSObject

+ (instancetype)sharedPanel;
- (instancetype)init NS_UNAVAILABLE;

- (void)showCandidates:(NSArray<NSAttributedString *> *)candidates
         selectedIndex:(NSInteger)selectedIndex
           selectionID:(uint64_t)selectionID
           cursorIndex:(NSUInteger)cursorIndex
                client:(id<IMKTextInput>)client
                 owner:(id<RLXCandidatePanelOwner>)owner;
- (BOOL)setSelectedIndex:(NSInteger)selectedIndex
                   owner:(id<RLXCandidatePanelOwner>)owner;
- (void)hideForOwner:(id<RLXCandidatePanelOwner>)owner;

@end
