// Generate oracle data from the pinned Vue checkout, never from the Rust port.
import { readFileSync, writeFileSync } from 'node:fs';
const source = readFileSync(process.argv[2], 'utf8');
const ref = await import(`data:text/javascript;base64,${Buffer.from(source).toString('base64')}`);
const oid = n => n.toString(16).padStart(40, '0');
const item = (n, parents = []) => ({ id: oid(n), parentIds: parents.map(oid), references: [], subject: `Commit ${n}`, author: 'Fixture', message: 'Synthetic', timestamp: 0 });
const reference = (n, name, category = 'branches') => ({ id: `refs/${category === 'tags' ? 'tags' : category === 'remote branches' ? 'remotes' : 'heads'}/${name}`, name, category, revision: oid(n) });
function ops(d) {
  const tokens = d.split(/\s+/); let x = 0, y = 0; const out = [];
  while (tokens.length) {
    const op = tokens.shift();
    if (op === 'M' || op === 'L') { x = +tokens.shift(); y = +tokens.shift(); out.push({ op: op === 'M' ? 'move' : 'line', x, y }); }
    else if (op === 'H') { x = +tokens.shift(); out.push({ op: 'line', x, y }); }
    else if (op === 'V') { y = +tokens.shift(); out.push({ op: 'line', x, y }); }
    else if (op === 'A') { const radius = +tokens.shift(); const ry = +tokens.shift(); const rotation = +tokens.shift(), large = +tokens.shift(), sweep = +tokens.shift(); if (ry !== radius || rotation || large || ![0,1].includes(sweep)) throw Error('unsupported oracle arc'); x = +tokens.shift(); y = +tokens.shift(); out.push({ op: 'arc', radius, x, y, clockwise: sweep === 1 }); }
    else throw Error(`Unknown SVG op ${op}`);
  }
  return out;
}
const cases = [];
function add(name, items, special = {}) {
  const page = { items, limit: 50, hasMore: false, ...special };
  const models = ref.buildGitHistoryViewModels(items, ref.buildDefaultGitHistoryColorMap(page), page.currentRef, page.remoteRef, page.baseRef);
  const rows = models.map(vm => {
    const g = ref.gitHistoryGraphGeometry(vm);
    return { input: vm.inputSwimlanes, output: vm.outputSwimlanes, head: vm.kind === 'HEAD', geometry: { width:g.width, height:g.height, cx:g.cx, cy:g.cy, color:g.circleColor, merge:g.isMerge, paths:g.paths.map(p => ({color:p.color,ops:ops(p.d)})) } };
  });
  cases.push({ name, page, rows });
}
add('empty', []);
add('linear', [item(3,[2]),item(2,[1]),item(1)]);
add('diamond', [item(4,[3,2]),item(3,[1]),item(2,[1]),item(1)]);
add('nested-merges', [item(8,[7,6]),item(7,[5,4]),item(6,[4,3]),item(5,[2]),item(4,[2]),item(3,[1]),item(2,[1]),item(1)]);
add('octopus-wide', [item(20,Array.from({length:12},(_,i)=>19-i)),...Array.from({length:12},(_,i)=>item(19-i,[1])),item(1)]);
add('truncated-page', [item(8,[7,6]),item(7,[5,4])]);
add('independent-root', [item(4,[2,3]),item(2),item(3)]);
const tagged = [item(4,[3,2]),item(3,[1]),item(2,[1]),item(1)];
const current = reference(4,'main'), remote = reference(2,'origin/main','remote branches'), base = reference(3,'origin/base','remote branches');
tagged[0].references=[current];tagged[1].references=[base];tagged[2].references=[reference(2,'v1','tags'),remote];
add('reference-colors',tagged,{currentRef:current,remoteRef:remote,baseRef:base});
add('overlapping-color-map',tagged,{currentRef:current,remoteRef:current,baseRef:current});
add('detached', [item(2,[1]),item(1)], {currentRef:{id:oid(2),name:oid(2).slice(0,7),revision:oid(2),category:'commits'}});
writeFileSync(process.argv[3], JSON.stringify({reference:'36f02babd0c4b948ec04caf279cc704101472418',cases},null,2)+'\n');
