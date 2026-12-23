// Find the most similar words ("did you mean ...?") with the Blood library `closest`, as WebAssembly.
//
// Build the module first (`wasm-ld` comes with LLVM; BLOOD_WASM_LD can name it when it is not on PATH):
//     blood build closest --target wasm32-unknown-unknown --emit cdylib -o closest.wasm
import { readFileSync, realpathSync } from "node:fs";
import { fileURLToPath } from "node:url";

const OK = 1;
const PROBLEMS = { 2: "bad offsets", 3: "text is not UTF-8", 4: "too little room for the results" };
const LARGEST_U32 = 2 ** 32 - 1;

const module = new WebAssembly.Module(readFileSync(new URL("closest.wasm", import.meta.url)));
let blood = start();

function start() {
  const { exports } = new WebAssembly.Instance(module);
  exports.__wasm_call_ctors();
  return exports;
}

/** Calls the library with bytes and offsets as they are. Returns the status and the matches. */
export function findRaw(word, text, offsets, maxDistance, limit, room) {
  const blocks = [];
  // Reserves memory inside the module and copies `array` there. Returns the address.
  const lend = (array) => {
    const address = blood.blood_alloc(array.byteLength, 16) >>> 0;
    if (address === 0) throw new RangeError("not enough WebAssembly memory");
    blocks.push([address, array.byteLength]);
    new array.constructor(blood.memory.buffer, address, array.length).set(array);
    return address;
  };
  try {
    const out = lend(new Uint32Array(room * 2));
    const count = lend(new Uint32Array(1));
    const status = blood.closest_find(
      lend(word), word.length, lend(text), text.length, lend(Uint32Array.from(offsets)), offsets.length,
      maxDistance, limit, out, room, count, 1);
    // Make the views only now: `memory.buffer` is a new object each time the memory grows.
    const [found] = new Uint32Array(blood.memory.buffer, count, 1);
    const numbers = new Uint32Array(blood.memory.buffer, out, found * 2);
    const matches = Array.from({ length: found }, (_, i) => ({ index: numbers[2 * i], distance: numbers[2 * i + 1] }));
    for (const [address, size] of blocks) blood.blood_free(address, size);
    return { status, matches };
  } catch (error) {
    // A trap arrives as WebAssembly.RuntimeError and stops the module halfway, so continue with a new one.
    blood = start();
    throw error;
  }
}

function encode(word) {
  // TextEncoder would silently replace half of a surrogate pair with another character.
  if (typeof word !== "string" || !word.isWellFormed()) throw new TypeError("words must be valid Unicode strings");
  return new TextEncoder().encode(word);
}

function checkU32(name, value) {
  // WebAssembly would silently turn -1 into a very large number and NaN into 0.
  if (!Number.isInteger(value) || value < 0 || value > LARGEST_U32) {
    throw new RangeError(`${name} must be a whole number between 0 and 2**32 - 1`);
  }
}

/** Returns up to `limit` matches `{ index, distance }`, nearest first, none beyond `maxDistance`. */
export function closest(word, candidates, { limit = 3, maxDistance = 2 } = {}) {
  checkU32("limit", limit);
  checkU32("maxDistance", maxDistance);
  const words = candidates.map(encode);
  const offsets = [0];
  for (const bytes of words) offsets.push(offsets.at(-1) + bytes.length);
  const text = new Uint8Array(offsets.at(-1));
  words.forEach((bytes, i) => text.set(bytes, offsets[i]));

  const { status, matches } = findRaw(encode(word), text, offsets, maxDistance, limit, Math.min(limit, words.length));
  if (status !== OK) throw new Error(PROBLEMS[status] ?? `unknown status ${status}`);
  return matches;
}

if (process.argv[1] && realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const commands = ["status", "start", "stop", "señal", "restart"];
  for (const typed of ["statr", "senal", "xyzzy"]) {
    const names = closest(typed, commands).map(({ index, distance }) => `${commands[index]} (${distance})`);
    console.log(`${typed} -> ${names.join(", ") || "nothing similar"}`);
  }
}
