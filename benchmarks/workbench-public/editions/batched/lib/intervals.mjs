// SPDX-License-Identifier: Apache-2.0
import {array,fields,indexBy,label,one,requireThat} from './core.mjs'
import {csv} from './csv.mjs'

function finite(x,name){
 requireThat(typeof x==='number'&&Number.isFinite(x),'Missing or invalid '+name)
 return x
}
// Bad outcomes only. All estimates use index arm minus comparator on
// the point scale, or index divided by comparator on the ratio scale.
// A one-sided upper confidence bound cannot establish two-sided superiority.
// A post hoc margin is a sensitivity calculation, never a licensed inference.
export function decision(row){
 const required=['id','source','family','population','contrast','outcome','horizon',
  'measure','estimate','interval','lower','upper','margin','marginBasis']
 fields(row,required)
 for(const k of required.slice(0,7))label(row[k],k)
 one(row.measure,['risk ratio','hazard ratio','percentage points'])
 one(row.interval,['two-sided 95%','upper 97.5%','Bayesian 95%'])
 one(row.marginBasis,['prespecified','illustrative','none'])
 const ratio=row.measure!=='percentage points'
 const nullValue=ratio?1:0
 const point=finite(row.estimate,'estimate'),upper=finite(row.upper,'upper bound')
 const oneSided=row.interval==='upper 97.5%',bayes=row.interval==='Bayesian 95%'
 const lower=oneSided?null:finite(row.lower,'lower bound')
 if(oneSided)requireThat(row.lower===null,'Report only an upper confidence limit here')
 requireThat(upper>=point&&(oneSided||lower<=point),'Unordered interval')
 if(ratio)requireThat(point>0&&(oneSided||lower>=0),'Invalid ratio')
 let boundary=null
 if(row.marginBasis==='none')requireThat(row.margin===null,'Unexpected margin')
 else{
   const m=finite(row.margin,'margin')
   requireThat(m>nullValue,'Harm margin must exceed the null')
   requireThat(!bayes,'Require the original posterior decision rule')
   boundary={margin:m,basis:row.marginBasis,headroom:m-upper,
     intervalBelowMargin:upper<m,
     permitted:row.marginBasis==='illustrative'?'sensitivity only':
       upper<m?'strict upper-bound rule met':'strict upper-bound rule unmet'}
 }
 const relation=oneSided?'one-sided only':bayes?'posterior, use study rule':
    upper<nullValue?'below null':lower>nullValue?'above null':'includes null'
 return {id:row.id,nullValue,relation,boundary}
}
export function alignment(x,y){
 const keys=['population','contrast','outcome','horizon','measure','interval']
 const different=keys.filter(k=>x[k]!==y[k])
 const shared=x.family===y.family
 const eligible=!shared&&different.length===0
 return {left:x.id,right:y.id,shared,different,eligible,
   note:'Matching metadata permits further review. It does not establish exchangeability or independent samples.'}
}
export function auditIntervals(entries,cases){
 indexBy(array(entries,'intervals',1))
 const refs=indexBy(cases.flatMap(c=>c.records))
 const checks=entries.map(row=>{
   const r=refs.get(row.source)
   requireThat(r?.groups.includes(row.family),'Trial or source identity mismatch')
   return {...row,...decision(row)}
 })
 const comparisons=entries.flatMap((x,i)=>entries.slice(i+1).map(y=>alignment(x,y)))
 return {checks,comparisons}
}
export function intervalTable({checks}){
 const rows=checks.map(({boundary,nullValue,...r})=>({...r,nullValue,headroom:boundary?.headroom==null?null:+boundary.headroom.toFixed(8),
     rule:boundary?.permitted??'no margin tested'}))
 return csv(Object.keys(rows[0]),rows)
}
