// SPDX-License-Identifier: Apache-2.0
// Check whether a research description fits a recorded historical decision.
// This code neither recommends treatment nor determines eligibility for a person.
import assert from 'node:assert/strict'
function text(s){
 assert.ok(typeof s==='string'&&s.trim()===s&&s.length>0,'Expected nonblank field')
 return s
}
function date(s){
 assert.ok(/^\d{4}-\d\d-\d\d$/.test(s)&&Number.isFinite(Date.parse(s))&&new Date(s).toISOString().startsWith(s),'Invalid date')
 return s
}
const dimensions=['jurisdiction','medicine','condition','setting','partner','marker','priorTherapy']
function assertKeys(obj,keys){
 assert.deepEqual(Object.keys(obj).sort(),[...keys].sort(),'Unexpected record shape')
}
function evidence(rule){
 assertKeys(rule,['id','scope','from','until','source'])
 text(rule.id);text(rule.source);date(rule.from)
 if(rule.until!==null)assert.ok(rule.from<date(rule.until),'Empty effective period')
 assertKeys(rule.scope,dimensions)
 for(const key of dimensions){
  const value=rule.scope[key]
  if(value===null)continue
  assert.ok(Array.isArray(value)&&value.length>0&&new Set(value).size===value.length,'Invalid scope alternatives')
  value.forEach(text)
  assert.ok(value.length===1||!value.includes('*'),'Ambiguous wildcard')
  if(['jurisdiction','medicine','condition'].includes(key))assert.ok(value.length===1&&value[0]!=='*','Scope key must be specific')
 }
 for(const k of ['jurisdiction','medicine','condition'])assert.ok(rule.scope[k]!==null,'Missing identity dimension')
}
export function checkScope({history,asOf,claim}){
 date(asOf);assertKeys(claim,dimensions)
 for(const k of dimensions)if(claim[k]!==null)text(claim[k])
 assert.ok(Array.isArray(history)&&history.length&&new Set(history.map(r=>r.id)).size===history.length,'Missing or duplicated record')
 const traces=history.map(rule=>{
  evidence(rule)
  const {id,source,scope,from,until}=rule
  if(asOf<from||until!==null&&asOf>=until)return {id,source,status:'outside recorded period'}
  const mismatch=[],unknown=[]
  for(const k of dimensions){
   if(scope[k]?.includes('*'))continue
   if(scope[k]===null||claim[k]===null)unknown.push(k)
   else if(!scope[k].includes(claim[k]))mismatch.push(k)
  }
  return {id,source,mismatch,unknown,status:mismatch.length?'incompatible':unknown.length?'insufficient information':'within recorded scope'}
 })
 const hits=traces.filter(x=>x.status==='within recorded scope')
 const status=hits.length>1?'multiple matches, review':hits.length?'within recorded scope':
   traces.some(r=>r.status==='insufficient information')?'insufficient information':'no recorded match'
 return {asOf,status,traces,
  note:'Each decision stands alone. Dates include the start and exclude the end. Null is unknown, * means an explicitly unrestricted field. Missing coverage cannot establish a prohibition.'}
}
