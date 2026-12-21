#!/usr/bin/env node
// SPDX-License-Identifier: Apache-2.0
import {openCatalog,summary,trace,search} from '../lib/catalog.mjs'
import {compare,reuse} from '../lib/compare.mjs'
import {alternative} from '../lib/sensitivity.mjs'
import {auditCohorts} from '../lib/screening.mjs'
import {history} from '../lib/medicines.mjs'
import {linkage} from '../lib/linkage.mjs'
import {exportNew,validate} from '../lib/export.mjs'

const help=`Public evidence review / 1.0
Usage  node bin/evidence.mjs COMMAND [ARGUMENTS]

summary                             Counts, checks and input editions
search [--project rare|atlas|methods] [words...]
show ID                             Exact source, decoded values and links
issues [rare|atlas|methods]         Worklist by concern
compare LABEL_OR_PMID_OR_ID ...     Audit two or more reports
families                            Parents included in multiple reports
definitions                         Same trial under different endpoint definitions
screen ID ID ...                    Audit screening denominator compatibility
changes                             Compare abstract and full report
partners [INTEGER_PERCENT]          Sequential workflow linkage sensitivity
medicine BRAND_OR_SUBSTANCE_OR_ID   US and EU history for exact name
export NEW_DIRECTORY                Save SQLite, CSV, JSON and SHA-256 manifest
verify DIRECTORY                    Recompute exported views and file checksums

Quote names containing spaces. Results are JSON. Inspect 'show' before reuse.`
const [cmd,...args]=process.argv.slice(2)
function arity(min=0,max=min){
  if(args.length<min||args.length>max)throw Error('Unexpected argument count. See help.')
}
function run(db){
  switch(cmd){
    case 'summary':arity();return summary(db)
    case 'search':{
      if(args[0]==='--project'){
        arity(2,Infinity)
        return search(db,args.slice(2),args[1])
      }
      if(args.some(x=>x.startsWith('--')))throw Error('Expected --project first')
      return search(db,args)
    }
    case 'show':arity(1);return trace(db,args[0])
    case 'issues':{
      arity(0,1)
      const ids=new Set(search(db,[],args[0]??null).map(r=>r.id))
      return db.prepare('select c.id,c.project,c.name,w.concern,w.detail from review w join catalog c using(id) order by w.concern,c.id,w.detail').all().filter(r=>ids.has(r.id))
    }
    case 'compare':return compare(db,args)
    case 'families':arity();return reuse(db)
    case 'definitions':arity();return alternative(db)
    case 'screen':return auditCohorts(db,args)
    case 'changes':arity();return db.prepare('select * from screening_changes order by condition,site').all()
    case 'medicine':arity(1);return history(db,args[0])
    case 'partners':{
      arity(0,1)
      if(args.length&&!/^(?:100|[1-9]?\d)$/.test(args[0]))throw Error('Expected integer 0 to 100')
      return linkage(db,args.length?Number(args[0]):50)
    }
    case 'export':arity(1);return exportNew(db,args[0])
    default:throw Error('Unknown command. See help.')
  }
}
try{
  if(!cmd||['help','-h','--help'].includes(cmd))console.log(help)
  else if(cmd==='verify'){
    arity(1)
    console.log(JSON.stringify(validate(args[0]),null,2))
  }else{
    const db=openCatalog()
    try{console.log(JSON.stringify(run(db),null,2))}finally{db.close()}
  }
}catch(e){console.error('Review failed. '+e.message);process.exitCode=2}
