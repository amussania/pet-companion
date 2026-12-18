// Tiny test harness for the guard hook (not shipped logic: run manually).
const { spawnSync } = require('child_process');
const g = process.argv[2] || '.claude/hooks/guard.js';
const cases = [
  ['push', { tool_name: 'Bash', tool_input: { command: 'git push origin main' } }, 'deny'],
  ['status', { tool_name: 'Bash', tool_input: { command: 'git status' } }, 'allow'],
  ['qc log edit', { tool_name: 'Edit', tool_input: { file_path: 'C:/x/docs/QC_LOG.md' } }, 'deny'],
  ['tf apply', { tool_name: 'Bash', tool_input: { command: 'terraform apply -auto-approve' } }, 'deny'],
  ['env read', { tool_name: 'Read', tool_input: { file_path: '.env' } }, 'deny'],
  ['cargo test', { tool_name: 'Bash', tool_input: { command: 'cargo test --workspace' } }, 'allow'],
  ['rm parent', { tool_name: 'Bash', tool_input: { command: 'rm -rf ../' } }, 'deny'],
  ['docker push', { tool_name: 'Bash', tool_input: { command: 'docker push me/img' } }, 'deny'],
  ['gh create', { tool_name: 'Bash', tool_input: { command: 'gh repo create x --private' } }, 'deny'],
  ['ref edit', { tool_name: 'Write', tool_input: { file_path: 'docs/reference/x.md' } }, 'deny'],
  ['read pem', { tool_name: 'Read', tool_input: { file_path: 'C:/keys/app.pem' } }, 'deny'],
  ['git commit', { tool_name: 'Bash', tool_input: { command: 'git commit -m "x"' } }, 'allow'],
];
let bad = 0;
for (const [name, inp, want] of cases) {
  const r = spawnSync('node', [g], { input: JSON.stringify(inp), encoding: 'utf8' });
  let d = 'allow';
  try { d = JSON.parse(r.stdout.trim()).hookSpecificOutput.permissionDecision; } catch { d = 'allow'; }
  const ok = d === want;
  if (!ok) bad++;
  console.log((ok ? 'ok  ' : 'FAIL') + ' ' + name.padEnd(12) + ' ' + d);
}
console.log(bad ? `${bad} failed` : 'all guard cases pass');
process.exit(bad ? 1 : 0);
