// The QUICKSTART TypeScript program, against the Node.js build (`./build.sh` writes pkg-node/).
// A published app imports from '@polymesh/dart-wasm' instead. The Node.js build loads the WASM
// module on import: there is no default export and no init() to await (that is the web build).
// `npm run examples:check` type-checks this file. To run it, from the repository root, either
// let Node.js 22.18 or later strip the types (it warns that the module type is unspecified):
//   node examples/node-example-typescript.ts
// or compile it to examples-ts-out/ (git-ignored, and outside examples/ so no compiled .js
// lands next to the checked examples; `../pkg-node` still resolves from there):
//   tsc --module commonjs --target es2022 --lib esnext,dom --outDir examples-ts-out examples/node-example-typescript.ts
//   node examples-ts-out/node-example-typescript.js
// The .d.ts uses Symbol.dispose: use the `esnext` lib, or install @types/node, which declares it.
import { AccountKeys, AccountPublicKeys, MasterSeed, generateMnemonic } from '../pkg-node/polymesh_dart_wasm.js';

function main(): void {
    // Generate keys
    const mnemonic: string = generateMnemonic();
    const seed: MasterSeed = MasterSeed.fromMnemonic(mnemonic);
    const keys: AccountKeys = seed.deriveAccountKeys(0);
    seed.clear();
    const pubKeys: AccountPublicKeys = keys.publicKeys();

    console.log('Mnemonic:', mnemonic);
    console.log('Account key:', pubKeys.accountPublicKey().toJson());
    console.log('Encryption key:', pubKeys.encryptionPublicKey().toJson());
}

main();
