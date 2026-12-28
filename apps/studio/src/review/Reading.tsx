import {useEffect,useMemo,useRef,useState,type ReactNode} from 'react'
import {ArrowUpRight,ChevronDown,ChevronRight,CodeXml,GitPullRequest,X} from 'lucide-react'
import {Brand,Icon} from '../ui'
import {showVal,exprText,inputText,actionText,outcomeName,interval,type ActionResult,type Interval,type Example,type Expr,type Status,type Inputs} from '../data'
import {color} from '../editor/Source'
import './reading.css'

type Span={start:number,end:number}
type Step=Span&{kind:string,text:string,guards?:string[],children:Step[]}
type Section={path:string,flow:Span&{name:string,guards?:string[],steps:Step[]},source:string,changed:number[]}
type FileItem={path:string,status:string,in_full_diff?:boolean,discussed?:boolean,text_change?:"same_syntax"|"documentation",before_path?:string,after_path?:string,uncovered_before:Span[],uncovered_after:Span[],sections:string[],note?:string}
type Focus={side:'before'|'after',s:Section,line:number,end:number}
type At={section:number,line:number,text:string,guards?:string[],scope?:string[],setup?:string[]}
type Predicate={scope:string,inputs:Record<string,string>,before:string,after:string,status:Status,
  witness?:{inputs:Inputs,before:boolean,after:boolean},exact_condition?:{predicate:Expr},context:{expression:string,required:boolean}[]}
type Arithmetic={operand:string,ty:string,from:string,to:string,profiles:{checks:boolean,before:string,after:string}[]}
type Shift={arithmetic?:Arithmetic,decision?:Predicate,kind:string,before?:At,after:At,action?:string,following?:At,fork?:{when:string,before:string,after:string}}
type Fragment={status:Status,scope:string,summarized_loop:boolean,ranges?:Interval[],example?:Example,exact?:Expr}
type FunctionCheck={path:string,function:string,status:Status,reason:string,example?:Example,exact?:Expr,fragment?:Fragment,trace?:ActionResult}
type Study={slug:string,repo:string,pr:number,discussion:string,original:boolean,steps:{title:string,body:string,section:number,line:number}[]}
type ReplayOutcome={kind:'returned'|'panic',value:string,path:string,line:number,symbol:string}
type Replay={base:string,head:string,package:string,toolchain:string,target:string,tried:number,notes:string[],reason?:string,witness?:{call:string,program:string,before:ReplayOutcome,after:ReplayOutcome,control?:{call:string,value:string}}}
export type Reading={
  replay?:Replay,
  title:string,context?:string,pr?:string,base?:string,head:string,before:Section[],after:Section[],
  observations?:{base?:string,head?:string,scope:string,columns:string[],rows:string[][],details?:string[]},study?:Study,
  shifts?:Shift[],checks?:FunctionCheck[],
  assertions?:{before:At[],after:At[]},review_event?:string,
  files?:FileItem[],since?:string,scope?:string,full_changes?:{path:string,status:string}[]
}

const labels:Record<string,string>={if:'Если',else:'Иначе',match:'Выбор',arm:'Вариант',loop:'Цикл',try:'Выход при ошибке или None',closure:'Тело замыкания',let:'Значение',value:'Выражение',call:'Вызов',assign:'Запись',opaque:'Не раскрыто',return:'Вернуть',break:'Прервать',continue:'Продолжить',block:'Блок'}
const gaps=(f:FileItem)=>f.note||f.uncovered_before.length+f.uncovered_after.length>0
const rev=(s?:string)=>s==='WORKTREE'?'Рабочая копия':s?.match(/^[0-9a-f]{40,64}$/i)?s.slice(0,8):s
const sourceLabel=(s:Section,l:number)=>s.path.split('/').pop()+':'+l
const ext=(s?:string)=>s?.match(/^https:\/\/github\.com\/[\w.-]+\/[\w.-]+\/pull\/[0-9]+(?:#(?:discussion_r|pullrequestreview-)\d+)?$/)?s:undefined

function sourceURL(r:Reading,side:Focus['side'],path:string,line?:number,end?:number){
  const sha=side==='before'?r.since||r.base:r.head
  const repo=r.study?.original?r.study.repo:ext(r.pr)?.split('/').slice(3,5).join('/')
  if(!repo?.match(/^[\w.-]+\/[\w.-]+$/)||!sha?.match(/^[0-9a-f]{40}$/i))return
  return 'https://github.com/'+repo+'/blob/'+sha+'/'+path.split('/').map(encodeURIComponent).join('/')+
    (line?'#L'+line+(end&&end>line?'-L'+end:''):'')
}

function Rust({focus,r,close}:{focus:Focus,r:Reading,close:()=>void}){
  const {s,line,end,side}=focus
  const ref=useRef<HTMLDialogElement>(null)
  const sha=side==='before'?r.since||r.base:r.head
  const url=sourceURL(r,side,s.path,line,end)
  useEffect(()=>{
    const el=ref.current!
    el.showModal()
    el.querySelector('.read-mark')?.scrollIntoView({block:'center',inline:'nearest'})
    return ()=>el.close()
  },[])
  return <dialog className="wide read-dialog" ref={ref} aria-label="Реализация" onCancel={close} onClick={e=>{if(e.target===ref.current)close()}}>
    <div className="dialog-box">
      <header><div><h2>{s.flow.name}</h2><p>{side==='before'?'До':'После'} · {rev(sha)} · {s.path}:{line}</p></div>
      <Icon label="Закрыть" action={close}><X/></Icon></header>
      <div className="read-code">{s.source.split('\n').map((txt,i)=>{
        const n=i+s.flow.start
        return <div className={n>=line&&n<=end?'read-mark':s.changed.includes(n)?'read-diff':''} key={n}><code>{n}</code><code>{color(txt||' ')}</code></div>
      })}</div>
      {url&&<footer><a className="read-link" target="_blank" rel="noreferrer" href={url}>Открыть в GitHub <ArrowUpRight/></a></footer>}
    </div>
  </dialog>
}

function Trace({steps,changed,open,all}:{steps:Step[],changed:number[],open:(s:Span)=>void,all:boolean}){
  const nodes:ReactNode[]=[]
  function lowerBound(line:number){
    let a=0,b=changed.length
    while(a<b){
      const mid=(a+b)>>>1
      if(changed[mid]<line)a=mid+1
      else b=mid
    }
    return a
  }
  const starts=steps.map(s=>lowerBound(s.start))
  const nearby=steps.map((step,i)=>changed[starts[i]]<=step.end)
  let skip:Step[]=[]
  function folded(){
    if(!skip.length)return
    const hidden=skip
    skip=[]
    nodes.push(<details key={'fold'+nodes.length} className="read-fold"><summary>Без правок · {hidden.length}</summary>
      <Trace steps={hidden} changed={[]} open={open} all/></details>)
  }
  steps.forEach((step,i)=>{
    if(!all&&!nearby[i]&&!nearby[i-1]&&!nearby[i+1]){skip.push(step);return}
    folded()
    let line=starts[i]
    while(changed[line]<=step.end){
      const child=step.children.find(c=>c.start<=changed[line]&&changed[line]<=c.end)
      if(!child)break
      line=lowerBound(child.end+1)
    }
    const own=changed[line]<=step.end?changed[line]:undefined
    const conditional=['arm','if','else','match','loop'].includes(step.kind)
    const label=step.kind==='closure'&&step.text.startsWith('async')?'Асинхронное тело':labels[step.kind]||step.kind
    const direct=own!==undefined
    const first=direct?own:step.start
    nodes.push(<li className={conditional?'branch':step.kind} key={i}>
      {step.guards?.map((g,k)=><code key={k} className="read-guard">{g}</code>)}
      <button className={direct?'changed':''} onClick={()=>open({start:first,end:step.children.length?first:step.end})}>
        <span>{label}</span><code>{step.text}</code><small>{first}</small>
      </button>
      {step.children.length>0&&<Trace steps={step.children} changed={changed} open={open} all={all}/>}
    </li>)
  })
  folded()
  return <ol className="read-trace">{nodes}</ol>
}

type Pick=(f:Focus)=>void

const syntaxNote={same_syntax:'Синтаксис Rust совпал. Позиции в файле могли измениться.',documentation:'Изменились комментарии или документация. Остальной синтаксис Rust совпал.'}
const signalNames:Record<string,string>={arithmetic:'Что произойдёт при переполнении',call_line:'Строка в цепочке вызовов',propagation:'Другой способ досрочного выхода',if:'Условие',loop:'Условие цикла',match:'Выбор варианта',return:'Возвращаемое значение',assign:'Запись',value:'Выражение',let:'Значение',call:'Вызов',try:'Вызов с досрочным выходом',early_exit:'Ранний выход',else_exit:'Выход при несовпадении с образцом',drop_before_await:'Вызов drop перед ожиданием'}
function Decision({d}:{d:Predicate}){
  const focus=d.scope==='changed_fragment'?'Фрагмент условия':'Условие'
  const types=Object.entries(d.inputs).map(([id,t])=>id+' · '+t).join(', ')
  return <div className="read-predicate">
    {d.witness?<p>{focus} меняется при <code>{inputText(d.witness.inputs)}</code> · {d.witness.before?'да':'нет'} → {d.witness.after?'да':'нет'}</p>:
      d.status==='proved'?<p>{focus} даёт тот же результат на всех значениях {types||'модели'}.</p>:<p>Сравнение условия осталось открытым.</p>}
    {d.exact_condition&&<p>Различия ровно при <code>{exprText(d.exact_condition.predicate)}</code></p>}
    {d.context.length>0&&<><p><code>{d.before} → {d.after}</code></p>
      <p>Вклад в полное условие зависит от <code>{d.context.map(g=>g.expression+' = '+String(g.required)).join(', ')}</code>. Эти операнды не проверены.</p></>}
    <details><summary>Границы проверки</summary>
      <p>Сравниваются значения в месте проверки{types?' ('+types+')':''}. Предполагаются стандартные скалярные типы и операции Rust, постоянные значения без побочных эффектов. Возможность попасть сюда, связи между входами и поведение функции целиком не проверены.</p>
    </details>
  </div>
}

function ArithmeticDelta({change:x}:{change:Arithmetic}){
  const one=x.from===x.to
  return <div className="read-predicate">
    <p>Если обе версии получили одно и то же число <code>X</code> типа <code>{x.ty}</code>, переполнение возможно только при <code>{one?'X = '+x.from:x.from+' ≤ X ≤ '+x.to}</code>.</p>
    {!one&&<p>Например, при <code>X = {x.from}</code></p>}
    {x.profiles.map(p=><p key={String(p.checks)}>{p.checks?'С проверкой':'Без проверки'} переполнения · <strong>{p.before} → {p.after}</strong></p>)}
    <details><summary>Что такое X и что проверено</summary>
      <p><code>X = {x.operand}</code></p>
      <p>Сравнивается последняя операция над стандартными целыми Rust. Вне указанного диапазона ответы совпадают. Достижимость, вычисление X, выбор сборки и функция целиком здесь не проверялись.</p>
    </details>
  </div>
}

function clusters(r:Reading,query:string,changes:Shift[]){
  const groups=new Map<string,Shift[]>()
  for(const change of changes){
    const {after:a,before:b,kind,action,following,fork,decision}=change
    const s=r.after[a.section]
    if(query&&![s.path,s.flow.name,a.text,b?.text,action,following?.text].some(v=>v?.toLowerCase().includes(query)))continue
    const key=decision||change.arithmetic?String(groups.size):JSON.stringify([kind,b?.text,b?.guards,a.text,a.guards,a.scope,action,following?.text,following?.guards,fork])
    const current=groups.get(key)
    if(current)current.push(change)
    else groups.set(key,[change])
  }
  return [...groups.values()]
}

function Comparison({r,pick,inspect}:{r:Reading,pick:Pick,inspect:(s:Focus['side'],i:number)=>void}){
  const [filter,search]=useState('')
  const query=filter.trim().toLowerCase()
  const [allPaths,setAllPaths]=useState(false)
  const outside=r.since?r.files?.filter(f=>f.in_full_diff===false&&!f.discussed).length||0:0
  const separated=!!outside&&!!r.files&&outside<r.files.length
  const included=useMemo(()=>{
    if(!separated||allPaths)return undefined
    return new Set(r.files?.filter(f=>f.in_full_diff||f.discussed).flatMap(f=>[f.after_path,f.before_path]))
  },[r,separated,allPaths])
  const changes=useMemo(()=>(r.shifts||[]).filter(x=>!included||included.has(r.after[x.after.section].path)),[r,included])
  const items=useMemo(()=>clusters(r,query,changes),[r,query,changes])
  const n=changes.length
  const assertions=(['before','after'] as const).flatMap(side=>(r.assertions?.[side]||[])
    .filter(point=>!included||included.has(r[side][point.section].path)).map(point=>({point,side})))
  const first=assertions[0]
  const single=first&&assertions.every(({point,side})=>{
    const a=r[first.side][first.point.section],b=r[side][point.section]
    return a.flow.name===b.flow.name&&a.path===b.path&&JSON.stringify(point.guards)===JSON.stringify(first.point.guards)
  })
  const textual=r.files?.filter(f=>f.text_change&&(!included||included.has(f.path)))||[]
  const checks=(r.checks||[]).filter(c=>!included||included.has(c.path))
  const different=checks.filter(x=>x.status==='refuted'&&x.example?.differs)
  const haveChecks=checks.filter(x=>x.status==='proved').length
  const open=checks.filter(x=>x.status==='open')
  const fragments=checks.filter(x=>x.fragment?.status==='refuted'&&x.fragment.example?.differs)
  const traces=checks.filter(x=>x.trace)
  const reordered=traces.flatMap(c=>(c.trace?.reordered||[]).map(swap=>({c,swap})))
  const samePaths=traces.filter(c=>c.trace?.status==='proved').length
  const divergent=traces.filter(c=>c.trace?.status==='refuted'&&c.trace.before&&c.trace.after)
    .sort((a,b)=>Number(!!b.trace!.path?.length)-Number(!!a.trace!.path?.length))
  const otherChecks=checks.filter(c=>c.status!=='refuted')
  const [more,setMore]=useState(6)
  function anchor(side:Focus['side'],a:At){
    const s=r[side][a.section]
    return <button className="read-link" onClick={()=>pick({side,s,line:a.line,end:a.line})}>{sourceLabel(s,a.line)}</button>
  }
  function output(x:Example['left']){
    if(x.outcome.status==='panic')return 'Паника'
    const vals=x.outcome.values?.map(showVal)
    return vals?.length?(vals.length===1?vals[0]:'('+vals.join(', ')+')'):'Открыто'
  }
  const unit=(side:Focus['side'],s:Section,i:number)=><button key={i} onClick={()=>inspect(side,i)}><code>{s.flow.name}</code><small>{sourceLabel(s,s.flow.start)}</small><ChevronRight size={14}/></button>
  return <div className="read-comparison">
    {separated&&<div className="read-subset">
      <span>После просмотра · {r.files!.length-outside} в итоговом списке или обсуждении · {outside} вне его</span>
      <button className="read-link" onClick={()=>{setAllPaths(!allPaths);setMore(6);search('')}}>{allPaths?'Только в PR и обсуждении':'Показать все пути'}</button>
    </div>}
    {different.length>0&&<section><h2>Входы, на которых изменился результат</h2>
      <div className="read-table"><table><thead><tr><th>Функция и пример</th><th>До</th><th>После</th></tr></thead>
      <tbody>{different.slice(0,more).map((c,k)=><tr key={k}>
        <th><code>{c.function}</code><p>{inputText(c.example!.inputs)}</p>{c.exact&&<p>Все отличия при <code>{exprText(c.exact)}</code></p>}</th>
        <td>{output(c.example!.left)}</td><td className="different">{output(c.example!.right)}</td></tr>)}</tbody></table></div>
      <p className="read-caption">Запуск извлечённых скалярных моделей. Контроль переполнения включён. Сборка проекта не проверялась.</p>
    </section>}
    {fragments.length>0&&<section><h2>Различия в изолированных вычислениях</h2>
      {fragments.slice(0,more).map((c,i)=>{
        const f=c.fragment!,x=f.example!
        const at=r.after.findIndex(s=>s.path===c.path&&s.flow.name===c.function)
        return <article key={i}>
          <div className="read-shift-head"><h3>{c.function}</h3>
            {at>=0&&<button onClick={()=>inspect('after',at)}>{sourceLabel(r.after[at],r.after[at].flow.start)}<ChevronRight size={14}/></button>}
          </div>
          <div className="read-table"><table><thead><tr><th>Пример</th><th>До</th><th>После</th></tr></thead>
            <tbody><tr><th>{inputText(x.inputs)}</th><td>{output(x.left)}</td><td className="different">{output(x.right)}</td></tr></tbody>
          </table></div>
          {f.ranges?.length?<p>Все различия · <strong>{f.ranges.map(interval).join(' и ')}</strong></p>:f.exact&&<p>Все различия при <code>{exprText(f.exact)}</code></p>}
          <p className="read-caption">{f.summarized_loop&&'Число итераций и остаток выведены из шага цикла. '}{f.scope}</p>
        </article>
      })}
      {fragments.length>more&&<button className="read-link" onClick={()=>setMore(more+12)}>Ещё вычисления</button>}
    </section>}
    {reordered.length>0&&<section>
      <h2>Изменился порядок вызовов</h2>
      <p>На показанных путях один вызов теперь предшествует другому. Совпадают их записи в Rust. Достижимость путей и эффекты внутри вызовов не проверены.</p>
      {reordered.slice(0,more).map(({c,swap},i)=>{
        const file=r.files?.find(f=>f.path===c.path)
        return <article key={i}>
          <div className="read-shift-head"><h3>{c.function}</h3></div>
          {(['before','after'] as const).map(side=>{
            const path=side==='before'?file?.before_path:file?.after_path
            const at=r[side].findIndex(s=>s.path===(path||c.path)&&s.flow.name===c.function)
            return <div key={side} className={'read-change'+(side==='after'?' new':'')}>
              <span>{side==='before'?'До':'После'}</span>
              <div className="read-order">{swap[side].map((call,j)=><span key={j}>{j>0&&<i>→</i>}
                {at>=0?<button className="read-link" title={sourceLabel(r[side][at],call.line)} onClick={()=>pick({side,s:r[side][at],line:call.line,end:call.line})}>
                  <code>{call.text}</code><small>{call.line}</small></button>:<code>{call.text}</code>}</span>)}</div>
            </div>
          })}
        </article>
      })}
      {reordered.length>more&&<button className="read-link" onClick={()=>setMore(more+12)}>Ещё перестановки</button>}
    </section>}
    {textual.length>0&&<details className="read-text-edits" open={!assertions.length&&!n}>
      <summary>Совпадающий синтаксис вне документации · {textual.length}</summary>
      {textual.slice(0,more).map(f=><p key={f.path}><code>{f.path}</code> · {syntaxNote[f.text_change!]}</p>)}
      <p>Эффекты позиции в файле, макросов и тестов документации отдельно не проверены.</p>
      {textual.length>more&&<button className="read-link" onClick={()=>setMore(more+12)}>Ещё файлы</button>}
    </details>}
    {assertions.length>0&&<details className="read-assertions" open={n===0||assertions.length<=3}>
      <summary>Проверки в коде · убрано {assertions.filter(a=>a.side==='before').length} · добавлено {assertions.filter(a=>a.side==='after').length}</summary>
      <p>Серым показаны условия и соседние шаги. Тесты не запускались.</p>
      {single&&<div className="read-assertion-origin">
        <button onClick={()=>inspect(first.side,first.point.section)}>{r[first.side][first.point.section].flow.name}<ChevronRight size={13}/></button>
        {first.point.guards?.map((g,i)=><code key={i}>{g}</code>)}
      </div>}
      {assertions.slice(0,more).map(({point,side},i)=><div className={'read-change'+(side==='after'?' new':'')} key={i}>
        <span>{side==='before'?'До':'После'}</span>
        <div>{!single&&<button className="read-test-name" onClick={()=>inspect(side,point.section)}>{r[side][point.section].flow.name}<ChevronRight size={12}/></button>}
          {(point.scope||[]).map((t,j,scope)=>j%2===1&&<code className="read-setup" key={j}>{labels[scope[j-1]]} · {t}</code>)}
          {!single&&point.guards?.map((t,j)=><code className="read-setup" key={'g'+j}>{t}</code>)}
          {point.setup?.map((t,j)=><code className="read-setup" key={'s'+j}>{t}</code>)}
          <code>{point.text}</code></div>
        {anchor(side,point)}
      </div>)}
      {assertions.length>more&&<button className="read-link" onClick={()=>setMore(more+12)}>Ещё проверки</button>}
    </details>}
    {n>0&&<section>
      <h2>Что поменялось в логике</h2>
      <p>Сопоставлены отдельные выражения по структуре Rust. Достижимость и внешние эффекты требуют проверки.</p>
      {n>12&&<div className="read-query">
        <input type="search" aria-label="Поиск в изменениях" placeholder="Файл, функция или выражение" value={filter} onChange={e=>{search(e.target.value);setMore(6)}}/>
        <small>Групп по тексту · {items.length} из {n} мест</small>
      </div>}
      {!items.length&&<p>В сопоставленных выражениях совпадений нет.</p>}
      {items.slice(0,more).map(([item,...others],i)=>{
        const {before:a,after:b,fork,action,following}=item
        const current=r.after[b.section]
        const same=JSON.stringify(a?.guards||[])===JSON.stringify(b.guards||[])
        return <article key={b.section+'-'+b.line+'-'+i}>
          <div className="read-shift-head">
            <h3>{fork?'Когда меняется ранний выход':signalNames[item.kind]||item.kind}</h3>
            <button title="Открыть ветви" onClick={()=>inspect('after',b.section)}>{current.flow.name}<ChevronRight size={14}/></button>
          </div>
          {fork&&<p className="read-when">Если <code>{fork.when}</code></p>}
          {a?<><div className="read-change">
            <span>До</span><div>{!same&&a.guards?.map((g,j)=><code className="read-guard" key={j}>{g}</code>)}<code>{fork?fork.before:a.text}</code></div>{anchor('before',a)}
          </div><div className="read-change new">
            <span>После</span><div>{!same&&b.guards?.map((g,j)=><code className="read-guard" key={j}>{g}</code>)}<code>{fork?fork.after:b.text}</code></div>{anchor('after',b)}
          </div></>:<div className="read-change new"><span>{item.kind==='early_exit'?'Если':'После'}</span><code>{b.text}</code>{anchor('after',b)}</div>}
          {!fork&&action&&<div className="read-change"><span>{item.kind==='else_exit'?'Иначе':'Выход'}</span><code>{action}</code></div>}
          {following&&<div className="read-change"><span>Далее¹</span><code>{following.text}</code>{anchor('after',following)}</div>}
          {following&&<p className="read-aside">¹ Далее по тексту этой версии. Фактический порядок зависит от выбранной ветви.</p>}
          {fork&&<details><summary>Оба условия целиком</summary><p><code>{a?.text}</code></p><p><code>{b.text}</code></p></details>}
          {item.decision&&<Decision d={item.decision}/>}
          {item.arithmetic&&<ArithmeticDelta change={item.arithmetic}/>} 
          {others.length>0&&<details><summary>Такая же правка текста ещё в {others.length} местах</summary>
            <p>Поведение в этих местах может отличаться.</p>
            {others.map(({after,before},j)=><div className="read-repeated" key={j}>
              <button onClick={()=>inspect('after',after.section)}>{r.after[after.section].path} · {r.after[after.section].flow.name}</button>
              {before&&anchor('before',before)}{anchor('after',after)}
            </div>)}
          </details>}
          {(!a||same)&&b.guards?.map((g,j)=><code className="read-guard" key={j}>{g}</code>)}
        </article>
      })}
    </section>}
    {(items.length>more||different.length>more)&&<button className="read-link" onClick={()=>setMore(more+12)}>Показать ещё</button>}
    {traces.length>0&&<details className="read-other" open={!n&&!fragments.length&&!!divergent.length}>
      <summary>Явные действия · различаются {divergent.length} · совпадают {samePaths} · открыто {traces.length-divergent.length-samePaths}</summary>
      <p>Первое расхождение при одинаковых исходах веток. Название, аргументы или порядок действий могли измениться. Значения и достижимость пути требуют отдельной проверки.</p>
      {divergent.slice(0,more).map((c,i)=>{
        const t=c.trace!,file=r.files?.find(f=>f.path===c.path)
        return <article key={i}>
          <div className="read-shift-head"><h3>{c.function}</h3></div>
          {t.path?.length&&<p className="read-when">{t.path.map((s,j)=><span key={j}>{j>0?' → ':''}<code>{actionText(s)}</code>{s.outcome!=='next'?' · '+(outcomeName[s.outcome]||s.outcome):''}</span>)}</p>}
          {(['before','after'] as const).map(side=>{
            const point=t[side]!,p=side==='before'?file?.before_path:file?.after_path
            const at=r[side].findIndex(s=>s.path===(p||c.path)&&s.flow.name===c.function)
            const edges=t.before?.kind===t.after?.kind&&t.before?.text===t.after?.text
            return <div key={side} className={'read-change'+(side==='after'?' new':'')}>
              <span>{side==='before'?'До':'После'}</span><div><code>{actionText(point)}{edges?' → '+point.outcomes?.join(' / '):''}</code></div>
              {at>=0&&point.line&&anchor(side,{section:at,line:point.line,text:point.text})}
            </div>
          })}
        </article>
      })}
      {divergent.length>more&&<button className="read-link" onClick={()=>setMore(more+12)}>Ещё пути</button>}
    </details>}
    {(haveChecks>0||open.length>0)&&<details className="read-other"><summary>Значения и паника · совпало {haveChecks} · открыто {open.length}</summary>
      {otherChecks.slice(0,more).map((c,i)=><p key={i}><code>{c.path} · {c.function}</code> · {c.reason}{c.trace?.status==='open'&&' · '+c.trace.reason}{c.fragment?.status==='proved'&&' · Изолированные выражения совпали. '+c.fragment.scope}</p>)}
      {otherChecks.length>more&&<button className="read-link" onClick={()=>setMore(more+12)}>Ещё функции</button>}
    </details>}
    {(!n&&!different.length&&!fragments.length&&!divergent.length&&!assertions.length&&!textual.length)&&<p className="read-caption">Для этих изменений автоматическое сравнение не выделило различающий случай. Поведение может меняться.</p>}
    <section className="read-files">
      {(['after','before'] as const).map(side=>{
        const entries=r[side].map((s,i)=>({s,i})).filter(({s})=>!included||included.has(s.path))
        return entries.length>0&&<details key={side} open={!n&&!different.length&&!assertions.length&&side===(r.after.length?'after':'before')}>
          <summary>Функции {side==='after'?'после':'до'} правки · {entries.length}</summary>
          {entries.slice(0,Math.max(more,12)).map(({s,i})=>unit(side,s,i))}
          {entries.length>Math.max(more,12)&&<button className="read-link" onClick={()=>setMore(Math.max(more,12)+24)}>Показать ещё</button>}
        </details>
      })}
    </section>
  </div>
}

function Paths({r,pick,initial}:{r:Reading,pick:Pick,initial?:{side:Focus['side'],index:number}}){
  const [side,setSide]=useState<Focus['side']>(initial?.side||(r.after.length?'after':'before'))
  const [full,setFull]=useState(!r.base)
  const [choice,setChoice]=useState(initial?.index||0)
  const last=useRef(initial?.index||0)
  const list=r[side]
  const s=list[choice]
  const switchSide=(to:Focus['side'])=>{
    if(side===to)return
    const path=r.files?.find(f=>(side==='before'?f.before_path:f.after_path)===s?.path)
    const other=(to==='before'?path?.before_path:path?.after_path)||s?.path
    const k=r[to].findIndex(x=>x.path===other&&x.flow.name===s?.flow.name)
    setChoice(s?k:last.current)
    if(s)last.current=choice
    setSide(to)
  }
  const other=side==='before'?'after':'before'
  const missing=s&&!r[other].some(x=>x.flow.name===s.flow.name&&(x.path===s.path||r.files?.some(f=>[f.before_path,f.after_path].includes(s.path)&&[f.before_path,f.after_path].includes(x.path))))
  return <div className="read-paths">
    <div className="read-controls">
      {r.base&&<div className="read-toggle">
        <button aria-pressed={side==='before'} onClick={()=>switchSide('before')}>До · {r.before.length}</button>
        <button aria-pressed={side==='after'} onClick={()=>switchSide('after')}>После · {r.after.length}</button>
      </div>}
      {(list.length>1||(!s&&list.length>0))&&<select aria-label="Функция" value={choice} onChange={e=>setChoice(+e.target.value)}>
        {!s&&<option value={-1} disabled>Выберите другую функцию</option>}
        {list.map((q,i)=><option key={i} value={i}>{q.flow.name} · {q.path}</option>)}
      </select>}
      {r.base&&s&&<label><input type="checkbox" checked={full} onChange={e=>setFull(e.target.checked)}/>Все шаги</label>}
    </div>
    {!s?<p className="read-empty">В этой версии нет функции с таким же именем на сопоставленном пути. Вернитесь к другой версии или выберите функцию из списка.</p>:<>
      <header><div><h2>{s.flow.name}</h2>
        {r.base&&missing&&<p>Во второй версии нет функции с тем же именем на сопоставленном пути.</p>}
      </div>
      <button className="read-link" title={s.path} onClick={()=>pick({side,s,line:s.flow.start,end:s.flow.start})}><CodeXml/>{sourceLabel(s,s.flow.start)}</button></header>
      {s.flow.guards?.map((g,i)=><code className="read-guard" key={i}>{g}</code>)}
      <Trace key={side+choice+full} steps={s.flow.steps} changed={s.changed} all={full||!s.changed.length} open={t=>pick({side,s,line:t.start,end:t.end})}/>
      <p className="read-caption">Синий штрих отмечает изменённые строки. Нажмите на шаг, чтобы открыть Rust. Вложенность отражает структуру выражения. Выполнение тела замыкания зависит от вызывающего кода.</p>
    </>}
  </div>
}

function Evidence({title,body,close}:{title:string,body:string,close:()=>void}){
  const ref=useRef<HTMLDialogElement>(null)
  useEffect(()=>{const el=ref.current!;el.showModal();return ()=>el.close()},[])
  return <dialog className="wide" ref={ref} aria-label={title} onCancel={close} onClick={e=>{if(e.target===ref.current)close()}}>
    <div className="dialog-box"><header><h2>{title}</h2><Icon label="Закрыть" action={close}><X/></Icon></header>
    <div className="read-evidence"><pre>{body}</pre></div></div>
  </dialog>
}

function Observed({r,pick}:{r:Reading,pick:Pick}){
  const t=r.observations!
  const [row,setRow]=useState<number>()
  return <div className="read-observed">
    <div className="read-table"><table>
      <thead><tr>{t.columns.map((s,i)=><th scope="col" key={i}>{s}</th>)}</tr></thead>
      <tbody>{t.rows.map((row,i)=><tr key={i}>{row.map((v,j)=>j?<td key={j} className={j===2&&row.length===3&&v!==row[1]?'different':''}>{v}</td>:<th scope="row" key={j}>{t.details?.[i]?<button className="read-link" onClick={()=>setRow(i)}>{v}<ChevronRight size={15}/></button>:v}</th>)}</tr>)}</tbody>
    </table></div>
    <p className="read-caption">{!r.study&&(t.base?'Внешние данные, указанные версии совпали. ':'Внешние данные без привязки к версиям. ')}{t.scope}</p>
    {row!==undefined&&t.details&&<Evidence title={t.rows[row][0]} body={t.details[row]} close={()=>setRow(undefined)}/>}

    {r.study&&<><h2>Как устроено изменение</h2>
      <ol className="read-steps">{r.study.steps.map((a,i)=>{
        const s=r.after[a.section]
        return <li key={i}><button onClick={()=>pick({s,side:'after',line:a.line,end:a.line})}>
          <span>{i+1}</span>
          <div><strong>{a.title}</strong><p>{a.body}</p></div>
          <small>{sourceLabel(s,a.line)} <ChevronRight size={14}/></small>
        </button></li>
      })}</ol></>}
  </div>
}

function Coverage({r}:{r:Reading}){
  function ranges(side:Focus['side'],path:string,items:Span[]){
    return items.map(({start,end},i)=>{
      const link=sourceURL(r,side,path,start,end)
      const value=start===end?start:start+'–'+end
      return <span key={i}>{i>0&&', '}{link?<a href={link} className="read-link" target="_blank" rel="noreferrer">{value}</a>:value}</span>
    })
  }
  const [query,setQuery]=useState('')
  const [limit,setLimit]=useState(40)
  const term=query.trim().toLowerCase()
  const files=r.files?.filter(f=>!term||[f.before_path,f.path,...f.sections].some(s=>s?.toLowerCase().includes(term)))||[]
  return <div className="read-cov">
    <h2>{r.files?'Файлы сравнения':'Выбранные функции'}</h2>
    {r.files?<>{r.files.length===0&&<p>Между указанными версиями нет изменённых файлов.</p>}
      {r.files.length>12&&<div className="read-query">
        <input type="search" aria-label="Поиск по файлам" placeholder="Путь или функция" value={query} onChange={e=>{setQuery(e.target.value);setLimit(40)}}/>
        <small>Найдено · {files.length} из {r.files.length}</small>
      </div>}
      {files.slice(0,limit).map((f,i)=><section key={i}><code>{f.before_path&&f.after_path&&f.before_path!==f.after_path?f.before_path+' → ':''}{f.path}</code>
        {(['before','after'] as const).map(side=>{
          const path=side==='before'?f.before_path:f.after_path
          const link=path&&sourceURL(r,side,path)
          return link&&<a key={side} className="read-link read-version" href={link} target="_blank" rel="noreferrer">{side==='before'?'До':'После'}<ArrowUpRight size={13}/></a>
        })}
        {f.text_change&&<p>{syntaxNote[f.text_change]}</p>}
        {f.discussed&&<p>Путь из комментария</p>}
        {f.in_full_diff===false&&<p>Вне итогового списка файлов. Возможна отмена правки или смена базы.</p>}
        {f.sections.length>0&&<p>{f.sections.join(', ')}</p>}
        {f.note&&<p className="issue">{f.note}</p>}
        {f.uncovered_before.length>0&&<p className="issue">Вне функций до изменения · {ranges('before',f.before_path||f.path,f.uncovered_before)}</p>}
        {f.uncovered_after.length>0&&<p className="issue">Вне функций после изменения · {ranges('after',f.after_path||f.path,f.uncovered_after)}</p>}
      </section>)}
      {files.length>limit&&<button className="read-link" onClick={()=>setLimit(limit+40)}>Ещё файлы · осталось {files.length-limit}</button>}
      {r.full_changes&&<details><summary>Все файлы от {rev(r.base)} до {rev(r.head)} · {r.full_changes.length}</summary>
        {r.full_changes.map((x,i)=><p key={i}><code>{x.status} {x.path}</code></p>)}</details>}
    </>:([['До',r.before],['После',r.after]] as const).map(([name,sections])=>sections.length>0&&<section key={name}><h3>{name}</h3>
      {sections.map((s,i)=><p key={i}><code>{s.path}:{s.flow.start}–{s.flow.end} · {s.flow.name}</code></p>)}</section>)}
    {r.study&&!r.study.original&&<p>Здесь показан выделенный фрагмент с адаптером. Номера строк относятся к локальному фрагменту.</p>}
    <p>Схема построена по синтаксису Rust. Она не доказывает эквивалентность реализации и спецификации. Макросы, содержимое вызовов, планирование и внешнее состояние требуют отдельной проверки.</p>
    {r.observations&&<p>Таблица передана отдельно{r.study?' вместе с пояснениями к эксперименту':''}. Результаты относятся только к описанным условиям. Интерпретацию изменения оценивает человек.</p>}
  </div>
}

function replayCommand(replay:Replay){
  const pkg = replay.package
  if(!/^[A-Za-z0-9_-]+$/.test(pkg))return 'Select the package in the workspace manifest.'
  return [
    'root=$(pwd)',
    'client=$(mktemp -d)',
    'cargo init --bin --name replay_client --edition 2021 "$client"',
    'manifest=$(cargo metadata --format-version 1 --no-deps | jq -r \'.packages[] | select(.name=="'+pkg+'") | .manifest_path\')',
    'cargo add --manifest-path "$client/Cargo.toml" --path "$(dirname "$manifest")"',
    '# Paste the program above into "$client/src/main.rs"',
    'cargo run --quiet --manifest-path "$client/Cargo.toml"'
  ].join('\n')
}

function ReplayReport({r,inspect}:{r:Reading,inspect:()=>void}){
  const replay=r.replay!
  const witness=replay.witness
  const pr=ext(r.pr)
  const repo=pr?.split('/').slice(3,5).join('/')
  function link(out:ReplayOutcome,side:Focus['side']){
    return sourceURL({...r,base:replay.base,head:replay.head},side,out.path,out.line)
  }
  return <div className="replay-page">
    <header className="replay-header"><Brand/>{pr&&<a href={pr} target="_blank" rel="noreferrer">{repo} · PR #{pr.split('/').pop()} <ArrowUpRight size={14}/></a>}</header>
    <main className="replay-main">
      <div className="replay-eyebrow">Public behavior comparison</div>
      <h1>{r.title}</h1>
      {witness?<>
        <p className="replay-intro">The same public call produced different results in the two revisions. Source links show where the call ran.</p>
        <section aria-label="Observed results" className="replay-diagram">
          <div className="replay-call"><small>Input · Rust</small><code>{witness.call}</code></div>
          <div className="replay-connect" aria-hidden="true"><i/><i/></div>
          <div className="replay-results">{([['Before',witness.before,replay.base,'before'],['After',witness.after,replay.head,'after']] as const).map(([label,out,sha,side])=>{
            const href=link(out,side)
            return <section key={side} className="replay-result">
              <header><strong>{label}</strong><code>{sha.slice(0,8)}</code></header>
              <small>{out.kind==='panic'?'Panicked':'Returned'}</small>
              <pre>{out.value}</pre>
              {href&&<a href={href} target="_blank" rel="noreferrer">Executed · {out.symbol} · {out.path.split('/').pop()}:{out.line} <ArrowUpRight size={13}/></a>}
            </section>
          })}</div>
        </section>
        {witness.control&&<p className="replay-control">Unchanged example · <code>{witness.control.call}</code> → <code>{witness.control.value}</code></p>}
        <details className="replay-details"><summary>Rust program</summary><pre>{witness.program}</pre>
          <p>Run from the workspace root of each listed revision using jq and the recorded Rust toolchain. Use a fresh directory for each run and trusted sources only.</p>
          <pre>{replayCommand(replay)}</pre></details>
      </>:<p className="replay-open">No distinguishing result confirmed. {replay.reason||'The search remains open.'}</p>}
      <p className="replay-scope">{witness?'Each public call was run twice per revision. These observations cover the recorded inputs and build conditions only. They do not establish general correctness.':'The search did not confirm a distinguishing public call under the recorded build conditions.'}</p>
      <details className="replay-details"><summary>Build and search details</summary>
        <p>{replay.package} · {replay.toolchain} · {replay.target}</p><p>{replay.tried} candidates tried</p>
        {replay.notes.map((n,i)=><p key={i}>{n}</p>)}
      </details>
      <button className="replay-inspect" onClick={inspect}>Inspect changes <ArrowUpRight size={14}/></button>
    </main>
  </div>
}

function Report({r,back}:{r:Reading,back?:()=>void}){
  const branches=r.before.length+r.after.length>0
  const compare=!!r.base&&(branches||r.files?.some(f=>f.text_change))
  const [tab,setTab]=useState(r.observations?'observed':compare?'changes':!r.after.length&&!r.before.length?'coverage':'paths')
  const [initial,setInitial]=useState<{side:Focus['side'],index:number}>()
  const inspect=(side:Focus['side'],index:number)=>{setInitial({side,index});setTab('paths');document.querySelector('.reader nav')?.scrollIntoView({block:'nearest'})}
  const [focus,setFocus]=useState<Focus>()
  const count=r.files?.filter(gaps).length||0
  const before=r.since||r.base
  const discussion=ext(r.study?.discussion||(r.pr&&r.review_event?r.pr+'#'+r.review_event:r.pr))
  const origin=r.study?r.study.repo+' #'+r.study.pr:discussion?.slice(19).split('#')[0].replace('/pull/',' #')
  return <main>
    {back&&<button className="replay-inspect" onClick={back}>← Public comparison</button>}
    <div className="read-meta">
      {discussion&&<a className="read-link" target="_blank" rel="noreferrer" href={discussion}><GitPullRequest/>{origin}<ArrowUpRight/></a>}
      {r.since&&<b>После прошлого просмотра</b>}
      <code title={[before,r.head].filter(Boolean).join(' → ')}>{before?rev(before)+' → ':''}{rev(r.head)}</code>
    </div>
    <h1>{r.title}</h1>
    {r.since&&r.files?.length===1&&<p className="read-current">После просмотра изменён один файл · <code>{r.files[0].path}</code></p>}
    {r.context&&<p className="read-intro">{r.context}</p>}
    {r.scope?.includes('. ')&&<p className={r.scope.includes('Внимание')?'issue':'read-which'}>{r.scope}</p>}
    <nav aria-label="Разделы обзора">
      {r.observations&&<button aria-pressed={tab==='observed'} onClick={()=>setTab('observed')}>Наблюдения</button>}
      {compare&&<button aria-pressed={tab==='changes'} onClick={()=>setTab('changes')}>Изменения</button>}
      {branches&&<button aria-pressed={tab==='paths'} onClick={()=>setTab('paths')}>Ветви</button>}
      <button aria-pressed={tab==='coverage'} onClick={()=>setTab('coverage')}>Охват{count>0&&<span className="issue">Пробелы в файлах · {count}</span>}</button>
    </nav>
    {tab==='observed'&&<Observed r={r} pick={setFocus}/>}
    {tab==='changes'&&<Comparison r={r} pick={setFocus} inspect={inspect}/>}
    {tab==='paths'&&<Paths r={r} pick={setFocus} initial={initial}/>}
    {tab==='coverage'&&<Coverage r={r}/>}
    <footer>{r.study?'Разбор эксперимента · Выбранные фрагменты':'Карта по синтаксису Rust'} · Соответствие спецификации не установлено</footer>
    {focus&&<Rust focus={focus} r={r} close={()=>setFocus(undefined)}/>}
  </main>
}

export default function Reader({data}:{data:Reading|Reading[]}){
  const items=Array.isArray(data)?data:[data]
  const [key,setKey]=useState(location.hash.slice(1))
  const r=items.find(x=>x.study?.slug===key)||items[0]
  const outer=useRef<HTMLDivElement>(null)
  const [inspect,setInspect]=useState(false)
  useEffect(()=>setInspect(false),[r])
  useEffect(()=>{
    const change=()=>setKey(location.hash.slice(1))
    window.addEventListener('hashchange',change)
    return ()=>window.removeEventListener('hashchange',change)
  },[])
  useEffect(()=>{document.title=r.title+' · CircuitPR';outer.current?.scrollTo(0,0)},[r])
  if(r.replay&&!inspect)return <ReplayReport r={r} inspect={()=>setInspect(true)}/>
  return <div className="app reader" ref={outer}>
    <header><Brand/>{items.length>1?<label><select aria-label="Выбрать PR" value={r.study?.slug} onChange={e=>{location.hash=e.target.value}}>
      {items.map((item,i)=><option key={i} value={item.study?.slug}>{item.study?.repo.split('/').pop()} #{item.study?.pr} · {item.title}</option>)}
    </select><ChevronDown size={16}/></label>:<span>Обзор изменений</span>}</header>
    <Report key={key} r={r} back={r.replay?()=>setInspect(false):undefined}/>
  </div>
}
