// Optional developer benchmark. Times the entire command, including startup,
// writing output and removing the previous owned build. Does not time scaffolding.
import {execFileSync} from 'node:child_process';
import {mkdtempSync,writeFileSync,mkdirSync,rmSync,statSync} from 'node:fs';
import {resolve,join} from 'node:path';
import {tmpdir,cpus,platform,arch} from 'node:os';
const bin=resolve(process.argv[2]||'target/release/blodbok');
const tmp=mkdtempSync(join(tmpdir(),'blodbok-bench-'));
const run=(...args)=>execFileSync(bin,args,{encoding:'utf8'});
const rounds=11;
function bench(dir){
  console.log(run('build',dir).trim());
  const times=[];
  for(let i=0;i<rounds;i++){
    let start=performance.now();
    run('build',dir);
    times.push(performance.now()-start);
  }
  times.sort((a,b)=>a-b);
  console.log('wall ms, min / median / max',...[times[0],times[5],times.at(-1)].map(t=>t.toFixed(2)));
}
try{
  console.log(run('--version').trim(),statSync(bin).size,'bytes',platform(),arch(),cpus()[0].model);
  console.log(rounds,'measured runs after one warm-up');
  const demo=join(tmp,'manual');
  run('demo',demo);
  bench(demo);
  for(const count of [100,1000]){
    const project=join(tmp,String(count)),docs=join(project,'docs');
    mkdirSync(docs,{recursive:true});
    writeFileSync(join(project,'blodbok.toml'),'name = "Bench"\n');
    for(let n=0;n<count;n++){
      const file=n===0?'index.md':n+'.md';
      const prose=('Each section has text, **emphasis**, `inline code` and a [home link](index.md). '+ 
        'This input is generated for measuring repeated local documentation builds.\n\n').repeat(3);
      const page='---\ngroup: Chapter '+Math.floor(n/100)+'\n---\n# Page '+n+
        '\n\n## Opening\n\n'+prose+'## Closing\n\n'+prose+'```sh\nblodbok check\n```\n';
      writeFileSync(join(docs,file),page);
    }
    bench(project);
  }
  if (process.argv[3]) bench(resolve(process.argv[3]));
}finally{rmSync(tmp,{recursive:true,force:true});}
