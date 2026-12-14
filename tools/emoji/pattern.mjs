import assert from 'node:assert/strict';
import { emojiRegex } from '@misskey-dev/emoji-data/regex';

// mfm-js 0.28.0 drops the global flag and treats an isolated VS16 as text.
const pattern = new RegExp('^(?:' + emojiRegex.source + ')');
export function oracle(input) {
  const match = pattern.exec(input)?.[0] ?? '';
  return match === '\ufe0f' ? '' : match;
}

// The pinned pattern has a finite vocabulary. Expand its UTF-16 code units,
// preserving surrogate pairs until an entire string has been assembled.
// Treat the VS15 assertion as empty here and ask the original JS regex about
// lookahead and alternative precedence for each candidate in the generator.
export function candidates() {
  const src = emojiRegex.source.replaceAll('(?!\\ufe0e)', '');
  let pos = 0;
  function take(s) {
    if (!src.startsWith(s, pos)) return false;
    pos += s.length;
    return true;
  }
  function code() {
    if (take('\\u')) {
      const hex = src.slice(pos, pos + 4);
      assert.match(hex, /^[0-9a-f]{4}$/i);
      pos += 4;
      return parseInt(hex, 16);
    }
    assert.ok('#*09©®'.includes(src[pos]), 'unexpected literal at ' + pos);
    return src.charCodeAt(pos++);
  }
  function atom() {
    if (take('(')) {
      take('?:');
      const options = alternatives();
      assert.ok(take(')'));
      return options;
    }
    if (take('[')) {
      const chars = [];
      while (!take(']')) {
        const first = code();
        const last = take('-') ? code() : first;
        assert.ok(last >= first);
        for (let i = first; i <= last; i++) chars.push(String.fromCharCode(i));
      }
      return chars;
    }
    return [String.fromCharCode(code())];
  }
  function alternatives() {
    const options = [];
    do {
      let words = [''];
      while (pos < src.length && !')|'.includes(src[pos])) {
        const part = atom();
        if (take('?')) part.push('');
        words = words.flatMap(word => part.map(value => word + value));
      }
      options.push(...words);
    } while (take('|'));
    return options;
  }
  const strings = new Set(alternatives());
  assert.equal(pos, src.length);
  for (const s of strings) assert.ok(s.length && s.isWellFormed());
  return strings;
}
