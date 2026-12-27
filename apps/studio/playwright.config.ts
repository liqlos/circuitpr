import {defineConfig} from '@playwright/test'
import {existsSync} from 'node:fs'

const local='/Applications/Google Chrome.app/Contents/MacOS/Google Chrome'
export default defineConfig({
  testDir:'./tests',timeout:45000,workers:2,fullyParallel:true,retries:0,reporter:'list',
  expect:{timeout:12000},
  use:{viewport:{width:1440,height:900},screenshot:'only-on-failure',
    launchOptions:{executablePath:process.env.CHROME_PATH||(existsSync(local)?local:undefined)}}
})
