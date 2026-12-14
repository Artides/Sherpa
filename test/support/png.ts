import { createHash } from "node:crypto";
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { deflateSync } from "node:zlib";
import { edit, IR } from "./stand-in.js";

/** A PNG of one colour, made here: RGB, or RGBA when `alpha`. Small enough to write in a test, real enough for any reader. */
export function png(width: number, height: number, alpha = false): Buffer {
  const crcTable = Array.from({ length: 256 }, (_, n) => {
    let c = n;
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    return c >>> 0;
  });
  const crc = (bytes: Buffer): number => {
    let c = 0xffffffff;
    for (const b of bytes) c = crcTable[(c ^ b) & 0xff]! ^ (c >>> 8);
    return (c ^ 0xffffffff) >>> 0;
  };
  const chunk = (type: string, data: Buffer): Buffer => {
    const head = Buffer.alloc(8);
    head.writeUInt32BE(data.length, 0);
    head.write(type, 4, "latin1");
    const tail = Buffer.alloc(4);
    tail.writeUInt32BE(crc(Buffer.concat([head.subarray(4), data])), 0);
    return Buffer.concat([head, data, tail]);
  };
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(width, 0);
  ihdr.writeUInt32BE(height, 4);
  ihdr[8] = 8;
  ihdr[9] = alpha ? 6 : 2;
  const pixel = alpha ? [0x58, 0x56, 0xd6, 0xff] : [0x58, 0x56, 0xd6];
  const row = Buffer.from([0, ...Array.from({ length: width }, () => pixel).flat()]);
  const raw = Buffer.concat(Array.from({ length: height }, () => row));
  return Buffer.concat([Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]), chunk("IHDR", ihdr), chunk("IDAT", deflateSync(raw)), chunk("IEND", Buffer.alloc(0))]);
}

/** Gives the sample's composition an icon: a PNG asset bound to app.icon.flat (and the other roles given). */
export function withIcon(root: string, bytes: Buffer = png(1024, 1024), roles: string[] = ["flat"]): void {
  const path = ".sherpa/assets/app-icon.png";
  mkdirSync(dirname(join(root, path)), { recursive: true });
  writeFileSync(join(root, path), bytes);
  edit(root, IR("app.composition"), (data) => {
    data.assets = [...(data.assets ?? []).filter((a: any) => a.id !== "appIcon"), { id: "appIcon", title: "The app's icon", description: "The icon the stores and the home screen show.", path, format: "png", formatVersion: "png-1", hash: `sha256:${createHash("sha256").update(bytes).digest("hex")}`, origin: { type: "decision", ref: "D-010" } }];
    data.app = { ...data.app, icon: Object.fromEntries(roles.map((r) => [r, "appIcon"])) };
  });
}
