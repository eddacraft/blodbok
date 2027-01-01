// Run from the repository root after a native release build.
// Packages contain the executable and notices. Nothing from a local docs build.
import {execFileSync} from 'node:child_process';
import {chmodSync,copyFileSync,mkdirSync,mkdtempSync,readFileSync,readdirSync,rmSync,writeFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {join,resolve} from 'node:path';
import assert from 'node:assert/strict';

const run=(cmd,...args)=>execFileSync(cmd,args,{encoding:'utf8'}).trim();
const exe=process.platform==='win32'?'blodbok.exe':'blodbok';
const blood=process.argv[2]==='--blood';
const target=blood ? process.platform+'-'+process.arch : process.argv[2]||run('rustc','-vV').match(/^host: (.+)$/m)[1].trim();
assert.match(target,/^[a-z0-9_-]+$/);
const binary=blood ? join('target','blood',exe) : join('target',process.argv[2]||'','release',exe);
const version=run(binary,'--version').match(/^blodbok (\d+\.\d+\.\d+(?:-[\w.-]+)?)$/)?.[1];
assert(version,'Unable to determine blodbok version');
assert.equal(version,readFileSync('Cargo.toml','utf8').match(/^version = "([^"]+)"$/m)[1],'Version must match Cargo.toml');
if (blood) assert.match(run(binary,'--help'),/Blood preview/,'Expected the Blood executable');
if (process.env.GITHUB_REF_TYPE==='tag') assert.equal(process.env.GITHUB_REF_NAME,'v'+version,'Tag must match the binary');
const name='blodbok-'+version+'-'+target;
const archive=name+'.tar.gz';
const output=blood ? 'target/blood' : 'release';
const dest=join(output,archive);
mkdirSync(output,{recursive:true});
const tmp=mkdtempSync(join(output,'work-'));
try {
  const dir=join(tmp,name);
  mkdirSync(dir);
  const licence=readFileSync('LICENSE');
  assert(licence.length>0,'Empty LICENSE');
  const acknowledgements=blood ? 'blood/ACKNOWLEDGEMENTS.md' : 'ACKNOWLEDGEMENTS.md';
  const notices=readFileSync(acknowledgements);
  const marker=blood ? '# blodbok Blood acknowledgements' : '<!-- BEGIN AUTO-GENERATED rust -->';
  assert(notices.includes(marker) && (blood || notices.includes('## Crate inventory')), 'Missing acknowledgements');
  assert(!readFileSync(binary).includes(marker), 'Generated acknowledgements must stay outside the executable');
  const rights=readdirSync('.').filter(s=>/^LICEN[CS]E(?:[.-][A-Za-z0-9.-]+)?$/.test(s));
  copyFileSync(blood ? 'blood/README.md' : 'RUST.md',join(dir,'README.md'));
  copyFileSync(acknowledgements,join(dir,'ACKNOWLEDGEMENTS.md'));
  if (blood) {
    copyFileSync('example/docs/brand/OFL-JetBrainsMono.txt',join(dir,'OFL-JetBrainsMono.txt'));
    for (const file of ['BLOOD-LICENSE','BLOOD-UNICODE-LICENSE.txt','BLOOD-THIRD-PARTY-NOTICES.md'])
      copyFileSync(join(output,file),join(dir,file));
  } else copyFileSync('THIRD-PARTY-NOTICES.txt',join(dir,'THIRD-PARTY-NOTICES.txt'));
  for (const file of ['CHANGELOG.md',...rights])
    copyFileSync(file,join(dir,file));
  copyFileSync('web/Inter-OFL.txt',join(dir,'Inter-OFL.txt'));
  copyFileSync(binary, join(dir,exe));
  // Do not inherit group-write permissions from a shared checkout.
  if (blood && process.platform === 'linux') {
    chmodSync(dir,0o755);
    for (const file of readdirSync(dir)) chmodSync(join(dir,file),file===exe ? 0o755 : 0o644);
  }
  run('tar','-czf',dest,'-C',tmp,name);
  const digest=createHash('sha256').update(readFileSync(dest)).digest('hex');
  writeFileSync(dest+'.sha256',digest+'  '+archive+'\n');
  const test=join(tmp,'unpacked');
  mkdirSync(test);
  run('tar','-xzf',dest,'-C',test);
  assert.deepEqual(readFileSync(join(test,name,'LICENSE')),licence,'Packaged LICENSE differs from source');
  assert.deepEqual(readFileSync(join(test,name,'ACKNOWLEDGEMENTS.md')),notices,'Packaged acknowledgements differ from source');
  const extracted=resolve(test,name,exe);
  assert.equal(run(extracted,'--version'),'blodbok '+version);
  run(extracted,'demo',join(test,'sample'));
  run(extracted,'check',join(test,'sample'));
  console.log(dest,digest);
} finally {
  rmSync(tmp,{recursive:true,force:true});
}
