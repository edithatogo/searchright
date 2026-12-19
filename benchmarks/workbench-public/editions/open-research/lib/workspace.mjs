// SPDX-License-Identifier: Apache-2.0
import {readFileSync,readdirSync,mkdirSync,writeFileSync,statSync} from 'node:fs'
import {join} from 'node:path'
import {json,encode,sha,requireThat,indexBy,fields,label,ordered,distinct} from './core.mjs'
import {prepare,evaluate,responseTemplate,validateCase} from './benchmark.mjs'
import {caseGraph,paired} from './paired.mjs'
import {compareSources,registry} from './provenance.mjs'
import {csv} from './csv.mjs'

export const defaultCases=['M1','R1','A1']
export const root=new URL('../',import.meta.url)
const file=s=>new URL(s,root)
export function caseIds(){
 return readdirSync(file('research/')).filter(x=>/^[MRA][1-9]\d*\.json$/.test(x)).map(x=>x.split('.')[0]).sort()
}
export function fetchCase(id){
 requireThat(caseIds().includes(id),'Choose a case from the cases command')
 const r=json(file('research/'+id+'.json'))
 requireThat(r.id===id,'Case identity mismatch')
 validateCase(r)
 return r
}
export function overview(){
 const cases=caseIds().map(fetchCase)
 const idx=registry()
 const results=cases.map(c=>{
   const groups=compareSources(c.sources.map(({finding,...s})=>s),idx)
   return {id:c.id,title:c.title,sources:c.sources.length,documents:groups.length,
     alreadyLinked:groups.filter(x=>x.priorDocument).map(g=>({facts:g.locators,prior:g.ids}))}
 })
 return {cases:results,sourceRows:cases.reduce((n,c)=>n+c.sources.length,0),
   previous:idx.rows.size,
   note:'Exact earlier document references only. Unmatched references can still cover the same participants, data or regulatory procedure.'}
}
export function trainingPack(ids=defaultCases,seed='public-review-v3'){
 const cases=distinct(ids,'case').map(fetchCase)
 const keys=cases.flatMap(c=>json(file('data/'+c.id+'-claims.json')))
 return {cases,keys,model:prepare(cases,keys,{seed})}
}
export function readPack(f){
 const {cases,keys,seed,links}=fields(json(f),['cases','keys','seed','links'])
 label(seed,'seed')
 const model=prepare(cases,keys,{seed})
 const g=caseGraph(cases,links)
 return {model,g}
}
export function evaluation(action,args){
 const [file,...rest]=args
 const {model,g}=file==='bundled'?(()=>{const {model,cases}=trainingPack();return {model,g:caseGraph(cases)}})():readPack(file)
 if(action==='questions')return model.packet
 if(action==='template')return responseTemplate(model.packet)
 if(action==='score')return evaluate(model,json(rest[0]))
 if(action==='paired')return paired(model,json(rest[0]),json(rest[1]),g)
 throw Error('Unknown benchmark operation')
}

// Write to a new directory only. A manifest written last marks complete output.
// A failed attempt remains available for inspection without altering another run.
function validName(name){
 requireThat(/^[a-zA-Z0-9][a-zA-Z0-9._-]*$/.test(name)&&name!=='SHA256SUMS','Invalid output name')
 return name
}
export function publish(dir,contents){
 const entries=Object.entries(contents).sort(([a],[b])=>a<b?-1:a>b?1:0)
 requireThat(entries.length>0,'No data to publish')
 for(const [name,value] of entries){
   validName(name)
   requireThat(typeof value==='string','Expected text output')
 }
 mkdirSync(dir,{mode:0o700})
 const lines=[]
 for(const [name,value] of entries){
   const dest=join(dir,name)
   writeFileSync(dest,value,{flag:'wx',mode:0o600})
   const check=sha(readFileSync(dest))
   requireThat(check===sha(value),'Output changed '+name)
   lines.push(check+'  '+name)
 }
 writeFileSync(join(dir,'SHA256SUMS'),lines.join('\n')+'\n',{flag:'wx',mode:0o600})
 return checkRelease(dir)
}
export function checkRelease(dir){
 const path=join(dir,'SHA256SUMS')
 const entries=readdirSync(dir,{withFileTypes:true})
 requireThat(entries.every(x=>x.isFile()),'Only ordinary files allowed')
 const manifest=readFileSync(path,'utf8')
 requireThat(manifest.endsWith('\n'),'Incomplete manifest')
 const names=[]
 for(const line of manifest.slice(0,-1).split('\n')){
   const parsed=line.match(/^([a-f0-9]{64})  (.+)$/)
   requireThat(parsed,'Malformed manifest')
   const [,digest,name]=parsed
   const p=join(dir,validName(name))
   requireThat(statSync(p).isFile()&&sha(readFileSync(p))===digest,'Invalid digest '+name)
   names.push(name)
 }
 distinct(names,'manifest path')
 requireThat(entries.length===names.length+1,'Unexpected file in release')
 return {files:names.length,manifest:sha(manifest)}
}
export function studentFiles(model){
 return {'questions.json':encode(model.packet),'answers.json':encode(responseTemplate(model.packet))}
}
export function reviewFiles(cases,keys,model){
 const rows=cases.flatMap(({id,title,decision,rival,test,sources})=>sources.map(x=>({
     case:id,title,reference:x.id,kind:x.kind,url:x.url,locator:x.locator,finding:x.finding})))
 const decisions=cases.map(({id,title,decision,rival,test})=>({id,title,decision,rival,test}))
 const answers=model.key.map(x=>({id:x.publicId,case:x.case,claim:x.claim,answer:x.answer,skill:x.skill,
   reasoning:x.rationale,alternatives:x.requires.map(option=>option.join(' + ')).join(' OR ')}))
 const file={cases,keys,seed:model.seed,links:[]}
 return {'input.json':encode(file),'answer-key.csv':csv(Object.keys(answers[0]),answers),
   'evidence.csv':csv(Object.keys(rows[0]),rows),'decisions.csv':csv(Object.keys(decisions[0]),decisions),
   'fingerprints.json':encode({packet:model.packet.fingerprint,answerDigest:model.keyDigest,cases:model.caseDigest})}
}
