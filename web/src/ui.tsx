import {type ReactNode,useEffect,useRef} from 'react'
import {AlertCircle,Check as Tick,ChevronRight,CircleDashed,CircleX,CodeXml,Filter,FunctionSquare,GitPullRequest,Hand,Hourglass,LoaderCircle,Repeat2,Workflow,X} from 'lucide-react'
import {checkNames,manual,special,type Check,type Node,type Status} from './data'
import {useDesk} from './studio'

export function Brand(){
  return <div className="brand"><svg viewBox="0 0 34 32" fill="none" aria-hidden="true">
    <g stroke="currentColor" strokeLinecap="round" strokeLinejoin="round" strokeWidth="2.7">
      <path d="M25 5H11L4 16l7 11h14M14 16h16M19 5l-7 11 7 11"/>
    </g><circle cx="26" cy="5" r="3.2" fill="currentColor"/><circle cx="26" cy="27" r="3.2" fill="currentColor"/><circle cx="30" cy="16" r="2.6" fill="currentColor"/>
  </svg><strong>Circuit<span>PR</span></strong></div>
}
export function Icon({label,children,action,disabled,active,css=''}:{label:string,children:ReactNode,action:()=>void,disabled?:boolean,active?:boolean,css?:string}){
  return <button type="button" title={label} aria-label={label} onClick={action} disabled={disabled} className={`icon ${active?'active':''} ${css}`}>{children}</button>
}
export function BlockIcon({n,root=false}:{n:Node,root?:boolean}){
  const Kind=manual(n)?Hand:n.kind==='protocol'?GitPullRequest:n.kind==='reduction'?Repeat2:n.kind==='glob'?Filter:root?Workflow:n.kind==='opaque'?CodeXml:FunctionSquare
  return <span className={`block-icon ${manual(n)?'hand':special(n)?'special':root?'root':''}`}><Kind size={16}/></span>
}
export function StatusMark({state,label,loading=false}:{state?:Status,label?:string,loading?:boolean}){
  const Mark=loading?LoaderCircle:state==='proved'?Tick:state==='refuted'?CircleX:state==='open'?CircleDashed:Hourglass
  return <span title={loading?'Проверяется':state?checkNames[state]:'Нет результата'} className={`status ${loading?'pending':state||'empty'}`}>
    <Mark className={loading?'spin':''} size={14} strokeWidth={state==='proved'?2.6:2}/>{label}
  </span>
}
export function ResultTag({c,loading=false}:{c?:Check,loading?:boolean}){
  return <StatusMark state={c?.status} loading={loading} label={loading?'Проверяю':c?checkNames[c.status]:'Без проверки'}/>
}
export function Hint({children,tone=''}:{children:ReactNode,tone?:string}){
  return <div className={'hint '+tone}><AlertCircle size={15}/><div>{children}</div></div>
}
export function Dialog({title,children,footer,wide=false,subtitle}:{title:string,children:ReactNode,footer?:ReactNode,wide?:boolean,subtitle?:string}){
  const d=useDesk()
  const ref=useRef<HTMLDialogElement>(null)
  useEffect(()=>{
    const el=ref.current!
    el.showModal()
    const first=el.querySelector<HTMLElement>('[data-focus]')
    if(first)first.focus()
    return ()=>el.close()
  },[])
  return <dialog ref={ref} aria-label={title} onCancel={e=>{e.preventDefault();d.close()}} className={wide?'wide':''}
    onClick={e=>{if(e.target===ref.current&&!d.busy)d.close()}}>
    <div className="dialog-box"><header><div><h2>{title}</h2>{subtitle&&<p>{subtitle}</p>}</div><Icon label="Закрыть" action={d.close}><X/></Icon></header>
    <div className="dialog-body scroll">{d.error&&<Hint tone="danger">{d.error}</Hint>}{children}</div>
    {footer&&<footer>{footer}</footer>}</div>
  </dialog>
}
export function Empty({title,desc,children}:{title:string,desc?:string,children?:ReactNode}){
  return <div className="empty-state"><strong>{title}</strong>{desc&&<p>{desc}</p>}{children}</div>
}
export function Anchor({text,onClick}:{text:string,onClick:()=>void}){return <button className="link" onClick={onClick}>{text} <ChevronRight size={14}/></button>}
