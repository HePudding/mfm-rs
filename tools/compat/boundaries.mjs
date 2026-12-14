// A fixed alphabet of complete and partial tokens. The surrounding context
// can change which rule wins, even between two ordinary text fragments.
const tokens = [
    'a', '猫', '猫🐧', 'aA1', 'a1:b:', '1', '1️⃣', '#️⃣', '*️⃣', '©️', '😸', '😸\ufe0f',
    '\ufe0f', '\ufe0e', '\u200d', '　', ' ', '\r', '\n', '\r\n', '\n\n', '\r\r\n',
    '>', '> ', '\n> x', '\n\n> ', '<', '<i>', '</i>', '<b>', '</b>', '<s>', '</s>',
    '<small>', '</small>', '<plain>', '</plain>', '<center>', '</center>',
    ':', ':q:', '@', '@a.u-', '@-a@host', '@z@h', 'a@c', '.', '-', '_', '__',
    '*', '**', '***', '****', '*****', '~', '~~', '?', '[', '?[', ']', '(',
    '[link](', '](', '](https://a)', 'https://', 'http://a.-,', '<https://',
    'http://', 'https://a(b)', '<https://a>', ')', '=', ',', '#+', '#', '#猫', '[a]',
    '（', '）', '「', '」', '検索', '[検索]', ' Search', '\tSearch', 'a [search]',
    '\n<', '\nhttps://abc', '```', '```js\n', '\n```', '`', '`a`', '´', '\\[', '\\]',
    '\\(', '\\)', '$[', '$[x ', '$[a.b=c,4,8 ', '$[x., ', '$[x.y=]', '\0',
];

const wrappers = [
    ['> ', ''], ['\r\n>\t', ''], ['<s>', '</s>'], ['[', '](https://a)'],
    ['<center>\n', '\n</center>'], ['$[x ', ']'], ['#a（', '）'], ['**', '**'],
    ['<https://', '>'], ['https://a(', ')'], ['```\n', '\n```'], ['', ' Search'],
    ['\n', ' 検索'], ['<plain>\n', '\n</plain>'],
];

export function* boundaries() {
    for (const a of tokens) {
        for (const b of tokens) {
            for (const c of tokens) {
                yield { name: 'triplet', input: a + b + c, nestLimit: 20 };
            }
        }
    }
    for (const [open, close] of wrappers) {
        for (const a of tokens) {
            for (const b of tokens) {
                const input = open + a + b + close;
                for (const nestLimit of [0, 1, 2, 20]) {
                    yield { name: 'wrapped pair', input, nestLimit };
                }
            }
        }
    }

    // The suffix reveals how much of the upstream nesting budget remains
    // after rewinding past a mix of BMP and supplementary code points.
    const tail = ' **:a:** $[x :b:] ***:c:***\n<small>:d:</small>';
    const starts = ['\n<center>[<b>[<b>', '\n<center>[$[x [<s>', '\n<center>\n[<b>', '\r\n<center>**[<b>'];
    for (let depth = 7; depth <= 12; depth++) {
        const ends = ['', '</b>'.repeat(depth * 2), ']</s>'.repeat(depth)];
        for (const unit of ['a', '猫', '𠮷', '軟🧡', 'a()', '🔁', '\ufe0f']) {
            for (const start of starts) {
                for (const n of [58, 125, 177, 195, 213, 288, 333, 501]) {
                    for (const end of ends) {
                        const input = start.repeat(depth) + unit.repeat(n) + end + tail;
                        yield { name: 'nest budget', input, nestLimit: 20 };
                    }
                }
            }
        }
    }
}
