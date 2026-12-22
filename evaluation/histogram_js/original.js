// Counts values into buckets and scales the counts to a bar width.
function histogram(values, low, high, buckets, width) {
  if (!(high > low) || buckets === 0) return [];
  const counts = new Array(buckets).fill(0);
  for (const v of values) {
    if (Number.isNaN(v)) continue;
    let i = Math.floor(((v - low) / (high - low)) * buckets);
    i = Math.max(0, Math.min(buckets - 1, i));
    counts[i]++;
  }
  const top = Math.max(1, ...counts);
  return counts.map(c => Math.round((c / top) * width));
}

const num = x => (typeof x === "string" ? Number(x) : x);
const read = ([values, low, high, buckets, width]) => [values.map(num), num(low), num(high), buckets, width];
require("readline").createInterface({ input: process.stdin }).on("line", line => {
  const q = JSON.parse(line);
  if (!q.bench) return console.log(JSON.stringify({ ok: histogram(...read(q.args)) }));
  const cases = q.bench.map(read);
  const start = process.hrtime.bigint();
  for (let r = 0; r < q.reps; r++) for (const c of cases) histogram(...c);
  console.log(JSON.stringify({ ns: Number(process.hrtime.bigint() - start) }));
});
