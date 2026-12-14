// {{headerText}}
// What an app that uses {{library.name}} declares in its Info.plist (M17): a library cannot carry usage descriptions, so the
// app includes this file in its build settings (#include "Sherpa-InfoPlist.xcconfig") with GENERATE_INFOPLIST_FILE = YES.
// The texts are in {{app.sourceLanguage}}; INTEGRATION.md gives them in every language of the library.
{{#each library.usage}}
INFOPLIST_KEY_{{key}} = {{text}}
{{/each}}
