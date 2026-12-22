#!/usr/bin/env node
// SPDX-License-Identifier: Apache-2.0
import {mkdtempSync,readFileSync,rmSync} from 'node:fs'
import {join} from 'node:path'
import {tmpdir} from 'node:os'
import {fileURLToPath} from 'node:url'
import assert from 'node:assert/strict'
import {openCatalog} from '../lib/catalog.mjs'
import {exportNew,validate} from '../lib/export.mjs'
import {reference} from '../lib/benchmark.mjs'
import {challenge} from '../lib/challenge.mjs'
import {diff} from '../lib/diff.mjs'
import {dossier,list} from '../lib/dossiers.mjs'
const root=fileURLToPath(new URL('../../',import.meta.url))
const scratch=mkdtempSync(join(tmpdir(),'public-review-'))
const read=(...parts)=>JSON.parse(readFileSync(join(...parts),'utf8'))
const db=openCatalog()
try{
  const prior=validate(join(root,'catalog'))
  const dir=join(scratch,'test')
  const rebuilt=exportNew(db,dir)
  const d=diff(read(root,'catalog','records.json'),read(dir,'records.json'))
  assert.equal(d.sameValues,93)
  for(const field of ['revised','removed','added','moved'])assert.equal(d[field].length,0)
  const r=reference(db)
  const asJSON=x=>JSON.parse(JSON.stringify(x))
  assert.deepEqual(asJSON(r),read(root,'measurement','reference.json'))
  assert.deepEqual(asJSON(challenge(r)),read(root,'measurement','faults.json'))
  const index=list(db)
  assert.deepEqual(index,read(root,'reading-lists','index.json'))
  for(const {topic} of index)
    assert.deepEqual(asJSON(dossier(db,topic)),read(root,'reading-lists',topic+'.json'))
  console.log(JSON.stringify({node:process.version,sqlite:process.versions.sqlite,
    portable:true,records:d.sameValues,reference:r.length,lists:index.length,
    sameManifest:prior.manifest===rebuilt.manifest},null,2))
}finally{db.close();rmSync(scratch,{recursive:true})}
