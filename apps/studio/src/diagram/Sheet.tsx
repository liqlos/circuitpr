import {Fragment,useEffect,useMemo,useState,type CSSProperties,type ReactNode} from 'react'
import {ArrowDown,ArrowRight,ChevronDown,ChevronLeft,ChevronRight,CornerDownRight,Plus,Undo2} from 'lucide-react'
import {boot,defaults,equal,exprText,getNode,getRule,human,interval,isOp,isVal,walkExpr,known,manual,special,symbols,term,title,typed,observableText,outputValue,
  type Node,type Run,type Rule,type Scenario,type Schema,type Scene,type Val} from '../data'
import {useDesk} from '../studio'
import {Constant,toggle} from '../editor/Inspector'
import {Hint,Icon,StatusMark} from '../ui'
import {producer} from './graph'
import Diagram from './Diagram'
import Actions from './Actions'
import './sheet.css'

function ordered(s:Schema,root:Node){
  const order:Node[]=[],seen=new Set<string>()
  const stack=[{n:root,done:false}]
  while(stack.length){
    const {n,done}=stack.pop()!
    if(done){order.push(n);continue}
    if(seen.has(n.id))continue
    seen.add(n.id)
    stack.push({n,done:true})
    const children:Node[]=[]
    for(const b of n.bindings||[])walkExpr(b,e=>{
      if(isOp(e)&&e.op.startsWith('call:')){
        const next=getNode(s,e.op.slice(5))
        if(next)children.push(next)
      }
    })
    for(const child of children.reverse())stack.push({n:child,done:false})
  }
  return order
}

function sample(s:Schema,n:Node):Scenario{
  const def=defaults(s,n)
  const row=Object.fromEntries(n.inputs.filter(p=>/^(bool|[iu](8|16|32|64))$/.test(p.type)).map(p=>[p.id,typed(p.type,def[p.id])]))
  return {node:n.id,name:'Пробный вход',rows:[row]}
}

function Formula({n,b}:{n:Node,b:Rule}){
  const d=useDesk()
  const name=(x:string)=>term(d.s,n,x)
  function change(r:Rule,i:number,v?:Val){
    d.mutate(n.id,node=>{
      const next=getRule(node,r.id)!
      if(v)next.args[i]=v
      else next.op=toggle[r.op]
    })
    d.choose(n.id,r.id,v?[i]:[],'rules',false)
  }
  function arg(r:Rule,i:number):ReactNode{
    const x=r.args[i]
    if(typeof x==='string')return name(x)
    if(isVal(x)&&boot.readOnly&&'bool' in x)return human(x)
    if(isVal(x))return <Constant v={x} label={r.id+' · аргумент '+(i+1)} change={v=>change(r,i,v)}/>
    if(isOp(x)&&x.op.startsWith('field:')){
      const src=producer(n,d.s,x)
      if(src)return title(src.n)+' · '+term(d.s,src.n,src.p.id)
    }
    return exprText(x,0,name)
  }
  function comparison(r:Rule){
    const prev=getNode(boot.previous||boot.review?.previous||d.v.schema,n.id)
    const before=prev&&getRule(prev,r.id)
    const prior=before&&before.op!==r.op&&symbols[before.op]
    return <span data-rule={r.id}>{arg(r,0)}{prior&&<span className="op-delta"><del>{prior}</del><ArrowRight/></span>}{' '}<button className="inline-change" disabled={boot.readOnly} aria-label={'Условие '+r.id+' '+symbols[r.op]}
      title={'Изменить на '+symbols[toggle[r.op]]} onClick={()=>change(r,0)}>{symbols[r.op]}</button>{' '}{arg(r,1)}</span>
  }
  if(b.args.length===2&&toggle[b.op])return comparison(b)
  const first=b.args[0],second=b.args[1]
  const fee=b.op==='min'&&typeof second==='string'?getRule(n,second):undefined
  const branch=b.op==='if'?b:fee?.op==='if'?fee:undefined
  if(branch?.args.length===3){
    const test=typeof branch.args[0]==='string'?getRule(n,branch.args[0]):undefined
    const absent=boot.readOnly&&b.op==='if'&&n.outputs?.some((p,i)=>p.id==='variant.is_some'&&n.results?.[i]?.ref===branch.args[0])
      &&n.outputs?.some((p,i)=>p.id.startsWith('variant.some')&&n.results?.[i]?.ref===b.id)
      &&isVal(branch.args[2])&&['0','false'].includes(String(Object.values(branch.args[2])[0]))
    return <>{test&&toggle[test.op]?comparison(test):arg(branch,0)} <ArrowRight/> {arg(branch,1)}<span className="else">иначе</span>{absent?'—':arg(branch,2)}
      {b.op==='min'&&<span className="cap">предел — {arg(b,0)}</span>}</>
  }
  if(b.args.length===2&&b.op in symbols)return <>{arg(b,0)} {symbols[b.op]} {arg(b,1)}</>
  if(b.op==='identity')return <>{arg(b,0)}</>
  if(b.op==='not'&&boot.readOnly)return <>не ({arg(b,0)})</>
  if((b.op==='min'||b.op==='max')&&typeof first!=='undefined'&&second!==undefined)return <>{b.op}({arg(b,0)}, {arg(b,1)})</>
  return <button className="raw-expression" onClick={()=>d.choose(n.id,b.id,[],'rules')}>{exprText(b,0,name)}</button>
}

function DeltaValue({before,after,diff}:{before:Val[],after:Val[],diff:boolean}){
  const pretty=(v:Val[])=>v.length?v.map(human).join(' · '):'—'
  const change=diff&&!equal(before,after)
  return <span className={'cell'+(change?' changed-value':'')}>
    {change&&<><del>{pretty(before)}</del><ArrowRight aria-label="стало"/></>}
    <span>{pretty(after)}</span>
  </span>
}

function Slot({n,index,scene,columns,compare}:{n:Node,index:number,scene?:Scene,columns:number[],compare:boolean}){
  const d=useDesk(),entry=n.id===scene?.node
  const check=d.checks.find(c=>c.node===n.id)
  const selected=d.openRight&&d.n.id===n.id
  const locked=manual(n)
  const was=getNode(boot.previous||d.v.schema,n.id)
  const dirty=(d.dirty||!!boot.draft)&&!equal(was,n)
  const outputs=(n.outputs?.length?n.outputs:n.results?.map(r=>({id:r.ref}))||[]).map((p,i)=>{
    const key=n.results?.[i]?.ref||p.id
    return {p,i,key,b:getRule(n,key)}
  })
  const keep=outputs.filter(o=>!entry||!o.b||(!o.b.op.startsWith('call:')&&!o.b.op.startsWith('field:')))
  const shown=keep.length?keep:outputs
  const input=d.layout.wires.find(w=>w.to===n.id&&w.editable)
  const isSimple=shown.length===1&&n.inputs.length===1&&shown[0].key===n.inputs[0].id&&!n.bindings?.length
  const changeInput=input&&getNode(d.s,input.from)
  const oldOwner=input&&getNode(d.v.schema,input.owner)
  const changedWire=changeInput&&oldOwner&&!equal(getRule(oldOwner,input.binding),getRule(getNode(d.s,input.owner)!,input.binding))
  function results(run:Run|undefined,i:number){
    if(!run)return []
    const calls=run.calls?.filter(c=>c.node===n.id)||[]
    if(calls.length>1)return calls.flatMap(c=>c.outputs[i]?[c.outputs[i]]:[])
    const v=outputValue(n.outputs,calls[0]?.outputs??(entry?run.outcome.values:undefined),i)
    return v?[v]:[]
  }
  const native=columns.map(j=>{
    if(!entry||compare||d.stale||!check?.native)return
    const call=scene?.after.runs[j]?.calls?.findLast(c=>c.node===n.id)
    if(!call||call.simulated)return
    const observations=check.native.observations.filter(o=>n.inputs.every(({id},i)=>equal(call.inputs[i],o.inputs[id])))
    const first=observations[0]
    if(first&&observations.every(o=>equal(o.actual,first.actual)))return first
  })
  const showNative=native.some(o=>o?.differs===true)
  const compact=showNative&&outputs.length>1&&boot.readOnly
  const proof=()=>d.choose(n.id,n.bindings?.[0]?.id||'',[],'proof')
  function nativeValue(obs:typeof native[number],i:number){
    const actual=outputValue(n.outputs,obs?.actual.values,i)
    const difference=obs?.differs&&!equal(actual,outputValue(n.outputs,obs.expected.values,i))
    return <span className={'cell'+(difference?' unequal':'')}>{actual?human(actual):obs?.actual.status==='panic'?'Паника':'—'}</span>
  }
  const open=(id:string)=>d.choose(n.id,id,[],'rules')
  return <section className={'slot'+(locked?' manual':'')+(selected?' selected':'')+(dirty?' dirty-slot':'')} data-node={n.id}>
    <div className="track"><button className="station" onClick={()=>open(n.bindings?.[0]?.id||'')} title={title(n)}>{index+1}</button>
      {input&&!boot.readOnly&&<button className="splice" title={'Изменить связь или вставить блок · '+input.signal}
        aria-label={'Связь '+input.signal+' в '+n.id} onClick={()=>d.openWire(input)}><Plus/></button>}
    </div>
    <div className="ledger-line heading">
      <div className="caption">
        <button className="stage-name" onClick={()=>open(n.bindings?.[0]?.id||'')}>{title(n)}<ChevronRight/></button>
        {locked&&<button className="hand-note" title="Реализация защищена от генерации" onClick={()=>open('')}>Ручной Rust · не перезапишется</button>}
        {dirty&&<span className="edit-note">изменено</span>}
        <button className="stage-proof" aria-label={'Проверка '+title(n)} onClick={()=>d.choose(n.id,n.bindings?.[0]?.id||'',[],'proof')}>
          <StatusMark state={check?.status} loading={d.job?.current===n.id} label={locked?(check?.status==='proved'?'правило совпадает':check?.status==='open'?'не проверено':undefined):undefined}/>
        </button>
      </div>
    </div>
    {changedWire&&<button className="flow-change" onClick={()=>d.openWire(input)}>Вход из «{title(changeInput)}» · {term(d.s,changeInput,input.port)}</button>}
    {!known(n)&&<button className="unknown-rule" onClick={()=>open('')}>Правила нет · результат неизвестен <ChevronRight/></button>}
    {compact&&<div className="ledger-line native-head">
      <span>Результат</span>
      {columns.map(j=><button key={j} className="native-pair" onClick={proof}><span>Схема</span><span>Rust</span></button>)}
    </div>}
    {compact?outputs.map(({p,i,key})=><div key={i} className="ledger-line native-result" data-port={p.id}>
      <button className="port-name" onClick={()=>open(key)}>{term(d.s,n,p.id)}<ChevronRight size={13}/></button>
      {native.map((obs,k)=><button key={k} className="native-pair" onClick={proof}>
        <DeltaValue before={[]} after={results(scene?.after.runs[columns[k]],i)} diff={false}/>
        {nativeValue(obs,i)}
      </button>)}
    </div>):known(n)&&(showNative?outputs:shown).map(({p,i,key,b})=>
      <Fragment key={i}><div className="ledger-line" data-port={p.id}>
        <div className="detail">
          <button className="port-name" onClick={()=>open(key)}>{showNative?'Схема'+(outputs.length===1?'':' · '+term(d.s,n,p.id)):term(d.s,n,p.id)}</button>
          {isSimple?<span className="identity-copy">без изменений</span>:b&&<div className="math"><Formula n={n} b={b}/></div>}
        </div>
        {columns.map(j=><DeltaValue key={j} before={results(scene?.before.runs[j],i)} after={results(scene?.after.runs[j],i)} diff={compare}/>)}
      </div>
      {showNative&&<div className="ledger-line native-result">
        <button className="port-name" onClick={()=>d.choose(n.id,key,[],'proof')}>Сборка Rust<ChevronRight size={13}/></button>
        {native.map((obs,k)=><Fragment key={k}>{nativeValue(obs,i)}</Fragment>)}
      </div>}</Fragment>)}
    {!compare&&!d.stale&&check?.observables?.map(o=>
      <button key={o.name} className={'observable-result '+o.status} onClick={proof}>{o.name} · {observableText[o.status]}<ChevronRight size={13}/></button>)}
    {n.decisions&&Object.values(n.decisions).map((v,i)=><div key={i} className="decision">{v==='linked'?'Общий тариф и граница':'Независимая граница'}</div>)}
    {dirty&&check?.status==='refuted'&&check.proof?.intervals?.length===1&&check.proof.intervals_complete&&
      <button className="impact-note" onClick={()=>d.choose(n.id,'',[],'proof')}>
        Отличается от Rust только здесь · {term(d.s,n,n.inputs[0].id)} = {interval(check.proof.intervals[0])}
      </button>}
  </section>
}

function Steps({initial,choices,selected,select}:{initial:Scenario,choices:Scenario[],selected:number,select:(i:number)=>void}){
  const d=useDesk(),s=d.s
  const root=getNode(s,initial.node)!
  const [trial,setTrial]=useState<Scenario>()
  const draft=trial||initial
  const nodes=useMemo(()=>ordered(s,root),[s,root])
  const [completed,setDone]=useState<{scene:Scene,s:Schema,input:Scenario}>()
  const [offset,setOffset]=useState(0)
  const [problem,setProblem]=useState('')
  const [expanded,expand]=useState(false)
  const ncols=2
  const columns=draft.rows.slice(offset,offset+ncols).map((_,i)=>i+offset)
  const pages=draft.rows.length>ncols
  const scene=boot.offline?boot.scenes?.find(t=>t.node===draft.node&&t.name===draft.name):
    completed?.s===s&&completed.input===draft?completed.scene:undefined
  const probes=d.live?.probes||boot.probes
  const expected=d.live?.preview.examples||boot.expected
  const proposed=!!d.live||boot.draft
  const compare=d.dirty||!!boot.review||!!boot.draft
  useEffect(()=>{
    if(boot.offline)return
    let valid=true
    setProblem('')
    d.api<Scene>('sheet',{schema:s,data:draft}).then(r=>{if(valid)setDone({scene:r,s,input:draft})}).catch(e=>{if(valid)setProblem(String(e))})
    return ()=>{valid=false}
  },[s,draft,d.api])
  useEffect(()=>{
    if(!d.focus)return
    document.querySelectorAll<HTMLElement>('.slot').forEach(el=>{if(el.dataset.node===d.focus)el.scrollIntoView({block:'nearest'})})
    d.setFocus('')
  },[d.focus])
  const open=scene?.after.runs.findIndex(r=>r.outcome.status!=='returned')??-1
  const prior=scene?.before.runs.findIndex(r=>r.outcome.status!=='returned')??-1
  const issue=open>=0?scene?.after.runs[open].outcome:undefined
  const different=d.checks.filter(x=>x.status==='refuted')
  const visible=new Set(nodes.map(n=>n.id))
  const localDifferences=different.filter(c=>visible.has(c.node)).length
  const proved=d.checks.filter(x=>x.status==='proved')
  const danger=d.checks.filter(c=>c.proof?.safety.right==='refuted')
  const count=s.nodes.length
  const origin=proposed?'предложенным Rust':d.report&&d.report.engine!=='source'?'моделью сборки Rust':'исходниками Rust'
  const mismatch=localDifferences===different.length?'Различия с '+origin+' · '+different.length:
    !localDifferences?'Различия в других блоках · '+different.length:'Различий здесь '+localDifferences+' · всего '+different.length
  const verdict=d.stale?'Файлы изменились':d.job?'Сверяю с '+origin:!d.report?'Без проверки':different.length?mismatch:
    !d.v.stored&&!d.dirty&&!proposed?'Извлечено из кода':proved.length===count?'Все блоки совпадают с '+origin:'Совпадений с '+origin+' · '+proved.length+' из '+count
  const independent=initial===(d.live?.requestCase||boot.requestCase)||probes?.some(p=>p.scenario===initial&&p.after.length===2)
  const stepName=independent?'Пример':s.terms?.[root.id+'#step']||'Шаг'
  function update(j:number,id:string,v:Val){
    const next=structuredClone(draft)
    next.rows[j][id]=v
    setTrial(next)
  }
  function inputAt(x:Run|undefined,j:number,i:number){
    const v=x?.calls?.findLast(c=>c.node===root.id)?.inputs[i]||draft.rows[j][root.inputs[i].id]
    return v?[v]:[]
  }
  return <main className="sheet scroll">
    <div className="sheet-body" style={{'--cols':Math.max(1,columns.length)} as CSSProperties}>
      <header className="sheet-heading">
        <div className="headline">
          <h1>{title(root)}</h1>
          <button className={'verdict '+(localDifferences?'different':'')} onClick={()=>d.go('checks')}>{verdict}<ChevronRight/></button>
        </div>
        <div className="case-pick">
          {trial&&<button className="link" onClick={()=>setTrial(undefined)}>Сбросить пробу</button>}
          <label><span>{draft.name}</span>{choices.length>1&&<><ChevronDown/><select aria-label="Выбрать сценарий" value={selected} onChange={e=>select(Number(e.target.value))}>
            {choices.map((x,i)=><option value={i} key={i}>{x.name}</option>)}</select></>}</label>
          {pages&&<div className="row"><Icon label="Предыдущие шаги" action={()=>setOffset(offset-ncols)} disabled={!offset}><ChevronLeft/></Icon>
            <Icon label="Следующие шаги" action={()=>setOffset(offset+ncols)} disabled={offset+ncols>=draft.rows.length}><ChevronRight/></Icon></div>}
        </div>
      </header>
      {d.report?.compiled&&root.note&&<p className="sheet-source-note">{root.note}</p>}
      {problem&&<Hint tone="danger">{problem}</Hint>}
      {danger.map(c=>{
        const n=getNode(s,c.node)
        if(!n)return null
        const witness=c.proof?.safety.right_witness
        const example=probes?.find(p=>p.scenario.node===n.id&&p.after[0].status==='panic')
        const at=example?choices.indexOf(example.scenario):-1
        const cause=example?.after[0].message
        return <div className="sheet-risk" key={c.node}>
          <strong>{at>=0&&at!==selected?'Другой вход · ':''}{cause?'Паника · '+cause:'Возможна паника · '+title(n)}</strong>
          {witness&&<span>{Object.entries(witness).map(([k,v])=>term(s,n,k)+' = '+human(v)).join(', ')}</span>}
          {at>=0&&at!==selected&&<button onClick={()=>select(at)}>Показать на схеме <ChevronRight size={13}/></button>}
        </div>
      })}
      {probes?.filter(p=>p.after.length===2).map(({scenario:t,after})=>{
        const n=getNode(s,t.node),at=choices.indexOf(t)
        const row=t.rows[after.findIndex(o=>o.values?.[0]?.bool===true)]
        if(!n||at===selected||!row)return null
        const inputs=n.inputs.map(p=>term(s,n,p.id)+' = '+human(row[p.id])).join(', ')
        return <button className="sheet-probe" key={t.node} onClick={()=>select(at)}>
          <strong>{title(n)} · Нет → Да</strong><span>{inputs}</span>
          <span>Оба направления <ChevronRight size={13}/></span>
        </button>
      })}
      {!!expected?.length&&<details className="sheet-request">
        <summary>Примеры из запроса · совпало на схеме и модели Rust {expected.filter(x=>x.matched).length} из {expected.length}</summary>
        {expected.map(({expected:e},i)=>{
          const n=getNode(s,e.node)!
          const render=(vals:typeof e.inputs)=>Object.entries(vals).map(([id,v])=>term(s,n,id)+' = '+human(v)).join(', ')
          return <div key={i}>{title(n)} · {render(e.inputs)} → {render(e.outputs)}</div>
        })}
      </details>}
      {compare&&<div className="draft-label">{d.dirty?<><button onClick={d.undo}><Undo2/>Отменить</button><span>{d.live?'Предложение агента':'Черновик'} · файлы не изменены</span></>:<span>{boot.draft?'Предложение · файлы не изменены':'Изменения схемы · до и после'}</span>}
        <div><del>Было</del> <ArrowRight/> <strong>{d.dirty||boot.draft?'Станет':'Стало'}</strong></div></div>}
      <div className="ledger">
        <div className="entry-row">
          <div className="ledger-line colheads">
            <div className="input-head"><ArrowDown/> На входе</div>
            {columns.map(j=><div key={j} className="column-title">{stepName} {j+1}</div>)}
          </div>
          {root.inputs.map((p,i)=><div className="ledger-line" key={p.id} data-input={p.id}>
            <div className="detail"><span className="port-name">{term(s,root,p.id)}</span>
              {draft.feedback?.[p.id]&&draft.rows.length>1&&<span className="carry"><CornerDownRight/>{term(s,root,draft.feedback[p.id])} переносится на следующий шаг</span>}
            </div>
            {columns.map(j=>{
              const v=draft.rows[j][p.id],feedback=j>0&&draft.feedback?.[p.id]
              if(!v||feedback||boot.readOnly)return <DeltaValue key={j} before={inputAt(scene?.before.runs[j],j,i)} after={inputAt(scene?.after.runs[j],j,i)} diff={compare}/>
              return <span key={j} className="cell"><Constant v={v} change={x=>update(j,p.id,x)} label={term(s,root,p.id)+' · '+stepName+' '+(j+1)}/></span>
            })}
          </div>)}
        </div>
        {nodes.map((n,i)=><Slot key={n.id} n={n} index={i} scene={scene} columns={columns} compare={compare}/>)}
      </div>
      {compare&&scene?.transfers?.filter(t=>columns.includes(t.index)).map(t=>{
        const row=(x:Run['outcome'])=>x.status==='panic'?'Паника':x.values?.map((v,i)=>term(s,root,root.outputs?.[i]?.id||String(i+1))+' '+human(v)).join(' · ')||'Неизвестно'
        const label={carried:'Результат меняет перенесённое значение',current:'Различие даёт правило этого шага',both:'Влияют и вход, и правило шага',open:'Причина осталась открытой'}[t.cause]
        return <details className="sheet-transfer" key={t.index}>
          <summary>{stepName} {t.index+1} · {label}</summary>
          <p>{t.inputs.map(x=>term(s,root,x.input)+' '+human(x.before)+' → '+human(x.after)).join(' · ')}</p>
          <p>Новое правило с прежним входом · {row(t.new_on_old)}</p>
          <p>Старое правило с новым входом · {row(t.old_on_new)}</p>
          <p>Вывод относится к двум показанным состояниям.</p>
        </details>
      })}
      {scene?.after.error&&<Hint tone="warning">{open>=0?stepName+' '+(open+1)+' · ':''}{issue?.status==='panic'?'Паника. ':''}{issue?.message||scene.after.error}</Hint>}
      {compare&&scene?.before.error&&<Hint>Исходное исполнение остановилось{prior>=0?' на шаге '+(prior+1):''}. {scene.before.error}</Hint>}
      {scene?.after.runs.some(r=>r.calls?.some(c=>c.simulated))&&<Hint tone="warning">Часть значений получена с подстановкой.</Hint>}
      <div className="sheet-foot">
        <button className="caption-link" onClick={()=>expand(!expanded)} aria-expanded={expanded}>Как читать схему <ChevronDown/></button>
        {!boot.readOnly&&<button onClick={()=>d.openAdd()}><Plus/>Добавить блок</button>}
      </div>
      {expanded&&<p className="how">{!compare&&!d.stale&&d.checks.some(c=>c.node===root.id&&c.native?.observations.some(o=>o.differs))&&'Значения Rust получены при вызове с теми же входами. Остальные значения вычисляет схема. '}{independent?'Примеры независимы.':'Шаги идут слева направо.'} При нескольких вызовах блока его ответы разделены точкой. Прочерк означает, что результата нет. {boot.readOnly?'Выберите название блока для подробностей.':'Нажмите на название для подробностей. Входы можно менять для пробы, синие значения меняют само правило. Плюс на линии добавляет блок в связь.'} Сверка относится к поведению, описанному в правилах. Ручной Rust нельзя перезаписать генерацией.</p>}
    </div>
  </main>
}

export default function Sheet(){
  const d=useDesk()
  const [index,pick]=useState(0)
  const choices=useMemo(()=>{
    const s=d.s,n=getNode(s,s.entry)
    const cases=(s.scenarios||[]).filter(c=>c.rows?.length&&!!getNode(s,c.node))
    const requested=d.live?.requestCase||boot.requestCase
    if(requested)cases.unshift(requested)
    else if(n&&!special(n)&&!cases.some(c=>c.node===n.id)&&!boot.offline)cases.unshift(sample(s,n))
    return cases.concat((d.live?.probes||boot.probes||[]).map(p=>p.scenario))
  },[d.s,d.live])
  const selection=index<choices.length?index:0
  const scenario=choices[selection]
  if(d.n?.kind==='trace')return <Actions key={d.n.id}/>
  if(!scenario||special(getNode(d.s,scenario.node)!))return <Diagram/>
  return <Steps key={d.project+':'+selection+':'+scenario.node+':'+scenario.name} initial={scenario} choices={choices} selected={selection} select={pick}/>
}
