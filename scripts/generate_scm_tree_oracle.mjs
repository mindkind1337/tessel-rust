// node scripts/generate_scm_tree_oracle.mjs <pinned Vue checkout>
import fs from 'node:fs';
import path from 'node:path';
import crypto from 'node:crypto';
import { execFileSync } from 'node:child_process';
const root = process.argv[2];
if (!root) throw new Error('Pass the pinned Vue checkout');
const source = fs.readFileSync(path.join(root, 'src/shared/sourceControlTree.js'), 'utf8');
const reference = '36f02babd0c4b948ec04caf279cc704101472418';
const git = args => execFileSync('git', ['-C', root, ...args], { encoding: 'utf8' });
if (git(['rev-parse', 'HEAD']).trim() !== reference) throw new Error('Wrong reference checkout');
const original = git(['show', reference + ':src/shared/sourceControlTree.js']);
if (source.replace(/\r\n/g, '\n') !== original.replace(/\r\n/g, '\n')) throw new Error('Reference source has local changes');
const module = await import('data:text/javascript;base64,' + Buffer.from(source.replace(/^import .*from '.\/sourceControl'\r?\n/m, '')).toString('base64'));
const cases = [
  { paths: ['root10.rs', 'root2.rs', 'src/a/b/file10.rs', 'src/a/b/file2.rs', 'docs/help.md'], collapsed: [] },
  { paths: ['z.rs', 'Écho.rs', 'echo.rs', 'Echo.rs', 'écho.rs', 'file02.rs', 'file2.rs', 'file002.rs', '_under.rs', '🌙.rs', '\ue000.rs'], collapsed: [] },
  { paths: ['src/a/b/file10.rs', 'src/a/b/file2.rs', 'docs/help.md'], collapsed: ['dir::branch::src/a/b'] },
];
for (const sample of cases) {
  const entries = sample.paths.map(p => ({ path: p, area: 'branch' }));
  const tree = module.namespaceSourceControlTreeDirectoryKeys(module.compactSourceControlTree(module.buildSourceControlTree('branch', entries)), 'branch');
  sample.tree = module.flattenSourceControlTree(tree, new Set(sample.collapsed)).map(row => ({ type: row.type, name: row.name, path: row.path, depth: row.depth, count: row.fileCount ?? null }));
  sample.list = [...entries].sort(module.compareGitStatusEntries).map(e => e.path);
}
const result = { runtime: { node: process.version, icu: process.versions.icu }, reference, sha256: crypto.createHash('sha256').update(source).digest('hex'), cases };
fs.writeFileSync('tests/fixtures/vue_scm_tree.json', JSON.stringify(result, null, 2) + '\n');
