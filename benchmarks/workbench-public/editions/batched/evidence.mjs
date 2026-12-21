#!/usr/bin/env node
// SPDX-License-Identifier: Apache-2.0
import {derive,brief,exportsFor,save,verify} from './lib/results.mjs'
import {three} from './lib/three.mjs'
import {edition} from './lib/browser.mjs'
import {load} from './lib/study.mjs'
import {at,elapsed} from './lib/calendar.mjs'
import {membership,pairedRange} from './lib/subsets.mjs'
import {evaluateSplit} from './lib/linkage.mjs'
import {decision} from './lib/intervals.mjs'
import {encode,json,requireThat} from './lib/core.mjs'
const usage={
 summary:'',case:'CASE',family:'FAMILY',asof:'DATE',days:'SERIES FIRST SECOND',
 three:'INPUT.json',membership:'INPUT.json',paired:'INPUT.json',margin:'INPUT.json',split:'SPLIT.json',
 export:'NEW_DIRECTORY',verify:'DIRECTORY',review:'NEW_DIRECTORY','verify-review':'DIRECTORY',help:''
}
function main(action='summary',...args){
 requireThat(Object.hasOwn(usage,action),'Unknown command. Use help.')
 const syntax=usage[action]
 requireThat(args.length===(syntax?syntax.split(' ').length:0),'Usage: node evidence.mjs '+action+' '+syntax)
 if(action==='help')return usage
 const [x,y,z]=args
 if(action==='three')return three(json(x))
 if(action==='membership')return membership(json(x))
 if(action==='paired')return pairedRange(json(x))
 if(action==='margin')return decision(json(x))
 const data=derive()
 const {study,actions}=data
 if(action==='summary')return brief(data)
 if(action==='case'){
   const c=study.cases.find(c=>c.id===x)
   requireThat(c,'Unknown question')
   return c
 }
 if(action==='family'){
   const entry=study.links.find(f=>f.group===x)
   requireThat(entry,'Unknown family')
   const records=study.cases.flatMap(c=>c.records).filter(r=>entry.reports.includes(r.id))
   return {entry,records}
 }
 if(action==='asof')return at(actions,x)
 if(action==='days')return elapsed(actions,x,y,z)
 if(action==='split'){
   const {train,test}=json(x)
   requireThat(Array.isArray(train)&&train.length&&Array.isArray(test)&&test.length,'Specify both partitions')
   return evaluateSplit(study.cases.flatMap(c=>c.records),train,test)
 }
 if(action==='review'||action==='verify-review'){
   const files=edition(data,load('research/observations.json'),load('timing/jobs.json'))
   return action==='review'?save(x,files):verify(x,files)
 }
 if(action==='export')return save(x,exportsFor(data))
 if(action==='verify')return verify(x,exportsFor(data))
 throw Error('No such action')
}
try{process.stdout.write(encode(main(...process.argv.slice(2))))}
catch(err){process.stderr.write(err.message+'\n');process.exitCode=1}
