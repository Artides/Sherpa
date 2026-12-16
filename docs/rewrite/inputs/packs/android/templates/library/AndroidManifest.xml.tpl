<?xml version="1.0" encoding="utf-8"?>
<!-- {{headerText}} -->
<!-- What the library's ports need (M17): the consuming app's manifest merge brings these in. -->
<manifest xmlns:android="http://schemas.android.com/apk/res/android">
{{#each app.permissions}}

    <uses-permission android:name="{{name}}" />
{{/each}}
</manifest>
