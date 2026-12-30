// Build the Blood CLI from pinned, verified inputs. No Cargo or Rust runtime.
import {createHash} from 'node:crypto'
import {execFileSync} from 'node:child_process'
import {cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync,
        renameSync, rmSync, writeFileSync} from 'node:fs'
import {join} from 'node:path'
import {fileURLToPath} from 'node:url'

const root = fileURLToPath(new URL('../', import.meta.url))
const version = '0.0.28'
const hosts = {
  'linux-x64': ['linux-x86_64', '6722f48ec0407017595c0539682077132385607710f1657e3766884a6483365b'],
  'linux-arm64': ['linux-arm64', '657610f36a2c0b04148a651f2f1308f58ef304e11f2991a4b7e0ad2207db1bce'],
  'darwin-arm64': ['macos-arm64', '67037f4b13d6e8eacfd9f320dac2a02f9f6fe393263bed06d02ba281db2d9ee1'],
  'win32-x64': ['windows-x86_64', '096ab95093b94792736121437f43f5eed7a240d14030196c126db79dd1f6aa0b'],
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
    'e17887a617fc51a5b75e21d86ca3c5bb9fe53cf51bafbd142d64c20af16fdb31')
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
