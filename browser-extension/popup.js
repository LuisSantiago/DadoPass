import {parsePairing,webOrigin,fillLogin} from './core.js';
const $=id=>document.getElementById(id);
const tr=key=>chrome.i18n.getMessage(key)||key;
const message=key=>{$('message').textContent=key?tr(key):''};
for(const el of document.querySelectorAll('[data-msg]'))el.textContent=tr(el.dataset.msg);
$('extensionId').value=chrome.runtime.id;
let pair=null,origin=null,tabId=null,busy=false;
function paired(value){$('pairing').hidden=value;$('vault').hidden=!value;$('state').textContent=tr(value?'paired':'unpaired')}
function lockUI(value){busy=value;for(const b of document.querySelectorAll('button'))b.disabled=value}
async function request(action,origin='',id){
 if(!pair)throw Error('not_connected');
 let r;
 try{r=await fetch('http://127.0.0.1:'+pair.port+'/v1/request',{method:'POST',headers:{'Content-Type':'application/json','Authorization':'Bearer '+pair.token,'X-Dado-Extension':chrome.runtime.id},body:JSON.stringify({action,origin,...(id?{id}:{})}),cache:'no-store',credentials:'omit',redirect:'error',signal:AbortSignal.timeout(3500)})}catch{throw Error('not_connected')}
 if(!r.ok)throw Error(r.status===423?'locked':'not_connected');
 return await r.json();
}
async function activeTab(){
 const [tab]=await chrome.tabs.query({active:true,currentWindow:true});
 return {id:tab?.id,origin:webOrigin(tab?.url||'')};
}
async function refresh(){
 if(busy||!pair)return;
 lockUI(true);message('');$('rows').replaceChildren();
 try{
  await request('status');
  const current=await activeTab();tabId=current.id;origin=current.origin;$('site').textContent=origin||'';
  if(!origin||tabId===undefined){message('https_only');return}
  const {items}=await request('list',origin);
  if(!Array.isArray(items)||!items.length){message('no_matches');return}
  for(const item of items){
   if(typeof item.id!=='string')continue;
   const b=document.createElement('button');b.className='credential';
   const title=document.createElement('strong');title.textContent=String(item.title);
   const detail=document.createElement('span');detail.textContent=String(item.username||'');
   b.append(title,detail);b.addEventListener('click',()=>void fill(item.id,origin,tabId));$('rows').append(b);
  }
 }catch(e){message(e.message==='locked'?'locked':'not_connected')}finally{lockUI(false)}
}
async function fill(id,expectedOrigin,expectedTab){
 if(busy||!expectedOrigin||expectedTab===undefined)return;lockUI(true);message('');
 try{
  const current=await activeTab();if(current.id!==expectedTab||current.origin!==expectedOrigin)throw Error('wrong_page');
  const value=await request('fill',expectedOrigin,id);
  const after=await activeTab();if(after.id!==expectedTab||after.origin!==expectedOrigin)throw Error('wrong_page');
  if(typeof value.username!=='string'||typeof value.password!=='string')throw Error('not_connected');
  try{
   const [result]=await chrome.scripting.executeScript({target:{tabId:expectedTab,frameIds:[0]},world:'ISOLATED',func:fillLogin,args:[expectedOrigin,value.username,value.password]});
   message(['filled','password_only','wrong_page','no_form','unsafe_form'].includes(result?.result)?result.result:'no_form');
  }finally{value.username='';value.password='';}
 }catch(e){message(['wrong_page','locked','not_connected'].includes(e.message)?e.message:'no_form')}finally{lockUI(false)}
}
$('copyId').addEventListener('click',async()=>{try{await navigator.clipboard.writeText(chrome.runtime.id);message('copied')}catch{$('extensionId').select()}});
$('pair').addEventListener('click',async()=>{
 if(busy)return;const parsed=parsePairing($('pairCode').value);$('pairCode').value='';if(!parsed){message('invalid_code');return}
 lockUI(true);pair=parsed;try{
  await request('status');await chrome.storage.session.set({pairing:pair});paired(true);
 }catch{pair=null;message('not_connected')}finally{lockUI(false)}
 if(pair)void refresh();
});
$('disconnect').addEventListener('click',async()=>{if(busy)return;lockUI(true);try{await request('disconnect')}catch{}finally{pair=null;await chrome.storage.session.remove('pairing');$('rows').replaceChildren();paired(false);message('');lockUI(false)}});
$('reload').addEventListener('click',()=>void refresh());
(async()=>{
 try{const saved=(await chrome.storage.session.get('pairing')).pairing;
  if(saved&&Number.isInteger(saved.port)&&typeof saved.token==='string')pair=parsePairing(saved.port+':'+saved.token);
 }catch{}paired(!!pair);if(pair)void refresh();
})();
