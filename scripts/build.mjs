// Build the Blood CLI from pinned, verified inputs. No Cargo or Rust runtime.
import {createHash} from 'node:crypto'
import {execFileSync} from 'node:child_process'
import {cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync,
        renameSync, rmSync, writeFileSync} from 'node:fs'
import {join} from 'node:path'
import {fileURLToPath} from 'node:url'

const root = fileURLToPath(new URL('../', import.meta.url))
const version = '0.0.26'
const hosts = {
  'linux-x64': ['linux-x86_64', '48d8559540831112ae35d5699db990eec5176566eee8e3ac29505fd34e62c1e6'],
  'linux-arm64': ['linux-arm64', '5dfb7513c951b806aa32caf6c2bfedefd07e509571634624f5f27062ad219870'],
  'darwin-arm64': ['macos-arm64', 'd057a989731a975d68da322a5cee546b72dff5a0553ae9a7df0bf3cdbe2bf028'],
  'win32-x64': ['windows-x86_64', '99ce754484151e748bb0a02d67c5e2889c25ba56f1b1a805a28bc4d96d3f3cbb'],
}
const key = process.platform + '-' + process.arch
if (!Object.hasOwn(hosts, key)) throw Error('No pinned Blood compiler for ' + key)
const [host, digest] = hosts[key]
const windows = process.platform === 'win32'
const suffix = windows ? '.exe' : ''
const out = join(root, 'target/blood')
const cache = join(root, 'target/cache')
mkdirSync(out, {recursive:true})
mkdirSync(cache, {recursive:true})
const temp = mkdtempSync(join(out, 'build-'))
const run = (cmd,...args) => execFileSync(cmd,args,{
  cwd:temp, stdio:'inherit', env:{...process.env, BLOOD_OFFLINE:'1'}
})

function archive(name, url, expected) {
  const cached = join(cache,name)
  const path = existsSync(cached) ? cached : join(temp,name)
  if (path !== cached) run('curl','-fsSL','--retry','3',url,'-o',path)
  const hash = createHash('sha256').update(readFileSync(path)).digest('hex')
  if (hash !== expected) throw Error('SHA-256 mismatch for '+path+' (received '+hash+')')
  if (path !== cached) renameSync(path,cached)
  return cached
}

try {
  const name = 'blood-'+version+'-'+host+(windows ? '.zip' : '.tar.gz')
  const compiler = archive(name,'https://github.com/anomalyco/blood/releases/download/v'+version+'/'+name,digest)
  const sources = archive('blood-'+version+'-src.tar.gz',
    'https://codeload.github.com/anomalyco/blood/tar.gz/refs/tags/v'+version,
    '9f8c3d6cc20dab58c10172449c97c37328db9f6a08522da2ee43ab48b96d862b')
  for (const dir of ['tool','native','pkg']) mkdirSync(join(temp,dir))
  run('tar','xf',compiler,'-C','tool')
  const packages = ['md','html','ansi','syntax','mermaid','toml','color','xml']
  run('tar','xf',sources,'--strip-components=1',...packages.map(p=>'blood-'+version+'/pkg/'+p))
  for (const file of readdirSync(join(root,'blood'))) {
    if (file.endsWith('.blood')) cpSync(join(root,'blood',file),join(temp,'native',file))
  }
  writeFileSync(join(temp,'workspace.blood'),'Workspace { members: ["pkg/*", "native"] }\n')
  run(process.execPath,join(root,'blood/generate.mjs'),root,join(temp,'native'))
  const blood = join(temp,'tool',windows ? 'bin/blood.exe' : 'blood')
  run(blood,'--version')
  run(blood,'check','native/')
  const bin = 'blodbok'+suffix
  run(blood,'build','native.main','--release','--opt','s','-o',bin)
  if (!windows) run('strip',process.platform === 'darwin' ? '-x' : '--strip-all',bin)
  run(join(temp,bin),'--version')
  for (const file of ['LICENSE','THIRD-PARTY-NOTICES.md','UNICODE-LICENSE.txt']) {
    cpSync(join(temp,'tool',file),join(out,'BLOOD-'+file))
  }
  renameSync(join(temp,bin),join(out,bin))
  console.log('Built '+join(out,bin))
} finally {
  rmSync(temp,{recursive:true,force:true})
}
