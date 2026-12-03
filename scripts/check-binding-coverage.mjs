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
// 3. Coverage. A JS name matches a word if the word is the name itself (`toSecretKeyHex`) or its
//    snake_case form (`to_secret_key_hex`), since Rust tests use the Rust names. Then:
//      - a free function `f()` is covered if any corpus file calls `f` (the name or its
//        snake_case form followed by `(`, whitespace allowed between: `f(`, `dart.f(`), or, in a
//        .mjs file, accesses it (`dart.f`, passed or stored without a call). A bare token is not
//        enough: a loop variable `for version in ...` or an object key `{ version: 1 }` doesn't
//        cover `version()`, and neither does a definition, `fn version(` or `function version(`;
//      - a class member `C.m` is covered if a corpus file accesses `m` (the name or its
//        snake_case form right after a `.` or `::`, whitespace allowed between: `x.m(`, `x.m`,
//        `C::m(`, a rustfmt chain's `\n    .m(`; but not after a Rust `..` range or a JS `...`
//        spread, so `&v[..end]` and `[...end]` access nothing) on a receiver of class `C`. A
//        method (not a field, getter or setter) must also be called: `x.m(`, or a Rust path
//        `C::m`, which may be passed as a function; reading `x.m` is not enough.
//    The receiver's class is read from the code where it can be: the class itself (`C::m`,
//    `C.m`), `new C(...)` or `new dart.C(...)`, a variable whose every binding has a known type
//    (Rust `let x: T`, a parameter `x: T`, `let x = expr`; JS `const|let|var x = expr`), or a
//    chain from one of those or a free function call, through methods and fields whose .d.ts
//    return type is a class (`keys.publicKeys().accountPublicKey()`), `?` and Rust's `unwrap`,
//    `expect`, `clone` and the like. Rust variables are typed per `fn`, JS ones per file. Where
//    the type is known, it must be `C`: `w.commit_pending_state()` on a `w: Widget` doesn't cover
//    `Gadget.commitPendingState`. Where it isn't (a macro, a closure or `for` variable, a value
//    from a function the .d.ts doesn't declare), the file must have the token `C` anywhere (the
//    JS class name, which is also the Rust type name: this crate renames no exported type), so a
//    local variable called `sender` doesn't cover `LegBuilder.sender`, and `commitPendingState`
//    in a file that never names `AccountAssetState` doesn't cover
//    `AccountAssetState.commitPendingState`. A test that reaches `m` on a value of type `C` the
//    checker can't type and without spelling `C` must name the type, for example with a type
//    annotation, to count.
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

/** The return type of a .d.ts function or method line: the text after its last `): `. */
function returnType(line) {
  const k = line.lastIndexOf('): ');
  return k < 0 ? '' : line.slice(k + 3).replace(/;\s*$/, '').trim();
}

/**
 * Returns the exported bindings of a wasm-bindgen .d.ts: a list of
 * `{ id: "C.m" | "f()", cls: "C" | null, name, method, type }`, sorted and unique by id. `method`
 * is whether it is a method or function (not a field, getter or setter), and `type` its return
 * or field type as written (`SettlementLeg | undefined`).
 */
export function exportedBindings(dts) {
  const out = new Map();
  const add = (cls, name, method, type) => {
    if (SKIPPED.has(name)) return;
    const id = cls ? `${cls}.${name}` : `${name}()`;
    // A getter and its setter are one binding; keep the getter's type.
    if (!out.has(id) || type) out.set(id, { id, cls, name, method, type });
  };
  let cls = null;
  for (const line of dts.split('\n')) {
    let m;
    if ((m = line.match(/^export function ([A-Za-z_$][\w$]*)\s*[(<]/))) {
      add(null, m[1], true, returnType(line));
    } else if ((m = line.match(/^export class ([A-Za-z_$][\w$]*)/))) {
      cls = m[1];
    } else if (line.startsWith('}')) {
      cls = null;
    } else if (cls) {
      // Class members are indented by exactly four spaces; doc comment lines start with ` *`.
      if ((m = line.match(/^ {4}(?:static )?(get |set )?([A-Za-z_$][\w$]*)\s*[(<]/))) {
        add(cls, m[2], !m[1], m[1] === 'set ' ? '' : returnType(line));
      } else if ((m = line.match(/^ {4}(?:readonly )?([A-Za-z_$][\w$]*)\??:(.*);/))) {
        add(cls, m[1], false, m[2].trim());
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

/** A type the checker can't tell: the receiver is matched by naming its class (step 3). */
const UNKNOWN = null;
/** A known type that is no exported class, such as `string` or `JsValue`. */
const OTHER = '#other';
/** Rust methods that return their receiver's type, as far as a member access is concerned. */
const SAME_TYPE = new Set(['unwrap', 'expect', 'clone', 'as_ref', 'as_mut', 'to_owned', 'borrow', 'unwrap_or_else']);
const NOT_VARIABLES = new Set(['self', 'Self', 'super', 'crate', 'this', 'None', 'Some', 'Ok', 'Err', 'true', 'false']);

/**
 * The model of the exported API that receiver types are read from: the class names, each class's
 * members and the free functions, by JS name and by snake_case name.
 */
export function apiModel(bindings) {
  const classes = new Set(bindings.filter((b) => b.cls).map((b) => b.cls));
  const members = new Map();
  const functions = new Map();
  for (const b of bindings) {
    const map = b.cls ? (members.get(b.cls) ?? members.set(b.cls, new Map()).get(b.cls)) : functions;
    map.set(b.name, b);
    map.set(snakeCase(b.name), b);
  }
  return { classes, members, functions };
}

/** The type a .d.ts type string names: a class (`C`, `C | undefined`, `Promise<C>`) or `OTHER`. */
function typeOf(api, written) {
  if (!written) return UNKNOWN;
  const inner = written.replace(/^Promise<(.*)>$/, '$1');
  const parts = inner.split('|').map((t) => t.trim()).filter((t) => t !== 'undefined' && t !== 'null');
  return parts.length === 1 && api.classes.has(parts[0]) ? parts[0] : OTHER;
}

/** The type a Rust type annotation names: `&mut C`, `Option<C>` or `Result<C, E>` is `C`. */
function annotationType(api, written) {
  const t = written.replace(/&\s*('\w+\s+)?(mut\s+)?/g, '').trim();
  const m = t.match(/^(?:Option|Result)\s*<\s*([A-Za-z_]\w*)/) ?? t.match(/^([A-Za-z_]\w*)/);
  return m && api.classes.has(m[1]) && !/^Vec\b/.test(t) ? m[1] : OTHER;
}

/** The index just past the bracket that closes the one at `text[i]`, or -1. */
function closeOf(text, i) {
  let depth = 0;
  for (let j = i; j < text.length; j++) {
    if ('([{'.includes(text[j])) depth++;
    else if (')]}'.includes(text[j]) && --depth === 0) return j + 1;
  }
  return -1;
}

/**
 * The type of the expression `expr` (stripped source), given the types of the unit's variables:
 * a set of types, or `UNKNOWN`. It reads only a chain: a variable, a class (`C::f(...)`,
 * `C.f(...)`, `new C(...)`, `new dart.C(...)`) or a free function call, then `.m(...)`, `.f`,
 * `?` and the `SAME_TYPE` methods. Anything else, such as an operator or a block, is `UNKNOWN`.
 */
function exprType(api, vars, expr) {
  let rest = expr.trim().replace(/^(?:&\s*(?:mut\s+)?|\*|await\s+)+/, '');
  let types = UNKNOWN;
  const lead = rest.match(/^(new\s+)?([A-Za-z_$][\w$]*)/);
  if (!lead) return UNKNOWN;
  rest = rest.slice(lead[0].length);
  let name = lead[2];
  // `dart.Gadget`: the package namespace, then a class.
  const ns = rest.match(/^\s*\.\s*([A-Za-z_$][\w$]*)/);
  if (!api.classes.has(name) && (vars.get(name) ?? UNKNOWN) === UNKNOWN && ns && api.classes.has(ns[1])) {
    name = ns[1];
    rest = rest.slice(ns[0].length);
  }
  const call = () => {
    const m = rest.match(/^\s*(?:::\s*<[^>]*>\s*)?\(/);
    if (!m) return false;
    const end = closeOf(rest, m[0].length - 1);
    if (end < 0) return false;
    rest = rest.slice(end);
    return true;
  };
  if (lead[1]) {
    if (!api.classes.has(name) || !call()) return UNKNOWN;
    types = new Set([name]);
  } else if (api.classes.has(name)) {
    // The class itself, the receiver of a static access (`C::m`, `C.m`).
    if (rest.trim() === '') return new Set([name]);
    const m = rest.match(/^\s*(?:::|\.)\s*([A-Za-z_$][\w$]*)/);
    if (!m) return UNKNOWN;
    rest = rest.slice(m[0].length);
    const member = api.members.get(name)?.get(m[1]);
    const type = m[1] === 'new' ? name : member ? typeOf(api, member.type) : UNKNOWN;
    if (type === UNKNOWN) return UNKNOWN;
    call();
    types = new Set([type]);
  } else if (vars.has(name)) {
    types = vars.get(name);
  } else if (api.functions.has(name) && call()) {
    const type = typeOf(api, api.functions.get(name).type);
    if (type === UNKNOWN) return UNKNOWN;
    types = new Set([type]);
  } else {
    return UNKNOWN;
  }
  for (;;) {
    rest = rest.replace(/^\s+/, '');
    if (rest === '') return types;
    if (types === UNKNOWN) return UNKNOWN;
    if (rest[0] === '?') {
      rest = rest.slice(1);
      continue;
    }
    const m = rest.match(/^\.\s*([A-Za-z_$][\w$]*)/);
    if (!m || m[0].startsWith('..')) return UNKNOWN;
    rest = rest.slice(m[0].length);
    call();
    if (SAME_TYPE.has(m[1])) continue;
    if (types.size !== 1) return UNKNOWN;
    const [type] = types;
    const member = type === OTHER ? undefined : api.members.get(type)?.get(m[1]);
    if (!member) return UNKNOWN;
    const next = typeOf(api, member.type);
    if (next === UNKNOWN) return UNKNOWN;
    types = new Set([next]);
  }
}

/**
 * The expression a member access at `dot` (the `.` or the first `:` of `::`) is made on: the chain
 * back to its first word (`a.b(x)?.c`), or `null` if it doesn't start with a word (a block, an
 * operator).
 */
function receiverAt(text, dot) {
  let i = dot;
  for (;;) {
    while (i > 0 && /\s/.test(text[i - 1])) i--;
    const c = text[i - 1];
    if (c === '?') {
      i--;
    } else if (c === ')' || c === ']') {
      let depth = 0;
      let j = i - 1;
      for (; j >= 0; j--) {
        if (text[j] === ')' || text[j] === ']') depth++;
        else if ((text[j] === '(' || text[j] === '[') && --depth === 0) break;
      }
      if (j < 0) return null;
      i = j;
      let k = i;
      while (k > 0 && /\s/.test(text[k - 1])) k--;
      if (!/[\w$>]/.test(text[k - 1] ?? '')) return text.slice(i, dot); // `(expr).m`
    } else if (/[\w$]/.test(c ?? '')) {
      while (i > 0 && /[\w$]/.test(text[i - 1])) i--;
      let k = i;
      while (k > 0 && /\s/.test(text[k - 1])) k--;
      if (text[k - 1] === '.' && text[k - 2] !== '.') i = k - 1;
      else if (text[k - 1] === ':' && text[k - 2] === ':') i = k - 2;
      else {
        // `new C(...)`, `new dart.C(...)`
        const before = text.slice(Math.max(0, k - 4), k);
        return before === 'new ' ? text.slice(k - 4, dot) : text.slice(i, dot);
      }
    } else {
      return null;
    }
  }
}

/** The end of the statement or expression that starts at `from`: a `;`, or a JS line end, at depth 0. */
function statementEnd(text, from, js) {
  let depth = 0;
  for (let j = from; j < text.length; j++) {
    const c = text[j];
    if ('([{'.includes(c)) depth++;
    else if (')]}'.includes(c)) {
      if (--depth < 0) return j;
    } else if (depth === 0 && (c === ';' || (js && c === '\n' && !/^\s*\./.test(text.slice(j + 1))))) return j;
  }
  return text.length;
}

/**
 * The types of the variables of stripped `text`: a map from name to a set of types, each a class
 * name or `OTHER`, or to `UNKNOWN` if any binding of the name has a type the checker can't tell.
 * Rust: `let x: T`, a parameter `x: T` (`T` capitalised), `let x = expr`; a `for`, closure or
 * `Some(x)`-style pattern binds `UNKNOWN`. JS: `const|let|var x = expr`; a function or arrow
 * parameter, a `for` variable or a destructured name binds `UNKNOWN`. Names never bound are not in
 * the map, and are `UNKNOWN` too.
 */
function variableTypes(api, text, js) {
  const vars = new Map();
  const bind = (name, type) => {
    if (NOT_VARIABLES.has(name)) return;
    const prev = vars.has(name) ? vars.get(name) : new Set();
    if (prev === UNKNOWN || type === UNKNOWN) vars.set(name, UNKNOWN);
    else vars.set(name, new Set([...prev, ...type]));
  };
  const unknown = (pattern) => {
    for (const m of pattern.matchAll(/[A-Za-z_$][\w$]*/g)) {
      if (/^[a-z_$]/.test(m[0])) bind(m[0], UNKNOWN);
    }
  };
  const lets = [];
  if (js) {
    for (const m of text.matchAll(/\b(?:const|let|var)\s+([A-Za-z_$][\w$]*)\s*=(?!=)/g)) lets.push(m);
    for (const m of text.matchAll(/\b(?:const|let|var)\s*([{[][^=]*)=/g)) unknown(m[1]);
    for (const m of text.matchAll(/\bfunction\b[^(]*\(([^)]*)\)/g)) unknown(m[1]);
    for (const m of text.matchAll(/\(([^()]*)\)\s*=>/g)) unknown(m[1]);
    for (const m of text.matchAll(/([A-Za-z_$][\w$]*)\s*=>/g)) unknown(m[1]);
    for (const m of text.matchAll(/\bfor\s*\(\s*(?:const|let|var)\s+([^;=]*?)\s+(?:of|in)\b/g)) unknown(m[1]);
    for (const m of text.matchAll(/\bcatch\s*\(([^)]*)\)/g)) unknown(m[1]);
  } else {
    for (const m of text.matchAll(/\blet\s+(?:mut\s+)?([a-z_]\w*)\s*:\s*([^=;]+?)\s*[=;]/g)) {
      bind(m[1], new Set([annotationType(api, m[2])]));
    }
    for (const m of text.matchAll(/\blet\s+(?:mut\s+)?([a-z_]\w*)\s*=(?!=)/g)) lets.push(m);
    for (const m of text.matchAll(/\blet\s+([^=;]*?[(\[{,][^=;]*?)\s*=/g)) unknown(m[1]);
    for (const m of text.matchAll(/([a-z_]\w*)\s*:\s*&?\s*(?:'\w+\s+)?(?:mut\s+)?([A-Z]\w*(?:\s*<[^<>]*>)?)\s*(?=[,)|])/g)) {
      if (!NOT_VARIABLES.has(m[2])) bind(m[1], new Set([annotationType(api, m[2])]));
    }
    for (const m of text.matchAll(/\bfor\s+([^;{]*?)\s+in\b/g)) unknown(m[1]);
    for (const m of text.matchAll(/\|([^|]*)\|/g)) unknown(m[1].replace(/:[^,]*/g, ''));
    for (const m of text.matchAll(/\b(?:Some|Ok|Err)\s*\(([^()]*)\)/g)) unknown(m[1]);
  }
  for (const m of lets) {
    const from = m.index + m[0].length;
    const type = exprType(api, vars, text.slice(from, statementEnd(text, from, js)));
    bind(m[1], type);
  }
  return vars;
}

/**
 * The corpus unit of stripped `text`: `tokens`, its identifier-shaped words; `accesses`, the
 * member accesses (a word right after a `.` or `::`, whitespace allowed between, but not after a
 * `..` range or a `...` spread), each `{ name, called, types }`, `called` if a `(` follows (or the
 * access is a Rust path, `C::m`, which may be passed as a function) and `types` the receiver's
 * type (a set, or `UNKNOWN`); `called`, the words followed by `(` that are not a definition
 * (`fn f(`, `function f(`); and `js`, whether it is a .mjs file.
 */
function unit(api, label, text, js = false) {
  // Rust variables are typed per `fn` (the innermost one around an access), as tests reuse names
  // such as `leg` for values of different classes; JS variables per file.
  const scopes = [{ from: 0, to: text.length, vars: variableTypes(api, text, js) }];
  if (!js) {
    for (const m of text.matchAll(/\bfn\s+[A-Za-z_]\w*[^{;]*\{/g)) {
      const open = m.index + m[0].length - 1;
      const to = closeOf(text, open);
      if (to > 0) scopes.push({ from: m.index, to, vars: variableTypes(api, text.slice(m.index, to), js) });
    }
  }
  const varsAt = (i) =>
    scopes.filter((sc) => sc.from <= i && i < sc.to).reduce((a, b) => (b.to - b.from < a.to - a.from ? b : a)).vars;
  const accesses = [];
  for (const m of text.matchAll(/(?:(?<!\.)\.|::)\s*([A-Za-z_$][\w$]*)(\s*(?:::\s*<[^>]*>\s*)?\()?/g)) {
    const receiver = receiverAt(text, m.index);
    const path = m[0].startsWith('::');
    const types = receiver === null ? UNKNOWN : exprType(api, varsAt(m.index), receiver);
    accesses.push({ name: m[1], called: Boolean(m[2]) || path, types });
  }
  const called = new Set();
  for (const m of text.matchAll(/(\bfn\s+|\bfunction\s+)?([A-Za-z_$][\w$]*)\s*\(/g)) {
    if (!m[1]) called.add(m[2]);
  }
  return { label, tokens: new Set(text.match(IDENT) ?? []), accesses, called, js };
}

/** The corpus under `root`, read with the `api` model: a list of `unit`s, one per counted file or test item. */
export function corpus(root, api) {
  const units = [];
  const rel = (f) => path.relative(root, f);
  for (const f of walk(path.join(root, 'tests'), '.rs')) {
    units.push(unit(api, rel(f), stripRust(readFileSync(f, 'utf8'))));
  }
  for (const f of walk(path.join(root, 'src'), '.rs')) {
    testItems(stripRust(readFileSync(f, 'utf8'))).forEach((item, k) => {
      units.push(unit(api, `${rel(f)} #[cfg(test)] item ${k + 1}`, item));
    });
  }
  const isWasm = (u) => u.tokens.has('wasm_bindgen_test');
  const rust = units.filter(isWasm);
  const skipSelf = (entry) => entry.name.startsWith('check-binding-coverage');
  const mjs = walk(path.join(root, 'scripts'), '.mjs', skipSelf).map((f) =>
    unit(api, rel(f), stripJs(readFileSync(f, 'utf8')), true),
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
  const named = (name) => name === binding.name || name === snake;
  if (binding.cls === null) {
    return units.some((u) => u.called.has(binding.name) || u.called.has(snake) || (u.js && u.accesses.some((a) => named(a.name))));
  }
  return units.some((u) =>
    u.accesses.some(
      (a) =>
        named(a.name) &&
        (a.called || !binding.method) &&
        (a.types === UNKNOWN ? u.tokens.has(binding.cls) : a.types.has(binding.cls)),
    ),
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
  const units = corpus(root, apiModel(bindings));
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
