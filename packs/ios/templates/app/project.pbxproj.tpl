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
/* End PBXBuildFile section */

/* Begin PBXFileReference section */
		{{app.ids.product}} /* {{app.Product}}.app */ = {isa = PBXFileReference; explicitFileType = wrapper.application; includeInIndex = 0; path = {{app.Product}}.app; sourceTree = BUILT_PRODUCTS_DIR; };
		{{app.ids.baseXcconfig}} /* Base.xcconfig */ = {isa = PBXFileReference; lastKnownFileType = text.xcconfig; path = Base.xcconfig; sourceTree = "<group>"; };
		{{app.ids.releaseXcconfig}} /* Release.xcconfig */ = {isa = PBXFileReference; lastKnownFileType = text.xcconfig; path = Release.xcconfig; sourceTree = "<group>"; };
		{{app.ids.infoPlist}} /* Info.plist */ = {isa = PBXFileReference; lastKnownFileType = text.plist.xml; path = Info.plist; sourceTree = "<group>"; };
{{#if hasEntitlements}}
		{{app.ids.entitlements}} /* {{app.Product}}.entitlements */ = {isa = PBXFileReference; lastKnownFileType = text.plist.entitlements; path = {{app.Product}}.entitlements; sourceTree = "<group>"; };
{{/if}}
/* End PBXFileReference section */

/* Begin PBXFileSystemSynchronizedRootGroup section */
		{{app.ids.appFolder}} /* {{app.Product}} */ = {
			isa = PBXFileSystemSynchronizedRootGroup;
			path = {{app.Product}};
			sourceTree = "<group>";
		};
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
/* End PBXNativeTarget section */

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
/* End PBXResourcesBuildPhase section */

/* Begin PBXSourcesBuildPhase section */
		{{app.ids.sources}} /* Sources */ = {
			isa = PBXSourcesBuildPhase;
			buildActionMask = 2147483647;
			files = (
			);
			runOnlyForDeploymentPostprocessing = 0;
		};
/* End PBXSourcesBuildPhase section */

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
/* End XCSwiftPackageProductDependency section */
	};
	rootObject = {{app.ids.project}} /* Project object */;
}
