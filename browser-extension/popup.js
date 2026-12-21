import {bridge} from './bridge.js';
import {parsePairing,webOrigin,loginForm} from './core.js';
const $=id=>document.getElementById(id);
const tr=key=>chrome.i18n.getMessage(key)||key;
const message=key=>{$('message').textContent=key?tr(key):''};
for(const el of document.querySelectorAll('[data-msg]'))el.textContent=tr(el.dataset.msg);
$('extensionId').value=chrome.runtime.id;
let currentSite=null;
let pair=null,busy=false,pending=null,pendingTimer;
function paired(value){$('pairing').hidden=value;$('vault').hidden=!value;$('state').textContent=tr(value?'paired':'unpaired')}
function lockUI(value){busy=value;for(const b of document.querySelectorAll('button'))b.disabled=value}
const request=(...args)=>bridge(pair,...args);
async function activeTab(){
 const [tab]=await chrome.tabs.query({active:true,currentWindow:true});
 return {id:tab?.id,origin:webOrigin(tab?.url||'')};
}
const pageErrors=new Set(['wrong_page','no_form','unsafe_form','empty_password','invalid_login','locked','not_connected','login_exists','save_failed','form_changed']);
function clearPending(){
 if(pending){pending.value.password='';pending.value.username='';}
 pending=null;clearTimeout(pendingTimer);
 $('review').hidden=true;$('reviewSite').textContent='';$('reviewUser').textContent='';
}
async function script(mode,site,documentId,values=[]){
 const current=await activeTab();
 if(current.id!==site.id||current.origin!==site.origin)throw Error('wrong_page');
 let results;
 try{
  results=await chrome.scripting.executeScript({target:{tabId:site.id,...(documentId?{documentIds:[documentId]}:{frameIds:[0]})},world:'ISOLATED',func:loginForm,args:[mode,site.origin,...values]});
 }catch{throw Error('wrong_page')}
 const [result]=results;
 if(results.length!==1||result?.frameId!==0||typeof result.documentId!=='string'||(documentId&&documentId!==result.documentId))throw Error('wrong_page');
 if(pageErrors.has(result.result))throw Error(result.result);
 return result;
}
async function refresh(){
 if(busy||!pair)return;
 clearPending();currentSite=null;$('alerts').hidden=true;lockUI(true);message('');$('rows').replaceChildren();$('capture').hidden=true;
 try{
  const status=await request('status');
  const site=await activeTab();$('site').textContent=site.origin||'';
  if(!site.origin||site.id===undefined){message('https_only');return}
  $('capture').hidden=status.save_login!==true;
  if(status.save_login===true){
   currentSite=site;
   await updateAlerts(site);
   await chrome.action.setBadgeText({tabId:site.id,text:''});
   await chrome.action.setTitle({tabId:site.id,title:'DadoPass'});
   void chrome.tabs.sendMessage(site.id,{type:'recheck'},{frameId:0}).catch(()=>{});
  }
  const {items}=await request('list',site.origin);
  if(!Array.isArray(items)||!items.length){message('no_matches');return}
  for(const item of items){
   if(typeof item.id!=='string')continue;
   const b=document.createElement('button');b.className='credential';
   const title=document.createElement('strong');title.textContent=String(item.title);
   const detail=document.createElement('span');detail.textContent=String(item.username||'');
   b.append(title,detail);b.addEventListener('click',()=>void fill(item.id,site));$('rows').append(b);
  }
 }catch(e){
  if(['locked','not_connected'].includes(e.message)){
   pair=null;paired(false);await chrome.storage.session.remove('pairing');
  }
  message(pageErrors.has(e.message)?e.message:'not_connected');
 }finally{lockUI(false)}
}
async function fill(id,site){
 if(busy||!site.origin||site.id===undefined)return;clearPending();lockUI(true);message('');
 let value;
 try{
  const doc=await script('probe',site);
  if(doc.result!=='ready')throw Error('wrong_page');
  value=await request('fill',site.origin,{id});
  if(typeof value.username!=='string'||typeof value.password!=='string')throw Error('not_connected');
  const result=await script('fill',site,doc.documentId,[value.username,value.password]);
  message(['filled','password_only'].includes(result.result)?result.result:'no_form');
 }catch(e){message(pageErrors.has(e.message)?e.message:'no_form')}finally{
  if(value){value.username='';value.password='';}lockUI(false);
 }
}
function captured(result){
 const value=result?.result;
 if(typeof value?.username!=='string'||typeof value?.password!=='string'||!value.password)throw Error('no_form');
 return value;
}
$('capture').addEventListener('click',async()=>{
 if(busy||!pair)return;
 clearPending();lockUI(true);message('');
 try{
  const site=await activeTab();
  if(!site.origin||site.id===undefined){message('https_only');return}
  const doc=await script('capture',site);
  pending={site,documentId:doc.documentId,value:captured(doc)};
  $('reviewSite').textContent=site.origin;
  $('reviewUser').textContent=pending.value.username||tr('no_username');
  $('review').hidden=false;pendingTimer=setTimeout(clearPending,30000);
 }catch(e){message(pageErrors.has(e.message)?e.message:'no_form')}finally{lockUI(false);if(pending)$('saveLogin').focus();}
});
$('cancelSave').addEventListener('click',()=>{clearPending();$('capture').focus();});
$('saveLogin').addEventListener('click',async()=>{
 if(busy||!pending||!pair)return;
 lockUI(true);message('');
 let saved=false;let verified;
 try{
  const review=pending;
  verified=captured(await script('capture',review.site,review.documentId));
  if(review!==pending||verified.username!==review.value.username||verified.password!==review.value.password)throw Error('form_changed');
  await request('save',review.site.origin,{username:verified.username,password:verified.password});
  saved=true;
 }catch(e){message(pageErrors.has(e.message)?e.message:'save_failed')}finally{
  if(verified){verified.username='';verified.password='';}
  clearPending();lockUI(false);
 }
 if(saved){await refresh();message('login_saved');}
});
window.addEventListener('pagehide',clearPending,{once:true});
$('copyId').addEventListener('click',async()=>{try{await navigator.clipboard.writeText(chrome.runtime.id);message('copied')}catch{$('extensionId').select()}});
$('pair').addEventListener('click',async()=>{
 if(busy)return;const parsed=parsePairing($('pairCode').value);$('pairCode').value='';if(!parsed){message('invalid_code');return}
 lockUI(true);pair=parsed;try{
  const status=await request('status');if(!status.paired)throw Error();await chrome.storage.session.set({pairing:pair});paired(true);
 }catch{pair=null;message('not_connected')}finally{lockUI(false)}
 if(pair)void refresh();
});
$('disconnect').addEventListener('click',async()=>{if(busy)return;clearPending();lockUI(true);try{await request('disconnect')}catch{}finally{pair=null;await chrome.storage.session.remove('pairing');$('rows').replaceChildren();paired(false);message('');lockUI(false)}});
$('reload').addEventListener('click',()=>void refresh());
(async()=>{
 try{const saved=(await chrome.storage.session.get('pairing')).pairing;
  if(saved&&Number.isInteger(saved.port)&&typeof saved.token==='string')pair=parsePairing(saved.port+':'+saved.token);
 }catch{}paired(!!pair);if(pair)void refresh();
})();

function pattern(site){return 'https://'+new URL(site.origin).hostname+'/*'}
async function updateAlerts(site){
 const enabled=(await chrome.permissions.getAll()).origins?.includes(pattern(site))===true;
 $('alerts').hidden=false;
 $('toggleAlerts').textContent=tr(enabled?'disable_alerts':'enable_alerts');
 $('toggleAlerts').setAttribute('aria-pressed',String(enabled));
}
$('toggleAlerts').addEventListener('click',async()=>{
 const site=currentSite;
 if(!site||busy||!pair)return;
 const origins=[pattern(site)];
 const disable=$('toggleAlerts').getAttribute('aria-pressed')==='true';
 lockUI(true);
 try{
  if(disable){
   await chrome.tabs.sendMessage(site.id,{type:'disable'},{frameId:0}).catch(()=>{});
   await chrome.permissions.remove({origins});
   await chrome.runtime.sendMessage({type:'sync'});
  }else{
   if(!await chrome.permissions.request({origins})){message('denied');return}
   const result=await chrome.runtime.sendMessage({type:'sync'});
   if(!result?.ok)throw Error();
   const tab=await activeTab();
   if(tab.id!==site.id||tab.origin!==site.origin)throw Error();
   await chrome.scripting.executeScript({target:{tabId:site.id,frameIds:[0]},files:['form.js','prompt.js']});
  }
  message(disable?'alerts_off':'alerts_on');
 }catch{message('reload_site')}finally{await updateAlerts(site);lockUI(false)}
});
$('pairCode').addEventListener('keydown',e=>{if(e.key==='Enter')$('pair').click()});
