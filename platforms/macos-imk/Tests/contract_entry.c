// Both contract binaries link their production entry as RLXContractLinkedMain.
// An accidental launch must not reach IMK, preferences or the user's data root.
#include <sysexits.h>

int main(void) {
  return EX_UNAVAILABLE;
}
