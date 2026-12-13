<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<!-- {{headerText}} -->
<plist version="1.0">
<dict>
	<key>CFBundleDisplayName</key>
	<string>{{app.name}}</string>
	<key>CFBundleDevelopmentRegion</key>
	<string>{{app.sourceLanguage}}</string>
	<key>CFBundleLocalizations</key>
	<array>
{{#each app.languages}}
		<string>{{this}}</string>
{{/each}}
	</array>
{{#each app.usage}}
	<key>{{key}}</key>
	<string>{{text}}</string>
{{/each}}
{{#if app.background}}
	<key>UIBackgroundModes</key>
	<array>
{{#each app.background}}
		<string>{{mode}}</string>
{{/each}}
	</array>
{{/if}}
	<key>UILaunchScreen</key>
	<dict>
		<key>UIColorName</key>
		<string>LaunchBackground</string>
	</dict>
	<key>UIApplicationSceneManifest</key>
	<dict>
		<key>UIApplicationSupportsMultipleScenes</key>
		<true/>
	</dict>
	<key>UISupportedInterfaceOrientations</key>
	<array>
		<string>UIInterfaceOrientationPortrait</string>
		<string>UIInterfaceOrientationLandscapeLeft</string>
		<string>UIInterfaceOrientationLandscapeRight</string>
	</array>
	<key>UISupportedInterfaceOrientations~ipad</key>
	<array>
		<string>UIInterfaceOrientationPortrait</string>
		<string>UIInterfaceOrientationPortraitUpsideDown</string>
		<string>UIInterfaceOrientationLandscapeLeft</string>
		<string>UIInterfaceOrientationLandscapeRight</string>
	</array>
	<key>ITSAppUsesNonExemptEncryption</key>
	<false/>
</dict>
</plist>
