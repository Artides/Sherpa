<?xml version="1.0" encoding="UTF-8"?>
<!-- {{headerText}} -->
<Scheme
   LastUpgradeVersion = "2710"
   version = "1.7">
   <BuildAction
      parallelizeBuildables = "YES"
      buildImplicitDependencies = "YES">
      <BuildActionEntries>
         <BuildActionEntry
            buildForTesting = "YES"
            buildForRunning = "YES"
            buildForProfiling = "YES"
            buildForArchiving = "YES"
            buildForAnalyzing = "YES">
            <BuildableReference
               BuildableIdentifier = "primary"
               BlueprintIdentifier = "{{app.ids.target}}"
               BuildableName = "{{app.Product}}.app"
               BlueprintName = "{{app.Product}}"
               ReferencedContainer = "container:{{app.Product}}.xcodeproj">
            </BuildableReference>
         </BuildActionEntry>
      </BuildActionEntries>
   </BuildAction>
{{#if app.viewHosts}}
   <TestAction
      buildConfiguration = "Debug"
      selectedDebuggerIdentifier = "Xcode.DebuggerFoundation.Debugger.LLDB"
      selectedLauncherIdentifier = "Xcode.DebuggerFoundation.Launcher.LLDB"
      shouldUseLaunchSchemeArgsEnv = "YES">
      <Testables>
{{#each app.viewHosts}}
         <TestableReference
            skipped = "NO">
            <BuildableReference
               BuildableIdentifier = "primary"
               BlueprintIdentifier = "{{ids.hostTarget}}"
               BuildableName = "{{Module}}ViewTests.xctest"
               BlueprintName = "{{Module}}ViewTests"
               ReferencedContainer = "container:{{@root.app.Product}}.xcodeproj">
            </BuildableReference>
         </TestableReference>
{{/each}}
      </Testables>
   </TestAction>
{{/if}}
   <LaunchAction
      buildConfiguration = "Debug"
      launchStyle = "0"
      useCustomWorkingDirectory = "NO"
      ignoresPersistentStateOnLaunch = "NO"
      debugDocumentVersioning = "YES"
      allowLocationSimulation = "YES">
      <BuildableProductRunnable
         runnableDebuggingMode = "0">
         <BuildableReference
            BuildableIdentifier = "primary"
            BlueprintIdentifier = "{{app.ids.target}}"
            BuildableName = "{{app.Product}}.app"
            BlueprintName = "{{app.Product}}"
            ReferencedContainer = "container:{{app.Product}}.xcodeproj">
         </BuildableReference>
      </BuildableProductRunnable>
   </LaunchAction>
   <ArchiveAction
      buildConfiguration = "Release"
      revealArchiveInOrganizer = "YES">
   </ArchiveAction>
</Scheme>
