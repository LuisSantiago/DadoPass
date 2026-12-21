export function parsePairing(value){
 const match=/^([1-9][0-9]{0,4}):([A-Za-z0-9_-]{43})$/.exec(value.trim());
 if(!match||Number(match[1])>65535)return null;
 return {port:Number(match[1]),token:match[2]};
}
export function webOrigin(raw){
 try{const u=new URL(raw);return u.protocol==='https:'&&!u.username&&!u.password?u.origin:null}catch{return null}
}
import './form.js';
export const loginForm = globalThis.dadoLoginForm;
