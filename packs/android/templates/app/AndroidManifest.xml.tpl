<?xml version="1.0" encoding="utf-8"?>
<!-- {{headerText}} -->
<manifest xmlns:android="http://schemas.android.com/apk/res/android">
{{#each app.permissions}}

    <uses-permission android:name="{{name}}" />
{{/each}}

    <application
        android:allowBackup="false"
        android:icon="@mipmap/ic_launcher"
        android:label="@string/sherpa_app_name"
        android:supportsRtl="true"
        android:theme="@style/SherpaTheme">
        <activity
            android:name=".MainActivity"
            android:exported="true">
            <intent-filter>
                <action android:name="android.intent.action.MAIN" />
                <category android:name="android.intent.category.LAUNCHER" />
            </intent-filter>
        </activity>
    </application>
</manifest>
