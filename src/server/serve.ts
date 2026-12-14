import { createHash, randomBytes, timingSafeEqual } from "node:crypto";
import { createServer, type Server } from "node:http";
import type { Duplex } from "node:stream";
import { createInterface } from "node:readline";
import type { Readable, Writable } from "node:stream";
import type { Obj } from "../core/util.js";
import { RpcServer, type Connection, type Peer } from "./rpc.js";

/**
 * JSON-RPC over standard input and output: one message per line each way. Events go to the same output as
 * notifications. Ends when the input ends and every call taken has been answered.
 */
export async function serveStdio(rpc: RpcServer, input: Readable = process.stdin, output: Writable = process.stdout): Promise<void> {
  const peer: Peer = { send: (message) => output.write(`${JSON.stringify(message)}\n`) };
  // The process's own pipe: whoever started it is on this machine. It still says rpc.hello first.
  const connection = rpc.connect(peer, { local: true });
  const pending: Promise<void>[] = [];
  for await (const line of createInterface({ input, crlfDelay: Infinity })) {
    if (line.trim() === "") continue;
    pending.push(
      connection.handle(line).then((answer) => {
        if (answer !== undefined) peer.send(answer as Obj);
      }),
    );
  }
  await Promise.all(pending);
  connection.close();
}

const WS_GUID = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";
/** No message of this protocol is near this size; a larger frame is refused before memory is given to it. */
const MAX_FRAME = 16 * 1024 * 1024;

function frame(opcode: number, payload: Buffer): Buffer {
  const length = payload.length;
  const head = length < 126 ? Buffer.from([0x80 | opcode, length]) : length < 65536 ? Buffer.from([0x80 | opcode, 126, length >> 8, length & 0xff]) : Buffer.concat([Buffer.from([0x80 | opcode, 127]), (() => { const b = Buffer.alloc(8); b.writeBigUInt64BE(BigInt(length)); return b; })()]);
  return Buffer.concat([head, payload]);
}

/** One WebSocket connection, after the handshake: text messages in, text messages out. RFC 6455, without extensions. */
function connection(socket: Duplex, onText: (text: string) => void, onClose: () => void): Peer {
  let buffer = Buffer.alloc(0);
  let parts: Buffer[] = [];
  let open = true;
  const close = (code = 1000): void => {
    if (!open) return;
    open = false;
    const body = Buffer.alloc(2);
    body.writeUInt16BE(code);
    socket.end(frame(0x8, body));
    onClose();
  };
  socket.on("data", (chunk: Buffer) => {
    buffer = Buffer.concat([buffer, chunk]);
    while (open && buffer.length >= 2) {
      const fin = (buffer[0]! & 0x80) !== 0;
      const opcode = buffer[0]! & 0x0f;
      const masked = (buffer[1]! & 0x80) !== 0;
      let length = buffer[1]! & 0x7f;
      let offset = 2;
      if (length === 126) {
        if (buffer.length < 4) return;
        length = buffer.readUInt16BE(2);
        offset = 4;
      } else if (length === 127) {
        if (buffer.length < 10) return;
        const long = buffer.readBigUInt64BE(2);
        if (long > BigInt(MAX_FRAME)) return close(1009);
        length = Number(long);
        offset = 10;
      }
      // A client always masks what it sends; anything else is not a WebSocket client.
      if (!masked) return close(1002);
      if (length > MAX_FRAME) return close(1009);
      if (buffer.length < offset + 4 + length) return;
      const mask = buffer.subarray(offset, offset + 4);
      const payload = Buffer.from(buffer.subarray(offset + 4, offset + 4 + length));
      for (let i = 0; i < payload.length; i++) payload[i] = payload[i]! ^ mask[i % 4]!;
      buffer = buffer.subarray(offset + 4 + length);
      if (opcode === 0x8) return close();
      if (opcode === 0x9) socket.write(frame(0xa, payload));
      else if (opcode === 0x1 || opcode === 0x0) {
        parts.push(payload);
        if (parts.reduce((n, p) => n + p.length, 0) > MAX_FRAME) return close(1009);
        if (fin) {
          const text = Buffer.concat(parts).toString("utf8");
          parts = [];
          onText(text);
        }
      } else if (opcode !== 0xa) return close(1003);
    }
  });
  socket.on("close", () => {
    if (open) {
      open = false;
      onClose();
    }
  });
  socket.on("error", () => socket.destroy());
  return {
    send: (message) => {
      if (open) socket.write(frame(0x1, Buffer.from(JSON.stringify(message), "utf8")));
    },
  };
}

const LOCAL = /^https?:\/\/(localhost|127\.0\.0\.1|\[::1\])(:\d+)?$/;
const LOOPBACK = new Set(["127.0.0.1", "::1", "::ffff:127.0.0.1"]);

export interface WebSocketOptions {
  port: number;
  /** The address to listen on. The engine acts on the project with the rights of whoever started it, so it listens on this machine only unless told otherwise. */
  host?: string;
  /** What a client gives as `?token=` to be let in. Made at random when absent. */
  token?: string;
}

/**
 * JSON-RPC over WebSocket: one message per text frame. A client connects to `ws://<host>:<port>/?token=<token>`, or gives the
 * token as `Authorization: Bearer <token>` (a client that is not a browser keeps it out of URLs).
 * The token is required: any page open in a browser on this machine can try to connect to a local port.
 * A connection from an address that is not this machine's cannot sign (0123).
 */
export async function serveWebSocket(rpc: RpcServer, options: WebSocketOptions): Promise<{ server: Server; port: number; token: string; url: string; close: () => Promise<void> }> {
  const token = options.token ?? randomBytes(16).toString("hex");
  const host = options.host ?? "127.0.0.1";
  const sockets = new Set<Duplex>();
  const server = createServer((_request, response) => {
    response.writeHead(426, { "content-type": "text/plain" });
    response.end("sherpa serves JSON-RPC 2.0 over WebSocket here\n");
  });
  server.on("upgrade", (request, socket) => {
    const refuse = (status: string): void => {
      socket.end(`HTTP/1.1 ${status}\r\nConnection: close\r\n\r\n`);
    };
    const url = new URL(request.url ?? "/", "http://localhost");
    const bearer = /^Bearer (.+)$/.exec(request.headers["authorization"] ?? "")?.[1];
    const given = Buffer.from(bearer ?? url.searchParams.get("token") ?? "");
    const wanted = Buffer.from(token);
    const key = request.headers["sec-websocket-key"];
    if (request.headers["upgrade"]?.toLowerCase() !== "websocket" || typeof key !== "string") return refuse("400 Bad Request");
    // A page of another site must not drive the engine through the developer's browser.
    const origin = request.headers["origin"];
    if (origin !== undefined && !LOCAL.test(origin)) return refuse("403 Forbidden");
    if (given.length !== wanted.length || !timingSafeEqual(given, wanted)) return refuse("401 Unauthorized");
    const accept = createHash("sha1").update(key + WS_GUID).digest("base64");
    socket.write(`HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: ${accept}\r\n\r\n`);
    sockets.add(socket);
    const local = LOOPBACK.has(request.socket.remoteAddress ?? "");
    let client: Connection | undefined;
    const peer = connection(
      socket,
      (text) => {
        void client!.handle(text).then((answer) => {
          if (answer !== undefined) peer.send(answer as Obj);
        });
      },
      () => {
        client?.close();
        sockets.delete(socket);
      },
    );
    client = rpc.connect(peer, { local });
  });
  await new Promise<void>((resolve, reject) => {
    server.once("error", reject);
    server.listen(options.port, host, resolve);
  });
  const address = server.address();
  const port = typeof address === "object" && address ? address.port : options.port;
  return {
    server,
    port,
    token,
    url: `ws://${host.includes(":") ? `[${host}]` : host}:${port}/?token=${token}`,
    close: () =>
      new Promise<void>((resolve) => {
        for (const socket of sockets) socket.destroy();
        server.close(() => resolve());
      }),
  };
}
