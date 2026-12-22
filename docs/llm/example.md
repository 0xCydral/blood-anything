# A full port, from the original to PASS

Answers: what a finished project looks like. Blood 0.0.19. All files are in `examples/basket`. The original, 30 lines of Python with records, text, a dict, rounding and an early exit:

```python
def basket(lines, code):
    code = code.strip().upper()
    percent = 0
    if code.startswith("SAVE"):
        digits = code[4:]
        if digits and all(c in "0123456789" for c in digits) and len(digits) <= 2:
            percent = int(digits)
    sums = {}
    skipped = 0
    for line in lines:
        if line["qty"] <= 0 or not line["price"] >= 0.0:
            skipped += 1
            continue
        sums[line["sku"]] = sums.get(line["sku"], 0.0) + line["price"] * line["qty"]
        if len(sums) > 5:
            return {"total": 0.0, "skipped": skipped, "best": None, "text": "too many articles"}
    total = 0.0
    best = None
    for sku, amount in sums.items():
        total += amount
        if best is None or amount > sums[best]:
            best = sku
    total = round(total * (1 - percent / 100), 2)
    parts = [f"{sku}={amount:.2f}" for sku, amount in sorted(sums.items())]
    return {"total": total, "skipped": skipped, "best": best, "text": "; ".join(parts) + f" -> {total}"}
```

`blood-anything.json`, the part that matters:

```json
"signature": "(lines: [Line], code: str) -> Receipt",
"records": {"Line": "sku: str, price: f64, qty: i32", "Receipt": "total: f64, skipped: u32, best: str?, text: str"},
"domain": {"lines": {"max_len": 8}, "lines.sku": {"max_len": 3}, "lines.price": {"min": -10, "max": 1000000, "finite": true},
           "lines.qty": {"min": -2, "max": 1000}, "code": {"max_len": 8}}
```

`inputs.jsonl`, two of its lines: a discount with a tie-prone price, and exact ties.

```json
[[{"sku": "b", "price": 2.675, "qty": 1}, {"sku": "a", "price": 0.1, "qty": 3}], " save10 "]
[[{"sku": "a", "price": 0.125, "qty": 1}, {"sku": "b", "price": 0.375, "qty": 1}], ""]
```

`port/src/port.blood`, with `recipes/float_text.blood` copied beside it for `py_repr`:

```blood file=examples/basket/port/src/port.blood
namespace port

pub struct Line { pub sku: str, pub price: f64, pub qty: i32 }

pub struct Receipt { pub total: f64, pub skipped: u32, pub best: Option<str>, pub text: str }

/// Python's str.strip(): `trim` only knows space, tab and line ends.
priv fn strip(s: str) -> str {
    let from = s.len()
    let to: u64 = 0
    for q in s.char_indices() {
        let c: u32 = q.1
        if std.text.is_whitespace(q.1) || (c >= 28 && c <= 31) { continue }
        if from == s.len() { from = q.0 }
        to = q.0 + std.text.from_scalar(c).len()
    }
    if from < to { s[from..to].clone() } else { "" }
}

/// SAVE and one or two digits; everything else is no discount.
priv fn percent_of(code: str) -> f64 {
    let code = strip(code).upper()
    if !code.starts_with("SAVE") { return 0.0 }
    let digits: [u8] = code[4..]
    if digits.len() == 0 || digits.len() > 2 { return 0.0 }
    let n: u32 = 0
    for d in digits {
        if d < '0' || d > '9' { return 0.0 }
        n = n * 10 + (d - '0').to_u32()
    }
    n.to_f64()
}

/// Python's round(x, 2): through the exact decimal text, ties to even.
priv fn round2(x: f64) -> f64 { std.num.parse_f64(std.text.fmt_f64_fixed_ties_even(x, 2)) ?? x }

pub fn basket(lines: [Line], code: str) -> Receipt {
    let percent = percent_of(code)
    let sums: Map<str, f64> = Map.new()          // keeps the order of insertion, as a Python dict does
    let skipped: u32 = 0
    for line in lines {
        if line.qty <= 0 || !(line.price >= 0.0) {
            skipped += 1
            continue
        }
        let old = sums.get(line.sku) ?? 0.0
        sums.insert(line.sku.clone(), old + line.price * line.qty.to_f64())
        if sums.len() > 5 { return Receipt { total: 0.0, skipped, best: .None, text: "too many articles" } }
    }
    let entries = sums.entries()
    let total: f64 = 0.0
    let top: u64 = 0
    for i in 0..entries.len() {
        total += entries[i].1
        if entries[i].1 > entries[top].1 { top = i }
    }
    let best: Option<str> = if entries.len() == 0 { .None } else { .Some(entries[top].0.clone()) }
    total = round2(total * (1.0 - percent / 100.0))
    entries.sort_by { a, b => a.0.cmp(b.0) }
    let parts = ["${e.0}=${std.text.fmt_f64_fixed_ties_even(e.1, 2)}" for e in entries]
    Receipt { total, skipped, best, text: "${std.text.join(parts, "; ")} -> ${py_repr(total)}" }
}
```

```text
$ blood-anything -C examples/basket record
recorded 509 different inputs, each asked twice; the original refused 0; ...
$ blood-anything -C examples/basket build
ok      check      `blood check` exit status: 0, 0.3 s
ok      test       `blood test` exit status: 0, 0.7 s
ok      build      `blood build bridge --emit` exit status: 0, 1.1 s
```

With `fmt_f64_fixed` (ties away) in place of `fmt_f64_fixed_ties_even`, `diff` says:

```text
FAIL    recorded   497 of 509 inputs give the same answer
        [[{"sku":"Z","price":0.125,"qty":5}],""] expected {... "text":"Z=0.62 -> 0.62"}, got {... "text":"Z=0.63 -> 0.62"}
```

The finished port:

```text
$ blood-anything -C examples/basket gate
ok      recording  509 inputs, unchanged, and the original still gives the same answers; it refused 0
ok      literals   no recorded answer is written in the port
ok      sources    4 files, no way out of the port
ok      build      blood check, test and build succeeded (blood 0.0.19 ...)
ok      recursion  no function of the port calls itself, directly or in a circle
ok      recorded   509 of 509 inputs give the same answer
ok      held-out   5000 of 5000 inputs give the same answer, none of them recorded, seed 257422952431250
ok      speed      needs 1.30x, got 3.16x in at least 3 of 4 rounds; per case 887.7 ns in batches of 256, ...
ok      unchanged  the port, the original and the recording did not change during the run
PASS
```
