import {useState} from 'react'
import {ArrowRight,Braces,Check,CodeXml,Hand,Link2,Plus,Trash2,X} from 'lucide-react'
import {boot,copyDraft,jsonText,exprText,getExpr,getNode,getRule,manual,setExpr,title,known,type Draft,type Rule,type Schema,type Node,type Port} from '../data'
import {signals} from '../diagram/graph'
import {Dialog,Hint,Icon} from '../ui'
import {useDesk} from '../studio'

const types=['u32','u8','u16','u64','i8','i16','i32','i64','bool']
const valid=(id:string)=>/^[a-zA-Z_][a-zA-Z0-9_]*$/.test(id)&&id!=='_'
function Type({type,update}:{type:string,update:(s:string)=>void}){
  return <select aria-label="Тип" value={type} onChange={e=>update(e.target.value)}>{types.map(t=><option key={t}>{t}</option>)}</select>
}
function Footer({ok,submit,disabled}:{ok:string,submit:()=>void,disabled?:boolean}){
  const d=useDesk()
  return <><button className="quiet" onClick={d.close}>Отмена</button><button className="primary" disabled={disabled} onClick={submit}>{ok}</button></>
}

export function AddNode(){
  const d=useDesk(),wire=d.wire
  const [mode,setMode]=useState<'pure'|'manual'>('pure')
  const [name,setName]=useState('')
  const [label,setLabel]=useState('')
  const [body,setBody]=useState('amount')
  const [ports,setPorts]=useState<Port[]>([{id:'result',type:wire?.type||'u32'}])
  const [inputs,setInputs]=useState<Port[]>([{id:'amount',type:wire?.type||'u32',unit:wire?.unit}])
  const [rows,setRows]=useState([{id:'result',type:wire?.type||'u32',text:'amount',result:true}])
  const [saving,setSaving]=useState(false)
  const m=mode==='manual'
  async function save(){
    d.setError('')
    try{
      setSaving(true)
      if(!valid(name))throw Error('Введите имя функции Rust латиницей без пробелов')
      const id=m?name+'::apply':name
      if(getNode(d.s,id)||d.v.symbols.some(sym=>sym.id===id))throw Error('У этого блока уже есть определение')
      const keys=[...inputs,...(m?ports:rows)].map(r=>r.id)
      if(keys.some(k=>!valid(k))||new Set(keys).size!==keys.length)throw Error('Нужны разные имена входов и правил')
      const outs=m?ports:rows.filter(r=>r.result)
      if(!outs.length||wire&&(outs.length!==1||outs[0].type!==wire.type))throw Error('Выход должен соответствовать типу связи')
      const n:Node={id,kind:m?'opaque':'pure',label:label||undefined,inputs,outputs:outs.map(r=>({id:r.id,type:r.type,unit:wire?.unit})),
        implementation:{mode:m?'manual':'generated',symbol:id,file:m?'src/'+name+'.rs':'src/lib.rs'}}
      const next=copyDraft(d.draft)
      next.schema.nodes.push(n)
      if(!next.schema.entry)next.schema.entry=id
      if(m){
        if(!body.trim())throw Error('Введите тело Rust')
        next.manual[id]=body
      }else{
        n.bindings=[]
        for(const r of rows){
          const b=await d.api<Rule>('formula',{schema:next.schema,node:id,binding:'',formula:r.text,expected:r.type})
          n.bindings.push({...b,id:r.id})
        }
        n.results=outs.map(r=>({ref:r.id}))
      }
      if(wire){
        const b=getRule(getNode(next.schema,wire.owner)!,wire.binding)!
        const original=getExpr(b,wire.path)
        setExpr(b,wire.path,{op:'call:'+id,args:[original]})
      }
      const result=await d.api<{validation:{node:string,message:string}[]}>('validate',{schema:next.schema})
      const issue=result.validation.find(x=>x.node===id||x.node===wire?.owner)
      if(issue)throw Error(issue.message)
      d.change(x=>Object.assign(x,next));d.choose(id,n.bindings?.[0]?.id||'',[],'rules');d.setFit(f=>f+1);d.setPage('diagram');d.close()
    }catch(e){d.fail(e)}finally{setSaving(false)}
  }
  return <Dialog title={wire?'Вставить блок':'Новый блок'} subtitle={wire?wire.from+' → '+wire.signal+' → '+wire.to:'Новый проект или дополнительная функция Rust'} footer={<Footer submit={()=>void save()} ok={wire?'Вставить в связь':'Добавить в схему'} disabled={saving}/>}>
    <div className="segmented">
      <button className={!m?'selected':''} onClick={()=>setMode('pure')}><Braces/> Формула</button>
      <button className={m?'selected':''} onClick={()=>setMode('manual')}><Hand/> Ручной Rust</button>
    </div>
    <div className="form-grid">
      <label>Имя в Rust<input data-focus value={name} placeholder="adjust" onChange={e=>setName(e.target.value.trim())}/></label>
      <label>Название на схеме<input value={label} placeholder="Корректировка" onChange={e=>setLabel(e.target.value)}/></label>
    </div>
    <div className="section-title">Входы</div>
    {inputs.map((p,i)=><div className="form-line" key={i}>
      <input aria-label={'Вход '+(i+1)} value={p.id} onChange={e=>setInputs(inputs.map((v,j)=>j===i?{...v,id:e.target.value}:v))}/>
      {wire?<code>{p.type}</code>:<><Type type={p.type} update={type=>setInputs(inputs.map((v,j)=>j===i?{...v,type}:v))}/>
      <input placeholder="Единица" aria-label={'Единица '+(i+1)} value={p.unit||''} onChange={e=>setInputs(inputs.map((v,j)=>j===i?{...v,unit:e.target.value||undefined}:v))}/>
      <Icon label="Убрать вход" action={()=>setInputs(inputs.filter((_,j)=>j!==i))}><X/></Icon></>}
    </div>)}
    {!wire&&<button className="link" onClick={()=>setInputs([...inputs,{id:'input_'+(inputs.length+1),type:'u32'}])}><Plus/> Добавить вход</button>}
    {m?<><div className="section-title">Rust · тело функции</div>
      <div className="code-form"><code>pub fn apply({inputs.map(p=>p.id+': '+p.type).join(', ')}) → {ports.length===1?ports[0].type:'('+ports.map(p=>p.type).join(', ')+')'} {'{'}</code>
      <textarea aria-label="Тело Rust" value={body} spellCheck={false} onChange={e=>setBody(e.target.value)}/><code>{'}'}</code></div>
      {!wire&&<>
        <div className="section-title">Выходы</div>
        {ports.map((p,i)=><div className="form-line" key={i}>
          <input aria-label={'Имя выхода '+(i+1)} value={p.id} onChange={e=>setPorts(ports.map((v,j)=>j===i?{...v,id:e.target.value}:v))}/>
          <Type type={p.type} update={type=>setPorts(ports.map((v,j)=>j===i?{...v,type}:v))}/>
          {ports.length>1&&<Icon label="Убрать выход" action={()=>setPorts(ports.filter((_,j)=>j!==i))}><Trash2/></Icon>}
        </div>)}
        <button className="link" onClick={()=>setPorts([...ports,{id:'result_'+(ports.length+1),type:'u32'}])}><Plus/> Добавить выход</button>
      </>}
      <Hint tone="warning">Исходник попадёт в отдельный модуль. До привязки правила этот блок и зависимые вычисления останутся открытыми.</Hint>
    </>:<>
      <div className="section-title">Правила и выходы</div>
      {rows.map((r,i)=><div className="new-rule" key={i}>
        <div className="form-line"><input aria-label={'Имя результата '+(i+1)} value={r.id} onChange={e=>setRows(rows.map((a,j)=>i===j?{...a,id:e.target.value}:a))}/>
          <Type type={r.type} update={type=>setRows(rows.map((a,j)=>j===i?{...a,type}:a))}/>
          <label className="check-field"><input type="checkbox" checked={r.result} onChange={e=>setRows(rows.map((a,j)=>i===j?{...a,result:e.target.checked}:a))}/> Выход</label>
          {rows.length>1&&<Icon label="Удалить правило" action={()=>setRows(rows.filter((_,j)=>j!==i))}><Trash2/></Icon>}</div>
        <input aria-label={'Формула '+(i+1)} className="formula-field" value={r.text} onChange={e=>setRows(rows.map((a,j)=>i===j?{...a,text:e.target.value}:a))}/>
      </div>)}
      <button className="link" onClick={()=>setRows([...rows,{id:'result_'+(rows.length+1),type:'u32',text:'',result:!wire}])}><Plus/> Ещё правило</button>
      <small>Можно ссылаться на входы и предыдущие правила. Например, min(amount, 15000) или if(amount ≥ 5000000, 10000, 15000).</small>
    </>}
  </Dialog>
}

export function RuleDialog(){
  const d=useDesk(),b=d.rule!,n=d.n
  const formula=d.formulas[n.id]?.[b.id]
  const [value,setValue]=useState(formula?.text||exprText(b))
  const [expected,setExpected]=useState(formula?.type||n.outputs?.[0]?.type||'u32')
  async function save(){
    try{
      const next=await d.api<Rule>('formula',{formula:value,expected,node:n.id,binding:b.id,schema:d.s})
      d.updateRule(next);d.close()
    }catch(e){d.fail(e)}
  }
  return <Dialog title={'Правило · '+b.id} subtitle={title(n)} footer={<Footer ok="Изменить формулу" submit={()=>void save()}/>}>
    <label>Выражение<textarea className="formula-field" data-focus spellCheck={false} aria-label="Выражение" onKeyDown={e=>{if((e.ctrlKey||e.metaKey)&&e.key==='Enter')void save()}} value={value} onChange={e=>setValue(e.target.value)}/></label>
    <div className="row space"><small>Результат</small>{types.includes(expected)?<Type type={expected} update={setExpected}/>:<code>{expected}</code>}</div>
    <div className="section-title">Доступные имена</div>
    <div className="tags">{[...n.inputs.map(p=>p.id),...n.bindings!.slice(0,n.bindings!.indexOf(b)).map(x=>x.id)].map(name=><button key={name} onClick={()=>setValue(value+name)}>{name}</button>)}</div>
    <p>Поддерживаются сравнения, min, max, if, вызовы функций и методы wrapping_add и saturating_sub. Обычные +, − и * проверяют переполнение.</p>
    {manual(n)&&<Hint tone="warning">Правка изменяет контракт. Ручная реализация сохранится.</Hint>}
  </Dialog>
}

export function WireDialog(){
  const d=useDesk(),w=d.wire!
  const options=signals(d.s,w)
  const [name,set]=useState(w.signal)
  function connect(){
    d.mutate(w.owner,n=>setExpr(getRule(n,w.binding)!,w.path,name))
    d.close();d.choose(w.owner,w.binding,w.path,'rules',false)
  }
  return <Dialog title={'Связь · '+w.signal} subtitle={w.type+' '+(w.unit||'')} footer={<>
    <button className="quiet" onClick={d.close}>Закрыть</button>
    {w.editable&&!boot.readOnly&&<><button className="quiet" onClick={()=>d.openAdd(w)}><Plus/> Вставить блок</button>
      <button className="primary" disabled={name===w.signal} onClick={connect}><Link2/> Соединить</button></>}
  </>}>
    <div className="wire-detail"><div><b>{w.from}</b><code>{w.port||w.signal}</code></div><ArrowRight/><div><b>{w.to}</b><code>{w.input||'результат'}</code></div></div>
    {w.editable&&!boot.readOnly&&<>
      <div className="section-title">Подключить вход к</div>
      <div className="options">
        {options.map(o=>{
          const mismatch=w.type!==o.type||!!(w.unit&&o.unit&&w.unit!==o.unit)
          return <button key={o.name} disabled={mismatch} onClick={()=>set(o.name)} className={name===o.name?'chosen':''}>
            <span>{o.name}<small>{o.source?o.source+' · '+o.port:w.owner+' · вход'}</small></span>
            <code>{o.type} {o.unit}{mismatch?' ≠ '+w.type+' '+(w.unit||''):''}</code>{name===o.name&&<Check size={15}/>}
          </button>
        })}
      </div>
      {name!==w.signal&&<Hint>Типы совпадают. Перед записью сравните результаты на вкладке «Влияние» в патче.</Hint>}
    </>}
    <button className="link" onClick={()=>{d.close();d.jump(w.owner,w.binding,'source')}}><CodeXml/> Открыть место вызова</button>
  </Dialog>
}

export function RawDialog(){
  const d=useDesk()
  const [text,setText]=useState(jsonText(d.s))
  async function save(){
    try{
      const s:Schema=JSON.parse(text)
      if(!s.nodes?.some(n=>n.id===s.entry))throw Error('Нет точки входа')
      const r=await d.api<{validation:{message:string}[]}>('validate',{schema:s})
      if(r.validation.length)throw Error(r.validation[0].message)
      d.change(x=>{x.schema=s});d.close()
    }catch(e){d.fail(e)}
  }
  return <Dialog wide title="Спецификация" subtitle="circuit.json · v6" footer={<Footer ok="Обновить черновик" submit={()=>void save()}/>}>
    <textarea className="json-box" aria-label="Схема JSON" spellCheck={false} value={text} onChange={e=>setText(e.target.value)}/>
  </Dialog>
}

export function Attach(){
  const d=useDesk(),n=d.n
  const [formula,setFormula]=useState(n.inputs[0]?.id||'')
  const code=getNode(d.v.code,n.id)
  async function explicit(){
    const id='result'
    const node:Node={...n,bindings:[],results:[{ref:id}],kind:'pure'}
    try{
      const b=await d.api<Rule>('formula',{schema:{...d.s,nodes:d.s.nodes.map(m=>m.id===n.id?node:m)},node:n.id,binding:'',formula,expected:n.outputs![0].type})
      node.bindings=[{...b,id}];d.mutate(n.id,m=>Object.assign(m,node));d.choose(n.id,id,[],'rules');d.close()
    }catch(e){d.fail(e)}
  }
  function importCode(){
    if(!code)return
    const next:Draft=copyDraft(d.draft)
    const node=getNode(next.schema,n.id)!
    node.kind=code.kind;node.bindings=code.bindings;node.results=code.results
    if(!node.outputs||node.outputs.length!==code.outputs?.length)node.outputs=code.outputs
    next.adopt.push(n.id)
    d.change(x=>Object.assign(x,next))
    d.close();d.choose(n.id,node.bindings?.[0]?.id||'',[],'rules')
  }
  return <Dialog title="Связать с правилом" subtitle={n.id} footer={<button className="quiet" onClick={d.close}>Закрыть</button>}>
    {code&&known(code)?<>
      <div className="section-title">Извлечено из Rust</div>
      <pre>{code.bindings?.map(b=>b.id+' = '+exprText(b)).join('\n')||code.results?.map(r=>r.ref).join(', ')}</pre>
      <button className="primary" onClick={importCode}><Link2/> Принять это правило</button>
    </>:<Hint>Готового правила из Rust нет. Для нового ручного блока можно задать контракт сразу или импортировать его после применения.</Hint>}
    {n.outputs?.length===1&&<>
      <label>Своя формула<input value={formula} onChange={e=>setFormula(e.target.value)}/></label>
      <button className="quiet" onClick={()=>void explicit()}>Задать контракт</button>
    </>}
  </Dialog>
}

export function SettingsDialog(){
  const d=useDesk(),n=d.n
  const [label,setLabel]=useState(n.label||''),[note,setNote]=useState(n.note||''),[group,setGroup]=useState(n.group||'')
  const [required,setRequired]=useState(d.s.required?.includes(n.id)??false)
  const [protect,setProtect]=useState(manual(n))
  function save(){
    d.change(x=>{
      const m=getNode(x.schema,n.id)!
      m.label=label||undefined;m.note=note||undefined;m.group=group||undefined
      if(protect&&m.implementation)m.implementation.mode='manual'
      const list=(x.schema.required||[]).filter(id=>id!==m.id)
      if(required)list.push(m.id)
      x.schema.required=list
    })
    d.close()
  }
  return <Dialog title="Параметры блока" subtitle={n.id} footer={<Footer ok="Сохранить в черновике" submit={save}/>}>
    <label>Название<input data-focus value={label} onChange={e=>setLabel(e.target.value)}/></label>
    <label>Группа<input value={group} onChange={e=>setGroup(e.target.value)}/></label>
    <label>Пояснение<textarea value={note} onChange={e=>setNote(e.target.value)}/></label>
    <label className="check-field"><input type="checkbox" checked={protect} disabled={manual(n)} onChange={e=>setProtect(e.target.checked)}/> Защитить ручную реализацию</label>
    <label className="check-field"><input type="checkbox" checked={required} onChange={e=>setRequired(e.target.checked)}/> Сделать соответствие обязательным в CI</label>
    <button className="link" onClick={()=>d.setModal('raw')}>Открыть схему JSON</button>
  </Dialog>
}
