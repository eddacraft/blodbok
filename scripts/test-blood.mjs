// Test the actual CLI. The two Rust test drivers are clients of the binary.
import assert from 'node:assert/strict'
import {execFileSync,spawnSync} from 'node:child_process'
import {existsSync,mkdtempSync,readFileSync,rmSync,writeFileSync} from 'node:fs'
import {tmpdir} from 'node:os'
import {join,resolve} from 'node:path'

const windows = process.platform === 'win32'
const ext = windows ? '.exe' : ''
const exe = resolve('target/blood/blodbok'+ext)
const tmp = mkdtempSync(join(tmpdir(),'blodbok-blood-'))
const project = join(tmp,'project')
function run(cwd, ok, ...args) {
  const r = spawnSync(exe,args,{cwd,encoding:'utf8',timeout:15000})
  if (r.error) throw r.error
  assert.equal(r.status,ok ? 0 : 1,args.join(' ')+' '+r.stderr)
  return r.stdout
}
try {
  const tested = (ok,...args) => run(project,ok,...args)
  assert.match(run(tmp,true,'--version'),/^blodbok [\d.]+-blood\.dev\n$/)
  run(tmp,false,'demo','project','ignored')
  assert(!existsSync(project))
  run(tmp,true,'demo','project')
  assert.match(tested(true),/blodbok build/)
  tested(true,'check')
  writeFileSync(join(project,'routes.txt'),'/\n/cli/#validate\n')
  tested(true,'check','--routes','routes.txt')
  for (const args of [['build','--policy','private'],['build','.','--policy','private'],
                      ['check','.','--routes','routes.txt','extra'],['versions'],['verify-examples'],
                      ['serve'],['freshness'],['build','.','unexpected']]) tested(false,...args)
  assert(!existsSync(join(project,'dist')))
  for (const file of ['notes.txt','review.json','OFL-test.txt']) writeFileSync(join(project,'docs',file),'test')
  const draft = join(project,'docs','draft.md')
  writeFileSync(draft,'\uFEFF---\ndraft : "true"\n---\n# Draft')
  tested(true,'build')
  const output = join(project,'dist')
  execFileSync(process.execPath,['scripts/check-example.mjs',output],{stdio:'inherit'})
  for (const file of ['notes.txt','review.json']) assert(!existsSync(join(output,'assets/media',file)))
  assert(existsSync(join(output,'assets/media/OFL-test.txt')))
  const home = () => readFileSync(join(output,'index.html'),'utf8')
  const previous = home()
  assert.match(previous,/Blood development/)
  assert(!existsSync(join(output,'draft')))
  writeFileSync(draft,'---\ndraft: false\ndraft: true\n---\n# Ambiguous')
  tested(false,'build')
  assert.equal(home(),previous)
  rmSync(draft)
  const config = join(project,'blodbok.toml')
  for (const bad of ['policy = "private"','styles = 7','tabs = [1]', 'logo = "unknown.svg"', 'styles = ["missing.css"]', 'edit_url = "bad"']) {
    writeFileSync(config,bad)
    tested(false,'build')
    assert.equal(home(),previous)
  }
  if (!process.argv.includes('--smoke')) {
    for (const suite of ['cli','publishing']) {
      const driver = join(tmp,suite+ext)
      execFileSync('rustc',['--edition=2024','--test','tests/'+suite+'.rs','-o',driver],
        {stdio:'inherit',env:{...process.env,CARGO_BIN_EXE_blodbok:exe}})
      execFileSync(driver,[],{stdio:'inherit'})
    }
  }
} finally {
  rmSync(tmp,{recursive:true,force:true})
}
