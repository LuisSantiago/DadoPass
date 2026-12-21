// Optional site permission. No keystroke listener and no automatic submission.
(()=>{
 if(window!==window.top||location.protocol!=='https:')return;
 if(globalThis.dadoPrompt){void globalThis.dadoPrompt();return;}
 let active=false,revision=0;
 const t=k=>chrome.i18n.getMessage(k);
 async function check(){
  const ticket=++revision;
  active=false;
  try{
   const status=await chrome.runtime.sendMessage({type:'ready'});
   if(ticket===revision)active=!!status?.ok;
  }catch{}
 }
 globalThis.dadoPrompt=check;
 void check();
 chrome.runtime.onMessage.addListener(msg=>{
  if(msg?.type==='disable'){revision++;active=false}
  if(msg?.type==='recheck')void check();
 });
 window.addEventListener('focus',check);
 window.addEventListener('pageshow',check);
 document.addEventListener('submit',event=>{
  if(!active||!event.isTrusted||!navigator.userActivation.isActive||!chrome.runtime.id)return;
  const form=event.target;
  if(!(form instanceof HTMLFormElement)||form.target&&form.target!=='_self')return;
  const inspect=mode=>globalThis.dadoLoginForm(mode,location.origin,'','',form);
  if(inspect('eligible')!=='ready')return;
  if(!window.confirm('DadoPass · '+location.origin+'\n\n'+t('ask_save')+'\n\n'+t('before_submit')))return;
  const value=inspect('capture');
  if(typeof value==='string'){window.alert('DadoPass · '+t(value));return}
  try{
   void chrome.runtime.sendMessage({type:'approved',username:value.username,password:value.password}).catch(()=>{});
  }finally{value.username='';value.password=''}
 },true);
})();
