import {type Rule,type Node,type Expr,type Schema,type Port,getRule,getNode,isOp,walkExpr} from '../data'

export type Wire={from:string,to:string,port:string,input:string,owner:string,binding:string,path:number[],signal:string,type:string,unit?:string,editable:boolean}
export type Block={n:Node,x:number,y:number,w:number,h:number,rules:Rule[]}

export function producer(n:Node,s:Schema,e:Expr):{n:Node,p:Port}|undefined{
  const seen=new Set<string>()
  let idx=0
  for(;;){
    if(typeof e==='string'){
      if(seen.has(e))return
      seen.add(e)
      const b=getRule(n,e)
      if(!b)return
      e=b
    }else if(!isOp(e))return
    else if(e.op==='identity')e=e.args[0]
    else if(e.op.startsWith('field:')){idx=Number(e.op.slice(6));e=e.args[0]}
    else if(e.op.startsWith('call:')){
      const block=getNode(s,e.op.slice(5)),p=block?.outputs?.[idx]
      return block&&p?{n:block,p}:undefined
    }else return
  }
}

export function graph(s:Schema){
  const wires:Wire[]=[]
  for(const n of s.nodes){
    const calls=new Set<string>()
    function walk(root:Expr,bind:string,result=false){
      walkExpr(root,(expr,path,parent)=>{
        const call=isOp(expr)&&expr.op.startsWith('call:')
        if(call)calls.add(expr.op.slice(5))
        if(!parent&&!result||parent?.op.startsWith('field:')||parent?.op==='identity')return
        if(typeof expr!=='string'&&!call&&!(isOp(expr)&&expr.op.startsWith('field:')))return
        const src=producer(n,s,expr)
        const dest=parent?.op.startsWith('call:')?getNode(s,parent.op.slice(5)):n
        if(!src||!dest||src.n.id===dest.id)return
        const input=dest===n?bind:dest.inputs[path[path.length-1]]?.id||bind
        const w:Wire={from:src.n.id,to:dest.id,port:src.p.id,input,owner:n.id,binding:bind,path:[...path],signal:typeof expr==='string'?expr:src.p.id,type:src.p.type,unit:src.p.unit,editable:path.length>0}
        if(!wires.some(v=>v.from===w.from&&v.to===w.to&&v.port===w.port&&(w.to===n.id||w.input===v.input)))wires.push(w)
      })
    }
    for(const b of n.bindings??[])walk(b,b.id)
    for(const r of n.results??[])walk(r.ref,r.ref,true)
    for(const id of calls){
      if(id===n.id||wires.some(w=>w.owner===n.id&&w.from===id))continue
      const x=getNode(s,id)
      if(x)wires.push({from:id,to:n.id,owner:n.id,binding:'',path:[],port:'',input:'',signal:'вызов',type:x.outputs?.[0]?.type||'',editable:false})
    }
  }
  const order:Node[]=[]
  const done=new Set<string>()
  while(order.length<s.nodes.length){
    const remaining=s.nodes.filter(n=>!done.has(n.id))
    const n=remaining.find(n=>!wires.some(w=>w.to===n.id&&!done.has(w.from)))??remaining[0]
    order.push(n);done.add(n.id)
  }
  const blocks:Block[]=order.map(n=>{
    const rules=(n.bindings||[]).filter(b=>!(b.op.startsWith('call:')||b.op.startsWith('field:'))).slice(0,4)
    return {n,x:0,y:0,w:306,h:118+Math.max(1,rules.length)*27,rules}
  })
  const cols=blocks.length===1?1:blocks.length<=4?2:Math.min(5,Math.ceil(Math.sqrt(blocks.length)))
  let y=0
  for(let i=0;i<blocks.length;i+=cols){
    const row=blocks.slice(i,i+cols)
    const height=Math.max(...row.map(b=>b.h))
    row.forEach((b,j)=>{
      b.x=(i/cols%2?cols-j-1:j)*414;b.y=y+(height-b.h)/2
      if(b.n.position)[b.x,b.y]=b.n.position
    })
    y+=height+101
  }
  return {blocks,wires}
}

export function route(a:Block,b:Block,index=0,total=1){
  const x=a.x+a.w/2,y=a.y+a.h/2,u=b.x+b.w/2,v=b.y+b.h/2
  const dx=u-x,dy=v-y
  let sx=x,sy=y,ex=u,ey=v
  const offset=(index-(total-1)/2)*37
  const horizontal=Math.abs(dy)<(a.h+b.h)/2+32||Math.abs(dx)>Math.abs(dy)*1.85
  if(horizontal){
    sx+=Math.sign(dx)*a.w/2;ex-=Math.sign(dx)*b.w/2;sy+=offset;ey+=offset
  }else{
    sy+=Math.sign(dy)*a.h/2;ey-=Math.sign(dy)*b.h/2
    const shift=Math.abs(dx)>a.w*.5?Math.sign(dx)*a.w*.33:0
    sx+=shift+offset;ex-=shift-offset
  }
  const mx=(sx+ex)/2,my=(sy+ey)/2
  const path=horizontal?`M${sx},${sy} C${mx},${sy} ${mx},${ey} ${ex},${ey}`:`M${sx},${sy} C${sx},${my} ${ex},${my} ${ex},${ey}`
  return {sx,sy,ex,ey,mx,my,path}
}

export function signals(s:Schema,w:Wire){
  const n=getNode(s,w.owner)!
  const available:{name:string,type:string,unit?:string,source?:string,port?:string}[]=n.inputs.map(p=>({name:p.id,type:p.type,unit:p.unit}))
  for(const b of n.bindings||[]){
    if(b.id===w.binding)break
    const p=producer(n,s,b.id)
    if(p&&(p.n.outputs?.length===1||b.op.startsWith('field:')))available.push({name:b.id,type:p.p.type,unit:p.p.unit,source:p.n.id,port:p.p.id})
  }
  return available
}
