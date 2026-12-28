import {useState,useEffect} from 'react'
import {ArrowRight,ArrowUpRight,Check,CodeXml,Download,FileDiff,GitPullRequest,LoaderCircle,Play,RefreshCw,Square} from 'lucide-react'
import {boot,copyDraft,jsonText,checkNames,exprText,getNode,getRule,saveFile,sectionName,title,human,term,type Check as Claim,type Draft,type Scene,type Side,type Report,type Schema} from '../data'
import {useDesk} from '../studio'
import {Dialog,Hint,Empty,ResultTag,StatusMark} from '../ui'
import {CheckRow,Evidence,Risks,Scenes} from './Evidence'

function TabBar({names,current,choose}:{names:string[],current:number,choose:(i:number)=>void}){
  return <nav className="tabs">{names.map((name,i)=><button key={name} className={current===i?'active':''} onClick={()=>choose(i)}>{name}</button>)}</nav>
}

export function Diff({text}:{text:string}){
  if(!text.trim())return <Empty title="Нет изменений в файлах"/>
  const files=text.split(/(?=^--- [ab]\/|^--- \/dev\/null)/gm).filter(Boolean).sort((a,b)=>Number(a.slice(0,90).includes('circuit.json'))-Number(b.slice(0,90).includes('circuit.json')))
  return <div className="diff-list">{files.map((file,i)=>{
    const [a,b,...lines]=file.trimEnd().split('\n')
    const path=(b?.includes('/dev/null')?a:b||a).slice(4).replace(/^[ab]\//,'')
    return <details className="diff-file" key={i} open={i===0||!path.endsWith('.json')}>
      <summary><FileDiff size={15}/><code>{path}</code>
        <span className="green">+{lines.filter(l=>l[0]==='+').length}</span>
        <span className="red">−{lines.filter(l=>l[0]==='-').length}</span></summary>
      <pre>{lines.map((l,j)=><span className={l[0]==='+'?'addition':l[0]==='-'?'deletion':l[0]==='@'?'hunk':''} key={j}>{l}{'\n'}</span>)}</pre>
    </details>
  })}</div>
}

function Counts({r}:{r:Report}){
  return <div className="counts">{(['proved','refuted','open'] as const).map(state=>
    <StatusMark key={state} state={state} label={checkNames[state]+' '+r.checks.filter(c=>c.status===state).length}/>)}
    <small>{r.elapsed_ms} мс</small></div>
}

function BuildScope({r}:{r:Report}){
  const b=r.compiled,c=b?.config
  if(!b)return null
  return <span><code>{b.package}{b.target?' · '+b.target:''}</code>{c&&<> · {c.release?'release':'debug'}
    {c.no_default_features?' · без default features':''}{!!c.features.length&&' · '+c.features.join(', ')}
    {c.overflow_checks!=null&&' · overflow-checks '+(c.overflow_checks?'on':'off')}</>}</span>
}

function Overview({old,next,items}:{old:Schema,next:Schema,items:Scene[]}){
  const [all,showAll]=useState(false)
  const edits=next.nodes.flatMap(n=>{
    const base=getNode(old,n.id)
    if(!base)return []
    return (n.bindings||[]).flatMap(b=>{
      const original=getRule(base,b.id)
      if(!original||exprText(original)===exprText(b))return []
      return [{name:term(next,n,b.id),before:exprText(original),after:exprText(b)}]
    })
  })
  const events=items.flatMap(c=>{
    const node=getNode(next,c.node)
    return c.changed.flatMap(i=>{
      const before=c.before.runs[i].outcome.values||[],after=c.after.runs[i].outcome.values||[]
      const changes=before.flatMap((a,j)=>after[j]&&human(a)!==human(after[j])?[{name:node?term(next,node,node.outputs?.[j]?.id||String(j)):String(j),before:human(a),after:human(after[j])}]:[])
      return changes.map(x=>({...x,scenario:c.name,index:i+1}))
    })
  })
  if(!edits.length&&!events.length)return null
  const hidden=Math.max(0,edits.length-3)+Math.max(0,events.length-8)
  return <div className="overview">
    {(all?edits:edits.slice(0,3)).map((item,i)=><div key={i}><b>{item.name}</b><code>{item.before}</code><ArrowRight/><code>{item.after}</code></div>)}
    {(all?events:events.slice(0,8)).map((event,i)=><div key={'e'+i}><b>{event.scenario} · шаг {event.index}</b><code>{event.name} = {event.before}</code><ArrowRight/><code>{event.after}</code></div>)}
    {hidden>0&&<button className="quiet" aria-expanded={all} onClick={()=>showAll(!all)}>{all?'Свернуть':'Ещё изменений · '+hidden}</button>}
  </div>
}
function ChangeEvidence({checks}:{checks:Claim[]}){
  return <>{checks.map(c=><CheckRow key={c.node} c={c} labels={['До','После']}/>)}</>
}

export function PreviewDialog(){
  const d=useDesk(),p=d.proposal?.preview
  const [tab,setTab]=useState(0)
  const [resolve,setResolve]=useState<Record<string,Side>>({})
  const [accepted,setAccepted]=useState(false)
  const missing=p?.after.checks.filter(c=>c.status!=='proved'||c.proof?.safety.right==='refuted')||[]
  const [direction,setDirection]=useState(false)
  function decide(id:string,key:string,decision:string){
    const next:Draft=copyDraft(d.draft),n=getNode(next.schema,id)!
    n.decisions={...n.decisions,[key]:decision}
    if(decision==='independent'){
      const choice=d.v.choices.find(c=>c.node===id&&c.binding===key)!
      n.bindings=n.bindings?.map(r=>r.id===key?choice.independent:r)
    }
    d.change(x=>Object.assign(x,next))
    void d.preview(d.side,next)
  }
  return <Dialog title="Что изменится" subtitle={p?'На диске пока без изменений':'Сверка новых правил с предложенным кодом'} wide footer={<>
    {d.busy?<span className="pending row"><LoaderCircle className="spin"/>{d.busy}</span>:p?.ready&&<span className="row"><Check size={16}/> {missing.length?'Есть открытые вопросы':'После правки правила совпадают с кодом'}</span>}
    <button className="quiet" onClick={d.close}>{p?.ready?'Отмена':'Закрыть'}</button>
    {!boot.readOnly&&<button className="primary" disabled={!p?.ready||!!d.busy||d.stale||!!missing.length&&!accepted} onClick={()=>d.apply()}><Check/> Применить</button>}
  </>}>
    <button className="link" onClick={()=>setDirection(!direction)}>{({schema:'Схема → Rust',code:'Rust → Схема',both:'Обе стороны'})[d.side]} · сменить направление</button>
    {direction&&<div className="direction">
      {(['schema','code','both'] as const).map((key,i)=><button key={key} disabled={!!d.busy} className={d.side===key?'active':''} onClick={()=>{setTab(0);setAccepted(false);void d.preview(key)}}>{['Схема → Rust','Rust → Схема','Обе стороны'][i]}</button>)}
      {d.side==='both'&&!boot.demo&&<form onSubmit={e=>{e.preventDefault();void d.preview('both')}}><input aria-label="Общая база" value={d.base} onChange={e=>d.setBase(e.target.value)}/><button className="quiet">Сравнить</button></form>}
    </div>}
    {d.busy&&!p?<div className="waiting"><LoaderCircle className="spin"/><strong>{d.busy}</strong><small>Файлы остаются без изменений</small></div>:p&&<>
      {p.ambiguities.map(a=><div className="ambiguity" key={a.node+a.binding}>
        <h3>Что меняется вместе с тарифом?</h3>
        <p>Два правила давали одинаковый результат до правки. Теперь они различаются.</p>
        <Evidence c={a.difference} compact labels={['Общий порог','Раздельно']}/>
        <div className="choices">
          <button onClick={()=>decide(a.node,a.binding,'linked')}><strong>Общая граница</strong><span>Изменить тариф и условие отсечения</span></button>
          <button onClick={()=>decide(a.node,a.binding,'independent')}><strong>Независимая граница</strong><span>Изменить только значение тарифа</span></button>
        </div>
      </div>)}
      {p.conflicts.map((x,i)=><Hint tone="danger" key={i}>{x}
        {d.side==='both'&&x.includes('относительно базы')&&<div className="row">{(['schema','code'] as const).map(o=>
          <button className="quiet" key={o} onClick={()=>{const settings={...resolve,[x.split(' · ')[0]]:o};setResolve(settings);void d.preview('both',d.draft,settings)}}>{o==='schema'?'Взять схему':'Взять Rust'}</button>)}</div>}
      </Hint>)}
      {!p.ambiguities.length&&<>
        <Risks items={p.warnings}/>
        {!!missing.length&&p.ready&&<label className="check-field risk"><input type="checkbox" checked={accepted} onChange={e=>setAccepted(e.target.checked)}/> Сохранить с рисками · {missing.map(c=>c.node).join(', ')}</label>}
        <TabBar names={['Итог','Файлы','Подробности','До записи','После записи']} current={tab} choose={setTab}/>
        {tab===0&&<>
          {!!p.examples?.length&&<Hint>Примеры из запроса · совпало на схеме и модели Rust {p.examples.filter(x=>x.matched).length} из {p.examples.length}</Hint>}
          {!p.changed.length&&<Hint>Нет изменений в файлах</Hint>}
          <Risks items={p.impact.warnings}/>
          <Overview old={d.v.schema} next={p.schema} items={p.impact.scenarios}/>
          {p.changed.length>0&&<p>Будут записаны {p.changed.join(', ')}</p>}
          {(!!p.impact.scenarios.length||!!p.impact.checks.length)&&<button className="link impact-short" onClick={()=>setTab(2)}>Разобрать по шагам <ArrowRight/></button>}
        </>}
        {tab===1&&<Diff text={p.diff}/>}
        {tab===2&&<>
          {!p.impact.checks.length&&<Hint>Изменений в извлечённых вычислениях не найдено.</Hint>}
          <Risks items={p.impact.warnings}/>
          <Scenes items={p.impact.scenarios}/>
          <ChangeEvidence checks={p.impact.checks}/>
        </>}
        {tab>=3&&<><Counts r={tab===3?p.before:p.after}/>{(tab===3?p.before:p.after).checks.map(c=><CheckRow c={c} key={c.node}/>)}</>}
      </>}
    </>}
  </Dialog>
}

export function ReviewPage(){
  const d=useDesk(),r=d.review
  const [tab,setTab]=useState(0)
  if(!r)return <Empty title="Сравнение не загружено"/>
  const unmapped=r.fragments?.filter(f=>['unmapped','opaque','external','configuration','mixed'].includes(f.kind))??[]
  const warnings=[...r.implementation.warnings,...r.specification.warnings]
  const impl=r.implementation
  const derived=!r.before.stored||!r.after.stored
  const open=r.after.checks.filter(c=>c.status==='open').length
  const refuted=r.after.checks.filter(c=>c.status==='refuted').length
  const openDiff=impl.checks.filter(c=>c.status==='open').length
  const compared=r.since||r.base
  return <main className="page scroll">
    <div className="page-inner">
      <div className="page-head"><div><div className="kicker"><GitPullRequest size={15}/> Сравнение версий</div>
        <h1>{compared}<ArrowRight/>{r.head}</h1>
        {r.since&&<p>Повторное сравнение после {r.since}. База PR · {r.base}
          {r.full_changes&&' · всего файлов в PR: '+r.full_changes.length}</p>}
        {r.title&&<p>{r.title}</p>}{r.scope_note&&<p>{r.scope_note}</p>}
        {r.pr&&<a className="link" href={r.pr} target="_blank" rel="noreferrer">Открыть PR <ArrowUpRight/></a>}
      </div>
        {!boot.offline&&<button className="quiet" onClick={()=>d.setModal('newReview')}><RefreshCw/> Сравнить</button>}
      </div>
      {(r.before.compiled||r.after.compiled)&&<div className="review-scope">
        <div>Сборка до · <BuildScope r={r.before}/></div>
        <div>Сборка после · <BuildScope r={r.after}/></div>
      </div>}
      <div className="metrics">
        <div><b>{r.changes.length}</b> файлов</div><div><b>{impl.checks.filter(c=>c.status==='refuted').length}</b> различий в коде</div>
        <div className={openDiff||open||refuted||r.after.stopped?'warm':''}><b>{openDiff}</b> открытых сравнений кода</div><div className={unmapped.length?'warm':''}><b>{unmapped.length}</b> вне проверки</div>
      </div>
      {!!(open||r.after.stopped)&&<Hint tone="warning">Проверки после изменения · открыто {open}{r.after.stopped?' · остановлено':''}</Hint>}
      {!!refuted&&<Hint tone="warning">После изменения опровергнуто проверок · {refuted}</Hint>}
      <Risks items={warnings}/>
      <TabBar names={['Поведение',derived?'Извлечённая схема':'Схема','Файлы','Покрытие','Подтверждения']} current={tab} choose={setTab}/>
      {tab===0&&<>
        {r.observations&&<div className="read-observed"><div className="read-table"><table>
          <thead><tr>{r.observations.columns.map((s,i)=><th scope="col" key={i}>{s}</th>)}</tr></thead>
          <tbody>{r.observations.rows.map((row,i)=><tr key={i}>{row.map((v,j)=><td key={j} className={j===2&&row.length===3&&v!==row[1]?'different':''}>{v}</td>)}</tr>)}</tbody>
        </table></div><p className="read-caption">{r.observations.scope}</p></div>}
        {impl.checks.length===0&&<Hint>{r.changes.length?'Нет сравнимых изменённых вычислений. Проверьте охват файлов.':'Изменённых файлов нет.'}</Hint>}
        <Overview old={r.previous} next={r.view.schema} items={impl.scenarios}/>
        <Scenes items={impl.scenarios}/>
        <ChangeEvidence checks={impl.checks}/>
      </>}
      {tab===1&&<>
        {derived&&<Hint>Эти результаты зависят от исходного кода на стороне с извлечённой схемой.</Hint>}
        {!r.specification.checks.length&&<Hint>Нет отдельных результатов сравнения правил. Проверьте охват изменений.</Hint>}
        <ChangeEvidence checks={r.specification.checks}/><Scenes items={r.specification.scenarios}/>
      </>}
      {tab===2&&<><Diff text={r.diff}/>{r.uncovered_files.map((file,i)=><div className="path-row" key={i}>{file}<span className="warm">Вне схемы</span></div>)}</>}
      {tab===3&&<>
        <p>Привязка строк показывает, где читать изменение. Основание вывода о поведении показано отдельно.</p>
        {r.fragments?.map((f,i)=><details className="fragment" key={i}><summary>
          <span className={f.side==='after'?'green':'red'}>{f.side==='after'?'+':f.side==='before'?'−':'?'}</span>
          <code>{f.path}{f.start?':'+f.start+(f.end!==f.start?'–'+f.end:''):''}</code>
          <small>{f.kind}</small>
        </summary>
        {f.nodes.map(id=><button className="link" key={id} onClick={()=>d.jump(id,'','source')}><CodeXml/> {id}</button>)}<pre>{f.text}</pre></details>)}
      </>}
      {tab===4&&[r.before,r.after].map((x,i)=><section key={i}><h3>{i?'После':'До'} · {x.revision.slice(0,9)}</h3><Counts r={x}/>{x.checks.map(c=><CheckRow c={c} key={c.node}/>)}</section>)}
    </div>
  </main>
}

export function Checks(){
  const d=useDesk()
  return <main className="page scroll"><div className="page-inner">
    <div className="page-head"><div><div className="kicker">Схема ↔ {d.live||boot.draft?'предложенный Rust':'реализация'}</div><h1>Проверки</h1></div>
    {d.report&&<button className="quiet" onClick={()=>saveFile('circuit-report.json',jsonText(d.report))}><Download/> Отчёт</button>}</div>
    {!boot.offline&&<div className="run-controls">
      <label>Время проверки, с <input aria-label="Бюджет в секундах" type="number" min="0" step="any" defaultValue={d.budget/1000} onBlur={e=>{e.target.value=String(d.budget/1000)}}
        onChange={e=>{const ms=Math.round(e.target.valueAsNumber*1000);if(Number.isSafeInteger(ms)&&ms>=0)d.setBudget(ms)}}/></label>
      {d.job?<button className="quiet" onClick={d.stop}><Square/> Остановить</button>:<button className="primary" onClick={()=>d.verify(true)} disabled={d.stale}><Play/>{d.stopped?'Продолжить':'Проверить'}</button>}
      {d.job&&<span className="row pending"><LoaderCircle className="spin"/>{d.job.current}</span>}
    </div>}
    {!d.v.stored&&!d.live&&<Hint tone="warning">Схема получена из этих же исходников. Отдельная спецификация ещё не сохранена.</Hint>}
    {d.report&&<><Counts r={d.report}/><p>{d.report.scope}</p>{d.report.build&&<details><summary>Сборка</summary><pre>{d.report.build}</pre></details>}</>}
    {!!d.s.required?.length&&<p>Обязательные утверждения · <code>{d.s.required.join(' · ')}</code></p>}
    {d.s.nodes.map(n=>{
      const c=d.checks.find(c=>c.node===n.id)
      return c?<CheckRow key={n.id} c={c}/>:<div className="pending-check" key={n.id}><span>{title(n)}</span><ResultTag loading={d.job?.current===n.id}/></div>
    })}
    {d.current&&<small>{sectionName[d.current.method]} · {d.v.revision.slice(0,12)}</small>}
    {!!d.v.uncovered.length&&<details><summary>Функции вне схемы · {d.v.uncovered.length}</summary>{d.v.uncovered.map(id=><code className="standalone" key={id}>{id}</code>)}</details>}
  </div></main>
}

type Payment={states:number,edges:number,one_debit:{status:Claim['status'],trace?:string[]},one_send:{status:Claim['status'],trace?:string[]},termination:{status:Claim['status'],trace?:string[]}}
function PaymentDemo(){
  const d=useDesk(),[value,setValue]=useState<Payment>()
  const [opts,setOpts]=useState({shared_key:true,expire_between_sends:false,lose_response:true})
  useEffect(()=>{
    let current=true
    d.api<Payment>('payment',{data:opts}).then(v=>{if(current)setValue(v)}).catch(d.fail)
    return ()=>{current=false}
  },[opts,d.api])
  return <section className="payment-demo">
    <h3>Два воркера и повтор выплаты</h3>
    <p>Отдельная конечная модель провайдера. Применимость этих предположений к реальному сервису требует отдельной проверки.</p>
    {(['shared_key','expire_between_sends','lose_response'] as const).map((k,i)=><label className="check-field" key={k}>
      <input type="checkbox" checked={opts[k]} onChange={e=>setOpts({...opts,[k]:e.target.checked})}/>{['Один ключ на выплату','Срок действия ключа может истечь между запросами','Ответ после списания может потеряться'][i]}</label>)}
    {value&&<>
      <small>Состояний {value.states} · переходов {value.edges}</small>
      {[value.one_send,value.one_debit,value.termination].map((r,i)=><details key={i} open={r.status==='refuted'}>
        <summary>{['Максимум одна отправка','Максимум одно списание','Достижение завершения'][i]} <StatusMark state={r.status} label={r.status==='proved'?'Подтверждено':r.status==='refuted'?'Опровергнуто':'Открыто'}/></summary>
        {r.trace?.map((event,j)=><div className="event" key={j}><small>{j+1}</small><code>{event}</code></div>)}
      </details>)}
    </>}
  </section>
}
export function Cases(){
  const d=useDesk()
  const [items,setItems]=useState<Scene[]>([])
  const [showModel,setShowModel]=useState(false)
  useEffect(()=>{
    if(boot.offline||d.stale)return
    let live=true
    d.api<Scene[]>('scenarios',{schema:d.s}).then(r=>{if(live)setItems(r)}).catch(d.fail)
    return ()=>{live=false}
  },[d.s,d.api,d.stale])
  return <main className="page scroll"><div className="page-inner">
    <div className="page-head"><div><div className="kicker">Пошаговое исполнение</div><h1>Сценарии</h1></div>
      {!boot.readOnly&&<button className="quiet" onClick={()=>d.setModal('raw')}>Изменить входы</button>}</div>
    {!boot.offline&&<TabBar names={['Проект','Модель повторов']} current={showModel?1:0} choose={i=>setShowModel(i===1)}/>}
    {showModel?<PaymentDemo/>:<>
      {!items.length&&<Empty title="Нет сохранённых сценариев" desc="Отдельные входы можно проверить на вкладке «Проба» выбранного блока."/>}
      <Scenes items={items} labels={['Схема','Rust']} expanded/>
    </>}
  </div></main>
}
