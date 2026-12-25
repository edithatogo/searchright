// SPDX-License-Identifier: Apache-2.0
import assert from 'node:assert/strict'
import {readFileSync,writeFileSync} from 'node:fs'
import {calculate} from './trial/calculate.mjs'
import {csv} from './csv.mjs'
import {adjudicate} from './contrast.mjs'
const read=f=>JSON.parse(readFileSync(new URL(f,import.meta.url)))
const rows=['M','R','A'].flatMap(p=>adjudicate(read('data/'+p+'-direct.json'),read('data/'+p+'-review.json')))
const added=rows.filter(r=>r.added)
const result=calculate(read('trial/log.json'),added.length)
assert.deepEqual(result,read('trial/results.json'))
assert.equal(rows.length,9)
const counts={proposed:rows.length,added:added.length,unchanged:added.filter(r=>!r.correction).length,
  overlap:rows.length-added.length,netSeconds:result.substitutionNet}
if(process.argv.includes('--csv'))writeFileSync(new URL('decisions.csv',import.meta.url),csv(Object.keys(rows[0]),rows))
console.log(counts)
