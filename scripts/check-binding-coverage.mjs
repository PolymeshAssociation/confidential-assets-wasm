#!/usr/bin/env node
// Binding coverage check: fails if an exported JS binding of the wasm package has no wasm test.
//
// Usage, from anywhere, after `./build.sh` (or a wasm-pack nodejs build into pkg-node/):
//
//   node scripts/check-binding-coverage.mjs [--root DIR] [--allow FILE]... [path/to/polymesh_dart_wasm.d.ts]
//
// The .d.ts path defaults to pkg-node/polymesh_dart_wasm.d.ts and the allow-list to
// scripts/binding-coverage-allow.json. `--allow` may be given more than once; the allow-list is
// then the union of the files (the client check, `npm run check:bindings:client`, passes the
// default list and scripts/binding-coverage-allow-client.json). `--root` (default: the repository root) is the directory
// whose tests/, src/ and scripts/ make the test corpus; relative paths resolve against it.
// scripts/check-binding-coverage.test.mjs runs this script against the fixtures in
// scripts/check-binding-coverage.fixtures/.
//
// 1. Bindings. From the wasm-bindgen .d.ts it collects every `export function` (a free function,
//    named `name()`), and in every `export class C` each method, static method, getter, setter and
//    public field (named `C.member`; a field is a getter in JS). `constructor`, `free` and
//    `[Symbol.dispose]` are wasm-bindgen plumbing and are skipped.
//
// 2. Test corpus. A corpus file is one of:
//      - a tests/**/*.rs file;
//      - a `#[cfg(test)]` item of a src/**/*.rs file: from the attribute to the end of the item,
//        which is the `}` matching the item's first `{` (found after comments and literals are
//        stripped, so braces in them don't count). An item that reaches a `;` before any `{`,
//        such as `#[cfg(test)] mod test_support;`, has no body and contributes nothing (its file
//        is read on its own);
//      - a scripts/**/*.mjs file. node_modules, and this script, its test runner and its fixtures
//        (every scripts/ entry named check-binding-coverage*), are skipped.
//    Before tokenising, comments (`//`, `/* */`, nested in Rust) and string, char, raw-string and
//    template literals are blanked, as are regex literals in .mjs (a `/` after an operator,
//    opening bracket, `,`, `;` or `return`). Template `${...}` expressions stay code. Tokens are
//    then the identifier-shaped words left. A Rust file or `#[cfg(test)]` item counts only if it
//    has the token `wasm_bindgen_test`, so native-only tests (which run DART directly, not the
//    bindings) cover nothing. Every .mjs file counts: the scripts call the built package.
//
// 3. Coverage. A JS name matches a corpus file if the file has the name itself
//    (`toSecretKeyHex`) or its snake_case form (`to_secret_key_hex`), since Rust tests use the
//    Rust names. Then:
//      - a free function `f()` is covered if any corpus file calls `f` (the name or its
//        snake_case form followed by `(`, whitespace allowed between: `f(`, `dart.f(`), or, in a
//        .mjs file, accesses it (`dart.f`, passed or stored without a call). A bare token is not
//        enough: a loop variable `for version in ...` or an object key `{ version: 1 }` doesn't
//        cover `version()`;
//      - a class member `C.m` is covered if one corpus file both accesses `m` (the name or its
//        snake_case form right after a `.` or `::`, whitespace allowed between: `x.m(`, `x.m`,
//        `C::m(`, a rustfmt chain's `\n    .m(`; but not after a Rust `..` range or a JS `...`
//        spread, so `&v[..end]` and `[...end]` access nothing) and has the token `C` anywhere (the JS class
//        name, which is also the Rust type name: this crate renames no exported type). A local
//        variable called `sender` therefore doesn't cover `LegBuilder.sender`, and `commitPendingState` in a file that never names `AccountAssetState` does not
//        cover `AccountAssetState.commitPendingState`. A test that reaches `m` on a value of type
//        `C` without spelling `C` (say `keys.public_keys().to_bytes()`) must name the type, for
//        example with a type annotation, to count.
//
// 4. Allow-list. An allow-list file holds exempt bindings, spelt as in step 1 (`C.member` or
//    `name()`), either as a sorted JSON array or as a JSON object from each binding to the reason
//    it is exempt (a non-empty string), with sorted keys. Either form must stay sorted and unique,
//    a binding may be in only one file, and the files may only hold bindings that are exported
//    and still uncovered, so that they shrink as tests are added: remove an entry once it is
//    tested.
//
// It prints every problem and exits 1 if there is any, otherwise exits 0. No npm dependencies.

import { existsSync, readdirSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const self = fileURLToPath(import.meta.url);
const repoRoot = path.resolve(path.dirname(self), '..');

const SKIPPED = new Set(['constructor', 'free']);
const IDENT = /[A-Za-z_$][\w$]*/g;

/**
 * Returns the exported bindings of a wasm-bindgen .d.ts: a list of
 * `{ id: "C.m" | "f()", cls: "C" | null, name }`, sorted and unique by id.
 */
export function exportedBindings(dts) {
  const out = new Map();
  const add = (cls, name) => {
    if (SKIPPED.has(name)) return;
    const id = cls ? `${cls}.${name}` : `${name}()`;
    out.set(id, { id, cls, name });
  };
  let cls = null;
  for (const line of dts.split('\n')) {
    let m;
    if ((m = line.match(/^export function ([A-Za-z_$][\w$]*)\s*[(<]/))) {
      add(null, m[1]);
    } else if ((m = line.match(/^export class ([A-Za-z_$][\w$]*)/))) {
      cls = m[1];
    } else if (line.startsWith('}')) {
      cls = null;
    } else if (cls) {
      // Class members are indented by exactly four spaces; doc comment lines start with ` *`.
      if ((m = line.match(/^ {4}(?:static )?(?:get |set )?([A-Za-z_$][\w$]*)\s*[(<]/))) {
        add(cls, m[1]);
      } else if ((m = line.match(/^ {4}(?:readonly )?([A-Za-z_$][\w$]*)\??:/))) {
        add(cls, m[1]);
      }
    }
  }
  return [...out.values()].sort((a, b) => (a.id < b.id ? -1 : a.id > b.id ? 1 : 0));
}

/** Replaces `src[from, to)` in `out` with spaces, keeping newlines so line structure survives. */
function blank(out, src, from, to) {
  for (let k = from; k < to; k++) if (src[k] !== '\n') out[k] = ' ';
}

/** Rust source with comments and string, char and raw-string literals blanked. Lifetimes stay. */
export function stripRust(src) {
  const out = src.split('');
  let i = 0;
  const n = src.length;
  while (i < n) {
    const c = src[i];
    const next = src[i + 1];
    if (c === '/' && next === '/') {
      let j = i;
      while (j < n && src[j] !== '\n') j++;
      blank(out, src, i, j);
      i = j;
    } else if (c === '/' && next === '*') {
      let depth = 1;
      let j = i + 2;
      while (j < n && depth > 0) {
        if (src[j] === '/' && src[j + 1] === '*') (depth++, (j += 2));
        else if (src[j] === '*' && src[j + 1] === '/') (depth--, (j += 2));
        else j++;
      }
      blank(out, src, i, j);
      i = j;
    } else if ((c === 'r' || (c === 'b' && next === 'r')) && !/[\w$]/.test(src[i - 1] ?? '')) {
      // A raw string: r"...", r#"..."#, br#"..."#.
      const m = src.slice(i).match(/^b?r(#*)"/);
      if (!m) {
        i++;
        continue;
      }
      const close = `"${m[1]}`;
      const end = src.indexOf(close, i + m[0].length);
      const j = end < 0 ? n : end + close.length;
      blank(out, src, i, j);
      i = j;
    } else if (c === '"') {
      let j = i + 1;
      while (j < n && src[j] !== '"') j += src[j] === '\\' ? 2 : 1;
      blank(out, src, i, j + 1);
      i = j + 1;
    } else if (c === "'") {
      const m = src.slice(i, i + 16).match(/^'(?:\\(?:x[0-9a-fA-F]{2}|u\{[0-9a-fA-F]{1,6}\}|.)|[^\\'\n])'/u);
      if (m) {
        blank(out, src, i, i + m[0].length);
        i += m[0].length;
      } else {
        i++; // a lifetime or loop label
      }
    } else {
      i++;
    }
  }
  return out.join('');
}

/** JavaScript source with comments and string, template and regex literals blanked. */
export function stripJs(src) {
  const out = src.split('');
  const n = src.length;
  // Each entry is '{' (a code brace) or '${' (a template expression, back to the template on `}`).
  const stack = [];
  let lastCode = ''; // the last non-space code character, or a word, for regex detection
  let i = 0;
  const skipTemplate = (from) => {
    // Blanks template text from `from` up to the closing backtick or a `${`; returns where code resumes.
    let j = from;
    while (j < n && src[j] !== '`' && !(src[j] === '$' && src[j + 1] === '{')) j += src[j] === '\\' ? 2 : 1;
    blank(out, src, from, j);
    if (j < n && src[j] === '$') {
      stack.push('${');
      lastCode = '{';
      return j + 2;
    }
    if (j < n) out[j] = ' ';
    lastCode = 'x';
    return j + 1;
  };
  while (i < n) {
    const c = src[i];
    const next = src[i + 1];
    if (c === '/' && next === '/') {
      let j = i;
      while (j < n && src[j] !== '\n') j++;
      blank(out, src, i, j);
      i = j;
    } else if (c === '/' && next === '*') {
      const end = src.indexOf('*/', i + 2);
      const j = end < 0 ? n : end + 2;
      blank(out, src, i, j);
      i = j;
    } else if (c === '"' || c === "'") {
      let j = i + 1;
      while (j < n && src[j] !== c && src[j] !== '\n') j += src[j] === '\\' ? 2 : 1;
      blank(out, src, i, j + 1);
      i = j + 1;
      lastCode = 'x';
    } else if (c === '`') {
      out[i] = ' ';
      i = skipTemplate(i + 1);
    } else if (c === '/' && (lastCode === '' || /^[(,=:[!&|?{};+\-*%<>~^]$/.test(lastCode) || lastCode === 'return')) {
      let j = i + 1;
      let inClass = false;
      while (j < n && src[j] !== '\n' && (inClass || src[j] !== '/')) {
        if (src[j] === '\\') j++;
        else if (src[j] === '[') inClass = true;
        else if (src[j] === ']') inClass = false;
        j++;
      }
      j++;
      while (j < n && /[a-z]/.test(src[j])) j++;
      blank(out, src, i, j);
      i = j;
      lastCode = 'x';
    } else if (c === '{') {
      stack.push('{');
      lastCode = c;
      i++;
    } else if (c === '}') {
      if (stack.pop() === '${') {
        out[i] = ' ';
        i = skipTemplate(i + 1);
      } else {
        lastCode = c;
        i++;
      }
    } else if (/[A-Za-z_$]/.test(c)) {
      const m = src.slice(i).match(/^[\w$]+/);
      lastCode = m[0];
      i += m[0].length;
    } else {
      if (!/\s/.test(c)) lastCode = c;
      i++;
    }
  }
  return out.join('');
}

/**
 * The `#[cfg(test)]` items of stripped Rust source, each from the attribute to its matching `}`.
 * An item that ends at a `;` before any `{` (such as `mod x;`) has no body and is left out.
 */
export function testItems(stripped) {
  const items = [];
  const re = /#\s*\[\s*cfg\s*\(\s*test\s*\)\s*\]/g;
  let m;
  while ((m = re.exec(stripped))) {
    let j = m.index + m[0].length;
    while (j < stripped.length && stripped[j] !== ';' && stripped[j] !== '{') j++;
    if (stripped[j] !== '{') continue;
    let depth = 0;
    for (; j < stripped.length; j++) {
      if (stripped[j] === '{') depth++;
      else if (stripped[j] === '}' && --depth === 0) break;
    }
    items.push(stripped.slice(m.index, j + 1));
    re.lastIndex = j + 1;
  }
  return items;
}

/** Lists the files under `dir` (recursively) whose names end in `ext`, skipping `skip(entry)`. */
function walk(dir, ext, skip = () => false) {
  if (!existsSync(dir)) return [];
  let out = [];
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    if (entry.name === 'node_modules' || skip(entry)) continue;
    const p = path.join(dir, entry.name);
    if (entry.isDirectory()) out = out.concat(walk(p, ext, skip));
    else if (entry.name.endsWith(ext)) out.push(p);
  }
  return out;
}

/**
 * The corpus unit of stripped `text`: `tokens`, its identifier-shaped words; `accessed`, the
 * words right after a `.` or `::` (whitespace allowed between, but not after a `..` range or a
 * `...` spread), i.e. used as a method, field or associated item; `called`, the words followed by
 * `(`; and `js`, whether it is a .mjs file.
 */
function unit(label, text, js = false) {
  const accessed = new Set();
  for (const m of text.matchAll(/(?:(?<!\.)\.|::)\s*([A-Za-z_$][\w$]*)/g)) accessed.add(m[1]);
  const called = new Set();
  for (const m of text.matchAll(/([A-Za-z_$][\w$]*)\s*\(/g)) called.add(m[1]);
  return { label, tokens: new Set(text.match(IDENT) ?? []), accessed, called, js };
}

/** The corpus under `root`: a list of `unit`s, one per counted file or test item. */
export function corpus(root) {
  const units = [];
  const rel = (f) => path.relative(root, f);
  for (const f of walk(path.join(root, 'tests'), '.rs')) {
    units.push(unit(rel(f), stripRust(readFileSync(f, 'utf8'))));
  }
  for (const f of walk(path.join(root, 'src'), '.rs')) {
    testItems(stripRust(readFileSync(f, 'utf8'))).forEach((item, k) => {
      units.push(unit(`${rel(f)} #[cfg(test)] item ${k + 1}`, item));
    });
  }
  const isWasm = (u) => u.tokens.has('wasm_bindgen_test');
  const rust = units.filter(isWasm);
  const skipSelf = (entry) => entry.name.startsWith('check-binding-coverage');
  const mjs = walk(path.join(root, 'scripts'), '.mjs', skipSelf).map((f) =>
    unit(rel(f), stripJs(readFileSync(f, 'utf8')), true),
  );
  return [...rust, ...mjs];
}

/** `toSecretKeyHex` -> `to_secret_key_hex`, `getL` -> `get_l`, `toJSON` -> `to_json`. */
export function snakeCase(name) {
  return name
    .replace(/([A-Z]+)([A-Z][a-z])/g, '$1_$2')
    .replace(/([a-z0-9])([A-Z])/g, '$1_$2')
    .toLowerCase();
}

/** Whether `binding` is covered by the corpus `units`, by the rules of step 3. */
export function isCovered(binding, units) {
  const snake = snakeCase(binding.name);
  const has = (set) => set.has(binding.name) || set.has(snake);
  if (binding.cls === null) return units.some((u) => has(u.called) || (u.js && has(u.accessed)));
  return units.some(
    (u) => has(u.accessed) && u.tokens.has(binding.cls),
  );
}

/**
 * The bindings of one allow-list file's parsed JSON, a sorted array or a `{ binding: reason }`
 * object with sorted keys; returns `{ ids, problems }`. `label` names the file in problems.
 */
export function allowListIds(json, label = 'The allow-list') {
  const problems = [];
  const sortedUnique = (ids) => JSON.stringify([...new Set(ids)].sort()) === JSON.stringify(ids);
  if (Array.isArray(json)) {
    if (!json.every((id) => typeof id === 'string')) {
      problems.push(`${label} must hold only binding names.`);
      return { ids: json.filter((id) => typeof id === 'string'), problems };
    }
    if (!sortedUnique(json)) problems.push(`${label} must be a sorted array without duplicates.`);
    return { ids: json, problems };
  }
  if (json === null || typeof json !== 'object') {
    problems.push(`${label} must be a JSON array or object.`);
    return { ids: [], problems };
  }
  const ids = Object.keys(json);
  if (!sortedUnique(ids)) problems.push(`${label} must have sorted keys.`);
  const unreasoned = ids.filter((id) => typeof json[id] !== 'string' || json[id].trim() === '');
  if (unreasoned.length > 0) {
    problems.push(`${label} must give each binding a reason (a non-empty string); these have none:`);
    for (const id of unreasoned) problems.push(`  ${id}`);
  }
  return { ids, problems };
}

/**
 * Runs the check; returns `{ bindings, covered, untested, stale, allowed, problems }`. `allow` is
 * one allow-list's parsed JSON; `allowLists`, if given instead, is a list of
 * `{ label, json }`, one per file.
 */
export function check({ dts, root, allow, allowLists }) {
  const bindings = exportedBindings(dts);
  const units = corpus(root);
  const covered = new Set(bindings.filter((b) => isCovered(b, units)).map((b) => b.id));
  const ids = new Set(bindings.map((b) => b.id));
  const problems = [];
  const lists = allowLists ?? [{ label: 'The allow-list', json: allow }];
  const allowed = new Set();
  const repeated = new Set();
  for (const { label, json } of lists) {
    const list = allowListIds(json, label);
    problems.push(...list.problems);
    for (const id of list.ids) (allowed.has(id) ? repeated : allowed).add(id);
  }
  allow = [...allowed].sort();

  if (bindings.length === 0) problems.push('No exported bindings found in the .d.ts.');

  const untested = bindings.filter((b) => !covered.has(b.id) && !allowed.has(b.id)).map((b) => b.id);
  if (untested.length > 0) {
    problems.push(`${untested.length} exported binding(s) appear in no wasm test:`);
    for (const id of untested) problems.push(`  ${id}`);
  }

  if (repeated.size > 0) {
    problems.push('These are in more than one allow-list:');
    for (const id of [...repeated].sort()) problems.push(`  ${id}`);
  }
  const stale = allow.filter((id) => !ids.has(id) || covered.has(id));
  if (stale.length > 0) {
    problems.push('Remove these from the allow-list (tested now, or not exported):');
    for (const id of stale) problems.push(`  ${id}`);
  }
  return { bindings, covered, untested, stale, allowed: allow, problems };
}

function main(argv) {
  let root = repoRoot;
  const allowPaths = [];
  let dtsArg = null;
  for (let k = 0; k < argv.length; k++) {
    if (argv[k] === '--root') root = path.resolve(argv[++k]);
    else if (argv[k] === '--allow') allowPaths.push(argv[++k]);
    else dtsArg = argv[k];
  }
  const dtsPath = path.resolve(root, dtsArg ?? 'pkg-node/polymesh_dart_wasm.d.ts');
  if (allowPaths.length === 0) allowPaths.push(path.join(repoRoot, 'scripts/binding-coverage-allow.json'));
  const allowLists = allowPaths.map((p) => ({
    label: allowPaths.length === 1 ? 'The allow-list' : `The allow-list ${p}`,
    json: JSON.parse(readFileSync(path.resolve(root, p), 'utf8')),
  }));
  const { bindings, allowed, problems } = check({ dts: readFileSync(dtsPath, 'utf8'), root, allowLists });
  if (problems.length > 0) {
    console.error(problems.join('\n'));
    process.exit(1);
  }
  console.log(
    `check-binding-coverage: ${bindings.length} exported bindings, ` +
      `${bindings.length - allowed.length} tested, ${allowed.length} allow-listed.`,
  );
}

if (process.argv[1] && path.resolve(process.argv[1]) === self) main(process.argv.slice(2));
