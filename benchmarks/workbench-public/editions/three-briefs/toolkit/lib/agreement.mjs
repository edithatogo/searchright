// SPDX-License-Identifier: Apache-2.0
// External answer sheets. Keeps programme performance on unseen questions separate
// from the fixed catalogue and its self tests. There is no fuzzy name matching.
import {day} from './types.mjs'
const kinds={M:['pmid','n'],R:['pmid','n'],A:['us','eu']}
export function sheet(rows,reference=false){
  const result=new Map()
  for(const row of rows){
    if(!row||!/^([MRA])([1-9]\d*)\.([1-9]\d*)$/.test(row.id))throw Error('Invalid case ID')
    if(result.has(row.id))throw Error('Duplicate case '+row.id)
    if(reference&&!row.label)throw Error('Missing case label')
    for(const key of kinds[row.id[0]]){
      if(!Object.hasOwn(row,key)){
        if(reference)throw Error('Missing field '+key)
        continue
      }
      const v=row[key]
      if(v===null)continue
      if(key==='n'){
        if(!Number.isSafeInteger(v)||v<1)throw Error('Invalid N '+row.id)
      }else if(key==='pmid'){
        if(typeof v!=='string'||!/^\d{6,9}$/.test(v)||v.startsWith('0'))throw Error('Invalid PMID')
      }else day(v)
    }
    result.set(row.id,row)
  }
  return result
}
export function agreement(reference,observations){
  const ref=sheet(reference,true),obs=sheet(observations)
  if(!ref.size)throw Error('Empty reference')
  for(const key of obs.keys())if(!ref.has(key))throw Error('Unknown answer '+key)
  const checks=[]
  for(const [id,row] of ref){
    for(const field of kinds[id[0]]){
      const a=obs.get(id)??{}
      const expected=row[field],value=a[field]
      const status=expected===null?'unresolved reference':value===undefined?'omitted':
        value===null?'no value':value===expected?'match':'different'
      checks.push({id,label:row.label,field,expected,value:value??null,status})
    }
  }
  function summarise(items) {
    const totals={cases:new Set(items.map(x=>x.id)).size,complete:0,fields:items.length,comparable:0,match:0}
    const incomplete=new Set()
    for(const x of items){
      if(x.status!=='unresolved reference')totals.comparable++
      if(x.status!=='match')incomplete.add(x.id)
      totals[x.status]=(totals[x.status]??0)+1
    }
    totals.complete=totals.cases-incomplete.size
    return totals
  }
  return {all:summarise(checks),projects:Object.fromEntries(Object.keys(kinds).map(k=>[k,summarise(checks.filter(x=>x.id.startsWith(k)))])),
    fields:Object.fromEntries([...new Set(checks.map(x=>x.field))].map(k=>[k,summarise(checks.filter(x=>x.field===k))])),
    checks}
}
