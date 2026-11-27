// helperOnlyInComment() is only named in comments and strings.
const dart = require('./pkg');

/* helperOnlyInComment(); widget.toBytes(); */
const g = new dart.Gadget();
g.render();
const label = `rendered ${g.constructor.name} with \`toBytes\` ${'x'.repeat(2)}`;
const re = /fromBytes"|'/g;
console.log(label, re, 'Widget.toBytes()', "helperOnlyInComment");
