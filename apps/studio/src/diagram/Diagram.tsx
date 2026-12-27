import {useState,useLayoutEffect,useRef,useEffect,type PointerEvent as PEvent,type WheelEvent} from 'react'
import {ChevronRight,CodeXml,Expand,GripHorizontal,Minus,Plus,Redo2,Undo2,ZoomIn} from 'lucide-react'
import {boot,exprText,manual,special,title,known,checkNames,getNode,equal,type Node,type Rule,type Expr,getRule} from '../data'
import {route,type Wire,type Block} from './graph'
import {BlockIcon,Empty,Icon,StatusMark} from '../ui'
import {useDesk} from '../studio'

function rowText(n:Node){
  if(!known(n))return 'Поведение не описано'
  if(n.kind==='protocol')return String((n.behavior?.states as string[])?.length??0)+' состояния · step'
  if(n.kind==='reduction')return 'Σ (x & '+n.behavior?.mask+') · ×'+n.behavior?.chunk
  if(n.kind==='glob')return 'Шаблоны и приоритеты'
  return n.results?.map(x=>x.ref).join(' , ')||'Результат'
}

function Card({block,start}:{block:Block,start:(e:PEvent)=>void}){
  const d=useDesk()
  const {n,rules}=block,sel=n.id===d.n?.id
  const remaining=(n.bindings||[]).filter(b=>!b.op.startsWith('call:')&&!b.op.startsWith('field:')).length-rules.length
  const check=d.checks.find(c=>c.node===n.id),loading=d.job?.current===n.id
  const base=getNode(d.v.schema,n.id),changed=!equal(n,base)
  const selectRule=(b:Rule)=>{
    const opening=d.selection.id!==n.id||b.id!==d.rule?.id||!d.openRight
    d.choose(n.id,b.id,[],opening?'rules':d.tab==='source'?'rules':'source')
  }
  return <article className={`node-card ${sel?'selected':''} ${manual(n)?'manual':''} ${!known(n)?'opaque':''} ${changed?'changed':''}`}
    style={{left:block.x,top:block.y,width:block.w,height:block.h}} data-node={n.id} onPointerDown={start}
    onClick={e=>{if(!(e.target as HTMLElement).closest('button'))d.choose(n.id,rules[0]?.id||'',[],'rules')}}
    onDoubleClick={()=>d.choose(n.id,rules[0]?.id||'',[],'source')}>
    <div className="node-heading">
      <BlockIcon n={n} root={n.id===d.s.entry}/>
      <button className="node-name" onClick={()=>d.choose(n.id,rules[0]?.id||'',[],'rules')}><b>{title(n)}</b><code>{n.id}</code></button>
      {remaining>0&&<button className="more-rules" aria-label={'Ещё правил · '+remaining} onClick={()=>d.choose(n.id,'',[],'rules')}>+{remaining}</button>}
      {changed&&<span className="dirty-dot" title="Изменено"/>}
      <button className="node-code" title={'Открыть код '+n.id} aria-label={'Открыть код '+n.id} onClick={()=>d.choose(n.id,rules[0]?.id||'',[],'source')}><CodeXml size={15}/></button>
      <button className="node-status" title={check?checkNames[check.status]:'Проверка'} onClick={()=>d.choose(n.id,'',[],'proof')}><StatusMark loading={loading} state={check?.status}/></button>
    </div>
    <div className="card-rules">
      {rules.length?rules.map(b=><button key={b.id} data-rule={b.id} className={`rule-row ${sel&&d.rule?.id===b.id?'current':''} ${!equal(b,base&&getRule(base,b.id))?'different':''}`} onClick={()=>selectRule(b)}>
          <span>{b.id}</span><i>=</i><code>{exprText(b as Expr)}</code>
        </button>):<div className="identity">{manual(n)?<><span className="manual-mark"><GripHorizontal size={14}/> Вручную</span><span>{rowText(n)}</span></>:<span>{rowText(n)}</span>}</div>}
    </div>
    <footer>
      <span className="pins in">{n.inputs.slice(0,3).map((p,i)=><button key={p.id} title={p.id+' · '+p.type} onClick={()=>d.choose(n.id,'@'+i,[],'source')}>{p.id}</button>)}{n.inputs.length>3&&<small>+{n.inputs.length-3}</small>}</span>
      <ChevronRight size={13}/>
      <span className="pins out">{n.outputs?.slice(0,3).map(p=><button key={p.id} title={p.id+' · '+p.type} onClick={()=>d.choose(n.id,n.results?.[n.outputs!.indexOf(p)]?.ref||'',[],'source')}>{p.id}</button>)}{(n.outputs?.length||0)>3&&<small>+{n.outputs!.length-3}</small>}</span>
    </footer>
  </article>
}

type Camera={x:number,y:number,k:number}
type Drag={x:number,y:number,base:Camera,block?:Block,moved:boolean}
function clamp(k:number){return Math.max(.23,Math.min(1.7,k))}
export default function Diagram(){
  const d=useDesk()
  const ref=useRef<HTMLDivElement>(null)
  const [view,setView]=useState<Camera>({x:0,y:0,k:1})
  const drag=useRef<Drag|null>(null)
  const [pos,setPos]=useState<{x:number,y:number,id:string}>()
  const wasDrag=useRef(false)
  const [hover,setHover]=useState<Wire>()
  const [compact,setCompact]=useState(false)
  const blocks=compact?d.layout.blocks.map((b,i)=>({...b,x:0,y:i*179,h:129,rules:b.rules.slice(0,1)})):d.layout.blocks
  const current=blocks.map(b=>b.n.id===pos?.id?{...b,x:pos.x,y:pos.y}:b)
  function fit(){
    const el=ref.current
    if(!el||!blocks.length)return
    const l=Math.min(...blocks.map(b=>b.x)),r=Math.max(...blocks.map(b=>b.x+b.w))
    const t=Math.min(...blocks.map(b=>b.y)),bottom=Math.max(...blocks.map(b=>b.y+b.h))
    const min=compact?.79:.52
    const k=clamp(Math.max(min,Math.min((el.clientWidth-(compact?68:52))/(r-l),(el.clientHeight-(compact?74:94))/(bottom-t),1.15)))
    setView({x:Math.round((el.clientWidth-(r+l)*k)/2),y:Math.max(14-t*k,Math.round((el.clientHeight-(bottom+t)*k)/2)-(compact?24:12)),k})
  }
  useLayoutEffect(()=>{
    fit()
    const ro=new ResizeObserver(()=>{setCompact((ref.current?.clientWidth||0)<560);fit()})
    if(ref.current)ro.observe(ref.current)
    return ()=>ro.disconnect()
  },[d.fit,d.s.nodes.length,d.project,compact])
  useEffect(()=>{
    if(!d.focus)return
    const b=current.find(b=>b.n.id===d.focus),el=ref.current
    if(el&&b&&(b.x*view.k+view.x<0||b.y*view.k+view.y<0||(b.x+b.w)*view.k+view.x>el.clientWidth||(b.y+b.h)*view.k+view.y>el.clientHeight)){
      setView({x:el.clientWidth/2-(b.x+b.w/2),y:el.clientHeight/2-(b.y+b.h/2),k:1})
    }
    d.setFocus('')
  },[d.focus])
  function zoom(f:number,x=ref.current!.clientWidth/2,y=ref.current!.clientHeight/2){
    setView(v=>{const k=clamp(v.k*f);return {k,x:x+(v.x-x)*k/v.k,y:y+(v.y-y)*k/v.k}})
  }
  function wheel(e:WheelEvent){
    const rect=ref.current!.getBoundingClientRect()
    if(e.ctrlKey||e.metaKey||Math.abs(e.deltaY)>=50&&Math.abs(e.deltaX)<1)zoom(Math.exp(-e.deltaY*.002),e.clientX-rect.x,e.clientY-rect.y)
    else setView(v=>({...v,x:v.x-e.deltaX,y:v.y-e.deltaY}))
  }
  function start(e:PEvent,b?:Block){
    if(e.button!==0&&e.button!==1)return
    const el=e.target as HTMLElement
    if(el.closest('button,input,select,.zoom-tools,.wire-label')||(!b&&el.closest('.node-card')))return
    e.stopPropagation()
    if(boot.readOnly&&b&&!compact)return
    if(compact)b=undefined
    drag.current={x:e.clientX,y:e.clientY,base:view,block:b,moved:false}
    wasDrag.current=false
  }
  function move(e:PEvent){
    const info=drag.current
    if(!info)return
    const x=e.clientX-info.x,y=e.clientY-info.y
    if(!info.moved&&Math.abs(x)+Math.abs(y)<4)return
    if(!info.moved)ref.current!.setPointerCapture(e.pointerId)
    info.moved=true
    if(info.block){setPos({id:info.block.n.id,x:Math.round(info.block.x+x/view.k),y:Math.round(info.block.y+y/view.k)})}
    else setView({...info.base,x:info.base.x+x,y:info.base.y+y})
  }
  function end(e:PEvent){
    if(pos)d.mutate(pos.id,m=>{m.position=[pos.x,pos.y]})
    if(drag.current?.moved){wasDrag.current=true;ref.current?.releasePointerCapture(e.pointerId)}
    drag.current=null;setPos(undefined)
  }
  const wires=d.layout.wires.flatMap((w,i,all)=>{
    const a=current.find(b=>b.n.id===w.from),b=current.find(b=>b.n.id===w.to)
    if(!a||!b)return []
    const same=all.filter(x=>x.from===w.from&&x.to===w.to)
    const points=route(a,b,same.indexOf(w),same.length)
    if(compact&&Math.abs(a.y-b.y)>200){
      const sign=Math.abs(a.y-b.y)>390?-1:1
      const x=sign===-1?0:a.w,y=a.y+76,u=b.y+76
      const lane=x+sign*23
      Object.assign(points,{sx:x,ex:x,sy:y,ey:u,mx:lane,my:(y+u)/2,path:'M'+x+','+y+' H'+lane+' V'+u+' H'+x})
    }
    return [{w,i,points,active:w===hover||w.from===d.n?.id||w.to===d.n?.id}]
  })
  return <section className="diagram">
    <div className="canvas-toolbar">
      <div className="breadcrumbs"><span>{d.v.project==='workspace'?(d.project||'Проект'):d.v.project}</span><ChevronRight size={14}/><code>{d.s.entry||'Новая схема'}</code></div>
      <div className="actions">
        {!boot.readOnly&&<><Icon label="Отменить · ⌘Z" disabled={!d.history.past.length&&!d.undoId} action={d.undo}><Undo2/></Icon>
        <Icon label="Повторить · ⇧⌘Z" disabled={!d.history.future.length} action={d.redo}><Redo2/></Icon><i className="separator"/>
        <button className="quiet" onClick={()=>d.openAdd()}><Plus/> Блок</button></>}
      </div>
    </div>
    <div className={'canvas '+(compact?'compact':'')} ref={ref} onPointerDown={e=>start(e)} onPointerMove={move} onPointerUp={end}
      onClickCapture={e=>{if(wasDrag.current){e.stopPropagation();wasDrag.current=false}}} onPointerCancel={()=>{drag.current=null;setPos(undefined)}}
      onWheel={wheel} style={{backgroundPosition:`${view.x}px ${view.y}px`,backgroundSize:`${24*view.k}px ${24*view.k}px`}}>
      {!current.length?<Empty title="Новая схема" desc="Начните с входов и формулы. Проект Rust появится после просмотра и применения патча.">
        {!boot.readOnly&&<button className="primary" onClick={()=>d.openAdd()}><Plus/> Создать первый блок</button>}</Empty>:
      <div className="scene" style={{left:view.x/view.k,top:view.y/view.k,zoom:view.k}}>
        <svg className="cables" width="1" height="1" aria-hidden="true">
          {wires.map(({w,i,points:p,active})=><g key={i} className={`wire ${active?'lit':''} ${w===hover?'over':''}`}>
            <path className="underlay" d={p.path}/><path className="wire-line" d={p.path}/>
            <path className="hit-line" d={p.path} onClick={()=>d.openWire(w)} onPointerEnter={()=>setHover(w)} onPointerLeave={()=>setHover(undefined)}/>
          </g>)}
        </svg>
        {current.map(b=><Card key={b.n.id} block={b} start={e=>start(e,b)}/>)}
        {wires.map(({w,i,points:p,active})=><div className={`connection ${active?'lit':''}`} key={i}>
          <i className="pin" style={{left:p.sx,top:p.sy}}/><i className="pin end" style={{left:p.ex,top:p.ey}}/>
          <button className={'wire-label '+(compact&&Math.abs(p.ey-p.sy)>200?'side-wire':'')} style={{left:p.mx,top:p.my}} title={`${w.from} → ${w.to} · ${w.type}`}
            aria-label={`Связь ${w.signal} в ${w.to}`} onMouseEnter={()=>setHover(w)} onMouseLeave={()=>setHover(undefined)}
            onClick={()=>d.openWire(w)}><span>{w.signal}</span>{w.editable&&!boot.readOnly&&<Plus size={12}/>}</button>
        </div>)}
      </div>}
      {!!current.length&&<div className="zoom-tools">
        <Icon label="Уменьшить" action={()=>zoom(.83)}><Minus/></Icon><button className="zoom-percent" title="Масштаб 100%" onClick={()=>zoom(1/view.k)}>{Math.round(view.k*100)}%</button><Icon label="Увеличить" action={()=>zoom(1.2)}><ZoomIn/></Icon>
        <i className="separator"/><Icon label="Вписать схему · F" action={fit}><Expand/></Icon>
      </div>}
      {d.n&&!known(d.n)&&<div className="canvas-hint risk">У блока нет правила</div>}
      {d.n&&special(d.n)&&<div className="canvas-hint">{d.n.kind==='protocol'?'Переходы':d.n.kind==='reduction'?'Индукция':'Сравнение путей'}</div>}
    </div>
  </section>
}
