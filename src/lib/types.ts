// SPDX-License-Identifier: GPL-3.0-or-later

export interface Step {
  tool: string;
  summary: string;
}

export interface Turn {
  id: string;
  index: number;
  prompt: string;
  output: string;
  steps: Step[];
  timestamp: string;
  model: string;
}

export interface Session {
  id: string;
  title: string;
  cwd: string;
  project: string;
  turns: Turn[];
}

export interface SessionInfo {
  id: string;
  title: string;
  cwd: string;
  project: string;
  turns: number;
  updated: number;
  started: string;
}

export interface NoteInfo {
  name: string;
  path: string;
  title: string;
  created: string;
}

export interface FolderNode {
  name: string;
  path: string;
  folders: FolderNode[];
  notes: NoteInfo[];
  total: number;
}

export interface Note {
  path: string;
  name: string;
  title: string;
  content: string;
}

export interface ObsidianSettings {
  method: "copy" | "rest" | "mcp";
  vaultPath: string;
  subfolder: string;
  restUrl: string;
  restKey: string;
  mcpCommand: string;
  mcpTool: string;
}

export interface Settings {
  libraryRoot: string;
  claudePath: string;
  permissionMode: string;
  model: string;
  allowedTools: string;
  defaultCwd: string;
  includeSteps: boolean;
  linkFiled: boolean;
  obsidian: ObsidianSettings;
}

export interface ClaudeStatus {
  path: string | null;
  version: string | null;
}

export interface McpTool {
  name: string;
  description: string;
  pathArg: string | null;
  contentArg: string | null;
}

export interface TurnToFile {
  sessionId: string;
  sessionTitle: string;
  project: string;
  turn: Turn;
}
