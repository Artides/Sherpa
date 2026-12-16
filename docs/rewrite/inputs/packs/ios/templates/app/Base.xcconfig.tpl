// {{headerText}}
// The build settings of the app {{app.app}}. The identity and the version are in Release.xcconfig, from the release record.
#include "Release.xcconfig"

PRODUCT_NAME = {{app.Product}}
INFOPLIST_FILE = Info.plist
// Xcode adds the bundle keys (identifier, version, executable) to Info.plist from these settings.
GENERATE_INFOPLIST_FILE = YES
INFOPLIST_KEY_CFBundleDisplayName = {{app.name}}
ASSETCATALOG_COMPILER_APPICON_NAME = AppIcon
{{#if hasEntitlements}}
CODE_SIGN_ENTITLEMENTS = {{app.Product}}.entitlements
{{/if}}
IPHONEOS_DEPLOYMENT_TARGET = 17.0
SDKROOT = iphoneos
SUPPORTED_PLATFORMS = iphoneos iphonesimulator
TARGETED_DEVICE_FAMILY = {{#if is.devices.iphone}}1{{else}}1,2{{/if}}
SWIFT_VERSION = 6.0
LD_RUNPATH_SEARCH_PATHS = $(inherited) @executable_path/Frameworks
ALWAYS_SEARCH_USER_PATHS = NO
ENABLE_USER_SCRIPT_SANDBOXING = YES
LOCALIZATION_PREFERS_STRING_CATALOGS = NO
