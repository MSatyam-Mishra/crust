// Activates the extension against a mocked `vscode` module and drives the
// New Project wizard end to end with the real crust CLI (when installed).
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('fs');
const os = require('os');
const path = require('path');
const Module = require('module');

const manifest = require('../package.json');

function makeVscode(options) {
  const registered = new Map();
  const executed = [];
  const context = new Map();
  const shown = { errors: [], infos: [], quickPicks: [] };
  const disposable = { dispose() {} };
  const event = () => disposable;

  class EventEmitter {
    constructor() {
      this.event = () => disposable;
    }
    fire() {}
  }
  class Range {
    constructor(a, b, c, d) {
      Object.assign(this, { a, b, c, d });
    }
  }
  class Diagnostic {
    constructor(range, message, severity) {
      Object.assign(this, { range, message, severity });
    }
  }
  const config = { 'crust.cliPath': options.cliPath, ...options.config };

  const vscode = {
    EventEmitter,
    Range,
    Diagnostic,
    CodeLens: class {},
    DiagnosticSeverity: { Error: 0, Warning: 1, Information: 2 },
    ProgressLocation: { Notification: 15, Window: 10 },
    StatusBarAlignment: { Right: 2 },
    QuickPickItemKind: { Separator: -1 },
    Uri: { file: (p) => ({ fsPath: p, scheme: 'file' }) },
    workspace: {
      workspaceFolders: options.workspaceFolders ?? [],
      getConfiguration: (section) => ({
        get: (key, def) => {
          const v = config[`${section}.${key}`];
          return v === undefined ? def : v;
        },
      }),
      findFiles: async () => (options.manifests ?? []).map((p) => ({ fsPath: p })),
      onDidSaveTextDocument: event,
      onDidChangeWorkspaceFolders: event,
      onDidChangeConfiguration: event,
      saveAll: async () => true,
      getWorkspaceFolder: () => undefined,
    },
    window: {
      activeTextEditor: undefined,
      createOutputChannel: () => ({ append() {}, appendLine() {}, show() {}, dispose() {} }),
      createStatusBarItem: () => ({ show() {}, hide() {}, dispose() {} }),
      createTerminal: () => ({ show() {}, sendText() {}, dispose() {} }),
      showErrorMessage: async (m) => {
        shown.errors.push(m);
      },
      showWarningMessage: async () => undefined,
      showInformationMessage: async (m) => {
        shown.infos.push(m);
      },
      showQuickPick: async (items, opts) => {
        shown.quickPicks.push(opts?.title);
        return options.answers.quickPick(items, opts);
      },
      createQuickPick: () => {
        const handlers = {};
        const qp = {
          items: [],
          selectedItems: [],
          onDidAccept: (h) => (handlers.accept = h),
          onDidHide: (h) => (handlers.hide = h),
          show: () => {
            shown.quickPicks.push(qp.title);
            assert.equal(qp.canSelectMany, true, 'platform picker must use checkboxes');
            // The platforms this kind of project is for start checked, like the
            // Flutter extension checks them all for an application.
            assert.deepEqual(
              qp.selectedItems.map((i) => i.id),
              options.answers.checked ?? qp.items.map((i) => i.id),
            );
            qp.selectedItems = options.answers.platforms(qp.items);
            setImmediate(() => handlers.accept());
          },
          hide: () => handlers.hide && handlers.hide(),
          dispose() {},
        };
        return qp;
      },
      showOpenDialog: async () => [{ fsPath: options.answers.folder }],
      showInputBox: async (opts) => {
        const value = options.answers.input(opts);
        const error = opts.validateInput?.(value);
        assert.equal(error, undefined, `input "${value}" rejected: ${error}`);
        return value;
      },
      showTextDocument: async () => undefined,
      withProgress: async (_opts, task) => task({ report() {} }, { isCancellationRequested: false, onCancellationRequested: () => disposable }),
    },
    commands: {
      registerCommand: (id, fn) => {
        registered.set(id, fn);
        return disposable;
      },
      executeCommand: async (id, ...args) => {
        executed.push([id, ...args]);
        if (id === 'setContext') {
          context.set(args[0], args[1]);
        } else if (registered.has(id)) {
          return registered.get(id)(...args);
        }
      },
    },
    languages: {
      createDiagnosticCollection: () => ({ set() {}, delete() {}, forEach() {}, dispose() {} }),
      registerCodeLensProvider: () => disposable,
    },
    extensions: { getExtension: () => undefined },
    DebugAdapterInlineImplementation: class {
      constructor(adapter) {
        this.adapter = adapter;
      }
    },
    DebugConfigurationProviderTriggerKind: { Initial: 1, Dynamic: 2 },
    debug: {
      activeDebugSession: undefined,
      providers: [],
      registerDebugConfigurationProvider(type, provider, trigger) {
        this.providers.push({ type, provider, trigger });
        return disposable;
      },
      registerDebugAdapterDescriptorFactory: (type, factory) => {
        vscode.debug.factory = { type, factory };
        return disposable;
      },
      startDebugging: async (folder, config, opts) => {
        executed.push(['startDebugging', config, opts]);
        return true;
      },
    },
  };
  return { vscode, registered, executed, context, shown };
}

function loadExtension(mock) {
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
    return require('../out/extension.js');
  } finally {
    Module._load = originalLoad;
  }
}

function fakeContext() {
  const state = () => {
    const m = new Map();
    return { get: (k) => m.get(k), update: async (k, v) => void m.set(k, v) };
  };
  return { subscriptions: [], globalState: state(), workspaceState: state() };
}

function findCrust() {
  const exe = process.platform === 'win32' ? 'crust.exe' : 'crust';
  const candidates = [
    // The SDK this extension lives in, so the test exercises the CLI in the
    // repository rather than whichever one happens to be installed.
    path.join(__dirname, '..', '..', 'target', 'release', exe),
    path.join(__dirname, '..', '..', 'bin', 'cache', exe),
    ...(process.env.PATH ?? '').split(path.delimiter).map((d) => path.join(d, exe)),
    path.join(os.homedir(), '.cargo', 'bin', exe),
  ];
  return candidates.find((c) => c && fs.existsSync(c));
}

test('activation registers every contributed command', async () => {
  const project = fs.mkdtempSync(path.join(os.tmpdir(), 'crust-ext-'));
  fs.writeFileSync(path.join(project, 'crust.yaml'), 'name: demo\ndependencies:\n  crust:\n    sdk: crust\n');
  const mock = makeVscode({ cliPath: path.join(project, 'missing-crust'), manifests: [path.join(project, 'crust.yaml')], answers: {} });
  const ext = loadExtension(mock);
  const ctx = fakeContext();
  await ext.activate(ctx);
  const contributed = manifest.contributes.commands.map((c) => c.command);
  for (const id of contributed) {
    assert.ok(mock.registered.has(id), `${id} is contributed but not registered`);
  }
  for (const id of mock.registered.keys()) {
    assert.ok(contributed.includes(id), `${id} is registered but not in package.json`);
  }
  assert.equal(mock.context.get('crust:projectLoaded'), true);
  // The crust debug type is registered, so F5 on a .rs file runs the app.
  assert.equal(mock.vscode.debug.factory.type, 'crust');
  const resolver = mock.vscode.debug.providers.find((p) => p.trigger === undefined).provider;
  const resolved = await resolver.resolveDebugConfiguration(undefined, {});
  assert.equal(resolved.type, 'crust');
  assert.equal(resolved.request, 'launch');
  assert.equal(resolved.cwd, project);
  assert.equal(resolved.deviceId, 'desktop');
  // The CLI path doesn't exist, so the user is offered a way to get one.
  assert.ok(mock.shown.errors.some((e) => /crust command was not found/.test(e)));
  ext.deactivate();
  fs.rmSync(project, { recursive: true, force: true });
});

test('Run starts a crust debug session on the selected device', async () => {
  const project = fs.mkdtempSync(path.join(os.tmpdir(), 'crust-ext-'));
  fs.writeFileSync(path.join(project, 'crust.yaml'), 'name: demo\ndependencies:\n  crust:\n    sdk: crust\n');
  fs.writeFileSync(path.join(project, 'Cargo.toml'), '');
  // Any existing executable stands in for the CLI (its output is ignored here).
  const mock = makeVscode({ cliPath: process.execPath, manifests: [path.join(project, 'crust.yaml')], answers: {} });
  const ext = loadExtension(mock);
  await ext.activate(fakeContext());
  await mock.registered.get('crust.run')();
  const started = mock.executed.find(([id]) => id === 'startDebugging');
  assert.ok(started, 'no debug session started');
  assert.equal(started[1].type, 'crust');
  assert.equal(started[1].cwd, project);
  assert.equal(started[1].release, false);
  assert.deepEqual(started[2], { noDebug: true });
  ext.deactivate();
  fs.rmSync(project, { recursive: true, force: true });
});

test('every command referenced by menus exists', () => {
  const ids = new Set(manifest.contributes.commands.map((c) => c.command));
  for (const [menu, entries] of Object.entries(manifest.contributes.menus)) {
    for (const e of entries) {
      assert.ok(ids.has(e.command), `${menu} references unknown ${e.command}`);
    }
  }
});

const crust = findCrust();

test('New Project wizard creates a project with the checked platforms', { skip: !crust && 'crust CLI not installed' }, async () => {
  const parent = fs.mkdtempSync(path.join(os.tmpdir(), 'crust-wizard-'));
  const mock = makeVscode({
    cliPath: crust,
    answers: {
      // First the kind of project, then the syntax.
      quickPick: (items) => items.find((i) => i.id === 'app') ?? items.find((i) => i.id === 'swift'),
      platforms: (items) => items.filter((i) => i.id === 'android' || i.id === 'linux'),
      folder: parent,
      input: (opts) => (/name/i.test(opts.title) ? 'wizard_app' : 'dev.crust.tests'),
    },
  });
  const ext = loadExtension(mock);
  await ext.activate(fakeContext());
  await mock.registered.get('crust.newProject')();

  const project = path.join(parent, 'wizard_app');
  assert.deepEqual(mock.shown.errors, []);
  assert.ok(fs.existsSync(path.join(project, 'crust.yaml')), 'crust.yaml created');
  assert.match(fs.readFileSync(path.join(project, 'lib', 'main.rs'), 'utf8'), /swift!/);
  assert.ok(fs.existsSync(path.join(project, 'android')), 'android/ created');
  assert.ok(fs.existsSync(path.join(project, 'linux')), 'linux/ created');
  assert.ok(!fs.existsSync(path.join(project, 'windows')), 'windows/ not created');
  assert.ok(!fs.existsSync(path.join(project, 'macos')), 'macos/ not created');
  const manifestXml = fs.readFileSync(path.join(project, 'android', 'app', 'src', 'main', 'AndroidManifest.xml'), 'utf8');
  assert.match(manifestXml, /dev\.crust\.tests\.wizard_app/);
  const open = mock.executed.find(([id]) => id === 'vscode.openFolder');
  assert.equal(open[1].fsPath, project);
  ext.deactivate();
  fs.rmSync(parent, { recursive: true, force: true });
});

test('New Project wizard creates a package without asking about platforms', { skip: !crust && 'crust CLI not installed' }, async () => {
  const parent = fs.mkdtempSync(path.join(os.tmpdir(), 'crust-wizard-pkg-'));
  const mock = makeVscode({
    cliPath: crust,
    answers: {
      quickPick: (items) => items.find((i) => i.id === 'package'),
      // A package has no platform folders, so this picker must never open.
      platforms: () => assert.fail('a package should not ask about platforms'),
      folder: parent,
      input: (opts) => (/name/i.test(opts.title) ? 'wizard_widgets' : 'dev.crust.tests'),
    },
  });
  const ext = loadExtension(mock);
  await ext.activate(fakeContext());
  await mock.registered.get('crust.newProject')();

  const project = path.join(parent, 'wizard_widgets');
  assert.deepEqual(mock.shown.errors, []);
  assert.ok(fs.existsSync(path.join(project, 'lib', 'lib.rs')), 'lib/lib.rs created');
  assert.ok(!fs.existsSync(path.join(project, 'lib', 'main.rs')), 'a package has no app');
  for (const platform of ['android', 'windows', 'linux', 'macos']) {
    assert.ok(!fs.existsSync(path.join(project, platform)), `${platform}/ not created`);
  }
  // The syntax question is skipped too: this template has only one.
  assert.ok(!mock.shown.quickPicks.some((t) => /which syntax/i.test(t ?? '')), 'no syntax step');
  ext.deactivate();
  fs.rmSync(parent, { recursive: true, force: true });
});
