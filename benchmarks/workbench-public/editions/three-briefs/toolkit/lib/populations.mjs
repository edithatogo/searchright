// SPDX-License-Identifier: Apache-2.0
// The relationship must be stated by the caller. Distinct reports alone never establish independence.
const pos=(n,allowZero=false)=>{
  if(!Number.isSafeInteger(n)||n<(allowZero?0:1))throw Error('Expected whole count')
  return n
}
export function stages({entered,assigned,treated,analysed}){
  const values={entered,assigned,treated,analysed}
  for(const [key,n] of Object.entries(values)){
    if(n==null)values[key]=null
    else pos(n,key!=='entered')
  }
  for(const [first,second] of [['entered','assigned'],['assigned','treated'],['assigned','analysed']]){
    if(values[first]!=null&&values[second]!=null&&values[first]<values[second])throw Error('Invalid flow '+second)
  }
  function gap(a,b){
    return a===null||b===null?null:a-b
  }
  // ITT can include patients never treated. Do not require analysed <= treated.
  return {...values,preAllocationGap:gap(values.entered,values.assigned),
    neverTreated:gap(values.assigned,values.treated),
    outsideAnalysis:gap(values.assigned,values.analysed)}
}
export function twoStudies(x,y,union=null){
  pos(x);pos(y);pos(x+y)
  const assignments=x+y,lo=Math.max(x,y)
  if(union===null)return {assignments,distinct:null,minDistinct:lo,maxDistinct:assignments,
    overlap:null,minOverlap:0,maxOverlap:Math.min(x,y)}
  if(pos(union)<lo||union>assignments)throw Error('Impossible union')
  const overlap=assignments-union
  return {assignments,distinct:union,overlap,onlyFirst:x-overlap,onlySecond:y-overlap}
}
export function reconcile(sets,total){
  if(!Array.isArray(sets)||sets.length<2)throw Error('Two or more parent trials required')
  const ids=new Set(),rows=sets.map(r=>{
    if(!r.id||ids.has(r.id))throw Error('Duplicate or missing trial')
    ids.add(r.id)
    return {id:r.id,...stages(r)}
  })
  const sum=k=>rows.every(r=>r[k]!=null)?pos(rows.reduce((a,x)=>a+x[k],0),true):null
  const expected=sum('analysed')
  if(total!==null)pos(total,true)
  return {rows,assigned:sum('assigned'),analysed:expected,excluded:sum('outsideAnalysis'),pooled:total,
    difference:expected==null||total==null?null:total-expected,
    note:'This checks arithmetic. It does not establish disjoint populations or compatible endpoints.'}
}
export function examples(rows){
  const get=id=>{
    const row=rows.find(r=>r.id===id)
    if(!row)throw Error('Missing '+id)
    return row
  }
  const f=get('M2.1'),g=get('M2.2'),p=get('M2.3'),s=get('R1.4'),t=get('R1.1')
  function read(text,re){
    const m=text.match(re)
    if(!m)throw Error('Review the changed source mapping')
    return Number(m[1])
  }
  return [
    {label:'FIDELITY',ids:[f.id,g.id,p.id],calculation:reconcile([f,g].map(x=>({id:x.id,assigned:x.n,
      analysed:read(x.basis,/(\d+) analysed/)})),read(p.basis,/(\d+) analysed/))},
    {label:'SIMPLIFY',ids:[s.id],calculation:twoStudies(370,477,s.n),
     source:'https://pubmed.ncbi.nlm.nih.gov/36343646/',locator:'Findings. One assignment per person in each trial.'},
    {label:'TRAFFIC and TRANSPORT',ids:[t.id],calculation:stages({assigned:t.n,treated:read(t.basis,/(\d+) treated/)})}
  ]
}
