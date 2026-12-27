const test=require('node:test'), assert=require('node:assert/strict'), fs=require('node:fs'), os=require('node:os'),path=require('node:path');
const {inside,endpoint,location}=require('./core');
test('only loopback endpoints',()=>{assert.equal(endpoint('CIRCUIT_URL=http://127.0.0.1:1234/').port,'1234');for(const x of ['http://evil:1234/','http://127.0.0.1.evil:1234/','http://127.0.0.1:1234/?token=x','http://127.0.0.1:99999/'])assert.equal(endpoint('CIRCUIT_URL='+x),null);});
test('workspace traversal and symlinks',()=>{const dir=fs.mkdtempSync(path.join(os.tmpdir(),'circuit-'));try{fs.mkdirSync(path.join(dir,'root'));fs.writeFileSync(path.join(dir,'outside'),'x');fs.symlinkSync('../outside',path.join(dir,'root','link'));assert.throws(()=>inside(path.join(dir,'root'),'../outside'));assert.throws(()=>inside(path.join(dir,'root'),'link'));}finally{fs.rmSync(dir,{recursive:true,force:true});}});
test('line validation',()=>{assert.equal(location(new URLSearchParams('file=x&line=2&end=4')).end,4);assert.throws(()=>location(new URLSearchParams('line=0')));assert.throws(()=>location(new URLSearchParams('line=5&end=2')));});
const {checkBuffers}=require('./buffers');
test('editor blocks dirty, changed, unreadable and mismatched documents',async()=>{
  const root=process.cwd(), file='src/a.rs';
  const doc={uri:{scheme:'file',fsPath:path.join(root,file),toString(){return this.fsPath;}},version:1,isDirty:false,getText(){return 'abc';}};
  const read=async()=>({resolved:path.join(root,file),bytes:Buffer.from('abc')});
  assert.deepEqual(await checkBuffers(root,[file],()=>[doc],()=>0,read),[]);
  doc.isDirty=true;
  assert.deepEqual(await checkBuffers(root,[file],()=>[doc],()=>0,read),[file]);
  doc.isDirty=false;
  assert.deepEqual(await checkBuffers(root,[file],()=>[doc],()=>0,async()=>({resolved:path.join(root,file),bytes:Buffer.from('other')})),[file]);
  assert.deepEqual(await checkBuffers(root,[file],()=>[doc],()=>0,async()=>{throw Error('read');}),[file]);
  let gen=0;
  assert.deepEqual(await checkBuffers(root,[file],()=>[doc],()=>gen,async()=>{doc.version++;gen++;return read();}),[file]);
});
test('new files require an absent safe path and no open document',async()=>{
  const root=fs.mkdtempSync(path.join(os.tmpdir(),'circuit-new-'));
  try {
    const read=async()=>{throw Error('unexpected read');};
    assert.deepEqual(await checkBuffers(root,['src/new.rs'],()=>[],()=>0,read,['src/new.rs']),[]);
    fs.writeFileSync(path.join(root,'existing.rs'),'x');
    assert.deepEqual(await checkBuffers(root,['existing.rs'],()=>[],()=>0,read,['existing.rs']),['existing.rs']);
    const doc={uri:{scheme:'file',fsPath:path.join(root,'new.rs'),toString(){return this.fsPath;}},version:1,isDirty:true,getText(){return '';}};
    assert.deepEqual(await checkBuffers(root,['new.rs'],()=>[doc],()=>0,read,['new.rs']),['new.rs']);
    fs.symlinkSync(os.tmpdir(),path.join(root,'outside'));
    assert.deepEqual(await checkBuffers(root,['outside/new.rs'],()=>[],()=>0,read,['outside/new.rs']),['outside/new.rs']);
    assert.deepEqual(await checkBuffers(root,['new.rs'],()=>[],()=>0,read,['other.rs']),['new.rs']);
  } finally {fs.rmSync(root,{recursive:true,force:true});}
});
