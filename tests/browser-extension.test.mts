import test from 'node:test';
import assert from 'node:assert/strict';
import {parsePairing,webOrigin,loginForm} from '../browser-extension/core.js';
test('pairing allows exactly a local port and 256-bit base64url token',()=>{
 const token='a'.repeat(43);assert.deepEqual(parsePairing('54321:'+token),{port:54321,token});
 for(const raw of ['0:'+token,'65536:'+token,'https://evil.test:'+token,'1234:'+token+'?','1234:short','1234: '+token])assert.equal(parsePairing(raw),null);
});
test('origin is HTTPS and exact including nonstandard port',()=>{
 assert.equal(webOrigin('https://Example.org:443/path'),'https://example.org');
 assert.equal(webOrigin('https://example.org:8443/login'),'https://example.org:8443');
 assert.equal(webOrigin('http://example.org'),null);assert.equal(webOrigin('https://user:pass@example.org'),null);
 assert.equal(webOrigin('chrome://extensions'),null);
});
test('one-shot probe, explicit capture and fill are scoped to a visible first-party POST login',()=>{
 class Input {
  type='text';name='';id='';autocomplete='';disabled=false;readOnly=false;isConnected=true;form:any=null;_value='';
  get value(){return this._value}set value(v){this._value=v}
  getClientRects(){return [1]}matches(selector:string){return selector===':disabled'&&this.disabled}dispatchEvent(){}
 }
 const user=new Input();user.name='username';
 const pass=new Input();pass.type='password';
 const form={action:'https://example.test/login',method:'post',isConnected:true,elements:[user,pass]};
 user.form=form;pass.form=form;
 const w:any={};w.top=w;
 let action:string|null=null,method:string|null=null;
 const submitter={type:'image',form,getAttribute:(attr:string)=>attr==='formaction'?action:method};
 const doc={visibilityState:'visible',querySelectorAll:(selector:string)=>selector.startsWith('input[type')?form.elements.filter(x=>x.type==='password'):[submitter]};
 const globals={window:w,location:{protocol:'https:',origin:'https://example.test',href:'https://example.test/login'},document:doc,HTMLInputElement:Input,getComputedStyle:()=>({visibility:'visible'})};
 const originals=new Map(Object.keys(globals).map(key=>[key,Object.getOwnPropertyDescriptor(globalThis,key)]));
 const site='https://example.test';
 try{
  for(const [k,v] of Object.entries(globals))Object.defineProperty(globalThis,k,{configurable:true,value:v,writable:true});
  assert.equal(loginForm('probe',site),'ready');
  assert.equal(loginForm('capture',site),'empty_password');
  assert.equal(loginForm('capture','https://other.test'),'wrong_page');
  w.top={};assert.equal(loginForm('capture',site),'wrong_page');w.top=w;
  doc.visibilityState='hidden';assert.equal(loginForm('capture',site),'wrong_page');doc.visibilityState='visible';
  form.action='https://other.test';assert.equal(loginForm('fill',site,'sample','synthetic'),'unsafe_form');assert.equal(pass.value,'');
  form.action='https://example.test/login';form.method='get';assert.equal(loginForm('capture',site),'unsafe_form');form.method='post';
  action='https://other.test';assert.equal(loginForm('capture',site),'unsafe_form');action=null;
  method='get';assert.equal(loginForm('capture',site),'unsafe_form');method=null;
  pass.autocomplete='section-login new-password';assert.equal(loginForm('capture',site),'unsafe_form');pass.autocomplete='';
  const extra=new Input();extra.type='password';form.elements.push(extra);assert.equal(loginForm('capture',site),'no_form');form.elements.pop();
  pass.form=null;assert.equal(loginForm('capture',site),'unsafe_form');pass.form=form;
  assert.equal(loginForm('fill',site,'sample','synthetic'),'filled');
  assert.equal(user.value,'sample');assert.equal(pass.value,'synthetic');
  assert.deepEqual(loginForm('capture',site),{username:'sample',password:'synthetic'});
  pass.value='s'.repeat(513);assert.equal(loginForm('capture',site),'invalid_login');
 }finally{for(const [k,desc] of originals){if(desc)Object.defineProperty(globalThis,k,desc);else Reflect.deleteProperty(globalThis,k)}}
});
