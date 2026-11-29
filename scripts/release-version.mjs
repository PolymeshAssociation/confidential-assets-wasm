// The release version rules, shared by scripts/bump-version.mjs (npm run release:prepare) and the
// release workflow's verify job (scripts/check-tag.mjs, scripts/changelog-section.mjs), so that a
// version the bump accepts is exactly a tag the release accepts. See "Release flow" in
// docs/RELEASE_HARNESS_REVIEW.md.

/**
 * A release tag: `vX.Y.Z` (stable, npm dist-tag `latest`) or `vX.Y.Z-beta.N` (dist-tag `beta`),
 * with no leading zeros. Anything else, such as `-rc.1` or `-beta1`, is refused.
 */
export const TAG_RE = /^v(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(-beta\.(0|[1-9]\d*))?$/;

/**
 * `{ version, distTag, prerelease }` for a release tag such as `v1.0.0-beta.1`, or null if the tag
 * doesn't match TAG_RE. The dist-tag comes from the match: `beta` if the `-beta.N` group matched,
 * `latest` otherwise.
 */
export function parseTag(tag) {
  const m = TAG_RE.exec(tag);
  if (!m) return null;
  const prerelease = m[4] !== undefined;
  return { version: tag.slice(1), distTag: prerelease ? 'beta' : 'latest', prerelease };
}

/** As parseTag, for a version without the `v`, such as `1.0.0-beta.1`. */
export function parseVersion(version) {
  return parseTag(`v${version}`);
}

const escapeRegExp = (s) => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');

/**
 * The CHANGELOG.md section for `version`: from its `## [<version>]` heading to the next `## [`
 * heading or the end of the file, with trailing blank lines removed. Null if there is none.
 */
export function changelogSection(text, version) {
  const start = new RegExp(`^## \\[${escapeRegExp(version)}\\]`, 'm').exec(text);
  if (!start) return null;
  const after = text.slice(start.index);
  const next = /^## \[/m.exec(after.slice(1));
  const section = next ? after.slice(0, next.index + 1) : after;
  return section.replace(/\s+$/, '') + '\n';
}

/** The `version` of Cargo.toml's `[package]` table, or null. */
export function cargoTomlVersion(toml) {
  const table = toml.split(/^\[/m).find((t) => t.startsWith('package]'));
  return table?.match(/^version\s*=\s*"([^"]+)"/m)?.[1] ?? null;
}
