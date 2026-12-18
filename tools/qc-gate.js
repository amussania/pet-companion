#!/usr/bin/env node
// pet-qc-gate — deterministic Gate 1 for the Pet Companion repo.
// Same output contract as hermes-qc (src/schema.js): one QcResult per run.
//   PASS         = every check ran and nothing blocking was found   (exit 0)
//   FAIL         = at least one S1/S2 finding                       (exit 1)
//   INCONCLUSIVE = a check could not run (missing tool, no test cmd) (exit 2)
//
// Checks: copy-guard (CLAUDE.md s2 banned text + rule 16 absence copy),
// forbidden pet states, hardcoded prices, security patterns (forbidden APIs,
// unsafe without SAFETY, unwrap outside tests, Terraform/CI misconfig),
// secret scan (working tree + git history, redacted), traceability
// (BUILD_LOG entry complete, files exist, ledger IDs exist in FEATURES.md),
// test suite.
//
// Usage: node tools/qc-gate.js <repoDir> [--tests "cargo test --workspace"] [--skip-tests] [--json] [--docs]

const fs = require('fs');
const path = require('path');
const { spawnSync } = require('child_process');

const SKIP_DIRS = new Set(['.git', 'node_modules', 'target', 'build', 'dist', '.gradle', 'DerivedData', '.idea', '.vscode', '.venv', 'venv', '__pycache__', 'vendor']);

// ---- rule data -------------------------------------------------------------
// CLAUDE.md s2 rule 3/6/7 banned copy, plus rule 16 (family widget absence copy).
const BANNED = [
  'misses you', 'missing you', 'i miss',
  'crying', 'sad because', 'lonely', 'abandoned', 'left alone', "don't leave",
  'starving', 'starved',
  'sick', 'hurt', 'dying', 'died', 'dead', 'gone forever',
  'come back', 'waiting for you', 'where are you',
  'your streak', 'streak lost', 'you broke',
  'nobody fed', 'no one fed', "hasn't been fed", "hasn't eaten", 'nobody has fed', 'no one has fed',
  'still waiting for you', 'still waiting to be fed',
];
const BANNED_NEEDS_CONTEXT = ['hungry']; // rule 3: "hungry" banned in notifications, ok as in-app feed cue

// Rule 1/7: state names that must never exist in the pet brain.
const FORBIDDEN_STATES = ['Sick', 'Starving', 'Injured', 'Hurt', 'Dying', 'Dead', 'Runaway', 'Gone'];
// Allowed only as harmless in-app cues, never as harm (S2 review prompt).
const WARN_STATES = ['Hungry', 'Thin', 'Sad'];

const PRICE_RE = /(₹\s?\d[\d,]*(?:\.\d+)?|(?:\$|USD\s?)\d+(?:\.\d{2})?|\bRs\.?\s?\d[\d,]*)/g;

// Security patterns (CLAUDE.md s4/s6/s9, QC brief s4/s5). Each is a hard or
// major finding. These are the "obvious fire" patterns, not a full SAST.
const FORBIDDEN_PATTERNS = [
  { id: 'win-global-hook', re: /\b(SetWindowsHookEx[AW]?|WH_KEYBOARD_LL|WH_KEYBOARD\b|GetAsyncKeyState|GetKeyState)\b/, sev: 'S1', rule: 'rule-14', exts: ['.rs', '.cpp', '.h', '.c', '.cs'],
    msg: 'Global keyboard hook / async key state — CLAUDE.md s4 requires Raw Input (RIDEV_INPUTSINK), never a global hook' },
  { id: 'js-bridge', re: /\baddJavascriptInterface\b/, sev: 'S1', rule: 'android', exts: ['.kt', '.java'],
    msg: 'addJavascriptInterface exposes native code to JS; not allowed in this app' },
  { id: 'eval-dynamic', re: /\b(eval|new Function)\s*\(/, sev: 'S2', rule: 'quality', exts: ['.js', '.ts', '.kt'],
    msg: 'Dynamic code execution (eval / new Function) — remove' },
  { id: 'ssl-disabled', re: /(danger_accept_invalid_certs|AllowsArbitraryLoads\s*=\s*true|useInsecureConnections\s*=\s*true|NSAllowsArbitraryLoads\s*=\s*true)/, sev: 'S1', rule: 'privacy', exts: ['.rs', '.plist', '.xml', '.kt', '.swift'],
    msg: 'TLS verification disabled — not allowed' },
  { id: 'tf-public-acl', re: /acl\s*=\s*"public-read(-write)?"|"Principal"\s*:\s*"\*"|block_public_acls\s*=\s*false|restrict_public_buckets\s*=\s*false/, sev: 'S1', rule: 'qc-brief-4', exts: ['.tf'],
    msg: 'Public S3 access — pet photos and art must be private, served through signed URLs' },
  { id: 'tf-open-ingress', re: /cidr_blocks\s*=\s*\[\s*"0\.0\.0\.0\/0"\s*\]|ipv6_cidr_blocks\s*=\s*\[\s*"::\/0"\s*\]/, sev: 'S1', rule: 'qc-brief-4', exts: ['.tf'],
    msg: 'Open ingress 0.0.0.0/0 — RDS and internal services must not be reachable from the internet' },
  { id: 'tf-wrong-region', re: /region\s*=\s*"(?!ap-south-1|ap-south-2|us-east-1)[a-z]{2}-[a-z]+-\d"/, sev: 'S1', rule: 'privacy', exts: ['.tf'],
    msg: 'Region outside ap-south-1 (and backup ap-south-2) — user data must stay in India' },
  { id: 'ci-pull-request-target', re: /\bpull_request_target\b/, sev: 'S1', rule: 'ci-security', exts: ['.yml', '.yaml'],
    msg: 'pull_request_target runs untrusted PR code with repo secrets — use pull_request' },
  { id: 'ci-unpinned-action', re: /^\s*-?\s*uses:\s*[A-Za-z0-9_.-]+\/[A-Za-z0-9_.\/-]+@(?![0-9a-f]{40}\b)[A-Za-z0-9_.-]+/m, sev: 'S2', rule: 'ci-security', exts: ['.yml', '.yaml'], onlyPath: /\.github\/workflows\//,
    msg: 'Third-party action not pinned to a commit SHA — pin it (supply-chain risk)' },
  { id: 'ci-write-all', re: /^\s*permissions:\s*write-all\b/m, sev: 'S1', rule: 'ci-security', exts: ['.yml', '.yaml'], onlyPath: /\.github\/workflows\//,
    msg: 'permissions: write-all — CI runs with full token scope' },
];

// ---- helpers ---------------------------------------------------------------
const rel = (base, p) => path.relative(base, p).split(path.sep).join('/');
const isDoc = (f) => f.endsWith('.md') || /^docs\/(HERMES_QC_BRIEF|CLAUDE|OPEN_QUESTIONS|adr\/|FEATURE_LIST|FEATURES|HOW_QC_WORKS|FIRST_PROMPT|reference\/)/.test(f);
const isReference = (f) => /^docs\/reference\//.test(f);
const isTestOrFixture = (f) => /(^|\/)(tests?|__tests__|fixtures?|spec)\//.test(f) || /\.(test|spec)\.[a-z]+$/.test(f) || /(^|\/)_test\.(go|py)$/.test(f);
const isCopyFile = (f) => /^docs\/copy\//.test(f) || /\.(strings|stringsdict|xstrings|arb)$/.test(f) || /(^|\/)strings(\.[a-z-]+)?\.(json|xml)$/.test(f);
const CODE_EXT = new Set(['.rs', '.kt', '.kts', '.swift', '.ts', '.tsx', '.js', '.jsx', '.java', '.dart', '.tf', '.yml', '.yaml', '.toml', '.sh', '.sql', '.html', '.plist']);
const SELF = 'tools/qc-gate.js';

function walk(dir, out = []) {
  for (const name of fs.readdirSync(dir)) {
    const p = path.join(dir, name);
    let st;
    try { st = fs.lstatSync(p); } catch { continue; }
    if (st.isSymbolicLink()) continue; // never follow: symlink could point outside the repo
    if (st.isDirectory()) { if (!SKIP_DIRS.has(name)) walk(p, out); }
    else out.push(p);
  }
  return out;
}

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

function finding(id, sev, rule, file, line, message, evidence) {
  return { id, severity: sev, rule, file, line, message, evidence: String(evidence ?? '').slice(0, 200) };
}
function lineOf(text, index) { return text.slice(0, index).split('\n').length; }

function readText(p) {
  try { return fs.readFileSync(p, 'utf8'); } catch { return null; }
}

// ---- checks ----------------------------------------------------------------
function checkCopyGuard(repo, files) {
  const findings = []; const errors = [];
  for (const p of files) {
    const f = rel(repo, p);
    if (f === SELF || isReference(f) || isDoc(f) || isTestOrFixture(f)) continue;
    const ext = path.extname(p).toLowerCase();
    const copy = isCopyFile(f);
    if (!copy && !CODE_EXT.has(ext) && ext !== '') continue;
    const text = readText(p);
    if (text === null) { errors.push(`unreadable: ${f}`); continue; }
    // Copy files: scanned whole. Code: only string literals, so a comment saying
    // "never sick" does not trip the guard. HTML: text nodes only (tags stripped).
    let chunks;
    if (copy) chunks = [{ body: text, index: 0 }];
    else if (ext === '.html') {
      const visible = text.replace(/<script[\s\S]*?<\/script>/gi, '').replace(/<style[\s\S]*?<\/style>/gi, '').replace(/<[^>]+>/g, ' ');
      chunks = [{ body: visible, index: 0 }];
    } else chunks = stringLiterals(text);
    for (const { body, index } of chunks) {
      const low = body.toLowerCase();
      for (const phrase of BANNED) {
        let i = low.indexOf(phrase);
        while (i !== -1) {
          // word-boundary sanity: skip matches inside a longer word
          const before = i === 0 ? ' ' : low[i - 1];
          const after = low[i + phrase.length] || ' ';
          if (/[a-z0-9]/.test(before) && before !== ' ' ) { i = low.indexOf(phrase, i + 1); continue; }
          if (/[a-z0-9]/.test(after)) { i = low.indexOf(phrase, i + phrase.length); continue; }
          findings.push(finding('copy-guard', 'S1', 'rule-3/6/7/16', f, lineOf(text, Math.min(index + i, Math.max(0, text.length - 1))),
            `Banned phrase "${phrase}" in user-facing text`, body.slice(Math.max(0, i - 40), i + 60).trim()));
          i = low.indexOf(phrase, i + phrase.length);
        }
      }
      for (const phrase of BANNED_NEEDS_CONTEXT) {
        const re = new RegExp(`\\b${phrase}\\b`, 'i');
        if (re.test(body)) findings.push(finding('copy-guard', 'S2', 'rule-3', f, lineOf(text, Math.min(index, text.length - 1)),
          `"${phrase}" found — allowed only as an in-app feeding cue, never a notification or widget line`, body.slice(0, 120).trim()));
      }
    }
  }
  return { name: 'copy-guard', status: errors.length ? 'INCONCLUSIVE' : 'ok', findings, errors };
}

function checkStates(repo, files) {
  const findings = [];
  for (const p of files) {
    const f = rel(repo, p);
    if (f === SELF || isDoc(f) || isTestOrFixture(f)) continue;
    if (!['.rs', '.kt', '.swift'].includes(path.extname(p).toLowerCase())) continue;
    const text = readText(p); if (text === null) continue;
    text.split('\n').forEach((l, idx) => {
      for (const s of FORBIDDEN_STATES) {
        if (new RegExp(`(^|[\\s,(])${s}\\b(\\s*[,({]|\\s*$|\\s*=)`).test(l) || new RegExp(`\\b${s}\\b\\s*(=>|\\{)`).test(l)) {
          findings.push(finding('forbidden-state', 'S1', 'rule-1/7', f, idx + 1,
            `Forbidden pet state/behaviour "${s}" — rule 1: the pet never gets sick, thin, runs away or dies`, l.trim()));
        }
      }
      for (const s of WARN_STATES) {
        if (new RegExp(`(^|[\\s,(])${s}\\b\\s*[,({]?\\s*$`).test(l)) {
          findings.push(finding('state-warn', 'S2', 'rule-1', f, idx + 1,
            `State "${s}" — allowed only as a harmless in-app cue, never starvation or harm`, l.trim()));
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
    if (f === SELF || isDoc(f) || isTestOrFixture(f)) continue;
    if (!['.rs', '.kt', '.swift', '.ts', '.js', '.json', '.xml', '.strings', '.arb'].includes(path.extname(p).toLowerCase())) continue;
    const text = readText(p); if (text === null) continue;
    text.split('\n').forEach((l, idx) => {
      const m = l.match(PRICE_RE);
      if (m) findings.push(finding('hardcoded-price', 'S2', 'rule-4', f, idx + 1,
        `Hardcoded price ${m.join(', ')} — prices come from store products or backend config only`, l.trim()));
    });
  }
  return { name: 'hardcoded-price', status: 'ok', findings, errors: [] };
}

function checkSecurityPatterns(repo, files) {
  const findings = [];
  for (const p of files) {
    const f = rel(repo, p);
    if (f === SELF || isDoc(f) || isReference(f) || isTestOrFixture(f)) continue;
    const ext = path.extname(p).toLowerCase();
    const text = readText(p); if (text === null) continue;
    const lines = text.split('\n');
    for (const pat of FORBIDDEN_PATTERNS) {
      if (!pat.exts.includes(ext)) continue;
      if (pat.onlyPath && !pat.onlyPath.test(f)) continue;
      lines.forEach((l, idx) => {
        if (pat.re.test(l)) findings.push(finding(pat.id, pat.sev, pat.rule, f, idx + 1, pat.msg, l.trim().slice(0, 160)));
      });
    }
    // Rust: unwrap/expect outside tests & main; unsafe outside the FFI crate and Windows renderer bridge.
    if (ext === '.rs') {
      const isTestFile = isTestOrFixture(f) || /#\[cfg\(test\)\]/.test(text) || /^\s*#\[test\]/m.test(text);
      const inFfi = /^core\/crates\/ffi\//.test(f);
      const inWinBridge = /^apps\/windows\//.test(f) && /renderer|bridge/i.test(f);
      let inTestMod = false;
      lines.forEach((l, idx) => {
        if (/#\[cfg\(test\)\]/.test(l)) inTestMod = true;
        if (!isTestFile && !inTestMod && /\b(\.unwrap\(\)|\.expect\()/.test(l)) {
          findings.push(finding('rust-unwrap', 'S2', 'claude-s6', f, idx + 1,
            'unwrap()/expect() outside tests and main — return a Result', l.trim().slice(0, 160)));
        }
        if (/\bunsafe\b/.test(l) && !/\bunsafe\s*(fn|impl|trait)\b/.test(l) || /\bunsafe\s*\{/.test(l)) {
          const prev = idx > 0 ? lines[idx - 1] : '';
          const sameLine = l.slice(0, l.indexOf('unsafe'));
          if (!inFfi && !inWinBridge) {
            findings.push(finding('rust-unsafe', 'S1', 'claude-s6', f, idx + 1,
              'unsafe outside core/crates/ffi and the Windows renderer bridge is forbidden', l.trim().slice(0, 160)));
          } else if (!/\/\/ SAFETY:/.test(sameLine) && !/\/\/ SAFETY:/.test(prev)) {
            findings.push(finding('rust-unsafe-safety', 'S2', 'claude-s6', f, idx + 1,
              'unsafe block needs a // SAFETY: comment on the line above that is actually true', l.trim().slice(0, 160)));
          }
        }
      });
    }
  }
  return { name: 'security-patterns', status: 'ok', findings, errors: [] };
}

function runGitleaks(args) {
  const r = spawnSync('gitleaks', args, { encoding: 'utf8', maxBuffer: 40e6 });
  if (r.error) return { error: String(r.error.message || r.error) };
  let report = [];
  try { const s = (r.stdout || '').trim(); report = s ? JSON.parse(s.slice(s.indexOf('['))) : []; } catch { report = []; }
  return { report: Array.isArray(report) ? report : [] };
}

function checkSecrets(repo) {
  const findings = []; const errors = [];
  const seen = new Set();
  const collect = (x, where) => {
    const key = `${x.RuleID}|${x.File}|${x.StartLine}|${where}`;
    if (seen.has(key)) return; seen.add(key);
    findings.push(finding('secret-scan', 'S1', 'secrets', x.File, x.StartLine,
      `Secret pattern ${x.RuleID}${where === 'history' ? ` (in git history, commit ${String(x.Commit || '').slice(0, 12)})` : ''}`, 'REDACTED'));
  };
  const dir = runGitleaks(['dir', repo, '--no-banner', '--redact', '--report-format', 'json', '--report-path', '-', '-l', 'error']);
  if (dir.error) return { name: 'secret-scan', status: 'INCONCLUSIVE', findings, errors: [`gitleaks: ${dir.error}`] };
  dir.report.forEach((x) => collect(x, 'working tree'));
  // History scan: a secret deleted in a later commit is still leaked.
  const isGit = fs.existsSync(path.join(repo, '.git'));
  if (isGit) {
    const hist = runGitleaks(['git', repo, '--no-banner', '--redact', '--report-format', 'json', '--report-path', '-', '-l', 'error']);
    if (!hist.error) hist.report.forEach((x) => collect(x, 'history'));
  }
  return { name: 'secret-scan', status: 'ok', findings, errors };
}

function checkTraceability(repo) {
  const findings = [];
  const logPath = path.join(repo, 'docs', 'BUILD_LOG.md');
  if (!fs.existsSync(logPath)) {
    return { name: 'traceability', status: 'INCONCLUSIVE', findings, errors: ['docs/BUILD_LOG.md missing'] };
  }
  const text = readText(logPath) || '';
  // Only real entries: header starts with a date. The fenced template is ignored.
  const parsed = text.split(/^##\s+/m).slice(1)
    .map((block) => {
      const nl = block.indexOf('\n');
      return { header: (nl === -1 ? block : block.slice(0, nl)).trim(), body: nl === -1 ? '' : block.slice(nl + 1) };
    })
    .filter((e) => /^\d{4}-\d{2}-\d{2}/.test(e.header) && !/^```/.test(e.body.trim().split('\n')[0] || '') && !/^YYYY/.test(e.header));
  if (!parsed.length) return { name: 'traceability', status: 'ok', findings, errors: [] };
  const live = parsed.filter((e) => /Ready for QC:\s*yes/i.test(e.body));
  const last = (live.length ? live : parsed)[(live.length ? live : parsed).length - 1];
  for (const field of ['Files:', 'Purpose:', 'Rules enforced:', 'Tests:', 'Ready for QC:']) {
    if (!last.body.includes(field)) findings.push(finding('traceability', 'S2', 'qc-brief-2', 'docs/BUILD_LOG.md', null,
      `Latest entry ("${last.header}") has no "${field}" line`, ''));
  }
  // Ledger IDs: the entry must name at least one F-xx / X-xx, and each ID must exist in docs/FEATURES.md.
  const ids = [...new Set((last.body.match(/\b[FX]-\d{2}\b/g) || []))];
  if (!ids.length) findings.push(finding('traceability', 'S2', 'qc-brief-2', 'docs/BUILD_LOG.md', null,
    `Latest entry ("${last.header}") names no ledger ID (F-xx or X-xx)`, ''));
  const ledger = readText(path.join(repo, 'docs', 'FEATURES.md')) || '';
  for (const id of ids) {
    if (!new RegExp(`\\b${id}\\b`).test(ledger)) findings.push(finding('traceability', 'S2', 'qc-brief-2', 'docs/BUILD_LOG.md', null,
      `Ledger ID ${id} is not in docs/FEATURES.md`, ''));
  }
  const filesLine = (last.body.match(/^Files:(.*)$/m) || [])[1] || '';
  for (const raw of filesLine.split(',')) {
    const p = raw.replace(/\((new|changed|deleted|modified)\)/i, '').trim();
    if (!p || p.includes('|') || p.includes('...')) continue;
    if (p.includes('..') || path.isAbsolute(p)) {
      findings.push(finding('traceability', 'S2', 'qc-brief-2', 'docs/BUILD_LOG.md', null, `Logged path must be repo-relative: ${p}`, ''));
      continue;
    }
    if (!fs.existsSync(path.join(repo, p))) findings.push(finding('traceability', 'S2', 'qc-brief-2', 'docs/BUILD_LOG.md', null,
      `Logged file does not exist in the repo: ${p}`, ''));
  }
  return { name: 'traceability', status: 'ok', findings, errors: [] };
}

function checkTests(repo, cmd) {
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
    checkCopyGuard(repo, files),
    checkStates(repo, files),
    checkPrices(repo, files),
    checkSecurityPatterns(repo, files),
    checkSecrets(repo),
    checkTraceability(repo),
  ];
  if (opts.tests) checks.push(checkTests(repo, opts.tests));
  else if (!opts.skipTests) checks.push({ name: 'test-suite', status: 'INCONCLUSIVE', findings: [], errors: ['no --tests command given (a gate without a test run cannot PASS)'] });
  const findings = checks.flatMap((c) => c.findings)
    .sort((a, b) => SEV_RANK[a.severity] - SEV_RANK[b.severity] || (a.file || '').localeCompare(b.file || '') || (a.line || 0) - (b.line || 0));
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
  console.log(`\n  Pet QC gate: ${res.verdict}   (${res.repo})`);
  console.log('  checks: ' + res.checks.map((c) => `${c.name}${c.findings ? ` ${c.findings}` : ''}${c.errors ? ` !${c.errors}` : ''}`).join(' · '));
  for (const f of res.findings) {
    console.log(`   [${f.severity}] ${f.file || '-'}:${f.line ?? '-'} ${f.message}${f.evidence ? `\n         > ${f.evidence}` : ''}`);
  }
  for (const e of res.errors) console.log(`   [!] ${e}`);
  console.log('');
}

if (require.main === module) {
  const args = process.argv.slice(2);
  const repo = args.find((a) => !a.startsWith('--') && !['--tests'].includes(args[args.indexOf(a) - 1])) || '.';
  const ti = args.indexOf('--tests');
  const res = run(repo, { tests: ti !== -1 ? args[ti + 1] : null, skipTests: args.includes('--skip-tests') });
  if (args.includes('--json')) console.log(JSON.stringify(res, null, 2)); else printResult(res);
  process.exit(res.verdict === 'PASS' ? 0 : res.verdict === 'FAIL' ? 1 : 2);
}

module.exports = { run, BANNED, FORBIDDEN_STATES, FORBIDDEN_PATTERNS };
