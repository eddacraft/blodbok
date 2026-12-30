// Bundle the reader and the illustrated demo. User projects are read at run time.
import fs from 'node:fs'
const [root,dest]=process.argv.slice(2)
const read=p=>fs.readFileSync(root+'/'+p,'utf8')
const page=read('web/page.html').split(/(\{[a-z_]+\})/).filter(Boolean).map(x=>{
 if(x.startsWith('{'))return x.slice(1,-1)
 if(/[{}$]/.test(x))throw Error('unexpected template literal')
 return JSON.stringify(x)
})
const code=['let page = ""',...page.map(x=>'page.push('+x+')'),'page'].join('\n    ')
const view=read('blood/reader.blood.in')
let source='namespace native\n\n'+view.replace('TEMPLATE',()=>code)
const icons=JSON.parse(fs.readFileSync(new URL('icons.json',import.meta.url)))
source+='\nfn icon(name: str) -> str {\n    let d = match name {\n'
for(const [k,v] of Object.entries(icons))source+='        '+JSON.stringify(k)+' => '+JSON.stringify(v)+',\n'
source+='        _ => "M5 3h9l5 5v13H5zM14 3v6h5M9 13h6M9 17h5",\n    }\n    "<svg class=\\"i\\" viewBox=\\"0 0 24 24\\" aria-hidden=\\"true\\"><path d=\\"$d\\"/></svg>"\n}\n'
source+='\nfn reader(dir: str) needs { std.sys.Fs } fails { std.sys.IoError, std.Malformed } {\n'
for(const name of ['blodbok.css','static.css','blodbok.js','mode.js','inter.woff2','Inter-OFL.txt','mark.svg']){
 const data=fs.readFileSync(root+'/web/'+name).toString('base64')
 source+='    emit("$dir/assets/'+name+'", std.enc.base64_decode_vec("'+data+'", .Standard)?.view_of())?\n'
}
source+='}\n'
fs.writeFileSync(dest+'/reader.blood',source)
// Like the Rust demo, compile the example source tree into the executable.
// These assets are reachable only through the explicit demo command.
let demo='namespace native\nfn demo(root: str) needs { std.sys.Fs } fails { std.sys.IoError, std.Malformed } {\n'
for(const file of ['blodbok.toml',...fs.readdirSync(root+'/example/docs',{recursive:true}).filter(p=>fs.statSync(root+'/example/docs/'+p).isFile()).sort().map(p=>'docs/'+p.replaceAll('\\','/'))]){
 if(!/^[\w./-]+$/.test(file)||file.includes('..'))throw Error(file)
 const override=root+'/blood/demo/'+file
 const data=fs.readFileSync(fs.existsSync(override)?override:root+'/example/'+file).toString('base64')
 const dir=file.slice(0,file.lastIndexOf('/')+1)
 demo+='    std.sys.Fs.make_dir_all("$root/'+dir+'")?\n'
 demo+='    emit("$root/'+file+'",std.enc.base64_decode_vec("'+data+'",.Standard)?.view_of())?\n'
}
fs.writeFileSync(dest+'/demo.blood',demo+'}\n')
