const assert = require("node:assert/strict");
const subtotal = require("./price.cjs");
assert.equal(subtotal(12, 3), 36);
assert.equal(subtotal(12, 0), 0);
assert.equal(subtotal(5, 1), 5);
console.log("All 3 checkout cases passed.");
