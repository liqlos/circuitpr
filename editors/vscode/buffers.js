'use strict';
const path=require('node:path');
const fs=require('node:fs');
function newTarget(root,file){
  if(typeof file!=='string'||!file||file.includes('\0')||path.isAbsolute(file)||file.split(/[\\/]/).includes('..'))throw Error('Invalid path');
  const base=fs.realpathSync(root), target=path.resolve(base,file);
  let parent=path.dirname(target);
  while(!fs.existsSync(parent)){const next=path.dirname(parent);if(next===parent)throw Error('Invalid parent');parent=next;}
  const rel=path.relative(base,fs.realpathSync(parent));
  if(rel==='..'||rel.startsWith('..'+path.sep)||path.isAbsolute(rel))throw Error('Outside workspace');
  try{fs.lstatSync(target);throw Error('Target exists');}catch(e){if(e.code!=='ENOENT')throw e;}
  return path.join(fs.realpathSync(parent),path.relative(parent,target));
}
// Document snapshots are compared after every asynchronous disk read completes.
async function checkBuffers(root,files,documents,generation,read,newFiles=[]){
  const start=generation();
  const snapshot=()=>documents().filter(d=>d.uri.scheme==='file').map(d=>({
    uri:d.uri.toString(), file:path.resolve(d.uri.fsPath),version:d.version,dirty:d.isDirty,text:d.getText()
  }));
  const before=snapshot();
  const blocked=new Set();
  if(!Array.isArray(newFiles)||newFiles.some(f=>typeof f!=='string'||!files.includes(f)))return [...files];
  const creating=new Set(newFiles);
  for(const file of files){
    try {
      if(creating.has(file)){
        const target=newTarget(root,file);
        if(before.some(d=>d.file===target||d.file===path.resolve(root,file)))blocked.add(file);
        continue;
      }
      const {resolved,bytes}=await read(file);
      const lexical=path.resolve(root,file);
      for(const doc of before){
        if(doc.file!==lexical && doc.file!==resolved)continue;
        if(doc.dirty || !Buffer.from(doc.text,'utf8').equals(bytes))blocked.add(file);
      }
    }catch{blocked.add(file);}
  }
  for(const file of creating){try{newTarget(root,file);}catch{blocked.add(file);}}
  const after=snapshot();
  // An unrelated editor event is harmless if target document snapshots are unchanged.
  if(generation()!==start){
    const equal=(a,b)=>a.uri===b.uri&&a.file===b.file&&a.version===b.version&&a.dirty===b.dirty&&a.text===b.text;
    for(const file of files){
      const target=path.resolve(root,file);
      const a=before.filter(d=>d.file===target), b=after.filter(d=>d.file===target);
      if(a.length!==b.length||a.some(d=>!b.some(e=>equal(d,e))))blocked.add(file);
    }
    // Resolved aliases may have changed during reads. Conservatively block all.
    if(before.some(d=>!after.some(e=>equal(d,e))) || after.some(d=>!before.some(e=>equal(d,e)))) {
      for(const file of files)blocked.add(file);
    }
  }
  return files.filter(f=>blocked.has(f));
}
module.exports={checkBuffers,newTarget};
