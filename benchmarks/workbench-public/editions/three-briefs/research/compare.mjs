// SPDX-License-Identifier: Apache-2.0
import {readFileSync,writeFileSync} from 'node:fs'
import {csv} from '../toolkit/lib/csv.mjs'
import {audit} from '../toolkit/lib/triage.mjs'
import assert from 'node:assert/strict'
const get=n=>JSON.parse(readFileSync(new URL(n+'.json',import.meta.url),'utf8'))
const before=get('direct'),after=get('reviewed'),obs=get('observed')
const r=audit(before,obs,after)
assert.deepEqual(JSON.parse(JSON.stringify(r)),get('discrepancies'))
const release=get('../tables/records')
const index=new Map(release.map(x=>[x.id,x]))
const data=before.map(x=>{
 const y=after.find(p=>p.id===x.id),z=obs.find(p=>p.id===x.id),a=x.id[0]==='A'
 const getStatus=which=>which.checks.filter(p=>p.id===x.id).map(q=>q.status).join(' / ')
 const row=index.get('current/'+x.id)
 return {case_id:x.id,target:x.label,primary_link:x.source??x.FDA,eu_link:x.EMA,additional_links:y.additionalSources?.join(' '),
  pmid:x.pmid,wb_pmid:z.pmid,direct_n:x.n,wb_main_n:z.n,wb_secondary_randomised_n:z.randomised,
  reviewed_n:y.n,basis:y.basis,primary_numeric_returned:a?null:z.numericPrimaryProvided,
  direct_us:x.us,direct_eu:x.eu,wb_us:z.us,wb_eu:z.eu,substance:x.substance,
  result_or_indication:y.result??y.original_US,initial_comparison:getStatus(r.frozen),after_check:getStatus(r.after),
  review:y.review,locator:y.locator,group:row.family,candidate_new:row.new_group_candidate}
})
assert.equal(data.length,60)
assert.equal(data.filter(x=>x.candidate_new).length,59)
assert.equal(data.filter(x=>x.primary_numeric_returned===false).length,6)
for(const [name,selection] of [['checked',data],['exceptions',data.filter(x=>x.review)]]){
 const out=csv(Object.keys(data[0]),selection)
 const file=new URL(name+'.csv',import.meta.url)
 if(process.argv.includes('--verify'))assert.equal(readFileSync(file,'utf8'),out)
 else writeFileSync(file,out,{flag:'wx',mode:0o600})
}
console.log(JSON.stringify({frozen:r.frozen.all,after:r.after.all,annotated:r.exceptions}))
