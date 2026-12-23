#!/usr/bin/env node
'use strict';

const { spawnSync } = require('node:child_process');
const { join } = require('node:path');

if (process.platform !== 'win32' || process.arch !== 'x64') {
  console.error('hidn: the npm package requires Windows and x64 Node.js.');
  process.exitCode = 1;
} else {
  // Keep the native console for password prompts. Only the Rust helper requests UAC.
  const result = spawnSync(join(__dirname, 'hidn.exe'), process.argv.slice(2), {
    shell: false,
    stdio: 'inherit',
  });
  if (result.error) {
    console.error(`hidn: could not start the bundled hidn.exe (${result.error.code}). Reinstall the package.`);
  }
  process.exitCode = result.status ?? 1;
}
