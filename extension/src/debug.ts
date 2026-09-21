// The "crust" debug type: F5 / Run starts `crust run` on the selected device,
// shows its output in the Debug Console, and gives the debug toolbar
// Restart and Stop buttons, like the Flutter extension.
//
// While the app runs, the session stays attached to the CLI, so the commands
// in the debug toolbar (hot reload, hot restart, debug paint, the inspector...)
// are single keys typed into it, like `flutter run`.

import * as cp from 'child_process';
import * as vscode from 'vscode';

import { launchArgs, isDesktopDevice } from './logic';

export const DEBUG_TYPE = 'crust';

export interface CrustLaunchConfig extends vscode.DebugConfiguration {
  /** The project folder (containing pubspec.yaml). */
  cwd?: string;
  /** A device id from `crust devices`; defaults to the device selected in the status bar. */
  deviceId?: string;
  release?: boolean;
  /** Android: install split APKs generated from an App Bundle. */
  split?: boolean;
  /** Extra arguments passed to the app. */
  args?: string[];
}

export type Spawner = (command: string, args: string[], options: cp.SpawnOptions) => cp.ChildProcess;

interface DapRequest {
  seq: number;
  type: 'request';
  command: string;
  arguments?: any;
}

/**
 * A minimal Debug Adapter Protocol implementation that runs the app through the
 * crust CLI. It supports launching, output, restart (by relaunching) and stop;
 * breakpoints are not supported.
 */
export class CrustDebugAdapter implements vscode.DebugAdapter {
  private readonly emitter = new vscode.EventEmitter<vscode.DebugProtocolMessage>();
  readonly onDidSendMessage = this.emitter.event;
  private seq = 1;
  private child: cp.ChildProcess | undefined;
  private config: CrustLaunchConfig | undefined;
  private stopping = false;
  private ended = false;

  constructor(
    private readonly exe: () => string,
    private readonly spawn: Spawner = cp.spawn,
  ) {}

  handleMessage(message: vscode.DebugProtocolMessage): void {
    const m = message as DapRequest;
    if (m.type === 'request') {
      void this.dispatch(m);
    }
  }

  dispose(): void {
    void this.stop();
    this.emitter.dispose();
  }

  private send(message: object): void {
    this.emitter.fire({ seq: this.seq++, ...message } as vscode.DebugProtocolMessage);
  }

  private respond(request: DapRequest, body?: object, success = true, message?: string): void {
    this.send({ type: 'response', request_seq: request.seq, command: request.command, success, message, body });
  }

  private event(event: string, body?: object): void {
    this.send({ type: 'event', event, body });
  }

  private output(text: string, category: 'stdout' | 'stderr' | 'console' | 'important' = 'console'): void {
    this.event('output', { category, output: text });
  }

  private async dispatch(request: DapRequest): Promise<void> {
    switch (request.command) {
      case 'initialize':
        this.respond(request, {
          supportsConfigurationDoneRequest: true,
          supportsTerminateRequest: true,
        });
        this.event('initialized');
        break;
      case 'launch':
        this.launch(request);
        break;
      case 'configurationDone':
        this.respond(request);
        break;
      case 'threads':
        this.respond(request, { threads: [] });
        break;
      // Custom request: the commands send devtools keys to the attached CLI.
      case 'crust.key': {
        const key = (request.arguments as { key?: string } | undefined)?.key ?? '';
        const sent = this.sendKey(key);
        this.respond(request, { sent }, sent, sent ? undefined : 'The app is not running.');
        break;
      }
      case 'terminate':
      case 'disconnect':
        await this.stop();
        this.respond(request);
        this.finish();
        break;
      default:
        this.respond(request, undefined, false, `"${request.command}" is not supported by the Crust debugger.`);
    }
  }

  private launch(request: DapRequest): void {
    const config = request.arguments as CrustLaunchConfig;
    this.config = config;
    const args = launchArgs(config);
    const device = config.deviceId ?? 'desktop';
    this.output(`Launching ${config.cwd ?? ''} on ${device} in ${config.release ? 'release' : 'debug'} mode...\n`);
    let child: cp.ChildProcess;
    try {
      child = this.spawn(this.exe(), args, {
        cwd: config.cwd,
        env: { ...process.env, CARGO_TERM_PROGRESS_WHEN: 'never' },
        // A process group on Unix, so Stop can end the app as well as the CLI.
        detached: process.platform !== 'win32',
        windowsHide: true,
      });
    } catch (e) {
      this.respond(request, undefined, false, `Could not start the crust CLI: ${e}`);
      return;
    }
    this.child = child;
    child.stdout?.on('data', (d: Buffer) => this.output(d.toString(), 'stdout'));
    child.stderr?.on('data', (d: Buffer) => this.output(d.toString(), 'stderr'));
    child.on('error', (e) => {
      this.output(`Could not start the crust CLI (${this.exe()}): ${e.message}\n`, 'stderr');
      this.finish();
    });
    child.on('exit', (code) => {
      this.child = undefined;
      if (!this.stopping) {
        this.output(`\nExited${code ? ` (exit code ${code})` : ''}.\n`);
        this.event('exited', { exitCode: code ?? 0 });
        this.finish();
      }
    });
    this.event('process', { name: `crust ${args.join(' ')}`, startMethod: 'launch', systemProcessId: child.pid });
    this.respond(request);
  }

  /**
   * Types one devtools key into the attached `crust run` session: `r` to hot
   * reload, `R` to hot restart, `p` to outline every widget, and so on.
   */
  sendKey(key: string): boolean {
    const stdin = this.child?.stdin;
    if (!stdin || key.length !== 1) {
      return false;
    }
    try {
      stdin.write(`${key}\n`);
      return true;
    } catch {
      return false;
    }
  }

  /** Stops the CLI and the app it started. */
  private async stop(): Promise<void> {
    if (this.stopping) {
      return;
    }
    this.stopping = true;
    const child = this.child;
    if (child?.pid !== undefined && child.exitCode === null) {
      await killTree(child, this.spawn);
    }
    const config = this.config;
    if (config && !isDesktopDevice(config.deviceId)) {
      // The app keeps running on a phone after the CLI exits; stop it too.
      await new Promise<void>((resolve) => {
        try {
          const p = this.spawn(this.exe(), ['stop', '-d', config.deviceId ?? 'android'], { cwd: config.cwd, windowsHide: true });
          p.on('exit', () => resolve());
          p.on('error', () => resolve());
        } catch {
          resolve();
        }
      });
    }
  }

  private finish(): void {
    if (!this.ended) {
      this.ended = true;
      this.event('terminated');
    }
  }
}

/** Kills a process and its children (cargo, the app) on every OS. */
function killTree(child: cp.ChildProcess, spawn: Spawner): Promise<void> {
  return new Promise((resolve) => {
    const done = () => resolve();
    child.once('exit', done);
    try {
      if (process.platform === 'win32') {
        const k = spawn('taskkill', ['/pid', String(child.pid), '/T', '/F'], { windowsHide: true });
        k.on('error', () => child.kill());
      } else {
        process.kill(-(child.pid as number), 'SIGTERM');
      }
    } catch {
      child.kill();
    }
    setTimeout(done, 5000);
  });
}

/** Fills in launch configurations: F5 without a launch.json, device and project defaults. */
export class CrustDebugConfigurationProvider implements vscode.DebugConfigurationProvider {
  constructor(
    private readonly findProject: () => Promise<string | undefined>,
    private readonly selectedDevice: () => string | undefined,
  ) {}

  provideDebugConfigurations(): vscode.DebugConfiguration[] {
    return [
      { name: 'Crust', type: DEBUG_TYPE, request: 'launch' },
      { name: 'Crust (release mode)', type: DEBUG_TYPE, request: 'launch', release: true },
    ];
  }

  async resolveDebugConfiguration(
    _folder: vscode.WorkspaceFolder | undefined,
    config: vscode.DebugConfiguration,
  ): Promise<vscode.DebugConfiguration | undefined> {
    // F5 with no launch.json: VS Code passes an empty configuration.
    if (!config.type && !config.request && !config.name) {
      config = { name: 'Crust', type: DEBUG_TYPE, request: 'launch' };
    }
    const c = config as CrustLaunchConfig;
    if (!c.cwd) {
      c.cwd = await this.findProject();
      if (!c.cwd) {
        void vscode.window.showErrorMessage('No Crust project (pubspec.yaml) found to run.');
        return undefined;
      }
    }
    c.deviceId ??= this.selectedDevice() ?? 'desktop';
    return c;
  }
}

/** Runs the crust debug adapter inside the extension host. */
export class CrustDebugAdapterFactory implements vscode.DebugAdapterDescriptorFactory {
  constructor(private readonly exe: () => string) {}

  createDebugAdapterDescriptor(): vscode.DebugAdapterDescriptor {
    return new vscode.DebugAdapterInlineImplementation(new CrustDebugAdapter(this.exe));
  }
}
