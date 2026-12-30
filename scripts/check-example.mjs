// Check the output of "blodbok build example" using only Node's standard library.
import assert from 'node:assert/strict';
import {readFileSync, readdirSync} from 'node:fs';
import {join} from 'node:path';

const root = process.argv[2] || 'example/dist';
const read = file => readFileSync(join(root, file), 'utf8');
for (const file of ['index.html', '404.html', 'assets/blodbok.css', 'assets/blodbok.js']) {
  assert(read(file).trim(), 'Empty output: ' + file);
}
const diagrams = readdirSync(join(root, 'assets')).filter(name => /^diagram-\d+\.svg$/.test(name));
assert(diagrams.length, 'The example must include a rendered Mermaid diagram');
for (const name of diagrams) assert.match(read('assets/' + name), /<svg\b/);

const rows = JSON.parse(read('assets/search.json'));
assert(Array.isArray(rows) && rows.length, 'Empty search index');
const pages = new Map();
for (const [url, title] of rows) {
  assert(title.trim(), 'Missing page title for ' + url);
  const [route, anchor] = url.split('#');
  assert.match(route, /^(?:[\w-]+\/)*$/);
  if (!pages.has(route)) pages.set(route, read(route + 'index.html'));
  const html = pages.get(route);
  assert.match(html, /<h1\b/);
  if (anchor) assert(html.includes('id="' + anchor + '"'), 'Missing search target: ' + url);
}
assert(pages.has(''), 'Home page missing from search');
console.log('Checked', pages.size, 'pages,', rows.length, 'search results and', diagrams.length, 'diagrams');
