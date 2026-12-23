export type LogLevel = 'log' | 'info' | 'warn' | 'error';

export interface LogEntry {
  level: LogLevel;
  text: string;
}

export interface RunRequest {
  code: string;
  resourcePack: Blob | null;
  shaderPack: Blob | null;
}

export interface ResultMessage {
  type: 'result';
  png: Uint8Array;
  width: number;
  height: number;
  logs: LogEntry[];
  elapsedMs: number;
  renderMs: number;
  shaderName: string;
  shaderKind: string;
}

export interface ErrorMessage {
  type: 'error';
  message: string;
  stack: string;
  logs: LogEntry[];
  elapsedMs: number;
}

export type WorkerResponse = ResultMessage | ErrorMessage;

export interface PackFile {
  name: string;
  file: File;
}

export interface RunMeta {
  width: number;
  height: number;
  elapsedMs: number;
  renderMs: number;
  shaderName: string;
  shaderKind: string;
}
