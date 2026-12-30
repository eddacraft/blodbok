// Compare complete rebuilds. Copy only site inputs and never use the project's dist.
import {execFileSync} from 'node:child_process'
import {cpSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync} from 'node:fs'
import {tmpdir} from 'node:os'
import {join, resolve} from 'node:path'
import assert from 'node:assert/strict'

const input = resolve(process.argv[2] || 'example')
const exe = process.platform === 'win32' ? 'blodbok.exe' : 'blodbok'
const work = mkdtempSync(join(tmpdir(),'blodbok-pair-'))
const drivers = ['release','blood'].map(dir => {
  const bin = resolve('target',dir,exe)
  const cwd = join(work,dir)
  return {bin, cwd, output:join(cwd,'dist'), ms:[],
    build:()=>execFileSync(bin,['build'],{cwd,stdio:'pipe',timeout:30000})}
})

function compare() {
  const [a,b] = drivers.map(d=>d.output)
  const files = dir => readdirSync(dir,{recursive:true}).filter(p=>statSync(join(dir,p)).isFile()).sort()
  const paths = files(a)
  assert.deepEqual(files(b),paths)
  const read = (dir,p) => readFileSync(join(dir,p))
  const index = 'assets/search.json'
  const targets = dir => JSON.parse(read(dir,index)).map(([path,title,section,,group])=>[path,title,section,group])
  const rows = targets(a)
  assert(rows.length)
  assert.deepEqual(targets(b),rows)
  for (const [url] of rows) {
    const [route,hash] = url.split('#')
    for (const dir of [a,b]) {
      const html = read(dir,route+'index.html')
      if (hash) assert(html.includes('id="'+hash+'"'),url)
    }
  }
  for (const file of paths) {
    if (file.endsWith('.html') || file.replaceAll('\\','/') === index) continue
    if (/^assets[/\\]diagram-\d+\.svg$/.test(file)) {
      for (const dir of [a,b]) assert(read(dir,file).includes('<svg'))
    } else assert(read(a,file).equals(read(b,file)),file)
  }
  return {files:paths.length,searchTargets:rows.length}
}

try {
  for (const d of drivers) {
    mkdirSync(d.cwd)
    for (const name of ['blodbok.toml','docs']) cpSync(join(input,name),join(d.cwd,name),{recursive:true})
    d.build()
  }
  const before = compare()
  for (let n=-5;n<51;n++) {
    for (const d of n%2 ? [...drivers].reverse() : drivers) {
      const start = process.hrtime.bigint()
      d.build()
      if (n>=0) d.ms.push(Number(process.hrtime.bigint()-start)/1e6)
    }
  }
  assert.deepEqual(compare(),before)
  const results = drivers.map(({bin,ms}) => {
    const sorted = [...ms].sort((a,b)=>a-b)
    return {version:execFileSync(bin,['--version'],{encoding:'utf8'}).trim(), bytes:statSync(bin).size,
            medianMs:sorted[25], p95Ms:sorted[48], ms}
  })
  console.log(JSON.stringify({...before,results},null,2))
} finally {
  rmSync(work,{recursive:true,force:true})
}
