// Getting the SDK onto a machine that has none: the offer made on the first
// activation, and what each answer does.
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('fs');
const os = require('os');
const path = require('path');
const Module = require('module');

/** A `vscode` with only what src/sdk.ts touches, recording what it was asked. */
function makeVscode(answers = {}) {
  const shown = { infos: [], errors: [], opened: [], clipboard: [], settings: [], commands: [] };
  const disposable = { dispose() {} };
  return {
    shown,
    vscode: {
      ProgressLocation: { Notification: 15, Window: 10 },
      ConfigurationTarget: { Global: 1 },
      Uri: { file: (p) => ({ fsPath: p, scheme: 'file' }), parse: (u) => ({ toString: () => u, url: u }) },
      workspace: {
        getConfiguration: () => ({
          get: () => undefined,
          update: async (key, value) => void shown.settings.push([key, value]),
        }),
      },
      window: {
        showInformationMessage: async (message, ...actions) => {
          shown.infos.push(message);
          return answers.info ? answers.info(message, actions) : undefined;
        },
        showErrorMessage: async (message, ...actions) => {
          shown.errors.push(message);
          return answers.error ? answers.error(message, actions) : undefined;
        },
        showOpenDialog: async () => (answers.folder ? [{ fsPath: answers.folder }] : undefined),
        withProgress: async (_options, task) =>
          task({ report() {} }, { isCancellationRequested: false, onCancellationRequested: () => disposable }),
      },
      env: {
        openExternal: async (uri) => void shown.opened.push(uri.url ?? String(uri)),
        clipboard: { writeText: async (text) => void shown.clipboard.push(text) },
      },
      commands: { executeCommand: async (id) => void shown.commands.push(id) },
    },
  };
}

function loadSdk(mock) {
  const originalLoad = Module._load;
  Module._load = function (request, ...rest) {
    return request === 'vscode' ? mock.vscode : originalLoad.call(this, request, ...rest);
  };
  for (const key of Object.keys(require.cache)) {
    if (key.includes(`${path.sep}out${path.sep}`)) {
      delete require.cache[key];
    }
  }
  try {
    return require('../out/sdk.js');
  } finally {
    Module._load = originalLoad;
  }
}

function fakeContext(declined = false) {
  const values = new Map(declined ? [['crust.sdkPromptDeclined', true]] : []);
  return {
    globalState: { get: (k) => values.get(k), update: async (k, v) => void values.set(k, v) },
    values,
  };
}

const output = { append() {}, appendLine() {}, show() {}, dispose() {} };

test('an SDK folder is told from any other folder', () => {
  const sdk = loadSdk(makeVscode());
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'crust-sdk-'));
  assert.equal(sdk.isSdkFolder(dir), false, 'an empty folder is not an SDK');

  fs.mkdirSync(path.join(dir, 'crates', 'crust'), { recursive: true });
  fs.writeFileSync(path.join(dir, 'crates', 'crust', 'Cargo.toml'), '');
  fs.mkdirSync(path.join(dir, 'bin'), { recursive: true });
  fs.writeFileSync(sdk.launcherIn(dir), '');
  assert.equal(sdk.isSdkFolder(dir), true, 'the framework and the launcher make it one');

  // The real SDK this extension lives in passes too.
  assert.equal(sdk.isSdkFolder(path.join(__dirname, '..', '..')), true);
});

test('the clone goes into a crust folder, without nesting one inside another', () => {
  const sdk = loadSdk(makeVscode());
  assert.equal(sdk.sdkTarget(path.join('/home', 'ada')), path.join('/home', 'ada', 'crust'));
  assert.equal(sdk.sdkTarget(path.join('/home', 'ada', 'crust')), path.join('/home', 'ada', 'crust'));
});

test('the PATH line is the one this platform uses', () => {
  const sdk = loadSdk(makeVscode());
  const line = sdk.pathLine(path.join('/opt', 'crust'));
  if (process.platform === 'win32') {
    assert.match(line, /SetEnvironmentVariable/);
  } else {
    assert.match(line, /^export PATH=/);
  }
  assert.ok(line.includes(path.join('/opt', 'crust', 'bin')), 'it points at bin/');
});

test('the offer is made once, and remembered when declined', async () => {
  const mock = makeVscode({ info: () => 'Not now' });
  const sdk = loadSdk(mock);
  const context = fakeContext();

  await sdk.offerToInstall(context, output);
  assert.equal(mock.shown.infos.length, 1);
  assert.match(mock.shown.infos[0], /Crust was not found/);

  // A second activation says nothing.
  await sdk.offerToInstall(context, output);
  assert.equal(mock.shown.infos.length, 1, 'declining is remembered');

  // `Crust: Install SDK...` asks again anyway.
  await sdk.offerToInstall(context, output, true);
  assert.equal(mock.shown.infos.length, 2);
});

test('Download opens the releases page', async () => {
  const mock = makeVscode({ info: () => 'Download' });
  const sdk = loadSdk(mock);
  await sdk.offerToInstall(fakeContext(), output);
  assert.deepEqual(mock.shown.opened, [sdk.RELEASES_PAGE]);
});

test('pointing at an SDK sets cliPath, and offers the PATH line', async () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'crust-sdk-'));
  const mock = makeVscode({ info: (_m, actions) => actions[0] }); // "Copy PATH command"
  const sdk = loadSdk(mock);
  fs.mkdirSync(path.join(dir, 'bin'), { recursive: true });
  fs.writeFileSync(sdk.launcherIn(dir), '');

  await sdk.useSdk(dir);
  assert.deepEqual(mock.shown.settings, [['cliPath', sdk.launcherIn(dir)]]);
  assert.equal(mock.shown.clipboard[0], sdk.pathLine(dir));
});

test('a folder that is not an SDK is refused', async () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'crust-not-sdk-'));
  const mock = makeVscode({ folder: dir });
  const sdk = loadSdk(mock);

  const chosen = await sdk.locateSdk();
  assert.equal(chosen, undefined);
  assert.ok(mock.shown.errors.some((e) => /does not look like a Crust SDK/.test(e)));
  assert.deepEqual(mock.shown.settings, [], 'and nothing is configured');
});

test('the extension offers to install when no crust is found', async () => {
  // The offer is wired into activation; the command is contributed too.
  const manifest = require('../package.json');
  assert.ok(
    manifest.contributes.commands.some((c) => c.command === 'crust.installSdk'),
    'Crust: Install SDK is in the palette',
  );
  assert.ok(
    manifest.activationEvents.includes('onStartupFinished'),
    'the extension wakes up even with no project open, so it can offer',
  );
  const source = fs.readFileSync(path.join(__dirname, '..', 'src', 'extension.ts'), 'utf8');
  assert.match(source, /if \(!crustInstalled\(\)\) \{\s*\n\s*void offerToInstall\(ctx, output\);/);
});
