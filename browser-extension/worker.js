import {bridge} from './bridge.js';
import {parsePairing,webOrigin} from './core.js';

const scriptId='dadopass-save-prompts';
async function syncSites(){
 const {origins=[]}=await chrome.permissions.getAll();
 const matches=origins.filter(v=>/^https:\/\/[^*/]+\/\*$/.test(v));
 const registered=(await chrome.scripting.getRegisteredContentScripts({ids:[scriptId]})).length;
 if(!matches.length){
  if(registered)await chrome.scripting.unregisterContentScripts({ids:[scriptId]});
  return;
 }
 const config={id:scriptId,matches,js:['form.js','prompt.js'],runAt:'document_start',allFrames:false,world:'ISOLATED'};
 if(registered)await chrome.scripting.updateContentScripts([config]);
 else await chrome.scripting.registerContentScripts([config]);
}
let queue=Promise.resolve();
function schedule(){queue=queue.catch(()=>{}).then(syncSites);return queue}
chrome.runtime.onInstalled.addListener(()=>void schedule());
chrome.runtime.onStartup.addListener(()=>void schedule());
chrome.permissions.onRemoved.addListener(()=>void schedule());
chrome.permissions.onAdded.addListener(()=>void schedule());

async function handle(msg,sender){
 if(sender.id!==chrome.runtime.id)return {ok:false};
 if(msg?.type==='sync' && sender.url===chrome.runtime.getURL('popup.html')){
  await schedule();
  return {ok:true};
 }
 if(!['ready','approved'].includes(msg?.type)||sender.frameId!==0||!sender.tab||!sender.documentId)return {ok:false};
 // Use the browser's document identity, never an address from a message.
 const origin=webOrigin(sender.url);
 if(!origin||sender.origin!==origin||!await chrome.permissions.contains({origins:['https://'+new URL(origin).hostname+'/*']}))return {ok:false};
 const {pairing}=await chrome.storage.session.get('pairing');
 const pair=pairing&&parsePairing(pairing.port+':'+pairing.token);
 if(!pair)return {ok:false};
 if(msg.type==='ready'){
  const status=await bridge(pair,'status');
  return {ok:status.paired===true&&status.save_login===true};
 }
 const tabId=sender.tab.id;
 let label='!',key='save_failed';
 try{
  if(typeof msg.username!=='string'||typeof msg.password!=='string'||!msg.password||msg.username.length>256||msg.password.length>512)throw Error('invalid_login');
  const result=await bridge(pair,'save',origin,{username:msg.username,password:msg.password});
  if(result.saved===true){label='OK';key='login_saved'}
 }catch(error){
  if(['login_exists','not_connected','locked','invalid_login'].includes(error.message))key=error.message;
 }finally{msg.username='';msg.password=''}
 await chrome.action.setBadgeBackgroundColor({tabId,color:label==='OK'?'#167348':'#a34321'});
 await chrome.action.setBadgeText({tabId,text:label});
 await chrome.action.setTitle({tabId,title:'DadoPass · '+chrome.i18n.getMessage(key)});
 return {ok:label==='OK'};
}
chrome.runtime.onMessage.addListener((msg,sender,reply)=>{
 handle(msg,sender).then(reply,()=>reply({ok:false}));
 return true;
});
