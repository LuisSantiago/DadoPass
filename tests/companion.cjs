// Exercise a real isolated MV3 extension with a fake loopback vault and synthetic pages.
const {chromium}=require('playwright');
const assert=require('node:assert/strict');
const fs=require('node:fs'),path=require('node:path'),os=require('node:os'),http=require('node:http');
(async()=>{
 const dir=fs.mkdtempSync(path.join(os.tmpdir(),'dado-test-'));
 const ext=path.join(dir,'extension');
 fs.cpSync('browser-extension',ext,{recursive:true});
 const manifest=JSON.parse(fs.readFileSync(path.join(ext,'manifest.json')));
 // Pre-authorize just the disposable fixture domain instead of automating the permission UI.
 manifest.host_permissions.push('https://demo.invalid/*');
 fs.writeFileSync(path.join(ext,'manifest.json'),JSON.stringify(manifest));
 const saved=[];
 const server=http.createServer((req,res)=>{
  let data='';req.on('data',c=>data+=c);req.on('end',()=>{
   if(req.method!=='POST'||req.headers.authorization!=='Bearer '+'X'.repeat(43)){res.writeHead(403);res.end();return}
   const msg=JSON.parse(data);
   if(msg.action==='save')saved.push(msg);
   res.writeHead(200,{'Content-Type':'application/json'});
   res.end(JSON.stringify({paired:true,save_login:true,items:[],saved:true}));
  });
 });
 await new Promise(resolve=>server.listen(0,'127.0.0.1',resolve));
 let ctx;
 try{
  ctx=await chromium.launchPersistentContext(path.join(dir,'profile'),{channel:'chromium',headless:true,
   args:['--disable-extensions-except='+ext,'--load-extension='+ext]});
  const worker=ctx.serviceWorkers()[0]||await ctx.waitForEvent('serviceworker');
  const id=new URL(worker.url()).hostname;
  const popup=await ctx.newPage();
  await popup.goto('chrome-extension://'+id+'/popup.html');
  await popup.locator('#pairCode').fill(server.address().port+':'+'X'.repeat(43));
  await popup.locator('#pair').click();
  await popup.locator('#vault').waitFor();
  assert.ok(await popup.evaluate(async()=> (await chrome.runtime.sendMessage({type:'sync'})).ok));
  await popup.screenshot({path:'companion-paired.png'});
  const tab=await ctx.newPage();
  await tab.route('https://demo.invalid/**',route=>route.fulfill({contentType:'text/html',body:
    '<form method="post"><input type=email name=email value="demo@example.invalid"><input type=password autocomplete=current-password><button>OK</button></form><script>document.onsubmit=e=>{e.preventDefault();document.body.dataset.sent="yes"}</script>'}));
  await tab.goto('https://demo.invalid/');
  await tab.locator('input[type=password]').fill('fictional-test');
  await tab.waitForTimeout(600);
  let prompts=0,approve=false;
  tab.on('dialog',async d=>{assert.equal(d.type(),'confirm');assert.ok(d.message().includes('https://demo.invalid'));prompts++;await (approve?d.accept():d.dismiss())});
  async function submit(){
   await tab.locator('button').click();
   await tab.waitForTimeout(350);
   assert.equal(await tab.locator('body').getAttribute('data-sent'),'yes');
  }
  await submit();assert.equal(prompts,1);assert.equal(saved.length,0);
  approve=true;await submit();assert.equal(saved.length,1);assert.equal(saved[0].origin,'https://demo.invalid');
  await tab.evaluate(()=>{const p=document.querySelector('[type=password]');p.autocomplete='new-password';p.after(p.cloneNode())});
  await tab.locator('[type=password]').last().fill('fictional-test');
  await submit();assert.equal(saved.length,2);
  await tab.locator('form').evaluate(el=>el.action='https://other.invalid/');
  await submit();assert.equal(prompts,3);assert.equal(saved.length,2);
  await tab.locator('form').evaluate(el=>{el.action='/';el.method='get'});
  await submit();assert.equal(prompts,3);assert.equal(saved.length,2);
  await tab.locator('form').evaluate(el=>{el.method='post';el.action='/next';document.onsubmit=null});
  await Promise.all([tab.waitForURL('https://demo.invalid/next'),tab.locator('button').click()]);
  await tab.waitForTimeout(600);
  assert.equal(saved.length,3);
  assert.equal(prompts,4);
  console.log('Passed pairing, cancel, login, registration, cross-origin rejection and GET rejection');
 }finally{if(ctx)await ctx.close();server.close();fs.rmSync(dir,{recursive:true,force:true})}
})().catch(err=>{console.error(err);process.exitCode=1});
