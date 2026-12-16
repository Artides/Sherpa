<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<!-- {{headerText}} -->
<plist version="1.0">
<dict>
{{#each app.entitlementList}}
	<key>{{key}}</key>
	<true/>
{{/each}}
</dict>
</plist>
