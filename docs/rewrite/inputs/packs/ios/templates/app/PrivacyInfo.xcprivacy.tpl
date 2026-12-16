<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<!-- Written by sherpa from the data uses and the marks of the ports the app wires. Never edited by hand. -->
<plist version="1.0">
<dict>
	<key>NSPrivacyTracking</key>
	{{#if app.tracking}}<true/>{{else}}<false/>{{/if}}
	<key>NSPrivacyTrackingDomains</key>
	<array/>
	<key>NSPrivacyCollectedDataTypes</key>
	<array>
{{#each app.privacyData}}
		<dict>
			<key>NSPrivacyCollectedDataType</key>
			<string>{{category}}</string>
			<key>NSPrivacyCollectedDataTypeLinked</key>
			{{#if linked}}<true/>{{else}}<false/>{{/if}}
			<key>NSPrivacyCollectedDataTypeTracking</key>
			{{#if tracking}}<true/>{{else}}<false/>{{/if}}
			<key>NSPrivacyCollectedDataTypePurposes</key>
			<array>
				<string>NSPrivacyCollectedDataTypePurposeAppFunctionality</string>
			</array>
		</dict>
{{/each}}
	</array>
	<key>NSPrivacyAccessedAPITypes</key>
	<array>
{{#each app.reasons}}
		<dict>
			<key>NSPrivacyAccessedAPIType</key>
			<string>{{type}}</string>
			<key>NSPrivacyAccessedAPITypeReasons</key>
			<array>
{{#each codes}}
				<string>{{code}}</string>
{{/each}}
			</array>
		</dict>
{{/each}}
	</array>
</dict>
</plist>
