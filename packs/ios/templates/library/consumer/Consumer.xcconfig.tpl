// {{headerText}}
// The consumer app's settings: what INTEGRATION.md tells an app that uses {{library.name}} to do, and no more.
#include "../../library/{{library.name}}/Sherpa-InfoPlist.xcconfig"

GENERATE_INFOPLIST_FILE = YES
INFOPLIST_KEY_CFBundleDisplayName = Consumer
INFOPLIST_KEY_UILaunchScreen_Generation = YES
PRODUCT_NAME = Consumer
PRODUCT_BUNDLE_IDENTIFIER = local.sherpa.consumer
MARKETING_VERSION = 0.0.0
CURRENT_PROJECT_VERSION = 1
IPHONEOS_DEPLOYMENT_TARGET = {{platform.ios}}
SDKROOT = iphoneos
SUPPORTED_PLATFORMS = iphoneos iphonesimulator
TARGETED_DEVICE_FAMILY = 1
SWIFT_VERSION = 6.0
CODE_SIGNING_ALLOWED = NO
ENABLE_USER_SCRIPT_SANDBOXING = YES
