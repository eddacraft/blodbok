// Build the Blood CLI from pinned, verified inputs. No Cargo or Rust runtime.
import {createHash} from 'node:crypto'
import {execFileSync} from 'node:child_process'
import {cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync,
        renameSync, rmSync, writeFileSync} from 'node:fs'
import {join} from 'node:path'
import {fileURLToPath} from 'node:url'

const root = fileURLToPath(new URL('../', import.meta.url))
const version = '0.0.30'
const hosts = {
  'linux-x64': ['linux-x86_64', '634709a5df3dcea0b6922ad6d48c426cfe92987f1457c4a13e678ab4915cf1ab'],
  'linux-arm64': ['linux-arm64', 'db755c912a1de54152ba1cb7bebcc0cf7266356416df4f29e650df3bae96a387'],
  'darwin-arm64': ['macos-arm64', '302e8fa1c7cdf15822870f8c4577eb7fd1f4796f06beedba6f545f2ac55007ed'],
  'win32-x64': ['windows-x86_64', 'cd2afe5aeeb4a63d72cf7800b27bb349a99b069ddbae7592852778dbf9fddbec'],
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
    '29e0f3b40f6ef090eb334f1909a25c95c7194065a64277b2a367e8b742040b26')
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
