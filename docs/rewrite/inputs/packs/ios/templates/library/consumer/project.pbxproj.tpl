// !$*UTF8*$!
// {{headerText}}
{
	archiveVersion = 1;
	classes = {
	};
	objectVersion = 77;
	objects = {

/* Begin PBXBuildFile section */
		{{app.ids.bf}} /* ConsumerKit in Frameworks */ = {isa = PBXBuildFile; productRef = {{app.ids.dep}} /* ConsumerKit */; };
/* End PBXBuildFile section */

/* Begin PBXFileReference section */
		{{app.ids.product}} /* Consumer.app */ = {isa = PBXFileReference; explicitFileType = wrapper.application; includeInIndex = 0; path = Consumer.app; sourceTree = BUILT_PRODUCTS_DIR; };
		{{app.ids.baseXcconfig}} /* Consumer.xcconfig */ = {isa = PBXFileReference; lastKnownFileType = text.xcconfig; path = Consumer.xcconfig; sourceTree = "<group>"; };
/* End PBXFileReference section */

/* Begin PBXFileSystemSynchronizedRootGroup section */
		{{app.ids.appFolder}} /* Consumer */ = {
			isa = PBXFileSystemSynchronizedRootGroup;
			path = Consumer;
			sourceTree = "<group>";
		};
/* End PBXFileSystemSynchronizedRootGroup section */

/* Begin PBXFrameworksBuildPhase section */
		{{app.ids.frameworks}} /* Frameworks */ = {
			isa = PBXFrameworksBuildPhase;
			buildActionMask = 2147483647;
			files = (
				{{app.ids.bf}} /* ConsumerKit in Frameworks */,
			);
			runOnlyForDeploymentPostprocessing = 0;
		};
/* End PBXFrameworksBuildPhase section */

/* Begin PBXGroup section */
		{{app.ids.mainGroup}} = {
			isa = PBXGroup;
			children = (
				{{app.ids.baseXcconfig}} /* Consumer.xcconfig */,
				{{app.ids.appFolder}} /* Consumer */,
				{{app.ids.productsGroup}} /* Products */,
			);
			sourceTree = "<group>";
		};
		{{app.ids.productsGroup}} /* Products */ = {
			isa = PBXGroup;
			children = (
				{{app.ids.product}} /* Consumer.app */,
			);
			name = Products;
			sourceTree = "<group>";
		};
/* End PBXGroup section */

/* Begin PBXNativeTarget section */
		{{app.ids.target}} /* Consumer */ = {
			isa = PBXNativeTarget;
			buildConfigurationList = {{app.ids.listTgt}} /* Build configuration list for PBXNativeTarget "Consumer" */;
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
				{{app.ids.appFolder}} /* Consumer */,
			);
			name = Consumer;
			packageProductDependencies = (
				{{app.ids.dep}} /* ConsumerKit */,
			);
			productName = Consumer;
			productReference = {{app.ids.product}} /* Consumer.app */;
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
			buildConfigurationList = {{app.ids.listProj}} /* Build configuration list for PBXProject "Consumer" */;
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
			);
			preferredProjectObjectVersion = 77;
			productRefGroup = {{app.ids.productsGroup}} /* Products */;
			projectDirPath = "";
			projectRoot = "";
			targets = (
				{{app.ids.target}} /* Consumer */,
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
			baseConfigurationReference = {{app.ids.baseXcconfig}} /* Consumer.xcconfig */;
			buildSettings = {
				DEBUG_INFORMATION_FORMAT = dwarf;
				ONLY_ACTIVE_ARCH = YES;
				SWIFT_ACTIVE_COMPILATION_CONDITIONS = "DEBUG $(inherited)";
				SWIFT_OPTIMIZATION_LEVEL = "-Onone";
			};
			name = Debug;
		};
		{{app.ids.cfgProjRelease}} /* Release */ = {
			isa = XCBuildConfiguration;
			baseConfigurationReference = {{app.ids.baseXcconfig}} /* Consumer.xcconfig */;
			buildSettings = {
				SWIFT_COMPILATION_MODE = wholemodule;
			};
			name = Release;
		};
		{{app.ids.cfgTgtDebug}} /* Debug */ = {
			isa = XCBuildConfiguration;
			baseConfigurationReference = {{app.ids.baseXcconfig}} /* Consumer.xcconfig */;
			buildSettings = {
			};
			name = Debug;
		};
		{{app.ids.cfgTgtRelease}} /* Release */ = {
			isa = XCBuildConfiguration;
			baseConfigurationReference = {{app.ids.baseXcconfig}} /* Consumer.xcconfig */;
			buildSettings = {
			};
			name = Release;
		};
/* End XCBuildConfiguration section */

/* Begin XCConfigurationList section */
		{{app.ids.listProj}} /* Build configuration list for PBXProject "Consumer" */ = {
			isa = XCConfigurationList;
			buildConfigurations = (
				{{app.ids.cfgProjDebug}} /* Debug */,
				{{app.ids.cfgProjRelease}} /* Release */,
			);
			defaultConfigurationIsVisible = 0;
			defaultConfigurationName = Release;
		};
		{{app.ids.listTgt}} /* Build configuration list for PBXNativeTarget "Consumer" */ = {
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
/* End XCLocalSwiftPackageReference section */

/* Begin XCSwiftPackageProductDependency section */
		{{app.ids.dep}} /* ConsumerKit */ = {
			isa = XCSwiftPackageProductDependency;
			productName = ConsumerKit;
		};
/* End XCSwiftPackageProductDependency section */
	};
	rootObject = {{app.ids.project}} /* Project object */;
}
