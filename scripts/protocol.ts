// Writes the generated sections of docs/protocol.md (methods, events, errors, reserved names) from the tables of
// src/server/rpc.ts. test/protocol.test.ts fails when the document and the tables disagree.
//
//   npx tsx scripts/protocol.ts
import { join } from "node:path";
import { writeProtocolDoc } from "../src/server/protocol-doc.js";

const path = join(import.meta.dirname, "..", "docs", "protocol.md");
console.log(writeProtocolDoc(path) ? `${path} written` : `${path} is as the tables say`);
