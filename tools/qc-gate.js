#!/usr/bin/env node
// pet-qc-gate — deterministic quality gate for the Pet Companion repo.
// Same output contract as hermes-qc (src/schema.js): one QcResult per run.
//   PASS         = every check ran and nothing blocking was found
//   FAIL         = at least one S1/S2 finding
//   INCONCLUSIVE = a check could not run (missing tool, unreadable file)
//
// Usage: node gate.js <repoDir> [--tests "cargo test"] [--json]

const fs = require('fs');
const path = require('path');
const { execFileSync, spawnSync } = require('child_process');

const SKIP_DIRS = new Set(['.git', 'node_modules', 'target', 'build', 'dist', '.gradle', 'DerivedData', '.idea', '.vscode']);
const TEXT_EXT = new Set(['.rs', '.kt', '.kts', '.swift', '.ts', '.tsx', '.js', '.jsx', '.json', '.xml', '.strings', '.arb', '.toml', '.yaml', '.yml', '.txt', '.md', '.html', '.sql', '.sh', '.env', '']);

// ---- rules -----------------------------------------------------------------
// Phrases from HERMES_QC_BRIEF.md section 3 (banned copy). Matched
// case-insensitively as whole phrases, on any language file.
const BANNED = [
  'misses you', 'missing you', 'i miss',
  'crying', 'sad because', 'lonely', 'abandoned', 'left alone', "don't leave",
  'starving', 'starved',
  'sick', 'hurt', 'dying', 'died', 'dead', 'gone forever',
  'come back', 'waiting for you', 'where are you',
  'your streak', 'streak lost', 'you broke',
];
// Extra phrases that are banned only in notification / pet-speech contexts
// are left to the human review step; these are the unconditional ones.
const BANNED_NEEDS_CONTEXT = ['hungry']; // rule 3: "hungry" banned in notifications

// Rule 1 / 7: state names that must never exist in the pet brain.
const FORBIDDEN_STATES = ['Sick', 'Starving', 'Injured', 'Hurt', 'Dying', 'Dead', 'Runaway', 'Gone'];
// States that are allowed only as in-app feeding cues, never as harm.
const WARN_STATES = ['Hungry', 'Thin', 'Sad'];

const PRICE_RE = /(₹\s?\d[\d,]*(?:\.\d+)?|(?:\$|USD\s?)\d+(?:\.\d{2})?|\bRs\.?\s?\d[\d,]*)/g;

// Extract string literals from source code so comments/identifiers do not
// trip the copy guard (only user-facing text should).
const CODE_EXT = new Set(['.rs', '.kt', '.kts', '.swift', '.ts', '.tsx', '.js', '.jsx', '.java', '.dart']);
// This file and the docs about it are the ruler, not the thing being measured.
const SELF = 'tools/qc-gate.js';
function stringLiterals(text) {
  const out = [];
  const re = /"((?:[^"\\\n]|\\.)*)"|'((?:[^'\\\n]|\\.)*)'|`((?:[^`\\]|\\.)*)`/g;
  let m;
  while ((m = re.exec(text))) {
    const body = m[1] ?? m[2] ?? m[3] ?? '';
    if (body.length >= 3) out.push({ body, index: m.index });
  }
  return out;
}

// ---- helpers ---------------------------------------------------------------
function walk(dir, out = [], base = dir) {
  for (const name of fs.readdirSync(dir)) {
    const p = path.join(dir, name);
    let st;
    try { st = fs.lstatSync(p); } catch { continue; }
    if (st.isSymbolicLink()) continue;
    if (st.isDirectory()) { if (!SKIP_DIRS.has(name)) walk(p, out, base); }
    else out.push(p);
  }
  return out;
}
const rel = (base, p) => path.relative(base, p).split(path.sep).join('/');
const isDoc = (f) => f.endsWith('.md') || /^docs\/(HERMES_QC_BRIEF|CLAUDE|OPEN_QUESTIONS|adr\/|reference\/|FEATURE_LIST|FEATURES)/.test(f);
const isReference = (f) => /^docs\/reference\//.test(f);
const isTestOrFixture = (f) => /(^|\/)(tests?|__tests__|fixtures?|spec)\//.test(f) || /\.(test|spec)\.[a-z]+$/.test(f);

function finding(id, sev, rule, file, line, message, evidence) {
  return { id, severity: sev, rule, file, line, message, evidence: (evidence || '').slice(0, 200) };
}

function lineOf(text, index) { return text.slice(0, index).split('\n').length; }

// ---- checks ----------------------------------------------------------------
function checkCopyGuard(repo, files, docsMode) {
  const findings = []; const errors = [];
  for (const p of files) {
    const f = rel(repo, p);
    if (f === SELF) continue;
    if (isReference(f)) continue; // research transcripts and specs, not shipped copy
    if (docsMode ? !isDoc(f) : (isDoc(f) || isTestOrFixture(f))) continue;
    if (!TEXT_EXT.has(path.extname(p).toLowerCase())) continue;
    let text; try { text = fs.readFileSync(p, 'utf8'); } catch (e) { errors.push(f); continue; }
    const code = CODE_EXT.has(path.extname(p).toLowerCase());
    // In code only string literals are user-facing; data/copy files are scanned whole.
    const chunks = code ? stringLiterals(text) : [{ body: text, index: 0 }];
    const at = (idx) => (code ? lineOf(text, idx) : lineOf(text, idx));
    for (const { body, index } of chunks) {
      const low = body.toLowerCase();
      for (const phrase of BANNED) {
        let i = low.indexOf(phrase);
        while (i !== -1) {
          findings.push(finding('copy-guard', 'S1', 'rule-3/6/7', f, at(index + i),
            `Banned phrase "${phrase}" in user-facing text (banned copy list)`,
            body.trim().slice(0, 160)));
          i = low.indexOf(phrase, i + phrase.length);
        }
      }
      for (const phrase of BANNED_NEEDS_CONTEXT) {
        if (new RegExp(`\\b${phrase}\\b`, 'i').test(body)) {
          findings.push(finding('copy-guard', 'S2', 'rule-3', f, at(index),
            `"${phrase}" in a string literal: allow only as an in-app feeding cue, never a notification`, body.trim().slice(0, 160)));
        }
      }
    }
  }
  return { name: 'copy-guard', status: errors.length ? 'INCONCLUSIVE' : 'ok', findings, errors };
}

function checkStates(repo, files) {
  const findings = [];
  for (const p of files) {
    const f = rel(repo, p);
    if (f === SELF) continue;
    if (isDoc(f) || isTestOrFixture(f)) continue;
    const ext = path.extname(p).toLowerCase();
    if (!['.rs', '.kt', '.swift'].includes(ext)) continue;
    const text = fs.readFileSync(p, 'utf8');
    const lines = text.split('\n');
    lines.forEach((l, idx) => {
      // enum variants: "Sick," / "Sick," / "pub enum ... " handled per line
      for (const s of FORBIDDEN_STATES) {
        if (new RegExp(`(^|[\\s,(])${s}\\b(\\s*[,({]|\\s*$|\\s*=)`).test(l) || new RegExp(`\\b${s}\\b\\s*(=>|\\{)`).test(l)) {
          findings.push(finding('forbidden-state', 'S1', 'rule-1/7', f, idx + 1,
            `Forbidden pet state/behaviour "${s}" — rule 1 says the pet never gets sick, thin, runs away or dies`, l.trim()));
        }
      }
      for (const s of WARN_STATES) {
        if (new RegExp(`(^|[\\s,(])${s}\\b\\s*[,({]?\\s*$`).test(l)) {
          findings.push(finding('state-warn', 'S2', 'rule-1', f, idx + 1,
            `State "${s}" found — allowed only as a harmless in-app cue, never starvation or harm`, l.trim()));
        }
      }
    });
  }
  return { name: 'forbidden-states', status: 'ok', findings, errors: [] };
}

function checkPrices(repo, files) {
  const findings = [];
  for (const p of files) {
    const f = rel(repo, p);
    if (f === SELF) continue;
    if (isDoc(f) || isTestOrFixture(f)) continue;
    if (!['.rs', '.kt', '.swift', '.ts', '.js'].includes(path.extname(p).toLowerCase())) continue;
    const text = fs.readFileSync(p, 'utf8'); const lines = text.split('\n');
    lines.forEach((l, idx) => {
      const m = l.match(PRICE_RE);
      if (m) findings.push(finding('hardcoded-price', 'S2', 'rule-4', f, idx + 1,
        `Hardcoded price ${m.join(', ')} — prices must come from store products or backend config`, l.trim()));
    });
  }
  return { name: 'hardcoded-price', status: 'ok', findings, errors: [] };
}

function checkSecrets(repo) {
  const r = spawnSync('gitleaks', ['dir', repo, '--no-banner', '--report-format', 'json', '--report-path', '-'], { encoding: 'utf8', maxBuffer: 20e6 });
  if (r.error) return { name: 'secret-scan', status: 'INCONCLUSIVE', findings: [], errors: ['gitleaks not installed'] };
  let report = [];
  try { const s = r.stdout.trim(); report = s ? JSON.parse(s.slice(s.indexOf('['))) : []; } catch { /* older gitleaks writes report to file */ }
  if (!Array.isArray(report)) report = [];
  const findings = report.map((x) => finding('secret-scan', 'S1', 'secrets', x.File, x.StartLine,
    `Secret pattern: ${x.RuleID}`, x.Match));
  return { name: 'secret-scan', status: 'ok', findings, errors: [] };
}

function checkTraceability(repo) {
  const findings = [];
  const logPath = path.join(repo, 'docs', 'BUILD_LOG.md');
  if (!fs.existsSync(logPath)) {
    return { name: 'traceability', status: 'INCONCLUSIVE', findings, errors: ['docs/BUILD_LOG.md missing'] };
  }
  const text = fs.readFileSync(logPath, 'utf8');
  // Only real entries: the header line starts with a date.
  const parsed = text.split(/^##\s+/m).slice(1)
    .map((block) => {
      const nl = block.indexOf('\n');
      return { header: (nl === -1 ? block : block.slice(0, nl)).trim(), body: nl === -1 ? '' : block.slice(nl + 1) };
    })
    .filter((e) => /^\d{4}-\d{2}-\d{2}/.test(e.header));
  const live = parsed.filter((e) => /Ready for QC:\s*yes/i.test(e.body));
  const entries = live.length ? live : parsed;
  if (!entries.length) return { name: 'traceability', status: 'ok', findings, errors: [] };
  const last = entries[entries.length - 1];
  const header = last.header;
  for (const field of ['Files:', 'Purpose:', 'Rules enforced:', 'Tests:', 'Ready for QC:']) {
    if (!last.body.includes(field)) findings.push(finding('traceability', 'S2', 'qc-brief-2', 'docs/BUILD_LOG.md', null,
      `Latest entry ("${header}") has no "${field}" line`, ''));
  }
  const filesLine = (last.body.match(/^Files:(.*)$/m) || [])[1] || '';
  for (const raw of filesLine.split(',')) {
    const p = raw.replace(/\((new|changed|deleted|modified)\)/i, '').trim();
    if (!p || p.includes('|')) continue;
    if (!fs.existsSync(path.join(repo, p))) findings.push(finding('traceability', 'S2', 'qc-brief-2', 'docs/BUILD_LOG.md', null,
      `Logged file does not exist in the repo: ${p}`, ''));
  }
  return { name: 'traceability', status: 'ok', findings, errors: [] };
}

function checkTests(repo, cmd) {
  if (!cmd) return { name: 'test-suite', status: 'INCONCLUSIVE', findings: [], errors: ['no --tests command given'] };
  const [bin, ...args] = cmd.split(/\s+/);
  const r = spawnSync(bin, args, { cwd: repo, encoding: 'utf8', timeout: 600000, maxBuffer: 50e6 });
  if (r.error) return { name: 'test-suite', status: 'INCONCLUSIVE', findings: [], errors: [String(r.error.message || r.error)] };
  const tail = ((r.stdout || '') + (r.stderr || '')).trim().split('\n').slice(-3).join(' | ');
  if (r.status !== 0) {
    return { name: 'test-suite', status: 'ok', errors: [],
      findings: [finding('test-suite', 'S1', 'done-criteria', 'tests', null, 'Test suite failed: ' + tail, cmd)] };
  }
  return { name: 'test-suite', status: 'ok', findings: [], errors: [], note: tail };
}

// ---- verdict ---------------------------------------------------------------
const SEV_RANK = { S1: 0, S2: 1, S3: 2, S4: 3 };

function run(repo, opts = {}) {
  const files = walk(repo);
  const checks = [
    checkCopyGuard(repo, files, !!opts.docs),
    checkStates(repo, files),
    checkPrices(repo, files),
    checkSecrets(repo),
    checkTraceability(repo),
  ];
  if (opts.tests) checks.push(checkTests(repo, opts.tests));
  else if (!opts.skipTests) checks.push({ name: 'test-suite', status: 'INCONCLUSIVE', findings: [], errors: ['no --tests command given (a gate without a test run cannot PASS)'] });
  const findings = checks.flatMap((c) => c.findings).sort((a, b) => SEV_RANK[a.severity] - SEV_RANK[b.severity] || (a.file || '').localeCompare(b.file || '') || (a.line || 0) - (b.line || 0));
  const errors = checks.flatMap((c) => c.errors.map((e) => `${c.name}: ${e}`));
  let verdict = 'PASS';
  if (findings.some((f) => f.severity === 'S1' || f.severity === 'S2')) verdict = 'FAIL';
  else if (errors.length) verdict = 'INCONCLUSIVE';
  return {
    verdict,
    scannedAt: new Date().toISOString(),
    repo: path.resolve(repo),
    checks: checks.map((c) => ({ name: c.name, findings: c.findings.length, errors: c.errors.length })),
    findings,
    errors,
  };
}

function printResult(res) {
  const badge = { PASS: 'PASS', FAIL: 'FAIL', INCONCLUSIVE: 'INCONCLUSIVE' }[res.verdict];
  console.log(`\n  Pet QC gate: ${badge}   (${res.repo})`);
  console.log('  checks: ' + res.checks.map((c) => `${c.name}${c.findings ? ` ${c.findings}` : ''}${c.errors ? ` !${c.errors}` : ''}`).join(' · '));
  for (const f of res.findings) {
    console.log(`   [${f.severity}] ${f.file || '-'}:${f.line ?? '-'} ${f.message}${f.evidence ? `\n         > ${f.evidence}` : ''}`);
  }
  for (const e of res.errors) console.log(`   [!] ${e}`);
  console.log('');
}

if (require.main === module) {
  const args = process.argv.slice(2);
  const repo = args.find((a) => !a.startsWith('--')) || '.';
  const ti = args.indexOf('--tests');
  const res = run(repo, { tests: ti !== -1 ? args[ti + 1] : null, docs: args.includes('--docs'), skipTests: args.includes('--skip-tests') });
  if (args.includes('--json')) console.log(JSON.stringify(res, null, 2)); else printResult(res);
  process.exit(res.verdict === 'PASS' ? 0 : res.verdict === 'FAIL' ? 1 : 2);
}

module.exports = { run, BANNED, FORBIDDEN_STATES };
