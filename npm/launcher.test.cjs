'use strict';

const assert = require('node:assert/strict');
const { test } = require('node:test');
const childProcess = require('node:child_process');
const path = require('node:path');

test('the launcher preserves arguments, console streams and a partial exit code', (t) => {
  const args = ['--invalid-option', 'a b', 'https://example.test/?a=1&b=2'];
  const launch = t.mock.method(childProcess, 'spawnSync', () => ({ status: 2 }));
  const originalArgs = process.argv;
  const originalCode = process.exitCode;
  try {
    process.argv = [process.execPath, 'hidn.cjs', ...args];
    require('./bin/hidn.cjs');
    assert.equal(process.exitCode, 2);
    assert.equal(launch.mock.callCount(), 1);
    assert.deepEqual(launch.mock.calls[0].arguments, [
      path.join(__dirname, 'bin', 'hidn.exe'),
      args,
      { shell: false, stdio: 'inherit' },
    ]);
  } finally {
    process.argv = originalArgs;
    process.exitCode = originalCode;
  }
});
