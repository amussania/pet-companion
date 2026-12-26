#!/usr/bin/env node
// Turns docs/copy/strings.<lang>.json into Android string resources, so no text is ever written
// in Kotlin (CLAUDE.md section 6). Runs with plain Node, no dependencies.
//
//   node tools/gen-android-strings.js           writes apps/android/app/src/main/res/values*/strings.xml
//   node tools/gen-android-strings.js --check   exits 1 if a file is out of date, or if Kotlin or the
//                                               manifest uses a string that has no copy
//
// A key like "app.age.title" becomes R.string.app_age_title. Placeholders such as {pet_name}
// stay as they are; the app fills them in.

const fs = require('fs');
const path = require('path');

const ROOT = path.join(__dirname, '..');
const COPY = path.join(ROOT, 'docs', 'copy');
const APP = path.join(ROOT, 'apps', 'android', 'app', 'src');
const RES = path.join(APP, 'main', 'res');
// Backend-only text the app never shows from its own resources.
const SKIP = [/^_/, /^dev\./, /^account\.export\./, /^nudge\./, /^error\.(queue_empty|not_claimed|no_fix_uploaded|forbidden)$/, /^studio\.likeness\./, /^(error\.)?family[._]/];

const resName = (key) => key.replace(/[^a-z0-9_]/g, '_');

function xmlText(s) {
  let t = s.replace(/\\/g, '\\\\').replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;')
    .replace(/'/g, "\\'").replace(/"/g, '\\"').replace(/\n/g, '\\n');
  if (/^[@?]/.test(t)) t = '\\' + t;
  return t;
}

function render(lang, strings) {
  const seen = new Map();
  const rows = [];
  for (const [key, value] of Object.entries(strings)) {
    if (SKIP.some((re) => re.test(key))) continue;
    if (typeof value !== 'string') throw new Error(`${lang}: ${key} is not a string`);
    const name = resName(key);
    if (seen.has(name)) throw new Error(`${lang}: ${key} and ${seen.get(name)} both become ${name}`);
    seen.set(name, key);
    rows.push(`    <string name="${name}" formatted="false">${xmlText(value)}</string>`);
  }
  const xml = '<?xml version="1.0" encoding="utf-8"?>\n'
    + `<!-- Generated from docs/copy/strings.${lang}.json by tools/gen-android-strings.js. Do not edit. -->\n`
    + `<resources>\n${rows.join('\n')}\n</resources>\n`;
  return { xml, names: new Set(seen.keys()) };
}

function sources(dir, out = []) {
  if (!fs.existsSync(dir)) return out;
  for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
    const p = path.join(dir, e.name);
    if (e.isDirectory()) sources(p, out);
    else if (/\.(kt|xml)$/.test(e.name) && e.name !== 'strings.xml') out.push(p);
  }
  return out;
}

const check = process.argv.includes('--check');
const problems = [];
let english = new Set();
for (const file of fs.readdirSync(COPY).sort()) {
  const m = file.match(/^strings\.([a-z]{2})\.json$/);
  if (!m) continue;
  const { xml, names } = render(m[1], JSON.parse(fs.readFileSync(path.join(COPY, file), 'utf8')));
  if (m[1] === 'en') english = names;
  const target = path.join(RES, m[1] === 'en' ? 'values' : `values-${m[1]}`, 'strings.xml');
  if (check) {
    const now = fs.existsSync(target) ? fs.readFileSync(target, 'utf8').replace(/\r\n/g, '\n') : '';
    if (now !== xml) problems.push(`${path.relative(ROOT, target)} is out of date: run node tools/gen-android-strings.js`);
  } else {
    fs.mkdirSync(path.dirname(target), { recursive: true });
    fs.writeFileSync(target, xml);
    console.log(`wrote ${path.relative(ROOT, target)} (${names.size} strings)`);
  }
}
if (check) {
  for (const p of sources(APP)) {
    const text = fs.readFileSync(p, 'utf8');
    for (const m of text.matchAll(/(?:R\.string\.|@string\/)([A-Za-z0-9_]+)/g)) {
      if (!english.has(m[1])) problems.push(`${path.relative(ROOT, p)} uses ${m[1]}, which has no copy in docs/copy`);
    }
  }
}
if (problems.length) {
  console.error(problems.join('\n'));
  process.exit(1);
}
if (check) console.log('android strings are up to date and every string used has copy');
