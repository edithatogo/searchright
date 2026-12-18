#!/usr/bin/env node
// SPDX-License-Identifier: Apache-2.0
import {encode,json,requireThat,ordered,one} from '../lib/core.mjs'
import {registry} from '../lib/provenance.mjs'
import {historyGraph,analyseGraph,benchmarkPartition} from '../lib/catalogue.mjs'
import {graph,contamination} from '../lib/dependencies.mjs'
import {folds} from '../lib/folds.mjs'
import {historicalExamples,sensitivity} from '../lib/sensitivity.mjs'
import {bounds,verifyWitness,compileCohorts} from '../lib/cohorts.mjs'
import {asOf,actionScope} from '../lib/decisions.mjs'
import {priorAtlas,dateEnvelope} from '../lib/atlas.mjs'
import {methods} from '../lib/first-pass.mjs'
import {budget} from '../lib/paired.mjs'
import {overview,fetchCase,trainingPack,evaluation,publish,checkRelease,studentFiles,reviewFiles} from '../lib/workspace.mjs'

import {saveIndex,verifyIndex,searchIndex,chain} from '../lib/relational.mjs'
import {saveExercise} from '../lib/interactive.mjs'
import {auditRounded,tippingPoint,standardise} from '../lib/robustness.mjs'
import {checkExercises,checkEdition,denominatorFiles} from '../lib/edition.mjs'
import {reviewEdition} from '../lib/review.mjs'
const usage={
 validate:'',validateTraining:'',
 review:'OBSERVATIONS.json [NEW_DIRECTORY]',
 rounding:'INPUT.json',tipping:'INPUT.json',transport:'INPUT.json',
 denominators:'TABLES.json [NEW_DIRECTORY]',
 exercise:'NEW_HTML_FILE',
 build:'NEW_DATABASE',verify:'DATABASE',find:'DATABASE TERMS...',chain:'DATABASE ID',
 demo:'',cases:'',show:'CASE',search:'TERM',lookup:'URL',
 profiles:'',effects:'',compare:'KEY KEY',matrix:'PROFILES.json',events:'[ARMS.json]',binary:'INPUT.json',
 bounds:'MODEL.json',witness:'MODEL.json WITNESS.json',sensitivity:'MODEL.json',
 historical:'SIMPLIFY|FIDELITY|APOLLO',dates:'',alternatives:'DATES.json',
 timeline:'HISTORY.json AS_OF [KNOWN_ON]',trace:'ID ID [POLICY]',partition:'[COUNT]',policies:'',
 leakage:'GRAPH.json',folds:'GRAPH.json',budget:'COST.json',
 questions:'bundled|INPUT.json',template:'bundled|INPUT.json',
 score:'bundled|INPUT.json ANSWERS.json',paired:'bundled|INPUT.json LEFT.json RIGHT.json',
 student:'NEW_DIRECTORY',reviewer:'NEW_DIRECTORY',check:'DIRECTORY'
}
function run(command,args){
 if(command==='help'||command==='--help'||!command){
   return {usage:'node bin/evidence.mjs COMMAND [arguments]',commands:usage,network:'none'}
 }
 requireThat(Object.hasOwn(usage,command),'Unknown command. Use help.')
 const signature=usage[command].split(' ').filter(Boolean)
 if(command==='find')return searchIndex(args[0],args.slice(1))
 const min=signature.filter(x=>!x.startsWith('[')).length
 requireThat(args.length>=min&&args.length<=signature.length,'Usage: '+command+' '+usage[command])
 const [a,b,c]=args
 if(command==='validate')return checkEdition()
 if(command==='validateTraining')return checkExercises()
 if(command==='review')return reviewEdition(json(a),b)
 if(command==='rounding')return auditRounded(json(a))
 if(command==='tipping')return tippingPoint(json(a))
 if(command==='transport')return standardise(json(a))
 if(command==='denominators'){
   const files=denominatorFiles(json(a))
   return b?publish(b,files):JSON.parse(files['audit.json'])
 }
 if(command==='exercise')return saveExercise(a)
 if(command==='build')return saveIndex(a)
 if(command==='verify')return verifyIndex(a)
 if(command==='chain')return chain(a,b)
 if(command==='cases')return overview()
 if(command==='show')return fetchCase(a)
 if(command==='lookup')return registry().lookup(a)
 if(command==='search'){
   const idx=registry()
   requireThat(a.trim(),'Supply a search term')
   return [...idx.rows.values()].filter(x=>(x.name+' '+x.id+' '+(x.pmid??'')).toLowerCase().includes(a.toLowerCase()))
    .map(({id,name,project,links,family})=>({id,name,project,links,family}))
 }
 if(command==='demo'){
   const split=benchmarkPartition()
   const {model}=trainingPack()
   const {A,B}=methods('events',[])
   return {catalogue:overview(),teachingExample:[A,B].map(x=>({n:x.n,first:+x.admissionIncidence.toFixed(6),
     allAdmissions:x.admissions,admissionsOrDeath:+x.compositeRisk.toFixed(6)})),
    cohorts:[...historicalExamples(registry()).values()].map(x=>({id:x.id,range:bounds(x.model).range})),
    earlierEvidence:{groups:split.groups,candidates:split.retained,blocked:split.newBlocked},
    historicalDateComparison:priorAtlas().counts,benchmark:{questions:model.key.length,digest:model.packet.fingerprint},
    note:'Fictional admission example, historical records and exploratory research. No treatment guidance.'}
 }
 if(command==='bounds')return bounds(json(a))
 if(command==='witness'){
   const model=json(a)
   compileCohorts(model)
   return {feasible:verifyWitness(model,json(b)),optimality:'not tested'}
 }
 if(command==='sensitivity')return sensitivity(json(a))
 if(command==='historical'){
   const {model}=historicalExamples(registry()).get(one(a,['APOLLO','SIMPLIFY','FIDELITY'],'fixture'))
   return {model,result:bounds(model),sensitivity:sensitivity(model)}
 }
 if(command==='dates')return priorAtlas()
 if(command==='alternatives'){
   const {us,eu}=json(a)
   return dateEnvelope(us,eu)
 }
 if(command==='timeline'){
   const events=json(a)
   requireThat(Array.isArray(events)&&events.length,'No regulatory actions')
   return ordered(events.map(x=>actionScope(x.scope))).map(key=>asOf(events,JSON.parse(key),b,c??b))
 }
 if(command==='partition')return benchmarkPartition('current',a?Number(a):5)
 if(command==='policies'||command==='trace'){
   const {nodes,links}=historyGraph()
   if(command==='policies')return analyseGraph(nodes,links)
   const g=graph(nodes,links,c??'cautious')
   const path=g.explain(a,b)
   return {policy:g.policy,path,linked:path!==null,note:'No path does not establish independence.'}
 }
 if(command==='leakage'||command==='folds'){
   const x=json(a),g=graph(x.nodes,x.links,x.policy)
   return command==='leakage'?contamination(g,x.training,x.test):folds(g,x.options)
 }
 if(command==='budget'){
   const x=json(a)
   return budget(x.routes,x.policy)
 }
 if(['questions','template','score','paired'].includes(command))return evaluation(command,args)
 if(command==='student'||command==='reviewer'){
   const {model,cases,keys}=trainingPack()
   return publish(a,command==='student'?studentFiles(model):reviewFiles(cases,keys,model))
 }
 if(command==='check')return checkRelease(a)
 const r=methods(command,args)
 requireThat(r!==undefined,'This command is unavailable')
 return r
}
try{
 const [cmd,...args]=process.argv.slice(2)
 process.stdout.write(encode(run(cmd,args)))
}catch(e){
 process.stderr.write('Evidence review failed. '+e.message+'\n')
 process.exitCode=1
}
