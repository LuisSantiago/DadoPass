import {useRef,useState} from 'react';
import {invoke} from '@tauri-apps/api/core';
import {openUrl} from '@tauri-apps/plugin-opener';
export type FeedbackKind='bugs'|'feature_requests'|'contacts';

const labels:Record<string,string[]> = {
 en:['Report a bug','Suggest a feature','Contact','Email','Subject','Message','Send','Sending…','Sent successfully.','Version, operating system, architecture and language are attached. Never include passwords or private data.','Could not send. Check your connection and try again.','The support service rejected the request.','The service is not accepting submissions right now.','Open GitHub issues','Feedback is unavailable in the browser demo.'],
 es:['Informar de un error','Proponer una mejora','Contacto','Correo electrónico','Asunto','Mensaje','Enviar','Enviando…','Enviado correctamente.','Se adjuntan versión, sistema operativo, arquitectura e idioma. No incluyas contraseñas ni datos privados.','No se pudo enviar. Revisa tu conexión e inténtalo de nuevo.','El servicio de soporte rechazó la solicitud.','El servicio no admite envíos en este momento.','Abrir incidencias en GitHub','El formulario no está disponible en la demo web.'],
 fr:['Signaler un bug','Proposer une amélioration','Contact','E-mail','Objet','Message','Envoyer','Envoi…','Message envoyé.','La version, le système, l’architecture et la langue sont joints. N’incluez aucune donnée privée.','Vérifiez votre connexion et réessayez.','Le serveur a refusé la demande.','Le service est indisponible.','Ouvrir les tickets GitHub','Formulaire indisponible dans la démo.'],
 de:['Fehler melden','Funktion vorschlagen','Kontakt','E-Mail','Betreff','Nachricht','Senden','Wird gesendet…','Erfolgreich gesendet.','Version, System, Architektur und Sprache werden mitgesendet. Keine privaten Daten angeben.','Verbindung prüfen und erneut versuchen.','Der Server hat die Anfrage abgelehnt.','Der Dienst nimmt derzeit keine Anfragen an.','GitHub-Issues öffnen','In der Browser-Demo nicht verfügbar.'],
 it:['Segnala un errore','Proponi una funzione','Contatto','Email','Oggetto','Messaggio','Invia','Invio…','Inviato correttamente.','Versione, sistema, architettura e lingua sono inclusi. Non inserire dati privati.','Controlla la connessione e riprova.','Il server ha rifiutato la richiesta.','Il servizio non è disponibile.','Apri segnalazioni GitHub','Non disponibile nella demo web.'],
 pt:['Reportar um erro','Sugerir uma função','Contacto','Email','Assunto','Mensagem','Enviar','A enviar…','Enviado com sucesso.','Versão, sistema, arquitetura e idioma são incluídos. Não inclua dados privados.','Verifique a ligação e tente novamente.','O servidor rejeitou o pedido.','O serviço não está disponível.','Abrir questões no GitHub','Indisponível na demonstração web.']
};
export const feedbackLabels=(lang:string)=>labels[lang]??labels.en;
export default function Feedback({lang,initial='bugs',app="DadoPass"}:{lang:string;initial?:FeedbackKind;app?:string}){
 const t=feedbackLabels(lang),[kind,setKind]=useState<FeedbackKind>(initial),[title,setTitle]=useState(''),[description,setDescription]=useState(''),[email,setEmail]=useState(''),[busy,setBusy]=useState(false),[status,setStatus]=useState<{ok:boolean;text:string}|null>(null);
 const sending=useRef(false),demo=import.meta.env.MODE==='demo';
 async function send(){
  if(sending.current||demo||!title.trim()||!description.trim()||(kind==='contacts'&&!email.trim()))return;
  sending.current=true;setBusy(true);setStatus(null);
  try{
   await invoke('submit_feedback',{kind,title:title.trim(),description:description.trim(),email:email.trim(),language:lang});
   setStatus({ok:true,text:t[8]});setTitle('');setDescription('');setEmail('');
  }catch(e){
   const code=String(e),message=/HTTP (401|403|404|405|429|5\d\d)/.test(code)?t[12]:/HTTP \d+/.test(code)?t[11]:t[10];
   setStatus({ok:false,text:message+(/^HTTP \d{3}$/.test(code)?' ('+code+')':'')});
  }finally{sending.current=false;setBusy(false)}
 }
 return <form className="dado-feedback" onSubmit={e=>{e.preventDefault();void send()}}>
  <div className="dado-feedback-tabs" role="group" aria-label={t[5]}>{(['bugs','feature_requests','contacts'] as const).map((k,i)=><button type="button" disabled={busy} aria-pressed={kind===k} key={k} onClick={()=>{setKind(k);setStatus(null)}}>{t[i]}</button>)}</div>
  <label>{t[3]}<input type="email" required={kind==='contacts'} maxLength={254} value={email} disabled={busy} onChange={e=>setEmail(e.target.value)}/></label>
  <label>{t[4]}<input required maxLength={180} value={title} disabled={busy} onChange={e=>setTitle(e.target.value)}/></label>
  <label>{t[5]}<textarea rows={4} required maxLength={6000} disabled={busy} value={description} onChange={e=>setDescription(e.target.value)}/></label>
  <small>{t[9]}</small>
  {demo&&<small>{t[14]}</small>}
  {status&&<p role={status.ok?'status':'alert'} className={status.ok?'feedback-ok':'feedback-error'}>{status.text}</p>}
  <div className="dado-feedback-actions"><button className="primary" type="submit" disabled={demo||busy||!title.trim()||!description.trim()||(kind==='contacts'&&!email.trim())}>{busy?t[7]:t[6]}</button>
  {kind!=='contacts'&&<button type="button" disabled={busy} onClick={()=>void openUrl('https://github.com/LuisSantiago/'+app+'/issues/new').catch(()=>setStatus({ok:false,text:t[10]}))}>{t[13]}</button>}</div>
 </form>
}
