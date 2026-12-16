# {{headerText}}
# What R8 keeps of {{library.name}} in an app that uses it: the surface (api.json), and what its modules read by reflection.
-keep class generated.** { *; }
{{#each library.owned}}
-keep class {{moduleName}}.** { *; }
{{/each}}
-keepattributes *Annotation*, InnerClasses, Signature
