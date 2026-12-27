'use strict';
const vscode = require('vscode');
const cp = require('node:child_process');
const path = require('node:path');
const readline = require('node:readline');
const fs = require('node:fs/promises');
const {checkBuffers} = require('./buffers');
const {inside,endpoint,location} = require('./core');
const processes = new Map();
function git(root,args) {
  return new Promise((resolve,reject)=>cp.execFile('git',['-C',root,...args],{maxBuffer: Infinity,timeout:10000},(e,out)=>e?reject(e):resolve(out)));
}
async function server(root) {
  if (processes.has(root)) return processes.get(root).ready;
  const binary = vscode.workspace.getConfiguration('circuitpr',vscode.Uri.file(root)).get('binary','circuit');
  const child = cp.spawn(binary,['ui','--root',root,'--no-open','--port','0','--editor'],{cwd:root,stdio:['pipe','pipe','pipe'],shell:false});
  let finish;
  const ready = new Promise((resolve,reject)=>{
    let done=false;
    const timer=setTimeout(()=>{fail(Error('CircuitPR startup timed out'));child.kill();},15000);
    function fail(e){if(!done){done=true;clearTimeout(timer);reject(e);}}
    finish=fail;
    const lines=readline.createInterface({input:child.stdout});
    lines.on('line',line=>{
      if(line.startsWith('CIRCUIT_CHECK=')){
        void checkRequest(root,child,line.slice('CIRCUIT_CHECK='.length));
        return;
      }
      const url=endpoint(line);
      if(url&&!done){done=true;clearTimeout(timer);resolve(url);}
    });
    child.stderr.resume();
    child.once('error',fail);
    child.once('exit',()=>fail(Error('CircuitPR exited before starting')));
  });
  processes.set(root,{child,ready});
  const clear=()=>{if(processes.get(root)?.child===child)processes.delete(root);};
  child.once('exit',clear);child.once('error',clear);
  try{return await ready;}catch(e){clear();throw e;}
}
async function checkRequest(root,child,payload){
  let request;
  try {
    request=JSON.parse(payload);
    if(typeof request.id!=='string'||!Array.isArray(request.files)||request.files.some(f=>typeof f!=='string')||(request.new_files!==undefined&&(!Array.isArray(request.new_files)||request.new_files.some(f=>typeof f!=='string'||!request.files.includes(f)))))throw Error('Invalid editor request');
  } catch { child.kill(); return; }
  let changed=0;
  const subscriptions=[
    vscode.workspace.onDidChangeTextDocument(()=>changed++),
    vscode.workspace.onDidOpenTextDocument(()=>changed++),
    vscode.workspace.onDidCloseTextDocument(()=>changed++)
  ];
  let blocked;
  try {
    blocked=await checkBuffers(root,request.files,()=>vscode.workspace.textDocuments,()=>changed,async file=>{
      const resolved=inside(root,file);
      return {resolved,bytes:await fs.readFile(resolved)};
    },request.new_files||[]);
  } catch {blocked=request.files;}
  finally {for(const s of subscriptions)s.dispose();}
  if(blocked.length)void vscode.window.showWarningMessage('CircuitPR остановил изменение файлов с несохранённым или неизвестным состоянием. Сохраните или закройте буферы и повторите просмотр.');
  if(!child.stdin.destroyed)child.stdin.write(JSON.stringify({id:request.id,blocked})+'\n',()=>{});
}
async function show(){
  const ed=vscode.window.activeTextEditor;
  if(!ed || ed.document.uri.scheme!=='file') throw Error('Open a Rust file first');
  const folder=vscode.workspace.getWorkspaceFolder(ed.document.uri);
  if(!folder) throw Error('Open a workspace folder first');
  const root=folder.uri.fsPath;
  const file=path.relative(root,ed.document.uri.fsPath).split(path.sep).join('/');
  inside(root,file);
  if(ed.document.isDirty) {
    const choice=await vscode.window.showWarningMessage('CircuitPR reads files from disk. Unsaved changes are not included.','Save','Open disk version');
    if(!choice)return;
    if(choice==='Save' && !(await ed.document.save()))return;
  }
  const url=await server(root);
  const dest=new URL(url);dest.searchParams.set('file',file);dest.searchParams.set('line',String(ed.selection.active.line+1));
  await vscode.env.openExternal(vscode.Uri.parse(dest.toString()));
}
async function navigate(uri){
  if(uri.authority!=='circuitpr.circuitpr'||uri.path!=='/open')return;
  const loc=location(new URLSearchParams(uri.query));
  const matches=[];
  for(const f of vscode.workspace.workspaceFolders||[]){
    if(f.uri.scheme!=='file')continue;
    try{matches.push({root:f.uri.fsPath,file:inside(f.uri.fsPath,loc.file)});}catch{}
  }
  if(matches.length!==1)throw Error('File must identify exactly one workspace file');
  const {root,file}=matches[0];
  const doc=await vscode.workspace.openTextDocument(vscode.Uri.file(file));
  let historical=false;
  if(loc.rev){
    if(!/^[0-9a-f]{40}$/i.test(loc.rev))throw Error('Revision must be a full commit hash');
    const rel=path.relative(root,file).split(path.sep).join('/');
    const source=await git(root,['show',loc.rev+':'+rel]);
    historical=doc.isDirty || doc.getText()!==source;
    if(historical){
      const preview=await vscode.workspace.openTextDocument({content:source,language:doc.languageId});
      return vscode.window.showTextDocument(preview,{selection:range(preview,loc)});
    }
  }
  if(doc.isDirty)throw Error('Save or revert the buffer before navigating without a revision');
  return vscode.window.showTextDocument(doc,{selection:range(doc,loc)});
}
function range(doc,loc){
  const start=Math.min(loc.line-1,doc.lineCount-1), end=Math.min(loc.end-1,doc.lineCount-1);
  return new vscode.Range(start,0,end,doc.lineAt(end).text.length);
}
function activate(context){
  const report=f=>async(...args)=>{try{await f(...args);}catch(e){vscode.window.showErrorMessage('CircuitPR: '+e.message);}};
  context.subscriptions.push(vscode.commands.registerCommand('circuitpr.show',report(show)),vscode.window.registerUriHandler({handleUri:report(navigate)}),{dispose:()=>{for(const p of processes.values())p.child.kill();processes.clear();}});
}
module.exports={activate};
