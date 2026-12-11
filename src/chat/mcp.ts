/** MCP client: the shapes native code sends to the dashboard and chat. */
export type McpPolicy = 'ask' | 'allow' | 'deny';
export type McpConnection = {transport: 'http'; endpoint: string} | {transport: 'stdio'; executable: string; args: string[]};
export interface McpTool {name: string; title: string; description: string; policy: McpPolicy | null; changed: boolean}
export interface McpServer {id: number; name: string; connection: McpConnection; enabled: boolean; policy: McpPolicy; tools: McpTool[]; discovered: number; hasSecret: boolean}
export interface McpLogEntry {at: number; server: string; tool: string; outcome: string}
export interface McpState {on: boolean; servers: McpServer[]; log: McpLogEntry[]; problem: string | null}
export interface McpAsk {id: number; server: string; tool: string; name: string; description: string; arguments: string; changed: boolean}
export type McpConfirmEvent = McpAsk | {closed: number};
export const isMcpAsk = (event: McpConfirmEvent): event is McpAsk => 'tool' in event;
export const policyLabels: Record<McpPolicy, string> = {ask: 'Ask each time', allow: 'Allow', deny: "Don't allow"};
/** The tool's permission in effect (its own, or its server's). */
export const effectivePolicy = (server: McpServer, tool: McpTool): McpPolicy => tool.policy ?? server.policy;
/** Arguments typed one per line become the program's argument list. */
export const splitArgs = (text: string) => text.split(/\r?\n/).map(line => line.trim()).filter(Boolean);
export function connectionFrom(kind: 'http' | 'stdio', address: string, args: string): McpConnection {
  return kind === 'http' ? {transport: 'http', endpoint: address.trim()} : {transport: 'stdio', executable: address.trim().replace(/^"|"$/g, ''), args: splitArgs(args)};
}
export const describeConnection = (c: McpConnection) => c.transport === 'http' ? c.endpoint : [c.executable, ...c.args].join(' ');
