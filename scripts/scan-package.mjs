// Looks for traces of the machine a package was built on, in every file of a folder or a zip: the names in USERNAME,
// USER, COMPUTERNAME and HOSTNAME, and paths such as C:\Users\.. and D:\... It reads plain text, UTF-16, and what is
// packed inside a file with zstd, gzip or zip. Upper and lower case are the same. Exit code 1 when anything is found.
//   node scripts/scan-package.mjs FOLDER-OR-ZIP [another word]..
import { createHash } from "node:crypto";
import { readFileSync, readdirSync, statSync } from "node:fs";
import { basename, join } from "node:path";
import { gunzipSync, inflateRawSync, zstdDecompressSync, constants } from "node:zlib";

const [target, ...extra] = process.argv.slice(2);
if (!target) { console.error("usage: node scripts/scan-package.mjs FOLDER-OR-ZIP [another word].."); process.exit(2); }
const { USERNAME, USER, COMPUTERNAME, HOSTNAME } = process.env;
const words = [...new Set([USERNAME, USER, COMPUTERNAME, HOSTNAME, ...extra].filter((w) => w && w.length > 2).map((w) => w.toLowerCase()))];
if (!words.length) { console.error("no user or machine name to look for"); process.exit(2); }
// A drive letter and three signs of a name, so that chance bytes seldom look like a path.
const paths = [/[a-z]:[\\/]+users[\\/]/g, /(?<![a-z])[a-z]:[\\/]{1,2}[a-z0-9_.\-]{3,}/g, /[\\/]home[\\/][a-z0-9_.\-]+[\\/]/g];

// Folders that are the same on every Windows PC.
const SYSTEM = /^c:[\\/]+(program|windows|llvm)/;

const found = new Map();
const count = { files: 0, zstd: 0, gzip: 0, zip: 0, bytes: 0, unreadable: 0, system: 0 };

function look(text, where) {
  const note = (what, at) => {
    const key = `${where}\t${what}`;
    const shown = text.slice(Math.max(0, at - 24), at + 56).replace(/[^ -~]/g, ".");
    if (!found.has(key)) found.set(key, { n: 0, shown });
    found.get(key).n++;
  };
  for (const w of words) for (let i = text.indexOf(w); i >= 0; i = text.indexOf(w, i + 1)) note("a name", i);
  for (const p of paths) for (const m of text.matchAll(p)) if (!SYSTEM.test(m[0])) note(m[0], m.index); else count.system++;
}

function read(bytes, where, depth = 0) {
  count.bytes += bytes.length;
  const plain = bytes.toString("latin1").toLowerCase();
  look(plain, where);
  // UTF-16 can start at an even or an odd place.
  for (const from of [0, 1]) look(bytes.subarray(from, from + ((bytes.length - from) & ~1)).toString("utf16le").toLowerCase(), `${where} (UTF-16)`);
  if (depth > 3) return;
  const inside = (magic, kind, open) => {
    for (let i = bytes.indexOf(magic); i >= 0;) {
      const next = bytes.indexOf(magic, i + 1);
      let out;
      // Up to the next one; and further, in case that was only a part of this one.
      for (const end of [next < 0 ? bytes.length : next, Math.min(bytes.length, i + (8 << 20))]) {
        try { out = open(bytes.subarray(i, end)); break; } catch { out = undefined; }
      }
      i = next;
      if (!out) { count.unreadable++; continue; }
      if (out?.length) { count[kind]++; read(out, `${where} > ${kind}`, depth + 1); }
    }
  };
  inside(Buffer.from([0x28, 0xb5, 0x2f, 0xfd]), "zstd", (b) => zstdDecompressSync(b, { finishFlush: constants.ZSTD_e_continue }));
  inside(Buffer.from([0x1f, 0x8b, 0x08]), "gzip", (b) => gunzipSync(b, { finishFlush: constants.Z_SYNC_FLUSH }));
  inside(Buffer.from("PK\x03\x04", "latin1"), "zip", (b) => {
    if (b.readUInt16LE(8) !== 8) return Buffer.alloc(0);
    return inflateRawSync(b.subarray(30 + b.readUInt16LE(26) + b.readUInt16LE(28)), { finishFlush: constants.Z_SYNC_FLUSH });
  });
}

const all = statSync(target).isDirectory() ? readdirSync(target, { recursive: true }).map((f) => join(target, f)).filter((f) => statSync(f).isFile()) : [target];
for (const f of all) {
  count.files++;
  look(f.slice(target.length).toLowerCase(), "file name");
  read(readFileSync(f), basename(f));
}
if (statSync(target).isFile()) console.log(`SHA-256 ${createHash("sha256").update(readFileSync(target)).digest("hex")}  ${basename(target)}`);
console.log(`looked for ${words.length} names and every path with a drive letter or below /home`);
console.log(`${count.files} files, ${count.zstd} zstd, ${count.gzip} gzip and ${count.zip} zip parts unpacked, ${Math.round(count.bytes / 1e6)} MB read; ${count.unreadable} places looked packed and were not readable as such; ${count.system} mentions of C:\\Program Files, C:\\Windows or C:\\LLVM`);
for (const [key, { n, shown }] of found) console.log(`FOUND ${n} x ${key.replace("\t", ": ")}   ${shown}`);
console.log(found.size ? `${found.size} different findings` : "nothing found");
process.exit(found.size ? 1 : 0);
