export function parsePairing(value){
 const match=/^([1-9][0-9]{0,4}):([A-Za-z0-9_-]{43})$/.exec(value.trim());
 if(!match||Number(match[1])>65535)return null;
 return {port:Number(match[1]),token:match[2]};
}
export function webOrigin(raw){
 try{const u=new URL(raw);return u.protocol==='https:'&&!u.username&&!u.password?u.origin:null}catch{return null}
}
// Serialized into the isolated world on an explicit popup action. Keep this
// function self-contained. Never submit the form or read from a child frame.
export function loginForm(mode, origin, username='', password=''){
 if(window.top!==window||location.protocol!=='https:'||location.origin!==origin||document.visibilityState!=='visible')return 'wrong_page';
 if(mode==='probe')return 'ready';
 const visible=i=>i instanceof HTMLInputElement&&i.isConnected&&!i.matches(':disabled')&&!i.readOnly&&i.getClientRects().length>0&&getComputedStyle(i).visibility==='visible';
 const hints=i=>(i.autocomplete||'').toLowerCase().split(/\s+/);
 const passwords=()=>[...document.querySelectorAll('input[type="password"]')].filter(visible);
 const candidates=passwords();
 if(candidates.length!==1)return 'no_form';
 const pass=candidates[0],form=pass.form;
 const safeForm=()=>{
  if(!form||!form.isConnected||pass.form!==form||hints(pass).includes('new-password'))return false;
  try{
   if(typeof form.action!=='string'||new URL(form.action,location.href).origin!==origin||form.method!=='post')return false;
   // A submitter may override the form's declared destination or method.
   return [...document.querySelectorAll('button[formaction],button[formmethod],input[formaction],input[formmethod]')].every(el=>{
    if(el.form!==form||!['submit','image'].includes(el.type))return true;
    const action=el.getAttribute('formaction'), method=el.getAttribute('formmethod');
    return (action===null||new URL(action,location.href).origin===origin)&&(method===null||method.toLowerCase()==='post');
   });
  }catch{return false}
 };
 if(!safeForm())return 'unsafe_form';
 const group=[...form.elements].filter(i=>visible(i)&&['text','email','tel'].includes(i.type));
 const explicit=group.filter(i=>hints(i).some(k=>k==='username'||k==='email'));
 const likely=group.filter(i=>i.type==='email'||/(user|login|email|account)/i.test(i.name+' '+i.id));
 const matches=explicit.length?explicit:likely;
 if(matches.length>1)return 'unsafe_form';
 const user=matches[0];
 if(mode==='capture'){
  if(!pass.value)return 'empty_password';
  if(pass.value.length>512||(user?.value.length||0)>256)return 'invalid_login';
  return {username:user?.value||'',password:pass.value};
 }
 if(mode!=='fill'||typeof password!=='string'||!password)return 'invalid_login';
 const set=(el,value)=>{
  Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,'value').set.call(el,value);
  el.dispatchEvent(new Event('input',{bubbles:true}));el.dispatchEvent(new Event('change',{bubbles:true}));
 };
 if(username&&user)set(user,username);
 const still=passwords();
 if(location.origin!==origin||document.visibilityState!=='visible'||still.length!==1||still[0]!==pass)return 'wrong_page';
 if(!safeForm())return 'unsafe_form';
 set(pass,password);
 return username&&!user?'password_only':'filled';
}
