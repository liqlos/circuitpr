import {createRoot} from 'react-dom/client'
import {useEffect,useState,type PointerEvent} from 'react'
import {AlertTriangle,ArrowRight,Braces,Check,ChevronDown,ChevronRight,Download,Ellipsis,FileCode2,Keyboard,LoaderCircle,PanelLeft,Plus,RefreshCw,Search,SquareTerminal,Undo2,X} from 'lucide-react'
import {boot,jsonText,demos,getNode,native,saveFile,title,type Draft,type Node} from './data'
import {useStudio,Desk,useDesk,type Page} from './studio'
import {BlockIcon,Brand,Dialog,Hint,Icon,StatusMark} from './ui'
import Diagram from './diagram/Diagram'
import Sheet from './diagram/Sheet'
import Inspector from './editor/Inspector'
import {Checks,Cases,PreviewDialog,ReviewPage} from './review/Panels'
import {AddNode,Attach,RuleDialog,RawDialog,SettingsDialog,WireDialog} from './editor/EditDialogs'
import {Code} from './editor/Source'
import './style.css'
import Reader from './review/Reading'

function Header(){
  const d=useDesk()
  const [menu,set]=useState('')
  useEffect(()=>{
    const close=()=>set('')
    const key=(e:KeyboardEvent)=>{if(e.key==='Escape')close()}
    if(menu){window.addEventListener('pointerdown',close);window.addEventListener('keydown',key)}
    return ()=>{window.removeEventListener('pointerdown',close);window.removeEventListener('keydown',key)}
  },[menu])
  function toggle(name:string){set(menu===name?'':name)}
  const tabs:[Page,string][]=[['diagram','Схема'],['links','Связи'],['review','Изменения'],['checks','Проверки']]
  const project=d.project||d.report?.compiled?.package||d.v.project||'Проект'
  return <header className="app-header">
    <div className="brand-group"><Brand/><i className="slash">/</i>
      <div className="project-selector" onPointerDown={e=>e.stopPropagation()}>
        <button className="project-button" aria-expanded={menu==='project'} onClick={()=>toggle('project')}><span>{demos[project]||project}</span><ChevronDown size={14}/></button>
        {menu==='project'&&<div className="drop-menu" onClick={()=>set('')}>
          {boot.demo?<><small>Рабочие копии</small>{Object.entries(demos).map(([k,v])=><button key={k} onClick={()=>d.switchProject(k)}><span>{v}</span>{project===k&&<Check size={14}/>}</button>)}</>:<small>{d.version?.folder||d.v.project}</small>}
          <hr/><button onClick={()=>d.setModal('help')}><SquareTerminal/> Свой проект Rust</button>
          <button onClick={()=>saveFile('circuit.json',jsonText(d.s)+'\n')}><Download/> Скачать схему</button>
        </div>}
      </div>
    </div>
    <nav className="primary-nav">{tabs.filter(([id])=>!boot.offline||id!=='review'||!!d.review).map(([id,label])=>
      <button key={id} aria-current={d.page===id?'page':undefined} className={d.page===id?'active':''} onClick={()=>d.go(id)}>{label}</button>)}
    </nav>
    <div className="header-actions">
      {d.job&&<Icon label="Остановить проверку" action={d.stop}><LoaderCircle className="spin"/></Icon>}
      {!boot.readOnly&&d.dirty?<button className="primary" title="Патч" aria-label="Патч" disabled={d.stale||!!d.busy} onClick={()=>d.preview('schema')}>Посмотреть правку <ArrowRight/></button>:
        <Icon label="Поиск" action={()=>d.setModal('palette')}><Search/></Icon>}
      <div className="project-selector" onPointerDown={e=>e.stopPropagation()}>
        <Icon label="Ещё" action={()=>toggle('actions')} active={menu==='actions'}><Ellipsis/></Icon>
        {menu==='actions'&&<div className="drop-menu more-menu" onClick={()=>set('')}>
          <button onClick={()=>d.setLeft(!d.openLeft)}>{d.openLeft?'Скрыть список':'Список блоков'}</button>
          {!boot.offline&&<button onClick={()=>d.go('cases')}>Сценарии</button>}
          {!boot.readOnly&&<button onClick={()=>d.openAdd()}>Добавить блок</button>}
          {!boot.offline&&<button disabled={d.stale||!d.s.nodes.length} onClick={()=>d.verify(true)}>{d.stopped?'Продолжить':'Проверить с Rust'}</button>}
          {!boot.readOnly&&<button aria-label="Синхронизация" disabled={d.stale||!!d.busy} onClick={()=>d.preview('schema')}>Синхронизация с Rust <kbd>⌘ S</kbd></button>}
          {!boot.readOnly&&<button onClick={()=>d.setModal('raw')}>Изменить JSON</button>}
          {(d.history.past.length>0||d.undoId)&&<button onClick={d.undo}><Undo2/> Отменить {d.history.past.length?'правку':'запись'} <kbd>⌘ Z</kbd></button>}
          {d.history.future.length>0&&<button onClick={d.redo}>Повторить правку</button>}
          {!boot.offline&&<button onClick={()=>d.guard(()=>void d.load())}>Обновить с диска</button>}
          <hr/><button onClick={()=>d.setModal('help')}>Справка <kbd>?</kbd></button>
        </div>}
      </div>
    </div>
  </header>
}

function Explorer(){
  const d=useDesk()
  const [collapsed,setCollapsed]=useState<string[]>([])
  const groups=new Map<string,Node[]>()
  for(const {n} of d.layout.blocks){
    const name=n.group||'Блоки'
    if(!groups.has(name))groups.set(name,[])
    groups.get(name)!.push(n)
  }
  return <aside className="explorer">
    <div className="explorer-top"><button className="search-btn" onClick={()=>d.setModal('palette')}><Search size={15}/>Поиск<kbd>⌘ K</kbd></button>
    <Icon label="Скрыть список" action={()=>d.setLeft(false)}><PanelLeft/></Icon></div>
    <div className="explorer-list scroll">
      {[...groups.entries()].map(([group,nodes])=><section key={group}>
        <div className="tree-label"><button onClick={()=>setCollapsed(collapsed.includes(group)?collapsed.filter(g=>g!==group):[...collapsed,group])}>
          {collapsed.includes(group)?<ChevronRight/>:<ChevronDown/>}{group}<small>{nodes.length}</small></button>
          {!boot.readOnly&&<Icon label="Создать блок" action={()=>d.openAdd()}><Plus/></Icon>}</div>
        {!collapsed.includes(group)&&nodes.map(n=><TreeEntry key={n.id} n={n}/>)}
      </section>)}
      {d.v.uncovered.length>0&&<details className="outside"><summary>Вне схемы <small>{d.v.uncovered.length}</small></summary>
        {d.v.uncovered.map(id=><button key={id} className="outside-item" title={id} onClick={()=>{const item=d.v.symbols.find(x=>x.id===id);if(item)void d.showSource(item.span)}}>{id}</button>)}
      </details>}
      <section className="source-tree">
        <details><summary>Исходники <small>{Object.keys(d.v.sources).length}</small></summary>
        {Object.keys(d.v.sources).sort().map(f=>{
          const loc=d.v.locations.find(l=>l.function.file===f)
          return <button key={f} title={f} className="source-item" onClick={()=>{if(loc)d.jump(loc.node,'','source')}}><FileCode2 size={14}/><span>{f}</span></button>
        })}</details>
      </section>
      {boot.demo&&!d.s.nodes.length&&<button className="link" onClick={()=>d.switchProject('payouts')}>Открыть пример</button>}
    </div>
    <div className="explorer-footer">
      {!boot.offline&&<button onClick={()=>d.guard(()=>void d.load(false))}><RefreshCw/> Изменения с диска</button>}
      {!boot.readOnly&&<button onClick={()=>d.setModal('raw')}><Braces/> circuit.json{d.dirty&&<span className="dirty-dot"/>}</button>}
      <button onClick={()=>d.setModal('help')}><Keyboard/> Справка <kbd>?</kbd></button>
    </div>
  </aside>
}
function TreeEntry({n}:{n:Node}){
  const d=useDesk(),selected=d.n?.id===n.id
  const c=d.checks.find(c=>c.node===n.id)
  return <div className="tree-entry">
    <button className={selected?'active':''} onClick={()=>d.jump(n.id,n.bindings?.[0]?.id||'','rules')} title={n.id}>
      <BlockIcon n={n} root={n.id===d.s.entry}/><span>{title(n)}</span>
      <StatusMark loading={d.job?.current===n.id} state={c?.status}/>
    </button>
    {selected&&n.bindings?.length&&n.bindings.length<15?<div className="sub-tree">
      {n.bindings.map(b=><button key={b.id} className={d.rule?.id===b.id?'active':''} onClick={()=>d.choose(n.id,b.id,[],'rules')}><span>{b.id}</span><code>{d.formulas[n.id]?.[b.id]?.type}</code></button>)}
    </div>:null}
  </div>
}
function Help(){
  const d=useDesk()
  return <Dialog title="CircuitPR" subtitle="Схема описывает поведение. Человек оценивает смысл изменения." footer={<button className="primary" onClick={d.close}>Понятно</button>}>
    {boot.demo&&<> <h3>Попробуйте на выплатах</h3>
      <p>В блоке «Расчёт комиссии» нажмите ≥. Сравните остаток квоты в первой заявке и сумму второй выплаты. «Посмотреть правку» покажет последствия и позволит записать изменения.</p>
      <p>Нажмите плюс перед «Удержанием партнёра». Через «Вставить блок» можно добавить свой Rust и позже привязать к нему правило.</p>
    </>}
    <h3>Свой проект Rust</h3>
    <pre>circuit ui --root /path/to/project{'\n'}circuit verify --mir --budget 3m</pre>
    <p>Студия работает с сохранёнными файлами выбранной папки. Запускайте компиляцию через --mir только в доверенном проекте. Для перехода по ссылкам VS Code установите расширение CircuitPR.</p>
    <h3>Быстрые действия</h3>
    {[['⌘ / Ctrl K','Поиск блока и команд'],['J / K','Следующий или предыдущий блок'],['Enter','Показать Rust'],['V','Изменить выбранную формулу'],['F','Вписать граф'],['⌘ / Ctrl Z','Отменить'],['⇧ ⌘ / Ctrl Z','Повторить'],['⌘ / Ctrl S','Просмотр патча'],['Esc','Закрыть окно или панель']].map(([key,label])=>
      <div className="row space hotkey" key={key}><span>{label}</span><kbd>{key}</kbd></div>)}
    <small>Сопоставление проверяет наблюдаемое поведение в заявленной области. Статус ручной реализации и отсутствие паник проверяются отдельно.</small>
  </Dialog>
}
function Palette(){
  const d=useDesk()
  const [search,set]=useState('')
  const [index,select]=useState(0)
  const results=[
    ...d.s.nodes.map(n=>({text:title(n),extra:n.id,act:()=>d.jump(n.id)})),
    ...d.s.nodes.flatMap(n=>n.bindings?.map(b=>({text:b.id,extra:n.id,act:()=>d.jump(n.id,b.id,'rules')}))||[]),
    ...d.v.symbols.filter(x=>d.v.uncovered.includes(x.id)).map(x=>({text:x.id,extra:'вне схемы',act:()=>void d.showSource(x.span)})),
    {text:'Проверки',extra:'Команда',act:()=>d.go('checks')},
    ...!boot.readOnly?[{text:'Добавить блок',extra:'Команда',act:()=>d.openAdd()},{text:'Предпросмотр патча',extra:'Команда',act:()=>void d.preview('schema')}]:[],
    {text:'Справка',extra:'?',act:()=>d.setModal('help')}
  ].filter(x=>(x.text+' '+x.extra).toLowerCase().includes(search.toLowerCase()))
  useEffect(()=>{document.querySelector('.palette .chosen')?.scrollIntoView({block:'nearest'})},[index,search])
  function go(i:number){if(results[i]){d.close();results[i].act()}}
  return <Dialog title="Поиск по проекту">
    <input data-focus className="palette-input" placeholder="Имя функции, блока или действия" value={search} onChange={e=>{set(e.target.value);select(0)}} onKeyDown={e=>{
      if(e.key==='Enter')go(index)
      if(e.key==='ArrowDown'){e.preventDefault();select(Math.max(0,Math.min(results.length-1,index+1)))}
      if(e.key==='ArrowUp'){e.preventDefault();select(Math.max(0,index-1))}
    }}/>
    <div className="options palette">{results.map((x,i)=><button key={i} className={index===i?'chosen':''} onClick={()=>go(i)}>
      <span>{x.text}</span><code>{x.extra}</code><ChevronRight size={14}/></button>)}</div>
  </Dialog>
}
function Dialogs(){
  const d=useDesk()
  switch(d.modal){
    case 'add':return <AddNode/>
    case 'editRule':return d.rule?<RuleDialog/>:null
    case 'wire':return <WireDialog/>
    case 'help':return <Help/>
    case 'palette':return <Palette/>
    case 'raw':return <RawDialog/>
    case 'preview':return <PreviewDialog/>
    case 'attach':return <Attach/>
    case 'changeImplementation':return <SettingsDialog/>
    case 'discard':return <Dialog title="Оставить черновик?" footer={<><button className="quiet" onClick={d.close}>Продолжить работу</button><button className="danger-btn" onClick={()=>{d.close();d.pending.current()}}>Отбросить изменения</button></>}>
      <p>Если продолжить переход, несохранённые правки этой схемы будут потеряны.</p></Dialog>
    case 'confirmUndo':return <Dialog title="Отменить запись на диск?" footer={<><button className="quiet" onClick={d.close}>Назад</button><button className="primary" disabled={!!d.busy} onClick={()=>d.apply(true)}>Восстановить</button></>}>
      <p>Будут восстановлены файлы последнего применённого патча. При изменениях на диске операция остановится.</p></Dialog>
    case 'inspectSource':return d.source?<Dialog wide title={d.source.span.file} subtitle={'Строка '+d.source.span.line} footer={<>
      {d.v.symbols.some(s=>s.span.file===d.source?.span.file&&s.span.line===d.source.span.line)&&!boot.readOnly&&<button className="quiet" onClick={async()=>{
        const id=d.v.symbols.find(x=>x.span.file===d.source?.span.file&&x.span.line===d.source.span.line)!.id
        try{
          const view=await d.api<typeof d.v>('import',{node:id})
          d.change((x:Draft)=>{for(const n of view.schema.nodes)if(!getNode(x.schema,n.id))x.schema.nodes.push(n)})
          d.close();d.jump(id)
        }catch(e){d.fail(e)}
      }}>Добавить в схему</button>}
      <button className="quiet" onClick={d.close}>Закрыть</button>
    </>}><Code full text={d.source.text} span={d.source.span} marks={[d.source.span]}/></Dialog>:null
    case 'newReview':return <Dialog title="Сравнить изменения" footer={<><button className="quiet" onClick={d.close}>Отмена</button><button className="primary" disabled={!!d.busy} onClick={()=>d.loadReview()}>Сравнить</button></>}>
      {boot.demo?<p>Сравнение рабочей копии примера с исходными файлами.</p>:<label>База Git<input data-focus value={d.base} onChange={e=>d.setBase(e.target.value)}/></label>}
      <p>Вторая сторона — текущие файлы на диске. Изменения черновика можно посмотреть в патче.</p>
    </Dialog>
    case 'remove':{
      const affected=d.layout.wires.filter(w=>w.from===d.n.id)
      return <Dialog title={'Исключить '+title(d.n)+'?'} footer={<><button className="quiet" onClick={d.close}>Отмена</button>
        <button className="danger-btn" disabled={d.n.id===d.s.entry} onClick={()=>{
          d.change(x=>{x.schema.nodes=x.schema.nodes.filter(n=>n.id!==d.n.id);delete x.manual[d.n.id]});d.choose(d.s.entry);d.close()
        }}>Исключить</button></>}>
        <p>Исходник останется на диске. Зависимые правила потребуют переподключения.</p>
        {d.n.id===d.s.entry&&<Hint>Сначала укажите другую точку входа в circuit.json.</Hint>}
        {affected.map((w,i)=><code className="standalone" key={i}>{w.signal} → {w.to}</code>)}
      </Dialog>
    }
    default:return null
  }
}
function Studio(){
  const d=useDesk()
  const [width,setWidth]=useState(400)
  function resize(e:PointerEvent){
    const x=e.clientX
    const move=(m:globalThis.PointerEvent)=>setWidth(Math.min(window.innerWidth*.6,Math.max(336,width+x-m.clientX)))
    const up=()=>{window.removeEventListener('pointermove',move);window.removeEventListener('pointerup',up)}
    window.addEventListener('pointermove',move);window.addEventListener('pointerup',up)
  }
  useEffect(()=>{
    function key(e:KeyboardEvent){
      if(d.modal)return
      const cmd=e.ctrlKey||e.metaKey,k=e.key.toLowerCase()
      if(cmd&&k==='k'){e.preventDefault();d.setModal('palette');return}
      if((e.target as HTMLElement).closest('input,select,textarea,[contenteditable]'))return
      if(cmd&&k==='z'){e.preventDefault();if(e.shiftKey)d.redo();else d.undo();return}
      if(cmd&&k==='s'&&!boot.readOnly){e.preventDefault();void d.preview('schema');return}
      if(cmd||e.altKey)return
      if(k==='escape'){d.setRight(false);d.setError('');return}
      if(k==='?')d.setModal('help')
      if(k==='f')d.setFit(i=>i+1)
      if(k==='v'&&d.rule&&!boot.readOnly)d.setModal('editRule')
      if(k==='enter'&&!(e.target as HTMLElement).closest('button,a')&&d.n){d.setTab('source');d.setRight(true)}
      if((k==='j'||k==='k')&&d.layout.blocks.length){
        const n=d.layout.blocks,idx=n.findIndex(b=>b.n.id===d.n?.id)
        d.jump(n[(idx+(k==='k'?-1:1)+n.length)%n.length].n.id)
      }
    }
    window.addEventListener('keydown',key)
    return ()=>window.removeEventListener('keydown',key)
  },[d])
  if(!d.version)return <div className="loading"><Brand/>{!native&&!boot.offline?<Hint>Откройте интерфейс через circuit ui</Hint>:d.error?<><Hint tone="danger">{d.error}</Hint><button className="quiet" onClick={()=>d.load()}>Повторить</button></>:<LoaderCircle className="spin"/>}</div>
  return <div className="app" style={{'--inspector':width+'px'} as React.CSSProperties}>
    <Header/>
    {d.stale&&<div className="banner"><AlertTriangle/> Файлы на диске изменились. Статусы сняты.<button onClick={()=>d.guard(()=>void d.load())}>Обновить</button></div>}
    {d.nextOffer&&d.dirty&&!d.busy&&!d.stale&&<div className="banner">Есть новое предложение. Текущий черновик останется в истории.<button onClick={()=>void d.receive(d.nextOffer)}>Посмотреть</button></div>}
    {d.error&&!d.modal&&<div className="banner bad"><AlertTriangle/> {d.error}<button onClick={()=>d.setError('')}><X/></button></div>}
    <div className="workspace">
      {d.openLeft&&<Explorer/>}
      {d.page==='diagram'||d.page==='links'?<>{d.page==='links'?<Diagram/>:<Sheet/>}{d.openRight&&d.n&&<><div className="resize" onPointerDown={resize}/><Inspector/></>}</>:d.page==='checks'?<Checks/>:d.page==='cases'?<Cases/>:<ReviewPage/>}
    </div>
    <Dialogs/>
    {(d.toast||d.busy)&&!d.modal&&<div role="status" className="toast">{d.busy?<LoaderCircle className="spin"/>:<Check/>}{d.busy||d.toast}</div>}
  </div>
}

function App(){
  const desk=useStudio()
  return <Desk.Provider value={desk}><Studio/></Desk.Provider>
}
createRoot(document.getElementById('root')!).render(boot.reading?<Reader data={boot.reading}/>:<App/>)
