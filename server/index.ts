import { S3Client } from "bun";
import {
  createHash,
  randomBytes,
  randomUUID,
  timingSafeEqual,
} from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import { H3, HTTPError, readBody, serve } from "h3";
import { logger } from "./logger.ts";

// Bun loads server/.env on its own.
const SECRET = process.env.SECRET ?? "";
if (!SECRET) throw new Error("SECRET is empty. Set it in server/.env");
const DATA_DIR = path.resolve(process.env.DATA_DIR || "./data");
const KEEP_SNAPSHOTS = Number(process.env.KEEP_SNAPSHOTS) || 20;
const MAX_BYTES = (Number(process.env.MAX_UPLOAD_MB) || 512) * 1024 * 1024;

const sha256 = (s: string) => createHash("sha256").update(s).digest();
const SECRET_HASH = sha256(SECRET);

/** Where blobs live: S3 when BUCKET_NAME is set, otherwise files under DATA_DIR. */
interface Store {
  get(key: string): Promise<Uint8Array | undefined>;
  put(key: string, data: Uint8Array | string): Promise<void>;
  delete(key: string): Promise<void>;
  deletePrefix(prefix: string): Promise<void>;
}

function fileStore(): Store {
  const file = (key: string) => path.join(DATA_DIR, key);
  return {
    async get(key) {
      try {
        return fs.readFileSync(file(key));
      } catch (e: any) {
        if (e.code === "ENOENT") return undefined;
        throw e;
      }
    },
    async put(key, data) {
      const dest = file(key);
      fs.mkdirSync(path.dirname(dest), { recursive: true });
      const tmp = `${dest}.${randomUUID()}.tmp`;
      fs.writeFileSync(tmp, data);
      fs.renameSync(tmp, dest);
    },
    async delete(key) {
      fs.rmSync(file(key), { force: true });
    },
    async deletePrefix(prefix) {
      fs.rmSync(file(prefix), { recursive: true, force: true });
    },
  };
}

function s3Store(bucket: string): Store {
  const s3 = new S3Client({
    bucket,
    accessKeyId: process.env.ACCESS_KEY,
    secretAccessKey: process.env.SECRET_KEY,
    endpoint: process.env.ENDPOINT || undefined,
    region: process.env.REGION || undefined,
  });
  // Optional folder inside the bucket, so one bucket can hold several servers.
  const root = (process.env.S3_PREFIX ?? "").replace(/^\/+|\/+$/g, "");
  const k = (key: string) => (root ? `${root}/${key}` : key);
  return {
    async get(key) {
      try {
        return await s3.file(k(key)).bytes();
      } catch (e: any) {
        // Only "missing" maps to undefined. Any other error must not look like "no head yet".
        if (e?.code === "NoSuchKey") return undefined;
        throw e;
      }
    },
    async put(key, data) {
      await s3.write(k(key), data);
    },
    async delete(key) {
      await s3.delete(k(key));
    },
    async deletePrefix(prefix) {
      let continuationToken: string | undefined;
      do {
        const page = await s3.list({ prefix: k(prefix), continuationToken });
        await Promise.all((page.contents ?? []).map((o) => s3.delete(o.key)));
        continuationToken = page.isTruncated
          ? page.nextContinuationToken
          : undefined;
      } while (continuationToken);
    },
  };
}

const BUCKET = process.env.BUCKET_NAME;
const store = BUCKET ? s3Store(BUCKET) : fileStore();
console.log(BUCKET ? `Storage: S3 bucket ${BUCKET}` : `Storage: ${DATA_DIR}`);

/**
 * Runs fn after every earlier call finished, so read-check-write sequences
 * (head compare-and-swap, device list) cannot interleave across awaits.
 * ponytail: one global lock in one process; per-game locks if pushes queue up,
 * S3 conditional writes if you run more than one server instance.
 */
let tail: Promise<unknown> = Promise.resolve();
function serial<T>(fn: () => Promise<T>): Promise<T> {
  const run = tail.then(fn, fn);
  tail = run.catch(() => {});
  return run;
}

/** Validates a client-supplied storage key, rejecting anything that could escape the store root. */
function checkKey(key: string): string {
  // Keys starting with "_" are reserved for server state (e.g. _server/devices.json).
  const safe =
    /^[A-Za-z0-9._/-]+$/.test(key) &&
    !key.startsWith("_") &&
    key.split("/").every((s) => s !== "" && s !== "." && s !== "..");
  if (!safe) throw new HTTPError({ status: 400, message: "Invalid key" });
  return key;
}

async function readHistory(gameDir: string): Promise<any[]> {
  const raw = new TextDecoder().decode(
    (await store.get(`${gameDir}/history.jsonl`)) ?? new Uint8Array(),
  );
  return raw
    .split("\n")
    .filter(Boolean)
    .map((line) => JSON.parse(line));
}

/** Compare-and-swap for games/{id}/head.json. Callers run it inside serial(). */
async function writeHead(key: string, body: Uint8Array, headers: Headers) {
  let head: any;
  try {
    head = JSON.parse(new TextDecoder().decode(body));
  } catch {
    throw new HTTPError({
      status: 400,
      message: "head.json is not valid JSON",
    });
  }
  const id = head?.headSnapshotId;
  if (typeof id !== "string" || !/^[A-Za-z0-9._-]+$/.test(id)) {
    throw new HTTPError({ status: 400, message: "Invalid headSnapshotId" });
  }

  const currentRaw = await store.get(key);
  const current =
    currentRaw &&
    JSON.parse(new TextDecoder().decode(currentRaw)).headSnapshotId;
  const ifMatch = headers.get("if-match")?.replace(/^"|"$/g, "");
  const stale =
    (headers.get("if-none-match") === "*" && current !== undefined) ||
    (ifMatch !== undefined && ifMatch !== current);
  if (stale)
    throw new HTTPError({ status: 412, message: "Remote head changed" });

  await store.put(key, body);

  // History doubles as the retention list: entries pushed out of it lose their archive.
  // ponytail: archives uploaded for a push that then got 412 are never pruned; sweep
  // snapshots/ against history when disk use matters.
  const gameDir = path.posix.dirname(key);
  const history = (await readHistory(gameDir)).filter(
    (h) => h.headSnapshotId !== id,
  );
  history.push(head);
  for (const old of history.splice(
    0,
    Math.max(0, history.length - KEEP_SNAPSHOTS),
  )) {
    await store.delete(`${gameDir}/snapshots/${old.headSnapshotId}.tar.zst`);
  }
  await store.put(
    `${gameDir}/history.jsonl`,
    history.map((h) => JSON.stringify(h)).join("\n") + "\n",
  );
}

/** A signed-in PC. Only the token's hash is stored. */
interface Device {
  id: string;
  name: string;
  os: string;
  tokenHash: string;
  createdAt: string;
  lastSeenAt: string;
}

const DEVICES_KEY = "_server/devices.json";
// Read once, then kept in memory so auth does not hit S3 on every request.
let devicesCache: Device[] | undefined;

async function readDevices(): Promise<Device[]> {
  devicesCache ??= JSON.parse(
    new TextDecoder().decode(
      (await store.get(DEVICES_KEY)) ?? new TextEncoder().encode("[]"),
    ),
  );
  return devicesCache!;
}

function writeDevices(devices: Device[]) {
  devicesCache = devices;
  return serial(() =>
    store.put(DEVICES_KEY, JSON.stringify(devicesCache, null, 2)),
  );
}

export const app = new H3({ plugins: [logger()] });

/**
 * Accepts the master SECRET (used to sign in, and by pre-0.2 clients) or a device token
 * issued by POST /api/sessions. Revoking a device deletes its token.
 */
app.use(async (event) => {
  const token =
    event.req.headers.get("authorization")?.replace(/^Bearer /, "") ?? "";
  if (timingSafeEqual(sha256(token), SECRET_HASH)) {
    event.context.master = true;
    return;
  }
  const hash = sha256(token).toString("hex");
  const devices = await readDevices();
  const device = devices.find((d) => d.tokenHash === hash);
  if (!device) throw new HTTPError({ status: 401, message: "Invalid token" });
  event.context.deviceId = device.id;
  // ponytail: last-seen is written at most once a minute; move to SQLite if many devices sync often.
  if (Date.now() - Date.parse(device.lastSeenAt) > 60_000) {
    device.lastSeenAt = new Date().toISOString();
    await writeDevices(devices);
  }
});

app.get("/api/ping", () => ({ ok: true }));

/** Sign in: trade the master SECRET for a per-device token. Re-signing in replaces the old token. */
app.post("/api/sessions", async (event) => {
  if (!event.context.master) {
    throw new HTTPError({
      status: 403,
      message: "Sign in with the server password",
    });
  }
  const body = (await readBody<Record<string, unknown>>(event)) ?? {};
  const str = (v: unknown, max: number) =>
    typeof v === "string" ? v.trim().slice(0, max) : "";
  const id = str(body.deviceId, 64);
  if (!/^[A-Za-z0-9-]+$/.test(id)) {
    throw new HTTPError({ status: 400, message: "Invalid deviceId" });
  }
  const token = randomBytes(32).toString("base64url");
  const now = new Date().toISOString();
  const devices = (await readDevices()).filter((d) => d.id !== id);
  devices.push({
    id,
    name: str(body.deviceName, 100) || "Unknown device",
    os: str(body.os, 32),
    tokenHash: sha256(token).toString("hex"),
    createdAt: now,
    lastSeenAt: now,
  });
  await writeDevices(devices);
  return { token };
});

app.get("/api/sessions", async (event) =>
  (await readDevices()).map(({ tokenHash, ...d }) => ({
    ...d,
    current: d.id === event.context.deviceId,
  })),
);

/** Sign out this device, or revoke another one. */
app.delete("/api/sessions/:id", async (event) => {
  const id = event.context.params!.id;
  await writeDevices((await readDevices()).filter((d) => d.id !== id));
  return { ok: true };
});

app.get("/api/blob/**:key", async (event) => {
  const data = await store.get(checkKey(event.context.params!.key));
  if (!data) throw new HTTPError({ status: 404, message: "Not found" });
  return new Response(data as BodyInit);
});

app.put("/api/blob/**:key", async (event) => {
  const key = checkKey(event.context.params!.key);
  if (Number(event.req.headers.get("content-length")) > MAX_BYTES) {
    throw new HTTPError({ status: 413, message: "Upload too large" });
  }
  const body = new Uint8Array(await event.req.arrayBuffer());
  if (body.byteLength > MAX_BYTES) {
    throw new HTTPError({ status: 413, message: "Upload too large" });
  }
  if (/^games\/[^/]+\/head\.json$/.test(key))
    await serial(() => writeHead(key, body, event.req.headers));
  else await store.put(key, body);
  return { ok: true };
});

const gameDir = (id: string) =>
  path.posix.dirname(checkKey(`games/${id}/head.json`));

app.get("/api/games/:id/history", async (event) =>
  (await readHistory(gameDir(event.context.params!.id))).reverse(),
);

app.delete("/api/games/:id", async (event) => {
  const dir = gameDir(event.context.params!.id);
  await serial(() => store.deletePrefix(`${dir}/`));
  return { ok: true };
});

if (import.meta.main) {
  // Fail at boot, not on the first sync, when storage is unreachable or credentials lack access.
  await readDevices().catch((e) => {
    throw new Error(`Storage check failed (${e.code ?? e.message}). Check BUCKET_NAME and S3 credentials.`, { cause: e });
  });
  serve(app, { port: Number(process.env.PORT) || 3000 });
}
