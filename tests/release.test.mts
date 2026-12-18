import {test} from 'node:test';
import assert from 'node:assert/strict';
import {compareVersions,latestRelease,trustedAsset,type BuildInfo} from '../src/release.ts';
const build:BuildInfo={version:'0.10.1',platform:'linux',arch:'x86_64',build:'release',revision:'local'};
const url=(app:string,v:string)=>`https://github.com/LuisSantiago/${app}/releases/download/v${v}/app.AppImage`;
const record=(version:string,app='DadoDatabase',status='published')=>({version,status,channel:'preview',linux_x64_appimage_url:url(app,version),release_notes:'Changes'});
test('release versions: numeric ordering, preview and invalid version',()=>{
 assert.equal(compareVersions('0.10.11','0.10.9'),1);
 assert.equal(compareVersions('0.10.1-preview','0.10.1'),-1);
 assert.equal(compareVersions('1.0.0','1.0.0-rc.2'),1);
 assert.equal(compareVersions('1.0.0-alpha.10','1.0.0-alpha.9'),1);
 assert.equal(compareVersions('latest','1.0.0'),null);
});
test('only newer published releases for this application and architecture',()=>{
 const rows=[record('0.10.1-preview'),record('0.10.2-preview'),record('0.10.5','DadoNotes'),record('0.10.9','DadoDatabase','draft'),record('0.10.3-preview')];
 assert.equal(latestRelease(rows,'DadoDatabase',build)?.version,'0.10.3-preview');
 assert.equal(latestRelease(rows,'DadoDatabase',{...build,arch:'aarch64'}),null);
 assert.equal(latestRelease([record('0.10.0')],'DadoDatabase',build),null);
 assert.equal(latestRelease([{...record('0.11.0'),linux_x64_appimage_url:'https://example.com/a'}],'DadoDatabase',build),null);
});
test('download URL is fixed to official repository assets',()=>{
 assert.equal(trustedAsset(url('DadoDatabase','0.10.2-preview'),'DadoDatabase'),true);
 for(const unsafe of ['http://github.com/LuisSantiago/DadoDatabase/releases/download/v1/a','https://github.com.evil.test/LuisSantiago/DadoDatabase/releases/download/v1/a','https://github.com/LuisSantiago/DadoPass/releases/download/v1/a','https://github.com/LuisSantiago/DadoDatabase/releases/download/v1/a?extra=1','https://github.com/LuisSantiago/DadoDatabase/releases/download/v1/foo%2fbar'])assert.equal(trustedAsset(unsafe,'DadoDatabase'),false);
});
test('DadoPass accepts only application id 3 and its own compatible assets',()=>{
 const rows=[
  {...record('0.12.0','DadoPass'),application_id:2},
  {...record('0.11.3','DadoPass'),application_id:3},
  {...record('0.11.4','DadoPass'),application_id:'3'},
  {...record('0.12.1','DadoNotes'),application_id:3},
  record('0.12.2','DadoPass')
 ];
 assert.equal(latestRelease(rows,'DadoPass',build)?.version,'0.11.4');
 assert.equal(latestRelease(rows.filter(r=>!('application_id' in r)||r.application_id===2),'DadoPass',build),null);
});
