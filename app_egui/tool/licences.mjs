// Collects the licence of everything that ends up in the app into
// rust/assets/licences.txt. Run it again after changing a dependency:
//   node tool/licences.mjs        (needs cargo on the PATH)
import { execFileSync } from 'node:child_process';
import { readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const rust = join(dirname(fileURLToPath(import.meta.url)), '..', 'rust');
const run = (...args) => execFileSync('cargo', args, { cwd: rust, encoding: 'utf8', maxBuffer: 1e8 });
const target = 'aarch64-linux-android';

// Only what is linked in, not build scripts, macros or tests.
const tree = run('tree', '--target', target, '-e', 'normal,no-proc-macro', '--prefix', 'none', '-f', '{p}');
const used = new Set(tree.split('\n').map((l) => l.split(' ').slice(0, 2).join(' ')).filter(Boolean));
const { packages } = JSON.parse(run('metadata', '--format-version', '1', '--filter-platform', target));

const plain = (file) => readFileSync(file, 'utf8').replace(/\r/g, '').replace(/^=== /gm, '--- ').trim();
const parts = [['Schibsted Grotesk', plain(join(rust, 'assets', 'OFL.txt'))]];
const missing = [];
// For packages that name the licence but leave its text out.
const mitText = `Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.`;
for (const p of packages) {
  if (p.name === 'backsight' || !used.has(`${p.name} v${p.version}`)) continue;
  const dir = dirname(p.manifest_path);
  const files = readdirSync(dir).filter((f) => /^(licen[sc]e|copying|notice|unlicense)/i.test(f) && !/\.(rs|toml)$/.test(f));
  // Where there is a choice, MIT is the shorter one to carry.
  const mit = files.filter((f) => /mit/i.test(f));
  const texts = (mit.length ? mit : files).map((f) => {
    try { return plain(join(dir, f)); } catch { return ''; }
  }).filter(Boolean);
  if (!texts.length && /MIT/.test(p.license ?? '')) texts.push(mitText);
  if (!texts.length) missing.push(p.name);
  const by = p.authors.length ? `\nBy ${p.authors.map((a) => a.replace(/ <.*/, '')).join(', ')}` : '';
  parts.push([`${p.name} ${p.version}`, [`Licence: ${p.license ?? 'see below'}${by}`, ...texts].join('\n\n')]);
}
parts.push(['Kotlin standard library', 'Licence: Apache-2.0\nCopyright JetBrains s.r.o. and contributors\n\nhttps://www.apache.org/licenses/LICENSE-2.0']);
parts.sort((a, b) => a[0].toLowerCase().localeCompare(b[0].toLowerCase()));
writeFileSync(join(rust, 'assets', 'licences.txt'), parts.map(([n, t]) => `=== ${n}\n${t}\n`).join('\n'));
console.log(`${parts.length} licences, ${missing.length} with the name of the licence only: ${missing.join(', ')}`);
