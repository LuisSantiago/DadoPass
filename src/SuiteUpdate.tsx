import {forwardRef,useEffect,useImperativeHandle,useRef,useState} from 'react';
import Feedback from './Feedback';
import {createPortal} from 'react-dom';
import {invoke} from '@tauri-apps/api/core';
import {openUrl} from '@tauri-apps/plugin-opener';
import {Coffee,Info,RefreshCw,X,Download,CheckCircle2,ShieldCheck,Lightbulb,AlertCircle} from 'lucide-react';
import {evaluateCatalogue,type BuildInfo,type Release} from './release';
import {preloadCopy,MIN_PRELOAD_MS,STARTUP_TIMEOUT_MS,UPDATE_TIMEOUT_MS} from './preloadContent';
import dadoLogo from './assets/dadoestudio-logo.png';
const developer='https://www.dadoestudio.com/';
const sponsor='https://github.com/sponsors/LuisSantiago';
// about, developer, coffee, privacy, check, checking, available, current, error, download, skip, close, build, version
const words:Record<string,string[]>={
 en:['About & updates','Developed by','Buy me a coffee','Non-profit software. No telemetry or analytics. Notes, passwords and database contents are never sent to the update service. It only receives a normal connection request; feedback is voluntary.','Check for updates','Checking…','New version available','No newer compatible version found.','Could not check for updates. Try again later.','Download','Skip this version','Close','Build','Version'],
 es:['Acerca de y actualizaciones','Desarrollado por','Invítame a un café','Software sin ánimo de lucro. Sin telemetría ni analítica. Las notas, contraseñas y datos de bases de datos no se envían al servicio de actualizaciones. Solo se realiza una petición de conexión normal; el envío de comentarios es voluntario.','Buscar actualizaciones','Comprobando…','Nueva versión disponible','No se encontró una versión compatible más reciente.','No se pudo comprobar. Inténtalo más tarde.','Descargar','Omitir esta versión','Cerrar','Compilación','Versión'],
 pt:['Sobre e atualizações','Desenvolvido por','Ofereça-me um café','Software sem fins lucrativos. Sem telemetria nem análise. Nenhum dado pessoal da aplicação é enviado ao serviço de atualizações; o feedback é voluntário.','Procurar atualizações','A verificar…','Nova versão disponível','Nenhuma versão compatível mais recente.','Não foi possível verificar. Tente novamente.','Transferir','Ignorar esta versão','Fechar','Compilação','Versão'],
 fr:['À propos et mises à jour','Développé par','Offrez-moi un café','Logiciel à but non lucratif. Sans télémétrie ni analyse. Aucune donnée personnelle de l’application n’est envoyée au service de mise à jour ; les commentaires sont volontaires.','Rechercher des mises à jour','Vérification…','Nouvelle version disponible','Aucune version compatible plus récente.','Vérification impossible. Réessayez plus tard.','Télécharger','Ignorer cette version','Fermer','Compilation','Version'],
 de:['Über die App & Updates','Entwickelt von','Spendiere mir einen Kaffee','Gemeinnützige Software. Keine Telemetrie oder Analyse. Keine persönlichen App-Daten werden an den Update-Dienst gesendet; Feedback ist freiwillig.','Nach Updates suchen','Prüfe…','Neue Version verfügbar','Keine neuere kompatible Version gefunden.','Updates konnten nicht geprüft werden.','Herunterladen','Diese Version überspringen','Schließen','Build','Version'],
 it:['Informazioni e aggiornamenti','Sviluppato da','Offrimi un caffè','Software senza scopo di lucro. Nessuna telemetria o analisi. Nessun dato personale dell’app viene inviato al servizio di aggiornamento; il feedback è volontario.','Controlla aggiornamenti','Controllo…','Nuova versione disponibile','Nessuna versione compatibile più recente.','Impossibile controllare gli aggiornamenti.','Scarica','Salta questa versione','Chiudi','Build','Versione'],
 zh:['关于和更新','开发者','请我喝杯咖啡','非营利软件，无遥测或分析。更新服务不接收应用的个人数据；反馈完全自愿。','检查更新','正在检查…','有新版本','未找到更高的兼容版本。','无法检查更新。','下载','跳过此版本','关闭','构建','版本'],
 hi:['परिचय और अपडेट','विकासकर्ता','मुझे एक कॉफ़ी पिलाएँ','गैर-लाभकारी सॉफ्टवेयर। कोई टेलीमेट्री या विश्लेषण नहीं। अपडेट सेवा को निजी ऐप डेटा नहीं भेजा जाता; प्रतिक्रिया वैकल्पिक है।','अपडेट जाँचें','जाँच जारी…','नया संस्करण उपलब्ध है','नया संगत संस्करण नहीं मिला।','अपडेट जाँच नहीं सके।','डाउनलोड','इस संस्करण को छोड़ें','बंद करें','बिल्ड','संस्करण'],
 ar:['حول التطبيق والتحديثات','تطوير','ادعني إلى فنجان قهوة','برنامج غير ربحي. لا تتبع أو تحليلات. لا تُرسل بيانات التطبيق الشخصية إلى خدمة التحديث؛ الملاحظات طوعية.','التحقق من التحديثات','جارٍ التحقق…','إصدار جديد متاح','لا يوجد إصدار متوافق أحدث.','تعذر التحقق من التحديثات.','تنزيل','تخطي هذا الإصدار','إغلاق','البناء','الإصدار'],
 ru:['О программе и обновления','Разработчик','Угостите меня кофе','Некоммерческое ПО. Без телеметрии и аналитики. Личные данные приложения не отправляются службе обновлений; отзывы добровольны.','Проверить обновления','Проверка…','Доступна новая версия','Нет более новой совместимой версии.','Не удалось проверить обновления.','Скачать','Пропустить эту версию','Закрыть','Сборка','Версия'],
 ja:['アプリ情報と更新','開発者','コーヒーをおごる','非営利ソフトウェア。テレメトリや分析はありません。個人データは更新サービスに送信されず、フィードバックは任意です。','更新を確認','確認中…','新しいバージョンがあります','新しい互換バージョンはありません。','更新を確認できませんでした。','ダウンロード','このバージョンをスキップ','閉じる','ビルド','バージョン'],
 id:['Tentang & pembaruan','Dikembangkan oleh','Traktir saya kopi','Perangkat lunak nirlaba. Tanpa telemetri atau analitik. Data pribadi aplikasi tidak dikirim ke layanan pembaruan; umpan balik bersifat sukarela.','Periksa pembaruan','Memeriksa…','Versi baru tersedia','Tidak ada versi kompatibel yang lebih baru.','Tidak dapat memeriksa pembaruan.','Unduh','Lewati versi ini','Tutup','Build','Versi'],
 bn:['পরিচিতি ও আপডেট','ডেভেলপার','আমাকে এক কাপ কফি খাওয়ান','অলাভজনক সফটওয়্যার। কোনো টেলিমেট্রি বা বিশ্লেষণ নেই। ব্যক্তিগত অ্যাপ ডেটা আপডেট সেবায় পাঠানো হয় না; প্রতিক্রিয়া ঐচ্ছিক।','আপডেট পরীক্ষা করুন','পরীক্ষা হচ্ছে…','নতুন সংস্করণ উপলব্ধ','নতুন সামঞ্জস্যপূর্ণ সংস্করণ নেই।','আপডেট পরীক্ষা করা যায়নি।','ডাউনলোড','এই সংস্করণ এড়িয়ে যান','বন্ধ করুন','বিল্ড','সংস্করণ']
};
export const suiteLabels=(lang:string)=>words[lang]??words.en;

export function SuitePrinciples({lang}:{lang:string}){
 const c=preloadCopy[lang]??preloadCopy.en;
 return <ul className="suite-principles">{[c.nonProfit,c.noTelemetry,c.free].map(text=><li key={text}><CheckCircle2 size={17} aria-hidden="true"/><span>{text}</span></li>)}</ul>;
}

export function SuiteAbout({lang,build,app,version}:{lang:string;build?:BuildInfo;app:string;version?:string}){
 const t=suiteLabels(lang),c=preloadCopy[lang]??preloadCopy.en,[localBuild,setLocalBuild]=useState<BuildInfo>(),[feedback,setFeedback]=useState(false);
 useEffect(()=>{if(build)return;let active=true;void invoke<BuildInfo>('suite_build_info').then(info=>{if(active)setLocalBuild(info)}).catch(()=>{});return()=>{active=false}},[build]);
 const info=build??localBuild;const open=(url:string)=>void openUrl(url).catch(()=>alert(t[8]));
 return <div className="suite-info" dir={lang==='ar'?'rtl':undefined}>
  <div className="dado-about-brand"><img src={dadoLogo} alt="Dado Estudio"/><div><h3>{app}</h3><span>{t[13]} {info?.version??version??'…'}</span></div></div>
  {info&&<dl className="dado-about-meta"><dt>{t[12]}</dt><dd>{info.build} · {info.revision.slice(0,12)}</dd><dt>{lang==='es'?'Sistema':'System'}</dt><dd>{info.platform} / {info.arch}</dd></dl>}
  <SuitePrinciples lang={lang}/>
  <p>{c.privacyDetail}</p>
  <div className="dado-about-actions"><button type="button" onClick={()=>open(developer)}>dadoestudio.com</button><button type="button" onClick={()=>open(sponsor)}><Coffee size={15}/>{t[2]}</button><button type="button" aria-expanded={feedback} onClick={()=>setFeedback(v=>!v)}>{lang==='es'?'Soporte y contacto':'Support & contact'}</button></div>
  {feedback&&<Feedback lang={lang} app={app}/>}

 </div>;
}

type Mode='preload'|'manual'|'update';
type Status='store'|'idle'|'checking'|'current'|'available'|'unavailable'|'disabled'|'error'|'skipped';
export type SuiteUpdateHandle={openUpdates:()=>void};
type Props={app:string;lang:string;ready:boolean;auto:boolean;compact?:boolean;version?:string;
 showAtStartup:boolean;onShowAtStartup:(show:boolean)=>void;onAuto?:(value:boolean)=>void;onDialogOpen?:(open:boolean)=>void};
const sleep=(ms:number)=>new Promise<void>(resolve=>setTimeout(resolve,ms));
function deadline<T>(promise:Promise<T>,ms:number):Promise<T>{
 let timer:ReturnType<typeof setTimeout>;
 return Promise.race([promise,new Promise<never>((_,reject)=>{timer=setTimeout(()=>reject(new Error('timeout')),ms)})]).finally(()=>clearTimeout(timer));
}
function wasSkipped(app:string,release:string):boolean{
 try{return localStorage.getItem('dado.skip.'+app)===release}catch{return false}
}

export const SuiteUpdate=forwardRef<SuiteUpdateHandle,Props>(function SuiteUpdate({
 app,lang,ready,auto,compact=false,version,showAtStartup,onShowAtStartup,onAuto,onDialogOpen
},ref){
 const t=suiteLabels(lang),c=preloadCopy[lang]??preloadCopy.en;
 const [build,setBuild]=useState<BuildInfo>(),[pending,setPending]=useState<Release|null>(null);
 const [mode,setMode]=useState<Mode|null>(null),[status,setStatus]=useState<Status>('idle'),[downloadError,setDownloadError]=useState(false);
 const [tipIndex]=useState(()=>Math.floor(Math.random()*3));
 const modeRef=useRef<Mode|null>(null),checked=useRef(false),checking=useRef(false),dismissedCheck=useRef(false),dialogRef=useRef<HTMLDialogElement>(null);
 function show(next:Mode|null){modeRef.current=next;setMode(next);onDialogOpen?.(next!==null)}
 useEffect(()=>{
  const dialog=dialogRef.current;
  if(mode&&dialog&&!dialog.open)dialog.showModal();
 },[mode]);
 useEffect(()=>{if(ready)void invoke<BuildInfo>('suite_build_info').then(setBuild).catch(()=>{})},[ready]);

 async function check(manual=false,minDuration=0,timeout=UPDATE_TIMEOUT_MS,mayOpenUpdate=false){
  if(manual&&modeRef.current!=='preload')show('manual');
  if(checking.current)return;
  if(!ready){setStatus('error');return}
  checking.current=true;
  dismissedCheck.current=false;
  const start=Date.now();
  setStatus('checking');setPending(null);setDownloadError(false);
  let result:Status='error',release:Release|null=null;
  try{
   const {info,records}=await deadline((async()=>{
    const info=build??await invoke<BuildInfo>('suite_build_info');
    const records=info.store?null:await invoke<unknown>('suite_releases');
    return {info,records};
   })(),timeout);
   setBuild(info);
   if(info.store){setStatus('store');checking.current=false;return;}
   const answer=evaluateCatalogue(records,app,info);
   result=answer.status;
   if(answer.status==='available'){
    release=answer.release;
    if(!manual&&wasSkipped(app,release.version))result='skipped';
   }
  }catch{/* Don't claim to be up to date if the service could not be reached. */}
  await sleep(Math.max(0,minDuration-(Date.now()-start)));
  checking.current=false;
  setPending(release);setStatus(result);
  // A dismissed welcome screen never reappears. A genuinely new update can
  // still be offered in the separate update dialog if background checks are enabled.
  if(mayOpenUpdate&&!dismissedCheck.current&&result==='available'&&!modeRef.current)show('update');
 }
 useImperativeHandle(ref,()=>({openUpdates:()=>void check(true)}));
 useEffect(()=>{
  if(!ready||checked.current)return;
  checked.current=true;
  if(showAtStartup)show('preload');
  if(auto)void check(false,showAtStartup?MIN_PRELOAD_MS:0,showAtStartup?STARTUP_TIMEOUT_MS:UPDATE_TIMEOUT_MS,!showAtStartup);
  else if(showAtStartup)setStatus('disabled');
 },[ready,auto,showAtStartup]);

 function dismiss(){if(checking.current)dismissedCheck.current=true;show(null);if(dialogRef.current?.open)dialogRef.current.close()}
 function skip(){
  if(pending){try{localStorage.setItem('dado.skip.'+app,pending.version)}catch{}}
  setStatus('skipped');dismiss();
 }
 async function download(){
  if(!pending)return;
  try{await openUrl(pending.url);dismiss()}catch{setDownloadError(true)}
 }
 const busy=status==='checking';
 const statusText=build?.store?(lang==='es'?'Las actualizaciones se gestionan desde Microsoft Store.':'Updates are managed by Microsoft Store.'):busy?t[5]:status==='available'?t[6]:status==='current'?c.current:
 status==='store'?(lang==='es'?'Las actualizaciones se gestionan desde Microsoft Store.':'Updates are managed by Microsoft Store.'):status==='unavailable'?c.unavailable:status==='disabled'?c.disabled:status==='skipped'?c.skipped:status==='error'?t[8]:'';
 const versionText=build?.version??version??'…';
 const isPreload=mode==='preload';
 const canDownload=!build?.store&&!!pending&&(status==='available'||status==='skipped');
 return <>
  <button type="button" className="suite-trigger" title={t[0]} aria-label={t[0]} onClick={()=>show('manual')}>
   {busy?<RefreshCw size={16} className="spinning"/>:<Info size={16}/>} {!compact&&t[0]}
  </button>
  {busy&&!mode&&<span className="suite-progress suite-mini-progress" role="progressbar" aria-label={t[5]}/>}
  {mode&&createPortal(<dialog ref={dialogRef} className={isPreload?'suite-dialog dado-preload':'suite-dialog'} aria-label={isPreload?c.title:t[0]} dir={lang==='ar'?'rtl':undefined} onCancel={e=>{e.preventDefault();dismiss()}} onClose={()=>{if(modeRef.current!==null&&!dialogRef.current?.open)show(null)}}>
   {isPreload?<div className="preload-heading"><div><div className="preload-kicker">{c.title}</div><h2>{app}</h2><p>{c.installed}: <b>v{versionText}</b></p></div><img className="preload-logo" src={dadoLogo} alt="Dado Estudio"/></div>:
    <div className="suite-menu" style={{justifyContent:'space-between',marginTop:0}}><h2>{status==='available'?t[6]:t[0]}</h2><button type="button" aria-label={t[11]} onClick={dismiss}><X size={15}/></button></div>}
   {isPreload?<>
    <SuitePrinciples lang={lang}/>
    <div className="preload-tip"><Lightbulb size={18} aria-hidden="true"/><div><strong>{c.tip}</strong><p>{c.tips[tipIndex]}</p></div></div>
   </>:<SuiteAbout app={app} lang={lang} build={build} version={version}/>}
   <div className={'preload-update '+status} role="status" aria-live="polite">
    <div className="preload-status-line">{busy?<RefreshCw className="spinning" size={17}/>:status==='current'?<ShieldCheck size={19}/>:status==='error'||status==='unavailable'?<AlertCircle size={18}/>:status==='available'?<Download size={18}/>:<Info size={18}/>}<span>{statusText||t[4]}</span></div>
    {busy&&<div className="suite-progress" role="progressbar" aria-label={t[5]}/>}
    {pending&&<div className="preload-version"><b>v{versionText}</b><span aria-hidden="true">→</span><b>v{pending.version.replace(/^v/,'')}</b></div>}
    {!isPreload&&pending?.notes&&<pre>{pending.notes}</pre>}
    {downloadError&&<p className="preload-error">{t[8]}</p>}
   </div>
   {isPreload?<div className="preload-footer">
    <label className="preload-check"><input type="checkbox" checked={showAtStartup} onChange={e=>onShowAtStartup(e.target.checked)}/>{c.showAtStartup}</label>
    <div className="preload-actions">{status==='available'&&pending?<><button type="button" onClick={skip}>{t[10]}</button><button type="button" className="primary" onClick={()=>void download()}><Download size={15}/>{t[9]}</button></>:<>
     {canDownload&&<button type="button" onClick={()=>void download()}>{t[9]}</button>}
     {(status==='disabled'||status==='error'||status==='unavailable')&&<button type="button" onClick={()=>void check(true,MIN_PRELOAD_MS)}>{t[4]}</button>}
     <button type="button" className="primary" onClick={dismiss}>{c.continue}</button>
    </>}</div>
   </div>:<>
    {onAuto&&!build?.store&&<label className="preload-check"><input type="checkbox" checked={auto} onChange={e=>onAuto(e.target.checked)}/>{t[4]}</label>}
    <label className="preload-check"><input type="checkbox" checked={showAtStartup} onChange={e=>onShowAtStartup(e.target.checked)}/>{c.showAtStartup}</label>
    <div className="suite-menu">{canDownload?<><button type="button" onClick={skip}>{t[10]}</button><button type="button" className="primary" onClick={()=>void download()}><Download size={15}/>{t[9]}</button></>:<button type="button" disabled={busy||!!build?.store} onClick={()=>void check(true)}>{t[4]}</button>}<button type="button" onClick={dismiss}>{t[11]}</button></div>
   </>}
  </dialog>,document.body)}
 </>;
});
