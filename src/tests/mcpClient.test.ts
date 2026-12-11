import {describe,expect,it} from 'vitest';
import {connectionFrom,describeConnection,effectivePolicy,isMcpAsk,splitArgs,type McpServer} from '../chat/mcp';

describe('MCP client helpers',()=>{
 it('builds both kinds of connection',()=>{
  expect(connectionFrom('http',' https://x.dev/mcp ','')).toEqual({transport:'http',endpoint:'https://x.dev/mcp'});
  expect(connectionFrom('stdio','"C:\node.exe"','a.js\n\n --flag ')).toEqual({transport:'stdio',executable:'C:\node.exe',args:['a.js','--flag']});
  expect(splitArgs('\r\n')).toEqual([]);
  expect(describeConnection({transport:'stdio',executable:'C:\s.exe',args:['x']})).toBe('C:\s.exe x');
 });
 it('a tool follows its server unless it has its own permission',()=>{
  const server={policy:'ask'} as McpServer;
  expect(effectivePolicy(server,{policy:null} as never)).toBe('ask');
  expect(effectivePolicy(server,{policy:'deny'} as never)).toBe('deny');
 });
 it('tells a question from a closed card',()=>{
  expect(isMcpAsk({closed:3})).toBe(false);
  expect(isMcpAsk({id:1,server:'s',tool:'t',name:'t',description:'',arguments:'{}',changed:false})).toBe(true);
 });
});
