{
  "colors" : [
    {
{{#if app.launchColor}}
      "color" : {
        "color-space" : "srgb",
        "components" : {
          "alpha" : "{{app.launchColor.alpha}}",
          "blue" : "0x{{app.launchColor.blue}}",
          "green" : "0x{{app.launchColor.green}}",
          "red" : "0x{{app.launchColor.red}}"
        }
      },
{{/if}}
      "idiom" : "universal"
    }
  ],
  "info" : {
    "author" : "sherpa",
    "version" : 1
  }
}
