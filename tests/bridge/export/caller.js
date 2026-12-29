const fs = require('node:fs');
const assert = require('node:assert/strict');
const mod = new WebAssembly.Module(fs.readFileSync('app.wasm'));
assert.deepEqual(WebAssembly.Module.imports(mod), []);
const e = new WebAssembly.Instance(mod, {}).exports;
console.log(Object.keys(e));
e.__wasm_call_ctors?.();
for (const [a,b,d,t,want] of JSON.parse(fs.readFileSync('cases.rs'))) {
    assert.equal(e.lease(a,b,d,t), want);
}
