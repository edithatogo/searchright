// SPDX-License-Identifier: Apache-2.0
import {readFileSync,writeFileSync} from 'node:fs'
import {csv} from '../evidence/lib/csv.mjs'
const read=path=>JSON.parse(readFileSync(new URL(path,import.meta.url),'utf8'))
const save=(path,rows)=>writeFileSync(new URL(path,import.meta.url),csv(Object.keys(rows[0]),rows),{flag:'wx'})
const timings=read('timings.json'),log=read('activity.json')
save('phases.csv',timings.timeline)
const turns=log.turns.map(([task,sent,firstGenerating,lastGenerating,firstDone])=>{
  const project='MRA'.indexOf(task[0]),n=Number(task[1])-1
  const [topic,targets,question]=log.plan.grid[n][project].split('|')
  return {task,topic,targets,question,sent,firstGenerating,lastGenerating,firstDone,thread:log.threads[task==='R5'?3:project]}
})
save('jobs.csv',turns)
const reviewed=read('../research/reviewed.json'),baseline=read('../research/direct.json'),obs=read('../research/observed.json')
const checks=read('../research/agreement.json').checks
const post=read('../research/after-review.json').checks
const records=reviewed.map(r=>{
 const {id,label}=r
 const before=baseline.find(x=>x.id===id)
 const wb=obs.find(x=>x.id===id)
 const pair=id[0]==='A'?['us','eu']:['pmid','n']
 const [x,y]=pair
 const note=(c)=>c.filter(q=>q.id===id).map(q=>q.status).join(' / ')
 return {id,label,field1:x,field2:y,direct1:before[x],direct2:before[y],workbench1:wb[x],workbench2:wb[y],
   original_agreement:note(checks),reviewed1:r[x],reviewed2:r[y],after_review:note(post),
   population_or_substance:r.basis??r.substance,result_or_first_US_indication:r.result??r.original_US,
   review:r.review??null,locator:r.locator,source1:r.source??r.FDA,source2:r.EMA??null,
   other_sources:[r.EC,...(r.additionalSources??[])].filter(Boolean).join(' ')}
})
save('../research/checked.csv',records)
save('../research/review-notes.csv',records.filter(x=>x.review))
