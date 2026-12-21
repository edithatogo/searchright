#!/usr/bin/env node
// SPDX-License-Identifier: Apache-2.0
import {output} from '../lib/extract.mjs'
import {lineage,toLinks} from '../lib/lineage.mjs'
import {effects,contrast} from "../lib/effects.mjs"
import {readFileSync,existsSync} from 'node:fs'
import {readBatch,loadFiles} from '../lib/data.mjs'
import {compile,find,detail,summary} from '../lib/database.mjs'
import {audit} from '../lib/triage.mjs'
import {examples,twoStudies,stages} from '../lib/populations.mjs'
import {forxiga,timeline} from '../lib/history.mjs'
import {paired,payload} from '../lib/evaluation.mjs'
import {saveNew,inspect} from '../lib/publish.mjs'
const read=file=>JSON.parse(readFileSync(file,'utf8'))
const root=new URL('../../research/',import.meta.url)
const current=new URL('reviewed.json',root),relation=new URL('links.json',root)
const [cmd,...args]=process.argv.slice(2)
function arity(min,max=min){if(args.length<min||args.length>max)throw Error('See help for arguments')}
function run(){
  const f=loadFiles()
  const extra=existsSync(current)?readBatch(current):null
  const links=extra&&existsSync(relation)?read(relation):[]
  switch(cmd){
    case undefined:case 'help':return [
      'export NEW_FOLDER',
      'lineage BUNDLE.json',
      'effects | compare KEY1 KEY2 [KEY...]',
      'summary | find [terms...] | show ID | examples | prior-check',
      'overlap FIRST SECOND [DISTINCT] | stages FLOW.json',
      'history EVENTS.json BRAND US|EU | save NEW.sqlite | verify DB.sqlite',
      'questions REFERENCE.json | audit DIRECT.json OBSERVED.json REVIEWED.json',
      'paired prior|current REFERENCE.json ANSWER1.json ANSWER2.json']
    case 'save':arity(1);return saveNew(args[0],extra,links)
    case 'verify':arity(1);return inspect(args[0])
    case 'examples':arity(0);return [...examples(f.reviewed.rows),forxiga(f.reviewed.rows)]
    case 'prior-check':arity(0);return audit(f.direct.rows,f.observed.rows,f.reviewed.rows)
    case 'audit':arity(3);return audit(...args.map(read))
    case 'questions':arity(1);return payload(read(args[0]))
    case 'overlap':arity(2,3);return twoStudies(...args.map(Number))
    case 'stages':arity(1);return stages(read(args[0]))
    case 'lineage':arity(1);return {...lineage(read(args[0])),links:toLinks(read(args[0]))}
    case 'history':arity(3);return timeline(read(args[0]),args[1],args[2])
  }
  const db=compile(':memory:',extra,links)
  try{
    switch(cmd){
      case 'export':arity(1);return output(db,args[0])
      case 'effects':arity(0);return effects(db)
      case 'compare':return contrast(db,args)
      case 'summary':arity(0);return summary(db)
      case 'find':return find(db,args)
      case 'show':arity(1);return detail(db,args[0])
      case 'paired':arity(4);if(!['prior','current'].includes(args[0]))throw Error('Choose prior or current')
        return paired(db,...args.slice(1).map(read),args[0])
      default:throw Error('Unknown command')
    }
  }finally{db.close()}
}
try{console.log(JSON.stringify(run(),null,2))}
catch(e){console.error(e.message);process.exitCode=2}
