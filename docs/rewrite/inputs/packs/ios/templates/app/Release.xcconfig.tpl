// The identity and the version of the app {{app.app}}, from the head of its release record{{#if release.placeholder}}: there is none yet, so a local placeholder that no store accepts{{/if}}.
// Written by sherpa: outside the G3 hash, so a new release reopens no approval. Never edited by hand.
SHERPA_APP_ID_DEBUG = {{release.appId.debug}}
SHERPA_APP_ID_RELEASE = {{release.appId.release}}
DEVELOPMENT_TEAM = {{identity.team}}
CODE_SIGN_STYLE = {{#if release.is.signing.manual}}Manual{{else}}Automatic{{/if}}
MARKETING_VERSION = {{release.version}}
CURRENT_PROJECT_VERSION = {{release.build}}
