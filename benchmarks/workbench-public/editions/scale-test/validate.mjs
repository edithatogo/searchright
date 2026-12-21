// SPDX-License-Identifier: Apache-2.0
// Run node validate.mjs example.json. Structure and consistency checks only.
import {readFileSync} from 'node:fs'
import {pathToFileURL} from 'node:url'
const number = n=>Number.isSafeInteger(n)&&n>=0
const positive = n=>number(n)&&n>0
const date = s=>typeof s==='string' && /^\d{4}-\d\d-\d\d$/.test(s) && Number.isFinite(Date.parse(s)) && new Date(s).toISOString().slice(0,10)===s
const url = s=> typeof s==='string' && URL.canParse(s) && new URL(s).protocol==='https:'
const text = s => typeof s==='string' && s.trim().length>0
const tuple = (a,k)=>Array.isArray(a)&&a.length===k
export function validate(d){
  const errors=[], ids=new Set(), families=new Map(), trials=new Map(), histories=new Set()
  const fail=(id,rule)=>errors.push({id,rule})
  const groups=['trials','screening','decisions','syntheses']
  if(d?.version!==1 || !groups.every(k=>Array.isArray(d[k])) || !groups.some(k=>d[k].length))return [{id:'input',rule:'schema'}]
  for(const k of groups) for(const a of d[k]){
    if(!a||!text(a.id))return [{id:k,rule:'id required'}]
    if(ids.has(a.id))fail(a.id,'duplicate id')
    ids.add(a.id)
    if(k!=='syntheses'&&!url(a.source))fail(a.id,'source required')
  }
  for(const a of d.trials){
    const {id,n,arms,events,effect,unit,measure,outcome}=a
    trials.set(id,a)
    if(!positive(n)||!text(outcome)||!['people','recurrent'].includes(unit)||!text(measure))fail(id,'trial definition')
    if(!tuple(arms,2)||!(arms.every(x=>x===null)||(arms.every(positive)&&arms[0]+arms[1]===n)))fail(id,'arm total')
    if(!tuple(events,2)||!events.every((v,i)=>v===null||(number(v)&&(unit==='recurrent'||v<=(arms?.[i]??n)))))fail(id,'event counts')
    if(!tuple(effect,3)||!(effect.every(x=>x===null)||(effect.every(Number.isFinite)&&effect[1]<=effect[0]&&effect[0]<=effect[2]&&(!['HR','RR','rate ratio'].includes(measure)||effect[1]>0))))fail(id,'effect interval')
    const f=a.families
    if(!Array.isArray(f)||!f.length||!f.every(text)||new Set(f).size!==f.length||typeof a.new!=='boolean'){fail(id,'family list');continue}
    if(a.new){
      if(f.length!==1||families.has(f[0]))fail(id,'additional independent trial')
      else families.set(f[0],n)
    }
  }
  for(const a of d.trials)if(!a.new&&Array.isArray(a.families)){
    if(a.families.some(k=>!families.has(k))||a.families.reduce((s,k)=>s+families.get(k),0)!==a.n)fail(a.id,'full pooled denominator')
  }
  for(const a of d.syntheses){
    if(!Array.isArray(a.records)||!a.records.length||a.records.some(k=>!trials.has(k))){fail(a.id,'missing trial');continue}
    const rows=a.records.map(k=>trials.get(k)), seen=rows.flatMap(r=>r.families)
    if(seen.length!==new Set(seen).size)fail(a.id,'cohort reused')
    if(rows.reduce((s,r)=>s+r.n,0)!==a.n)fail(a.id,'combined n')
    if(['measure','unit','outcome'].some(k=>new Set(rows.map(r=>r[k])).size>1))fail(a.id,'estimand mismatch')
  }
  const cohortCounts=new Map()
  for(const a of d.screening){
    const {id,denominator:n,positive:p,cases:c,yield100k:y,precision,approx,cohort,scope}=a
    if(!text(cohort)||!text(scope)||!positive(n)||typeof approx!=='boolean')fail(id,'screening definition')
    if(p!==null&&(!number(p)||p>n))fail(id,'screen positive')
    if(c!==null&&(!number(c)||c>n||(p!==null&&c>p)))fail(id,'case count')
    if(c===null){
      if(y!==null||precision!=='unknown')fail(id,'unknown yield required')
    }else{
      const est=Math.floor((2*c*10000000+n)/(2*n))/100
      if(!Number.isSafeInteger(2*c*10000000+n)||y!==est||precision!==(approx?'approximate':'rounded'))fail(id,'yield or precision')
    }
    if(!approx&&positive(n)){
      if(cohortCounts.has(cohort)&&cohortCounts.get(cohort)!==n)fail(id,'cohort denominator changes')
      cohortCounts.set(cohort,n)
    }
  }
  for(const a of d.decisions){
    const {id,brand,region,first,conversion,funding}=a, k=JSON.stringify([brand,region])
    if(histories.has(k))fail(id,'duplicate first decision')
    histories.add(k)
    if(!text(brand)||!text(region)||!date(first))fail(id,'first decision')
    if(conversion!==null&&(!date(conversion)||conversion<=first))fail(id,'conversion order')
    if(funding!==null&&(![true,false].includes(funding)||!url(a.fundingSource)||a.fundingSource===a.source))fail(id,'independent funding record required')
  }
  return errors
}
if(process.argv[1] && import.meta.url===pathToFileURL(process.argv[1]).href){
  if(!process.argv[2])throw Error('Run node validate.mjs example.json')
  const errors=validate(JSON.parse(readFileSync(process.argv[2],'utf8')))
  console.log(JSON.stringify({valid:errors.length===0,errors},null,2))
  process.exitCode=errors.length?1:0
}
