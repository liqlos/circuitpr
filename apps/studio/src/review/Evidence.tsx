import {useState} from 'react'
import {ChevronLeft,ChevronRight,Copy,Download,TriangleAlert} from 'lucide-react'
import {exprText,inputText,interval,observableText,sectionName,showVal,outputValue,saveFile,type Check,type Example,type Run,type Port,type Scene,type Val} from '../data'
import {Anchor,Hint,Icon,ResultTag} from '../ui'
import {useDesk} from '../studio'
import {Difference} from '../diagram/Actions'
import type {ActionResult} from '../data'

function outValues(r:Run):Val[]{
  const vs=r.outcome.values??[]
  if(vs.length===1&&Array.isArray(vs[0].tuple))return vs[0].tuple
  return vs
}
function describeRun(r?:Run){
  if(!r)return 'Нет шага'
  return r.outcome.status==='returned'?outValues(r).map(showVal).join(' · '):r.outcome.status==='panic'?'Паника':'Открыто'
}
export function TwoRuns({left,right,labels,ports=[]}:{left:Run,right:Run,labels:[string,string],ports?:Port[]}){
  const [a,b]=[outValues(left),outValues(right)]
  const count=Math.max(a.length,b.length)
  return <div className="result-table"><div className="table-line head"><span>Выход</span><span>{labels[0]}</span><span>{labels[1]}</span></div>
    {left.outcome.status==='returned'&&right.outcome.status==='returned'?Array.from({length:count},(_,i)=>{
      const first=outputValue(ports,a,i),second=outputValue(ports,b,i)
      const x=first?showVal(first):'—',y=second?showVal(second):'—'
      return <div className={'table-line '+(x!==y?'delta':'')} key={i}><code>{ports[i]?.id??'out_'+i}</code><code>{x}</code><code>{y}</code></div>
    }):<div className="table-line delta"><span>Итог</span><span>{describeRun(left)}</span><span>{describeRun(right)}</span></div>}
    {[left,right].map((r,i)=>r.outcome.message?<div className="trace-message" key={i}>{labels[i]} · {r.outcome.message}</div>:null)}
  </div>
}

export function Trace({left,right,labels}:{left:Run,right:Run,labels:[string,string]}){
  const [at,setAt]=useState(0)
  const count=Math.max(left.trace.length,right.trace.length)
  if(!count)return null
  return <details className="trace"><summary>Шаги вычисления <small>{count}</small></summary>
    <div className="stepper"><Icon label="Назад" disabled={at===0} action={()=>setAt(i=>i-1)}><ChevronLeft/></Icon>
    <input aria-label="Шаг" type="range" min="0" max={count-1} value={at} onChange={e=>setAt(+e.target.value)}/>
    <code>{at+1}/{count}</code><Icon label="Вперёд" disabled={at>=count-1} action={()=>setAt(i=>i+1)}><ChevronRight/></Icon></div>
    <div className="two-traces">{[left.trace,right.trace].map((steps,i)=><div key={i}>
      <strong>{labels[i]}</strong>{steps.map((step,j)=><button key={j} onClick={()=>setAt(j)} className={j===at?'trace-row selected':'trace-row'}>
        <span>{step.node}</span><code>{step.reused?'Повтор вызова '+(step.reused.call+1):step.binding} = {showVal(step.value)}</code>{step.simulated&&<em>Подмена</em>}
      </button>)}</div>)}</div>
    <small>Позиция в каждой трассе. Внутренние шаги сторон могут различаться.</small>
  </details>
}

export function Witness({e,labels=['Схема','Rust'],ports}:{e:Example,labels?:[string,string],ports?:Port[]}){
  return <div className="example">
    <div className="example-input"><code>{inputText(e.inputs)}</code></div>
    <TwoRuns left={e.left} right={e.right} labels={labels} ports={ports}/>
    <Trace left={e.left} right={e.right} labels={labels}/>
  </div>
}

export function Evidence({c,labels=['Схема','Rust'],compact=false}:{c:Check,labels?:[string,string],compact?:boolean}){
  const d=useDesk(),p=c.proof
  const node=d.s.nodes.find(n=>n.id===c.node)
  const note=sectionName[c.method]||c.method
  const over=p?.safety
  const oldCode=c.method.includes('diff')
  async function copy(){
    try{await navigator.clipboard.writeText(p?.smt||'');d.setToast('Запрос скопирован')}catch{d.setToast('Скачайте запрос из панели проверки')}
  }
  return <div className="evidence">
    <div className="row space"><ResultTag c={c}/><small>{note} · {c.elapsed_ms} мс{c.reused?' · кэш':''}</small></div>
    {!compact&&<p>{c.reason}</p>}
    {p?.exact_condition&&<div className="range-evidence"><span>Точное условие различия</span><b>{exprText(p.exact_condition.predicate)}</b></div>}
    {p&&!p.exact_condition&&(p.intervals.length>0||!!p.regions?.length)&&<div className="range-evidence">
      <span>{p.intervals_complete?'Все различающиеся входы':'Подтверждённая часть различий'}</span>
      {p.regions?.length?p.regions.map((r,i)=><b key={i}>{i>0?'или ':''}{Object.entries(r).map(([k,v])=>k+' = '+interval(v)).join(', ')}</b>):<b>{p.intervals.map(interval).join(', ')}</b>}
    </div>}
    {c.observables?.map(o=>{
      const expr=node?.observe?.[o.name]
      return <details key={o.name}><summary>{o.name} · {observableText[o.status]}</summary>
        {expr!==undefined&&<code>{exprText(expr)}</code>}
        <p>{o.reason}</p>
        {o.witness&&<code>{inputText(o.witness)}</code>}
        {!compact&&o.smt&&<details><summary>Запрос SMT-LIB</summary><pre>{o.smt}</pre></details>}
      </details>
    })}
    {c.native_error&&<Hint tone="warning">Прогон на сборке не выполнен. {c.native_error}</Hint>}
    {c.native&&<details><summary>Скомпилированный Rust · вызовов {c.native.observations.length}, различий {c.native.observations.filter(x=>x.differs).length}</summary>
      {c.native.observations.map((x,i)=><div className="example" key={i}><code>{inputText(x.inputs)}</code>
        <TwoRuns left={{outcome:x.expected,trace:[]}} right={{outcome:x.actual,trace:[]}} labels={['Схема','Сборка']} ports={node?.outputs}/>
      </div>)}
    </details>}
    {c.opposite&&<p>Решение меняется в обе стороны</p>}
    {c.example&&<Witness e={c.example} labels={labels} ports={node?.outputs}/>}
    {c.opposite&&<Witness e={c.opposite} labels={labels} ports={node?.outputs}/>}
    {over&&[over.left,over.right].map((s,i)=>{
      const inputs=i?over.right_witness:over.left_witness
      if(s==='proved')return null
      return <Hint key={i} tone="warning">{labels[i]} · {s==='refuted'?'возможна паника':'отсутствие паники не установлено'}{inputs&&<code className="standalone">{inputText(inputs)}</code>}</Hint>
    })}
    {!compact&&over?.left==='proved'&&over.right==='proved'&&<div className="safety">{c.method==='rustc-mir-state'?'Паника Rust представлена выходом panicked':'Паника исключена на обеих сторонах'}</div>}
    {c.method==='source-trace'&&c.evidence&&<Difference value={c.evidence as ActionResult}/>}
    {c.evidence&&<details open={c.method!=='source-trace'&&c.status!=='proved'}><summary>Данные проверки</summary><pre>{JSON.stringify(c.evidence,(k,v)=>k==='queries'&&Array.isArray(v)?v.length:v,2)}</pre></details>}
    {!compact&&p?.exact_condition&&<details><summary>Подтверждение границ · SMT-LIB</summary><pre>{p.exact_condition.smt}</pre></details>}
    {!compact&&p?.smt&&<details><summary>Запрос SMT-LIB · {p.queries}</summary>
      <div className="row"><button className="quiet" onClick={copy}><Copy/> Копировать</button>
        <button className="quiet" onClick={()=>saveFile('check.smt2',p.smt,'text/plain')}><Download/> .smt2</button></div>
      <pre>{p.smt}</pre></details>}
    {!compact&&!oldCode&&d.report?.scope&&<small>{d.report.scope}</small>}
  </div>
}

export function Scenes({items,labels=['До','После'],expanded=false}:{items:Scene[],labels?:[string,string],expanded?:boolean}){
  const d=useDesk()
  return <>{items.map((s,i)=>{
    const n=d.s.nodes.find(x=>x.id===s.node),definition=d.s.scenarios?.find(x=>x.name===s.name&&x.node===s.node)
    const rows=Math.max(s.before.runs.length,s.after.runs.length)
    return <details key={i} className="scenario" open={expanded||!!s.changed.length}>
      <summary>{s.name}<small>{s.changed.length?'Изменено шагов · '+s.changed.length:rows+' шагов'}</small></summary>
      {definition?.feedback&&<p className="feedback">Обратная связь · {Object.entries(definition.feedback).map(([a,b])=>b+' → '+a).join(', ')}</p>}
      {(s.before.error||s.after.error)&&<Hint tone="warning">{s.before.error||s.after.error}</Hint>}
      <div className="scenario-steps">
       {Array.from({length:rows},(_,j)=>{
          const left=s.before.runs[j],right=s.after.runs[j],inputs=definition?.rows[j]
          return <section key={j}><div className="row space"><h4>Шаг {j+1}</h4>{s.changed.includes(j)&&<span className="flag warm">Результат изменился</span>}</div>
            {inputs&&<code className="step-input">{inputText(inputs)}</code>}
            {left&&right?<><TwoRuns left={left} right={right} labels={labels} ports={n?.outputs}/><Trace left={left} right={right} labels={labels}/></>:<Hint>Исполнение остановилось</Hint>}
          </section>
       })}
      </div>
    </details>
  })}</>
}

export function Risks({items}:{items:string[]}){
  return <>{items.map((x,i)=><div className="risk-row" key={i}><TriangleAlert size={15}/><span>{x}</span></div>)}</>
}

export function CheckRow({c,detail=false,labels}:{c:Check,detail?:boolean,labels?:[string,string]}){
  const d=useDesk()
  return <details className="proof-row" open={detail||c.status==='refuted'}>
    <summary><code>{c.node}</code><ResultTag c={c}/></summary>
    <Evidence c={c} labels={labels}/>
    <Anchor text="Перейти к правилу" onClick={()=>{d.close();d.jump(c.node,'','rules')}}/>
  </details>
}
