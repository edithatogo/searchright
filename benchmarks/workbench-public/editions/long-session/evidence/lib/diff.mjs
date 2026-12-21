// SPDX-License-Identifier: Apache-2.0
// Compare decoded evidence by source identity across exports.
// A citation change yields a removal and addition. Never guess a match from row order.
function identity(r){
  if(!Array.isArray(r.sources)||r.sources.length===0)throw Error('Missing evidence links')
  const links=r.sources.filter(s=>['source','pubmed','FDA','EMA','EMA_overview'].includes(s.role))
  if(!links.length)throw Error('Missing main evidence link')
  const parts=[r.project,...links.map(x=>x.url).sort()]
  if(r.kind==='endpoint')parts.push(r.name)
  if(r.project==='rare')parts.push(r.kind)
  return JSON.stringify(parts)
}
function index(records){
  const m=new Map()
  for(const r of records){
    const key=identity(r)
    if(m.has(key))throw Error('Ambiguous source identity '+key)
    m.set(key,r)
  }
  return m
}
function changes(before,after,ignore=[]){
  const keys=[...new Set([...Object.keys(before),...Object.keys(after)])].sort()
  return keys.filter(k=>!ignore.includes(k)&&before[k]!==after[k]).map(field=>({
    field,before:before[field],after:after[field],
    status:!Object.hasOwn(before,field)?'new field':!Object.hasOwn(after,field)?'removed field':
      before[field]===null?'now reported':after[field]===null?'no longer reported':'revised'
  }))
}
export function diff(before,after){
  const a=index(before),b=index(after)
  const out={removed:[],added:[],moved:[],revised:[],sameValues:0}
  for(const [key,left] of a){
    const right=b.get(key)
    if(!right){out.removed.push({key,id:left.id});continue}
    const pair={key,was:left.id,now:right.id}
    if(left.id!==right.id)out.moved.push(pair)
    const raw=changes(left.payload,right.payload)
    const typed=changes(left.typed,right.typed,['id','parent'])
    if(raw.length||typed.length)out.revised.push({...pair,raw,typed})
    else out.sameValues++
  }
  for(const [key,r] of b)if(!a.has(key))out.added.push({key,id:r.id})
  return out
}
