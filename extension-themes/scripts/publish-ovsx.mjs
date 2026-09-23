// Uploads the packaged .vsix to Open VSX.
//
// `ovsx publish` with no file packages the extension itself, and that misses
// the --baseImagesUrl this extension needs (its README lives in a folder of
// the repo, so relative image links have to be rewritten against that folder).
// Packaging through `npm run package` and handing the finished file over keeps
// both registries showing the same listing.
import { execFileSync } from 'node:child_process';
import { readdirSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const token = process.env.OVSX_PAT;

if (!token) {
  console.error('OVSX_PAT is not set. Generate a token at https://open-vsx.org/user-settings/tokens');
  process.exit(1);
}

const packages = readdirSync(root).filter((name) => name.endsWith('.vsix'));
if (packages.length !== 1) {
  console.error(
    packages.length === 0
      ? 'No .vsix here yet — run `npm run package` first.'
      : `Several .vsix files here (${packages.join(', ')}); leave only the one to publish.`,
  );
  process.exit(1);
}

console.log(`Uploading ${packages[0]} to Open VSX...`);
execFileSync('npx', ['ovsx', 'publish', packages[0], '-p', token], { cwd: root, stdio: 'inherit', shell: true });
