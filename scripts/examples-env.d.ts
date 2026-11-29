// The Node.js globals the examples use, so `npm run examples:check` needs no @types/node.
// `console` comes from the DOM library, which the browser example (examples/web/basic-keys.js) needs.
declare const process: { exit(code?: number): never };
declare const global: typeof globalThis;
declare module 'ws';
