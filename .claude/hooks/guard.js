#!/usr/bin/env node
// Pet companion repo — Claude Code PreToolUse guard (docs/QC_LOG.md etc.)
// Reads the hook JSON on stdin and prints a deny decision for calls the
// builder must never make. Exit 0 with no output = no opinion, the normal
// permission flow decides.
//
// What it blocks, and why:
//  - edits to docs/QC_LOG.md          Hermes writes the QC log, never Claude
//  - git push / gh repo create        AV pushes; sessions commit locally only
//  - publish / deploy commands        no cargo/npm/docker publish, no terraform apply
//  - reading .env files               secrets never enter the session

const fs = require('fs');
let raw = '';
try { raw = fs.readFileSync(0, 'utf8'); } catch { process.exit(0); }
let input;
try { input = JSON.parse(raw); } catch { process.exit(0); }

const tool = input.tool_name || '';
const ti = input.tool_input || {};
const deny = (reason) => {
  process.stdout.write(JSON.stringify({
    hookSpecificOutput: {
      hookEventName: 'PreToolUse',
      permissionDecision: 'deny',
      permissionDecisionReason: reason,
    },
  }));
  process.exit(0);
};

const norm = (s) => String(s || '').replace(/\\/g, '/');

// 1. Never edit the Hermes QC log.
if (/^(Edit|Write|MultiEdit|NotebookEdit)$/.test(tool)) {
  const p = norm(ti.file_path || ti.notebook_path || '');
  if (/(^|\/)docs\/QC_LOG\.md$/i.test(p)) deny('docs/QC_LOG.md is written by Hermes only. Report findings; do not edit the QC log.');
  if (/(^|\/)docs\/reference\//i.test(p)) deny('docs/reference/ holds source documents. Do not edit them.');
}

// 2. Bash guard.
if (tool === 'Bash' || tool === 'PowerShell') {
  const cmd = String(ti.command || '');
  const low = cmd.toLowerCase();
  const rules = [
    [/\bgit\b[\s\S]*\bpush\b/, 'git push is not allowed from a builder session. Commit locally; AV pushes.'],
    [/\bgh\s+repo\s+create\b/, 'Do not create GitHub repositories. AV owns the remote.'],
    [/\bgh\s+pr\s+(create|merge)\b/, 'Do not open or merge pull requests. AV owns the remote.'],
    [/\bgit\b[\s\S]*\bpush\b[\s\S]*--force\b|\bgit\b[\s\S]*--force[\s\S]*\bpush\b/, 'Force push is never allowed.'],
    [/\b(cargo|npm|pnpm|yarn)\s+publish\b/, 'Publishing packages is not allowed.'],
    [/\bdocker\s+push\b/, 'docker push is never allowed for this project.'],
    [/\bterraform\s+(apply|destroy|import|taint)\b/, 'Do not apply or change infrastructure. Terraform plan and fmt only; AV applies.'],
    [/\baws\s+\S+\s+(create|delete|update|put|terminate|modify)-/, 'Do not change AWS resources. Read-only calls only.'],
    [/\b(rm|rmdir)\s+(-[a-z]*r[a-z]*f|-[a-z]*f[a-z]*r)\s+(\/|~|\$HOME|\.\.)(\s|\/|$)/, 'Refusing recursive delete of a root, home or parent path.'],
    [/\.env(\.[a-z0-9_-]+)?\b/, 'Do not read or print .env files. Secrets come from Secrets Manager or the keychain.'],
    [/(^|\s)(cat|less|more|head|tail|grep|rg|type)\s+[^|;&]*\.env\b/, 'Do not read .env files.'],
  ];
  for (const [re, why] of rules) if (re.test(low) || re.test(cmd)) deny(why);
}

// 3. Reading a .env or keychain path through file tools.
if (tool === 'Read' || tool === 'Grep' || tool === 'Glob') {
  const p = norm(ti.file_path || ti.path || '');
  if (/(^|\/)\.env(\.[a-z0-9_-]+)?$/i.test(p) || /\.(pem|p12|keystore|jks|mobileprovision)$/i.test(p)) {
    deny('Reading secret files (.env, signing certificates) is not allowed.');
  }
}

process.exit(0);
