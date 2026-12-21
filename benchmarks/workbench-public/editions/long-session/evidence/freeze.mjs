// SPDX-License-Identifier: Apache-2.0
// Recreate the initial input snapshot in an EMPTY directory, given the two public exercise packets.
import {writeFileSync,readFileSync} from 'node:fs'
import {join} from 'node:path'
import {parse} from './lib/csv.mjs'
import {digest} from './lib/sources.mjs'
const [parent,destination]=process.argv.slice(2)
if (!parent||!destination) throw Error('Pass source parent and an empty directory')
const catalog = {
  'Workbench-scale-test':{trials:'trial-results',cohorts:'screening',products:'medicines',pairs:'paired-trials'},
  'Workbench-parallel-research':{families:'trial-families',renal:'renal-outcomes',sma:'screening',mld:'mld-source-scope',decisions:'authorisations'}
}
const files=[], prepared=[]
for (const [edition,items] of Object.entries(catalog)) {
  const dir=join(parent,edition)
  const recorded=readFileSync(join(dir,'SHA256SUMS'),'utf8').trim().split(/\r?\n/)
  for (const [key,name] of Object.entries(items)) {
    const file=name+'.csv', bytes=readFileSync(join(dir,file))
    const sha256=digest(bytes)
    if (!recorded.includes(sha256+'  '+file)) throw Error('Original checksum mismatch '+file)
    const {header,records}=parse(bytes.toString('utf8'))
    files.push({key,edition,file,sha256,header,count:records.length})
    prepared.push([key,bytes])
  }
}
for (const [key,bytes] of prepared) writeFileSync(join(destination,key+'.csv'),bytes,{flag:'wx'})
writeFileSync(join(destination,'index.json'),JSON.stringify({version:1,
  editionDate:'2026-12-17',dateBasis:'Local extraction packet date in Brisbane. Not the publication date.',files},null,2)+'\n',{flag:'wx'})
