// SPDX-License-Identifier: Apache-2.0
import {digest} from './sources.mjs'
import {search,trace} from './catalog.mjs'

// Known relationships first. Exact shared citations are an additional signal.
// Assignment is deterministic for this fixed catalogue, not a guarantee of independence.
export function components(db){
  const parent=new Map(search(db).map(({id})=>[id,id]))
  function root(id){
    if(!parent.has(id))throw Error('Orphaned benchmark case')
    while(id!==parent.get(id))id=parent.get(id)
    return id
  }
  const edges=db.prepare(`SELECT id,related FROM relations
    UNION SELECT a.id,b.id FROM citation a JOIN citation b ON a.url=b.url WHERE a.id<b.id
    ORDER BY id,related`).all()
  for(const {id,related} of edges){
    const [a,b]=[root(id),root(related)].sort()
    parent.set(b,a)
  }
  return new Map([...parent.keys()].map(id=>[id,root(id)]))
}
function fields(r){
  if(r.project==='atlas')return ['us_day','eu_day','conversion','reimbursement']
  if(r.project==='rare')return ['denominator','cases','rate','scale']
  if(r.kind==='endpoint')return ['hr','low','high']
  // Standalone main reports and pooled reports require explicit denominator basis.
  return ['pmid','participants','basis','scope']
}
export function reference(db){
  const groups=components(db)
  return search(db).map(({id})=>{
    const r=trace(db,id),component=groups.get(id)
    const keys=fields(r)
    return {id,project:r.project,component,
      fold:parseInt(digest('public/1/'+component).slice(0,8),16)%5,
      name:r.name,kind:r.kind,sources:r.sources.map(x=>x.url),
      answers:Object.fromEntries(keys.map(k=>[k,r.typed[k]]))}
  })
}
export function prompts(rows,fold=null){
  return rows.filter(r=>fold===null||r.fold===fold).map(({id,name,project,answers,kind})=>({
    id,name,project,scope:project==='rare'?kind:undefined,fields:Object.keys(answers)
  }))
}
export function tally(rows,submitted){
  if(!rows.length||!Array.isArray(submitted))throw Error('Expected cases and answer array')
  const valid=new Map(rows.map(r=>[r.id,r]))
  const given=new Map()
  for(const obj of submitted){
    if(!obj||typeof obj!=='object'||!valid.has(obj.id))throw Error('Unexpected case')
    if(given.has(obj.id))throw Error('Duplicate submission '+obj.id)
    const {id,answers}=obj
    if(!answers||typeof answers!=='object'||Array.isArray(answers))throw Error('Missing answers '+id)
    for(const key of Object.keys(answers))
      if(!Object.hasOwn(valid.get(id).answers,key))throw Error('Unknown field '+key)
    given.set(id,answers)
  }
  const issues=[],components=new Map()
  let passed=0,checked=0,matching=0,missing=0,overclaim=0,abstained=0
  for(const {id,answers,component} of rows){
    if(!components.has(component))components.set(component,true)
    const a=given.get(id)??{}
    const before=issues.length
    for(const [key,expected] of Object.entries(answers)){
      checked++
      let reason
      if(!Object.hasOwn(a,key)){missing++;reason='omitted'}
      else if(expected===a[key]){matching++;continue}
      else if(expected===null){overclaim++;reason='outside recorded scope'}
      else if(a[key]===null){abstained++;reason='abstained'}
      else reason='disagreement'
      issues.push({id,key,expected,received:a[key],reason})
    }
    if(issues.length===before)passed++
    else components.set(component,false)
  }
  return {records:rows.length,submitted:given.size,passed,components:components.size,
    componentsPassed:[...components.values()].filter(Boolean).length,
    checked,matching,missing,overclaim,abstained,issues}
}
