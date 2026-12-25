#!/usr/bin/env node
// SPDX-License-Identifier: Apache-2.0
import {readFileSync} from 'node:fs'
import {openCatalog} from '../lib/catalog.mjs'
import {prompts,reference,tally} from '../lib/benchmark.mjs'
const [cmd,fold,file,...extra]=process.argv.slice(2)
try {
  if(!['questions','reference','score'].includes(cmd)||!['0','1','2','3','4','all'].includes(fold)
    ||extra.length||(cmd==='score')!==Boolean(file))
    throw Error('Usage  node bin/benchmark.mjs questions|reference|score all|0|1|2|3|4 [answers.json for score]')
  const db=openCatalog()
  try{
    const rows=reference(db).filter(r=>fold==='all'||r.fold===Number(fold))
    const result=cmd==='questions'?prompts(rows):cmd==='reference'?rows:
      tally(rows,JSON.parse(readFileSync(file,'utf8')))
    console.log(JSON.stringify(result,null,2))
  }finally{db.close()}
}catch(e){console.error(e.message);process.exitCode=2}
