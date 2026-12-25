// SPDX-License-Identifier: Apache-2.0
import {readFileSync,readdirSync,mkdirSync,writeFileSync} from 'node:fs'
import {join} from 'node:path'
import {sha,encode,requireThat,ordered} from './core.mjs'
import {readCards,load,tables} from './study.mjs'
import {auditIntervals,intervalTable} from './intervals.mjs'
import {validateCalendar,actionTable,elapsed} from './calendar.mjs'
import {checkApplications} from './subsets.mjs'
import {csv} from './csv.mjs'
export function derive(){
 const study=readCards()
 const plan=load('timing/plan.json')
 requireThat(plan.questions.length===study.questions,'Missing planned question')
 const actions=validateCalendar(load('data/actions.json'),study.cases)
 const intervals=auditIntervals(load('data/intervals.json'),study.cases)
 const applications=checkApplications(load('data/subsets.json'),study.cases)
 const spans=[
   elapsed(actions,'A5-EU-2','decision','revocation'),
   elapsed(actions,'A6-US-3','request','withdrawal'),
   elapsed(actions,'A8-US-10','announcement','withdrawal')]
 return {study,actions,intervals,applications,spans}
}
export function brief(data){
 const {study:s,actions,intervals,applications,spans}=data
 return {questions:s.questions,sourceRows:s.facts,distinctDocumentIds:s.distinctDocumentIds,
   previousMatches:s.priorMatches,familyLabels:s.families,repeatedFamilies:s.repeatedFamilies,
   missingOriginal:s.missingOriginal,actions:actions.reduce((n,x)=>n+x.events.length,0),series:actions.length,
   intervals:intervals.checks.length,subsets:applications.length,
   days:spans.map(x=>[x.id,x.days]),caution:s.caution}
}
export function exportsFor(data){
 const {study:s,actions,intervals,applications,spans}=data
 const intervalsCompared=intervals.comparisons.map(r=>({...r,different:r.different.join(' | ')}))
 const subsets=applications.map(({input:i,computed:c})=>({
  parent:i.parent,question:i.id,left:i.left.label,nLeft:i.left.n,leftSource:i.left.source,
  right:i.right.label,nRight:i.right.n,rightSource:i.right.source,assumption:i.assumption,
  low:c.overlap[0],high:c.overlap[1],rosterEquality:c.sameMembership,note:i.note
 }))
 const duration=spans.map(x=>({series:x.id,from:x.first.kind,until:x.second.kind,
   begin:x.first.date,end:x.second.date,days:x.days,a:x.first.url,b:x.second.url}))
 const table=rows=>csv(Object.keys(rows[0]),rows)
 return {...tables(s),'actions.csv':actionTable(actions),'durations.csv':table(duration),
   'intervals.csv':intervalTable(intervals),'pair-checks.csv':table(intervalsCompared),
   'subsets.csv':table(subsets),'analysis.json':encode(data),'summary.json':encode(brief(data))}
}
export function save(path,files){
 const names=ordered(Object.keys(files))
 requireThat(names.length>0&&names.every(x=>/^[a-z0-9-]+\.(csv|json|html)$/.test(x)),'Expected local export filenames')
 mkdirSync(path,{mode:0o700})
 for(const name of names)writeFileSync(join(path,name),files[name],{flag:'wx',mode:0o600})
 return verify(path,files)
}
export function verify(path,files){
 const entries=readdirSync(path,{withFileTypes:true})
 requireThat(entries.every(x=>x.isFile()),'Only ordinary files allowed')
 requireThat(JSON.stringify(ordered(entries.map(x=>x.name)))===JSON.stringify(ordered(Object.keys(files))),'Edition file set changed')
 const sums={}
 for(const [name,body] of Object.entries(files)){
    const bytes=readFileSync(join(path,name))
    requireThat(bytes.equals(Buffer.from(body)),'Derived file mismatch '+name)
    sums[name]=sha(bytes)
 }
 return {files:entries.length,sums}
}
