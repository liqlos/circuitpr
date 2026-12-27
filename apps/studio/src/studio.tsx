import {useState,useMemo,useEffect,useCallback,useRef,createContext,useContext} from 'react'
import {boot,copyDraft,query,request,getNode,getRule,locate,equal,type View,type Draft,type Rule,type Formulas,type Task,type Report,type Review,type Version,type Diagnostic,type Preview,type Probe,type Scenario,type Side,type Schema,type Span} from './data'
import {graph,type Wire} from './diagram/graph'

export type Modal='add'|'wire'|'help'|'palette'|'preview'|'confirmUndo'|'raw'|'attach'|'inspectSource'|'newReview'|'editRule'|'discard'|'saveChange'|'changeImplementation'|'remove'
export type Page='diagram'|'links'|'review'|'checks'|'cases'
export type Tab='rules'|'source'|'test'|'proof'
const delay=(ms:number)=>new Promise(resolve=>setTimeout(resolve,ms))
type Offer={id:string,preview:Preview,probes:Probe[],requestCase?:Scenario,budget?:number}
const receiving='Сверяю предложение'
const fresh=(s:Schema):Draft=>({schema:s,manual:{},adopt:[]})
const msg=(err:unknown)=>err instanceof Error?err.message:String(err)
const blank:View={project:'',stored:false,revision:'',schema:{format:6,entry:'',nodes:[]},code:{format:6,entry:'',nodes:[]},sources:{},symbols:[],locations:[],expressions:[],diagnostics:[],validation:[],uncovered:[],choices:[]}

export function useStudio(){
  const [project,setProject]=useState(boot.demo?query.get('demo')||'payouts':'')
  const [entry,setEntry]=useState(boot.entry||'')
  const [version,setVersion]=useState<Version>()
  const [formulas,setFormulas]=useState<Formulas>({})
  const [history,setHistory]=useState<{past:Draft[],now:Draft,future:Draft[]}>({past:[],now:fresh(blank.schema),future:[]})
  const draft=history.now,s=draft.schema,v=version?.view??blank
  const [selection,setSelection]=useState({id:'',binding:'',path:[] as number[]})
  const n=getNode(s,selection.id)||s.nodes[0]
  const rule=n&&getRule(n,selection.binding)
  const [page,setPage]=useState<Page>(boot.review?'review':'diagram')
  const [tab,setTab]=useState<Tab>('rules')
  const [modal,setModal]=useState<Modal>()
  const [validation,setValidation]=useState<Diagnostic[]>([])
  const [report,setReport]=useState<Report>()
  const [job,setJob]=useState<Task>()
  const [review,setReview]=useState<Review>()
  const [proposal,setProposal]=useState<{id:string,preview:Preview}>()
  const [incoming,setIncoming]=useState<Offer>()
  const live=incoming&&incoming.preview.schema===s?incoming:undefined
  const [nextOffer,setNext]=useState('')
  const seen=useRef('')
  const activePatch=useRef('')
  const currentDraft=useRef(draft)
  currentDraft.current=draft
  const [wire,setWire]=useState<Wire>()
  const [side,setSide]=useState<Side>('schema')
  const [base,setBase]=useState('HEAD')
  const [search,setSearch]=useState('')
  const [source,setSource]=useState<{span:Span,text:string}>()
  const [openLeft,setLeft]=useState(false)
  const [openRight,setRight]=useState(false)
  const [budget,setBudget]=useState(boot.budgetMs??15000)
  const [busy,setBusy]=useState('')
  const [error,setError]=useState('')
  const [toast,setToast]=useState('')
  const [stale,setStale]=useState(false)
  const [undoId,setUndoId]=useState<string>()
  const [focus,setFocus]=useState('')
  const pending=useRef<()=>void>(()=>{})
  const [fit,setFit]=useState(0)
  const [stopped,setStopped]=useState(false)
  const generation=useRef(0)
  const loadSeq=useRef(0)
  const dirty=useMemo(()=>!equal(draft.schema,v.schema)||Object.keys(draft.manual).length>0||draft.adopt.length>0,[draft,v.schema])
  const layout=useMemo(()=>graph(s),[s])
  const api=useCallback(<T,>(action:string,data:object={})=>request<T>(action,{project,entry,revision:v.revision,budget_ms:budget,...data}),[project,entry,v.revision,budget])
  const fail=useCallback((e:unknown)=>{const m=msg(e);setError(m);if(m.includes('на диске')||m.includes('после просмотра'))setStale(true)},[])
  function choose(id:string,binding='',path:number[]=[],panel?:Tab,reveal=true){
    setSelection({id,binding,path})
    if(reveal)setRight(true)
    if(panel)setTab(panel)
    if(window.innerWidth<1230)setLeft(false)
  }
  function jump(id:string,binding='',panel?:Tab){
    setPage(page==='links'||!getNode(s,id)?'links':'diagram');choose(id,binding,[],panel||'rules');setFocus(id)
  }
  function close(){setModal(undefined);setError('')}
  function guard(action:()=>void){
    if(!dirty){action();return}
    pending.current=action;setModal('discard')
  }
  function invalidate(){
    generation.current++;setReport(undefined);setProposal(undefined);setJob(undefined);setStopped(false)
  }
  function restore(r:Version,resetView:boolean){
    invalidate();setVersion(r);setUndoId(r.undo);setFormulas(r.formulas);setIncoming(undefined)
    setNext(r.offer&&r.offer!==seen.current?r.offer:'')
    setHistory({past:[],now:fresh(r.view.schema),future:[]});setValidation(r.view.validation)
    setStale(false);setReview(boot.review?{...boot.review,after:boot.report!,view:r.view}:undefined);setError('')
    if(resetView){
      const loc=locate(r.view,query.get('file')||'',Number(query.get('line')))
      const requested=query.get('node')||loc.node||''
      const first=getNode(r.view.schema,requested)||r.view.schema.nodes.find(n=>n.bindings?.some(b=>b.op==='ge'||b.op==='gt'))||graph(r.view.schema).blocks[0]?.n
      setSelection({id:first?.id||'',binding:loc.binding||first?.bindings?.[0]?.id||'',path:loc.path||[]})
      setTab(loc.node?'source':'rules')
      setRight(!!requested)
      setLeft(false)
      setPage(boot.review?'review':'diagram')
      setFit(i=>i+1)
    }
    if(boot.report)setReport(boot.report)
  }
  async function load(resetView=true){
    const seq=++loadSeq.current
    try{
      const r=boot.view?{view:boot.view,formulas:boot.formulas||{}}:await request<Version>('view',{project,entry})
      if(loadSeq.current!==seq)return
      restore(r,resetView)
    }catch(e){if(loadSeq.current===seq)fail(e)}
  }
  useEffect(()=>{void load()},[project,entry])
  useEffect(()=>{
    if(!toast)return
    const timer=setTimeout(()=>setToast(''),3600)
    return ()=>clearTimeout(timer)
  },[toast])
  useEffect(()=>{
    if(boot.offline||!version||stale)return
    let valid=true
    const check=()=>{if(document.visibilityState==='visible')api<{revision:string,offer?:string}>('revision',{revision:''}).then(x=>{
      if(!valid)return
      if(x.revision!==v.revision){setStale(true);invalidate();return}
      setNext(x.offer&&x.offer!==seen.current?x.offer:'')
    }).catch(e=>{if(valid)fail(e)})}
    const t=setInterval(check,6000)
    window.addEventListener('focus',check)
    return ()=>{valid=false;clearInterval(t);window.removeEventListener('focus',check)}
  },[version,stale,api,v.revision])
  async function receive(id:string){
    if(!id||busy||stale)return
    const seq=loadSeq.current
    setBusy(receiving);setError('');seen.current=id;setNext('')
    try{
      const offer=await api<Offer>('incoming',{id,budget_ms:budget})
      if(seq!==loadSeq.current)return
      if(draft!==currentDraft.current){seen.current='';setNext(id);return}
      activePatch.current=offer.id
      const p=offer.preview
      if(!p.changed.length&&!p.conflicts.length&&!p.ambiguities.length){setToast('Предложение совпадает с проектом');return}
      invalidate()
      setIncoming({...offer,budget});setReport(p.after);setSide('schema')
      setHistory({past:[...history.past,draft],now:{...fresh(p.schema),offer:id},future:[]})
      setRight(false);setPage('diagram')
      if(p.conflicts.length||p.ambiguities.length){setProposal(offer);setModal('preview')}
    }catch(e){fail(e)}finally{setBusy('')}
  }
  useEffect(()=>{
    if(version&&nextOffer&&!dirty&&!busy&&!modal&&!stale)void receive(nextOffer)
  },[version,nextOffer,dirty,busy,modal,stale])
  useEffect(()=>{
    if(!dirty)return
    const prevent=(e:BeforeUnloadEvent)=>{e.preventDefault();e.returnValue=true}
    window.addEventListener('beforeunload',prevent)
    return ()=>window.removeEventListener('beforeunload',prevent)
  },[dirty])
  useEffect(()=>{
    if(!version||!dirty||boot.offline||stale)return
    let valid=true
    const timer=setTimeout(()=>api<{validation:Diagnostic[],formulas:Formulas}>('validate',{schema:s}).then(r=>{if(valid){setValidation(r.validation);setFormulas(r.formulas)}}).catch(e=>{if(valid)fail(e)}),130)
    return ()=>{valid=false;clearTimeout(timer)}
  },[version,draft,api,dirty,stale,s,fail])
  async function verify(force=false){
    if(boot.offline||stale||!s.nodes.length)return
    if(live){await preview('schema');return}
    const seq=++generation.current
    setStopped(false);setError('')
    setJob({id:'',current:n?.id||'',complete:false,checks:[]})
    try{
      const prior=new Map(v.schema.nodes.map(x=>[x.id,x]))
      const priority=s.nodes.filter(x=>!equal(x,prior.get(x.id))).map(x=>x.id)
      if(force&&n)priority.unshift(n.id)
      const task=await api<{id:string}>('verify',{schema:s,budget_ms:budget,priority})
      while(seq===generation.current){
        const next=await api<Task>('poll',{id:task.id})
        if(seq!==generation.current)return
        if(next.error)throw Error(next.error)
        if(next.complete){
          setJob(undefined);setReport(next.report);setStopped(!!next.report?.stopped)
          if(force)setToast(next.report?.stopped?'Проверка остановлена':'Проверка завершена')
          return
        }
        setJob(next);await delay(100)
      }
    }catch(e){if(seq===generation.current){setJob(undefined);fail(e)}}
  }
  async function stop(){
    if(!job?.id)return
    try{await api('stop',{id:job.id})}catch(e){fail(e)}
  }
  const awaitingOffer=!dirty&&(!!nextOffer||busy===receiving)
  useEffect(()=>{
    if(boot.offline||!version||stale||!s.nodes.length||awaitingOffer)return
    if(!dirty){setValidation(v.validation);setFormulas(version.formulas)}
    if(live){setReport(live.preview.after);return}
    const seq=generation.current
    const timer=setTimeout(()=>{if(seq===generation.current)void verify()},dirty?550:60)
    return ()=>clearTimeout(timer)
  },[draft,version,stale,awaitingOffer])
  function change(fn:(d:Draft)=>void){
    if(boot.readOnly)return
    try{
      const next=copyDraft(draft);fn(next)
      if(equal(next,draft))return
      invalidate();setError('')
      setHistory({past:[...history.past,draft],now:next,future:[]})
    }catch(e){fail(e)}
  }
  function mutate(id:string,fn:(node:Schema['nodes'][number])=>void){change(d=>{const node=getNode(d.schema,id);if(node)fn(node)})}
  function updateRule(next:Rule){if(n)mutate(n.id,m=>{m.bindings=m.bindings?.map(b=>b.id===next.id?next:b)})}
  function undo(){
    const past=history.past
    if(!past.length){if(undoId)setModal('confirmUndo');return}
    invalidate();setHistory({past:past.slice(0,-1),now:past.at(-1)!,future:[draft,...history.future]})
  }
  function redo(){
    const future=history.future
    if(!future.length)return
    invalidate();setHistory({past:[...history.past,draft],now:future[0],future:future.slice(1)})
  }
  async function preview(direction:Side=side,prepared:Draft=draft,resolve:Record<string,Side>={}){
    if(boot.offline||busy||stale)return
    setSide(direction);setError('');setModal('preview')
    if(direction==='schema'&&prepared===draft&&live&&live.id===activePatch.current&&live.budget===budget&&!Object.keys(resolve).length){
      setProposal(live);return
    }
    activePatch.current=''
    setBusy('Проверка патча');setProposal(undefined)
    try{
      const {offer,...edit}=prepared
      const response=await api<Offer>('preview',{id:offer,budget_ms:budget,edit:{...edit,from:direction,resolve},base:direction==='both'?base:''})
      setProposal(response)
    }catch(e){fail(e)}finally{setBusy('')}
  }
  async function apply(inverse=false){
    if(stale||boot.readOnly||busy)return
    setBusy(inverse?'Отмена записи':'Применение патча');setError('')
    try{
      await api(inverse?'undo':'apply',{id:inverse?undoId:proposal?.id})
      close();await load(false);setPage('diagram');setToast(inverse?'Версия восстановлена':'Изменения записаны. Перепроверяю файлы.')
    }catch(e){fail(e)}finally{setBusy('')}
  }
  async function loadReview(){
    if(boot.offline||busy)return
    setBusy('Сравниваю изменения');setError('')
    try{const r=await api<Review>('review',{base,head:'WORKTREE',budget_ms:budget});setReview(r);setPage('review');close()}
    catch(e){fail(e)}finally{setBusy('')}
  }
  async function showSource(span:Span){
    try{
      const text=v.sources[span.file]??(await api<{text:string}>('source',{file:span.file})).text
      setSource({text,span});setModal('inspectSource')
    }catch(e){fail(e)}
  }
  function switchProject(key:string){
    guard(()=>{
      close();setVersion(undefined);setProject(key);setEntry('');setSelection({id:'',binding:'',path:[]})
      if(key===project)void load()
      if(boot.demo){const u=new URL(location.href);u.search='';u.searchParams.set('demo',key);window.history.replaceState({},'',u)}
    })
  }
  function openWire(w:Wire){setWire(w);setModal('wire')}
  function openAdd(w?:Wire){setWire(w);setModal('add')}
  function go(p:Page){
    if(p==='review'&&!review){if(boot.demo)void loadReview();else setModal('newReview');return}
    setPage(p)
  }
  const checks=report?.checks||job?.checks||[]
  const current=checks.find(c=>c.node===n?.id)
  return {project,version,v,s,n,draft,dirty,selection,rule,layout,history,tab,setTab,setEntry,search,setSearch,
    page,setPage,go,modal,setModal,close,openLeft,setLeft,openRight,setRight,focus,setFocus,fit,setFit,
    validation,formulas,report,job,checks,current,verify,stop,stopped,budget,setBudget,review,loadReview,base,setBase,side,setSide,
    live,nextOffer,receive,proposal,preview,apply,undoId,api,load,change,mutate,updateRule,undo,redo,guard,pending,choose,jump,
    source,showSource,openAdd,openWire,wire,stale,switchProject,busy,error,setError,fail,toast,setToast}
}

export type Studio=ReturnType<typeof useStudio>
export const Desk=createContext<Studio>(null!)
export const useDesk=()=>useContext(Desk)
