// SPDX-License-Identifier: Apache-2.0
// Fetch public primary research metadata. The cache stays outside the edition.
import {promisify} from 'node:util'
import {execFile} from 'node:child_process'
import {writeFileSync,readFileSync,existsSync} from 'node:fs'
import {join} from 'node:path'
const run=promisify(execFile)
const [dir,file='input/search.json']=process.argv.slice(2)
if(!dir)throw Error('Provide an empty cache directory')
const entries=Object.entries(JSON.parse(readFileSync(file)))
async function collect([id,terms]){
 if(!/^[MRA][1-4][WD][12][a-z]?$/.test(id))throw Error('Unexpected id')
 const output=join(dir,id+'.json')
 if(existsSync(output))throw Error('Choose a fresh destination')
 const [year,...words]=terms.split(' ')
 const query='SRC:MED AND PUB_YEAR:'+year+' AND '+words.map(w=>'TITLE:"'+w+'"').join(' AND ')
 const url='https://www.ebi.ac.uk/europepmc/webservices/rest/search?'+new URLSearchParams({query,format:'json',resultType:'core',pageSize:'15'})
 try{
  const {stdout}=await run('curl',['-fsS','--max-time','32',url],{maxBuffer:8e6})
  const raw=JSON.parse(stdout)
  const rows=raw.resultList.result.map(({pmid,doi,title,authorString,abstractText,pubYear,firstPublicationDate})=>
    ({pmid,doi,title,authorString,abstractText,pubYear,firstPublicationDate}))
  writeFileSync(output,JSON.stringify({id,when:new Date().toISOString(),query,url,rows}),{flag:'wx',mode:0o600})
  console.log(id,rows.length)
 }catch(e){console.error(id,e.code);process.exitCode=1}
}
async function worker(){
 while(entries.length)await collect(entries.shift())
}
await Promise.all([worker(),worker(),worker()])
