// Answers the cases that compare.py writes to standard input.
import { readFileSync } from "node:fs";
import { closest, findRaw } from "./closest.mjs";

const { good, raw } = JSON.parse(readFileSync(0, "utf8"));
console.log(JSON.stringify({
  good: good.map(([word, candidates, limit, maxDistance]) => closest(word, candidates, { limit, maxDistance })),
  raw: raw.map(([word, text, ...rest]) => findRaw(Uint8Array.from(word), Uint8Array.from(text), ...rest)),
}));
