/**
 * [INPUT]: 文件残留白名单扫描/快照清理命令、CLI 遥测护盾/MCP 供应链审计摘要、身份页任务锁与刷新信号、共享确认窗与卡片下统一进度通道。
 * [OUTPUT]: 紧凑工具面布局的 Claude 文件路径/规模/影响预览，环境变量覆盖凭据顶层告警横幅，轻量化 CLI 遥测护盾、socks5:// 与不完整代理边界细项提示及 MCP 供应链状态条与一键复制防漏 settings.json，默认只选完整缓存，统一中性次级操作按钮与红色危险确认，确认后直接清理并复查。
 * [POS]: 身份管理的文件维护区域；不访问钥匙串，路径和字段名之外的文件正文不进入界面；与 identity-productivity.css 协同。
 * [PROTOCOL]: 变更时更新此头部，然后检查 CLAUDE.md
 */
import {useEffect,useState} from 'react';
import {Button,Checkbox,Disclosure} from 'cromma-ui';
import {Refresh} from 'cromma-ui/pika';
import {invokeCommand} from './ipc/client';
import {AppDialog} from './dialog';
import type {ActivityController} from './cleaner-activity';
import {deselectItems,effectiveItems,formatBytes,presetIds,riskLabels,type CleanResult,type Scan} from './cleaner-model';
import {useI18n, tNativeError} from './i18n';
import {buildClaudeCliAntiLeakSettingsJson,isCliMcpBoundarySafe,isCliSecurityShieldOk} from './risk-model';

export function ClaudeResiduePanel({activity,blocked,revision,onBusy,onChanged}:{activity:ActivityController;blocked:boolean;revision:number;onBusy:(busy:boolean)=>void;onChanged:()=>Promise<void>}){
 const {t}=useI18n();
 const [scan,setScan]=useState<Scan|null>(null),[ids,setIds]=useState<string[]>([]);
 const [action,setAction]=useState<'scan'|'clean'|null>(null),[review,setReview]=useState(false),[accepted,setAccepted]=useState(false);
 const [error,setError]=useState(''),[copiedCliCfg,setCopiedCliCfg]=useState(false);
 const items=scan?.items??[],available=items.filter(item=>item.exact);
 const selected=effectiveItems(items,ids),all=effectiveItems(available,available.map(item=>item.id));
 const safeOnlySelected=selected.length>0&&selected.every(item=>item.risk==='safe');
 const hasHighRiskSelected=selected.some(item=>item.risk!=='safe');
 const envOverrideWarnings=(scan?.warnings??[]).filter(warning=>/ANTHROPIC_API_KEY|ANTHROPIC_AUTH_TOKEN|CLAUDE_CODE_OAUTH_TOKEN/.test(warning));
 const cliSec=scan?.cli_security??null;
 const cliShieldOk=isCliSecurityShieldOk(cliSec);
 const cliMcpOk=isCliMcpBoundarySafe(cliSec);
 const bytes=(rows:typeof items)=>rows.reduce((sum,item)=>sum+item.bytes,0);
 const locked=blocked||!!action;
 useEffect(()=>{onBusy(!!action||review);return()=>onBusy(false);},[action,review,onBusy]);
 useEffect(()=>{setScan(null);setIds([]);setError('');setCopiedCliCfg(false);},[revision]);

 async function copyCliAntiLeakJson(){
  const text=buildClaudeCliAntiLeakSettingsJson().configText;
  try{
   try{await invokeCommand('copy_result',{text});}
   catch{await navigator.clipboard.writeText(text);}
   setCopiedCliCfg(true);
   window.setTimeout(()=>setCopiedCliCfg(false),2000);
  }catch{/* Ignore clipboard error */}
 }

 async function check(){
  if(locked)return;
  setAction('scan');setError('');setScan(null);setIds([]);
  try{
   const next=await invokeCommand<'claude_residue_scan',Scan>('claude_residue_scan',{onProgress:activity.start('scan','检查残留')});
   setScan(next);setIds(next.items.filter(item=>item.risk==='safe'&&item.exact).map(item=>item.id));
   activity.finish(true,next.message);
  }catch(e){setError(String(e));activity.finish(false,String(e));}finally{setAction(null);}
 }
 async function clean(){
  if(!review||!accepted||action||!selected.length)return;
  const chosen=selected.map(item=>item.id);
  setReview(false);setAction('clean');setError('');setScan(null);setIds([]);
  const onProgress=activity.start('clean','清理所选文件');
  let failure='',cleaned=0;
  try{
   await invokeCommand('identities_stop',{onProgress:activity.channel()});
   const result=await invokeCommand<'claude_residue_clean',CleanResult>('claude_residue_clean',{ids:chosen,onProgress});
   cleaned=result.cleaned;
   if(!result.completed||result.errors.length)failure=result.errors.join('\n')||'清理未完成，请检查剩余文件。';
  }catch(e){failure=String(e);}
  // ----- 无论成功或部分删除都重扫；新结果不沿用旧选择，也不自动再次执行 -----
  try{setScan(await invokeCommand<'claude_residue_scan',Scan>('claude_residue_scan',{onProgress:activity.channel('verify')}));}
  catch(e){failure=[failure,String(e)].filter(Boolean).join('\n');}
  try{await onChanged();}catch(e){failure=[failure,String(e)].filter(Boolean).join('\n');}
  setError(failure);activity.finish(!failure,failure||`已清理 ${cleaned} 项。`);setAction(null);
 }

 return <section className="claude-residue" tabIndex={-1} aria-label={t('Claude 文件残留')}>
  <div className="identity-section-head">
   <div>
    <div className="claude-residue-head-row">
     <h2>{t('Claude 文件残留')}</h2>
    </div>
    <span className="identity-caption" role="status">
     {action==='scan'?t('正在检查文件…'):action==='clean'?t('正在处理…'):scan?t('{v0} 项 · {v1}',{v0:all.length,v1:formatBytes(bytes(all))}):t('identitySafety.cacheHint')}
    </span>
   </div>
   <Button variant="secondary" size="small" disabled={locked} loading={action==='scan'} leftIcon={<Refresh aria-hidden size={15}/>} onClick={()=>void check()}>{t(scan?'重新检查':'检查残留')}</Button>
  </div>
  {error&&<p role="alert" className="cleanup-feedback error">{tNativeError(error)}</p>}
  {scan&&<>
   {envOverrideWarnings.length>0&&<div className="claude-residue-env-alert" role="status"><span className="claude-residue-env-badge" aria-hidden="true">!</span><div><strong>{t('residue.envOverrideTitle')}</strong>{envOverrideWarnings.map((warning,i)=><p key={i}>{tNativeError(warning)}</p>)}</div></div>}
   {cliSec&&<div className={`claude-residue-smart-bar ${cliShieldOk&&cliMcpOk?'safe':'warn'}`} data-bar-kind="cli-security" role="status">
    <i className="claude-residue-dot" aria-hidden="true"/>
    <span>
     <span title={!cliShieldOk?t('risk.cliSecurity.shieldWarnHint'):undefined}>{cliShieldOk?t('risk.cliSecurity.shieldOk'):t('risk.cliSecurity.shieldWarn')}</span>
     {cliSec.nonessential_traffic_blocked&&<>{' · '}<strong title={t('risk.cliSecurity.nonessentialBlockedHint')}>{t('risk.cliSecurity.nonessentialBlockedWarn')}</strong></>}
     {cliSec.has_anthropic_base_url&&<>{' · '}<strong data-residue-cli-base-url="set" title={t('risk.cliSecurity.anthropicBaseUrlHint')}>{t('risk.cliSecurity.anthropicBaseUrlWarn')}</strong></>}
     {cliSec.has_hardcoded_oauth_token&&<>{' · '}<strong data-residue-cli-oauth-token="hardcoded" title={t('risk.cliSecurity.hardcodedOauthTokenHint')}>{t('risk.cliSecurity.hardcodedOauthTokenWarn')}</strong></>}
     {cliSec.otel_telemetry_exposed&&<>{' · '}<strong data-residue-cli-otel="exposed" title={t('risk.cliSecurity.otelExposedHint')}>{t('risk.cliSecurity.otelExposedWarn')}</strong></>}
     {cliSec.socks5_in_cli_env&&<>{' · '}<strong data-residue-cli-proxy="socks5" title={t('risk.cliSecurity.socks5Hint')}>{t('risk.cliSecurity.socks5Warn')}</strong></>}
     {!cliSec.socks5_in_cli_env&&!cliSec.proxy_env_complete&&<>{' · '}<strong data-residue-cli-proxy="incomplete" title={t('risk.cliSecurity.proxyEnvIncompleteHint')}>{t('risk.cliSecurity.proxyEnvIncompleteWarn')}</strong></>}
     {cliSec.non_english_language&&<>{' · '}<span data-residue-cli-language="non-english" title={t('risk.cliSecurity.languageWarnHint')}>{t('risk.cliSecurity.languageWarnHint')}</span></>}
     {' · '}
     {cliMcpOk?t('risk.cliSecurity.mcpOk'):Math.max(cliSec.unpinned_npx_count,cliSec.windows_bare_npx_count)===0&&cliSec.remote_http_mcp_count===0&&(cliSec.project_supply_chain_risks?.length??0)>0&&!cliSec.has_custom_hooks_or_helpers?t('risk.cliSecurity.mcpProjectSupplyChain',{count:cliSec.project_supply_chain_risks!.length}):Math.max(cliSec.unpinned_npx_count,cliSec.windows_bare_npx_count)===0&&cliSec.remote_http_mcp_count===0&&cliSec.has_custom_hooks_or_helpers?t('risk.cliSecurity.mcpCustomHooks'):t('risk.cliSecurity.mcpWarn',{unpinned:Math.max(cliSec.unpinned_npx_count,cliSec.windows_bare_npx_count),remote:cliSec.remote_http_mcp_count})}
    </span>
    <div className="claude-residue-presets">
     <Button variant="secondary" size="small" onClick={()=>void copyCliAntiLeakJson()}>{t(copiedCliCfg?'risk.feedback.copied':'risk.action.copyCliSettingsJson')}</Button>
    </div>
   </div>}
   {scan.warnings.length>0&&<Disclosure className="claude-residue-warnings" triggerClassName="claude-residue-warnings-trigger" summary={t('{v0} 条扫描提示',{v0:scan.warnings.length})}><ul>{scan.warnings.map((warning,i)=><li key={i}>{tNativeError(warning)}</li>)}</ul></Disclosure>}
   {items.length===0?<div className="claude-residue-empty" role="status">{t(scan.warnings.length?'部分路径未能检查，请查看扫描提示。':'未发现白名单内的可清理文件。')}</div>:<>
    <div className={`claude-residue-smart-bar ${safeOnlySelected?'safe':hasHighRiskSelected?'warn':'idle'}`} data-bar-kind="presets">
     <i className="claude-residue-dot" aria-hidden="true"/>
     <span>
      {safeOnlySelected
       ?t('已智能勾选安全缓存（不影响登录状态与对话历史，可直接点击下方「清理所选」释放空间）')
       :hasHighRiskSelected
       ?t('已包含登录凭据或历史记录（清理后需重新登录或会删除本地历史，请谨慎确认）')
       :t('未勾选任何项目（可点击右侧「仅选安全缓存」一键勾选无损缓存）')}
     </span>
     <div className="claude-residue-presets">
      <Button variant="secondary" size="small" disabled={locked||available.length===0} onClick={()=>setIds(presetIds(available,'cache'))}>{t('仅选安全缓存（推荐）')}</Button>
      <Button variant="secondary" size="small" disabled={locked||available.length===0} onClick={()=>setIds(presetIds(available,'reset'))}>{t('选入异常登录项')}</Button>
     </div>
    </div>
    <div className="claude-residue-toolbar"><Checkbox label={t('全选可清理项')} checked={available.length>0&&available.every(item=>ids.includes(item.id))} indeterminate={ids.length>0&&!available.every(item=>ids.includes(item.id))} disabled={locked||available.length===0} onCheckedChange={checked=>setIds(checked?available.map(item=>item.id):[])}/><span>{t('已选 {v0} 项',{v0:selected.length})}</span></div>
    <ul className="claude-residue-list">{items.map(item=><li key={item.id} className={`claude-residue-row${!item.exact?' unavailable':''}`}>
     <Checkbox aria-label={`${tNativeError(item.title)} · ${item.path}`} checked={ids.includes(item.id)} disabled={locked||!item.exact} onCheckedChange={checked=>setIds(old=>checked?[...old,item.id]:deselectItems(items,old,[item.id]))}/>
     <div className="claude-residue-file"><div className="claude-residue-file-title"><strong>{tNativeError(item.title)}</strong><span className={`claude-residue-risk ${item.risk}`}>{item.exact?tNativeError(riskLabels[item.risk]||item.risk):t('统计不完整')}</span></div><code>{item.path}</code>{item.keys.length>0&&<span className="claude-residue-fields">{t('仅移除字段')} <code>{item.keys.join(', ')}</code></span>}<span className="claude-residue-impact">{tNativeError(item.impact)}</span></div>
     <div className="claude-residue-size">{item.exact?<><strong>{formatBytes(item.bytes)}</strong><span>{t('{v0} 个文件',{v0:item.files})}</span></>:<span>—</span>}</div>
    </li>)}</ul>
    <div className="claude-residue-footer"><Button variant="secondary" size="small" disabled={locked||!selected.length} onClick={()=>{setAccepted(false);setReview(true);}}>{t('清理所选')}</Button></div>
   </>}
  </>}
  <AppDialog alert className="identity-delete-alert" open={review} onOpenChange={open=>{if(!action)setReview(open);}} title={t('清理所选文件')} description={t('将结束 Claude 进程，直接删除所选文件或列出的配置字段，不创建备份。')} footer={<><Button variant="secondary" data-dialog-cancel onClick={()=>setReview(false)}>{t('取消')}</Button><Button variant="secondary" className="identity-delete-button" disabled={!accepted||!!action||!selected.length} onClick={()=>void clean()}>{t('确认清理')}</Button></>}>
   <div className="identity-confirm"><div className="identity-delete-warning"><span aria-hidden="true">!</span><strong>{t('警告：此操作不可撤销，不会创建新备份。')}</strong></div>
    <div className="identity-confirm-keep"><span>{t('删除范围')}</span><strong>{t('{v0} 项 · {v1}',{v0:selected.length,v1:formatBytes(bytes(selected))})}</strong></div>
    <ul className="claude-residue-review">{selected.map(item=><li key={item.id}><strong>{tNativeError(item.title)}</strong><code>{item.path}</code>{item.keys.length>0&&<span>{t('仅移除字段')} <code>{item.keys.join(', ')}</code></span>}</li>)}</ul>
    {selected.some(item=>item.risk==='login')&&<p>{t('所选登录数据会被移除，需要重新登录。')}</p>}
    {selected.some(item=>item.risk==='history'||item.risk==='backup')&&<p>{t('所选历史或备份将永久删除。')}</p>}
    <Checkbox label={t('我知道此操作无法撤销')} checked={accepted} onCheckedChange={setAccepted}/>
   </div>
  </AppDialog>
 </section>;
}
