// !$*UTF8*$!
// {{headerText}}
{
	archiveVersion = 1;
	classes = {
	};
	objectVersion = 77;
	objects = {

/* Begin PBXBuildFile section */
		{{app.ids.bfRoot}} /* {{app.Module}} in Frameworks */ = {isa = PBXBuildFile; productRef = {{app.ids.depRoot}} /* {{app.Module}} */; };
{{#each app.ports}}
		{{ids.bfPort}} /* {{Module}} in Frameworks */ = {isa = PBXBuildFile; productRef = {{ids.depPort}} /* {{Module}} */; };
{{/each}}
{{#each app.owned}}
		{{ids.bf}} /* {{moduleName}} in Frameworks */ = {isa = PBXBuildFile; productRef = {{ids.dep}} /* {{moduleName}} */; };
{{/each}}
{{#each app.viewHosts}}
{{#each products}}
		{{ids.bf}} /* {{Module}} in Frameworks */ = {isa = PBXBuildFile; productRef = {{ids.dep}} /* {{Module}} */; };
{{/each}}
{{/each}}
/* End PBXBuildFile section */

/* Begin PBXFileReference section */
		{{app.ids.product}} /* {{app.Product}}.app */ = {isa = PBXFileReference; explicitFileType = wrapper.application; includeInIndex = 0; path = {{app.Product}}.app; sourceTree = BUILT_PRODUCTS_DIR; };
		{{app.ids.baseXcconfig}} /* Base.xcconfig */ = {isa = PBXFileReference; lastKnownFileType = text.xcconfig; path = Base.xcconfig; sourceTree = "<group>"; };
		{{app.ids.releaseXcconfig}} /* Release.xcconfig */ = {isa = PBXFileReference; lastKnownFileType = text.xcconfig; path = Release.xcconfig; sourceTree = "<group>"; };
		{{app.ids.infoPlist}} /* Info.plist */ = {isa = PBXFileReference; lastKnownFileType = text.plist.xml; path = Info.plist; sourceTree = "<group>"; };
{{#if hasEntitlements}}
		{{app.ids.entitlements}} /* {{app.Product}}.entitlements */ = {isa = PBXFileReference; lastKnownFileType = text.plist.entitlements; path = {{app.Product}}.entitlements; sourceTree = "<group>"; };
{{/if}}
{{#each app.viewHosts}}
		{{ids.hostProduct}} /* {{Module}}ViewTests.xctest */ = {isa = PBXFileReference; explicitFileType = wrapper.cfbundle; includeInIndex = 0; path = {{Module}}ViewTests.xctest; sourceTree = BUILT_PRODUCTS_DIR; };
{{/each}}
/* End PBXFileReference section */

/* Begin PBXFileSystemSynchronizedRootGroup section */
		{{app.ids.appFolder}} /* {{app.Product}} */ = {
			isa = PBXFileSystemSynchronizedRootGroup;
			path = {{app.Product}};
			sourceTree = "<group>";
		};
{{#each app.viewHosts}}
		{{ids.hostFolder}} /* TestHost/{{Module}}ViewTests */ = {
			isa = PBXFileSystemSynchronizedRootGroup;
			path = TestHost/{{Module}}ViewTests;
			sourceTree = "<group>";
		};
{{/each}}
/* End PBXFileSystemSynchronizedRootGroup section */

/* Begin PBXFrameworksBuildPhase section */
		{{app.ids.frameworks}} /* Frameworks */ = {
			isa = PBXFrameworksBuildPhase;
			buildActionMask = 2147483647;
			files = (
				{{app.ids.bfRoot}} /* {{app.Module}} in Frameworks */,
{{#each app.ports}}
				{{ids.bfPort}} /* {{Module}} in Frameworks */,
{{/each}}
{{#each app.owned}}
				{{ids.bf}} /* {{moduleName}} in Frameworks */,
{{/each}}
			);
			runOnlyForDeploymentPostprocessing = 0;
		};
{{#each app.viewHosts}}
		{{ids.hostFrameworks}} /* Frameworks */ = {
			isa = PBXFrameworksBuildPhase;
			buildActionMask = 2147483647;
			files = (
{{#each products}}
				{{ids.bf}} /* {{Module}} in Frameworks */,
{{/each}}
			);
			runOnlyForDeploymentPostprocessing = 0;
		};
{{/each}}
/* End PBXFrameworksBuildPhase section */

/* Begin PBXGroup section */
		{{app.ids.mainGroup}} = {
			isa = PBXGroup;
			children = (
				{{app.ids.infoPlist}} /* Info.plist */,
{{#if hasEntitlements}}
				{{app.ids.entitlements}} /* {{app.Product}}.entitlements */,
{{/if}}
				{{app.ids.configGroup}} /* Config */,
				{{app.ids.appFolder}} /* {{app.Product}} */,
{{#each app.viewHosts}}
				{{ids.hostFolder}} /* TestHost/{{Module}}ViewTests */,
{{/each}}
				{{app.ids.productsGroup}} /* Products */,
			);
			sourceTree = "<group>";
		};
		{{app.ids.configGroup}} /* Config */ = {
			isa = PBXGroup;
			children = (
				{{app.ids.baseXcconfig}} /* Base.xcconfig */,
				{{app.ids.releaseXcconfig}} /* Release.xcconfig */,
			);
			path = Config;
			sourceTree = "<group>";
		};
		{{app.ids.productsGroup}} /* Products */ = {
			isa = PBXGroup;
			children = (
				{{app.ids.product}} /* {{app.Product}}.app */,
{{#each app.viewHosts}}
				{{ids.hostProduct}} /* {{Module}}ViewTests.xctest */,
{{/each}}
			);
			name = Products;
			sourceTree = "<group>";
		};
/* End PBXGroup section */

/* Begin PBXNativeTarget section */
		{{app.ids.target}} /* {{app.Product}} */ = {
			isa = PBXNativeTarget;
			buildConfigurationList = {{app.ids.listTgt}} /* Build configuration list for PBXNativeTarget "{{app.Product}}" */;
			buildPhases = (
				{{app.ids.sources}} /* Sources */,
				{{app.ids.frameworks}} /* Frameworks */,
				{{app.ids.resources}} /* Resources */,
			);
			buildRules = (
			);
			dependencies = (
			);
			fileSystemSynchronizedGroups = (
				{{app.ids.appFolder}} /* {{app.Product}} */,
			);
			name = {{app.Product}};
			packageProductDependencies = (
				{{app.ids.depRoot}} /* {{app.Module}} */,
{{#each app.ports}}
				{{ids.depPort}} /* {{Module}} */,
{{/each}}
{{#each app.owned}}
				{{ids.dep}} /* {{moduleName}} */,
{{/each}}
			);
			productName = {{app.Product}};
			productReference = {{app.ids.product}} /* {{app.Product}}.app */;
			productType = "com.apple.product-type.application";
		};
{{#each app.viewHosts}}
		{{ids.hostTarget}} /* {{Module}}ViewTests */ = {
			isa = PBXNativeTarget;
			buildConfigurationList = {{ids.listHost}} /* Build configuration list for PBXNativeTarget "{{Module}}ViewTests" */;
			buildPhases = (
				{{ids.hostSources}} /* Sources */,
				{{ids.hostFrameworks}} /* Frameworks */,
				{{ids.hostResources}} /* Resources */,
			);
			buildRules = (
			);
			dependencies = (
				{{ids.hostDependency}} /* PBXTargetDependency */,
			);
			fileSystemSynchronizedGroups = (
				{{ids.hostFolder}} /* TestHost/{{Module}}ViewTests */,
			);
			name = {{Module}}ViewTests;
			packageProductDependencies = (
{{#each products}}
				{{ids.dep}} /* {{Module}} */,
{{/each}}
			);
			productName = {{Module}}ViewTests;
			productReference = {{ids.hostProduct}} /* {{Module}}ViewTests.xctest */;
			productType = "com.apple.product-type.bundle.unit-test";
		};
{{/each}}
/* End PBXNativeTarget section */
{{#if app.viewHosts}}

/* Begin PBXContainerItemProxy section */
{{#each app.viewHosts}}
		{{ids.hostProxy}} /* PBXContainerItemProxy */ = {
			isa = PBXContainerItemProxy;
			containerPortal = {{@root.app.ids.project}} /* Project object */;
			proxyType = 1;
			remoteGlobalIDString = {{@root.app.ids.target}};
			remoteInfo = {{@root.app.Product}};
		};
{{/each}}
/* End PBXContainerItemProxy section */
{{/if}}

/* Begin PBXProject section */
		{{app.ids.project}} /* Project object */ = {
			isa = PBXProject;
			attributes = {
				BuildIndependentTargetsInParallel = 1;
				LastSwiftUpdateCheck = 2710;
				LastUpgradeCheck = 2710;
			};
			buildConfigurationList = {{app.ids.listProj}} /* Build configuration list for PBXProject "{{app.Product}}" */;
			developmentRegion = {{app.sourceLanguage}};
			hasScannedForEncodings = 0;
			knownRegions = (
{{#each app.languages}}
				{{this}},
{{/each}}
				Base,
			);
			mainGroup = {{app.ids.mainGroup}};
			minimizedProjectReferenceProxies = 1;
			packageReferences = (
				{{app.ids.pkgGenerated}} /* XCLocalSwiftPackageReference ".." */,
{{#each app.owned}}
				{{ids.pkg}} /* XCLocalSwiftPackageReference "../{{fromRoot}}" */,
{{/each}}
			);
			preferredProjectObjectVersion = 77;
			productRefGroup = {{app.ids.productsGroup}} /* Products */;
			projectDirPath = "";
			projectRoot = "";
			targets = (
				{{app.ids.target}} /* {{app.Product}} */,
{{#each app.viewHosts}}
				{{ids.hostTarget}} /* {{Module}}ViewTests */,
{{/each}}
			);
		};
/* End PBXProject section */

/* Begin PBXResourcesBuildPhase section */
		{{app.ids.resources}} /* Resources */ = {
			isa = PBXResourcesBuildPhase;
			buildActionMask = 2147483647;
			files = (
			);
			runOnlyForDeploymentPostprocessing = 0;
		};
{{#each app.viewHosts}}
		{{ids.hostResources}} /* Resources */ = {
			isa = PBXResourcesBuildPhase;
			buildActionMask = 2147483647;
			files = (
			);
			runOnlyForDeploymentPostprocessing = 0;
		};
{{/each}}
/* End PBXResourcesBuildPhase section */

/* Begin PBXSourcesBuildPhase section */
		{{app.ids.sources}} /* Sources */ = {
			isa = PBXSourcesBuildPhase;
			buildActionMask = 2147483647;
			files = (
			);
			runOnlyForDeploymentPostprocessing = 0;
		};
{{#each app.viewHosts}}
		{{ids.hostSources}} /* Sources */ = {
			isa = PBXSourcesBuildPhase;
			buildActionMask = 2147483647;
			files = (
			);
			runOnlyForDeploymentPostprocessing = 0;
		};
{{/each}}
/* End PBXSourcesBuildPhase section */
{{#if app.viewHosts}}

/* Begin PBXTargetDependency section */
{{#each app.viewHosts}}
		{{ids.hostDependency}} /* PBXTargetDependency */ = {
			isa = PBXTargetDependency;
			target = {{@root.app.ids.target}} /* {{@root.app.Product}} */;
			targetProxy = {{ids.hostProxy}} /* PBXContainerItemProxy */;
		};
{{/each}}
/* End PBXTargetDependency section */
{{/if}}

/* Begin XCBuildConfiguration section */
		{{app.ids.cfgProjDebug}} /* Debug */ = {
			isa = XCBuildConfiguration;
			baseConfigurationReference = {{app.ids.baseXcconfig}} /* Base.xcconfig */;
			buildSettings = {
				DEBUG_INFORMATION_FORMAT = dwarf;
				ENABLE_TESTABILITY = YES;
				GCC_OPTIMIZATION_LEVEL = 0;
				ONLY_ACTIVE_ARCH = YES;
				SWIFT_ACTIVE_COMPILATION_CONDITIONS = "DEBUG $(inherited)";
				SWIFT_OPTIMIZATION_LEVEL = "-Onone";
			};
			name = Debug;
		};
		{{app.ids.cfgProjRelease}} /* Release */ = {
			isa = XCBuildConfiguration;
			baseConfigurationReference = {{app.ids.baseXcconfig}} /* Base.xcconfig */;
			buildSettings = {
				DEBUG_INFORMATION_FORMAT = "dwarf-with-dsym";
				SWIFT_COMPILATION_MODE = wholemodule;
				VALIDATE_PRODUCT = YES;
			};
			name = Release;
		};
		{{app.ids.cfgTgtDebug}} /* Debug */ = {
			isa = XCBuildConfiguration;
			baseConfigurationReference = {{app.ids.baseXcconfig}} /* Base.xcconfig */;
			buildSettings = {
				PRODUCT_BUNDLE_IDENTIFIER = "$(SHERPA_APP_ID_DEBUG)";
			};
			name = Debug;
		};
		{{app.ids.cfgTgtRelease}} /* Release */ = {
			isa = XCBuildConfiguration;
			baseConfigurationReference = {{app.ids.baseXcconfig}} /* Base.xcconfig */;
			buildSettings = {
				PRODUCT_BUNDLE_IDENTIFIER = "$(SHERPA_APP_ID_RELEASE)";
			};
			name = Release;
		};
{{#each app.viewHosts}}
		{{ids.cfgHostDebug}} /* Debug */ = {
			isa = XCBuildConfiguration;
			buildSettings = {
				BUNDLE_LOADER = "$(TEST_HOST)";
				CODE_SIGNING_ALLOWED = NO;
				GENERATE_INFOPLIST_FILE = YES;
				INFOPLIST_FILE = "";
				IPHONEOS_DEPLOYMENT_TARGET = 17.0;
				PRODUCT_BUNDLE_IDENTIFIER = {{bundleId}};
				PRODUCT_NAME = {{Module}}ViewTests;
				SDKROOT = iphoneos;
				SUPPORTED_PLATFORMS = "iphoneos iphonesimulator";
				SWIFT_VERSION = 6.0;
				TARGETED_DEVICE_FAMILY = "1,2";
				TEST_HOST = "$(BUILT_PRODUCTS_DIR)/{{@root.app.Product}}.app/{{@root.app.Product}}";
			};
			name = Debug;
		};
		{{ids.cfgHostRelease}} /* Release */ = {
			isa = XCBuildConfiguration;
			buildSettings = {
				BUNDLE_LOADER = "$(TEST_HOST)";
				CODE_SIGNING_ALLOWED = NO;
				GENERATE_INFOPLIST_FILE = YES;
				INFOPLIST_FILE = "";
				IPHONEOS_DEPLOYMENT_TARGET = 17.0;
				PRODUCT_BUNDLE_IDENTIFIER = {{bundleId}};
				PRODUCT_NAME = {{Module}}ViewTests;
				SDKROOT = iphoneos;
				SUPPORTED_PLATFORMS = "iphoneos iphonesimulator";
				SWIFT_VERSION = 6.0;
				TARGETED_DEVICE_FAMILY = "1,2";
				TEST_HOST = "$(BUILT_PRODUCTS_DIR)/{{@root.app.Product}}.app/{{@root.app.Product}}";
			};
			name = Release;
		};
{{/each}}
/* End XCBuildConfiguration section */

/* Begin XCConfigurationList section */
		{{app.ids.listProj}} /* Build configuration list for PBXProject "{{app.Product}}" */ = {
			isa = XCConfigurationList;
			buildConfigurations = (
				{{app.ids.cfgProjDebug}} /* Debug */,
				{{app.ids.cfgProjRelease}} /* Release */,
			);
			defaultConfigurationIsVisible = 0;
			defaultConfigurationName = Release;
		};
		{{app.ids.listTgt}} /* Build configuration list for PBXNativeTarget "{{app.Product}}" */ = {
			isa = XCConfigurationList;
			buildConfigurations = (
				{{app.ids.cfgTgtDebug}} /* Debug */,
				{{app.ids.cfgTgtRelease}} /* Release */,
			);
			defaultConfigurationIsVisible = 0;
			defaultConfigurationName = Release;
		};
{{#each app.viewHosts}}
		{{ids.listHost}} /* Build configuration list for PBXNativeTarget "{{Module}}ViewTests" */ = {
			isa = XCConfigurationList;
			buildConfigurations = (
				{{ids.cfgHostDebug}} /* Debug */,
				{{ids.cfgHostRelease}} /* Release */,
			);
			defaultConfigurationIsVisible = 0;
			defaultConfigurationName = Release;
		};
{{/each}}
/* End XCConfigurationList section */

/* Begin XCLocalSwiftPackageReference section */
		{{app.ids.pkgGenerated}} /* XCLocalSwiftPackageReference ".." */ = {
			isa = XCLocalSwiftPackageReference;
			relativePath = ..;
		};
{{#each app.owned}}
		{{ids.pkg}} /* XCLocalSwiftPackageReference "../{{fromRoot}}" */ = {
			isa = XCLocalSwiftPackageReference;
			relativePath = "../{{fromRoot}}";
		};
{{/each}}
/* End XCLocalSwiftPackageReference section */

/* Begin XCSwiftPackageProductDependency section */
		{{app.ids.depRoot}} /* {{app.Module}} */ = {
			isa = XCSwiftPackageProductDependency;
			productName = {{app.Module}};
		};
{{#each app.ports}}
		{{ids.depPort}} /* {{Module}} */ = {
			isa = XCSwiftPackageProductDependency;
			productName = {{Module}};
		};
{{/each}}
{{#each app.owned}}
		{{ids.dep}} /* {{moduleName}} */ = {
			isa = XCSwiftPackageProductDependency;
			productName = {{moduleName}};
		};
{{/each}}
{{#each app.viewHosts}}
{{#each products}}
		{{ids.dep}} /* {{Module}} */ = {
			isa = XCSwiftPackageProductDependency;
			productName = {{Module}};
		};
{{/each}}
{{/each}}
/* End XCSwiftPackageProductDependency section */
	};
	rootObject = {{app.ids.project}} /* Project object */;
}
