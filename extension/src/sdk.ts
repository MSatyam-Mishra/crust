// Getting the Crust SDK onto a machine that does not have it.
//
// The Flutter extension asks, once, when it finds no SDK, and offers to fetch
// one rather than sending you to a web page. This does the same: clone the SDK
// from git, let its own launcher build the `crust` command, and point the
// extension's `crust.cliPath` at it.
import * as cp from 'child_process';
import * as fs from 'fs';
import * as os from 'os';
import * as path from 'path';
import * as vscode from 'vscode';

export const SDK_REPOSITORY = 'https://github.com/MSatyam-Mishra/crust.git';
export const RELEASES_PAGE = 'https://github.com/MSatyam-Mishra/crust/releases';

/** Remembers that the offer was declined, so it is made once and not again. */
const DECLINED = 'crust.sdkPromptDeclined';

/** The launcher inside an SDK folder, which is what `crust.cliPath` points at. */
export function launcherIn(sdk: string): string {
  return path.join(sdk, 'bin', process.platform === 'win32' ? 'crust.bat' : 'crust');
}

/** Whether a folder really is a Crust SDK, rather than any folder at all. */
export function isSdkFolder(folder: string): boolean {
  return fs.existsSync(path.join(folder, 'crates', 'crust', 'Cargo.toml')) && fs.existsSync(launcherIn(folder));
}

/** Where a clone should go by default: `crust` inside the chosen folder. */
export function sdkTarget(parent: string): string {
  return path.basename(parent) === 'crust' ? parent : path.join(parent, 'crust');
}

/** The line that puts an SDK on the PATH, for the shell this machine uses. */
export function pathLine(sdk: string): string {
  const bin = path.join(sdk, 'bin');
  return process.platform === 'win32'
    ? `[Environment]::SetEnvironmentVariable("Path", $env:Path + ";${bin}", "User")`
    : `export PATH="$PATH:${bin}"`;
}

function hasGit(): boolean {
  const probe = cp.spawnSync('git', ['--version'], { windowsHide: true });
  return probe.status === 0;
}

function run(command: string, args: string[], cwd: string, token?: vscode.CancellationToken): Promise<{ code: number; output: string }> {
  return new Promise((resolve) => {
    const child = cp.spawn(command, args, { cwd, windowsHide: true, env: process.env });
    let output = '';
    child.stdout?.on('data', (d) => (output += d.toString()));
    child.stderr?.on('data', (d) => (output += d.toString()));
    token?.onCancellationRequested(() => child.kill());
    child.on('error', (e) => resolve({ code: -1, output: output + String(e) }));
    child.on('close', (code) => resolve({ code: code ?? -1, output }));
  });
}

/**
 * Clones the SDK, builds its command, and points the extension at it.
 * Returns the SDK folder, or undefined if it did not happen.
 */
export async function installSdk(output: vscode.OutputChannel): Promise<string | undefined> {
  if (!hasGit()) {
    const choice = await vscode.window.showErrorMessage(
      'Installing Crust this way needs git, which was not found. Download an SDK archive instead?',
      'Open Downloads',
      'Cancel',
    );
    if (choice === 'Open Downloads') {
      void vscode.env.openExternal(vscode.Uri.parse(RELEASES_PAGE));
    }
    return undefined;
  }

  const picked = await vscode.window.showOpenDialog({
    canSelectFolders: true,
    canSelectFiles: false,
    canSelectMany: false,
    defaultUri: vscode.Uri.file(os.homedir()),
    openLabel: 'Install Crust here',
    title: 'Where should the Crust SDK live?',
  });
  if (!picked?.[0]) {
    return undefined;
  }

  const sdk = sdkTarget(picked[0].fsPath);
  if (fs.existsSync(sdk) && fs.readdirSync(sdk).length > 0) {
    if (isSdkFolder(sdk)) {
      await useSdk(sdk);
      return sdk;
    }
    void vscode.window.showErrorMessage(`${sdk} already exists and is not a Crust SDK. Choose another folder.`);
    return undefined;
  }

  const done = await vscode.window.withProgress(
    { location: vscode.ProgressLocation.Notification, title: 'Installing Crust', cancellable: true },
    async (progress, token) => {
      progress.report({ message: 'downloading the SDK...' });
      const clone = await run('git', ['clone', '--depth', '1', SDK_REPOSITORY, sdk], path.dirname(sdk), token);
      output.append(clone.output);
      if (clone.code !== 0) {
        return false;
      }
      // The launcher builds the command on its first run, and installs Rust
      // first if the machine has none. It is the slow part, so it is said.
      progress.report({ message: 'building the crust command (this takes a few minutes the first time)...' });
      const ready = await run(launcherIn(sdk), ['--version'], sdk, token);
      output.append(ready.output);
      return ready.code === 0;
    },
  );

  if (!done) {
    void vscode.window.showErrorMessage('Installing Crust did not finish — see the Crust output for what happened.');
    return undefined;
  }
  await useSdk(sdk);
  return sdk;
}

/** Points the extension at an SDK, and offers the line that puts it on PATH. */
export async function useSdk(sdk: string): Promise<void> {
  await vscode.workspace.getConfiguration('crust').update('cliPath', launcherIn(sdk), vscode.ConfigurationTarget.Global);
  const choice = await vscode.window.showInformationMessage(
    `Crust is installed in ${sdk}. The extension will use it; to use \`crust\` in a terminal too, add its bin folder to your PATH.`,
    'Copy PATH command',
    'Run crust doctor',
  );
  if (choice === 'Copy PATH command') {
    await vscode.env.clipboard.writeText(pathLine(sdk));
    void vscode.window.showInformationMessage('Copied. Paste it into a terminal, then open a new one.');
  } else if (choice === 'Run crust doctor') {
    await vscode.commands.executeCommand('crust.doctor');
  }
}

/** Asks for an SDK that is already on the machine. */
export async function locateSdk(): Promise<string | undefined> {
  const picked = await vscode.window.showOpenDialog({
    canSelectFolders: true,
    canSelectFiles: false,
    canSelectMany: false,
    openLabel: 'Use this SDK',
    title: 'Where is the Crust SDK?',
  });
  const folder = picked?.[0]?.fsPath;
  if (!folder) {
    return undefined;
  }
  if (!isSdkFolder(folder)) {
    void vscode.window.showErrorMessage(`${folder} does not look like a Crust SDK: it has no bin/ and crates/crust.`);
    return undefined;
  }
  await useSdk(folder);
  return folder;
}

/**
 * The offer itself, made once when no SDK can be found. `crust.installSdk`
 * makes it again on demand, so declining is never final.
 */
export async function offerToInstall(context: vscode.ExtensionContext, output: vscode.OutputChannel, force = false): Promise<void> {
  if (!force && context.globalState.get<boolean>(DECLINED)) {
    return;
  }
  const choice = await vscode.window.showInformationMessage(
    'Crust was not found on this machine. Install the SDK now?',
    'Install Crust',
    'Locate SDK',
    'Download',
    'Not now',
  );
  if (choice === 'Install Crust') {
    await installSdk(output);
  } else if (choice === 'Locate SDK') {
    await locateSdk();
  } else if (choice === 'Download') {
    void vscode.env.openExternal(vscode.Uri.parse(RELEASES_PAGE));
  } else if (choice === 'Not now') {
    // Asked once. `Crust: Install SDK` is there whenever they want it.
    await context.globalState.update(DECLINED, true);
  }
}
