// Run the pinned public tests with the published package, recording each checked
// assertion as a Rust fixture. The checkout's working tree is never executed.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import * as reference from 'mfm-js';

const commit = 'e1d12a5f1d2bdc7887677c74f203d12a0d35fa13'; // v0.28.0
const checkout = process.argv.slice(2).find(arg => arg !== '--check')
    ?? fileURLToPath(new URL('../../target/mfm.js', import.meta.url));
const fixture = new URL('../../tests/compat/official.jsonl', import.meta.url);
const cases = [];
const path = [];
let tests = 0;
let pending;

function describe(name, run) {
    path.push(name);
    run();
    path.pop();
}

function test(name, run) {
    const before = cases.length;
    describe(name, run);
    assert(cases.length > before && !pending, `Missing assertion in ${name}`);
    tests++;
}

function record(input, simple, options) {
    assert(!pending);
    const tree = simple ? reference.parseSimple(input) : reference.parse(input, options);
    pending = {
        name: path.join('/'), input, simple: simple || undefined,
        nestLimit: options?.nestLimit,
        ast: structuredClone(tree), serialized: reference.toString(tree),
    };
    return tree;
}

function check(actual, expected) {
    assert.deepStrictEqual(actual, expected, pending.name);
    if (path[0] !== 'API') pending.ast = expected;
    else if (path[1] === 'extract') pending.extract = expected;
    else if (path[1] === 'inspect') pending.modified = expected;
    else pending.serialized = expected;
    cases.push(pending);
    pending = undefined;
}

const context = {
    ...reference,
    describe, test,
    assert: { deepStrictEqual: check, strictEqual: check },
    mfm: {
        ...reference,
        parse: (text, opts) => record(text, false, opts),
        parseSimple: text => record(text, true),
    },
};
for (const file of ['parser', 'api']) {
    const lines = execFileSync('git', [
        '--no-replace-objects', '-C', checkout, 'show', `${commit}:test/${file}.ts`,
    ], { encoding: 'utf8' }).split('\n');
    if (file === 'parser') {
        // In v0.28.0 the nested link-label test defines the intended tree
        // at test/parser.ts:1242–1253 but omits the final assertion.
        assert.equal(lines[1252].trim(), '});');
        lines.splice(1252, 0, 'assert.deepStrictEqual(mfm.parse(input), output);');
    }
    // The only TypeScript annotations in these two pinned files declare arrays.
    const body = lines.join('\n').replace(/^import [^;]+;/gm, '').replaceAll(': mfm.MfmNode[]', '');
    new Function(...Object.keys(context), body)(...Object.values(context));
}
assert.equal(tests, 207);
assert.equal(cases.length, 213);
const data = cases.map(row => JSON.stringify(row) + '\n').join('');
if (process.argv.includes('--check')) {
    assert(readFileSync(fixture, 'utf8').replaceAll('\r\n', '\n') === data, 'Stale official.jsonl');
} else {
    writeFileSync(fixture, data);
}
console.log(`mfm-js v0.28.0 – ${tests} public tests, ${cases.length} assertions`);
