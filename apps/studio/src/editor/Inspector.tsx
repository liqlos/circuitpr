import {useState,useEffect,useRef} from 'react'
import {Braces,ChevronDown,Ellipsis,Hand,Link2,Pencil,Play,Plus,ShieldCheck,Trash2,X} from 'lucide-react'
import {boot,exprText,getNode,getRule,isOp,walkExpr,isVal,value,typed,number,symbols,title,manual,special,known,defaults,type Rule,type Expr,type Val,type Example,type Node} from '../data'
import {useDesk,type Tab} from '../studio'
import {Source} from './Source'
import {Evidence,Witness} from '../review/Evidence'
import {BlockIcon,Empty,Icon,Hint,Anchor,ResultTag} from '../ui'

export function Constant({v,change,label}:{v:Val,change:(v:Val)=>void,label:string}){
  const d=useDesk()
  const [editing,set]=useState(false)
  const [text,setText]=useState('')
  const key=Object.keys(v)[0],raw=value(v)
  const editable=!boot.readOnly&&key!=='tuple'
  function commit(){
    set(false)
    if(text===raw)return
    const t=text.replace(/[\s_]/g,'')
    if(!/^-?\d+$/.test(t)){d.setToast('Введите целое число');return}
    const x=BigInt(t),bits=BigInt(key.slice(1)),signed=key.startsWith('i')
    const m=1n<<(bits-(signed?1n:0n))
    if(x<(signed?-m:0n)||x>=m){d.setToast('Значение не помещается в '+key);return}
    change(typed(key,t))
  }
  return editing?<input value={text} className="constant editing" aria-label={label} style={{width:Math.min(17,Math.max(5,text.length+2))+'ch'}} autoFocus
    onFocus={e=>e.currentTarget.select()} onChange={e=>setText(e.target.value)} onClick={e=>e.stopPropagation()} onBlur={commit}
    onKeyDown={e=>{if(e.key==='Enter')e.currentTarget.blur();if(e.key==='Escape'){e.stopPropagation();set(false)}}}/>:
    <button className="constant" aria-label={label} data-value={raw} disabled={!editable} onClick={e=>{e.stopPropagation();if(key==='bool')change({bool:raw!=='true'});else{setText(raw);set(true)}}}>{number(raw)}</button>
}

export const toggle:Record<string,string>={ge:'gt',gt:'ge',le:'lt',lt:'le',eq:'ne',ne:'eq'}
function Inline({b}:{b:Rule}){
  const d=useDesk()
  function replace(i:number,x:Expr){const next={...b,args:[...b.args]};next.args[i]=x;d.updateRule(next);d.choose(d.n.id,b.id,[i])}
  function arg(e:Expr,i:number){
    return isVal(e)?<Constant key={i} label={b.id+' · аргумент '+(i+1)} v={e} change={x=>replace(i,x)}/>:
      <span key={i} className="operand" onClick={ev=>{ev.stopPropagation();d.choose(d.n.id,b.id,[i])}}>{exprText(e)}</span>
  }
  if(toggle[b.op]&&b.args.length===2)return <>{arg(b.args[0],0)}
    <button className="op-toggle" disabled={boot.readOnly} title={'Изменить '+symbols[b.op]+' на '+symbols[toggle[b.op]]} aria-label={'Условие '+b.id+' '+symbols[b.op]}
      onClick={e=>{e.stopPropagation();d.updateRule({...b,op:toggle[b.op]});d.choose(d.n.id,b.id)}}>{symbols[b.op]}<ChevronDown size={11}/></button>
    {arg(b.args[1],1)}</>
  if(b.op==='if'&&b.args.length===3)return <>{arg(b.args[0],0)} <i>?</i> {arg(b.args[1],1)} <i>:</i> {arg(b.args[2],2)}</>
  if(b.op in symbols&&b.args.length===2)return <>{arg(b.args[0],0)} <i>{symbols[b.op]}</i> {arg(b.args[1],1)}</>
  if(b.op==='identity'&&b.args.length===1)return arg(b.args[0],0)
  if(b.op==='min'||b.op==='max')return <>{b.op}({b.args.map((a,i)=><span key={i}>{i>0?', ':''}{arg(a,i)}</span>)})</>
  return <span>{exprText(b)}</span>
}

function ScalarRules({n}:{n:Node}){
  const d=useDesk()
  const base=getNode(d.v.schema,n.id)
  const choice=d.v.choices.find(x=>x.node===n.id)
  const a=choice&&getRule(n,choice.tariff)?.args[2],b=choice&&base&&getRule(base,choice.tariff)?.args[2]
  const ambiguous=choice&&JSON.stringify(a)!==JSON.stringify(b)&&!n.decisions?.[choice.binding]&&getRule(n,choice.binding)?.op==='min'
  return <>
    <div className="section-title">Правила <small>{n.bindings?.length||0}</small>
      {!boot.readOnly&&<button title="Схема JSON" aria-label="Схема JSON" className="inline-icon" onClick={()=>d.setModal('raw')}><Braces size={15}/></button>}</div>
    <div className="inspector-rules">
      {n.bindings?.map(rule=>{
        const sel=rule.id===d.rule?.id
        const old=base&&getRule(base,rule.id)
        return <div key={rule.id} className={'formula-row '+(sel?'focus ':'')+(old&&exprText(old)!==exprText(rule)?'modified':'')}
          onClick={()=>d.choose(n.id,rule.id)}>
          <button className="formula-name" title={'Найти '+rule.id+' в Rust'} onClick={e=>{e.stopPropagation();d.choose(n.id,rule.id,[],'source')}}>{rule.id}</button>
          <i>=</i><code><Inline b={rule}/></code>
          {!boot.readOnly&&<button className="pencil" title={'Редактировать '+rule.id} aria-label={'Редактировать '+rule.id} onClick={()=>{d.choose(n.id,rule.id);d.setModal('editRule')}}><Pencil size={13}/></button>}
        </div>
      })}
      {!n.bindings?.length&&known(n)&&<div className="formula-row">Возвращает <code>{n.results?.map(r=>r.ref).join(', ')}</code></div>}
    </div>
    {ambiguous&&<Hint tone="warning">Можно сохранить прежнюю границу или связать её с тарифом. <button className="link" onClick={()=>d.preview('schema')}>Сравнить варианты</button></Hint>}
    {!!n.decisions&&Object.entries(n.decisions).map(([k,v])=><div className="decision" key={k}><Link2 size={14}/> {k} · {v==='linked'?'Общий тариф и граница':'Независимая граница'}</div>)}
    {arithmetic(n)&&d.current?.proof?.safety.left==='proved'&&<div className="safe-line"><ShieldCheck size={15}/> Точная арифметика без переполнения</div>}
  </>
}
function arithmetic(n:Node){
  return n.bindings?.some(b=>{
    let found=false
    walkExpr(b,e=>{if(isOp(e)&&e.op.endsWith('_exact'))found=true})
    return found
  })
}

function Interface({n}:{n:Node}){
  const d=useDesk()
  return <details className="ports"><summary>Входы и выходы <small>{n.inputs.length} → {n.outputs?.length||0}</small></summary>
    {[n.inputs,n.outputs||[]].map((ports,side)=><div className="port-list" key={side}>{ports.map((p,i)=>
      <button key={p.id} onClick={()=>d.choose(n.id,side?n.results?.[i]?.ref||'':'@'+i,[],'source')}>
        <span>{side?'↗':'↘'}</span><code>{p.id}</code><small>{p.unit}</small><code>{p.type}</code>
      </button>)}</div>)}</details>
}

function Special({n}:{n:Node}){
  const d=useDesk(),b=n.behavior||{}
  return <section className="special-rule">
    {n.kind==='reduction'&&<>
      <div className="section-title">Суммирование</div>
      {Object.entries({chunk:'В пачке',mask:'Маска',input_bits:'Биты входа',accumulator_bits:'Биты суммы',inner_bits:'Биты пачки',addition:'Сложение',tail:'Остаток'}).map(([k,name])=>
        <label key={k}>{name}<code>{b[k]===true?'Учесть':b[k]===false?'Пропустить':String(b[k])}</code></label>)}
      {!boot.readOnly&&<button className="quiet" onClick={()=>d.mutate(n.id,x=>{x.behavior!.tail=!x.behavior!.tail})}>Изменить обработку остатка</button>}
    </>}
    {n.kind==='protocol'&&<>
      <div className="section-title">Переходы</div>
      {((b.edges||[]) as {from:string,to:string,event:string}[]).map((e,i)=><div className="transition" key={i}><span>{e.from} → {e.to}</span><code>{e.event}</code></div>)}
      <p>Старт · {String(b.initial)}<br/>Завершение · {String(b.terminal)}</p>
    </>}
    {n.kind==='trace'&&<p>Правило задаёт порядок действий для выбранных исходов. Вызовы остаются непрозрачными.</p>}
    {n.kind==='glob'&&<><div className="section-title">Образцы путей</div><pre>{String(b.source)}</pre></>}
    {!boot.readOnly&&<Anchor text="Изменить спецификацию" onClick={()=>d.setModal('raw')}/>}
  </section>
}

function Trial({n}:{n:Node}){
  const d=useDesk()
  const [fields,setFields]=useState(()=>defaults(d.s,n))
  const [data,setData]=useState(n.kind==='reduction'?'[1, 2, 4, 8, 19]':n.kind==='protocol'?'["send:key=payment", "timeout"]':n.kind==='trace'?'[]':'{"path":"important.cache","directory":false}')
  const [result,setResult]=useState<Example>()
  const [values,setValues]=useState<unknown>()
  const [sub,setSub]=useState<Record<string,string>>({})
  const [error,setError]=useState('')
  const seq=useRef(0)
  const missing=d.s.nodes.filter(m=>!known(m)&&m.outputs?.length===1)
  async function run(){
    const key=++seq.current
    setError('');setResult(undefined);setValues(undefined)
    try{
      const substitutions=Object.fromEntries(missing.filter(m=>sub[m.id]?.trim()).map(m=>[m.id,[typed(m.outputs![0].type,sub[m.id])]]))
      const result=await d.api<Example>('run',{schema:d.s,node:n.id,data:special(n)?JSON.parse(data):fields,substitutions})
      if(seq.current===key){if(special(n))setValues(result);else setResult(result)}
    }catch(e){if(key===seq.current)setError(String(e))}
  }
  useEffect(()=>{if(!boot.offline&&!d.stale)void run()},[n.id,d.s])
  if(boot.offline)return <Empty title="Снимок проверки" desc="Исполнение произвольных входов доступно в локальной студии."/>
  return <div className="trial">
    <div className="section-title">Входные данные</div>
    <form onSubmit={e=>{e.preventDefault();void run()}}>
      {special(n)?<textarea aria-label="Данные JSON" value={data} onChange={e=>setData(e.target.value)}/>:n.inputs.map(p=><label className="trial-field" key={p.id}>
        <span>{p.id}<small>{p.type} {p.unit}</small></span>
        {p.type==='bool'?<select value={fields[p.id]} onChange={e=>setFields({...fields,[p.id]:e.target.value})}><option>true</option><option>false</option></select>:
        <input value={fields[p.id]||''} onChange={e=>setFields({...fields,[p.id]:e.target.value})}/>}
      </label>)}
      {missing.map(m=><label className="trial-field" key={m.id}><span>Подмена <small>{m.id}</small></span><input placeholder="Нет" value={sub[m.id]||''} onChange={e=>setSub({...sub,[m.id]:e.target.value})}/></label>)}
      <button className="primary full" type="submit"><Play size={14}/> Выполнить</button>
    </form>
    {error&&<Hint tone="danger">{error}</Hint>}
    {result&&<><div className="section-title">Наблюдаемый результат</div>
      {result.left.trace.some(x=>x.simulated)&&<Hint tone="warning">Явная подмена для примера. Проверку она не закрывает.</Hint>}
      <Witness e={result} ports={n.outputs}/></>}
    {values!=null&&<pre>{JSON.stringify(values,null,2)}</pre>}
    <small>Один вход. Исполнение интерпретирует схему и извлечённый код.</small>
  </div>
}

export default function Inspector(){
  const d=useDesk(),n=d.n
  if(!n)return null
  const tabs:[Tab,string][]=[['rules','Правило'],['source','Rust'],['test','Проба'],['proof','Проверка']]
  const diagnostic=d.v.diagnostics.filter(x=>x.node===n.id)
  const errs=d.validation.filter(x=>x.node===n.id)
  const locked=manual(n)
  return <aside className="inspector">
    <div className="inspect-head"><BlockIcon n={n} root={d.s.entry===n.id}/><div><h2>{title(n)}</h2><code>{n.id}</code></div>
      <div className="actions">{!boot.readOnly&&<Icon label="Параметры блока" action={()=>d.setModal('changeImplementation')}><Ellipsis/></Icon>}
        <Icon label="Закрыть инспектор" action={()=>d.setRight(false)}><X/></Icon>
      </div>
    </div>
    <nav className="inspect-tabs">{tabs.map(([id,name])=><button key={id} className={d.tab===id?'active':''} onClick={()=>d.setTab(id)}>{name}</button>)}</nav>
    <div className="inspect-body scroll" key={n.id+d.tab}>
      {d.tab!=='proof'&&<div className="inspect-status">
        <button onClick={()=>d.setTab('proof')}><ResultTag c={d.current} loading={d.job?.current===n.id}/></button>
        {locked?<span className="manual-mark"><Hand size={13}/> Вручную</span>:<span>{d.v.stored?'Схема ↔ Rust':'Извлечено из кода'}</span>}</div>}
      {errs.map((x,i)=><Hint key={i} tone="danger">{x.binding} · {x.message}</Hint>)}
      {d.tab==='rules'&&<>
        {!known(n)&&<Hint tone="warning">Правило отсутствует. Проверка зависимых блоков остаётся открытой.</Hint>}
        {locked&&<div className="manual-banner"><Hand size={16}/>Ручная реализация защищена от генерации.</div>}
        {diagnostic.map((x,i)=><Hint key={i}>{x.message}</Hint>)}
        {special(n)?<Special n={n}/>:known(n)?<ScalarRules n={n}/>:null}
        {!known(n)&&!boot.readOnly&&<button className="quiet full" onClick={()=>d.setModal('attach')}><Plus/> Связать с правилом</button>}
        <Interface n={n}/>

        {n.note&&<p className="note">{n.note}</p>}
      </>}
      {d.tab==='source'&&<>
        {d.rule&&<button className="back-rule" onClick={()=>d.setTab('rules')}><span>Правило · {d.rule.id}</span><code>{exprText(d.rule)}</code></button>}
        <Source/>
        {d.dirty&&<Hint>Показан исходник с диска. Предлагаемые изменения доступны в патче.</Hint>}
        <Interface n={n}/>
        {!boot.readOnly&&<button className="quiet full" onClick={()=>d.setModal('attach')}><Link2/> Взять правило из кода</button>}
      </>}
      {d.tab==='test'&&<Trial n={n}/>}
      {d.tab==='proof'&&(d.current?<><Evidence c={d.current}/><Anchor text="Все проверки" onClick={()=>d.go('checks')}/></>:<Empty title={d.job?'Идёт проверка':'Ещё не проверено'}><button className="quiet" onClick={()=>d.verify(true)}>Проверить</button></Empty>)}
    </div>
    {!boot.readOnly&&d.tab==='rules'&&<div className="inspect-foot">
      <button className="quiet" onClick={()=>d.setTab('test')}><Play/> Пробный запуск</button><Icon label="Исключить блок" action={()=>d.setModal('remove')}><Trash2/></Icon>
    </div>}
  </aside>
}
