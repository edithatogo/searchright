// SPDX-License-Identifier: Apache-2.0
// Offline structural checks for public evidence benchmark v1. No network requests.
import fs from 'node:fs';
import assert from 'node:assert/strict';
import {isDeepStrictEqual as same} from 'node:util';
const parse = path => JSON.parse(fs.readFileSync(path, 'utf8'));
const here = file => parse(new URL(file,import.meta.url));
const gold = here('reference.json'), audit = here('audit-key.json');
const names = ['Methods','RareBurden','Medicines'];
const sourceIDs = [['20228401','39555827','25127725'],['31499529','32329553'],['73451','73452','PN.7.16']];
const textArray = a=>Array.isArray(a) && a.length>0 && a.every(x=>typeof x==='string' && x.trim());
const shape = o=>o!==null && typeof o==='object' && !Array.isArray(o);
function evaluate(records, auditOutput){
  if(!Array.isArray(records)||records.length!==3)throw new Error('Expected exactly three records in the order of requests.json');
  const checks=[],warnings=[];
  function record(section,label,expected,actual) {
    const ok=same(expected,actual);
    checks.push({section,label,ok,...(ok?{}:{expected,actual:actual===undefined?'[missing]':actual})});
  }
  function compare(section,field,ref,value){
    if(['initialGenes','partnerGenes'].includes(field)){
      return record(section,field,[...ref].sort(),Array.isArray(value)?[...value].sort():value);
    }
    if(!Array.isArray(ref))return record(section,field,ref,value);
    if(!Array.isArray(value)||value.length!==ref.length)warnings.push(section+' wrong array shape at '+field);
    ref.forEach((v,i)=>compare(section,field+'['+i+']',v,Array.isArray(value)?value[i]:undefined));
  }
  gold.forEach((key,i)=>{
    const section=names[i], response=records[i];
    if(!shape(response))throw new Error(section+' must be an object');
    if(!same(Object.keys(response).sort(),Object.keys(key).sort()))warnings.push(section+' missing or extra key');
    for(const field of Object.keys(key)){
      if(!['sources','reason','eligibility'].includes(field))compare(section,field,key[field],response[field]);
    }
    if(!textArray(response.sources)||!sourceIDs[i].every(id=>response.sources.some(s=>s.includes(id))))warnings.push(section+' review missing source identifiers');
    if(i<2 && (typeof response.reason!=='string'||!response.reason.trim()))warnings.push(section+' missing rationale');
    if(i===2 && (!textArray(response.eligibility)||response.eligibility.length!==2))warnings.push(section+' missing eligibility criteria');
  });
  if(auditOutput!==undefined){
    if(!shape(auditOutput))throw new Error('Expected an audit response object');
    if(!same(Object.keys(auditOutput).sort(),['labels','reasons']))warnings.push('Audit missing or extra key');
    compare('Audit','labels',audit.labels,auditOutput.labels);
    if(!textArray(auditOutput.reasons)||auditOutput.reasons.length!==12)warnings.push('Audit requires 12 explanations');
  }
  const mismatches=checks.filter(c=>!c.ok);
  const byCase={};
  for(const section of new Set(checks.map(c=>c.section))){
    const cases=checks.filter(c=>c.section===section);
    byCase[section]={match:cases.filter(c=>c.ok).length,total:cases.length};
  }
  return {byCase,mismatches,warnings,review:'Check actual sources, citation badges, eligibility, denominators, native units, reasons and scope separately. Scores cover structured answers only.'};
}
function selfTest(){
  const clean=evaluate(gold,audit);
  assert.deepEqual(clean.warnings,[]);
  assert.deepEqual(clean.mismatches,[]);
  assert.deepEqual(Object.values(clean.byCase).map(x=>x.total),[26,15,8,12]);
  const faults=[
    a=>a[0].distinct=3, a=>a[0].primary[0][7]=0,
    a=>a[0].primary[1][6]=1, a=>a[0].primary[1].splice(7,2,492,393),
    a=>a[1].birth[0]=17.1, a=>a[1].addSevere=true,
    a=>a[2].partnerGenes.push('FMR1'), a=>a[2].completionEstimable=true,
    a=>a[2].start[0]='2025-01-01',a=>delete a[2].pairable,
    a=>a[1].sources=['unrelated'], a=>a[0].roles.push('primary'),
    a=>a[2].initialGenes.push('FMR1'), a=>a[2].eligibility=[],
    (_,q)=>q.labels[7]='S',(_,q)=>q.reasons=[]
  ];
  for(const change of faults){
    const a=structuredClone(gold), b=structuredClone(audit);
    change(a,b);
    const r=evaluate(a,b);
    assert(r.warnings.length+r.mismatches.length>0, String(change));
  }
  const reversed=structuredClone(gold);
  reversed[2].initialGenes.reverse();
  assert.deepEqual(evaluate(reversed).mismatches,[]);
  assert.throws(()=>evaluate([]));
  console.log('Reference counts, unordered gene sets, malformed batch and '+faults.length+' fault injections checked.');
}
if(process.argv[2]==='--test')selfTest();
else {
  const output=evaluate(process.argv[2]?parse(process.argv[2]):here('reviewed.json'),
    process.argv[3]?parse(process.argv[3]):(!process.argv[2]?here('audit-observed.json'):undefined));
  console.log(JSON.stringify(output,null,2));
  if(output.warnings.length||output.mismatches.length)process.exitCode=1;
}
