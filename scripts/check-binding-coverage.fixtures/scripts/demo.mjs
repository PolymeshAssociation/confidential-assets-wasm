// helperOnlyInComment() is only named in comments and strings.
const dart = require('./pkg');

/* helperOnlyInComment(); widget.toBytes(); */
const g = new dart.Gadget();
g.render();
const label = `rendered ${g.constructor.name} with \`toBytes\` ${'x'.repeat(2)}`;
const re = /fromBytes"|'/g;
console.log(label, re, 'Widget.toBytes()', "helperOnlyInComment");

// An object key and a spread: neither calls `version()` nor reads `Widget.end`.
const end = [1, 2];
const file = { version: 1, parts: [...end], widget: new dart.Widget() };
const ping = dart.ping;
console.log(file, ping);

// `w` is a Widget: `w.rotate()` doesn't cover Gadget.rotate, and reading `w.flip` doesn't call it.
const w = new dart.Widget();
w.rotate();
const flip = w.flip;
console.log(flip);
