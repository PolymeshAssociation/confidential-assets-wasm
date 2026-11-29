// Commit message rules, checked in CI only (.github/workflows/commitlint.yml): there is no
// commit-msg hook, since one would stop the rebase that re-signs a branch before it is pushed.
//
// Conventional Commits (git-cliff builds CHANGELOG.md from them), relaxed where the rule adds
// nothing for this repository:
//   - subject-case: subjects may start with a code identifier (`fix(keys): AccountKeys ...`);
//   - body-max-line-length: bodies hold URLs, paths and command lines;
//   - scope-enum: a warning, so a scope outside the list is reported but doesn't fail the check.
//
// Only merge commits are skipped. commitlint's default ignores also skip `fixup!`, `squash!`,
// `Revert`, `Automatic merge` and similar messages; with `defaultIgnores: false`, a `fixup!` or
// `squash!` commit left on a branch fails instead of reaching the changelog.
//
// Run it locally as CI does with `scripts/lint-commits.sh <base> HEAD`.

module.exports = {
    extends: ['@commitlint/config-conventional'],
    defaultIgnores: false,
    // This repository's merge commits (`Merge feat/a into feat/b`) and git's default forms
    // (`Merge branch 'x' [into y]`, `Merge remote-tracking branch ...`, `Merge tag ...`,
    // `Merge pull request #n ...`), on the subject line only.
    ignores: [
        (message) =>
            /^Merge (\S+ into \S+|(branch|remote-tracking branch|tag) '[^']+'( into \S+)?|pull request #\d+ from \S+)$/.test(
                message.split('\n')[0],
            ),
    ],
    rules: {
        'subject-case': [0],
        'body-max-line-length': [0],
        'scope-enum': [
            1,
            'always',
            ['core', 'codec', 'state', 'recovery', 'keys', 'settlement', 'client', 'ci', 'docs', 'release'],
        ],
    },
};
