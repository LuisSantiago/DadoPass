export type BuildInfo={version:string;platform:string;arch:string;build:string;revision:string};
export type ReleaseRecord={version?:unknown;status?:unknown;channel?:unknown;is_latest?:unknown;release_notes?:unknown;[key:string]:unknown};
export type Release={version:string;notes:string;url:string;channel:string};
const VERSION=/^v?(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:-([0-9A-Za-z.-]+))?(?:\+[0-9A-Za-z.-]+)?$/;
export function compareVersions(a:string,b:string):number|null{
 const x=VERSION.exec(a),y=VERSION.exec(b);if(!x||!y)return null;
 for(let i=1;i<=3;i++){const d=Number(x[i])-Number(y[i]);if(d)return Math.sign(d)}
 if(!x[4]||!y[4])return x[4]===y[4]?0:x[4]?-1:1;
 const p=x[4].split('.'),q=y[4].split('.');
 for(let i=0;i<Math.max(p.length,q.length);i++){
  if(p[i]===undefined)return -1;if(q[i]===undefined)return 1;if(p[i]===q[i])continue;
  const n=/^\d+$/.test(p[i]),m=/^\d+$/.test(q[i]);if(n&&m)return Math.sign(Number(p[i])-Number(q[i]));if(n!==m)return n?-1:1;return p[i]<q[i]?-1:1;
 }
 return 0;
}
export function trustedAsset(value:unknown,app:string):value is string{
 if(typeof value!=='string')return false;
 try{const u=new URL(value);return u.protocol==='https:'&&u.hostname==='github.com'&&!u.port&&!u.username&&!u.password&&!u.search&&!u.hash&&u.pathname.startsWith('/LuisSantiago/'+app+'/releases/download/')&&u.pathname.split('/').length===7&&!/%2f|%5c/i.test(u.pathname)}catch{return false}
}
export function latestRelease(records:unknown,app:string,build:BuildInfo):Release|null{
 if(!Array.isArray(records))return null;
 const keys=build.platform==='windows'&&build.arch==='x86_64'?['windows_x64_msi_url','windows_x64_zip_url']:
 build.platform==='macos'&&build.arch==='aarch64'?['macos_arm64_dmg_url']:
 build.platform==='macos'&&build.arch==='x86_64'?['macos_x64_dmg_url']:
 build.platform==='linux'&&build.arch==='x86_64'?['linux_x64_appimage_url','linux_x64_deb_url']:
 build.platform==='linux'&&build.arch==='aarch64'?['linux_arm64_appimage_url','linux_arm64_deb_url']:[];
 const releases:Release[]=[];
 for(const raw of records){
  if(!raw||typeof raw!=='object')continue;const r=raw as ReleaseRecord;
  if(app==='DadoPass'&&r.application_id!==3&&r.application_id!=='3')continue;
  if(r.status!=='published'||typeof r.version!=='string'||compareVersions(r.version,build.version)!==1)continue;
  const url=keys.map(k=>r[k]).find(v=>trustedAsset(v,app));if(typeof url!=='string')continue;
  // A release belongs to this application only if its platform asset is in its own repository.
  releases.push({version:r.version,notes:typeof r.release_notes==='string'?r.release_notes.slice(0,6000):'',url,channel:typeof r.channel==='string'?r.channel:''});
 }
 return releases.sort((a,b)=>-(compareVersions(a.version,b.version)??0))[0]??null;
}
