// Optional release helper for the illustrated manual. blodbok itself needs no Node runtime.
import {readFileSync, writeFileSync, readdirSync} from 'node:fs';
import {resolve, dirname} from 'node:path';
import {fileURLToPath} from 'node:url';
const dist=resolve(dirname(fileURLToPath(import.meta.url)), '../example/dist');
const read = path => readFileSync(resolve(dist,path),'utf8');
const data = (path,mime) => 'data:'+mime+';base64,'+readFileSync(resolve(dist,path)).toString('base64');
let css=read('assets/blodbok.css');
css=css.replace('inter.woff2',data('assets/inter.woff2','font/woff2'));
css+='\n'+read('assets/media/brand/header.css')
  .replace('JetBrainsMono-Medium.woff2',data('assets/media/brand/JetBrainsMono-Medium.woff2','font/woff2'));
const mark=data('assets/media/brand/icon.svg','image/svg+xml');
const picture=data('assets/media/img/passage.webp','image/webp');
const scripts=read('assets/blodbok.js')
  .replace("fetch(base+'assets/search.json')","Promise.resolve({ok:true,json:()=>catalogue})")
  .replace("a.href = url[0]==='/' ? url : base+url;", "a.href = '#/'+url;")
  .replace("a.href = '#' + h.id;", "a.href = '#/'+route+'#'+h.id;")
  .replace('a.hash.slice(1)',"a.hash.split('#').at(-1)")
  .replace("addEventListener('scroll',follow,{passive:true});","window.onscroll=follow;")
  .replace("addEventListener('load',follow);","window.onload=follow;")
  .replace("document.addEventListener('keydown',e => {","document.onkeydown = e => {")
  .replace("});\n  if (root.hasAttribute('data-live'))","};\n  if (root.hasAttribute('data-live'))");
const pages={};
for(const path of readdirSync(dist,{recursive:true}).map(s=>s.replaceAll('\\','/')).sort()) {
  if(!path.endsWith('index.html'))continue;
  const route=path.slice(0,-10);
  const html=read(path);
  const body=html.split('<body id="bb-top">')[1].split('</body>')[0]
    .replace(/src="(?:\.\.?\/)+assets\/media\/brand\/icon.svg"/g,'src="'+mark+'"')
    .replace(/src="(?:\.\.?\/)+assets\/media\/img\/passage.webp"/g,'data-picture="true"')
    .replace(/src="(?:\.\.?\/)+(assets\/diagram-\d+.svg)"/g,(_,p)=>'src="'+data(p,'image/svg+xml')+'"')
    .replace(/href="([^"]*)"/g,(m,href)=>{
      if (/^\w+:/.test(href)) return m;
      const u=new URL(href,'https://example.invalid/'+route);
      return 'href="#'+u.pathname+u.hash+'"';
    });
  pages[route]={body,title:html.match(/<title>(.*?)<\/title>/)[1]};
}
function json(obj){return JSON.stringify(obj).replaceAll('<','\\u003c')}
const license=read('assets/Inter-OFL.txt')+'\n\n'+read('assets/media/brand/OFL-JetBrainsMono.txt');
const start='';
if(!pages[start])throw Error('Unexpected page set');
const result=`<!doctype html><html lang="en" data-theme="light" data-base="./"><head>
<meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>blodbok documentation</title><link rel="icon" href="${mark}">
<style>${css}</style><script>${read('assets/mode.js')}</script>
</head><body id="bb-top"><noscript>Enable JavaScript to use this offline preview.</noscript>
<script>
const pages=${json(pages)}, picture=${json(picture)}, catalogue=${json(JSON.parse(read('assets/search.json')))};
const fontLicence=${json(license)};
let activeRoute;
function displayPage() {
  let [,route='',anchor='']=location.hash.split('#');
  route=route.replace(/^\\//,'');
  if (!Object.hasOwn(pages,route)) route=${json(start)};
  if (activeRoute!==route){
    activeRoute=route;
    document.body.className='';
    document.body.innerHTML=pages[route].body;
    const tempTitle=document.createElement('textarea');tempTitle.innerHTML=pages[route].title;document.title=tempTitle.value;
    document.querySelectorAll('[data-picture]').forEach(img=>{img.style.aspectRatio='3 / 1';img.src=picture;});
    ${scripts}
  }
  requestAnimationFrame(()=>{
    const heading=document.getElementById(decodeURIComponent(anchor));
    if(heading) heading.scrollIntoView(); else window.scrollTo(0,0);
  });
}
window.onhashchange=displayPage;
displayPage();
</script></body></html>`;
writeFileSync(process.argv[2] || 'blodbok.html',result);
