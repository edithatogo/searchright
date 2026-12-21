// SPDX-License-Identifier: Apache-2.0
import {array,canonical,distinct,fields,fingerprint,indexBy,label,one,ordered,requireThat,sha} from './core.mjs'
import {sources,identity} from './provenance.mjs'

export const answers=['supported','contradicted','undetermined']
export const guide={
 supported:'The supplied evidence establishes the statement, including any required arithmetic.',
 contradicted:'The evidence establishes an incompatible fact for the same scope.',
 undetermined:'The evidence cannot settle the statement. Absence alone does not establish the opposite.',
 abstain:'No judgement supplied. Distinct from a judgement of insufficient evidence.'
}
function tags(values,what,min=1){
 return distinct(array(values,what,min).map(x=>label(x,what)),what)
}
export function validateCase(file){
 fields(file,['id','title','decision','rival','test','sources'])
 for(const k of ['id','title','decision','rival','test'])label(file[k],k)
 const refs=sources(array(file.sources,'case evidence',1).map(({finding,...r})=>{
   label(finding,'finding')
   return r
 }))
 return {refs,documents:ordered(file.sources.map(x=>identity(x.url)))}
}
function opaque(prefix,seed,id){return prefix+sha(canonical([seed,id])).slice(0,15)}
function validateKey(row,supplied){
 fields(row,['id','case','claim','answer','rationale','requires','skill'],['challenge'])
 for(const k of ['id','case','claim','rationale','skill'])label(row[k],k)
 if(row.challenge!==undefined)label(row.challenge,'challenge')
 one(row.answer,answers,'reference answer')
 const allowed=supplied.get(row.case)
 requireThat(allowed,'Unknown case '+row.case)
 const combos=array(row.requires,'evidence alternatives',1)
 distinct(combos.map(group=>{
   for(const id of tags(group,'evidence key'))requireThat(allowed.has(id),'Unmapped source '+id)
   return canonical(ordered(group))
 }),'equivalent evidence requirements')
}
export function prepare(cases,keys,{seed='public-review-v3'}={}){
 label(seed,'seed')
 const idx=indexBy(array(cases,'cases',1),'cases')
 const byCase=new Map()
 for(const c of cases){
   validateCase(c)
   byCase.set(c.id,indexBy(c.sources,'case facts'))
 }
 indexBy(array(keys,'claims',1),'claims')
 const uniqueText=new Set()
 for(const k of keys){
   validateKey(k,byCase)
   const normalized=canonical([k.case,k.claim.toLowerCase().replace(/\s+/g,' ')])
   requireThat(!uniqueText.has(normalized),'Repeated candidate claim')
   uniqueText.add(normalized)
 }
 const qid=id=>opaque('q-',seed,id)
 const cid=id=>opaque('c-',seed,id)
 const fid=(c,id)=>opaque('f-',seed,canonical([c,id]))
 const sort=(a,b)=>a.id.localeCompare(b.id,'en')
 const included=ordered(keys.map(x=>x.case))
 const facts=included.map(id=>{
   const c=idx.get(id)
   return {id:cid(id),facts:c.sources.map(s=>({id:fid(id,s.id),text:s.locator+'. '+s.finding})).sort(sort)}
 }).sort(sort)
 const questions=keys.map(k=>({id:qid(k.id),case:cid(k.case),claim:k.claim})).sort(sort)
 distinct(questions.map(x=>x.id),'question identifier')
 distinct(facts.flatMap(x=>x.facts.map(y=>y.id)),'fact identifier')
 distinct(facts.map(x=>x.id),'case identifier')
 const body={format:1,guide,instructions:'Use only the supplied facts within the specified case. Cite fact IDs in evidence. For undetermined claims, identify the missing fact. Do not infer missing data from analogous cases.',
   responseFields:['id','answer','evidence','reason'],cases:facts,questions}
 const packet={fingerprint:fingerprint(body),...body}
 const key=keys.map(k=>({...k,publicId:qid(k.id),publicCase:cid(k.case),
   evidenceOptions:k.requires.map(group=>group.map(id=>fid(k.case,id))),
   factIds:idx.get(k.case).sources.map(x=>fid(k.case,x.id))})).sort((a,b)=>a.publicId.localeCompare(b.publicId,'en'))
 return {packet,key,keyDigest:fingerprint(key),caseDigest:fingerprint(cases),seed}
}
export function responseTemplate(packet){
 const {fingerprint:digest,...body}=packet
 requireThat(fingerprint(body)===digest,'Question packet changed')
 return {fingerprint:digest,answers:packet.questions.map(({id})=>({id,answer:'abstain',evidence:[],reason:''}))}
}
const frac=(n,d)=>d?n/d:null
function summarize(rows){
 const n=rows.length,answered=rows.filter(r=>r.attempted).length
 const correct=rows.filter(r=>r.correct).length
 const anchored=rows.filter(r=>r.anchored).length
 const confusion=Object.fromEntries(answers.map(l=>[l,Object.fromEntries(
  [...answers,'abstain','missing'].map(c=>[c,rows.filter(r=>r.expected===l&&r.answer===c).length]))]))
 const supportErrors=rows.filter(r=>r.answer==='supported'&&r.expected!=='supported').length
 const gapErrors=rows.filter(r=>r.expected==='undetermined'&&r.attempted&&!r.correct).length
 const perLabel=answers.map(k=>{
   const total=rows.filter(x=>x.expected===k).length
   const right=confusion[k][k],calls=rows.filter(x=>x.answer===k).length
   return {label:k,total,calls,right,recall:frac(right,total),precision:frac(right,calls)}
 })
 return {n,answered,correct,anchored,abstain:rows.filter(x=>x.answer==='abstain').length,
   missing:rows.filter(x=>x.answer==='missing').length,supportErrors,gapErrors,
   coverage:frac(answered,n),accuracy:frac(correct,n),conditionalAccuracy:frac(correct,answered),
   anchoredYield:frac(anchored,n),perLabel,confusion}
}
export function evaluate(model,response){
 const {packet,key,keyDigest}=model
 const {fingerprint:digest,...body}=packet
 requireThat(digest===fingerprint(body)&&keyDigest===fingerprint(key),'Reference changed')
 fields(response,['fingerprint','answers'])
 requireThat(response.fingerprint===digest,'Response targets a different question packet')
 const predicted=indexBy(response.answers,'answers')
 const expected=indexBy(key,'key','publicId')
 requireThat(expected.size===body.questions.length,'Packet and key counts differ')
 for(const [id,r] of predicted){
   fields(r,['id','answer','evidence','reason'])
   requireThat(expected.has(id),'Unknown answer ID '+id)
   one(r.answer,[...answers,'abstain'],'answer')
   tags(r.evidence,'cited fact',0)
   if(r.answer!=='abstain'||r.reason!=='')label(r.reason,'explanation')
   requireThat(r.answer!=='abstain'||!r.evidence.length,'Abstentions cannot cite facts')
 }
 const rows=key.map(k=>{
   const r=predicted.get(k.publicId)
   const answer=r?.answer??'missing'
   const attempted=answers.includes(answer)
   const invalid=(r?.evidence??[]).filter(id=>!k.factIds.includes(id))
   const complete=attempted&&k.evidenceOptions.some(set=>set.every(id=>r.evidence.includes(id)))
   const correct=answer===k.answer
   const anchored=correct&&complete&&!invalid.length
   return {id:k.id,case:k.case,skill:k.skill,publicId:k.publicId,expected:k.answer,answer,
     attempted,correct,invalid,complete,anchored,reason:r?.reason??null,rationale:k.rationale}
 })
 const summarizeBy=dimension=>Object.fromEntries(ordered(rows.map(x=>x[dimension])).map(k=>[k,summarize(rows.filter(x=>x[dimension]===k))]))
 return {fingerprint:digest,all:summarize(rows),byCase:summarizeBy('case'),bySkill:summarizeBy('skill'),rows,
   note:'Anchored means correct classification and at least one complete required fact set without an invalid citation. It cannot establish reasoning quality, support for every phrase or freedom from answer leakage.'}
}
