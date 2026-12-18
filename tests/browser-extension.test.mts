import test from 'node:test';
import assert from 'node:assert/strict';
import {parsePairing,webOrigin} from '../browser-extension/core.js';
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
test('form filling rejects cross-origin, insecure, new-password and ambiguous fields',async()=>{
 const {fillLogin}=await import('../browser-extension/core.js');
 class Input {
  type='text';name='';id='';autocomplete='';disabled=false;readOnly=false;isConnected=true;form:any=null;_value='';
  get value(){return this._value}set value(v){this._value=v}
  getClientRects(){return [1]}dispatchEvent(){}
 }
 const user=new Input();user.name='username';const pass=new Input();pass.type='password';
 let fields=[user,pass];
 const form={action:'https://example.test/login',method:'post',querySelectorAll:()=>fields};
 user.form=form;pass.form=form;
 const doc={querySelectorAll:()=>fields.filter(x=>x.type==='password')};
 const w:any={};w.top=w;
 const globals={window:w,location:{protocol:'https:',origin:'https://example.test',href:'https://example.test/login'},document:doc,HTMLInputElement:Input,getComputedStyle:()=>({visibility:'visible'})};
 const originals=new Map(Object.keys(globals).map(key=>[key,Object.getOwnPropertyDescriptor(globalThis,key)]));
 try{
  for(const [k,v] of Object.entries(globals))Object.defineProperty(globalThis,k,{configurable:true,value:v,writable:true});
  form.action='https://other.test';assert.equal(fillLogin('https://example.test','sample','synthetic'),'unsafe_form');assert.equal(pass.value,'');
  form.action='https://example.test/login';form.method='get';assert.equal(fillLogin('https://example.test','sample','synthetic'),'unsafe_form');form.method='post';
  pass.autocomplete='new-password';assert.equal(fillLogin('https://example.test','sample','synthetic'),'unsafe_form');pass.autocomplete='';
  const extra=new Input();extra.type='password';fields.push(extra);assert.equal(fillLogin('https://example.test','sample','synthetic'),'no_form');fields.pop();
  assert.equal(fillLogin('https://other.test','sample','synthetic'),'wrong_page');
  assert.equal(fillLogin('https://example.test','sample','synthetic'),'filled');assert.equal(user.value,'sample');assert.equal(pass.value,'synthetic');
 }finally{for(const [k,desc] of originals){if(desc)Object.defineProperty(globalThis,k,desc);else Reflect.deleteProperty(globalThis,k)}}
});
