// Turns meter readings into a bill: tiers, a night rate, a minimum charge, and a text summary.
import { createInterface } from "node:readline";

type Reading = { meter: string; hour: number; kwh: number; note: string | null };
type Tier = { upto: number; price: number };
type Line = { meter: string; kwh: number; cost: number; share: string };
type Bill = { lines: Line[]; total: number; rejected: number[]; status: string; summary: string };

function tierCost(kwh: number, tiers: Tier[]): number {
  let cost = 0;
  let from = 0;
  for (const tier of tiers) {
    if (kwh <= from) break;
    const part = Math.min(kwh, tier.upto) - from;
    if (part > 0) cost += part * tier.price;
    from = Math.max(from, tier.upto);
  }
  if (kwh > from) cost += (kwh - from) * (tiers.length > 0 ? tiers[tiers.length - 1].price : 0);
  return cost;
}

function money(x: number): string {
  const sign = x < 0 ? "-" : "";
  const [whole, cents] = Math.abs(x).toFixed(2).split(".");
  let grouped = "";
  for (let i = 0; i < whole.length; i++) {
    if (i > 0 && (whole.length - i) % 3 === 0) grouped += ",";
    grouped += whole[i];
  }
  return `${sign}${grouped}.${cents}`;
}

function parseFactor(note: string | null): number | null {
  if (note === null) return 1;
  const text = note.trim().toLowerCase();
  if (text === "" || text === "ok") return 1;
  const match = /^x(\d{1,3})(?:\.(\d{1,2}))?$/.exec(text);
  if (!match) return null;
  return Number(match[1]) + (match[2] ? Number(match[2]) / 10 ** match[2].length : 0);
}

export function bill(readings: Reading[], tiers: Tier[], night: number, minimum: number): Bill {
  const rejected: number[] = [];
  const failed = (status: string): Bill => ({ lines: [], total: 0, rejected, status, summary: status });
  for (let i = 1; i < tiers.length; i++) {
    if (tiers[i].upto <= tiers[i - 1].upto) return failed(`tier ${i + 1} is not above tier ${i}`);
  }
  const used = new Map<string, { day: number; night: number }>();
  for (let i = 0; i < readings.length; i++) {
    const r = readings[i];
    const factor = parseFactor(r.note);
    if (factor === null || r.hour > 23 || !(r.kwh >= 0)) {
      rejected.push(i);
      if (rejected.length > 3) return failed("too many bad readings");
      continue;
    }
    let entry = used.get(r.meter);
    if (!entry) {
      entry = { day: 0, night: 0 };
      used.set(r.meter, entry);
    }
    if (r.hour < 6 || r.hour >= 22) entry.night += r.kwh * factor;
    else entry.day += r.kwh * factor;
  }
  let total = 0;
  const lines: Line[] = [];
  for (const [meter, u] of used) {
    const kwh = u.day + u.night;
    if (kwh === 0) continue;
    const cost = (tierCost(kwh, tiers) * (u.day + u.night * night)) / kwh;
    total += cost;
    lines.push({ meter, kwh, cost: Math.round(cost * 100) / 100, share: "" });
  }
  for (const line of lines) line.share = total > 0 ? `${Math.round((line.cost / total) * 1000) / 10}%` : "-";
  lines.sort((a, b) => b.cost - a.cost || (a.meter < b.meter ? -1 : a.meter > b.meter ? 1 : 0));
  let status = "normal";
  if (total < minimum) {
    total = minimum;
    status = "minimum";
  }
  const top = lines.length > 0 ? `, most by ${lines[0].meter} (${lines[0].share})` : "";
  const summary = `${lines.length} meters, ${money(total)}${top}${rejected.length ? `, rejected ${rejected.join(" ")}` : ""}`;
  return { lines, total, rejected, status, summary };
}

const num = (x: any): number => (typeof x === "string" ? Number(x) : x);
const out = (x: number): any => (Number.isFinite(x) ? x : String(x));
const read = ([readings, tiers, night, minimum]: any): [Reading[], Tier[], number, number] => [readings, tiers, num(night), num(minimum)];
createInterface({ input: process.stdin }).on("line", line => {
  const q = JSON.parse(line);
  if (q.bench) {
    const cases = q.bench.map(read);
    const start = process.hrtime.bigint();
    for (let r = 0; r < q.reps; r++) for (const c of cases) bill(...(c as [Reading[], Tier[], number, number]));
    console.log(JSON.stringify({ ns: Number(process.hrtime.bigint() - start) }));
  } else {
    const b = bill(...read(q.args));
    console.log(JSON.stringify({ ok: { ...b, total: out(b.total), lines: b.lines.map(l => ({ ...l, kwh: out(l.kwh), cost: out(l.cost) })) } }));
  }
});
