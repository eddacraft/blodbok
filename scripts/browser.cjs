// Optional end-to-end check. Provide Playwright and Chromium separately.
const { chromium } = require('playwright');
const assert = require('node:assert/strict');
const {spawn,execFileSync} = require('node:child_process');
const {mkdtempSync,writeFileSync,readFileSync,rmSync} = require('node:fs');
const {join,resolve} = require('node:path');
const {pathToFileURL}=require('node:url');
const {tmpdir} = require('node:os');
const dir = mkdtempSync(join(tmpdir(),'blodbok-browser-'));
const bin = resolve(process.argv[2]||'target/release/blodbok');
const errors = [];
let server,browser;
async function test(page,base,standalone) {
  page.setDefaultTimeout(4500);
  page.on('pageerror',e=>errors.push(String(e)));
  page.on('response',r=>{if(r.status()>=400) errors.push(r.url())});
  await page.goto(base);
  await page.locator('article img').first().click();
  assert(await page.isVisible('#bb-zoom'));
  await page.keyboard.press('Escape');
  await page.click('.mode');
  assert.equal(await page.getAttribute('html','data-theme'),'dark');
  await page.click('#bb-copy-page');
  await page.waitForFunction(()=>document.querySelector('#bb-toast').textContent.includes('copied'));
  await page.keyboard.press('Control+k');
  await page.fill('#bb-query','reading order');
  await page.waitForSelector('#bb-results .chosen');
  assert.match(await page.textContent('#bb-results .chosen'),/Navigation › Reading order/);
  await page.keyboard.press('Escape');
  await page.waitForSelector('#bb-search',{state:'hidden'});
  await page.keyboard.press('/');
  await page.keyboard.press('Enter');
  await page.waitForSelector('h1:text-is("Navigation")');
  assert(page.url().endsWith('#reading-order'));
  await page.setViewportSize({width:390,height:844});
  await page.click('.menu');
  await page.click('#bb-nav a:has-text("Diagrams")');
  await page.waitForSelector('figure.diagram img');
  assert.equal(await page.locator('figure.diagram img').count(),2);
  await page.waitForFunction(()=>[...document.querySelectorAll('img[src]')].every(x=>x.complete && x.naturalWidth));
  assert(await page.evaluate(()=>document.documentElement.scrollWidth===innerWidth));
  await page.click('figure.diagram:first-of-type summary');
  await page.click('figure.diagram:first-of-type .copy-code');
  await page.waitForFunction(()=>document.querySelector('#bb-toast').textContent==='Code copied');
  await page.setViewportSize({width:1350,height:860});
  await page.click('.source-view');
  assert.match(await page.textContent('#bb-source pre'),/sequenceDiagram/);
  await page.keyboard.press('Escape');
  await page.click('.brand');
  await page.waitForSelector('h1:text-is("Introduction")');
  assert.equal(await page.getAttribute('html','data-theme'),'dark');
  console.log('Passed navigation, search, theme, zoom, Markdown and code copy', standalone?'offline':'served');
}
(async()=>{
  try{
    execFileSync(bin,['demo',dir]);
    server=spawn(bin,['serve',dir,'--port','0'],{stdio:['ignore','pipe','pipe']});
    const url=await new Promise((yes,no)=>{
      server.stdout.once('data',b=>yes(String(b).match(/http:\/\/[^\s]+/)[0]));
      server.once('error',no);
    });
    browser=await chromium.launch({executablePath:process.env.CHROMIUM||undefined});
    const page=await browser.newPage({permissions:['clipboard-read','clipboard-write']});
    await test(page,url,false);
    const paths=await page.locator('#bb-nav details a').evaluateAll(as=>as.map(a=>a.href));
    assert.equal(paths.length,15);
    for(const path of paths){
      await page.goto(path);
      for(const width of [360,768,1280]){
        await page.setViewportSize({width,height:850});
        assert(await page.evaluate(()=>document.documentElement.scrollWidth===innerWidth), path+' overflows at '+width);
      }
    }
    console.log('All 15 served pages fit three viewport widths');
    await page.goto(url);
    const source=join(dir,'docs/index.md');
    const original=readFileSync(source,'utf8');
    const bad=new Promise(yes=>server.stderr.once('data',yes));
    writeFileSync(source,'# Invalid\n\n[Missing](absent.md)');
    await bad;
    assert((await (await fetch(url)).text()).includes('Introduction'));
    writeFileSync(source,original.replace('# Introduction','# Recovered'));
    await page.waitForSelector('h1:text-is("Recovered")');
    console.log('Passed live reload and recovery');
    const nojs=await browser.newPage({javaScriptEnabled:false,viewport:{width:390,height:844}});
    await nojs.goto(url);
    assert(await nojs.isVisible('#bb-nav'));
    if(process.argv[3])await test(await browser.newPage({permissions:['clipboard-read','clipboard-write']}),pathToFileURL(resolve(process.argv[3])).href,true);
    assert.deepEqual(errors,[]);
  } finally {
    await browser?.close();server?.kill();
    rmSync(dir,{force:true,recursive:true});
  }
})().catch(e=>{console.error(e);process.exitCode=1});
