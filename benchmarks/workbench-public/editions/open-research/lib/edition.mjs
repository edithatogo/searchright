// SPDX-License-Identifier: Apache-2.0
import {join} from 'node:path'
import {readFileSync} from 'node:fs'
import {fileURLToPath} from 'node:url'
import {checkRelease,trainingPack,studentFiles,reviewFiles,root,caseIds,fetchCase} from './workspace.mjs'
import {reviewFiles as nativeFiles,reconcile} from './review.mjs'
import {exercise} from './interactive.mjs'
import {verifyIndex} from './relational.mjs'
import {json,encode,requireThat,canonical,sha} from './core.mjs'
import {assessThresholds,armTable,contrastTable} from './denominators.mjs'

export function checkPacket(dir,expected){
 const receipt=checkRelease(dir)
 requireThat(receipt.files===Object.keys(expected).length,'Wrong file count in '+dir)
 for(const [key,body] of Object.entries(expected)){
   const bytes=readFileSync(join(dir,key))
   requireThat(Buffer.from(body).equals(bytes),'Stale or mismatched output '+key)
 }
 return receipt
}
export function denominatorFiles(data){
 const results=assessThresholds(data)
 return {'arms.csv':armTable(results),'contrasts.csv':contrastTable(results),'audit.json':encode(results)}
}
export function checkExercises(base=fileURLToPath(root)){
 const {cases,keys,model}=trainingPack()
 const html=readFileSync(join(base,'exercise.html'))
 requireThat(html.equals(Buffer.from(exercise(model))),'Stale exercise page')
 const audit=denominatorFiles(json(new URL('../examples/denominators.json',import.meta.url)))
 return {packet:model.packet.fingerprint,exercise:sha(html),student:checkPacket(join(base,'student'),studentFiles(model)),
   reviewer:checkPacket(join(base,'reviewer'),reviewFiles(cases,keys,model)),
   audit:checkPacket(join(base,'audit'),audit)}
}
export function checkEdition(base=fileURLToPath(root)){
 const study=checkExercises(base)
 const data=json(new URL('../research/observations.json',import.meta.url))
 const model=reconcile(caseIds().map(fetchCase),data)
 const review=checkPacket(join(base,'comparisons'),nativeFiles(model))
 const database=verifyIndex(join(base,'evidence.sqlite'))
 requireThat(canonical(database)===canonical(json(join(base,'database.json'))),'Database receipt changed')
 requireThat(database.tables.investigations.n===model.counts.questions&&
   database.tables.extracts.n===model.counts.anchors,'Case or source counts differ')
 return {runtime:process.version,study,review,counts:model.counts,database:database.logical,
   boundary:'Checks release files against saved inputs and executable code. Does not query live services or independently verify research.'}
}
