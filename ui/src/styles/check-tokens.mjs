// Finds raw values that should be tokens. Run: node check-tokens.mjs src
// Skip one line with the comment: token-ok: <why>
import { readdirSync, readFileSync } from 'node:fs';
import { join, basename } from 'node:path';

const root = process.argv[2] ?? 'src';
const IGNORE = new Set(['tokens.css', 'tokens.json']);
const tokens = new Set(
  readFileSync(new URL('./tokens.css', import.meta.url), 'utf8').match(/--[\w-]+(?=:)/g),
);
const RULES = [
  ['raw colour', /#[0-9a-f]{3,8}\b|\b(?:rgba?|hsla?|oklch)\(/i],
  ['raw corner', /border-radius:[^;]*\d(?:px|rem)|borderRadius:\s*['"]?\d/],
  ['raw text size', /font-size:\s*[\d.]|fontSize:\s*['"]?\d|font:[^;]*\d(?:px|rem)/],
  ['raw duration', /(?:transition|animation)[^;]*\b[\d.]+m?s\b/],
];
let found = 0;

for (const entry of readdirSync(root, { recursive: true, withFileTypes: true })) {
  if (!entry.isFile() || !/\.(css|tsx?|jsx?)$/.test(entry.name) || IGNORE.has(basename(entry.name))) continue;
  const file = join(entry.parentPath, entry.name);
  readFileSync(file, 'utf8').split('\n').forEach((line, i) => {
    if (line.includes('token-ok:')) return;
    const problems = RULES.filter(([, re]) => re.test(line)).map(([name]) => name);
    for (const [, name] of line.matchAll(/var\((--(?:color|space|radius|size|text|font|shadow|duration|tracking|brand)-[\w-]+)/g)) {
      if (!tokens.has(name)) problems.push(`unknown token ${name}`);
    }
    for (const problem of problems) {
      found += 1;
      console.log(`${file}:${i + 1}  ${problem}  ${line.trim().slice(0, 90)}`);
    }
  });
}
console.log(found ? `${found} to fix` : 'No raw values.');
process.exit(found ? 1 : 0);
