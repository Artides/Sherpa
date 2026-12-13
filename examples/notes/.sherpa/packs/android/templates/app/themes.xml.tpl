<?xml version="1.0" encoding="utf-8"?>
<!-- {{headerText}} -->
<resources>
    <style name="SherpaTheme" parent="android:Theme.Material.Light.NoActionBar">
        <item name="android:windowBackground">@color/sherpa_launch</item>
    </style>
    <color name="sherpa_launch">{{#if app.launchColor}}{{app.launchColor.argb}}{{else}}#FFFFFFFF{{/if}}</color>
</resources>
