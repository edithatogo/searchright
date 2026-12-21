// SPDX-License-Identifier: Apache-2.0
// One graph for shared evidence. Topical links must never contribute to cohort identity.
import {hash} from './data.mjs'
export function graph(rows,links=[]){
  const edges=new Map(),parent=new Map(rows.map(r=>[r.id,r.id]))
  function root(key){
    if(!parent.has(key))throw Error('Unknown evidence key '+key)
    while(key!==parent.get(key))key=parent.get(key)
    return key
  }
  function add(from,to,reason,bind=true){
    if(!reason||!from||!to||from===to)throw Error('Invalid edge')
    const [left,right]=[from,to].sort()
    const [a,b]=[root(left),root(right)].sort()
    if(bind)parent.set(b,a)
    const key=JSON.stringify([left,right,reason])
    if(edges.has(key)&&edges.get(key).bind!==bind)throw Error('Inconsistent relation')
    edges.set(key,{left,right,reason,bind})
  }
  const seen=new Map()
  for(const r of rows){
    if(r.id.startsWith('legacy/')){
      for(const x of r.raw.relationships)add(r.id,'legacy/'+x.related,x.relation)
    }
    for(const url of r.refs){
      const u=new URL(url)
      u.hash=''
      if(seen.has(u.href)){
        const prior=seen.get(u.href)
        if(prior!==r.id)add(prior,r.id,'shared source')
      }else seen.set(u.href,r.id)
    }
  }
  for(const [a,b,reason,mode='group'] of links){
    if(!['group','topic'].includes(mode))throw Error('Invalid link mode')
    add(a,b,reason,mode==='group')
  }
  const groups=new Map()
  for(const r of rows){
    const key=root(r.id)
    if(!groups.has(key))groups.set(key,[])
    groups.get(key).push(r.id)
  }
  const buckets=[...groups].map(([key,ids])=>({key,ids:ids.sort(),
    fold:parseInt(hash('evidence/2/'+key).slice(0,8),16)%5,
    seenBefore:ids.some(x=>!x.startsWith('current/')),
    hasCurrent:ids.some(x=>x.startsWith('current/'))}))
  return {edges:[...edges.values()],buckets}
}
export const baseLinks=[
  ['prior/M2.1','prior/M2.3','FIDELITY reuses FIDELIO-DKD'],
  ['prior/M2.2','prior/M2.3','FIDELITY reuses FIGARO-DKD'],
  ...[['M1.1','A2.1'],['M1.3','A2.2'],['M2.1','A2.3'],['M2.2','A2.3'],['M2.4','A2.3'],
    ['M5.1','A2.4'],['M5.2','A2.4'],['R4.1','A3.1'],['R4.2','A4.1'],['R4.3','A3.2'],
    ['R4.4','A4.2'],['R5.3','A5.2'],['R5.4','A5.4']]
    .map(([r,m])=>['prior/'+r,'prior/'+m,'substance topic only','topic'])
]
