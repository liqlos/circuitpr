import {test,expect} from '@playwright/test'
import {execFileSync,spawnSync} from 'node:child_process'
import {join,resolve} from 'node:path'
import {mkdirSync,writeFileSync} from 'node:fs'
import {pathToFileURL} from 'node:url'

const bin=resolve(process.env.CIRCUIT_BIN||'../../target/debug/circuit')
const sample=resolve('../../examples/payouts')

test('offline return to review preserves the event, exact lines and missing counterpart',async({page},info)=>{
  const path=info.outputPath('sample')
  mkdirSync(path,{recursive:true})
  const git=(...args:string[])=>execFileSync('git',args,{cwd:path,encoding:'utf8'}).trim()
  function commit(text:string){
    writeFileSync(join(path,'checks.rs'),text)
    git('add','.')
    git('commit','-qm','version')
    return git('rev-parse','HEAD')
  }
  git('init','-q')
  git('config','user.name','Circuit test')
  git('config','user.email','test@example.invalid')
  const base=commit('fn earlier() {}\n')
  const seen=commit('fn before() {\n    map.reserve(100);\n    assert!(map.capacity() >= 100);\n}\n')
  const head=commit('fn after() {\n    map.spawn(0);\n    assert_eq!(map.capacity(), 3);\n}\n')
  const note='</script><b>Пример</b>'
  const observations=info.outputPath('data.json'),file=info.outputPath('page.html')
  writeFileSync(observations,JSON.stringify({scope:note,base:seen,head,columns:['Идентификатор'],rows:[['A']]}))
  const url='https://github.com/example/lib/pull/72'
  execFileSync(bin,['-C',path,'review','--base',base,'--since',seen,'--head',head,'--pr',url,
    '--review-event','pullrequestreview-93','--observations',observations,'--html',file,'--brief'])
  const external:string[]=[]
  page.on('request',r=>{if(/^https?:/.test(r.url()))external.push(r.url())})
  await page.goto(pathToFileURL(file).href)
  await expect(page.locator('.read-meta a')).toHaveAttribute('href',url+'#pullrequestreview-93')
  await expect(page.locator('.read-caption')).toContainText(note)
  await page.getByRole('button',{name:'Изменения',exact:true}).click()
  await expect(page.locator('.read-assertions')).toContainText('map.reserve(100)')
  for(const [i,sha] of [seen,head].entries()){
    await page.getByRole('button',{name:'checks.rs:3'}).nth(i).click()
    await expect(page.locator('dialog a')).toHaveAttribute('href','https://github.com/example/lib/blob/'+sha+'/checks.rs#L3')
    await page.keyboard.press('Escape')
  }
  await page.locator('.read-assertions .read-test-name').last().click()
  await expect(page.locator('.read-paths h2')).toHaveText('after')
  await page.getByRole('button',{name:'До · 1'}).click()
  await expect(page.locator('.read-empty')).toBeVisible()
  await expect(page.locator('.read-trace')).toHaveCount(0)
  await page.getByRole('button',{name:'После · 1'}).click()
  await expect(page.locator('.read-paths h2')).toHaveText('after')
  expect(external).toEqual([])
})

test('proposal distinguishes transfer to the next payment from the current rule',async({page},info)=>{
  const file=info.outputPath('proposal.html')
  mkdirSync(info.outputDir,{recursive:true})
  const input=JSON.stringify({changes:[{op:'set',node:'fees::quote',binding:'upper',formula:'amount > 5000000'}]})
  execFileSync(bin,['-C',sample,'sync','--changes','-','--brief','--html',file,
    '--expect',join(sample,'examples/fee-boundary.json')],{input})
  await page.goto(pathToFileURL(file).href)
  await expect(page.locator('.sheet-request summary')).toContainText('3 из 3')
  await page.locator('.sheet-transfer summary').click()
  const proof=page.locator('.sheet-transfer')
  await expect(proof).toContainText('Заявка 2')
  await expect(proof).toContainText('перенесённое значение')
  await expect(proof).toContainText('Новое правило с прежним входом')
  await expect(proof).toContainText('Старое правило с новым входом')
  await expect(page.getByRole('button',{name:'Патч',exact:true})).toHaveCount(0)
})

test('both decision changes and a downstream panic remain visible despite correspondence',async({page},info)=>{
  const file=info.outputPath('quota.html')
  mkdirSync(info.outputDir,{recursive:true})
  const input=JSON.stringify({changes:[{op:'set',node:'limits::allows',binding:'result',formula:'if(requested == remaining, false, true)'}]})
  execFileSync(bin,['-C',sample,'sync','--changes','-','--brief','--html',file],{input})
  await page.goto(pathToFileURL(file).href)
  await expect(page.locator('.verdict')).toContainText('совпадают')
  await expect(page.locator('.sheet-risk')).toContainText('0 − 1 вне диапазона u32')
  await expect(page.locator('.sheet-probe')).toContainText('Нет → Да')
  await expect(page.locator('.sheet-probe')).toContainText('К выплате = 1, Доступная квота = 0')
  await page.locator('.sheet-probe').click()
  const previous=await page.locator('.changed-value del').allTextContents()
  expect(previous.sort()).toEqual(['Да','Нет'])
  await page.getByRole('button',{name:'Показать на схеме'}).click()
  await expect(page.locator('.sheet .hint.warning').first()).toContainText('Паника')
  await expect(page.locator('.sheet-risk')).toContainText('15 001')
  await expect(page.locator('.sheet-risk')).toContainText('квота = 0')
})

test('a missing ? separates Rust from the waiting and error paths of a method',async({page},info)=>{
  const root=info.outputPath('flush')
  mkdirSync(join(root,'src'),{recursive:true})
  const source=join(root,'src/lib.rs')
  const method=[
    'impl Buffer {',
    '    async fn flush(&mut self) -> Result<(),Error> {',
    '        if self.dirty {',
    '            send().await?;',
    '            self.dirty = false;',
    '        }',
    '        Ok(())',
    '    }',
    '}',
  ].join('\n')
  writeFileSync(source,method)
  execFileSync(bin,['-C',root,'lift','--trace','--entry','src/lib.rs#Buffer::flush','--out',join(root,'circuit.json')])
  writeFileSync(source,method.replace('await?','await'))
  const file=info.outputPath('flush.html')
  execFileSync(bin,['-C',root,'verify','--html',file])
  await page.goto(pathToFileURL(file).href)
  const lanes=page.locator('.actions-lanes section')
  await expect(lanes.first()).toContainText('Функция завершается досрочно')
  await expect(lanes.first()).not.toContainText('self.dirty = false')
  await expect(lanes.last()).toContainText('self.dirty = false')
  await expect(lanes.last()).toContainText('Ok(())')
  await expect(page.locator('.source-panel')).not.toBeVisible()
  const click=(name:string)=>page.getByRole('button',{name,exact:true}).click()
  await click('Ещё нет')
  await expect(page.locator('.actions-body')).toContainText('Pending')
  await expect(page.locator('.actions-body')).not.toContainText('self.dirty = false')
  await click('Повторить опрос')
  await expect(page.locator('.actions-body').getByText('send()',{exact:true})).toHaveCount(1)
  await expect(lanes.last()).toContainText('self.dirty = false')
  await click('Нет')
  await expect(lanes).toHaveCount(0)
  await expect(page.locator('.actions-body')).not.toContainText('send()')
  await click('К расхождению')
  await click('Открыть код')
  await expect(page.locator('.source-panel .file-name')).toContainText('src/lib.rs:5')
  await expect(page.locator('.source-panel .highlight')).toContainText('self.dirty = false')
})

test('the schema and the observed Rust result stay aligned with their inputs',async({page},info)=>{
  const root=info.outputPath('edge')
  mkdirSync(join(root,'src'),{recursive:true})
  writeFileSync(join(root,'Cargo.toml'),"[package]\nname='edge'\nversion='0.1.0'\nedition='2024'\n[workspace]\n")
  writeFileSync(join(root,'src/lib.rs'),"pub fn right(x:u16,w:u16)->u16 { x.wrapping_add(w) }\n")
  execFileSync('cargo',['generate-lockfile','--offline'],{cwd:root})
  writeFileSync(join(root,'circuit.json'),JSON.stringify({
    format:6,entry:'right',nodes:[{
      id:'right',kind:'pure',inputs:[{id:'x',type:'u16'},{id:'w',type:'u16'}],
      bindings:[{id:'edge',op:'add_saturating',args:['x','w']}],
      results:[{ref:'edge'}],outputs:[{id:'edge',type:'u16'}],
      implementation:{mode:'bound',symbol:'right',file:'src/lib.rs'},
    }],
    scenarios:[{node:'right',name:'Метки',rows:[[10,2],[65535,1],[0,4],[1,5]].map(([x,w])=>({x:{u16:x},w:{u16:w}}))}],
  }))
  const file=info.outputPath('edge.html')
  execFileSync(bin,['-C',root,'verify','--mir','--native','--html',file])
  await page.goto(pathToFileURL(file).href)
  await expect(page.locator('[data-port="edge"] .cell')).toHaveText(['12',/65\s*535/])
  await expect(page.locator('.native-result .cell')).toHaveText(['12','0'])
  await expect(page.locator('.native-result .unequal')).toHaveText('0')
  await page.getByRole('button',{name:'Следующие шаги'}).click()
  await expect(page.locator('[data-port="edge"] .cell')).toHaveText(['4','6'])
  await expect(page.locator('.native-result')).toHaveCount(0)
})

test('a proved observation never hides an output mismatch or an undefined observation',async({page},info)=>{
  const root=info.outputPath('swap')
  mkdirSync(join(root,'src'),{recursive:true})
  writeFileSync(join(root,'Cargo.toml'),"[package]\nname='swap'\nversion='0.1.0'\nedition='2024'\n[workspace]\n")
  writeFileSync(join(root,'src/lib.rs'),"pub fn flip(x:u8,y:u8)->(u8,u8) { (y,x) }\n")
  execFileSync('cargo',['generate-lockfile','--offline'],{cwd:root})
  const spec={
    format:6,entry:'flip',nodes:[{
      id:'flip',kind:'pure',inputs:[{id:'x',type:'u8'},{id:'y',type:'u8'}],
      results:[{ref:'x'},{ref:'y'}],outputs:[{id:'a',type:'u8'},{id:'b',type:'u8'}],
      observe:{Сумма:{op:'add_wrapping',args:['a','b']},Первая:'a',Разность:{op:'sub_exact',args:['a','b']}},
      implementation:{mode:'bound',symbol:'flip',file:'src/lib.rs'},
    }],
    scenarios:[{node:'flip',name:'Примеры',rows:[{x:{u8:1},y:{u8:7}},{x:{u8:3},y:{u8:3}}]}],
  }
  writeFileSync(join(root,'circuit.json'),JSON.stringify(spec))
  const file=info.outputPath('swap.html')
  const report=spawnSync(bin,['-C',root,'verify','--mir','--native','--strict','--json','--html',file],{encoding:'utf8'})
  expect(report.status,report.stderr).toBe(1)
  const [check]=JSON.parse(report.stdout).checks
  expect(check.status).toBe('refuted')
  expect(check.observables).toEqual(expect.arrayContaining([
    expect.objectContaining({name:'Сумма',status:'proved'}),
    expect.objectContaining({name:'Первая',status:'refuted',witness:expect.anything()}),
    expect.objectContaining({name:'Разность',status:'open'}),
  ]))
  await page.goto(pathToFileURL(file).href)
  await expect(page.locator('[data-port="a"] .cell')).toHaveText(['1','7','3','3'])
  await expect(page.locator('.native-result .unequal')).toHaveText(['7','1'])
  await page.getByRole('button',{name:'Сумма · совпадает на всех входах'}).click()
  await page.locator('.evidence summary').filter({hasText:'Сумма · совпадает'}).first().click()
  await expect(page.locator('.evidence')).toContainText('add_wrapping')
  spec.nodes[0].observe.Первая='x'
  writeFileSync(join(root,'circuit.json'),JSON.stringify(spec))
  const invalid=spawnSync(bin,['-C',root,'verify','--strict','--json'],{encoding:'utf8'})
  expect(invalid.status).toBe(3)
  expect(JSON.parse(invalid.stdout).checks[0].reason).toContain('Первая')
})

test('a zero buffer is distinct from no buffer in a no_std library',async({page},info)=>{
  const root=info.outputPath('buffers')
  mkdirSync(join(root,'src'),{recursive:true})
  writeFileSync(join(root,'Cargo.toml'),"[package]\nname='buffers'\nversion='0.1.0'\nedition='2024'\n[workspace]\n")
  writeFileSync(join(root,'src/lib.rs'),[
    '#![no_std]',
    'pub fn first(n:u8)->Option<usize>{(n==0).then_some(n as usize)}',
    'pub fn wide(n:u64)->Option<usize>{(n>0).then_some(n as usize)}',
    '#[cfg(any())] pub fn absent(n:u8)->Option<u8>{Some(n)}',
  ].join('\n'))
  execFileSync('cargo',['generate-lockfile','--offline'],{cwd:root})
  const spec=JSON.parse(execFileSync(bin,['-C',root,'lift','--mir','--entry','first','--entry','wide','--entry','absent'],{encoding:'utf8'}))
  expect(spec.nodes.map((n:{kind:string})=>n.kind)).toEqual(['pure','pure','opaque'])
  const width=execFileSync('rustc',['--print','cfg'],{encoding:'utf8'}).match(/target_pointer_width="(\d+)"/)?.[1]
  expect(spec.nodes[1].outputs[1]).toMatchObject({id:'variant.some',type:'u'+width})
  spec.nodes=spec.nodes.slice(0,2)
  spec.scenarios=[
    {node:'first',name:'Буфер',rows:[{n:{u8:0}},{n:{u8:1}}]},
    {node:'wide',name:'Ширина',rows:[{n:{u64:'0'}},{n:{u64:'9223372036854775808'}}]},
  ]
  writeFileSync(join(root,'circuit.json'),JSON.stringify(spec))
  const file=info.outputPath('buffers.html')
  const report=JSON.parse(execFileSync(bin,['-C',root,'verify','--mir','--release','--native','--strict','--json','--html',file],{encoding:'utf8'}))
  for(const id of ['first','wide']){
    const check=report.checks.find((c:{node:string})=>c.node===id)
    expect(check.native.observations.map((r:{differs:boolean})=>r.differs)).toEqual([false,false])
  }
  await page.goto(pathToFileURL(file).href)
  await expect(page.locator('[data-port="variant.is_some"] .cell')).toHaveText(['Да','Нет'])
  await expect(page.locator('[data-port="variant.some"] .cell')).toHaveText(['0','—'])
})
