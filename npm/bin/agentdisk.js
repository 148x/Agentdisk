#!/usr/bin/env node
// Starts the agentdisk binary for this system. The binaries are in this package: nothing is
// downloaded, and there is no install script.
import { spawn } from 'node:child_process';
import { accessSync, chmodSync, constants, existsSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const targets = {
  'linux-x64': 'x86_64-unknown-linux-musl',
  'linux-arm64': 'aarch64-unknown-linux-musl',
  'darwin-x64': 'x86_64-apple-darwin',
  'darwin-arm64': 'aarch64-apple-darwin',
  'win32-x64': 'x86_64-pc-windows-msvc',
  'win32-arm64': 'x86_64-pc-windows-msvc', // Windows on ARM runs x64 programs
};
const system = `${process.platform}-${process.arch}`;
const exe = process.platform === 'win32' ? 'agentdisk.exe' : 'agentdisk';
const file = targets[system] && fileURLToPath(new URL(`../native/${targets[system]}/${exe}`, import.meta.url));

function fail(message) {
  console.error(`agentdisk: ${message}`);
  process.exit(3);
}

if (!file || !existsSync(file)) {
  fail(`no binary for ${system} in this package. Build it with Rust: https://github.com/laaielichter/Agentdisk#install`);
}
try {
  accessSync(file, constants.X_OK);
} catch {
  try { chmodSync(file, 0o755); } catch { /* the start below reports it */ }
}

// npx keeps packages in a folder named _npx and adds no `agentdisk` command, so hints must name npx.
const env = { ...process.env };
if (import.meta.url.includes('/_npx/')) env.AGENTDISK_NPX = '1';
else delete env.AGENTDISK_NPX;

const child = spawn(file, process.argv.slice(2), { stdio: 'inherit', env });
child.on('error', (error) => fail(`cannot start ${file}: ${error.message}`));
// Ctrl+C reaches the program directly; stay alive until it has ended, and pass on a stop from a client.
process.on('SIGINT', () => {});
for (const signal of ['SIGTERM', 'SIGHUP']) process.on(signal, () => child.kill(signal));
child.on('exit', (code, signal) => {
  if (!signal) process.exit(code ?? 1);
  process.removeAllListeners(signal);
  process.kill(process.pid, signal);
});
