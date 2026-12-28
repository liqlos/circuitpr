import type {Reading} from './review/Reading'
export type Val = Record<string,number | boolean | string | Val[]>
export type Inputs = Record<string,Val>
export type Op = {op:string,args:Expr[]}
export type Expr = string | Val | Op
export type Rule = {id:string} & Op
export type Port = {id:string,type:string,unit?:string}
export type Span = {file:string,start:number,end:number,line:number,end_line:number,column:number}
export type Anchored = {node:string,binding:string,path:number[],parent?:number,whole:Span,operator?:Span}
export type Loc = {node:string,function:Span,body:Span,parameters:Span[]}
export type Node = {
  id:string,kind:string,label?:string,note?:string,group?:string,position?:[number,number],
  inputs:Port[],outputs?:Port[],bindings?:Rule[],results?:{ref:string}[],observe?:Record<string,Expr>,
  implementation?:{mode:'manual'|'bound'|'generated',symbol:string,file?:string},
  behavior?:Record<string,unknown>,decisions?:Record<string,string>
}
export type Schema = {
  format:number,entry:string,nodes:Node[],required?:string[],terms?:Record<string,string>,
  scenarios?:Scenario[]
}
export type Diagnostic = {node:string,message:string,binding?:string,span?:Span}
export type View = {
  schema:Schema,code:Schema,project:string,revision:string,stored:boolean,sources:Record<string,string>,
  symbols:{id:string,file:string,name:string,span:Span,references:{target?:string,span:Span}[]}[],
  locations:Loc[],expressions:Anchored[],diagnostics:Diagnostic[],validation:Diagnostic[],uncovered:string[],
  choices:{node:string,binding:string,tariff:string,threshold:string,linked:Rule,independent:Rule}[]
}
export type Formulas = Record<string,Record<string,{text:string,type:string}>>
export type Draft = {offer?:string,schema:Schema,manual:Record<string,string>,adopt:string[]}
export type Side = 'schema'|'code'|'both'
export type Scenario={name:string,node:string,rows:Inputs[],feedback?:Record<string,string>}
type Reused={call:number,start:number,end:number}
export type Call={reused?:Reused,node:string,inputs:Val[],outputs:Val[],simulated:boolean}
export type Run = {outcome:{status:'returned'|'panic'|'open',values?:Val[],message?:string},trace:{reused?:Reused,node:string,binding:string,value:Val,simulated:boolean}[],calls?:Call[]}
export type Interval={start:number|string,end:number|string}
export const interval=(r:Interval)=>r.start===r.end?number(r.start):number(r.start)+' … '+number(r.end)
export const term=(s:Schema,n:Node,id:string)=>s.terms?.[n.id+'#'+id]||s.terms?.[id]||id
export const human=(v:Val)=>'bool' in v?v.bool?'Да':'Нет':showVal(v)
export type Example = {inputs:Inputs,left:Run,right:Run,differs:boolean|null}
export type SceneRun = {name:string,runs:Run[],error?:string}
export type Transfer={index:number,cause:'carried'|'current'|'both'|'open',inputs:{input:string,output:string,before:Val,after:Val}[],new_on_old:Run['outcome'],old_on_new:Run['outcome']}
export type Scene = {transfers?:Transfer[],node:string,name:string,before:SceneRun,after:SceneRun,changed:number[]}
export type Status = 'proved' | 'refuted' | 'open'
export type ActionPoint = {kind:string,text:string,line?:number,outcomes?:string[]}
export type CallSite={text:string,line:number}
export type ActionResult = {status:Status,reason:string,explored:number,reordered?:{before:CallSite[],after:CallSite[]}[],path?:{state:number,kind:string,text:string,outcome:string}[],before?:ActionPoint,after?:ActionPoint}
export const outcomeName:Record<string,string>={yes:'Да',no:'Нет',continue:'Продолжить',residual:'Ранний выход',ready:'Готово',pending:'Ещё нет',item:'Есть элемент',end:'Конец',next:'Дальше'}
export const actionName:Record<string,string>={bind:'Значение',write:'Запись',await:'Ожидание',try:'Исход',test:'Условие',match:'Ветка',return:'Выход',loop:'Цикл',iterate:'Итерация',open:'Не разобрано',action:'Действие'}
export const actionText=(p:ActionPoint)=>p.kind==='return'&&p.text==='FromResidual'?'Функция завершается досрочно':p.kind==='try'?'Оператор ? проверяет результат':p.kind==='await'?'Результат готов?':p.text
export const observableText={proved:'совпадает на всех входах',refuted:'найдено расхождение',open:'не проверено'}
export type Check = {
  observables?:{name:string,status:Status,reason:string,witness?:Inputs,smt?:string}[]
  node:string,status:Status,method:string,reason:string,elapsed_ms:number,reused:boolean,
  proof?:{
    safety:{left:Status,right:Status,left_witness?:Inputs,right_witness?:Inputs},
    intervals:Interval[],regions?:Record<string,Interval>[],exact_condition?:{predicate:Expr,smt:string},intervals_complete:boolean,queries:number,smt:string,witness?:Inputs
  },example?:Example,opposite?:Example,evidence?:Record<string,unknown>,native?:{observations:{origin:string,inputs:Inputs,expected:Run['outcome'],actual:Run['outcome'],differs:boolean|null}[]},native_error?:string
}
export type Report = {project:string,entry:string,scope:string,engine:string,build?:string,compiled?:{package:string,target?:string,config?:{release:boolean,overflow_checks?:boolean|null,features:string[],no_default_features:boolean}},revision:string,stored:boolean,checks:Check[],required:string[],uncovered:string[],elapsed_ms:number,budget_ms:number,stopped:boolean}
export type Task = {id:string,current:string,checks:Check[],complete:boolean,report?:Report,error?:string}
export type Delta = {checks:Check[],scenarios:Scene[],warnings:string[]}
export type Preview = {examples?:Boot["expected"],from:Side,revision:string,schema:Schema,diff:string,changed:string[],before:Report,after:Report,impact:Delta,conflicts:string[],warnings:string[],ambiguities:{node:string,binding:string,difference:Check}[],ready:boolean}
export type Review = {base:string,head:string,changes:{path:string,status:string}[],uncovered_files:string[],before:Report,after:Report,implementation:Delta,specification:Delta,diff:string,previous:Schema,view:View,
   fragments:{path:string,start:number,end:number,nodes:string[],kind:string,side:string,text:string}[],
   pr?:string,review_event?:string,title?:string,context?:string,
   observations?:{base?:string,head?:string,scope:string,columns:string[],rows:string[][],details?:string[]},
   since?:string,scope_note?:string,full_changes?:{path:string,status:string}[]}
export type Version = {offer?:string,view:View,formulas:Formulas,undo?:string,folder?:string}
export type Probe={scenario:Scenario,after:Run['outcome'][]}
export type Boot = {requestCase?:Scenario,budgetMs?:number,expected?:{expected:{node:string,inputs:Inputs,outputs:Inputs},matched:boolean}[],probes?:Probe[],previous?:Schema,draft?:boolean,reading?:Reading|Reading[],token?:string,demo?:boolean,readOnly?:boolean,offline?:boolean,view?:View,report?:Report,review?:Review,entry?:string,formulas?:Formulas,scenes?:Scene[]}
export const boot:Boot=JSON.parse(document.getElementById('circuit-data')?.textContent||'{}')
export const query=new URLSearchParams(location.search)
export const demos:Record<string,string>={payouts:'Выплаты',dispatch:'Доставка событий',chunks:'Обработка пачками',masks:'Маски файлов',blank:'Своя схема'}
export const native=!!boot.token
export async function request<T>(name:string,args:object={}):Promise<T>{
  if(!native)throw new Error('Для редактирования откройте проект через circuit ui')
  const res=await fetch('/api/'+name,{method:'POST',body:JSON.stringify(args),headers:{'Content-Type':'application/json','X-Circuit-Key':boot.token!}})
  if(!res.ok){
    const t=await res.text()
    let message=t
    try{message=JSON.parse(t).error}catch{ /* HTTP errors can be plain text */ }
    throw new Error(message||'Не удалось соединиться со студией')
  }
  return res.json()
}
export function isOp(e:Expr):e is Op{return typeof e==='object'&&typeof e.op==='string'&&Array.isArray(e.args)}
export function isVal(e:Expr):e is Val{return typeof e==='object'&&!isOp(e)}
export function value(v:Val){const x=Object.values(v)[0];return Array.isArray(x)?'('+x.map(showVal).join(', ')+')':String(x)}
export function number(x:number|string){
  return String(x).replace(/\B(?=(\d{3})+(?!\d))/g,'\u202f')
}
export function showVal(v:Val):string{return number(value(v))}
export function outputValue(ports:Port[]|undefined,values:Val[]|undefined,i:number){
  const port=ports?.[i]?.id,v=values?.[i]
  if(!ports||!port||!v||!values||!['false','0'].includes(value(v)))return v
  const flag=(name:string)=>values[ports.findIndex(p=>p.id===name)]?.bool
  if((port==='result'||port.startsWith('variant.'))&&flag('panicked')===true)return
  if((port==='variant.some'||port==='variant.some_usize')&&flag('variant.is_some')===false)return
  if(port==='variant.ok'&&flag('variant.is_ok')===false||port==='variant.err'&&flag('variant.is_ok')===true)return
  return v
}
export const typed=(ty:string,text:string):Val=>({[ty]:ty==='bool'?text==='true':ty.endsWith('64')?text.replace(/[\s_]/g,''):Number(text.replace(/[\s_]/g,''))})
export const inputText=(x:Inputs)=>Object.entries(x).map(([k,v])=>`${k} = ${showVal(v)}`).join(', ')
export const title=(n:Node)=>n.label||n.id.split('::').at(-1)||n.id
export const manual=(n:Node)=>n.implementation?.mode==='manual'
export const special=(n:Node)=>['glob','protocol','reduction','trace'].includes(n.kind)
export const known=(n:Node)=>special(n)||!!n.results?.length
export const badge=(n:Node)=>manual(n)?'Вручную':!known(n)?'Без правила':n.kind==='protocol'?'Протокол':n.kind==='glob'?'Маски':n.kind==='reduction'?'Цикл':n.implementation?.mode==='generated'?'Генерация':'Rust'
export const checkNames={proved:'Совпадает',refuted:'Различие',open:'Открыто'}
export const symbols:Record<string,string>={gt:'>',ge:'≥',lt:'<',le:'≤',eq:'=',ne:'≠',and:'&&',or:'||',add_exact:'+',sub_exact:'−',mul_exact:'×',div:'/',rem:'%',bitand:'&',bitor:'|',bitxor:'^',shl:'<<',shr:'>>'}
// Visit arguments before the operation. The path is reused, so copy it only for stored links.
export function walkExpr(root:Expr,visit:(e:Expr,path:readonly number[],parent?:Op)=>void){
  const parents:Op[]=[],path:number[]=[]
  let e=root
  for(;;){
    if(isOp(e)&&e.args.length){
      parents.push(e);path.push(0)
      e=e.args[0]
      continue
    }
    for(;;){
      const parent=parents.at(-1)
      visit(e,path,parent)
      if(!parent)return
      const i=++path[path.length-1]
      if(i<parent.args.length){e=parent.args[i];break}
      e=parent;parents.pop();path.pop()
    }
  }
}

export function exprText(e:Expr,level=0,name?:(id:string)=>string):string{
  const stack:string[]=[]
  walkExpr(e,(x,path)=>{
    if(typeof x==='string')stack.push(name?name(x):x)
    else if(!isOp(x))stack.push(name?human(x):showVal(x))
    else stack.push(operation(x,stack.splice(stack.length-x.args.length),level+path.length))
  })
  return stack[0]
}
function operation(e:Op,args:string[],level:number){
  const [x,y,z]=args
  let text=''
  if(e.op==='identity')return x
  if(e.op.startsWith('cast:'))return e.op.slice(5)+'('+x+')'
  if(e.op==='if')text=`${x} ? ${y} : ${z}`
  else if(e.op in symbols)text=`${x} ${symbols[e.op]} ${y}`
  else if(e.op.startsWith('field:'))return x+'.'+e.op.slice(6)
  else if(e.op==='not')return '!'+x
  else if(e.op==='neg_exact')return '−'+x
  else return e.op.replace(/^call:/,'').split('::').at(-1)+'('+args.join(', ')+')'
  return level?'('+text+')':text
}
export function getNode(schema:Schema,id:string){return schema.nodes.find(n=>n.id===id)}
export function getRule(n:Node,id:string){return n.bindings?.find(r=>r.id===id)}
export function getExpr(b:Rule,path:number[]):Expr{
  let e:Expr={op:b.op,args:b.args}
  for(const i of path){if(!isOp(e))throw Error('Неверный путь');e=e.args[i]}
  return e
}
export function setExpr(b:Rule,path:number[],v:Expr){
  if(!path.length){if(isOp(v)){b.op=v.op;b.args=v.args}else{b.op='identity';b.args=[v]}return}
  const parent=getExpr(b,path.slice(0,-1))
  if(!isOp(parent))throw Error('Нет аргумента')
  parent.args[path.at(-1)!]=v
}
export function defaults(s:Schema,n:Node){
  const examples=s.scenarios?.find(c=>c.node===n.id)?.rows??[]
  const row=examples.length===1?examples[0]:examples[Math.floor(examples.length/2)]
  const entry=s.scenarios?.find(c=>c.node===s.entry)?.rows[0]
  return Object.fromEntries(n.inputs.map(p=>{
    const sample=entry?.[p.id]??row?.[p.id]
    return [p.id,sample?value(sample):p.type==='bool'?'false':'0']
  })) as Record<string,string>
}
export function inSpan(span:Span,file:string,line:number){return span.file===file&&span.line<=line&&span.end_line>=line}
function* reversedPath(v:View,site:Anchored){
  for(;;){
    for(let i=site.path.length-1;i>=0;i--)yield site.path[i]
    if(site.parent===undefined)return
    site=v.expressions[site.parent]
  }
}
export function atPath(v:View,site:Anchored,path:number[]){
  let i=path.length
  for(const arg of reversedPath(v,site))if(path[--i]!==arg)return false
  return i===0
}
export function locate(v:View,file:string,line:number){
  const declared=new Set(v.schema.nodes.map(n=>n.id))
  const spans=v.expressions.filter(x=>declared.has(x.node)&&inSpan(x.whole,file,line)).sort((x,y)=>Number(!!y.operator)-Number(!!x.operator)||x.whole.end-x.whole.start-(y.whole.end-y.whole.start))
  const fn=v.locations.find(l=>inSpan(l.function,file,line))
  return {node:spans[0]?.node||fn?.node,binding:spans[0]?.binding,path:spans.length?[...reversedPath(v,spans[0])].reverse():undefined}
}
export function saveFile(name:string,body:string,mime='application/json'){
  const a=document.createElement('a'),url=URL.createObjectURL(new Blob([body],{type:mime}))
  a.href=url;a.download=name;a.click();setTimeout(()=>URL.revokeObjectURL(url),1000)
}
// Drafts contain JSON only. The browser's structured clone is recursive even on deeply nested plain data.
export function copyDraft(d:Draft):Draft{return JSON.parse(JSON.stringify(d))}
export function jsonText(value:unknown){
  try{return JSON.stringify(value,null,2)}
  catch(e){if(e instanceof RangeError)return JSON.stringify(value);throw e}
}
export function equal(a:unknown,b:unknown){return a===b||JSON.stringify(a)===JSON.stringify(b)}
export const sectionName:Record<string,string>={'source':'Выражения Rust','source-trace':'Явные действия','source-fields':'Поля структуры','rustc-mir':'MIR rustc','rustc-mir-state':'Переход состояния · MIR','automata':'Автоматы','induction':'Индукция','transition-table':'Таблица переходов','alternatives':'Сравнение вариантов','code-diff':'До и после · Rust','schema-diff':'До и после · схема'}
