import { readFileSync } from "node:fs";
import { join } from "node:path";
import { Ajv2020 } from "ajv/dist/2020.js";
import { describe, expect, it } from "vitest";
import { parse } from "yaml";

const root = join(__dirname, "..");
const json = (path: string) => JSON.parse(readFileSync(join(root, path), "utf8")) as object;
const yaml = (path: string) => parse(readFileSync(join(root, path), "utf8")) as Record<string, any>;
const ajv = () => new Ajv2020({ allErrors: true, strict: true, strictTypes: false, strictRequired: false });

describe("the motion profile", () => {
  it("has a manifest the profile schema accepts", () => {
    const validate = ajv().compile(json("schemas/profile.schema.json"));
    expect(validate(yaml("profiles/motion/profile.yaml")), JSON.stringify(validate.errors)).toBe(true);
  });

  it("accepts the annotations of the sample feature and their tokens exist", () => {
    const validate = ajv().compile(json("profiles/motion/annotation.schema.json"));
    const tokens = json("examples/notes/.sherpa/tokens/motion.tokens.json") as Record<string, any>;
    const feature = yaml("examples/notes/.sherpa/ir/notes.feature.yaml");
    const annotated = (feature.navigation.routes as any[]).filter((r) => r.annotations?.profiles?.motion);
    expect(annotated.length).toBe(2);
    for (const route of annotated) {
      const annotation = route.annotations.profiles.motion;
      expect(validate(annotation), JSON.stringify(validate.errors)).toBe(true);
      const token = (annotation.transition as string).split(".").reduce((at: any, name) => at?.[name], tokens);
      expect(token?.$value?.duration?.unit).toBe("ms");
    }
  });

  it("refuses an annotation that says what changes", () => {
    const validate = ajv().compile(json("profiles/motion/annotation.schema.json"));
    expect(validate({ transition: "motion.transition.listToEdit", opacity: 0 })).toBe(false);
  });
});

describe("the pack schema", () => {
  it("compiles, and refuses a template unit without a template", () => {
    const validate = ajv().compile(json("schemas/pack.schema.json"));
    const pack = {
      sherpa: "0.1", target: "ios", version: "0.1.0", title: "SwiftUI", platform: { ios: "18.0" },
      units: [{ id: "type", from: "type", path: "Domain/{Id}.swift", writer: "template" }],
      lowering: {}, adapter: { build: { run: ["x"] }, test: { run: ["x"] }, lint: { run: ["x"] }, format: { run: ["x"] } },
      dependencies: [], names: [], rules: "rules", skills: "skills",
    };
    expect(validate(pack)).toBe(false);
    (pack.units[0] as any).template = "templates/type.swift";
    expect(validate(pack), JSON.stringify(validate.errors)).toBe(true);
  });
});
