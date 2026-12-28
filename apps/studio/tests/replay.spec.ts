import {test,expect} from '@playwright/test'
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs'
import {pathToFileURL} from 'node:url'

test('public replay shows outcomes, source revisions and inspection navigation',async({page},info)=>{
  mkdirSync(info.outputDir,{recursive:true})
  const file=info.outputPath('replay.html')
  const out={kind:'returned',value:'Ok(1)',path:'src/lib.rs',line:12,symbol:'parse'}
  const reading={title:'A public change',pr:'https://github.com/example/lib/pull/12',base:'a'.repeat(40),head:'b'.repeat(40),before:[],after:[],shifts:[],assertions:{before:[],after:[]},files:[],checks:[],replay:{base:'a'.repeat(40),head:'b'.repeat(40),package:'example',toolchain:'rustc',target:'host',tried:2,notes:[],witness:{call:'parse(0)',program:'fn main() {}',before:out,after:{...out,kind:'panic',value:'failure'}}}}
  const html=readFileSync('dist/index.html','utf8').replace('<head>','<head><script id="circuit-data" type="application/json">'+JSON.stringify({reading})+'</script>')
  writeFileSync(file,html)
  await page.goto(pathToFileURL(file).href)
  await expect(page.getByRole('heading',{name:'A public change'})).toBeVisible()
  await expect(page.getByText('Panicked',{exact:true})).toBeVisible()
  await expect(page.locator('.replay-result a').first()).toHaveAttribute('href','https://github.com/example/lib/blob/'+'a'.repeat(40)+'/src/lib.rs#L12')
  await page.getByText('Rust program',{exact:true}).click()
  await expect(page.getByText('fn main() {}')).toBeVisible()
  await page.getByRole('button',{name:'Inspect changes'}).click()
  await page.getByRole('button',{name:'Public comparison'}).click()
  await expect(page.getByText('Returned',{exact:true})).toBeVisible()
})
