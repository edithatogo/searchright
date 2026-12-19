// SPDX-License-Identifier: Apache-2.0
// Selected prior comparisons. Each estimate is checked against the frozen extraction.
// No automatic inference of outcome equivalence, scale conversion or pooling.
const map=[
 ['M1.1','MACE','HR','time to first','randomisation','placebo',.86,.74,.99,95.02],
 ['M1.2','MACE','HR','time to first','randomisation','placebo',.86,.75,.97],
 ['M1.3','MACE','HR','time to first','randomisation','placebo',.93,.84,1.03],
 ['M1.3','CV death or HF admission','HR','time to first','randomisation','placebo',.83,.73,.95],
 ['M1.4','MACE','HR','time to first','randomisation','placebo',.97,.85,1.11,95.6],
 ['M2.1','kidney composite 40%','HR','time to first','randomisation','placebo',.82,.73,.93],
 ['M2.2','CV composite','HR','time to first','randomisation','placebo',.87,.76,.98],
 ['M2.3','CV composite','HR','time to first','randomisation','placebo',.86,.78,.95],
 ['M2.3','kidney composite 57%','HR','time to first','randomisation','placebo',.77,.67,.88],
 ['M2.4','UACR','geometric mean ratio','6 months','randomisation','placebo',.75,.65,.87],
 ['M3.1','stroke','HR','90 days','randomisation','aspirin',.68,.57,.81],
 ['M3.2','major ischaemic events','HR','90 days','randomisation','aspirin',.75,.59,.95],
 ['M3.3','stroke or death','HR','30 days','randomisation','aspirin',.83,.71,.96],
 ['M3.4','stroke','HR','90 days','randomisation','aspirin',.79,.66,.94],
 ['M4.1','utility-weighted mRS','points','90 days','randomisation','standard care',2,1.1,3,95,'credible'],
 ['M4.2','mRS ordinal shift','OR','90 days','randomisation','standard care',2.77,null,null,null],
 ['M4.3','mRS ordinal shift','generalised OR','90 days','randomisation','standard care',1.51,1.20,1.89],
 ['M4.4','mRS ordinal shift','generalised OR','90 days','randomisation','standard care',1.37,1.11,1.69],
 ['M5.1','weight change','percentage points','68 weeks','baseline','placebo plus intensive therapy',-10.3,-12,-8.6],
 ['M5.2','weight change','percentage points','48 weeks','after drug run-in','switch to placebo',-14.8,-16,-13.5],
 ['M5.3','weight change','percentage points','72 weeks','after lifestyle response','placebo',-20.8,-23.2,-18.5],
 ['M5.4','weight change','percentage points','52 weeks','after drug run-in','switch to placebo',-19.4,-21.2,-17.7]
]
export function effects(db){
  const index=new Map()
  return map.map(([record,outcome,unit,period,start,control,value,low,high,level=95,type='confidence'])=>{
    const id='prior/'+record
    const row=db.prepare('select raw,pmid,name,family from overview join evidence using(id,pmid,name) where id=?').get(id)
    const r=JSON.parse(row.raw)
    const numbers=r.result.replaceAll('−','-').replaceAll('–',' ').match(/-?\d+(?:\.\d+)?/g).map(Number)
    if([value,low,high].some(x=>x!==null&&!numbers.includes(x)))throw Error('Check estimate '+id)
    if((low===null)!==(high===null)||low!==null&&!(low<=value&&value<=high))throw Error('Invalid interval')
    const seq=(index.get(id)??0)+1
    index.set(id,seq)
    return {key:record+'#'+seq,id,family:row.family,name:row.name,source:r.source,
      outcome,unit,period,start,control,value,low,high,level,type:low===null?null:type}
  })
}
export function contrast(db,keys){
  if(keys.length<2||new Set(keys).size!==keys.length)throw Error('Choose at least two different keys')
  const rows=effects(db)
  const selected=keys.map(k=>{
    const x=rows.find(r=>r.key===k)
    if(!x)throw Error('Unknown comparison '+k)
    return x
  })
  const flags=[]
  if(new Set(selected.map(x=>x.family)).size<selected.length)flags.push('shared source group')
  for(const axis of ['outcome','unit','period','start','control','level','type']){
    if(new Set(selected.map(x=>x[axis])).size>1)flags.push('different '+axis)
  }
  if(selected.some(r=>r.type===null))flags.push('missing interval')
  return {selected,flags,action:flags.length?'resolve differences':'check trial eligibility and estimands',
    note:'Selected comparisons only. Review exact component definitions, drugs, durations, populations and analysis sets in the original reports. No pooled effect computed.'}
}
