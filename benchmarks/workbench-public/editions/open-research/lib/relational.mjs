// SPDX-License-Identifier: Apache-2.0
import {readFileSync,mkdtempSync,rmSync,linkSync} from 'node:fs'
import {join,dirname} from 'node:path'
import {DatabaseSync} from 'node:sqlite'
import {requireThat,canonical,fingerprint,sha,json,label,ordered} from './core.mjs'
import {baseline,identity,baseDigest,registry} from './provenance.mjs'
import {priorAtlas} from './atlas.mjs'
import {historyGraph} from './catalogue.mjs'
import {graph} from './dependencies.mjs'
import {caseIds,fetchCase,trainingPack,root} from './workspace.mjs'
import {bounds} from './cohorts.mjs'
import {historicalExamples} from './sensitivity.mjs'
import {asOf} from './decisions.mjs'
import {matrix} from './estimands.mjs'
import {assessThresholds} from './denominators.mjs'
import {auditRounded,tippingPoint,standardise} from './robustness.mjs'
import {example} from './first-pass.mjs'

const schema=readFileSync(new URL('schema.sql',import.meta.url),'utf8')
const project={M:'methods',R:'rare',A:'atlas'}
const tableNames=['sources','historical','historical_links','dependencies','investigations','extracts',
 'challenges','evidence_options','prior_date_pairs','examples','meta']
const demoFile=name=>json(new URL('examples/'+name+'.json',root))

function addHistorical(db,document){
 const rows=baseline()
 const put=db.prepare('INSERT INTO historical VALUES(?,?,?,?,?,?,?,?,?,?,?,?)')
 const link=db.prepare('INSERT INTO historical_links VALUES(?,?,?)')
 for(const r of rows){
   put.run(r.id,r.name,r.project,r.family,r.kind,r.pmid,r.reported_n,r.basis,r.review,r.sha256,r.ordinal,canonical(r.raw))
   for(const url of r.links)link.run(r.id,document(url),url)
 }
 const {nodes,links}=historyGraph(rows)
 const relationships=graph(nodes,links)
 const dep=db.prepare('INSERT INTO dependencies VALUES(?,?,?,?,?)')
 for(const [rows,blocks] of [[relationships.active,1],[relationships.excluded,0]]){
   for(const r of rows)dep.run(r.from,r.to,r.type,r.basis,blocks)
 }
 const dates=db.prepare('INSERT INTO prior_date_pairs VALUES(?,?,?,?,?,?,?,?)')
 for(const r of priorAtlas().rows){
   const [low,high]=r.envelope.range??[null,null]
   dates.run(r.id,r.us,r.eu,r.recordedGap,low,high,r.comment,r.envelope.status)
 }
}
function addCases(db,document){
 const inv=db.prepare('INSERT INTO investigations VALUES(?,?,?,?,?,?,?)')
 const sub=db.prepare('INSERT INTO extracts VALUES(?,?,?,?,?,?,?)')
 const question=db.prepare('INSERT INTO challenges VALUES(?,?,?,?,?,?)')
 const option=db.prepare('INSERT INTO evidence_options VALUES(?,?,?,?)')
 const meta=db.prepare('INSERT INTO meta VALUES(?,?)')
 const {keys,model}=trainingPack()
 for(const id of caseIds()){
   const r=fetchCase(id)
   inv.run(id,project[id[0]],r.title,r.decision,r.rival,r.test,fingerprint(r))
   for(const f of r.sources)sub.run(f.id,id,document(f.url),f.kind,f.url,f.locator,f.finding)
 }
 for(const r of keys){
   question.run(r.id,r.case,r.claim,r.answer,r.rationale,r.skill)
   r.requires.forEach((group,i)=>{for(const id of group)option.run(r.id,r.case,i+1,id)})
 }
 for(const [key,value] of Object.entries({previous:baseDigest,questions:model.packet.fingerprint,keys:model.keyDigest,schema:sha(schema)}))
   meta.run(key,value)
}
function addExamples(db){
 const insert=db.prepare('INSERT INTO examples VALUES(?,?,?,?)')
 const add=(id,kind,x,result)=>insert.run(id,kind,canonical(x),canonical(result))
 for(const {id,model} of historicalExamples(registry()).values())add(id,'cohort',model,bounds(model))
 for(const id of ['sma-treated','sma-control','sma-separate']){
    const x=demoFile(id)
    add(id,'cohort',x,bounds(x))
 }
 const e=demoFile('ohpc')
 for(const row of [e[0],e.at(-1)])add('ohpc-'+row.scope.jurisdiction,'history',e,asOf(e,row.scope,'2025-12-31'))
 const profiles=demoFile('mitral')
 add('mitral','outcomes',profiles,matrix(profiles))
 for(const [name,compute] of Object.entries({denominators:assessThresholds,tipping:tippingPoint,
    rounding:auditRounded,transport:standardise})){
    const x=demoFile(name)
    add(name,'robustness',x,compute(x))
 }
 add('synthetic','events',demoFile('events'),example())
}

export function populate(db){
 db.exec('PRAGMA foreign_keys=ON; BEGIN IMMEDIATE')
 try{
   db.exec(schema)
   const put=db.prepare('INSERT INTO sources VALUES(?,?)')
   const sources=new Map()
   function document(url){
     const key=identity(url)
     if(!sources.has(key)){put.run(key,url);sources.set(key,url)}
     return key
   }
   addHistorical(db,document)
   addCases(db,document)
   addExamples(db)
   structural(db)
   db.exec('COMMIT')
 }catch(e){db.exec('ROLLBACK');throw e}
}
function structural(db){
 requireThat(db.prepare('PRAGMA user_version').get().user_version===3,'Unexpected schema version')
 requireThat(db.prepare('PRAGMA integrity_check').get().integrity_check==='ok','Database integrity failure')
 requireThat(!db.prepare('PRAGMA foreign_key_check').get(),'Reference violation')
 for(const [query,reason] of [
   ['SELECT id FROM review WHERE facts=0','Unlinked investigation'],
   ['SELECT id FROM historical WHERE id NOT IN (SELECT record FROM historical_links)','Missing prior link'],
   ['SELECT document FROM sources EXCEPT SELECT document FROM reference_count','Unreferenced source'],
   ['SELECT id FROM challenges EXCEPT SELECT challenge FROM evidence_chain','Missing rationale link'],
   ['SELECT record FROM prior_date_pairs WHERE days!=julianday(eu_day)-julianday(us_day)','Date mismatch']
 ])requireThat(!db.prepare(query).get(),reason)
}
export function inMemory(){
 const db=new DatabaseSync(':memory:')
 try{populate(db);db.exec('PRAGMA query_only=ON');return db}
 catch(e){db.close();throw e}
}
function describe(db){
 structural(db)
 const objects=db.prepare("SELECT type,name,tbl_name,sql FROM sqlite_schema WHERE name NOT LIKE 'sqlite_%' ORDER BY name,type").all()
 const tables={}
 for(const table of tableNames){
   // Table names come from the static list above, never from caller input.
   const contents=db.prepare('SELECT * FROM '+table).all().map(canonical).sort()
   tables[table]={n:contents.length,digest:fingerprint(contents)}
 }
 return {version:3,schema:fingerprint(objects),tables,logical:fingerprint(tables),integrity:'ok'}
}
function checkAgainstSource(db){
 const actual=describe(db)
 const expected=inMemory()
 try{
   const check=describe(expected)
   requireThat(actual.schema===check.schema,'Schema has changed')
   for(const name of tableNames)requireThat(actual.tables[name].digest===check.tables[name].digest,'Source mismatch in '+name)
   return actual
 }finally{expected.close()}
}
export function withVerified(file,fn){
 const db=new DatabaseSync(file,{readOnly:true})
 try{
   db.exec('PRAGMA trusted_schema=OFF;PRAGMA query_only=ON;BEGIN')
   const report=checkAgainstSource(db)
   return fn(db,report)
 }finally{db.close()}
}
export function verifyIndex(file){
 const r=withVerified(file,(_,report)=>report)
 return {...r,sha256:sha(readFileSync(file))}
}
export function saveIndex(file){
 const dir=mkdtempSync(join(dirname(file),'.evidence-index-'))
 try{
   const temp=join(dir,'records.sqlite')
   const db=new DatabaseSync(temp)
   try{populate(db)}finally{db.close()}
   const receipt=verifyIndex(temp)
   linkSync(temp,file)
   return receipt
 }finally{rmSync(dir,{recursive:true,force:true})}
}
export function searchIndex(file,terms){
 const keys=ordered(terms.map(x=>label(x,'search text').toLowerCase()))
 requireThat(keys.length&&keys.length<=12,'Specify between one and twelve terms')
 return withVerified(file,db=>{
   const clauses=keys.map(()=>"instr(lower(id||' '||project||' '||title||' '||body),?)>0")
   const sql='SELECT id,project,title,type FROM searchable WHERE '+clauses.join(' AND ')+' ORDER BY project,id'
   return db.prepare(sql).all(...keys)
 })
}
export function chain(file,id){
 label(id,'evidence key')
 return withVerified(file,db=>{
   const match=db.prepare('SELECT * FROM searchable WHERE id=?').get(id)
   requireThat(match,'Unknown evidence key '+id)
   if(match.type==='historical'){
     const record=db.prepare('SELECT * FROM historical WHERE id=?').get(id)
     const links=db.prepare('SELECT url FROM historical_links WHERE record=? ORDER BY url').all(id)
     const related=db.prepare('SELECT * FROM linked_records WHERE id=? ORDER BY related,relation').all(id)
     return {record:{...record,raw:JSON.parse(record.raw)},links,related}
   }
   const query={investigation:'SELECT id FROM investigations WHERE id=?',challenge:'SELECT investigation AS id FROM challenges WHERE id=?',
      extract:'SELECT investigation AS id FROM extracts WHERE id=?'}
   const {id:inv}=db.prepare(query[match.type]).get(id)
   const decision=db.prepare('SELECT * FROM review WHERE id=?').get(inv)
   const facts=db.prepare('SELECT * FROM extracts WHERE investigation=? ORDER BY id').all(inv)
   const links=db.prepare('SELECT * FROM earlier_documents WHERE investigation=? ORDER BY fact,record').all(inv)
   const prompt=db.prepare('SELECT id FROM challenges WHERE investigation=? ORDER BY id').all(inv)
   const options=db.prepare('SELECT * FROM evidence_chain WHERE challenge=? ORDER BY option_id,fact')
   const support=prompt.filter(x=>match.type!=='challenge'||x.id===id).flatMap(x=>options.all(x.id))
    .filter(x=>match.type!=='extract'||x.fact===id)
   return {query:id,decision,facts,links,support}
 })
}
