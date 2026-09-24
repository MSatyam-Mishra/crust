import * as fs from 'fs';
import * as path from 'path';
import * as vscode from 'vscode';

import { crustExecutable, crustInstalled, disposeTerminals, runCli, runInTerminal } from './cli';
import { installSdk, locateSdk, offerToInstall } from './sdk';
import { CrustDebugAdapterFactory, CrustDebugConfigurationProvider, CrustLaunchConfig, DEBUG_TYPE } from './debug';
import {
  AnalyzerDiagnostic,
  buildTargets,
  createArgs,
  Device,
  filterDiagnostics,
  findMainAttribute,
  isCrustManifest,
  parseDevices,
  parseDiagnostics,
  pickDefaultDevice,
  PLATFORMS,
  manifestDependencies,
  SYNTAXES,
  template,
  TEMPLATES,
  validateOrganization,
  validateProjectName,
} from './logic';

let output: vscode.OutputChannel;
let diagnostics: vscode.DiagnosticCollection;
let deviceStatus: vscode.StatusBarItem;
let context: vscode.ExtensionContext;
let devices: Device[] = [];
let selectedDevice: Device | undefined;
const analyzeState = new Map<string, { running: boolean; again: boolean }>();

const OPEN_MAIN_KEY = 'crust.openMainOnActivate';

// ---------------------------------------------------------------------------
// Projects
// ---------------------------------------------------------------------------

/** Folders containing a Crust crust.yaml. */
async function findProjects(): Promise<string[]> {
  const files = await vscode.workspace.findFiles('**/crust.yaml', '**/{node_modules,target,build,.crust}/**', 50);
  return files
    .map((f) => f.fsPath)
    .filter((f) => {
      try {
        return isCrustManifest(fs.readFileSync(f, 'utf8'));
      } catch {
        return false;
      }
    })
    .map((f) => path.dirname(f));
}

/** The nearest project folder containing `file`. */
function projectOf(file: string): string | undefined {
  let dir = path.dirname(file);
  for (;;) {
    const manifest = path.join(dir, 'crust.yaml');
    if (fs.existsSync(manifest)) {
      try {
        if (isCrustManifest(fs.readFileSync(manifest, 'utf8'))) {
          return dir;
        }
      } catch {
        // ignore unreadable files
      }
    }
    const parent = path.dirname(dir);
    if (parent === dir) {
      return undefined;
    }
    dir = parent;
  }
}

/** The project to act on: the active editor's, the only one, or a picked one. */
async function currentProject(): Promise<string | undefined> {
  const active = vscode.window.activeTextEditor?.document.uri;
  if (active?.scheme === 'file') {
    const p = projectOf(active.fsPath);
    if (p) {
      return p;
    }
  }
  const projects = await findProjects();
  if (projects.length === 0) {
    const choice = await vscode.window.showWarningMessage('No Crust project (crust.yaml) found in this workspace.', 'New Project');
    if (choice) {
      await vscode.commands.executeCommand('crust.newProject');
    }
    return undefined;
  }
  if (projects.length === 1) {
    return projects[0];
  }
  const pick = await vscode.window.showQuickPick(
    projects.map((p) => ({ label: path.basename(p), description: p, path: p })),
    { title: 'Select a Crust project' },
  );
  return pick?.path;
}

async function refreshProjectContext(): Promise<void> {
  const projects = await findProjects();
  await vscode.commands.executeCommand('setContext', 'crust:projectLoaded', projects.length > 0);
  if (projects.length > 0) {
    deviceStatus.show();
  } else {
    deviceStatus.hide();
  }
}

// ---------------------------------------------------------------------------
// CLI helpers
// ---------------------------------------------------------------------------

function ensureCli(): boolean {
  if (crustInstalled()) {
    return true;
  }
  void vscode.window
    .showErrorMessage(
      `The crust command was not found (${crustExecutable()}). Install the SDK, point at one you already have, or set "crust.cliPath" by hand.`,
      'Install Crust',
      'Locate SDK',
      'Open Settings',
    )
    .then((choice) => {
      if (choice === 'Install Crust') {
        return installSdk(output);
      }
      if (choice === 'Locate SDK') {
        return locateSdk();
      }
      if (choice === 'Open Settings') {
        return vscode.commands.executeCommand('workbench.action.openSettings', 'crust.cliPath');
      }
      return undefined;
    });
  return false;
}

/** Runs a crust command with a progress notification; shows output on failure. */
async function runWithProgress(title: string, args: string[], cwd?: string, showOutput = false): Promise<boolean> {
  if (!ensureCli()) {
    return false;
  }
  const result = await vscode.window.withProgress(
    { location: vscode.ProgressLocation.Notification, title, cancellable: true },
    (_progress, token) => runCli(args, cwd, token),
  );
  output.appendLine(`$ crust ${args.join(' ')}${cwd ? `   (in ${cwd})` : ''}`);
  output.append(result.stdout);
  output.append(result.stderr);
  output.appendLine('');
  if (result.code !== 0) {
    output.show(true);
    const firstError = (result.stderr || result.stdout).split(/\r?\n/).find((l) => l.startsWith('error')) ?? 'see the Crust output';
    void vscode.window.showErrorMessage(`crust ${args[0]} failed: ${firstError}`);
    return false;
  }
  if (showOutput) {
    output.show(true);
  }
  return true;
}

// ---------------------------------------------------------------------------
// New project wizard
// ---------------------------------------------------------------------------

async function newProject(): Promise<void> {
  if (!ensureCli()) {
    return;
  }
  const steps = 6;

  const kind = await vscode.window.showQuickPick(
    TEMPLATES.map((t) => ({ label: t.label, detail: t.detail, id: t.id })),
    { title: `Crust: New Project (1/${steps}) — What kind of project?`, ignoreFocusOut: true },
  );
  if (!kind) {
    return;
  }
  const chosen = template(kind.id);

  // Only the two starter applications come in all three syntaxes.
  let syntaxId = 'flutter';
  if (chosen.syntax) {
    const syntax = await vscode.window.showQuickPick(
      SYNTAXES.map((s) => ({ label: s.label, detail: s.detail, id: s.id })),
      { title: `Crust: New Project (2/${steps}) — Which syntax?`, ignoreFocusOut: true },
    );
    if (!syntax) {
      return;
    }
    syntaxId = syntax.id;
  }

  // Target platforms: checkboxes, starting from what this kind of project uses
  // (like the Flutter extension). A package has none, so the step is skipped.
  let platforms: string[] = [];
  if (!chosen.library) {
    const picked = await new Promise<string[] | undefined>((resolve) => {
      const qp = vscode.window.createQuickPick<vscode.QuickPickItem & { id: string }>();
      qp.title = `Crust: New Project (3/${steps}) — Select target platforms`;
      qp.placeholder = 'Space toggles a platform, Enter continues. You can add more later with "Crust: Add Platforms".';
      qp.canSelectMany = true;
      qp.ignoreFocusOut = true;
      qp.items = PLATFORMS.map((p) => ({ label: p.label, detail: p.detail, id: p.id }));
      qp.selectedItems = qp.items.filter((i) => chosen.platforms.includes(i.id));
      let done = false;
      qp.onDidAccept(() => {
        done = true;
        resolve(qp.selectedItems.map((i) => i.id));
        qp.hide();
      });
      qp.onDidHide(() => {
        if (!done) {
          resolve(undefined);
        }
        qp.dispose();
      });
      qp.show();
    });
    if (!picked) {
      return;
    }
    platforms = picked;
  }

  const folders = await vscode.window.showOpenDialog({
    canSelectFolders: true,
    canSelectFiles: false,
    canSelectMany: false,
    openLabel: 'Select a folder to create the project in',
    title: `Crust: New Project (4/${steps}) — Parent folder`,
  });
  if (!folders || folders.length === 0) {
    return;
  }
  const parent = folders[0].fsPath;

  const name = await vscode.window.showInputBox({
    title: `Crust: New Project (5/${steps}) — Project name`,
    prompt: 'Lowercase with underscores, e.g. my_app',
    value: `crust_${kind.id === 'app' ? 'application' : kind.id}_1`,
    ignoreFocusOut: true,
    validateInput: (v) => validateProjectName(v) ?? (fs.existsSync(path.join(parent, v)) ? `A folder named "${v}" already exists there.` : undefined),
  });
  if (!name) {
    return;
  }

  const org = await vscode.window.showInputBox({
    title: `Crust: New Project (6/${steps}) — Organization`,
    prompt: 'Reverse domain used for the Android package and macOS bundle id',
    value: vscode.workspace.getConfiguration('crust').get<string>('newProjectOrganization') || 'com.example',
    ignoreFocusOut: true,
    validateInput: validateOrganization,
  });
  if (!org) {
    return;
  }

  const ok = await runWithProgress(
    `Creating Crust project ${name}...`,
    createArgs({ name, syntax: syntaxId, platforms, org, template: chosen.id }),
    parent,
  );
  if (!ok) {
    return;
  }
  const projectDir = path.join(parent, name);
  await context.globalState.update(OPEN_MAIN_KEY, projectDir);
  const hasFolder = (vscode.workspace.workspaceFolders?.length ?? 0) > 0;
  const newWindow = hasFolder || vscode.workspace.getConfiguration('crust').get<boolean>('openProjectInNewWindow', false);
  await vscode.commands.executeCommand('vscode.openFolder', vscode.Uri.file(projectDir), { forceNewWindow: newWindow });
}

async function addPlatforms(): Promise<void> {
  const project = await currentProject();
  if (!project) {
    return;
  }
  const missing = PLATFORMS.filter((p) => !fs.existsSync(path.join(project, p.id)));
  if (missing.length === 0) {
    void vscode.window.showInformationMessage('This project already has every supported platform folder.');
    return;
  }
  const picked = await vscode.window.showQuickPick(
    missing.map((p) => ({ label: p.label, detail: p.detail, id: p.id, picked: true })),
    { canPickMany: true, title: 'Crust: Add platform folders' },
  );
  if (!picked || picked.length === 0) {
    return;
  }
  const org = vscode.workspace.getConfiguration('crust').get<string>('newProjectOrganization') || 'com.example';
  await runWithProgress('Adding platform folders...', ['create', '.', '--platforms', picked.map((p) => p.id).join(','), '--org', org], project, true);
}

// ---------------------------------------------------------------------------
// Devices
// ---------------------------------------------------------------------------

function updateDeviceStatus(): void {
  if (!selectedDevice) {
    deviceStatus.text = '$(device-desktop) No device';
    deviceStatus.tooltip = 'Crust: select a device to run on';
    return;
  }
  const icon = selectedDevice.category === 'desktop' ? '$(device-desktop)' : '$(device-mobile)';
  deviceStatus.text = `${icon} ${selectedDevice.name}`;
  deviceStatus.tooltip = `Crust: running on ${selectedDevice.name} (${selectedDevice.id}). Click to change.`;
}

async function refreshDevices(): Promise<Device[]> {
  if (!crustInstalled()) {
    return devices;
  }
  const result = await runCli(['devices', '--machine']);
  try {
    devices = parseDevices(result.stdout);
  } catch {
    devices = [];
  }
  selectedDevice = pickDefaultDevice(devices, context.workspaceState.get<string>('crust.device'));
  updateDeviceStatus();
  return devices;
}

async function launchEmulator(id?: string): Promise<void> {
  if (!ensureCli()) {
    return;
  }
  if (!id) {
    const result = await runCli(['emulators', '--machine']);
    let avds: string[] = [];
    try {
      avds = JSON.parse(result.stdout || '[]');
    } catch {
      // no emulators
    }
    if (avds.length === 0) {
      void vscode.window.showInformationMessage('No Android emulators found. Create one in Android Studio (Device Manager).');
      return;
    }
    id = await vscode.window.showQuickPick(avds, { title: 'Launch an Android emulator' });
    if (!id) {
      return;
    }
  }
  const before = new Set((await refreshDevices()).map((d) => d.id));
  await runCli(['emulators', '--launch', id]);
  await vscode.window.withProgress(
    { location: vscode.ProgressLocation.Notification, title: `Starting emulator ${id}...`, cancellable: true },
    async (_p, token) => {
      for (let i = 0; i < 60 && !token.isCancellationRequested; i++) {
        await new Promise((r) => setTimeout(r, 3000));
        const now = await refreshDevices();
        const fresh = now.find((d) => !before.has(d.id) && d.platform === 'android');
        if (fresh) {
          selectedDevice = fresh;
          await context.workspaceState.update('crust.device', fresh.id);
          updateDeviceStatus();
          return;
        }
      }
    },
  );
}

async function selectDevice(): Promise<void> {
  if (!ensureCli()) {
    return;
  }
  const current = await refreshDevices();
  const emulatorResult = await runCli(['emulators', '--machine']);
  let avds: string[] = [];
  try {
    avds = JSON.parse(emulatorResult.stdout || '[]');
  } catch {
    // no Android SDK
  }
  type Item = vscode.QuickPickItem & { device?: Device; emulator?: string; refresh?: boolean };
  const items: Item[] = current.map((d) => ({
    label: `${d.category === 'desktop' ? '$(device-desktop)' : '$(device-mobile)'} ${d.name}`,
    description: d.id === selectedDevice?.id ? `${d.id} • current` : d.id,
    device: d,
  }));
  if (avds.length > 0) {
    items.push({ label: 'Emulators', kind: vscode.QuickPickItemKind.Separator });
    for (const avd of avds) {
      items.push({ label: `$(vm) Start ${avd}`, description: 'Android emulator', emulator: avd });
    }
  }
  items.push({ label: '', kind: vscode.QuickPickItemKind.Separator }, { label: '$(refresh) Refresh devices', refresh: true });
  const pick = await vscode.window.showQuickPick(items, { title: 'Crust: Select a device' });
  if (!pick) {
    return;
  }
  if (pick.refresh) {
    return selectDevice();
  }
  if (pick.emulator) {
    return launchEmulator(pick.emulator);
  }
  if (pick.device) {
    selectedDevice = pick.device;
    await context.workspaceState.update('crust.device', pick.device.id);
    updateDeviceStatus();
  }
}

/** Starts the app in a Crust debug session (Debug Console output, toolbar with Restart / Stop). */
async function runApp(release: boolean): Promise<void> {
  const project = await currentProject();
  if (!project || !ensureCli()) {
    return;
  }
  if (!selectedDevice) {
    await refreshDevices();
  }
  await vscode.workspace.saveAll(false);
  const config: CrustLaunchConfig = {
    name: release ? 'Crust (release mode)' : 'Crust',
    type: DEBUG_TYPE,
    request: 'launch',
    cwd: project,
    deviceId: selectedDevice?.id ?? 'desktop',
    release,
  };
  await vscode.debug.startDebugging(vscode.workspace.getWorkspaceFolder(vscode.Uri.file(project)), config, { noDebug: true });
}

let restarting = false;

/**
 * The devtools each have a key in the attached `crust run` session; these are
 * the ones the toolbar and the command palette offer.
 */
export const DEVTOOLS_COMMANDS: { id: string; key: string; label: string; detail: string }[] = [
  { id: 'crust.toggleDebugPaint', key: 'p', label: 'Debug Paint', detail: 'Outline every widget' },
  { id: 'crust.togglePerformanceOverlay', key: 'P', label: 'Performance Overlay', detail: 'Frame times, drawn over the app' },
  { id: 'crust.toggleInspector', key: 'i', label: 'Widget Inspector', detail: 'Tap the app to select a widget' },
  { id: 'crust.toggleRepaintRainbow', key: 'b', label: 'Repaint Rainbow', detail: 'Colour widgets as they repaint' },
  { id: 'crust.toggleSlowAnimations', key: 'S', label: 'Slow Animations', detail: 'Run animations five times slower' },
  { id: 'crust.dumpWidgetTree', key: 't', label: 'Dump Widget Tree', detail: 'Print the tree to the Debug Console' },
  { id: 'crust.frameStats', key: 'f', label: 'Frame Statistics', detail: 'Frames per second, build and paint times' },
  { id: 'crust.showSelection', key: 'l', label: 'Show Selected Widget', detail: 'Describe what the inspector selected' },
  { id: 'crust.listWindows', key: 'W', label: 'List Windows', detail: 'Every window the app has open' },
];

/**
 * Types one devtools key into the running session. Returns false when no Crust
 * app is running, or when it has not finished starting.
 */
async function sendDevtoolsKey(key: string): Promise<boolean> {
  const session = vscode.debug.activeDebugSession;
  if (session?.type !== DEBUG_TYPE) {
    return false;
  }
  try {
    const answer = (await session.customRequest('crust.key', { key })) as { sent?: boolean } | undefined;
    return answer?.sent !== false;
  } catch {
    return false;
  }
}

/** Runs a devtools key, and says so when there is nothing to send it to. */
async function devtools(key: string, label: string): Promise<void> {
  if (!(await sendDevtoolsKey(key))) {
    void vscode.window.showWarningMessage(`Crust: start the app before using ${label}.`);
  }
}

/** Saves everything and rebuilds the changed code into the running app. */
async function hotReload(): Promise<void> {
  if (vscode.debug.activeDebugSession?.type !== DEBUG_TYPE) {
    return runApp(false);
  }
  restarting = true;
  try {
    await vscode.workspace.saveAll(false);
  } finally {
    restarting = false;
  }
  await devtools('r', 'Hot Reload');
}

/** Resets the running app's widget state, without rebuilding it. */
async function hotRestart(): Promise<void> {
  if (vscode.debug.activeDebugSession?.type !== DEBUG_TYPE) {
    return runApp(false);
  }
  await devtools('R', 'Hot Restart');
}

/** The full list of devtools, for the toolbar's "..." button. */
async function devtoolsMenu(): Promise<void> {
  const pick = await vscode.window.showQuickPick(
    DEVTOOLS_COMMANDS.map((c) => ({ label: c.label, detail: c.detail, key: c.key })),
    { title: 'Crust: Debug Tools' },
  );
  if (pick) {
    await devtools(pick.key, pick.label);
  }
}

/** rust-analyzer needs the Cargo.toml that `crust pkg get` generates from crust.yaml. */
async function prepareRustProjects(): Promise<void> {
  if (!crustInstalled()) {
    return;
  }
  for (const project of await findProjects()) {
    const cargo = path.join(project, 'Cargo.toml');
    const manifest = path.join(project, 'crust.yaml');
    const stale = !fs.existsSync(cargo) || fs.statSync(manifest).mtimeMs > fs.statSync(cargo).mtimeMs;
    if (stale) {
      await vscode.window.withProgress(
        { location: vscode.ProgressLocation.Window, title: '$(sync~spin) crust pkg get' },
        () => runCli(['pkg', 'get'], project),
      );
    }
  }
}

// ---------------------------------------------------------------------------
// Analyzer (lints) → Problems panel
// ---------------------------------------------------------------------------

function toDiagnostic(d: AnalyzerDiagnostic): vscode.Diagnostic {
  const range = new vscode.Range(
    Math.max(0, d.line - 1),
    Math.max(0, d.column - 1),
    Math.max(0, d.end_line - 1),
    Math.max(0, d.end_column - 1),
  );
  const severity =
    d.severity === 'error'
      ? vscode.DiagnosticSeverity.Error
      : d.severity === 'warning'
        ? vscode.DiagnosticSeverity.Warning
        : vscode.DiagnosticSeverity.Information;
  const diagnostic = new vscode.Diagnostic(range, d.message, severity);
  diagnostic.source = d.source === 'crust' ? 'crust' : `crust (${d.source})`;
  if (d.code) {
    diagnostic.code = d.code;
  }
  return diagnostic;
}

async function analyze(project: string, interactive: boolean): Promise<void> {
  if (!crustInstalled()) {
    if (interactive) {
      ensureCli();
    }
    return;
  }
  const state = analyzeState.get(project) ?? { running: false, again: false };
  analyzeState.set(project, state);
  if (state.running) {
    state.again = true;
    return;
  }
  state.running = true;
  try {
    const run = () => runCli(['analyze', '--machine'], project);
    const result = interactive
      ? await vscode.window.withProgress({ location: vscode.ProgressLocation.Notification, title: 'Analyzing...' }, run)
      : await vscode.window.withProgress({ location: vscode.ProgressLocation.Window, title: '$(sync~spin) crust analyze' }, run);
    let found: AnalyzerDiagnostic[];
    try {
      found = parseDiagnostics(result.stdout);
    } catch {
      output.appendLine(result.stdout + result.stderr);
      return;
    }
    const mode = vscode.workspace.getConfiguration('crust').get<string>('analyzer.rustDiagnostics', 'auto');
    const hasRustAnalyzer = vscode.extensions.getExtension('rust-lang.rust-analyzer') !== undefined;
    const shown = filterDiagnostics(found, mode, hasRustAnalyzer);

    // Replace this project's previous diagnostics.
    diagnostics.forEach((uri) => {
      if (uri.fsPath.startsWith(project + path.sep)) {
        diagnostics.delete(uri);
      }
    });
    const byFile = new Map<string, vscode.Diagnostic[]>();
    for (const d of shown) {
      const file = path.join(project, d.file);
      byFile.set(file, [...(byFile.get(file) ?? []), toDiagnostic(d)]);
    }
    for (const [file, list] of byFile) {
      diagnostics.set(vscode.Uri.file(file), list);
    }
    if (interactive) {
      const summary = shown.length === 0 ? 'No issues found!' : `${shown.length} issue${shown.length === 1 ? '' : 's'} found.`;
      void vscode.window.showInformationMessage(`Crust: ${summary}`);
      if (shown.length > 0) {
        void vscode.commands.executeCommand('workbench.actions.view.problems');
      }
    }
  } finally {
    state.running = false;
    if (state.again) {
      state.again = false;
      void analyze(project, false);
    }
  }
}

// ---------------------------------------------------------------------------
// CodeLens: Run above #[crust::main]
// ---------------------------------------------------------------------------

class RunCodeLensProvider implements vscode.CodeLensProvider {
  private readonly changed = new vscode.EventEmitter<void>();
  readonly onDidChangeCodeLenses = this.changed.event;

  refresh(): void {
    this.changed.fire();
  }

  provideCodeLenses(doc: vscode.TextDocument): vscode.CodeLens[] {
    if (!vscode.workspace.getConfiguration('crust').get<boolean>('showRunCodeLens', true) || !projectOf(doc.uri.fsPath)) {
      return [];
    }
    const line = findMainAttribute(doc.getText());
    if (line === undefined) {
      return [];
    }
    const range = new vscode.Range(line, 0, line, 0);
    const device = selectedDevice ? ` on ${selectedDevice.name}` : '';
    return [
      new vscode.CodeLens(range, { title: `$(play) Run${device}`, command: 'crust.run' }),
      new vscode.CodeLens(range, { title: 'Run (release)', command: 'crust.runRelease' }),
      new vscode.CodeLens(range, { title: 'Select device', command: 'crust.selectDevice' }),
    ];
  }
}

// ---------------------------------------------------------------------------
// Activation
// ---------------------------------------------------------------------------

function projectCommand(fn: (project: string) => Promise<unknown> | unknown): () => Promise<void> {
  return async () => {
    const project = await currentProject();
    if (project) {
      await fn(project);
    }
  };
}

export async function activate(ctx: vscode.ExtensionContext): Promise<void> {
  context = ctx;
  output = vscode.window.createOutputChannel('Crust');
  diagnostics = vscode.languages.createDiagnosticCollection('crust');
  deviceStatus = vscode.window.createStatusBarItem(vscode.StatusBarAlignment.Right, 100);
  deviceStatus.command = 'crust.selectDevice';
  updateDeviceStatus();
  const codeLens = new RunCodeLensProvider();

  const register = (id: string, fn: (...args: unknown[]) => unknown) => ctx.subscriptions.push(vscode.commands.registerCommand(id, fn));

  register('crust.newProject', newProject);
  register('crust.addPlatforms', addPlatforms);
  register('crust.run', () => runApp(false));
  register('crust.runRelease', () => runApp(true));
  register('crust.selectDevice', async () => {
    await selectDevice();
    codeLens.refresh();
  });
  register('crust.launchEmulator', () => launchEmulator());
  register('crust.hotReload', hotReload);
  register('crust.hotRestart', hotRestart);
  register('crust.devtools', devtoolsMenu);
  for (const command of DEVTOOLS_COMMANDS) {
    register(command.id, () => devtools(command.key, command.label));
  }
  register('crust.runInTerminal', projectCommand((project) => runInTerminal(['run', '-d', selectedDevice?.id ?? 'desktop'], project)));
  register(
    'crust.build',
    projectCommand(async (project) => {
      const target = await vscode.window.showQuickPick(
        buildTargets(process.platform).map((t) => ({ label: t.label, detail: t.detail, args: t.args })),
        { title: 'Crust: What do you want to build?' },
      );
      if (target) {
        runInTerminal(target.args, project);
      }
    }),
  );
  register('crust.test', projectCommand((project) => runInTerminal(['test'], project)));
  register('crust.analyze', projectCommand((project) => analyze(project, true)));
  register('crust.format', projectCommand((project) => runWithProgress('Formatting...', ['format'], project)));
  register('crust.getPackages', projectCommand((project) => runWithProgress('Running crust pkg get...', ['pkg', 'get'], project)));
  register('crust.upgradePackages', projectCommand((project) => runWithProgress('Upgrading packages...', ['pkg', 'upgrade'], project, true)));
  register(
    'crust.upgradePackagesMajor',
    projectCommand((project) => runWithProgress('Upgrading packages (major versions)...', ['pkg', 'upgrade', '--major-versions'], project, true)),
  );
  register('crust.outdatedPackages', projectCommand((project) => runWithProgress('Checking for newer versions...', ['pkg', 'outdated'], project, true)));
  const addDependency = (dev: boolean) =>
    projectCommand(async (project) => {
      const pkg = await vscode.window.showInputBox({
        title: dev ? 'Crust: Add Dev Dependency' : 'Crust: Add Dependency',
        prompt: 'Crate name (latest version) or name:version, e.g. serde or rand:^0.8.5',
        validateInput: (v) => (/^[A-Za-z0-9_-]+(:.+)?$/.test(v.trim()) ? undefined : 'Enter a crate name, optionally with :version'),
      });
      if (pkg) {
        await runWithProgress(`Adding ${pkg}...`, ['pkg', 'add', pkg.trim(), ...(dev ? ['--dev'] : [])], project);
      }
    });
  register('crust.addDependency', addDependency(false));
  register('crust.addDevDependency', addDependency(true));
  register(
    'crust.removeDependency',
    projectCommand(async (project) => {
      const text = fs.readFileSync(path.join(project, 'crust.yaml'), 'utf8');
      const deps = manifestDependencies(text).filter((d) => d.name !== 'crust');
      if (deps.length === 0) {
        void vscode.window.showInformationMessage('No dependencies to remove.');
        return;
      }
      const pick = await vscode.window.showQuickPick(
        deps.map((d) => ({ label: d.name, description: d.dev ? 'dev dependency' : '', dep: d })),
        { title: 'Crust: Remove dependency' },
      );
      if (pick) {
        await runWithProgress(`Removing ${pick.dep.name}...`, ['pkg', 'remove', pick.dep.name, ...(pick.dep.dev ? ['--dev'] : [])], project);
      }
    }),
  );
  register(
    'crust.icons',
    projectCommand(async (project) => {
      const file = await vscode.window.showOpenDialog({
        canSelectMany: false,
        filters: { 'PNG image': ['png'] },
        openLabel: 'Use as app icon',
        title: 'Select a square PNG (1024px recommended)',
      });
      if (file?.[0]) {
        await runWithProgress('Generating app icons...', ['icons', file[0].fsPath], project, true);
      }
    }),
  );
  register('crust.clean', projectCommand((project) => runWithProgress('Cleaning...', ['clean'], project)));
  register('crust.doctor', () => runWithProgress('Running crust doctor...', ['doctor'], undefined, true));
  register('crust.upgradeSdk', () => runInTerminal(['upgrade'], process.cwd()));
  register('crust.installSdk', () => offerToInstall(ctx, output, true));

  ctx.subscriptions.push(
    vscode.debug.registerDebugConfigurationProvider(
      DEBUG_TYPE,
      new CrustDebugConfigurationProvider(currentProject, () => selectedDevice?.id),
    ),
    // "Run and Debug" dropdown entries for every connected device, without a launch.json.
    vscode.debug.registerDebugConfigurationProvider(
      DEBUG_TYPE,
      {
        provideDebugConfigurations: () =>
          devices.map((d) => ({ name: `Crust: ${d.name}`, type: DEBUG_TYPE, request: 'launch', deviceId: d.id })),
      },
      vscode.DebugConfigurationProviderTriggerKind.Dynamic,
    ),
    vscode.debug.registerDebugAdapterDescriptorFactory(DEBUG_TYPE, new CrustDebugAdapterFactory(crustExecutable)),
    output,
    diagnostics,
    deviceStatus,
    vscode.languages.registerCodeLensProvider({ language: 'rust', scheme: 'file' }, codeLens),
    vscode.workspace.onDidSaveTextDocument(async (doc) => {
      const project = projectOf(doc.uri.fsPath);
      if (!project) {
        return;
      }
      const config = vscode.workspace.getConfiguration('crust');
      if (path.basename(doc.uri.fsPath) === 'crust.yaml') {
        await refreshProjectContext();
        if (config.get<boolean>('runPubGetOnPubspecChanges', true) && crustInstalled()) {
          const result = await vscode.window.withProgress(
            { location: vscode.ProgressLocation.Window, title: '$(sync~spin) crust pkg get' },
            () => runCli(['pkg', 'get'], project),
          );
          if (result.code !== 0) {
            output.append(result.stdout + result.stderr);
            void vscode.window.showErrorMessage('crust pkg get failed — see the Crust output.');
          }
        }
      }
      if (config.get<boolean>('analyzeOnSave', true) && (doc.languageId === 'rust' || path.basename(doc.uri.fsPath) === 'crust.yaml' || doc.uri.fsPath.endsWith('AndroidManifest.xml'))) {
        void analyze(project, false);
      }
      if (
        !restarting &&
        doc.languageId === 'rust' &&
        config.get<boolean>('hotRestartOnSave', false) &&
        vscode.debug.activeDebugSession?.type === DEBUG_TYPE
      ) {
        // The file was just saved, so the code is already on disk: reload it.
        void devtools('r', 'Hot Reload');
      }
    }),
    vscode.workspace.onDidChangeWorkspaceFolders(() => refreshProjectContext()),
    vscode.workspace.onDidChangeConfiguration((e) => {
      if (e.affectsConfiguration('crust')) {
        codeLens.refresh();
      }
    }),
    { dispose: disposeTerminals },
  );

  await refreshProjectContext();
  void refreshDevices().then(() => codeLens.refresh());
  void prepareRustProjects();

  // Nothing here works without the SDK, so offer to fetch it — once, the way
  // the Flutter extension does, with `Crust: Install SDK...` to ask again.
  if (!crustInstalled()) {
    void offerToInstall(ctx, output);
  }

  // Open lib/main.rs of a project we just created (the window reloaded).
  const justCreated = ctx.globalState.get<string>(OPEN_MAIN_KEY);
  if (justCreated && vscode.workspace.workspaceFolders?.some((f) => f.uri.fsPath === justCreated)) {
    await ctx.globalState.update(OPEN_MAIN_KEY, undefined);
    const main = path.join(justCreated, 'lib', 'main.rs');
    if (fs.existsSync(main)) {
      await vscode.window.showTextDocument(vscode.Uri.file(main));
    }
  }

  if (!crustInstalled() && (await findProjects()).length > 0) {
    ensureCli();
  }
}

export function deactivate(): void {
  disposeTerminals();
}
