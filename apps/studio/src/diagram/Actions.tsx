import {useState} from 'react'
import {ChevronDown,CornerDownRight,RotateCcw} from 'lucide-react'
import {actionName,actionText,boot,getNode,outcomeName,title,type ActionPoint,type ActionResult,type Node} from '../data'
import {useDesk} from '../studio'
import './actions.css'

type State=ActionPoint&{next?:Record<string,number>}
const choices=['yes','ready','continue','item','no','pending','residual','end']
const priority=(x:string)=>choices.includes(x)?choices.indexOf(x):choices.length
function states(n?:Node):State[]{
  const v=n?.behavior?.states
  return Array.isArray(v)&&v.every(s=>s&&typeof s.text==='string'&&typeof s.kind==='string')?v:[]
}

function walk(graph:State[],plan:string[]){
  const rows:{id:number,event:State,outcome:string,options:string[],repeat:boolean}[]=[]
  const seen=new Set<number>()
  let id:number|undefined=0
  while(typeof id==='number'&&graph[id]){
    const event:State=graph[id]
    const options=Object.keys(event.next||{}).sort((a,b)=>priority(a)-priority(b)||a.localeCompare(b,'en',{numeric:true}))
    const outcome=options.includes(plan[rows.length])?plan[rows.length]:options[0]
    const repeat=seen.has(id)&&rows.length>=plan.length
    rows.push({id,event,outcome,options,repeat})
    if(repeat||outcome==='pending'&&rows.length===plan.length)break
    if(rows.length>plan.length)seen.add(id)
    id=event.next?.[outcome]
  }
  return rows
}

export function Difference({value,labels=['Схема','Rust']}:{value:ActionResult,labels?:[string,string]}){
  const {before,after}=value
  if(!before||!after)return null
  const edges=before.kind===after.kind&&before.text===after.text
  return <div className="actions-diff">
    {[before,after].map((s,i)=><div key={i}><span>{labels[i]}</span><code>{actionText(s)}{edges?' → '+s.outcomes?.join(' / '):''}</code></div>)}
  </div>
}

export default function Actions(){
  const d=useDesk(),n=d.n,c=d.current
  const result=c?.method==='source-trace'?c.evidence as ActionResult|undefined:undefined
  const [plans,update]=useState<[string[],string[]]>()
  const witness=result?.path?.map(x=>x.outcome)||[]
  const defaults=(kind?:string)=>kind==='try'?[...witness,'residual']:witness
  const left=walk(states(n),plans?.[0]||defaults(result?.before?.kind))
  const right=walk(states(getNode(d.v.code,n.id)),plans?.[1]||defaults(result?.after?.kind))
  const methods=d.s.nodes.filter(x=>x.kind==='trace')
  const differs=(i:number)=>{
    const a=left[i],b=right[i]
    return !a||!b||a.event.kind!==b.event.kind||a.event.text!==b.event.text||a.options.join('\n')!==b.options.join('\n')
  }
  const first=left.findIndex((_,i)=>differs(i))
  const mismatch=first>=0&&!!right[first]&&c?.status==='refuted'
  const label=c?.status==='proved'?'Порядок совпадает':c?.status==='refuted'?'Есть расхождение':c?'Проверка неполна':'Порядок не проверен'
  const source=(id:number)=>d.choose(n.id,'trace:'+id,[],'source')
  function lane(rows:typeof left,side:'shared'|'schema'|'rust',start=0){
    const choose=(i:number,outcome:string)=>{
      const next=[...rows.slice(0,i).map(x=>x.outcome),outcome]
      update([side==='rust'?left.map(x=>x.outcome):next,side==='schema'?right.map(x=>x.outcome):next])
    }
    return <ol className="actions-pathway">
      {rows.slice(start).map(({event:s,outcome,options,repeat},offset)=>{
        const i=start+offset,jump=side!=='schema'&&right[i]&&(side==='rust'||first===-1||i<=first)
        const branch=options.length>1||s.kind==='match'
        const text=actionText(s)
        const content=['await','try','open'].includes(s.kind)||s.text==='FromResidual'?<span>{text}</span>:<code>{text}</code>
        return <li key={i} className={s.kind==='return'?'finish':''}>
          <div className="actions-marker">{side==='shared'?i+1:'·'}</div>
          <div className="actions-kind">{actionName[s.kind]||s.kind}</div>
          <div className="actions-event">
            {jump?<button className="actions-jump" title="Показать в Rust" onClick={()=>source(right[i].id)}>{content}</button>:content}
            {repeat&&<span className="actions-return"><CornerDownRight size={14}/> Возврат к шагу {rows.findIndex(x=>x.id===rows[i].id)+1}</span>}
            {s.kind==='try'&&outcome==='residual'&&<small>При Err для Result или None для Option</small>}
            {outcome==='pending'&&i===rows.length-1&&<span className="actions-return">Pending · пауза до нового опроса
              <button className="actions-origin" onClick={()=>choose(i+1,'ready')}>Повторить опрос</button></span>}
          </div>
          {branch&&<div className="actions-choice">
            {options.map(key=><button key={key} aria-pressed={!repeat&&outcome===key} onClick={()=>choose(i,key)}>{outcomeName[key]||key}</button>)}
          </div>}
        </li>
      })}
    </ol>
  }
  return <main className="sheet trace-workspace">
    <div className="actions-body">
      <div className="actions-title">
        <div>
          <button className="actions-path" onClick={()=>d.choose(n.id,'',[],'source')}>{n.implementation?.file} · {n.id.split('::').slice(0,-1).join('::')||'Rust'}</button>
          <h1>{title(n)}{methods.length>1&&<><ChevronDown size={20}/><select aria-label="Метод" value={n.id} onChange={e=>d.choose(e.target.value,'',[],'rules',false)}>{methods.map(m=><option key={m.id} value={m.id}>{m.id}</option>)}</select></>}</h1>
        </div>
        <button className={'actions-verdict '+(c?.status||'')} onClick={()=>d.choose(n.id,'',[],'proof')}>{label}</button>
      </div>
      <div className="actions-intro">
        <span>{n.note||'Выберите исходы на схеме, чтобы проследить путь.'}</span>
        {plans&&<button onClick={()=>update(undefined)}><RotateCcw size={13}/>{c?.status==='refuted'?'К расхождению':'Сначала'}</button>}
      </div>
      {!!left.length&&(!mismatch||first>0)&&lane(mismatch?left.slice(0,first):left,'shared')}
      {!left.length&&<p>Нет доступных действий.</p>}
      {mismatch&&<section className="actions-fork">
        <h2>{left[first].event.kind==='try'&&right[first].event.kind!=='try'?'В Rust на этом шаге нет выхода через ?':
            'Пути расходятся на шаге '+(first+1)}</h2>
        <div className="actions-lanes">
          <section><h3>Схема</h3>{lane(left,'schema',first)}</section>
          <section><h3>Rust <button className="actions-origin" onClick={()=>source(right[first].id)}>Открыть код</button></h3>{lane(right,'rust',first)}</section>
        </div>
      </section>}
      <footer>
        <span>Проверяем явные шаги при заданных исходах. Внутренние эффекты вызовов, значения, панику, отмену и Drop не моделируем.</span>
        {!boot.readOnly&&<button onClick={()=>d.setModal('raw')}>Изменить правило</button>}
      </footer>
    </div>
  </main>
}
