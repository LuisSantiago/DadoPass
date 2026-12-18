export function parsePairing(value){
 const match=/^([1-9][0-9]{0,4}):([A-Za-z0-9_-]{43})$/.exec(value.trim());
 if(!match||Number(match[1])>65535)return null;
 return {port:Number(match[1]),token:match[2]};
}
export function webOrigin(raw){
 try{const u=new URL(raw);return u.protocol==='https:'&&!u.username&&!u.password?u.origin:null}catch{return null}
}
// This function is serialized into the active tab's isolated world. No background
// content script, hidden frame, page-wide credential provider or automatic submit.
export function fillLogin(origin,username,password){
 if(window.top!==window||location.protocol!=='https:'||location.origin!==origin)return 'wrong_page';
 const visible=i=>i instanceof HTMLInputElement&&!i.disabled&&!i.readOnly&&i.getClientRects().length>0&&getComputedStyle(i).visibility==='visible';
 const candidates=[...document.querySelectorAll('input[type="password"]')].filter(visible);
 if(candidates.length!==1)return 'no_form';
 const pass=candidates[0],form=pass.form;
 if(pass.autocomplete==='new-password')return 'unsafe_form';
 if(form){
  try{if(new URL(form.action,location.href).origin!==origin||form.method.toLowerCase()!=='post')return 'unsafe_form'}catch{return 'unsafe_form'}
 }
 const group=[...(form||document).querySelectorAll('input')].filter(i=>visible(i)&&['text','email','tel'].includes(i.type)&&i!==pass);
 const explicit=group.filter(i=>i.autocomplete==='username'||i.autocomplete==='email');
 const likely=group.filter(i=>i.type==='email'||/(user|login|email|account)/i.test(i.name+' '+i.id));
 const user=explicit.length===1?explicit[0]:explicit.length===0&&likely.length===1?likely[0]:undefined;
 const set=(el,value)=>{
  Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,'value').set.call(el,value);
  el.dispatchEvent(new Event('input',{bubbles:true}));el.dispatchEvent(new Event('change',{bubbles:true}));
 };
 if(username&&user)set(user,username);
 if(location.origin!==origin||!pass.isConnected||!visible(pass))return 'wrong_page';
 if(form){try{if(new URL(form.action,location.href).origin!==origin||form.method.toLowerCase()!=='post')return 'unsafe_form'}catch{return 'unsafe_form'}}
 set(pass,password);
 return username&&!user?'password_only':'filled';
}
