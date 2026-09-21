// Drives the crust debug adapter through the Debug Adapter Protocol with a fake
// `crust` process, checking launch arguments, output, exit and stop.
const test = require('node:test');
const assert = require('node:assert/strict');
const { EventEmitter } = require('events');
const Module = require('module');
const path = require('path');

class VsEventEmitter {
  constructor() {
    this.listeners = [];
    this.event = (l) => {
      this.listeners.push(l);
      return { dispose() {} };
    };
  }
  fire(v) {
    for (const l of this.listeners) l(v);
  }
  dispose() {}
}

const vscodeMock = {
  EventEmitter: VsEventEmitter,
  DebugAdapterInlineImplementation: class {},
  window: { showErrorMessage: async () => undefined },
};

function loadDebug() {
  const originalLoad = Module._load;
  Module._load = function (request, ...rest) {
    return request === 'vscode' ? vscodeMock : originalLoad.call(this, request, ...rest);
  };
  try {
    delete require.cache[path.join(__dirname, '..', 'out', 'debug.js')];
    return require('../out/debug.js');
  } finally {
    Module._load = originalLoad;
  }
}

/** A fake spawner recording every command; returns controllable child processes. */
function fakeSpawner() {
  const calls = [];
  const spawn = (cmd, args, opts) => {
    const child = new EventEmitter();
    child.stdout = new EventEmitter();
    child.stderr = new EventEmitter();
    child.stdin = { written: [], write(text) { this.written.push(text); return true; } };
    child.pid = 1000 + calls.length;
    child.exitCode = null;
    child.kill = () => {
      child.exitCode = 1;
      child.emit('exit', 1);
    };
    calls.push({ cmd, args, opts, child });
    // Helper processes (taskkill, crust stop) finish immediately.
    if (cmd === 'taskkill' || args[0] === 'stop') {
      setImmediate(() => {
        if (cmd === 'taskkill') {
          const target = calls.find((c) => String(c.child.pid) === args[1]);
          target.child.exitCode = 1;
          target.child.emit('exit', 1);
        }
        child.emit('exit', 0);
      });
    }
    return child;
  };
  return { spawn, calls };
}

function session(debug, spawner) {
  const messages = [];
  const adapter = new debug.CrustDebugAdapter(() => 'crust', spawner.spawn);
  adapter.onDidSendMessage((m) => messages.push(m));
  let seq = 1;
  const request = (command, args) => {
    adapter.handleMessage({ seq: seq++, type: 'request', command, arguments: args });
    return new Promise((r) => setTimeout(r, 20));
  };
  const events = (name) => messages.filter((m) => m.type === 'event' && m.event === name);
  const response = (command) => messages.find((m) => m.type === 'response' && m.command === command);
  return { adapter, messages, request, events, response };
}

test('the debug tools type keys into the attached session', async () => {
  const debug = loadDebug();
  const spawner = fakeSpawner();
  const s = session(debug, spawner);
  await s.request('initialize', {});

  // Nothing is running yet, so there is nowhere to send the key.
  await s.request('crust.key', { key: 'r' });
  assert.equal(s.response('crust.key').success, false);

  await s.request('launch', { cwd: '/proj' });
  const run = spawner.calls[0];
  for (const key of ['r', 'R', 'p', 'i']) {
    await s.request('crust.key', { key });
  }
  assert.deepEqual(run.child.stdin.written, ['r\n', 'R\n', 'p\n', 'i\n']);
  const answers = s.messages.filter((m) => m.type === 'response' && m.command === 'crust.key');
  assert.equal(answers[answers.length - 1].success, true);
});

test('launch runs crust run and streams output to the Debug Console', async () => {
  const debug = loadDebug();
  const spawner = fakeSpawner();
  const s = session(debug, spawner);
  await s.request('initialize', {});
  assert.equal(s.response('initialize').success, true);
  assert.equal(s.events('initialized').length, 1);

  await s.request('launch', { cwd: '/proj', deviceId: 'emulator-5554', release: true, args: ['--x'] });
  assert.equal(s.response('launch').success, true);
  const run = spawner.calls[0];
  assert.equal(run.cmd, 'crust');
  assert.deepEqual(run.args, ['run', '-d', 'emulator-5554', '--release', '--', '--x']);
  assert.equal(run.opts.cwd, '/proj');

  run.child.stdout.emit('data', Buffer.from('Compiling app\n'));
  run.child.stderr.emit('data', Buffer.from('warning: x\n'));
  const out = s.events('output').map((e) => [e.body.category, e.body.output]);
  assert.ok(out.some(([c, o]) => c === 'stdout' && o === 'Compiling app\n'));
  assert.ok(out.some(([c, o]) => c === 'stderr' && o === 'warning: x\n'));

  // The app exits by itself: the session ends.
  run.child.exitCode = 0;
  run.child.emit('exit', 0);
  assert.equal(s.events('exited')[0].body.exitCode, 0);
  assert.equal(s.events('terminated').length, 1);
});

test('stop kills the app and stops it on the Android device', async () => {
  const debug = loadDebug();
  const spawner = fakeSpawner();
  const s = session(debug, spawner);
  await s.request('initialize', {});
  await s.request('launch', { cwd: '/proj', deviceId: 'emulator-5554' });
  await s.request('disconnect', {});
  await new Promise((r) => setTimeout(r, 50));

  const commands = spawner.calls.map((c) => [c.cmd, ...c.args].join(' '));
  if (process.platform === 'win32') {
    assert.ok(commands.some((c) => c.startsWith('taskkill /pid 1000 /T /F')), commands.join('\n'));
  }
  assert.ok(commands.includes('crust stop -d emulator-5554'), commands.join('\n'));
  assert.equal(s.response('disconnect').success, true);
  assert.equal(s.events('terminated').length, 1, 'terminated is sent once');
  // Stopping on purpose doesn't report an exit code.
  assert.equal(s.events('exited').length, 0);
});

test('desktop sessions do not run crust stop', async () => {
  const debug = loadDebug();
  const spawner = fakeSpawner();
  const s = session(debug, spawner);
  await s.request('initialize', {});
  await s.request('launch', { cwd: '/proj', deviceId: 'windows' });
  await s.request('terminate', {});
  await new Promise((r) => setTimeout(r, 50));
  assert.ok(!spawner.calls.some((c) => c.args[0] === 'stop'));
});

test('unsupported requests fail politely', async () => {
  const debug = loadDebug();
  const s = session(debug, fakeSpawner());
  await s.request('setBreakpoints', {});
  const r = s.response('setBreakpoints');
  assert.equal(r.success, false);
  assert.match(r.message, /not supported/);
});

test('F5 without launch.json gets a crust configuration', async () => {
  const debug = loadDebug();
  const provider = new debug.CrustDebugConfigurationProvider(async () => '/proj', () => 'emulator-5554');
  const config = await provider.resolveDebugConfiguration(undefined, {});
  assert.deepEqual(config, { name: 'Crust', type: 'crust', request: 'launch', cwd: '/proj', deviceId: 'emulator-5554' });
  const none = new debug.CrustDebugConfigurationProvider(async () => undefined, () => undefined);
  assert.equal(await none.resolveDebugConfiguration(undefined, {}), undefined);
});
