// Print a stream of test cases with expected ASTs and canonical MFM. In drift
// mode compare two published JavaScript releases without changing the baseline.
import { once } from 'node:events';
import { readFileSync } from 'node:fs';
import { isDeepStrictEqual } from 'node:util';
import * as reference from 'mfm-js';
import * as next from 'mfm-js-next';
import { boundaries } from './boundaries.mjs';

const drift = process.argv.includes('--drift');
const seed = Number(process.env.MFM_DIFF_SEED ?? 0x4d464d);
const count = Number(process.env.MFM_DIFF_CASES ?? 4096);
if (!Number.isInteger(seed) || seed < 1 || seed > 0xffffffff || !Number.isSafeInteger(count) || count < 0) {
    throw new Error('Expected a nonzero u32 seed and a nonnegative integer count');
}

// Includes the additional parser examples in test/parser.ts from v0.29.0
// (MIT, see licenses/mfm-js-MIT.txt), exercised on both versions.
const examples = [
    '**abc**> def', '***abc', '<b>abc', '__abc__', '__a b__', '__a*b__',
    '<small>abc', '<i>abc', '<s>abc', '~~abc', '~~abc\ndef~~',
    '@abc-@misskey.io', '@abc.@misskey.io',
    '', '\0\n', ':a::b:', '1:foo:', '1:foo:a', '日:hi+-_:한',
    '👁️‍🗨️', '👁‍🗨', '👁️‍🗨', '👁‍🗨️', '❤️\ufe0f', '#️⃣#️⃣', '🧑🏽‍🤝‍🧑🏻 :wave:',
    '♾', '♾\ufe0e', '♾\ufe0f', '\ufe0e query Search', '\ufe0f query Search', 'a\n\ufe0f query Search',
    '$[ruby 漢字 かんじ]', '$[ruby **東京** とうきょう]', '$[spin.speed=1.5s,reverse a]',
    '$[a.a=1,a=2,10=A,2=x,00,constructor=m,__proto__=x x]',
    '$[a.4294967295,4294967294,x=1,x,1,01,0,2,0=foo b]', '$[x.abc= x]', '$[x.abc, x]',
    '$[x **]**]', '$[x #abc] $[x a]', '$[x \\(]\\)]', '$[x `]`]',
    '> > 日本語\n> > **a\n> > b**', '> \n> ', '>\n> \n>\n', '\n> \\[\n> a\n> \\]\n',
    '<center>x</center>y', '<plain>\n\n</plain>', '<https://例.测试/α\nβ>',
    '[a **@u** #x](<https://例.测试/α>)', '[`]`](https://a)', '[x](https://a(b[c]))',
    'https://abc/def([ghi])...,', 'https://....', '#漢字（2「a」）', '#a(b[c])d',
    'foo\t[SeArCh]', 'foo　検索', '👋 Search', '**a** Search', ':foo: 検索', '\n👋 Search',
    '```\ufeff js\u00a0\nx\n```', '<b>a</b>\0\u2028\u2029', 'a\u0301🇯🇵1️⃣',
    '`x´y`', '\\(x\ry\\)', '**<i>a</i>**', '<b>'.repeat(24) + '@a' + '</b>'.repeat(24),
    // Failed centers and incomplete links exercise mfm-js's nesting budget.
    '\n<center>\n[<b>'.repeat(15) + 'a'.repeat(300) + '</b>'.repeat(15) + ' $[tada :foo:]',
    '\n<center>[<b>[<b>'.repeat(9) + 'a'.repeat(154) + '</b>'.repeat(18) + ' **:a:**',
    // A cached failure falls in the middle of an ordinary text run.
    '\n<center>[<b>[<b>'.repeat(8) + 'a'.repeat(213) + '</b>'.repeat(16) + ' **:a:** $[x :b:]',
    '\n<center>\r[<b>[<b>'.repeat(7) + '𠮷'.repeat(153) + '</b>'.repeat(14) + ' **:a:** $[x :b:]',
];
// Repeated quotes share failed boundaries when their unquoted text matches.
const quote = '>' + '\n><center>[<b>[<b>'.repeat(9) + 'a'.repeat(196);
for (const second of [quote, quote.replaceAll('\n>', '\r\n> '), quote.replaceAll('a', 'b')]) {
    examples.push(quote + '\n\n' + second + '\n\n**:after:**');
}
for (const br of ['\n', '\r\n', '\r']) {
    examples.push(
        ['abc', '```js', 'const abc = 1;', '```', '123'].join(br),
        ['abc', '<center>', '**A**', 'B', '</center>', '> a', '> b'].join(br),
        ['> apple', '> **orange', '> 🍋‍🟩**', '', '> b', '> c', '検索 [Search]'].join(br),
        ['X', '\\[', 'a', 'b', '\\]', '<plain>', 'a', ':foo:', '</plain>'].join(br),
    );
}

const atoms = [
    'a', '09', 'h', '咪', '한글', 'こんにちは', '🤝🏽', '🏳️‍🌈', '🐱', '#️⃣', '👨‍👩‍👦',
    '@ai', 'a@b', '@u-_@bsky.brid.gy.', '@-a', ' #a', '#日本語「abc（d）」', ':foo:', 'a:foo:b',
    'http://foo/(a)[b]', '<https://例.com/文字>', 'a　検索', ' [search]', 'x Search',
    ' ', '　', '\t', '\n', '\r\n', '\r', '\n\n', '\0', '\u200d', '\ufe0f', '\ufe0e',
];
const broken = [
    '<b>', '</b>', '<i>', '</i>', '<plain>', '</plain>', '<center>', '</center>', '<small>',
    '>', '> ', '\n> ', '**', '***', '__', '~~', '`', '```', '\\[', '\\]', '\\(', '\\)',
    'http://', 'https://', '<https://', '$[', '$[j ', '$[ruby ', '?[', '[', '](', '](http://a)',
    ...'123a_*~[]()（）「」@!#$:=.,/?-<\n\r',
];
const pairs = [
    ['<b>', '</b>'], ['<small>', '</small>'], ['<i>', '</i>'], ['<s>', '</s>'],
    ['<plain>', '</plain>'], ['<center>\n', '\n</center>'], ['**', '**'], ['***', '***'],
    ['*', '*'], ['__', '__'], ['_', '_'], ['~~', '~~'], ['`', '`'], ['```rs\n', '\n```'],
    ['\\(', '\\)'], ['\\[\n', '\n\\]'], ['#abc（', '）'], ['https://a(', ')'],
    ['[', '](https://a)'], ['?[', '](<https://例.com/語>)'],
    ['$[spin.x=1,y,z=-.2 ', ']'], ['$[ruby ', ' よみ]'], ['\n> ', '\n'],
];
let state = seed;
function random(n) {
    state ^= state << 13;
    state ^= state >>> 17;
    state ^= state << 5;
    return (state >>> 0) % n;
}
const pick = items => items[random(items.length)];
function fragment(depth) {
    if (!depth || random(3) === 0) return pick(atoms);
    const [open, close] = pick(pairs);
    const content = fragment(depth - 1) + (random(3) === 0 ? ' ' + fragment(depth - 1) : '');
    return open + content + (random(6) === 0 ? pick(broken) : close);
}

function* inputs() {
    const file = new URL('../../tests/compat/official.jsonl', import.meta.url);
    for (const line of readFileSync(file, 'utf8').trimEnd().split('\n')) {
        const { name, input, simple, nestLimit } = JSON.parse(line);
        yield { name, input, simple, nestLimit };
    }
    for (const input of examples) {
        yield { name: 'edge/simple', input, simple: true };
        for (const nestLimit of [undefined, 0, 1, 2, 3, 5]) {
            yield { name: 'edge/full', input, nestLimit };
        }
    }
    for (let i = 0; i < count; i++) {
        const name = 'seed=' + seed + '/case=' + i;
        const input = i % 2 === 0
            ? fragment(2 + random(5)) + pick(atoms) + fragment(2)
            : Array.from({ length: 1 + random(48) }, () => pick(random(3) ? broken : atoms)).join('');
        yield { name: name + '/simple', input, simple: true };
        yield { name: name + '/full', input, nestLimit: pick([undefined, undefined, 0, 1, 2, 3, 5, 20]) };
    }
}

function output(mfm, { input, simple, nestLimit }) {
    const ast = simple ? mfm.parseSimple(input) : mfm.parse(input, { nestLimit });
    return { ast, serialized: mfm.toString(ast) };
}

let total = 0;
let differences = 0;
let serializedDifferences = 0;
const shown = new Set();
for (const test of process.argv.includes('--boundaries') ? boundaries() : inputs()) {
    const expected = output(reference, test);
    if (drift) {
        const latest = output(next, test);
        if (!isDeepStrictEqual(expected, latest)) {
            differences++;
            if (expected.serialized !== latest.serialized) serializedDifferences++;
            if (shown.size < 8 && !shown.has(test.input)) {
                shown.add(test.input);
                console.log(JSON.stringify({
                    ...test,
                    v028: test.input.length < 100 ? expected.ast : expected.ast.at(-1),
                    v029: test.input.length < 100 ? latest.ast : latest.ast.at(-1),
                }));
            }
        }
    } else {
        // Node's readline also splits on Unicode line and paragraph separators.
        const line = JSON.stringify({ ...test, ...expected })
            .replaceAll('\u2028', '\\u2028').replaceAll('\u2029', '\\u2029');
        if (!process.stdout.write(line + '\n')) await once(process.stdout, 'drain');
    }
    total++;
}
if (drift) console.log({ seed, total, differences, serializedDifferences });
