# closest

A library for other languages, written for this repository by an agent that had only the skill [`blood`](../../skills/blood/SKILL.md). It finds the words in a list that are most similar to a given one ("did you mean ...?").

```sh
blood test
blood build closest --emit cdylib -o libclosest.so                                      # Windows: closest.dll
blood build closest --target wasm32-unknown-unknown --emit cdylib -o closest.wasm       # needs LLVM 19 or newer, with wasm-ld
python3 closest.py
node closest.mjs
python3 compare.py                        # both callers against a plain Python version, on 4,000 random cases
```

| File | Shows how to |
|---|---|
| `lib.blood` | export one function, hand over a list of strings, and answer bad input with a status |
| `closest.py` | call the shared library from Python and notice a trap |
| `closest.mjs` | call the WebAssembly module from Node.js without any package |
| `compare.py`, `compare.mjs` | test the border as well as the code |
