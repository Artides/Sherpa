<?xml version="1.0" encoding="utf-8"?>
<!-- {{headerText}} -->
<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">
    <background android:drawable="@color/sherpa_launch" />
{{#if hasIcon}}
    <foreground android:drawable="@drawable/ic_launcher_foreground" />
    <monochrome android:drawable="@drawable/ic_launcher_monochrome" />
{{else}}
    <foreground android:drawable="@drawable/ic_launcher_placeholder" />
    <monochrome android:drawable="@drawable/ic_launcher_placeholder" />
{{/if}}
</adaptive-icon>
