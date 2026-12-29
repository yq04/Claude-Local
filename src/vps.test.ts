/**
 * [INPUT]: src/vps.tsx 连通性通道与连接对端格式化纯函数。
 * [OUTPUT]: 隐私遮罩、IPv4/IPv6/主机名端点与回环代理端口展示回归验证。
 * [POS]: 网络环境页面纯逻辑单元测试，不触发网络或 Tauri IPC。
 * [PROTOCOL]: 变更时更新此头部，然后检查 CLAUDE.md
 */
import {describe, expect, test} from 'bun:test';
import {formatDiagnosticEndpoint, formatDiagnosticPeer} from './vps';

describe('network diagnostics route & peer formatting', () => {
  test('formatDiagnosticEndpoint preserves port and applies privacy masking cleanly', () => {
    expect(formatDiagnosticEndpoint('127.0.0.1:7899', false)).toBe('127.0.0.1:7899');
    expect(formatDiagnosticEndpoint('127.0.0.1:7899', true)).toBe('127.0.*.*:7899');
    expect(formatDiagnosticEndpoint('[::1]:7901', false)).toBe('[::1]:7901');
    expect(formatDiagnosticEndpoint('[::1]:7901', true)).toBe('[*:*]:7901');
    expect(formatDiagnosticEndpoint('proxy.example.internal:8080', true)).toBe('***:8080');
    expect(formatDiagnosticEndpoint('  ', false)).toBe('');
    expect(formatDiagnosticEndpoint(null, false)).toBe('');
  });

  test('formatDiagnosticPeer enriches bare loopback peer with local proxy port', () => {
    expect(
      formatDiagnosticPeer({ip: '127.0.0.1', proxy_endpoint: '127.0.0.1:7899'}, false),
    ).toBe('127.0.0.1:7899');
    expect(
      formatDiagnosticPeer({ip: '127.0.0.1', proxy_endpoint: '127.0.0.1:7899'}, true),
    ).toBe('127.0.*.*:7899');
    expect(
      formatDiagnosticPeer({ip: '::1', proxy_endpoint: '[::1]:7901'}, false),
    ).toBe('[::1]:7901');
    expect(
      formatDiagnosticPeer({ip: '203.0.113.10', proxy_endpoint: null}, false),
    ).toBe('203.0.113.10');
    expect(
      formatDiagnosticPeer({ip: '203.0.113.10', proxy_endpoint: null}, true),
    ).toBe('203.0.*.*');
    expect(
      formatDiagnosticPeer({ip: null, proxy_endpoint: '127.0.0.1:7899'}, false),
    ).toBe('');
  });
});
