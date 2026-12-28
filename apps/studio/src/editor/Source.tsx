import {useEffect,useRef,useState,type ReactNode} from 'react'
import {ArrowUpRight,Copy,Maximize2} from 'lucide-react'
import {boot,atPath,inSpan,locate,type Span} from '../data'
import {Icon,Empty} from '../ui'
import {useDesk} from '../studio'

const lexer=/(\/\/.*|"(?:[^"\\]|\\.)*"|\b(?:fn|let|return|mut|if|else|pub|mod|match|impl|use|for|in|as|true|false|const|struct|enum|where|self|crate|super)\b|\b(?:u(?:8|16|32|64|size)|i(?:8|16|32|64|size)|bool|str|Option|Result)\b|\b[0-9][0-9_]*(?:u(?:8|16|32|64)|i(?:8|16|32|64))?\b|[A-Za-z_]\w*(?=\()|[<>=!&|+*%\-]+)/g
export function color(code:string):ReactNode{
  return code.split(lexer).map((x,i)=>{
    if(i%2===0)return x
    const type=x.startsWith('//')?'comment':x[0]==='"'?'string':/^[0-9]/.test(x)?'digit':
      /^(?:[ui]\d+|[ui]size|bool|str|Option|Result)$/.test(x)?'type':
      /^[<>=!&|+*%\-]/.test(x)?'op':code.includes(x+'(')?'call':'keyword'
    return <span className={'tok-'+type} key={i}>{x}</span>
  })
}

export function Code({text,span,marks=[],full=false,onLine}:{text:string,span:Span,marks?:Span[],full?:boolean,onLine?:(line:number)=>void}){
  const ref=useRef<HTMLDivElement>(null)
  const lines=text.split('\n')
  const from=full?1:Math.max(1,span.line-1)
  const to=full?lines.length:Math.min(lines.length,span.end_line+1)
  const width=Math.max(2,String(to).length)
  useEffect(()=>{
    const first=ref.current?.querySelector<HTMLElement>('.highlight')
    if(first&&ref.current)ref.current.scrollTop=Math.max(0,first.offsetTop-ref.current.clientHeight/2)
  },[span.line,marks.map(x=>x.line).join(',')])
  return <div className="code-view scroll" ref={ref}>
    {lines.slice(from-1,to).map((txt,i)=>{
      const line=from+i, active=marks.some(s=>line>=s.line&&line<=s.end_line)
      const matched=marks.find(m=>m.line===line&&m.end_line===line&&m.end>m.start)
      let content=color(txt)
      if(matched){
        const bytes=new TextEncoder().encode(txt)
        const start=new TextEncoder().encode([...txt].slice(0,matched.column-1).join('')).length
        const end=start+matched.end-matched.start
        const dec=new TextDecoder()
        content=<>{color(dec.decode(bytes.slice(0,start)))}<mark>{dec.decode(bytes.slice(start,end))}</mark>{color(dec.decode(bytes.slice(end)))}</>
      }
      return <button type="button" key={line} aria-label={'Строка '+line} className={'code-line '+(active?'highlight':'')} disabled={!onLine} onClick={()=>onLine?.(line)}>
        <span className="line-no">{String(line).padStart(width,' ')}</span><code>{txt?content:' '}</code>
      </button>
    })}
  </div>
}

export function Source(){
  const d=useDesk(),n=d.n
  const [full,setFull]=useState(false)
  if(!n)return null
  const loc=d.v.locations.find(l=>l.node===n.id)
  const binding=d.selection.binding
  const sites=d.v.expressions.filter(x=>x.node===n.id&&x.binding===binding&&atPath(d.v,x,d.selection.path))
  const param=binding.startsWith('@')?loc?.parameters[Number(binding.slice(1))]:undefined
  const all=param?[param]:sites.map(x=>x.operator||x.whole)
  const file=all[0]?.file||loc?.function.file||n.implementation?.file||''
  const marks=all.filter(x=>x.file===file)
  let text=d.v.sources[file]??d.draft.manual[n.id]
  if(!loc&&!text)return <Empty title="Ещё нет реализации" desc="После создания блока откройте патч, чтобы увидеть Rust."/>
  const fallback={file,start:0,end:text?.length||0,line:1,end_line:text?.split('\n').length||0,column:1}
  const enclosing=marks.length?d.v.symbols.map(s=>s.span).filter(s=>s.file===file&&s.start<=marks[0].start&&s.end>=marks[0].end)
      .sort((a,b)=>a.end-a.start-(b.end-b.start))[0]:undefined
  const span=enclosing||marks[0]||loc?.function||fallback
  if(!text)text=''
  const line=marks[0]?.line||span.line
  const end=marks[0]?.end_line||span.end_line
  const uri=new URLSearchParams({file,line:String(line),end:String(end)})
  const rev=d.review?.head
  if(boot.offline&&rev&&/^[a-f0-9]{40}$/i.test(rev))uri.set('rev',rev)
  const repo=d.review?.pr?.match(/^https:\/\/github\.com\/([\w.-]+\/[\w.-]+)\/pull\/[0-9]+(?:#(?:discussion_r|pullrequestreview-)\d+)?$/)?.[1]
  const github=repo&&rev&&/^[a-f0-9]{40}$/i.test(rev)?'https://github.com/'+repo+'/blob/'+rev+'/'+file.split('/').map(encodeURIComponent).join('/')+'#L'+line+(end>line?'-L'+end:''):undefined
  return <div className="source-panel">
    <div className="source-top">
      <button className="file-name" onClick={()=>d.setTab('source')} title={file}><span className="rust-dot"/> {file}<small>:{line}</small></button>
      <div className="actions">
        <Icon label="Копировать функцию" action={async()=>{try{await navigator.clipboard.writeText(text.split('\n').slice(span.line-1,span.end_line).join('\n'));d.setToast('Код скопирован')}catch(e){d.fail(e)}}}><Copy/></Icon>
        <Icon label="Развернуть код" action={()=>{void d.showSource(marks[0]||span)}}><Maximize2/></Icon>
        {github&&<a className="icon" aria-label="Открыть в GitHub" title="Открыть в GitHub" href={github} target="_blank" rel="noreferrer"><ArrowUpRight/></a>}
        <a className="icon" aria-label="Открыть в VS Code" title="Открыть в VS Code · требуется расширение CircuitPR" href={'vscode://circuitpr.circuitpr/open?'+uri}><ArrowUpRight/></a>
      </div>
    </div>
    <Code text={text} span={span} full={full} marks={marks} onLine={line=>{
      const l=locate(d.v,file,line)
      if(l.node)d.choose(l.node,l.binding||'',l.path||[],'source')
      else if(d.v.symbols.some(s=>inSpan(s.span,file,line)))d.setToast('Фрагмент вне текущей схемы')
    }}/>
    <div className="source-foot">
      <button className="link" onClick={()=>setFull(!full)}>{full?'Только функция':'Весь файл'}</button>
      {all.length>1&&<small>Связано мест · {all.length}</small>}
    </div>
  </div>
}
