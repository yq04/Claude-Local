/**
 * [INPUT]: 中英文 YAML、共享翻译入口、TypeScript 源码目录与 src-tauri/src 递归 Rust 源码目录（含 identities/orchestrator/*.rs）。
 * [OUTPUT]: 双语键/插槽一致性、全部界面源文案覆盖、原生错误键（quotaOnline.* / relay.error.* / browser.error.*）双语覆盖及切换后保留原始数据的回归。
 * [POS]: 本地化的离线验证；不启动图形界面，不修改系统语言或用户设置。
 * [PROTOCOL]: 变更时更新此头部，然后检查 CLAUDE.md
 */
import {test,expect} from 'bun:test';
import {readFileSync,readdirSync} from 'node:fs';
import {parse} from 'yaml';
import ts from 'typescript';
import {translate,setLocale} from './i18n';
const zh:Record<string,string>=parse(readFileSync(new URL('./locales/zh.yaml',import.meta.url),'utf8'));
const en:Record<string,string>=parse(readFileSync(new URL('./locales/en.yaml',import.meta.url),'utf8'));
const slots=(value:string)=>[...value.matchAll(/\{(\w+)\}/g)].map(match=>match[1]).sort();
function collectSourceFiles(dir:URL,ext:'.rs'|'.ts'):URL[]{
  const out:URL[]=[];
  for(const entry of readdirSync(dir,{withFileTypes:true})){
    if(entry.isDirectory()){
      if(ext==='.ts'&&entry.name==='locales')continue;
      out.push(...collectSourceFiles(new URL(`${entry.name}/`,dir),ext));
    }else if(entry.isFile()){
      if(ext==='.rs'&&entry.name.endsWith('.rs')){
        out.push(new URL(entry.name,dir));
      }else if(
        ext==='.ts'&&
        (entry.name.endsWith('.tsx')||entry.name.endsWith('.ts'))&&
        !entry.name.includes('.test.')&&
        !entry.name.endsWith('.d.ts')&&
        entry.name!=='i18n.ts'
      ){
        out.push(new URL(entry.name,dir));
      }
    }
  }
  return out;
}
test('双语目录完整且命名插槽一致',()=>{
  expect(Object.keys(en).sort()).toEqual(Object.keys(zh).sort());
  for(const key of Object.keys(zh)){
    expect(en[key].length).toBeGreaterThan(0);
    expect(slots(en[key])).toEqual(slots(zh[key]));
    // 应用真实路径与名称保留，其他英文文案不得混入中文。
    expect(/[\u3400-\u9fff]/.test(en[key].replaceAll('Claude-Local Browser.app',''))).toBe(false);
  }
});
test('每个界面源文案与辅助名称都在 YAML 中',()=>{
  for(const fileUrl of collectSourceFiles(new URL('.',import.meta.url),'.ts')){
    const name=fileUrl.pathname;
    const source=readFileSync(fileUrl,'utf8');
    const file=ts.createSourceFile(name,source,ts.ScriptTarget.Latest,true,name.endsWith('.tsx')?ts.ScriptKind.TSX:ts.ScriptKind.TS);
    function walk(node:ts.Node){
      if(ts.isCallExpression(node)){
        const exp=node.expression.getText(file);
        if((exp==='t'||exp==='tRef.current')&&node.arguments[0]&&ts.isStringLiteral(node.arguments[0]))expect(Object.hasOwn(zh,node.arguments[0].text)).toBe(true);
      }
      if(ts.isJsxText(node))expect(/[\u3400-\u9fff]/.test(node.text)).toBe(false);
      ts.forEachChild(node,walk);
    }
    walk(file);
  }
});
test('原生错误、参数和原始路径可切换语言，未知消息原样保留',()=>{
  setLocale('en');
  expect(translate('已结束 4 个 Claude 进程，可以清理。')).toBe('Stopped 4 Claude processes. Ready to clean.');
  expect(translate('配置残留 · ~/.claude/settings.json')).toBe('Configuration · ~/.claude/settings.json');
  expect(translate('Error: 清理快照已过期，请重新扫描。')).toBe('Error: Scan snapshot expired. Run another scan.');
  expect(translate('钥匙串删除失败：已取消系统授权；余下凭据未处理。（OSStatus -128）')).toBe('Keychain deletion failed: System authorization cancelled. Remaining credentials left unchanged. (OSStatus -128)');
  expect(translate('本机：America/New_York；浏览器：待测；出口：待测')).toBe('Computer: America/New_York; browser: Not checked; exit: Not checked');
  expect(translate('已处理 2 项；部分完成，请检查失败记录。')).toBe('Processed 2 items; partially complete. Check the error log.');
  expect(translate('出口检测未完成（ipwho.is：HTTP 429；ipapi.co：网络连接失败）。请检查 TUN/代理连接后重试。')).toBe('Exit check failed (ipwho.is: HTTP 429; ipapi.co: Network connection failed). Check your TUN/proxy connection and retry.');
  expect(translate('未知错误 0xABC')).toBe('未知错误 0xABC');
  expect(translate('__proto__')).toBe('__proto__');
  const raw='已发现 12 个可选项目。';
  expect(translate(raw)).toBe('Found 12 selectable items.');
  setLocale('zh');expect(translate(raw)).toBe(raw);
  setLocale('fr');expect(translate('网络环境')).toBe('网络环境');
  setLocale('en');expect(translate('时区已核验。{v0}',{v0:translate('首选语言与地区格式已保存，部分应用需重启或注销。')})).toBe('Time zone verified. Preferred language and region saved. Some apps require restarting or signing out.');
  expect(translate('identity.count',{v0:'网络环境'})).toBe('网络环境 identity cards');
  expect(translate('identity.count',{v0:'甲：乙'})).toBe('甲：乙 identity cards');
  setLocale('zh');
});
test('YAML 目录中无重复顶级键',()=>{
  for(const file of ['zh.yaml','en.yaml']){
    const raw=readFileSync(new URL(`./locales/${file}`,import.meta.url),'utf8');
    const seen=new Set<string>(),dupes:string[]=[];
    for(const line of raw.split(/\r?\n/)){
      const trimmed=line.trim();
      if(!trimmed||trimmed.startsWith('#'))continue;
      const match=trimmed.match(/^("([^"]+)"|([a-zA-Z0-9_.-]+)):/);
      if(match){
        const key=match[2]!==undefined?match[2]:match[3];
        if(seen.has(key))dupes.push(key);
        seen.add(key);
      }
    }
    expect(dupes).toEqual([]);
  }
});

test('原生额度与智能接力编排错误键均能在两种语言中显示人类可读文案',()=>{
  const orchestratorFiles=collectSourceFiles(new URL('../src-tauri/src/identities/orchestrator/',import.meta.url),'.rs');
  expect(orchestratorFiles.length).toBeGreaterThanOrEqual(4);
  const nativeFiles=collectSourceFiles(new URL('../src-tauri/src/',import.meta.url),'.rs');
  const nativeKeys=new Set(nativeFiles.flatMap(fileUrl=>
    [...readFileSync(fileUrl,'utf8').matchAll(/"((?:quotaOnline|relay\.error|browser\.error)\.[A-Za-z0-9_.]+)"/g)].map(match=>match[1])));
  expect(nativeKeys.has('quotaOnline.unavailable')).toBe(true);
  expect(nativeKeys.has('quotaOnline.busy')).toBe(true);
  expect(nativeKeys.has('relay.error.invalidStrategy')).toBe(true);
  expect(nativeKeys.has('relay.error.slotConcurrencyCapped')).toBe(true);
  expect(nativeKeys.has('relay.error.launchTerminalFailed')).toBe(true);
  expect(nativeKeys.has('relay.error.invalidLaunchCwd')).toBe(true);
  expect(nativeKeys.has('relay.error.recoveryPending')).toBe(true);
  for(const language of ['zh','en'] as const){
    const catalog=language==='zh'?zh:en;
    for(const key of nativeKeys){
      expect(Object.hasOwn(catalog,key)).toBe(true);
      const message=translate(key,{},language);
      expect(message).not.toBe(key);
      expect(message).not.toMatch(/\{\w+\}/);
    }
  }
});
