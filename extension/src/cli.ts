import * as cp from 'child_process';
import * as fs from 'fs';
import * as os from 'os';
import * as path from 'path';
import * as vscode from 'vscode';

export interface CliResult {
  code: number;
  stdout: string;
  stderr: string;
}

/** The `crust` executable: the `crust.cliPath` setting, PATH, or `~/.cargo/bin`. */
export function crustExecutable(): string {
  const configured = vscode.workspace.getConfiguration('crust').get<string>('cliPath');
  if (configured) {
    return configured;
  }
  const exe = process.platform === 'win32' ? 'crust.exe' : 'crust';
  for (const dir of (process.env.PATH ?? '').split(path.delimiter)) {
    if (dir && fs.existsSync(path.join(dir, exe))) {
      return path.join(dir, exe);
    }
  }
  const cargoBin = path.join(os.homedir(), '.cargo', 'bin', exe);
  return fs.existsSync(cargoBin) ? cargoBin : exe;
}

export function crustInstalled(): boolean {
  const exe = crustExecutable();
  return path.isAbsolute(exe) && fs.existsSync(exe);
}

/** Runs `crust <args>` and collects its output. */
export function runCli(args: string[], cwd?: string, token?: vscode.CancellationToken): Promise<CliResult> {
  return new Promise((resolve) => {
    const child = cp.spawn(crustExecutable(), args, { cwd, env: process.env, windowsHide: true });
    let stdout = '';
    let stderr = '';
    child.stdout.on('data', (d) => (stdout += d.toString()));
    child.stderr.on('data', (d) => (stderr += d.toString()));
    token?.onCancellationRequested(() => child.kill());
    child.on('error', (e) => resolve({ code: -1, stdout, stderr: stderr + String(e) }));
    child.on('close', (code) => resolve({ code: code ?? -1, stdout, stderr }));
  });
}

const terminals = new Map<string, vscode.Terminal>();

/** Runs `crust <args>` in a "Crust" terminal for the project (for long-running commands like `run`). */
export function runInTerminal(args: string[], cwd: string): void {
  let terminal = terminals.get(cwd);
  if (!terminal || terminal.exitStatus !== undefined) {
    terminal = vscode.window.createTerminal({ name: `Crust: ${path.basename(cwd)}`, cwd });
    terminals.set(cwd, terminal);
  }
  terminal.show(true);
  const quote = (a: string) => (/[\s"'&|<>^]/.test(a) ? `"${a.replace(/"/g, '\\"')}"` : a);
  let exe = crustExecutable();
  if (/\s/.test(exe)) {
    exe = quote(exe);
    if (process.platform === 'win32') {
      exe = `& ${exe}`; // PowerShell (VS Code's default Windows shell) needs & for quoted paths
    }
  }
  terminal.sendText(`${exe} ${args.map(quote).join(' ')}`);
}

export function disposeTerminals(): void {
  for (const t of terminals.values()) {
    t.dispose();
  }
  terminals.clear();
}
