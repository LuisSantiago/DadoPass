export async function bridge(pair,action,origin='',fields={}){
 if(!pair)throw Error('not_connected');
 let r;
 try{r=await fetch('http://127.0.0.1:'+pair.port+'/v1/request',{method:'POST',headers:{'Content-Type':'application/json','Authorization':'Bearer '+pair.token,'X-Dado-Extension':chrome.runtime.id},body:JSON.stringify({action,origin,...fields}),cache:'no-store',credentials:'omit',redirect:'error',signal:AbortSignal.timeout(3500)})}catch{throw Error('not_connected')}
 if(!r.ok)throw Error(r.status===423?'locked':r.status===409?'login_exists':r.status===413||(r.status===400&&action==='save')?'invalid_login':r.status===500?'save_failed':'not_connected');
 return await r.json();
}
