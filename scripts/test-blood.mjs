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
  return ok ? r.stdout : r.stderr
}
try {
  const tested = (ok,...args) => run(project,ok,...args)
  const version = readFileSync('Cargo.toml','utf8').match(/^version = "([^"]+)"$/m)[1]
  assert.equal(run(tmp,true,'--version'),`blodbok ${version}\n`)
  assert.match(run(tmp,true,'--help'),/Blood preview/)
  for (const file of ['blood/demo/blodbok.toml','example/blodbok.toml']) {
    assert(readFileSync(file,'utf8').split(/\r?\n/).includes(`version = "v${version}"`),file)
  }
  // Exercise the shared edda-web authoring subset independently of the demo.
  run(tmp,true,'init','portable')
  const portable = join(tmp,'portable')
  const docs = join(portable,'docs')
  const dist = join(portable,'dist')
  writeFileSync(join(docs,'index.md'),'# Handbook\n\n[Read the guide](guide.md#first-steps)\n')
  writeFileSync(join(docs,'guide.md'),'# Guide\n\n## first steps\n\n[Home](index.md)\n\n```toml\n+++\n```\n')
  writeFileSync(join(docs,'draft.md'),'---\ndraft: true\n---\n# Unpublished\n')
  writeFileSync(join(portable,'routes.txt'),'/\n/guide/#first-steps\n')
  run(portable,true,'check','--routes','routes.txt')
  run(portable,true,'build')
  const index = readFileSync(join(dist,'index.html'),'utf8')
  assert.match(index,/href="\.\/guide\/#first-steps"/)
  assert.match(readFileSync(join(dist,'guide/index.html'),'utf8'),/href="\.\.\/">Home<\/a>/)
  const search = readFileSync(join(dist,'assets/search.json'),'utf8')
  assert.match(search,/first-steps/)
  assert.doesNotMatch(search,/Unpublished/)
  assert(!existsSync(join(dist,'draft')))

  run(portable,true,'migrate','docs','migrated')
  run(portable,true,'check','migrated','--routes','routes.txt')
  run(portable,true,'build','migrated')
  assert(!existsSync(join(portable,'migrated/dist/draft')))

  // Never publish foreign metadata as article text, even during migration.
  for (const input of ['+++\ndraft = true\n+++\n# Unpublished\n',
                       '\uFEFF+++\r\ntitle = "Example"\r\n+++\r\n# Example\r\n',
                       '\n+++  \ndraft = true\n']) {
    writeFileSync(join(docs,'draft.md'),input)
    for (const args of [['check'],['build'],['migrate','docs','imported']]) {
      assert.match(run(portable,false,...args),/draft\.md: unsupported TOML frontmatter/)
    }
    assert(!existsSync(join(portable,'imported')))
    assert(!existsSync(join(dist,'draft')))
    assert.equal(readFileSync(join(dist,'index.html'),'utf8'),index)
    assert.equal(readFileSync(join(dist,'assets/search.json'),'utf8'),search)
  }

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
  assert(previous.includes('v'+version))
  assert(!existsSync(join(output,'draft')))
  writeFileSync(draft,'---\ndraft: false\ndraft: true\n---\n# Ambiguous')
  tested(false,'build')
  assert.equal(home(),previous)
  rmSync(draft)
  // Exercise both the worker input boundary and publication through the parent.
  const encoded = source => Buffer.from(source).toString('base64')
  const chart = 'flowchart LR\n A["Café"] --> B'
  assert.match(tested(true,'--render-mermaid',encoded(chart)),/^<svg/)
  for (const bad of ['!',encoded('x'.repeat(16385)),encoded('x\n'.repeat(301))]) {
    tested(false,'--render-mermaid',bad)
  }
  const broken = join(project,'docs','broken.md')
  const diagram = join(output,'assets','diagram-0.svg')
  const saved = readFileSync(diagram)
  for (const [source,message] of [['notADiagram',/broken\.md: invalid Mermaid/],
                                  ['x'.repeat(16385),/broken\.md: diagram too large/],
                                  ['x\n'.repeat(301),/broken\.md: diagram too large/]]) {
    writeFileSync(broken,'# Broken\n\n```mermaid\n'+source+'\n```\n')
    for (const command of ['check','build']) assert.match(tested(false,command),message)
    assert.equal(home(),previous)
    assert.deepEqual(readFileSync(diagram),saved)
    assert(!existsSync(join(project,'.blodbok-building')))
  }
  rmSync(broken)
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
